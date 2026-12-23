"""Verify pairing, the config delivered on the wire, and separation of judge-only files."""
import json
import sys
from collections import Counter
from copy import deepcopy
from pathlib import Path
from prepare import HERE, RULE, TOOLS, compose_overlay, file_hash, tree_hash, write


HOST_ROLES = {"build", "general", "explore"}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def job_option(job, flag):
    values = [value for option, value in zip(job["argv"], job["argv"][1:]) if option == flag]
    require(len(values) == 1, f"{job['task']}: expected one {flag}")
    return values[0]


def verify_inputs(out, freeze, jobs):
    cases = json.loads((HERE / "rubric.json").read_text())["cases"]
    require(freeze["jobs_sha256"] == file_hash(out / "jobs.jsonl"), "Job list digest differs")
    require(file_hash(out / "instructions.md") == freeze["common_instructions_sha256"],
            "Common instructions digest differs")
    require(file_hash(HERE / "frozen-mcp.cjs") == freeze["bridge_sha256"], "MCP bridge digest differs")
    require(file_hash(HERE / "rubric.json") == freeze["rubric_sha256"], "Rubric digest differs")
    require(file_hash(HERE / "call_navigation_agent.py") == freeze["agent_adapter_sha256"],
            "Agent adapter digest differs")
    checked = set()
    for job in jobs:
        task = job["task"]
        case = cases[task]
        slug = case["repository"].replace("/", "__")
        require(job_option(job, "--path") == str(out / "dataset"), f"{task}: dataset path differs")
        require(job_option(job, "--include-task-name") == task.replace(":", "-"),
                f"{task}: task selector differs")
        overlay = out / "mounts" / (slug + ".json")
        require(job_option(job, "--extra-docker-compose") == str(overlay), f"{task}: mount path differs")
        locked = freeze["repositories"][slug]
        require(locked["commit"] == case["commit"], f"{task}: frozen commit differs")
        if slug in checked:
            continue
        require(json.loads(overlay.read_text()) == compose_overlay(out, slug),
                f"{slug}: compose mounts differ from the expected read-only inputs")
        seed = out / "inputs" / slug
        require(file_hash(seed / "manifest.json") == locked["manifest_sha256"],
                f"{slug}: manifest digest differs")
        index = seed / "index"
        require(index.is_dir() and tree_hash(index, index=True) == locked["index_sha256"],
                f"{slug}: index digest differs")
        checked.add(slug)
    require(checked == set(freeze["repositories"]), "Job repositories differ from the freeze")
    models = out / "inputs/models"
    require(models.is_dir() and tree_hash(models) == freeze["model_cache_sha256"],
            "Model cache digest differs")


def verify_wire(wire):
    require(set(wire["arms"]) == set(TOOLS), "Wire evidence has the wrong arms")
    search_defs = []
    for arm, names in TOOLS.items():
        evidence = wire["arms"][arm]
        mcp = evidence["mcp"]
        catalog = {tool["name"]: tool for tool in mcp["tools"]}
        require(Counter(tool["name"] for tool in mcp["tools"]) == Counter(
            "zvec_grep_" + name for name in names), f"{arm}: unexpected MCP tool list")
        require(mcp["hidden_tool_error"]["message"] == "tool not found",
                f"{arm}: hidden tool route was not rejected")
        host = evidence["host"]
        require(set(host) == HOST_ROLES, f"{arm}: expected host roles {sorted(HOST_ROLES)}")
        for actor, observed in sorted(host.items()):
            label = f"{arm}/{actor}"
            require(observed["common_rule_in_system"], f"{label}: common instructions missing")
            require(set(observed["tools"]) == {"zvec_grep_" + name for name in catalog},
                    f"{label}: unexpected model-visible tools")
            for name, tool in catalog.items():
                desc = observed["tools"]["zvec_grep_" + name]
                require(desc["description"] == tool["description"], f"{label}/{name}: description differs")
                # OpenCode can normalize optional schemas. Compare fields and requiredness.
                for field in ("properties", "required"):
                    require(set(desc["parameters"].get(field, ())) == set(tool["inputSchema"].get(field, ())),
                            f"{label}/{name}: schema {field} differs")
        search_defs.append([host[actor]["tools"]["zvec_grep_zvec_grep_search"] for actor in sorted(host)])
    require(search_defs[0] == search_defs[1], "Model-visible search schemas differ between arms")
    return sorted(set.intersection(*(set(arm["host"]) for arm in wire["arms"].values())))


def verify(out):
    out = out.resolve()
    load = lambda name: json.loads((out / name).read_text())
    freeze, wire = load("freeze.json"), load("wire.json")
    jobs = [json.loads(line) for line in (out / "jobs.jsonl").read_text().splitlines()]
    assert len(jobs)==200
    verify_inputs(out, freeze, jobs)
    freeze_digest = file_hash(out / "freeze.json")
    require(wire["freeze_sha256"] == freeze_digest, "Wire evidence is from a different freeze")
    roles = verify_wire(wire)
    assert (out/"instructions.md").read_text().strip()==RULE
    assert Counter((j["task"],j["repeat"],j["arm"]) for j in jobs)==Counter(
        (task,r,arm) for task in freeze["prompts"] for r in range(1,6) for arm in TOOLS)
    first=Counter()
    for a,b in zip(jobs[::2], jobs[1::2]):
        assert (a["task"],a["repeat"])==(b["task"],b["repeat"]) and a["arm"]!=b["arm"]
        first[a["arm"]]+=1
        def shared(job):
            args=job["argv"].copy()
            assert args[args.index("--agent")+1]=="call_navigation_agent:CallNavigationOpenCode"
            assert args[args.index("--n-attempts")+1]=="1" and "collect_session_usage=true" in args
            idx=next(i for i,s in enumerate(args) if s.startswith("opencode_config="))
            supplied=json.loads(args[idx].split("=",1)[1])
            rendered=load(job["arm"]+".opencode.json")
            for key in ("agent","mcp","instructions","permission","provider","model"):
                assert supplied[key]==rendered[key]
            args[idx]="ARM_CONFIG"; args[args.index("--job-name")+1]="TRIAL_NAME"
            return args
        assert shared(a)==shared(b)
    assert set(first.values())=={50}
    controls=[]
    for arm,names in TOOLS.items():
        cfg=deepcopy(load(arm+".opencode.json"))
        command=cfg["mcp"]["zvec_grep"]["command"]
        assert command[3]==arm
        command[3]="ARM"
        for actor in [cfg,*cfg["agent"].values()]:
            for name in names: assert actor["permission"].pop("zvec_grep_zvec_grep_"+name)=="allow"
        controls.append(cfg)
    assert controls[0]==controls[1]
    for task,h in freeze["prompts"].items():
        assert file_hash(out/"dataset"/task.replace(":","-")/"instruction.md")==h
    write(out/"checks.json",{"paired_blocks":100,"first_arm_counts":first,"model_trials_run":0,
          "tools_and_common_prompt_verified_in":roles,
          "rubric_sha256":freeze["rubric_sha256"],"wire_sha256":file_hash(out/"wire.json"),
          "verified_repositories":sorted(freeze["repositories"]),
          "model_cache_sha256":freeze["model_cache_sha256"],"freeze_sha256":freeze_digest})


if __name__=="__main__":
    verify(Path(sys.argv[1]))
