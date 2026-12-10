// Stdio adapter shared by the two arms. Tool lists and descriptions come from ZG.
const fs = require("node:fs");
const path = require("node:path");
const readline = require("node:readline");
const { spawn } = require("node:child_process");

function initializeTrial(root, seed, models) {
  const target = path.join(root, ".zvec-grep");
  if (fs.existsSync(path.join(target, "manifest.json"))) return;
  const stage = fs.mkdtempSync(path.join(root, ".trial-index-"));
  try {
    fs.cpSync(path.join(seed, "index"), path.join(stage, "index"), {recursive: true});
    const manifest = JSON.parse(fs.readFileSync(path.join(seed, "manifest.json"), "utf8"));
    manifest.sourceRoot.recordedPath = root;
    manifest.modelCacheDir = models;
    fs.writeFileSync(path.join(stage, "manifest.json"), JSON.stringify(manifest));
    try { fs.renameSync(stage, target); }
    catch (e) { if (!fs.existsSync(path.join(target, "manifest.json"))) throw e; }
  } finally { fs.rmSync(stage, {recursive: true, force: true}); }
}

function normalize(message, root) {
  if (message.method !== "tools/call") return;
  const {name, arguments: args} = message.params;
  if (!args || args.root !== root) throw new Error("Use the current repository root " + root);
  if (name !== "zvec_grep_search") return;
  const queries = Array.isArray(args.queries) ? args.queries : [args.queries];
  // Match Rust str::trim (Unicode White_Space), including for string-valued queries.
  if (![args.query, ...queries].some(query => typeof query === "string" && /\P{White_Space}/u.test(query))) {
    throw new Error("Supply a hybrid query using query or queries.");
  }
  args.autoUpdate = false;
  args.freshness = "eventual";
}

if (require.main === module) {
  const [binary, toolset, root, home, listen, seed, models] = process.argv.slice(2);
  if (seed) initializeTrial(root, seed, models);
  const child = spawn(binary, ["--server","--stdio","--home",home,"--listen",listen,"--mcp-toolset",toolset],
    {env: {...process.env, ZG_GRAPH_RERANK:"off"}, stdio:["pipe","pipe","inherit"]});
  child.stdout.pipe(process.stdout);
  const input = readline.createInterface({input:process.stdin});
  input.on("line", line => {
    let message;
    try { message = JSON.parse(line); normalize(message, root); }
    catch (e) {
      process.stdout.write(JSON.stringify({jsonrpc:"2.0",id:message?.id ?? null,error:{code:-32602,message:e.message}})+"\n");
      return;
    }
    child.stdin.write(JSON.stringify(message)+"\n");
  });
  input.on("close", () => child.stdin.end());
  child.on("exit", (code) => { input.close(); process.exitCode = code ?? 1; });
}
module.exports = {normalize};
