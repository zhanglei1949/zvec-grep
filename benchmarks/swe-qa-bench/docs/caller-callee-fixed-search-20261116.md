# 固定 search 参数的 direct 小规模 E2E v1

本轮对比刚修改前后的指导，重点检查 relationships 组能否从 Grep/read
转向 caller/callee，以及关系调用能否提供有效位置、改善评分或减少 token。
本轮只执行以下 24 个 trial，不启动 QA20 全量。

## 执行前冻结的协议

- 旧候选：`d33509a65508b66eaa55de37d8b089c1f948a109`，上一轮新版指导。
- 新候选：`85cb58345dac16ac62d85ae99365869cebcc8304`，按证据缺口选择入口与关系查询。
- 两者均显式 direct。变化包括 AGENTS.md、MCP instructions、caller/callee 描述；
  检索、图解析、关系查询实现与 search schema/原始 description 不变。
- 相同 harness、OpenCode 1.18.4、custom-openai/glm-5.2、既有 endpoint、
  temperature=0、seed=42、high reasoning、max_tokens=32000；judge 配置不变。
- 固定 QA20 原题 matplotlib:37、sympy:38、xarray:32，题面、参考答案及源码 commit 不变。
- 每候选分别运行 relationships 与 agent 两组，每题两次：2×2×3×2=24 trial。
  这是单轮诊断，不替代正式多轮评测；不与上一轮原始样本合并。
- 保留原生工具与子代理，禁用网页工具，关系工具自主选择，不在题面要求调用。
- 相同 local/potion-code-16m-v2、graph=true、suite ignore、候选支持的文件类型，
  不传文件大小覆盖参数；索引准备不计入 Agent 时间。
- 每 run 最多两个任务 job，trial 串行；基础设施异常沿用最多额外重试两次。
  保留所有低分、零调用、空返回、错误和缺失，不按效果筛选或重跑。

## 实际锁定 search

本轮所有 MCP search 的实际执行参数固定为 `preview="short"`、`limit=20`。
这两个参数是同一协议对两份候选的共同控制，适配层不修改 Rust 候选。

1. 临时本机 MCP 适配器位于 OpenCode 与原 MCP server 之间，两工具组均经过它。
2. search 的模型可见 schema 声明常量和默认值；description 同步说明固定参数，
   移除与固定策略冲突的 full 预览建议。两版的这些控制完全一致。
3. 每次 search 在转发前填入/覆盖这两个参数，其他参数不改；callers/callees 参数不改。
4. `agent/mcp-execution.jsonl` 记录每次调用的原始参数、执行参数、被规范化的字段、
   实际 MCP 返回与状态；`tool-surface.raw.json`、`tool-surface.json` 分别保存控制前后定义。
5. `model-requests.jsonl` 继续保留实际发给 LLM 的原始请求；不重写其 messages 或模型响应。
   模型提出的 full/其他 limit 尝试、客户端参数拒绝、规范化记录均单独保留。
6. 预检与 collect 校验候选专属的原始/实际 surface 指纹；执行记录必须完整闭合，
   每次转发 search 必须符合 short/20。模型前预检使用独立开发 fixture 的真实工具调用。

如果 Agent 使用 shell 绕过 MCP 调用 zg，单独核对并报告参数控制覆盖情况，不默认为受控。
relationships 组没有 search；其工具定义与参数不受该控制改变。

## 执行前定义的指标

- **采用率**：至少执行一次 callers/callees 的 trial / 每候选每组预定 6 trial。
  基础设施缺失单列，不伪装为自主零调用；分别报告两个工具及合并采用。
- **执行与非空**：分别计调用、执行成功、错误、空返回、非空返回、未知及客户端无效尝试。
  非空不直接等于准确或有效；统计所有 trial，不按是否使用工具筛选评分。
- **有效导航调用**：轨迹和冻结源码可核实，返回与题意相关的新位置或消除调用关系歧义，
  且被后续取证/回答使用。重复已知位置、空返回、错误、非空未使用和证据不足分别保留。
  以逐调用审查表说明理由；调用正确性判断不改参考答案，不作为筛除分数的条件。
  此项是轨迹/源码审查，不冒充独立盲评，也不把所有返回边都视为准确。
- **评分**：沿用现有独立 judge 与五维 rubric，逐 trial 原始分数全部保留，
  先每题求均值，再对三题等权平均。
- **Token**：完整主/子会话树，分别报告含缓存输入、未缓存输入、输出（含 reasoning）、
  总 token（含缓存输入+输出）。judge 用量不混入 Agent 用量，字符数不当作 token。
