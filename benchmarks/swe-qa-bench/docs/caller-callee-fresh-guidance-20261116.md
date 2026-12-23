# 新 AGENTS.md 与 MCP 指导的全新 OpenCode 会话验证

执行前冻结协议。诊断目标为新指导的真实加载和明确调用指令的依从性，不估计自主采用率或整体增益。

- E2E：固定 Xarray:32 原题、仓库提交 `40119bf35c53fc222934894d842cfc07b2e264bf`，relationships 工具组。
- 产品 Rust 固定 `85cb58345dac16ac62d85ae99365869cebcc8304`，不改产品代码。
- OpenCode 1.18.4、GLM-5.2、temperature=0、seed=42、thinking=true、reasoning_effort=high、max_tokens=32000。
- 完整仓库及既有 graph/local Potion/bindings 0.5.0/index.ignore 协议不变。
- 5 个独立新会话，每次隔离 config/data/state/cache，不传 --continue 或 --session；不带任何历史 assistant/tool/reasoning 消息。
- 每个会话安装 AGENTS.md 后，把上一轮 READY 与 DIRECTIVE 文字写入 ZVEC_GREP 指导块内并读回核对。
  明确指定 Coordinates.update、定义文件和查询参数，因此是给定目标的指令诊断。
- MCP instructions 同步增加对应文字。使用 benchmark HTTP 适配器修改真实 initialize 返回的 instructions；
  MCP 使用原生工具名，AGENTS.md 使用 OpenCode 工具名，归一化 namespace 后全文一致。
  关系工具描述/schema/执行参数及真实 MCP 调用不变；工具列表含既有原生工具，API tool_choice=auto。
- 模型请求由 OpenCode 自行组装。记录器只转发原始 body 字节，先验证 AGENTS.md 与 MCP 指导均进入 system。
  首个答题请求必须只有 system/user 两条消息。后台标题请求单独保留，不当作答题请求。
- 先运行一次真实 OpenCode → 真 MCP → 本地模拟模型的合同检查；该检查不调用真实模型。
  合同失败则不启动真实会话。5 个真实会话允许完整答题，不从历史请求重放，不使用 API 强制工具选择。
- 无评分/judge 请求、无全量评测、无按调用结果补跑。失败和零调用均保留，以 5 个预定会话为分母。

保留修改前后 AGENTS.md、实时 MCP 工具面、请求原始 body/摘要、模型原始响应、OpenCode stdout、
完整会话/调用快照、关系工具参数与实际返回、最终答案、usage、索引和安装日志。
源码状态在会话结束后核对。批量数据保存在 Git 外并提供 SHA256 清单与 Actions 编号。

报告：首请求加载证据；第一个实际动作；是否发出指定关系查询；是否成功、非空且含正确相关位置；
5 个会话的完整答题 token/耗时单列，不与之前单步 token 混算，不据此声称评分提高或 token 节省。

## 完成结果：指导加载通过，4/5 尝试调用，但参数 JSON 全部无效

5/5 个新会话完成回答。4 个会话曾选择指定的 `zvec_grep_zvec_grep_callees`，
其中 2 个在首轮模型输出中就选择了它；另外 2 个在后续步骤选择。
四次都因 `globs` 的路径未加引号而被 OpenCode 转为 `invalid`，没有发出 MCP tools/call。
另 1 个会话全程只用原生 grep/read，没有选择关系工具。

| 指标 | 结果 |
|---|---:|
| 新会话、首请求两份指导加载验证 | 5/5 |
| 首轮模型输出选择指定 callees | 2/5 |
| 会话任意阶段选择指定 callees | 4/5 |
| 合法参数、到达 MCP、成功关系查询 | 0/5 |
| 完整回答 | 5/5 |

“选择过”不能算成功调用，也不能算严格遵循“先查询再搜索”：首轮的两次选择均同时生成了 grep。
OpenCode 会话元数据中的 `relationship_calls=0` 只计入实际关系工具执行；
其 `first_tool=grep` 按数据库动作时间排序，不能替代原始响应中的工具选择顺序。
本报告同时检查原始 SSE 和 OpenCode 的 invalid 记录，保留这些层次，未把四次失败改成零意图。

