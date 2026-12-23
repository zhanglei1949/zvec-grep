"""Small paired SWE-QA experiment using real MCP and the standard SWE-QA Judge."""
import argparse
from collections import Counter
from concurrent.futures import Future, ThreadPoolExecutor
from contextlib import ExitStack
import hashlib
import json
import os
from pathlib import Path
import shlex
import socket
from threading import Lock, Thread
import subprocess
import sys
import time

BENCH = Path(__file__).resolve().parents[4] / "benchmarks/swe-qa-bench"
sys.path.insert(0, str(BENCH))
from zg_bench.engines.judge import judge_candidate
from zg_bench.swe_qa.pairs import load_references
from model_relay import MODEL, PINNED_ENDPOINT, complete, load_credential
PATH = "zvec_grep_traverse_calls"
EXPLORE = "zvec_grep_explore_symbol"
SEARCH = "zvec_grep_search"
LOCATE = "zvec_grep_locate"
ARMS = {"paths": PATH, "explore": EXPLORE}
# Preflight anchors are never sent to the answering model.
CASES = {
    "astropy-38": ("astropy__astropy", "pipeline_pix2foc", "callees", "sip_compute"),
    "sympy-38": ("sympy__sympy", "MatrixDeterminant.minor", "callees", "_minor"),
    "conan-1": ("conan-io__conan", "AuthorizationHeader", "subtypes", "HttpBasicAuthentication"),
}
ADDITIONAL_PROBES = {
    "sympy-38": [("MatrixDeprecated.minorEntry", "callees", "No resolved calls")],
    "conan-1": [
        ("HttpBasicAuthentication", "members", "parse_authorization_value"),
        ("HttpBasicAuthentication", "supertypes", "extends AuthorizationHeader"),
    ],
}
PROMPT = (
    "Answer the original repository question using inspected source. Cite file paths and lines "
    "for the important evidence. Use /app as the workspace root. Use hybrid search when the "
    "relevant symbol is unknown, locate for a known symbol's definition, and the available "
    "navigation tool if a code relationship would identify which source to inspect next. "
    "Use grep for literal text. Read the surrounding source when a condition, argument, "
    "or runtime dispatch matters. Stop gathering evidence once it answers the question."
)


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def index_digest(root):
    result = hashlib.sha256()
    for path in sorted(root.rglob("*")):
        if path.is_file() and not path.name.endswith("-shm") and path.name != "storage.lock":
            result.update(path.relative_to(root).as_posix().encode() + b"\0")
            result.update(bytes.fromhex(digest(path)))
    return result.hexdigest()


