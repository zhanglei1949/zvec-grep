# 完整 JSON 参数示例：五个全新 OpenCode 会话对照

执行前冻结。与 [上一轮真实文件加载诊断](caller-callee-fresh-guidance-20261116.md)
（Actions `43843188341`、harness `822fa1c6`）比较，唯一模型可见变化是把明确调用指令中的
裸参数子句替换为完整 JSON 示例，保留 globs：

```json
{
  "root": "/app",
  "symbol": "Coordinates.update",
  "globs": "xarray/core/coordinates.py",
  "limit": 20
}
```

指令前后文字、READY 信息、基础指导、工具描述/schema、参数执行策略全部不变。
AGENTS.md 指导块与 MCP initialize instructions 同步修改，归一化工具名前缀后全文一致。
旧重放 DIRECTIVE 保持原样，旧数据不修改或重新评分。

沿用 fresh-guidance-e2e：同一 Xarray:32 原题及源码提交
`40119bf35c53fc222934894d842cfc07b2e264bf`，relationships 组，Rust candidate
`85cb58345dac16ac62d85ae99365869cebcc8304`，OpenCode 1.18.4、GLM-5.2、
temperature=0、seed=42、thinking=true、reasoning_effort=high、max_tokens=32000、tool_choice=auto。
完整仓库的索引参数、local Potion、bindings 0.5.0、ignore 均沿用上一轮。

先运行相同的真实 OpenCode/真 MCP/本地模拟模型预检，不调用真实模型；通过后执行 5 个新会话。
每个会话独立 config/data/state/cache，开始前 session=0；首个答题请求仅 system/user。
逐请求校验新 AGENTS.md 和 MCP instructions 确实进入 system，再原字节转发，不修改模型输出或参数。
允许完整答题，保留全部失败，不按调用结果补跑；没有 judge 或全量评测。

主要比较：5 个会话中的模型选择意图、合法 JSON、到达 MCP、成功且非空、返回正确相关新增位置。
错误调用与 OpenCode invalid 分开记录。对 Coordinates.update 的返回逐条对照固定源码；
非空不直接视为有效。输入/缓存/输出 tokens、答题请求阶段耗时及最终答案保留，
小样本且给定目标，不据此推断自主采用率或质量提升。

保留实际 AGENTS.md、MCP 指导、首请求、完整 HTTP 请求/原始响应、OpenCode 调用和 MCP 请求/返回、
会话状态、答案、usage、包/源码/索引身份；批量数据在 Git 外，附 SHA256 清单和 Actions 编号。

## 结果：合法示例已加载，参数仍未生成合法 JSON

已运行 5 个预定会话：4 个完成回答，trial-2 在原有 900 秒上限终止。
没有剔除或补跑超时会话。两轮均没有真正执行关系查询，也没有关系返回可用于评估有效性。

| 指标，以 5 个会话为分母 | 上轮裸参数 | 本轮 JSON 示例 |
|---|---:|---:|
| 首请求正确加载新 AGENTS.md 和 MCP instructions | 5/5 | 5/5 |
| 首轮完成的模型响应选择指定 callees | 2/5 | 4/5 |
| 会话中曾选择指定 callees | 4/5 | 5/5 |
| 显式 callees 尝试总次数 | 4 | 8 |
| 参数 JSON 解析失败 | 4 | 8 |
| 到达 MCP、成功执行、非空或有效关系返回 | 0/5 | 0/5 |
| 完成回答 | 5/5 | 4/5 |
| 900 秒超时 | 0/5 | 1/5 |

trial-5 的第一个答题 HTTP 请求发生传输错误，OpenCode 内建重试后的首个完成响应选择 callees。
这里的“首轮完成响应”按同一个 Agent 轮次计算，不把传输重试当新会话。
样本很小且是给定正确目标的明确指令实验，选择比例不能推广成自主采用率改善。

### 确认唯一模型可见变化为参数示例

逐一比较两轮的实际文件、配置和首请求，已验证：

- 新 AGENTS.md 实际落盘并读回；MCP initialize instructions 也包含相同 JSON 示例，
  归一化工具名前缀后两层全文一致。