### 首请求与新文件的实际证据

一次真实 OpenCode → 真 MCP → 本地模拟模型的预检先通过，没有调用真实 LLM。
随后 5 次真实运行分别使用独立 config/data/state/cache，运行前 SQLite session 计数均为 0，
最终 root session ID 各不相同。每个首个答题请求均仅有 system/user，没有历史 assistant/tool/reasoning。

- 五份磁盘 AGENTS.md 都已写入新指导，且与实际 tools surface 捕获全文一致。
  指令在 ZVEC_GREP 指导块内部；修改前文件也保留。
- MCP instructions 通过诊断适配器的真实初始化响应同步进入 OpenCode；
  这只覆盖本实验的指导，不修改产品 Rust 默认模板。
  去掉 AGENTS.md 标记/标题并归一化工具名前缀后，两层全文一致。
- 首个答题请求五次均包含两份新指导；39/39 个答题请求均在原始字节转发前通过校验。
  模型请求的 JSON body 没有被记录器添加、删除或改写。
- 五个首请求的输入均为 8,976 tokens。仅归一化 `Instructions from:` 中的每会话文件路径后，
  五份首请求的完整 JSON 逐字段相同，摘要均为
  `c73a3e3f518d2821d0936c482ad6afbd23e0e8ce7afb8f47011fc8b7fb975ed3`。
- 5 份 AGENTS.md 的 SHA256 均为
  `159428c86d4919d0c474f2399892f9084c64e0fcb105df97f2a4675149a09a04`；
  MCP instructions 的 SHA256 均为
  `edb5739db3cd1b228bdc6b25aeeec1226d97170b209e4f15603ce4fd9419ca1b`。
- 实际 OpenCode 日志确认版本 1.18.4；44 个真实模型请求均 HTTP 200、流完整结束：
  39 个答题请求、5 个后台标题请求。模拟预检的请求单独保存，不混入这些数字。

### 四次调用卡在参数生成，尚未到达 zg

四次原始模型输出中的 arguments 完全相同：

```text
{"root": "/app", "symbol": "Coordinates.update", "globs": xarray/core/coordinates.py, "limit": 20}
```

其中 `globs` 值没有 JSON 字符串引号。OpenCode 返回：

```text
JSON parsing failed
Unexpected identifier "xarray"
```

| 会话 | 模型选择 callees 的响应对应请求 ID | call ID | 结果 |
|---|---:|---|---|
| trial-1 | 6 | call_fdc27d8f04e448eca72af5a3 | invalid，随后转 read |
| trial-2 | 2，首轮 | call_9166259eef0d410389ab6fd7 | invalid，同时有 grep，随后转 read |
| trial-3 | 无 | — | 全程原生 grep/read |
| trial-4 | 2，首轮 | call_5ed48c17b4634cd797068064 | invalid，同时有 grep，随后转 read |
| trial-5 | 6 | call_af437ce1e25d42ebaca10bb3 | invalid，随后转 read/grep |

四个 call ID 都能在原始模型 SSE、OpenCode invalid 动作及后续发给模型的 tool 错误消息之间对应。
模型确实收到了错误，随后没有修正参数重试。五份 MCP 执行日志全部没有 tools/call。
所以这四次失败不能归因于图索引为空、zg 拒绝参数或 daemon 未就绪——它们尚未进入 MCP。

没有自动修复原始参数、注入替代工具结果或按失败补跑。仅做了一次离线 schema 检查：
给路径补上引号后的同一参数对象符合实际 tools/list 的完整 schema；这没有调用模型或 MCP。

