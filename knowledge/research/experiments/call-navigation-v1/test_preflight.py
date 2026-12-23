"""Offline regressions for the call navigation experiment."""

import asyncio
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import AsyncMock, patch

from call_navigation_agent import CallNavigationOpenCode, ResilientOpenCode
from preflight import probe_mcp
from prepare import HERE, TOOLS, compose_overlay, file_hash, tree_hash, write
from verify import HOST_ROLES, verify_inputs, verify_wire


class FrozenInputTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.out = Path(temp.name).resolve()
        self.slug = "pylint-dev__pylint"
        seed = self.out / "inputs" / self.slug
        self.manifest = seed / "manifest.json"
        self.index_file = seed / "index/graph.sqlite"
        self.model_file = self.out / "inputs/models/model"
        self.overlay = self.out / "mounts" / (self.slug + ".json")
        instructions = self.out / "instructions.md"
        for file in (self.manifest, self.index_file, self.model_file, instructions):
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_text(file.name)
        case = json.loads((HERE / "rubric.json").read_text())["cases"]["pylint:10"]
        self.jobs = [{
            "task": "pylint:10",
            "argv": ["--path", str(self.out / "dataset"), "--include-task-name", "pylint-10",
                     "--extra-docker-compose", str(self.overlay)],
        }]
        write(self.overlay, compose_overlay(self.out, self.slug))
        self.freeze = {
            "repositories": {self.slug: {
                "commit": case["commit"],
                "index_sha256": tree_hash(self.index_file.parent, index=True),
                "manifest_sha256": file_hash(self.manifest),
            }},
            "model_cache_sha256": tree_hash(self.model_file.parent),
            "common_instructions_sha256": file_hash(instructions),
            "bridge_sha256": file_hash(HERE / "frozen-mcp.cjs"),
            "rubric_sha256": file_hash(HERE / "rubric.json"),
            "agent_adapter_sha256": file_hash(HERE / "call_navigation_agent.py"),
        }
        self.write_jobs()

    def write_jobs(self):
        path = self.out / "jobs.jsonl"
        path.write_text("".join(json.dumps(job) + "\n" for job in self.jobs))
        self.freeze["jobs_sha256"] = file_hash(path)

    def verify(self):
        verify_inputs(self.out, self.freeze, self.jobs)

    def test_verifies_the_job_mount_source_and_target(self):
        self.verify()
        overlay = compose_overlay(self.out, self.slug)
        instructions = overlay["services"]["main"]["volumes"][-1]
        instructions["source"] = str(HERE / "rubric.json")
        write(self.overlay, overlay)
        with self.assertRaisesRegex(ValueError, "compose mounts differ"):
            self.verify()

    def test_rejects_missing_and_differently_referenced_overlays(self):
        self.overlay.unlink()
        with self.assertRaises(FileNotFoundError):
            self.verify()
        write(self.overlay, compose_overlay(self.out, self.slug))
        self.jobs[0]["argv"][-1] = str(self.out / "other.json")
        self.write_jobs()
        with self.assertRaisesRegex(ValueError, "mount path differs"):
            self.verify()

    def test_rechecks_manifest_index_and_model_bytes(self):
        for file in (self.manifest, self.index_file, self.model_file):
            with self.subTest(file=file.name):
                old = file.read_bytes()
                file.write_bytes(old + b"changed")
                with self.assertRaisesRegex(ValueError, "digest differs"):
                    self.verify()
                file.write_bytes(old)


def wire_fixture():
    arms = {}
    for arm, names in TOOLS.items():
        schema = {"properties": {"root": {}}, "required": ["root"]}
        catalog = [{"name": "zvec_grep_" + name, "description": name, "inputSchema": schema}
                   for name in names]
        arms[arm] = {
            "mcp": {"tools": catalog, "hidden_tool_error": {"message": "tool not found"}},
            "host": {role: {
                "common_rule_in_system": True,
                "tools": {"zvec_grep_" + tool["name"]: {"description": tool["description"], "parameters": schema}
                          for tool in catalog},
            } for role in HOST_ROLES},
        }
    return {"arms": arms}