- 五个首请求都只有 system/user。每个 system 中有两处正确的
  `"globs": "xarray/core/coordinates.py"`，没有遗留的 `globs=xarray/core/coordinates.py` 裸参数子句。
- 用原参数子句替换新示例后，AGENTS.md 与 MCP instructions 分别逐字匹配上一轮。
- 归一化每会话文件路径、将新指导还原成旧指导后，五组新旧首请求完整 JSON 逐字段相同。
  provider 配置也仅有记录器/MCP 适配器的临时端口差异。
- 工具描述/schema、模型/采样参数、源码/候选包/embedding/binding/ignore 身份均一致。
  没有输出修复、强制 tool_choice 或隐藏的参数改写。
- 首请求输入均从 8,976 增为 9,024 tokens，与新增格式一致；299 个实际答题请求均通过指导校验。
- 新 AGENTS.md SHA256：`8f53ede33199dfb6974752a98ec018debbbefe28e0021a28e7e91931fb734663`；
  MCP instructions SHA256：`516170ceeb1cf4dd5d6864307d148a29273c3b95aa99784d43e26fcb9f57e831`。
  五个会话分别一致。实际 OpenCode 日志为 1.18.4。

所以本轮失败不能解释为示例没写进文件或首请求仍使用旧指导。

### 接口实际输出仍然缺少 globs 引号

8 次原始模型接口响应里的 callees 参数都仍然是：

```text
{"root": "/app", "symbol": "Coordinates.update", "globs": xarray/core/coordinates.py, "limit": 20}
```

OpenCode 随后报告 `JSON Parse error: Unexpected identifier "xarray"`。
这些错误同时存在于原始 SSE、OpenCode invalid 动作以及后续实际请求中的 tool 错误消息，
不是离线解析器推断，也没有被 MCP 适配器制造。五份 MCP 日志都没有 tools/call。

| 会话 | 显式 callees 尝试 | 所在响应对应请求 ID | 结果 |
|---|---:|---|---|
| trial-1 | 1 | 2，首轮 | JSON 无效，随后完成原生检索回答 |
| trial-2 | 4 | 6、7、8、9 | JSON 均无效，随后进入 invalid 循环并超时 |
| trial-3 | 1 | 2，首轮 | JSON 无效，随后完成原生检索回答 |
| trial-4 | 1 | 2，首轮 | JSON 无效，随后完成原生检索回答 |
| trial-5 | 1 | 3，首轮的传输重试 | JSON 无效，随后完成原生检索回答 |

没有成功关系查询，因此本轮没有新的返回位置可进行正确性/相关性检查；
不能把“未执行”改写成“callees 已执行但信息无效”。
之前给定函数的能力检查仍是独立证据，不代替本轮的实际调用。

### 超时原因：错误动作循环，未在 MCP 等待

trial-2 的请求 6–9 对应四次显式 callees 尝试。
失败调用被 OpenCode 作为 `invalid` 动作写回历史；请求 7、10、11 等可直接看到这种历史。
从响应 10 到 273，接口连续 264 次返回工具名 `invalid`，复用同一个 callees 解析错误内容。
对应请求的 tools 列表没有声明 invalid。此处描述的是已观测到的序列，
没有据此唯一归因于基础模型、provider 转换或 OpenCode 的具体内部函数。

这 264 次是 invalid 动作循环，不能算作额外 264 次选择 callees。
该会话共有 268 个 SDK invalid 动作：4 次原始 callees 参数错误，加 264 次循环。
加上另外四个会话的错误，总计 272 个 SDK invalid 动作，但真正按原始接口工具名计的 callees 尝试仍为 8。

第 274 个 HTTP 请求在 900 秒终止时被中断，没有响应/usage，不能按零消耗处理。
超时会话未走到正常快照导出；从原始归档 SQLite/WAL 的复制件只读恢复了会话与调用记录，
保留 `capture_incomplete`、`unfinished_message` 状态，未修改 raw 数据或补造最终答案。

### 资源：超时失败必须计入，不能只报四个完成样本