- **行为**：检查定义确认后的首次跨函数取证是否选择关系工具，以及是否减少重复 grep/read；
  核对两份指导、工具描述和 schema 在实际模型请求中可见。
- 原始全样本为主结果。任何按采用分组的结果只作描述，不能据此声称工具的因果收益。

## 复现入口与产物

在同一冻结 harness 分支分别对两候选 SHA 和两组 dispatch：

```sh
gh workflow run swe-qa-bench.yml -R zhanglei1949/zvec-grep --ref HARNESS_BRANCH \
  -f candidate_ref=CANDIDATE_SHA -f experiment_group=GROUP \
  -f experiment_phase=guidance-fixed-search -f task_set=qa20 \
  -f scope=repro-3 -f model=glm-5.2 -f embedding=local -f guidance_variant=direct
```

每个 run 保存候选包、预检、完整 evidence、task reports、summary artifacts。
模型执行后先按候选独立 aggregate，禁止混入历史候选或不同参数控制的样本。
执行后补记 harness SHA、run ID、本地归档与校验和、参数覆盖、逐调用有效性审查及结果。

## 完成结果：关系组仍未采用，未出现有效关系导航

四个 run 首次 attempt 均成功，24/24 trial 完成。12 个 Harbor job
均为 2/2 completed、0 errored，没有按评分、零调用或空返回重跑。
新旧分别通过完整性、候选指纹和报告 SHA-256 校验；本轮没有启动全量。

| 工具组 | 指导 | 关系采用 trial | 有效导航调用 | Judge / 100 | 平均总 token |
|---|---|---:|---:|---:|---:|
| relationships | 旧 direct | 0/6 | 0 | 72.17 | 117,653.67 |
| relationships | 新 direct | 0/6 | 0 | 70.33 | 131,856.50 |
| agent | 旧 direct | 1/6 | 0 | 71.17 | 133,725.67 |
| agent | 新 direct | 0/6 | 0 | 73.67 | 131,929.50 |

- relationships：评分 -1.83，总 token +12.07%，未缓存输入 -5.13%。
- agent：评分 +2.50，总 token -1.34%，未缓存输入 -0.02%。
- 两版 callers 均为 0 次。旧 agent 仅调用 1 次 callees，返回为空；新版两个工具组
  均未调用关系工具。因此没有关系导航收益证据，评分差不能归因于 caller/callee 执行。
- 两版 agent 均在 6/6 trial 使用 search，合计各 8 次。组合组的 search 入口保留下来，
  本轮没有复现上一轮组合组 3/6 的关系采用；两轮参数控制不同，不合并统计。

完整会话树 token 均值如下；本轮 24 个 trial 均只有根会话。
总 token = 含缓存输入 + 含 reasoning 输出，不混入 judge 用量。

| 工具组 | 指导 | 输入 token | 未缓存输入 | 输出 token | 总 token |
|---|---|---:|---:|---:|---:|
| relationships | 旧 | 115,424.00 | 12,000.00 | 2,229.67 | 117,653.67 |
| relationships | 新 | 130,125.50 | 11,384.17 | 1,731.00 | 131,856.50 |
| agent | 旧 | 131,984.50 | 12,133.83 | 1,741.17 | 133,725.67 |
| agent | 新 | 130,190.67 | 12,132.00 | 1,738.83 | 131,929.50 |

### 逐题结果

每行两版各 2 次，评分与总 token 均为 trial 均值。只有旧 agent 的 xarray:32
采用关系工具（1/2），其余均为 0/2；有效导航调用均为 0。

| 工具组 | 题目 | Judge 旧 → 新 | 平均总 token 旧 → 新 |
|---|---|---:|---:|
| relationships | matplotlib:37 | 95.00 → 93.00 | 164,658.0 → 154,469.5 |
| relationships | sympy:38 | 29.00 → 26.50 | 112,728.5 → 82,956.0 |
| relationships | xarray:32 | 92.50 → 91.50 | 75,574.5 → 158,144.0 |
| agent | matplotlib:37 | 94.50 → 97.00 | 149,626.0 → 131,742.5 |
| agent | sympy:38 | 25.50 → 30.00 | 152,428.5 → 181,601.5 |
| agent | xarray:32 | 93.50 → 94.00 | 99,122.5 → 82,444.5 |

### 参数控制与实际上下文

16 次 search 的 MCP 实际执行均为 `preview=short, limit=20`；每次都补充了请求中省略的
至少一个固定字段，原始参数与执行参数同时保留，其他参数不变。没有 shell zg 调用绕过控制。
唯一的 callees 请求参数没有被适配层改变。