def write(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(".tmp")
    temporary.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n")
    temporary.replace(path)


def git(root, *args):
    return subprocess.run(
        ["git", "-C", str(root), *args], text=True, capture_output=True, check=False,
    )


class Mcp:
    def __init__(self, binary, home, profile):
        self.binary = binary
        self.home = home
        self.profile = profile
        self.identifier = 0
        self.env = {
            **os.environ,
            "ZVEC_GREP_HOME": str(home),
            "ZVEC_GREP_WORKSPACE_REGISTRY": str(home / "workspaces.json"),
            "ZG_GRAPH_RERANK": "off",
        }
        with socket.socket() as port:
            port.bind(("127.0.0.1", 0))
            self.listen = f"127.0.0.1:{port.getsockname()[1]}"

    def __enter__(self):
        self.home.mkdir(parents=True, exist_ok=True)
        self.log = (self.home / "stdio.log").open("w")
        self.child = subprocess.Popen(
            [str(self.binary), "--server", "--stdio", "--home", str(self.home),
             "--listen", self.listen, "--mcp-toolset", self.profile],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.log,
            text=True, env=self.env,
        )
        try:
            self.initialize = self.request("initialize", {
                "protocolVersion": "2025-03-26", "capabilities": {},
                "clientInfo": {"name": "sweqa-explore-symbol", "version": "1"},
            })
            self.send({"jsonrpc": "2.0", "method": "notifications/initialized"})
            self.tools = {t["name"]: t for t in self.request("tools/list", {})["tools"]}
        except BaseException:
            self.__exit__()
            raise
        return self

    def __exit__(self, *_):
        self.child.stdin.close()
        try:
            self.child.wait(timeout=8)
        except subprocess.TimeoutExpired:
            self.child.terminate()
            self.child.wait(timeout=8)
        subprocess.run(
            [str(self.binary), "--server", "off", "--home", str(self.home),
             "--listen", self.listen], env=self.env, capture_output=True, timeout=15,
        )
        self.log.close()

    def send(self, message):
        self.child.stdin.write(json.dumps(message) + "\n")
        self.child.stdin.flush()

    def request(self, method, params):
        self.identifier += 1
        self.send({"jsonrpc": "2.0", "id": self.identifier, "method": method, "params": params})
        for line in self.child.stdout:
            response = json.loads(line)
            if response.get("id") != self.identifier:
                if "method" in response and "id" in response:
                    self.send({"jsonrpc": "2.0", "id": response["id"], "error": {
                        "code": -32601, "message": "interactive requests disabled in frozen experiment",
                    }})
                continue
            if "error" in response:
                raise RuntimeError(response["error"].get("message", "MCP request error"))
            return response["result"]
        raise RuntimeError(f"MCP closed unexpectedly. See {self.home / 'stdio.log'}")

    def call(self, name, arguments, root):
        if arguments.get("root") != "/app":
            return "Use /app as the workspace root."
        actual = {**arguments, "root": str(root)}
        if name == SEARCH:
            if not (actual.get("query") or actual.get("queries")):
                return "Use a hybrid query with the query or queries field."
            actual.update(autoUpdate=False, freshness="eventual")
        result = self.request("tools/call", {"name": name, "arguments": actual})
        return "\n".join(item["text"] for item in result["content"] if item["type"] == "text")


def functions(tools):
    for name, raw in tools.items():
        yield {"type": "function", "function": {
            "name": name, "description": raw["description"], "parameters": raw["inputSchema"],
        }}
    yield {"type": "function", "function": {
        "name": "grep", "description": "Find a literal string in tracked repository files.",
        "parameters": {"type": "object", "properties": {
            "text": {"type": "string"}, "file": {"type": "string"},
        }, "required": ["text"]},
    }}
    yield {"type": "function", "function": {
        "name": "read", "description": "Read specific line ranges of a repository-relative source file.",
        "parameters": {"type": "object", "properties": {
            "file": {"type": "string"}, "start": {"type": "integer"}, "end": {"type": "integer"},
        }, "required": ["file", "start", "end"]},
    }}


def source_tool(root, name, args):
    file = args.get("file", "")
    if file and (Path(file).is_absolute() or ".." in Path(file).parts):
        return "Use a repository-relative path."
    if name == "grep":
        pattern = args["text"]
        if not pattern:
            return "Supply a non-empty literal string."
        output = git(root, "grep", "-n", "-F", "-e", pattern, "HEAD", "--", *([file] if file else []))
        return "\n".join(output.stdout.splitlines()[:30])[:6000] or "No literal matches."
    if name == "read":
        output = git(root, "show", f"HEAD:{file}")
        if output.returncode:
            return "File not found in the frozen checkout."
        start, end = max(1, args["start"]), args["end"]
        lines = output.stdout.splitlines()[start - 1:min(end, start + 119)]
        return (file + "\n" + "\n".join(f"{i}  {line}" for i, line in enumerate(lines, start)))[:12000]
    return "Unknown tool."


class RemoteModel:
    """One multiplexed SSH child. The API key is read and used remotely."""
    def __init__(self, host, credential, control_path):
        self.command = ["ssh", "-T", "-o", "BatchMode=yes", "-o", "ForwardAgent=no",
                        "-o", "ConnectTimeout=8"]
        if control_path:
            self.command.extend(["-S", str(control_path)])
        relay = Path(__file__).with_name("model_relay.py").read_text()
        self.command.extend([host, shlex.join(["python3", "-u", "-c", relay, str(credential)])])
        self.pending = {}
        self.identifier = 0
        self.lock = Lock()

    def __enter__(self):
        self.child = subprocess.Popen(
            self.command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
        )
        if json.loads(self.child.stdout.readline() or "{}") != {"ready": True}:
            self.child.wait(timeout=10)
            raise RuntimeError("SSH model relay did not initialize.")
        self.reader = Thread(target=self.collect, daemon=True)
        self.reader.start()
        return self

    def __exit__(self, *_):
        self.child.stdin.close()
        self.child.wait(timeout=8)
        self.reader.join(timeout=2)

    def collect(self):
        try:
            for line in self.child.stdout:
                result = json.loads(line)
                with self.lock:
                    pending = self.pending.pop(result["id"])
                if "error" in result:
                    pending.set_exception(RuntimeError(result["error"]))
                else:
                    pending.set_result(result["result"])
        finally:
            with self.lock:
                for pending in self.pending.values():
                    pending.set_exception(RuntimeError("SSH model relay closed unexpectedly."))
                self.pending.clear()

    def __call__(self, payload):
        pending = Future()
        with self.lock:
            self.identifier += 1
            ident = self.identifier
            self.child.stdin.write(json.dumps({"id": ident, "payload": payload}) + "\n")
            self.child.stdin.flush()
            self.pending[ident] = pending
        return pending.result(timeout=420)


def answer(question, root, tools, call, budget, complete):
    messages = [{"role": "system", "content": PROMPT}, {"role": "user", "content": question}]
    events, usage = [], []
    finalization_retry = False
    while True:
        remaining = budget - len(events)
        if remaining:
            tool_settings = {"tools": tools, "tool_choice": "auto"}
        elif finalization_retry:
            tool_settings = {"tools": tools, "tool_choice": "none"}
        else:
            tool_settings = {}
        response = complete({
            "model": MODEL, "temperature": 0, "seed": 42, "enable_thinking": True,
            "reasoning_effort": "high", "max_tokens": 8192, "messages": messages,
            **tool_settings,
        })
        usage.append(response.get("usage", {}))
        message = response["choices"][0]["message"]
        tool_calls = message.get("tool_calls") or []
        if not tool_calls:
            candidate = message.get("content")
            if not candidate:
                raise RuntimeError("Model returned no final answer.")
            return {"answer": candidate, "events": events, "usage": usage,
                    "finalization_retry": finalization_retry}
        if not remaining:
            if finalization_retry:
                raise RuntimeError("Model returned tool calls with tool_choice=none.")
            finalization_retry = True
            messages.append({"role": "user", "content": (
                "The source-tool budget is exhausted. Give your final answer using the evidence already shown."
            )})
            continue
        messages.append(message)
        for i, tool in enumerate(tool_calls):
            function = tool["function"]
            name = function["name"]
            args = json.loads(function["arguments"])
            if i >= remaining:
                output = "Tool-call budget exhausted. Answer using the available evidence."
            else:
                output = source_tool(root, name, args) if name in {"read", "grep"} else call(name, args)
                events.append({"name": name, "arguments": args, "output": output})
            messages.append({"role": "tool", "tool_call_id": tool["id"], "content": output})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("zg", "pack", "corpus", "out"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--credentials", type=Path)
    parser.add_argument("--model-host")
    parser.add_argument("--ssh-control-path", type=Path)
    parser.add_argument("--preflight", action="store_true")
    parser.add_argument("--cases", nargs="+", choices=CASES, default=list(CASES))
    parser.add_argument("--pairs", type=int, default=2)
    parser.add_argument("--tool-budget", type=int, default=10)
    args = parser.parse_args()
    if not args.preflight and not args.credentials:
        parser.error("--credentials is required for model runs")
    frozen = json.loads((args.pack / "freeze.json").read_text())
    ref_path = BENCH / "zg_bench/swe_qa/data/references.json"
    refs = load_references(ref_path)
    with ExitStack() as stack:
        clients = {
            profile: stack.enter_context(Mcp(args.zg.resolve(), args.out / profile, profile))
            for profile in ("agent-explore", "agent-paths")
        }
        new, old = clients["agent-explore"], clients["agent-paths"]
        assert set(new.tools) == {SEARCH, LOCATE, EXPLORE}
        assert set(old.tools) == {SEARCH, PATH}
        # Use the same search and definition routes in both arms. Only the navigation tool varies.
        shared = {name: new.tools[name] for name in (SEARCH, LOCATE)}
        catalogs = {"paths": list(functions({**shared, PATH: old.tools[PATH]})),
                    "explore": list(functions({**shared, EXPLORE: new.tools[EXPLORE]}))}
        inputs = {}
        for case in args.cases:
            repo, start, relation, evidence = CASES[case]
            root = (args.corpus / repo).resolve()
            commit = git(root, "rev-parse", "HEAD").stdout.strip()
            assert commit == frozen["repositories"][repo]["commit"], (case, commit)
            question = (args.pack / "dataset" / case / "instruction.md").read_text().strip()
            assert question == refs[case]["question"].strip(), case
            probe = new.call(EXPLORE, {"root": "/app", "symbol": start, "relation": relation}, root)
            assert evidence in probe, (case, probe)
            if relation == "callees":
                control = old.call(PATH, {"root": "/app", "symbol": start, "direction": relation}, root)
                assert control == probe, case
            additional = []
            for symbol, mode, expected in ADDITIONAL_PROBES.get(case, ()):
                args_for_probe = {"root": "/app", "symbol": symbol, "relation": mode}
                output = new.call(EXPLORE, args_for_probe, root)
                assert expected in output, (case, mode, output)
                additional.append({"arguments": args_for_probe, "output": output})
            search = new.call(SEARCH, {"root": "/app", "query": question, "limit": 3}, root)
            assert search.startswith("freshness: fresh\n") and "\n#1 " in search, (case, search[:500])
            index_root = root / ".zvec-grep"
            manifest_sha = digest(index_root / "manifest.json")
            index_sha = index_digest(index_root / "index")
            assert manifest_sha == frozen["repositories"][repo]["manifest_sha256"], case
            assert index_sha == frozen["repositories"][repo]["index_sha256"], case
            inputs[case] = {
                "question": question, "commit": commit, "root": str(root),
                "manifest_sha256": manifest_sha, "index_sha256": index_sha,
                "resolved_probe": probe, "additional_probes": additional, "hybrid_probe": search,
            }
        design = {
            "binary_sha256": digest(args.zg), "reference_sha256": digest(ref_path),
            "model": MODEL, "system_prompt": PROMPT, "tool_budget": args.tool_budget,
            "profiles": catalogs, "cases": inputs, "pairs": args.pairs,
        }
        preflight = args.out / "preflight.json"
        prior_results = list((args.out / "candidates").glob("*.json")) or list((args.out / "trials").glob("*.json"))
        if prior_results and json.loads(preflight.read_text()) != design:
            raise RuntimeError("Prior results have a different frozen design. Use a new output directory.")
        write(preflight, design)
        if args.preflight:
            return

        if args.model_host:
            request_model = stack.enter_context(RemoteModel(args.model_host, args.credentials, args.ssh_control_path))
        else:
            credential = load_credential(args.credentials)

            def request_model(payload):
                return complete(credential, payload)

        def judge_completion(**kw):
            return request_model({
                "model": kw["model"].split("/", 1)[-1], "temperature": kw["temperature"],
                "seed": kw["seed"], "max_tokens": kw["max_tokens"],
                "reasoning_effort": kw["reasoning_effort"], "messages": kw["messages"],
                **kw["extra_body"],
            })

        # Per-profile stdio streams are shared. Each request is kept atomic across concurrent pairs.
        locks = {client: Lock() for client in (old, new)}

        def pair(case, number):
            item = inputs[case]
            root = Path(item["root"])
            question = item["question"]
            order = tuple(ARMS) if (number + args.cases.index(case)) % 2 else tuple(reversed(ARMS))
            rows = []
            for arm in order:
                target = args.out / "trials" / f"{case}-{number}-{arm}.json"
                if target.exists():
                    rows.append(json.loads(target.read_text()))
                    continue

                def call(name, arguments):
                    if name not in (SEARCH, LOCATE, ARMS[arm]):
                        return "Tool unavailable in this profile."
                    client = old if name == PATH else new
                    with locks[client]:
                        return client.call(name, arguments, root)

                print(f"starting {case} pair {number} {arm}", flush=True)
                saved_candidate = args.out / "candidates" / target.name
                if saved_candidate.exists():
                    candidate = json.loads(saved_candidate.read_text())
                else:
                    candidate = answer(question, root, catalogs[arm], call, args.tool_budget, request_model)
                    write(saved_candidate, candidate)
                judge = judge_candidate(
                    completion_fn=judge_completion, api_key="",
                    api_base=PINNED_ENDPOINT, question=question,
                    reference=refs[case]["reference_answer"], candidate=candidate["answer"],
                    attempts=3, model=MODEL,
                )
                row = {"case": case, "pair": number, "arm": arm, "judge": judge, **candidate,
                       "tools": Counter(event["name"] for event in candidate["events"])}
                write(target, row)
                print(f"completed {case} pair {number} {arm}: {judge['total']}", flush=True)
                rows.append(row)
            return rows

        with ThreadPoolExecutor(max_workers=3) as executor:
            pending = [executor.submit(pair, case, number) for case in args.cases
                       for number in range(1, args.pairs + 1)]
            rows = [row for future in pending for row in future.result()]
        for item in inputs.values():
            root = Path(item["root"]) / ".zvec-grep"
            assert item["manifest_sha256"] == digest(root / "manifest.json")
            assert item["index_sha256"] == index_digest(root / "index")
        write(args.out / "report.json", {"design": design, "trials": rows})


if __name__ == "__main__":
    main()