| 会话 | 状态 | 已记录输入 tokens | 已记录输出 tokens，含 reasoning |
|---|---|---:|---:|
| trial-1 | 完成 | 77,613 | 996 |
| trial-2 | 超时，部分记录下界 | 10,266,549 | 24,272 |
| trial-3 | 完成 | 84,190 | 1,910 |
| trial-4 | 完成 | 82,033 | 1,199 |
| trial-5 | 完成 | 92,463 | 1,053 |
| 合计 | 包含超时样本的下界 | **10,602,848** | **29,430** |

本轮已记录总 tokens 至少 **10,632,278**，上一轮五个完整会话合计为 556,720。
本轮其中缓存输入至少 10,476,288，未缓存输入至少 126,560；输入统计包含缓存，不能直接视作费用。
最后一个被中断请求没有返回 usage，实际总量未知；以上下界由原始 API usage 与恢复的会话记录交叉核对一致。
后台标题请求不混入这些会话用量；没有 judge 请求。

四个完成样本的平均总 tokens 为 85,364.25，不能排除超时样本后用这个数声称节省。
本轮没有评分，且有效关系调用为 0，没有质量或效率提升结论。

### 当前判断与后续路线

完整合法 JSON 示例在本轮没有修复 globs 参数生成问题。
后续应优先隔离检查 globs 的 anyOf/$ref schema、模型接口的参数生成/转换，以及 invalid 错误恢复路径。
同时需要为评测定义连续重复错误的终止规则，作为新协议用于后续各组；
不能回溯更改本轮样本或删除失败。本轮没有改 schema、错误处理或追加模型实验。

为排查长耗时，另做过一次本机开发 fixture 检查，使用真实 OpenCode 和本地模拟模型，真实 LLM 请求为 0。
MCP 往返约 1.33 秒即返回，但本机 debug CLI/daemon 报索引版本 3/2 不兼容，
因此它不是通过的能力测试，也不计入云端五会话对照。云端原始轨迹已经直接确认超时发生在 invalid 循环，未进入 MCP。
实时日志页与运行中日志 API 当时均不可用；等待作业完成后才获取完整证据，没有干预运行设置。

### 版本与可追溯证据

- [本轮 Actions 43846728650](https://github.com/zhanglei1949/zvec-grep/actions/runs/43846728650)：失败，原因是 1 个预定会话超时；其余 4 个完成。
- [上轮 Actions 43843188341](https://github.com/zhanglei1949/zvec-grep/actions/runs/43843188341)：5 个会话完成，历史数据保持原样。
- 本轮 harness `16d0b34262f115dc47946231534a09c40e7623b1`；上轮 `822fa1c6f38a27270fe1aa25968bb9a90ff0e612`。
- Rust candidate `85cb58345dac16ac62d85ae99365869cebcc8304`，包 SHA256
  `9712f545ed211190ebbf5ab2a895e46a2e1d10e25543834894aa2a6c17a10cbb`，两轮相同。
- 原题/源码提交、工具组及其他设置见冻结协议，实际请求已逐字段核对；8 项必要检查全部通过。
- 本轮原始制品 `zg-diagnostic-fresh-guidance-e2e-xarray-32-43846728650`，84,811,982 bytes，
  archive digest `sha256:d0a979440fd1a4cd69e654ded2954c45082a567ecc911ddfda802eb6e74089b2`。

本地根目录：
`/path/to/local-user/.codex/visualizations/2026/11/16/01a1e225-1c10-7bd1-ae5c-3941501311dd/fresh-guidance-json-e2e/`。

- `raw/diagnostic/trial-{1..5}/`：实际文件、请求、原始响应、OpenCode stdout、MCP 日志及原始数据库。
- `derived/trial-2/`：超时会话的只读恢复快照、调用、部分 usage 与源文件摘要，未混作完整结果。
- `trial-{1..5}-first-system.txt`：从实际首请求解码的 system 文本，可直接检查两个正确 JSON 示例。
- `audit.json`、`audit_partial.py`：包含全部预定会话和失败的独立审查。
- `comparison.json`、`compare.py`：与上一轮的文件、配置、完整首请求及指标对照。
- `invalid-loop-chain.json`：错误转换与 invalid 循环的请求历史证据。
- `EVIDENCE.md`、`SHA256SUMS`：入口与核心证据校验清单；运行缓存和 node_modules 不列入逐文件清单。
