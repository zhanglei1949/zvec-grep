"""Check the real MCP and OpenCode wire surfaces using only a local scripted responder."""
import argparse
import json
import os
import selectors
import socket
import subprocess
import tempfile
import threading
import time
from contextlib import suppress
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from prepare import HERE, RULE, TOOLS, file_hash, write
from call_navigation_agent import TOOL_EVIDENCE_SQL
from verify import verify_inputs, verify_wire


def port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def probe_mcp(command, root, *, response_timeout=60):
    p = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    pending = b""

    def rpc(n, method, params):
        nonlocal pending
        msg = {"jsonrpc":"2.0","method":method,"params":params}
        if n: msg["id"] = n
        p.stdin.write((json.dumps(msg) + "\n").encode())
        p.stdin.flush()
        if n is None:
            return None
        deadline = time.monotonic() + response_timeout
        with selectors.DefaultSelector() as waiting:
            waiting.register(p.stdout, selectors.EVENT_READ)
            while True:
                remaining = deadline - time.monotonic()
                if remaining <= 0:
                    raise TimeoutError(f"MCP {command[3]} did not reply to {method}")
                line, separator, rest = pending.partition(b"\n")
                if separator:
                    pending = rest
                    reply = json.loads(line)
                    if reply.get("id") == n:
                        return reply
                    continue
                if waiting.select(remaining):
                    chunk = os.read(p.stdout.fileno(), 65536)
                    if not chunk:
                        raise RuntimeError(f"MCP {command[3]} exited before replying to {method}")
                    pending += chunk
    try:
        init = rpc(1,"initialize",{"protocolVersion":"2025-03-26","capabilities":{},
                   "clientInfo":{"name":"opencode-preflight","version":"1.18.4"}})["result"]
        rpc(None,"notifications/initialized",{})
        tools = rpc(2,"tools/list",{})["result"]["tools"]
        names = [t["name"] for t in tools]
        paths = "zvec_grep_traverse_calls" in names
        arguments = {"root":str(root),"symbol":"VariablesChecker._ignore_class_scope"}
        if paths: arguments["direction"] = "callers"
        active = "zvec_grep_traverse_calls" if paths else "zvec_grep_callers"
        result = rpc(3,"tools/call",{"name":active,"arguments":arguments})["result"]
        assert not result.get("isError") and "variables.py:1763" in result["content"][0]["text"]
        disabled = "zvec_grep_callers" if paths else "zvec_grep_traverse_calls"
        disabled_args = {"root":str(root),"symbol":arguments["symbol"]}
        if not paths: disabled_args["direction"] = "callers"
        rejected = rpc(4,"tools/call",{"name":disabled,"arguments":disabled_args})
        assert "error" in rejected, rejected
        return {"initialize":init, "tools":tools,"called":active,"call_result":result,"hidden_tool_rejected":disabled,"hidden_tool_error":rejected["error"]}
    except BaseException:
        p.kill()
        raise
    finally:
        with suppress(BrokenPipeError):
            p.stdin.close()
        try:
            p.wait(timeout=20)
        except subprocess.TimeoutExpired:
            p.kill()
            p.wait()
            raise
        finally:
            p.stdout.close()


