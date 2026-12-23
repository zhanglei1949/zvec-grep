"""Retain evidence returned to each OpenCode session for later blind attribution."""
import asyncio
import json
import shlex
import time

from zg_bench.agents.opencode import ResilientOpenCode

TOOL_EVIDENCE_SQL = """
SELECT session_id, message_id, id, json_extract(data, '$.callID') AS call_id,
       json_extract(data, '$.tool') AS tool,
       json_extract(data, '$.state.status') AS status,
       json_extract(data, '$.state.time.start') AS started,
       json_extract(data, '$.state.time.end') AS ended,
       json_extract(data, '$.state.input') AS input,
       json_extract(data, '$.state.output') AS output,
       json_extract(data, '$.state.error') AS error
FROM part WHERE json_extract(data, '$.type') = 'tool'
ORDER BY started, session_id, message_id, id
""".strip()


class CallNavigationOpenCode(ResilientOpenCode):
    async def run(self, instruction, environment, context):
        try:
            await super().run(instruction, environment, context)
        except asyncio.CancelledError:
            # Harbor uses cancellation to enforce the agent's deadline.
            raise
        except Exception:
            await self._collect_call_evidence(environment)
            raise
        else:
            await self._collect_call_evidence(environment)

    async def _collect_call_evidence(self, environment):
        started = time.monotonic()
        error = None
        try:
            await asyncio.wait_for(
                self.exec_as_agent(
                    environment,
                    command=(
                        "set -e; . ~/.nvm/nvm.sh; opencode db "
                        + shlex.quote(TOOL_EVIDENCE_SQL)
                        + " --format json > /logs/agent/call-evidence.tmp && "
                        "mv /logs/agent/call-evidence.tmp /logs/agent/call-evidence.json"
                    ),
                    timeout_sec=60,
                ),
                timeout=60,
            )
        except asyncio.CancelledError:
            error = "CancelledError"
            raise
        except Exception as exc:
            error = type(exc).__name__
        finally:
            elapsed = time.monotonic() - started
            # The existing SWE-QA collector subtracts this field from the agent wall time.
            self._usage_collection_wall_seconds += elapsed
            status = {"complete": error is None, "error": error, "collection_wall_seconds": elapsed}
            try:
                (self.logs_dir / "call-evidence-status.json").write_text(json.dumps(status) + "\n")
            except OSError:
                self.logger.warning("Could not write call evidence collection status")