class WireTests(unittest.TestCase):
    def test_requires_complete_roles_and_tool_lists(self):
        self.assertEqual(verify_wire(wire_fixture()), sorted(HOST_ROLES))
        wire = wire_fixture()
        build = wire["arms"]["agent"]["host"].pop("build")
        with self.assertRaisesRegex(ValueError, "host roles"):
            verify_wire(wire)
        wire["arms"]["agent"]["host"]["build"] = build
        build["tools"]["zvec_grep_unexpected"] = {}
        with self.assertRaisesRegex(ValueError, "unexpected model-visible tools"):
            verify_wire(wire)
        del build["tools"]["zvec_grep_unexpected"]
        wire["arms"]["agent"]["mcp"]["tools"].pop()
        with self.assertRaisesRegex(ValueError, "unexpected MCP tool list"):
            verify_wire(wire)

    def test_mcp_timeout_reaps_a_live_child_with_a_partial_response(self):
        with tempfile.TemporaryDirectory() as temp:
            child_pid = Path(temp) / "pid"
            script = (
                "import os, pathlib, sys, time; sys.stdin.readline(); "
                "pathlib.Path(sys.argv[1]).write_text(str(os.getpid())); "
                "print('{', end='', flush=True); time.sleep(60)"
            )
            with self.assertRaisesRegex(TimeoutError, "did not reply to initialize"):
                probe_mcp([sys.executable, "-c", script, str(child_pid)], Path(temp), response_timeout=1)
            with self.assertRaises(ProcessLookupError):
                os.kill(int(child_pid.read_text()), 0)

    def test_bridge_requires_a_nonblank_primary_query(self):
        subprocess.run(["node", "-e", r"""
            const assert = require("node:assert/strict");
            const { normalize } = require(process.argv[1]);
            const call = args => {
                const message = {method: "tools/call", params: {
                    name: "zvec_grep_search", arguments: {root: "/app", ...args}}};
                normalize(message, "/app");
                return message.params.arguments;
            };
            for (const args of [
                {query: " ", fts: "symbol"},
                {queries: ["", "\u0085\u3000"], vector: "concept"},
                {queries: "\t", fts: "symbol"},
            ]) assert.throws(() => call(args), /Supply a hybrid query/);
            for (const args of [{queries: "symbol"}, {queries: ["", "symbol"], fts: "term"}]) {
                const result = call(args);
                assert.deepEqual(result, {root: "/app", ...args, autoUpdate: false, freshness: "eventual"});
            }
        """, str(HERE / "frozen-mcp.cjs")], check=True, timeout=10)


class EvidenceTests(unittest.IsolatedAsyncioTestCase):
    async def test_failed_export_preserves_answer_outcome_and_records_wall_time(self):
        with tempfile.TemporaryDirectory() as temp:
            agent = CallNavigationOpenCode(logs_dir=Path(temp))
            for failure in (None, TimeoutError("agent timed out")):
                with self.subTest(failure=failure):
                    agent._usage_collection_wall_seconds = 2.0
                    with patch.object(ResilientOpenCode, "run", AsyncMock(side_effect=failure)), \
                         patch.object(agent, "exec_as_agent", AsyncMock(side_effect=RuntimeError("export failed"))):
                        if failure is None:
                            await agent.run("", None, None)
                        else:
                            with self.assertRaisesRegex(TimeoutError, "agent timed out"):
                                await agent.run("", None, None)
                    status = json.loads((agent.logs_dir / "call-evidence-status.json").read_text())
                    self.assertFalse(status["complete"])
                    self.assertEqual(status["error"], "RuntimeError")
                    self.assertAlmostEqual(agent._usage_collection_wall_seconds,
                                           2.0 + status["collection_wall_seconds"])

    async def test_cancellation_does_not_start_a_second_export(self):
        with tempfile.TemporaryDirectory() as temp:
            agent = CallNavigationOpenCode(logs_dir=Path(temp))
            with patch.object(ResilientOpenCode, "run", AsyncMock(side_effect=asyncio.CancelledError)), \
                 patch.object(agent, "exec_as_agent", AsyncMock()) as execute:
                with self.assertRaises(asyncio.CancelledError):
                    await agent.run("", None, None)
                execute.assert_not_awaited()


if __name__ == "__main__":
    unittest.main()