210 次 Agent 侧 HTTP 请求均为 200，其中 186 次带工具、24 次为无工具标题请求。
逐请求核对 186/186 次的 AGENTS.md、MCP instructions、工具 description 和参数说明均与
相应实际 surface 一致；模型、temperature=0、seed=42、high reasoning、max_tokens=32000、
enable_thinking=true、tool_choice=auto 一致。没有无效 zg JSON、MCP 传输错误或执行错误。
零调用不能解释为安装指导丢失、工具不可见或参数控制阻止关系查询。

Setup 确认两版相同每题源码 commit、embedding、graph=true、ignore 摘要和绑定版本；
每个候选只有一份包哈希。除候选包身份外，每题 index seed identity 的配置完全一致，
不声称跨候选索引文件逐字节相同。

### 有效调用审查与实际分叉

唯一关系调用来自旧 agent 的 `xarray-32__Lgcq8t3` 第 6 步：
`callees(Coordinates.from_xindex)` 成功执行，输出 `No resolved call sites.`。
返回的定义位置 `xarray/core/coordinates.py:362` 已在前面的 search/read 中出现，
没有新增调用位置或消歧信息。按执行前定义归为“空返回”，有效导航为 0，不能据此判断源码无调用。
全部 1 次调用均已审查，未留待核验的非空调用；记录见 `relation-review.json`。

新版 relationships 的两个 Xarray trial 均未切换关系工具，行为不同：

- `xarray-32__eQh8ixo`：定义 grep 后进行 6 次 read，共 7 次工具动作，直接作答。
- `xarray-32__wp7vyRX`：共 20 次工具动作，持续走 Grep/read/rg；4 次将绝对文件路径
  放入 Grep 的 include，均返回 `No files found`，随后转用 bash rg。该 trial 总 token 为
  256,678，另一次为 59,610，说明本组增耗受单个长路径影响很大；两个 trial 均保留。

新版 agent 的两个 Xarray trial 都是 search → Grep → read → Grep 定位
`create_variables`/`update` → read，共各 8 次动作，没有调用图查询。
这说明入口选择已实现，但“找到定义后按缺口切换关系查询”仍未稳定落实。
部分轨迹可以较短源码阅读完成；另一些存在明确的重复查找，不能把全部零调用都视为合理跳过。

本轮是负面的采用/有效性结果。组合组评分提升只能说明该小样本下整套指导及回答/评审波动的
整体结果，无法证明关系工具执行的收益；没有理由据此直接升级全量或在看见结果后修改题面。

## 本轮版本与证据索引

共同 harness：`3b12d15b4aacaf5aee2ffe979228c402c71d0206`。
Actions 使用评测分支 `codex/direct-guidance-small-e2e-20261116`，
原远端 `codex/caller-callee-e2e` 未更新。

| 指导 | 工具组 | Actions run |
|---|---|---|
| 旧 | relationships | [43824764962](https://github.com/zhanglei1949/zvec-grep/actions/runs/43824764962) |
| 新 | relationships | [43824775591](https://github.com/zhanglei1949/zvec-grep/actions/runs/43824775591) |
| 旧 | agent | [43824864349](https://github.com/zhanglei1949/zvec-grep/actions/runs/43824864349) |
| 新 | agent | [43825313338](https://github.com/zhanglei1949/zvec-grep/actions/runs/43825313338) |

本地产物根目录：
`/path/to/local-user/.codex/visualizations/2026/11/16/01a1e225-1c10-7bd1-ae5c-3941501311dd/fixed-search-guidance/`。

- `run-index.json`：四个 run 的候选、共同 harness、最终状态。
- `artifacts.json`：32 个已下载 artifact 的 ID、ZIP digest、过期时间与本地位置。
- `raw/`：所有回答、实际请求、工具调用、执行参数/返回、原始/受控 surface、会话用量与日志。
- `comparison.json`、`comparison.md`：完整逐 trial 数据及模型请求/MCP 执行文件校验和。
- `aggregate-old/`、`aggregate-new/`：分别校验后生成的完整汇总。
- `relation-review.json`、`relation-review-input.json`：有效导航审查与上下文证据。
- `reproduce-analysis.py`、`download-artifacts.py`、`review-calls.py`：本轮下载与分析脚本。

模型前曾修复适配层对真实 MCP 空 SSE data 心跳的兼容；失败和验证预检分目录保留，
未因此启动或重跑模型 trial。本地测试 225 项、跳过 2 项；Actions 固定 OpenCode 测试
225 项、跳过 1 项，真实 MCP 原始/受控指纹与查询预检均通过。
