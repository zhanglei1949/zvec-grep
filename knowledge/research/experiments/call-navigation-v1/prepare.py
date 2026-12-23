"""Render SWE-QA20 Harbor jobs and freeze their inputs without starting an agent."""
import argparse
import hashlib
import json
import random
import shlex
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
SUITE = HERE.parents[3] / "benchmarks/swe-qa-bench"
sys.path.insert(0, str(SUITE))
from zg_bench import runner
from zg_bench.agents.opencode import ResilientOpenCode

MODEL = "custom-openai/glm-5.2"
TOOLS = {"agent": ["search", "callers", "callees"], "agent-paths": ["search", "traverse_calls"]}
RULE = ("Answer using the current repository. When you need to confirm who calls whom, "
        "you may query call relationships and read the cited source as needed. "
        "Use MCP for indexed access. Supply a hybrid query when using indexed search. "
        "Use /app as the workspace root. Leave repository files and the index unchanged.")


def digest(data):
    return hashlib.sha256(data).hexdigest()


def file_hash(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def write(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n")


def tree_hash(root, index=False):
    h = hashlib.sha256()
    for p in sorted(root.rglob("*")):
        if not p.is_file():
            continue
        if index and (p.name.endswith("-shm") or p.name == "storage.lock"):
            continue  # SQLite coordination and advisory locks hold no index content.
        h.update(p.relative_to(root).as_posix().encode() + b"\0" + bytes.fromhex(file_hash(p)))
    return h.hexdigest()


def compose_overlay(out, slug):
    bindings = [
        ("${ZG_NAV_RUNTIME:?set Linux amd64 runtime directory}", "/opt/zg"),
        (str(out / "inputs" / slug), "/opt/frozen-index"),
        (str(out / "inputs/models"), "/opt/frozen-models"),
        (str(HERE / "frozen-mcp.cjs"), "/opt/call-navigation/frozen-mcp.cjs"),
        (str(out / "instructions.md"), "/opt/call-navigation/instructions.md"),
    ]
    volumes = [
        {"type": "bind", "source": source, "target": target, "read_only": True}
        for source, target in bindings
    ]
    return {"services": {"main": {"platform": "linux/amd64", "init": True, "volumes": volumes}}}


def command_for(task, arm, out, name):
    suite = runner.BenchmarkSuite("sweqa-call-paths", None, "full", (task["task_slug"],), out / "dataset")
    # Start with the standard OpenCode agent (includes recursive session usage).
    # The existing npm ZG provisioner would replace our pinned Rust toolset and index.
    cmd = runner.build_harbor_command(suite, profile="baseline", agent="opencode", model=MODEL,
                                      jobs_dir=out / "jobs", job_name=name, harbor_executable="harbor")
    cmd[cmd.index("--agent") + 1] = "call_navigation_agent:CallNavigationOpenCode"
    overlay = str(out / "mounts" / (task["repository"].replace("/", "__") + ".json"))
    if "--extra-docker-compose" in cmd:
        cmd[cmd.index("--extra-docker-compose") + 1] = overlay
    else:
        cmd.extend(["--extra-docker-compose", overlay])
    idx = next(i for i, v in enumerate(cmd) if v.startswith("opencode_config="))
    cfg = json.loads(cmd[idx].split("=", 1)[1])
    cfg["provider"]["custom-openai"]["options"]["baseURL"] = "{env:SWE_QA_MODEL_BASE_URL}"
    cfg["instructions"] = ["/opt/call-navigation/instructions.md"]
    cfg["mcp"] = {"zvec_grep": {"type": "local", "enabled": True, "timeout": 600000,
        "command": ["node", "/opt/call-navigation/frozen-mcp.cjs", "/opt/zg/bin/zg", arm,
                    "/app", "/tmp/zg-path-daemon", "127.0.0.1:47921", "/opt/frozen-index", "/opt/frozen-models"]}}
    for agent in [cfg, *cfg["agent"].values()]:
        agent["permission"]["zvec_grep_*"] = "deny"
        for tool in TOOLS[arm]:
            agent["permission"]["zvec_grep_zvec_grep_" + tool] = "allow"
    cmd[idx] = "opencode_config=" + json.dumps(cfg, separators=(",", ":"))
    cmd.extend(["--agent-env", "SWE_QA_MODEL_BASE_URL=${SWE_QA_MODEL_BASE_URL}"])
    return ["env", f"PYTHONPATH={HERE}:{SUITE}", *cmd], cfg


def rendered_config(cfg, out):
    host = ResilientOpenCode(logs_dir=out, model_name=MODEL, version="1.18.4", opencode_config=cfg)
    command = host._build_register_config_command()
    # Inspect the JSON the installed Harbor adapter writes immediately before opencode run.
    tokens = shlex.split(command)
    return json.loads(tokens[tokens.index("echo") + 1])


def prepare(args):
    out = args.output.resolve()
    if out.exists() and any(out.iterdir()):
        raise ValueError("Choose an empty output directory to preserve earlier freezes")
    out.mkdir(parents=True, exist_ok=True)
    selection = json.loads((SUITE / "zg_bench/swe_qa/data/selection.json").read_text())["tasks"]
    rubric = json.loads((HERE / "rubric.json").read_text())["cases"]
    if len(selection) != 20 or set(rubric) != {t["task_id"] for t in selection}:
        raise ValueError("Selection and rubric differ")
    (out / "instructions.md").write_text(RULE + "\n")
    cache_hash = None
    cache_paths = set()
    repos = {}
    prompts = {}
    for task in selection:
        key = task["task_id"]
        case = rubric[key]
        slug = task["repository"].replace("/", "__")
        root = args.corpus.resolve() / slug
        if slug not in repos:
            head = subprocess.check_output(["git", "-C", root, "rev-parse", "HEAD"], text=True).strip()
            if subprocess.check_output(["git", "-C", root, "status", "--porcelain", "--untracked-files=no"]):
                raise ValueError(f"Tracked files changed in {slug}")
            seed = root / ".zvec-grep"
            manifest = json.loads((seed / "manifest.json").read_text())
            desc = manifest["index"]["descriptor"]
            if not desc["graphIndexing"] or not (seed / "index/graph/graph.sqlite").is_file():
                raise ValueError(f"Missing frozen call graph in {slug}")
            cache = Path(manifest["modelCacheDir"]).resolve()
            if cache not in cache_paths:
                model_hash = tree_hash(cache)
                if cache_hash is None:
                    shutil.copytree(cache, out / "inputs/models")
                    cache_hash = tree_hash(out / "inputs/models")
                if model_hash != cache_hash:
                    raise ValueError("Repositories use different model weights")
                cache_paths.add(cache)
            # Keep the read-only seed outside the temporary research checkouts.
            locked_seed = out / "inputs" / slug
            shutil.copytree(seed / "index", locked_seed / "index",
                            ignore=shutil.ignore_patterns("*-shm","storage.lock"))
            shutil.copyfile(seed / "manifest.json", locked_seed / "manifest.json")
            index_hash = tree_hash(seed / "index", index=True)
            if index_hash != tree_hash(locked_seed / "index", index=True):
                raise ValueError(f"Index changed while freezing {slug}")
            repos[slug] = {"commit":head,"manifest_sha256":file_hash(seed / "manifest.json"),
                           "index_sha256":index_hash,
                           "storage_generation":manifest["storageGeneration"],"embedding":desc["defaultEmbeddingModel"]["model"]}
            write(out / "mounts" / (slug + ".json"), compose_overlay(out, slug))
        if repos[slug]["commit"] != task["repository_commit"] or case["commit"] != task["repository_commit"]:
            raise ValueError(f"{key}: commit mismatch")
        for track in case["tracks"].values():
            if set(track["facts"]) != {"F1","F2","F3","F4"}:
                raise ValueError(f"{key}: rubric cardinality")
            for anchor in track["sources"]:
                start,end = anchor["lines"]
                lines = (root / anchor["path"]).read_bytes().splitlines(keepends=True)
                if not 1 <= start <= end <= len(lines) or digest(b"".join(lines[start-1:end])) != anchor["sha256"]:
                    raise ValueError(f"{key}: evidence changed: {anchor}")
        src = SUITE / "datasets" / task["task_slug"]
        question = (src / "instruction.md").read_text().strip()
        if question != case["question"] or digest(question.encode()) != task["question_hash"]:
            raise ValueError(f"{key}: question mismatch")
        dest = out / "dataset" / task["task_slug"]
        shutil.copytree(src, dest)
        prompt = (src / "instruction.md").read_text()
        (dest / "instruction.md").write_text(prompt)
        prompts[key] = digest(prompt.encode())
    rng = random.Random(20261209)
    trials = []
    for rep in range(5):
        tasks = selection.copy()
        rng.shuffle(tasks)
        for task in tasks:
            first = (selection.index(task) + rep) % 2
            for arm in list(TOOLS)[::1 if first==0 else -1]:
                name = f"nav-{task['task_slug']}-r{rep+1}-{arm}"
                cmd,cfg = command_for(task, arm, out, name)
                trials.append({"task":task["task_id"],"repeat":rep+1,"arm":arm,"argv":cmd})
    for arm in TOOLS:
        _, cfg = command_for(selection[0], arm, out, "preview")
        write(out / (arm + ".opencode.json"), rendered_config(cfg, out))
    with (out / "jobs.jsonl").open("w") as f:
        for trial in trials:
            f.write(json.dumps(trial) + "\n")
    lines = ["# SWE-QA20 盲评表", "", "每题四项，每项给 0、0.5 或 1 分，题分为四项合计乘 25。按同一套有源码支持的解释评分，等价路径不重复加分。评分人只看匿名答案、原题和冻结源码。", ""]
    for key,case in rubric.items():
        lines.extend([f"## {key}", "", case["question"], ""])
        for name,track in case["tracks"].items():
            lines.extend([f"**{name}**", "", "| 事实项 | 判定标准 | 分数 |", "| --- | --- | --- |"])
            lines.extend(f"| {k} | {v} | |" for k,v in track["facts"].items())
            lines.extend(["", "源码依据 " + "、".join(f"[{a['path']} L{a['lines'][0]}–{a['lines'][1]}](https://github.com/{case['repository']}/blob/{case['commit']}/{a['path']}#L{a['lines'][0]}-L{a['lines'][1]})" for a in track["sources"]), ""])
    (out / "scoring.md").write_text("\n".join(lines))
    write(out / "freeze.json", {"version":"call-navigation-v1","seed":20261209,"tasks":20,"jobs":len(trials),
        "rubric_sha256":file_hash(HERE / "rubric.json"),"bridge_sha256":file_hash(HERE / "frozen-mcp.cjs"),
        "agent_adapter_sha256":file_hash(HERE / "call_navigation_agent.py"),
        "jobs_sha256":file_hash(out / "jobs.jsonl"),"model_cache_sha256":cache_hash,
        "common_instructions_sha256":file_hash(out / "instructions.md"),"prompts":prompts,"repositories":repos})


if __name__ == "__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--corpus", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    prepare(parser.parse_args())