def probe_opencode(cfg, command, work, binary, mcp):
    cfg["mcp"]["zvec_grep"]["command"] = command
    cfg["provider"]["custom-openai"]["options"]["apiKey"] = "local-synthetic-preflight"
    assert cfg["instructions"] == ["/opt/call-navigation/instructions.md"]
    (work/"instructions.md").write_text(RULE+"\n")
    cfg["instructions"] = [str(work/"instructions.md")]
    captures = {}
    delegated = []
    errors = []
    graph_called = []
    class Recorder(BaseHTTPRequestHandler):
        def log_message(self, *args): pass
        def do_POST(self):
            body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            tools = {t["function"]["name"]:t["function"] for t in body.get("tools",[])}
            # Identify the session from its user message, independent of the tool list.
            users = json.dumps([m["content"] for m in body["messages"] if m["role"]=="user"])
            role = next((r for r in ("explore","general") if "CHILD_NAV_"+r in users), "build")
            zg = {k:v for k,v in tools.items() if k.startswith("zvec_grep_")}
            if zg and role not in captures:
                system = "\n".join(str(m["content"]) for m in body["messages"] if m["role"] in ("system","developer"))
                captures[role] = {"tools":zg, "common_rule_in_system":RULE in system,
                                  "initialize_instructions_verbatim_in_system":mcp["initialize"]["instructions"] in system}
            target = next((r for r in ("explore","general") if r not in delegated),None)
            if role == "build" and "task" in tools and target:
                delegated.append(target)
                function = {"name":"task","arguments":json.dumps({"description":"Verify tool registration",
                    "prompt":"CHILD_NAV_"+target+" Return OK.","subagent_type":target})}
                delta = {"role":"assistant","tool_calls":[{"index":0,"id":"call_"+target,"type":"function","function":function}]}
                finish = "tool_calls"
            elif role == "build" and zg and not graph_called:
                name = "zvec_grep_" + mcp["called"]
                arguments = {"root":command[4],"symbol":"VariablesChecker._ignore_class_scope"}
                if name.endswith("traverse_calls"): arguments["direction"]="callers"
                graph_called.append(name)
                delta = {"role":"assistant","tool_calls":[{"index":0,"id":"call_graph","type":"function",
                         "function":{"name":name,"arguments":json.dumps(arguments)}}]}
                finish = "tool_calls"
            else:
                delta = {"role":"assistant","content":"OK"}
                finish = "stop"
            self.send_response(200); self.send_header("Content-Type","text/event-stream"); self.end_headers()
            for value, reason in [(delta,None),({},finish)]:
                chunk={"id":"local-probe","object":"chat.completion.chunk","created":1,"model":"glm-5.2",
                       "choices":[{"index":0,"delta":value,"finish_reason":reason}]}
                self.wfile.write(("data: "+json.dumps(chunk)+"\n\n").encode())
            self.wfile.write(b"data: [DONE]\n\n")
    with ThreadingHTTPServer(("127.0.0.1",0),Recorder) as http:
        threading.Thread(target=http.serve_forever,daemon=True).start()
        cfg["provider"]["custom-openai"]["options"]["baseURL"] = f"http://127.0.0.1:{http.server_port}/v1"
        write(work/"opencode.json",cfg)
        env = {k:os.environ[k] for k in ("PATH","TMPDIR","LANG") if k in os.environ}
        env.update({"HOME":str(work),"XDG_CONFIG_HOME":str(work/"config"),"XDG_DATA_HOME":str(work/"data"),
                    "XDG_CACHE_HOME":str(work/"cache"),"XDG_STATE_HOME":str(work/"state"),
                    "OPENCODE_CONFIG":str(work/"opencode.json"), "OPENCODE_DISABLE_MODELS_FETCH":"true",
                    "OPENCODE_DISABLE_AUTOUPDATE":"true","OPENCODE_DISABLE_DEFAULT_PLUGINS":"true"})
        try:
            run = subprocess.run([binary,"--model=custom-openai/glm-5.2","run","--format=json","--thinking",
                                 "--dangerously-skip-permissions","--","Check tool registration."],
                                 cwd=work,env=env,text=True,capture_output=True,timeout=90)
            if run.returncode or set(captures)!={"build","general","explore"}:
                raise RuntimeError(f"Host roles {list(captures)}; status {run.returncode}: "+(run.stderr+run.stdout)[-1800:])
            exported = subprocess.check_output([binary,"db",TOOL_EVIDENCE_SQL,"--format","json"],cwd=work,env=env,text=True,timeout=20)
            rows=json.loads(exported)
            if not any(r["tool"] in graph_called and r["status"]=="completed" and "variables.py:1763" in str(r["output"]) for r in rows):
                raise RuntimeError("Graph evidence was not retained in the OpenCode session DB")
        finally:
            http.shutdown()
    for role, evidence in captures.items():
        if sorted(evidence["tools"])!=sorted("zvec_grep_"+t["name"] for t in mcp["tools"]):
            errors.append(role)
    if errors: raise ValueError(f"Unexpected model-visible catalog in {errors}")
    assert all(c["common_rule_in_system"] for c in captures.values()), {r:c["common_rule_in_system"] for r,c in captures.items()}
    return captures


def run(args):
    out = args.output.resolve()
    lock_file = out / "freeze.json"
    freeze_digest = file_hash(lock_file)
    freeze = json.loads(lock_file.read_text())
    jobs = [json.loads(line) for line in (out / "jobs.jsonl").read_text().splitlines()]
    verify_inputs(out, freeze, jobs)
    report = {"model_calls":0,"backend":"loopback scripted OpenAI-compatible responder","freeze_sha256":freeze_digest,
              "zg_sha256":file_hash(args.zg),"opencode_sha256":file_hash(args.opencode),"arms":{}}
    assert subprocess.check_output([args.opencode,"--version"],text=True).strip()=="1.18.4"
    source = args.root.resolve()
    revision = subprocess.check_output(["git","-C",source,"rev-parse","HEAD"],text=True).strip()
    lock = freeze["repositories"]["pylint-dev__pylint"]
    assert revision == lock["commit"]
    for arm,names in TOOLS.items():
        with tempfile.TemporaryDirectory(prefix="zg-nav-") as temp:
            work=Path(temp); home=work/"daemon"
            root=work/"repo"
            with subprocess.Popen(["git","-C",source,"archive",revision], stdout=subprocess.PIPE) as archive:
                root.mkdir()
                subprocess.run(["tar","-xf","-","-C",root],stdin=archive.stdout,check=True)
                if archive.wait(): raise RuntimeError("git archive failed")
            cfg=json.loads((args.output/(arm+".opencode.json")).read_text())
            command=cfg["mcp"]["zvec_grep"]["command"][:]
            assert command[3]==arm
            command[1:3]=[str(HERE/"frozen-mcp.cjs"),str(args.zg.resolve())]
            command[4:]=[str(root),str(home),"127.0.0.1:"+str(port()), str(args.output/"inputs/pylint-dev__pylint"),str(args.output/"inputs/models")]
            try:
                mcp=probe_mcp(command,root)
                assert sorted(t["name"] for t in mcp["tools"])==sorted("zvec_grep_"+n for n in names)
                report["arms"][arm]={"mcp":mcp,"host":probe_opencode(cfg,command,work,args.opencode,mcp)}
            finally:
                subprocess.run([args.zg,"--server","off","--home",home],check=True,stdout=subprocess.DEVNULL,timeout=20)
    verify_wire(report)
    write(args.output/"wire.json", report)


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    for key in ("output","zg","opencode","root"):p.add_argument("--"+key,type=Path,required=True)
    run(p.parse_args())