当前指导沿用了 `globs=xarray/core/coordinates.py` 的裸参数写法。
它可能影响了模型的格式生成，但本轮没有区分提示写法与模型对 anyOf/$ref schema 的处理，
不能把这一诱因当作已证明的唯一原因。
下一步可优先用完整合法 JSON 参数示例，或先省略可选 globs，再单独验证；本轮没有执行该修改或新测试。

### 完整回答的资源记录

| 会话 | 答题请求数 | 输入 tokens | 输出 tokens，含 reasoning | 答题请求阶段秒 |
|---|---:|---:|---:|---:|
| trial-1 | 8 | 110,903 | 1,055 | 41.147 |
| trial-2 | 6 | 81,786 | 1,269 | 33.712 |
| trial-3 | 8 | 111,852 | 1,384 | 43.002 |
| trial-4 | 9 | 131,358 | 1,302 | 44.676 |
| trial-5 | 8 | 114,080 | 1,731 | 48.642 |
| 平均 | 7.8 | 109,995.8 | 1,348.2 | 42.236 |

平均总 tokens 为 111,344；平均缓存输入 97,894.4，未缓存输入 12,101.4。
时间定义为首个答题请求至最后一个答题响应结束，含中间工具操作，不含安装、索引、会话初始化和导出。
资源来自 OpenCode 持久化主/子会话；后台标题另存。5 次均只有根会话，没有子代理。
本轮没有 judge/评分对比，成功关系查询为 0，不能声称回答质量或 token 效率改善。

### 版本、测试与归档

- [Actions 43843188341](https://github.com/zhanglei1949/zvec-grep/actions/runs/43843188341)，成功，首次 attempt。
- Harness：`822fa1c6f38a27270fe1aa25968bb9a90ff0e612`；Rust candidate：`85cb58345dac16ac62d85ae99365869cebcc8304`。
- 候选包 SHA256：`9712f545ed211190ebbf5ab2a895e46a2e1d10e25543834894aa2a6c17a10cbb`。
- Xarray 提交：`40119bf35c53fc222934894d842cfc07b2e264bf`。
- 模型注册端点摘要：`a1d7609aa49562eb2a283ab801e75bfa04ebf9c944ecbae9c41c673520cd9f74`。
- 离线检查：232 项，2 skipped，执行项均通过；20 项共享 workflow Node 检查通过。
- 没有修改产品 Rust；没有全量、评分或结果导向的补跑。
- 远端制品：`zg-diagnostic-fresh-guidance-e2e-xarray-32-43843188341`，78,151,762 bytes；
  官方 archive digest：`sha256:83fb34afa97723842e108e5d121a8199a0fd768d5f82e90966e4339f305163f2`。

本地：`/path/to/local-user/.codex/visualizations/2026/11/16/01a1e225-1c10-7bd1-ae5c-3941501311dd/fresh-guidance-e2e/`。

- `raw/diagnostic/contract-preflight/`：无真实模型的 OpenCode 合同检查。
- `raw/diagnostic/trial-{1..5}/config/opencode/AGENTS.md`：实际修改后的文件。
- 各 trial 的 `AGENTS.before.md`、`instructions.txt`、`surface.json`：修改前文件及实时 MCP 指导/工具面。
- `model-requests.jsonl`、`model-responses/{id}.raw`：实际请求、原始响应与首请求验证记录。
- `tool-calls.json`、`session-snapshot.json`、`mcp-execution.jsonl`：OpenCode 动作、invalid 错误和 MCP 侧记录。
- `answer.txt`、`session-usage.json`：最终回答和完整会话用量。
- `audit.json`、`analyze.py`：独立审查结果及离线脚本；`quoted-arguments-static-check.json` 为静态检查。
- `EVIDENCE.md`：证据入口；`SHA256SUMS`：核心证据校验清单，运行缓存和 node_modules 不列入逐文件清单。

这轮验证了真实文件加载链路，也观察到工具选择意图。它没有获得成功关系执行，
并且同时改变了新会话、AGENTS.md 与 MCP 提示位置，不能单独归因于某一个改变，
也不能与上轮“旧历史上的 system 后缀单步重放”合并统计。
