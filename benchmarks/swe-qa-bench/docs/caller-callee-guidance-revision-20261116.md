# direct 新旧指导小规模 E2E 对照 v1

本轮验证已审阅的 Rust 指导及工具说明修改是否影响关系工具采用率、回答评分和
token 消耗。只运行小样本，不启动 QA20 全量，不比较 flow。

## 固定协议

- 旧指导：`7edcbd0eec239783ce1510d1b31521e9157153ee`，显式 direct。
- 新指导：`d33509a65508b66eaa55de37d8b089c1f948a109`，显式 direct。
- 新旧差异包含 AGENTS.md、MCP instructions、工具 description/schema 的已审阅修改；
  检索引擎、图解析和关系查询实现不变。不能进一步归因到其中某一条指导。
- 两个候选使用同一 harness commit、OpenCode 1.18.4、custom-openai/glm-5.2、
  既有模型 endpoint 与采样、local/potion-code-16m-v2、启用 graph 的相同索引协议。
- 固定 QA20 原题 `matplotlib:37`、`sympy:38`、`xarray:32`，参考答案与源码版本不变。
  覆盖具名类型、概念定位及具名方法的跨函数问题；不改题面添加 symbol。
- 每个候选运行 relationships 和 agent 两组，每题 2 次，共 24 个 trial。
  这是单轮诊断，不替代正式的多轮、每题五次评测。
- Agent 保留原生工具和子代理，禁用网页工具，自主选工具，不强制调用关系工具。
- 复用历史任务的选择仅为复查已知行为；不使用历史分数代替本轮旧指导重跑。
- 每个 run 最多两个并发 task job，trial 串行。基础设施异常最多额外重试两次；
  失败、缺失、低分、零调用及空结果均保留，不按效果筛选或重跑。
- 参考答案只供独立 judge 使用，任务容器与索引不含参考答案及报告。

## 校验与指标

每个候选在模型执行前，对独立开发 fixture 运行真实 MCP 查询。
`fixtures/caller-callee-guidance-revision-v1.json` 按候选 SHA 保存两组实际
instructions、完整工具定义和安装 AGENTS.md 的联合指纹；预检与每个 trial
均校验该指纹。原有历史 diagnostic/guidance-contrast 的冻结校验不修改。

每个 trial 保存原始回答、工具调用、完整会话树用量及实际 HTTP 请求。
复核模型请求中两份指导和预期工具是否可见，区分未采用、参数错误、空结果与执行失败。

- 关系采用率：至少执行一次 callers 或 callees 的 trial 数 / 全部预定 trial 数。
  分别列出 callers、callees 的采用率、调用次数、成功、失败和空结果；无效 JSON
  尝试另外记录。基础设施失败的执行状态报告为缺失，不伪装成自主零调用。
- 评分：沿用现有逐回答 judge 与评分维度，固定 judge 配置；先求每题 trial 均值，
  再对三题等权平均。列出逐题与两组结果，不因低分排除。
- Token：完整主/子会话树，输入含未缓存输入、cache read/write，输出含 reasoning。
  同时报告总输入、未缓存输入、输出及总 token；不把字符数当作 token。
- 不应用历史离群排除规则。新旧比较要求同一组的三题均完整；若缺失则列出缺失，
  已完成数据保留，不能把部分样本标为完整对照。
- 三题两次的结果只用于确定下一步，不据此声称总体质量或成本收益显著。

## 执行入口

在同一个冻结 harness 分支上，分别对两份完整候选 SHA 与两组 dispatch：

```sh
gh workflow run swe-qa-bench.yml -R zhanglei1949/zvec-grep --ref HARNESS_BRANCH \
  -f candidate_ref=CANDIDATE_SHA -f experiment_group=GROUP \
  -f experiment_phase=guidance-revision -f task_set=qa20 \
  -f scope=repro-3 -f model=glm-5.2 -f embedding=local -f guidance_variant=direct
```

每个 run 自动保留候选包、预检、原始 evidence、task report 和 summary artifacts。
先按候选独立 aggregate，禁止将两个候选混入同一 report；跨候选对照另外生成。
执行后补记 harness SHA、run ID、失败记录、产物位置与校验和及结果。

## 结果：组合组出现采用和 token 收益，关系组仍未采用

24/24 trial 完成，四个 run 的首次 attempt 均成功。12 个 Harbor job
均为 2/2 completed、0 errored，没有按低分、零调用或空返回重跑。
本轮未运行 QA20 全量。新旧候选分别独立 aggregate，报告校验和、完整性和冻结指纹校验通过。

| 工具组 | 指导 | 关系采用 trial | Judge / 100 | 平均输入 token | 平均未缓存输入 | 平均输出 | 平均总 token |
|---|---|---:|---:|---:|---:|---:|---:|
| relationships | 旧 direct | 0/6 | 70.67 | 170,041.17 | 14,393.17 | 2,188.67 | 172,229.83 |
| relationships | 新 direct | 0/6 | 71.50 | 189,382.17 | 14,320.83 | 1,905.00 | 191,287.17 |
| agent | 旧 direct | 0/6 | 70.50 | 184,337.00 | 21,947.67 | 1,925.17 | 186,262.17 |
| agent | 新 direct | 3/6 | 70.50 | 143,398.17 | 12,496.83 | 1,929.83 | 145,328.00 |

Token 为每个 trial 的完整会话树均值，总 token = 含缓存输入 + 含 reasoning 输出。
本轮 24 个 trial 均只有根会话，没有实际子代理会话。

- relationships：采用率没有改善；评分 +0.83，总输入 +11.37%、总 token +11.07%，
  未缓存输入 -0.50%。没有关系工具调用，评分差不能归因于关系工具。
- agent：采用率 0% → 50%；评分不变，总输入 -22.21%、总 token -21.98%，
  未缓存输入 -43.06%。未缓存输入 + 输出下降 39.57%，不等价于美元成本变化。
- 新组合组 callers：1/6 trial、1 次调用，成功执行但为空。
  callees：3/6 trial、7 次调用，全部执行成功，其中 4 次为空。
  合计 8 次关系调用、5 次空返回；没有工具执行错误、未知状态或无效参数 JSON。
- 两个组合组 search 均执行 7 次；采用 trial 从旧版 6/6 变为新版 4/6。
  新版 Matplotlib 两次都仅用原生工具，不能把其变化算作 caller/callee 收益。

### 逐题结果与采用位置

每行的两份指导各含 2 个 trial；token 为平均总 token。

| 工具组 | 题目 | 关系采用 旧 → 新 | Judge 旧 → 新 | Token 旧 → 新 | Token 变化 |
|---|---|---:|---:|---:|---:|
| relationships | matplotlib:37 | 0/2 → 0/2 | 93.00 → 96.00 | 196,921.5 → 202,962.0 | +3.07% |
| relationships | sympy:38 | 0/2 → 0/2 | 31.00 → 27.00 | 148,659.5 → 117,797.5 | -20.76% |
| relationships | xarray:32 | 0/2 → 0/2 | 88.00 → 91.50 | 171,108.5 → 253,102.0 | +47.92% |
| agent | matplotlib:37 | 0/2 → 0/2 | 94.50 → 97.00 | 182,299.5 → 182,556.5 | +0.14% |
| agent | sympy:38 | 0/2 → 1/2 | 25.00 → 21.00 | 102,187.0 → 155,506.5 | +52.18% |
| agent | xarray:32 | 0/2 → 2/2 | 92.00 → 93.50 | 274,300.0 → 97,921.0 | -64.30% |

SymPy 新组合组的 `sympy-38__dQDh4a3` 在 search/read 定位后，查询
`MatrixDeterminant::det` 的 callees，得到 `_det` 的定义与调用位置，再读取源码。
对 `MatrixDeterminant::_eval_determinant` 的 callers 查询为空。该 trial 得分 29；
同题另一次新版 trial 没有关系调用、得分 13。两次全部保留，不能按是否调用筛选评分。

Xarray 新组合组的两个 trial 均查询三个符号：
`Coordinates.from_xindex`、`Coordinates.update`、`Index.create_variables`。
第一与第三个查询均为空；`Coordinates.update` 返回下游位置后，Agent 读取相应源码。
原生 grep 调用由旧版两次 trial 合计 11 次降至新版 1 次，但源码 read 均合计 10 次。
这是使用关系定位后减少引用搜索的实际行为证据。

### 不能把 token 降幅单独归因于 callees

Xarray 新旧两组的 search 查询文本完全相同，但参数不同：

- 旧版两个 trial 都设置 `preview=full`，limit 分别为 25、20；单次返回均为 51,511 字符。
- 新版两个 trial 均未设置 preview、limit=20；单次返回均为 10,168 字符。

这是字符计数，不是 token 计数。旧版更长的 search 结果会影响后续多轮输入，
因此本轮 -64.30% 的 Xarray 总 token 变化包含预览策略和关系工具路径共同变化。
本轮可确认的是**整套新指导的实际行为和用量变化**，不能确认 caller/callee 的独立贡献。
SymPy 新组合组反而增耗且降分，说明收益没有覆盖所有样本。

另有一条图准确性问题：两个 Xarray trial 的 `Coordinates.update` 结果均将
`xarray/core/coordinates.py:570:16` 解析为 `StringAccessor::len`。
原生 read 返回及[冻结源码](https://github.com/pydata/xarray/blob/40119bf35c53fc222934894d842cfc07b2e264bf/xarray/core/coordinates.py#L570)
在此处均为 `if not len(other):`，模块没有定义或导入 `len`。
因此该边把内建函数误连到同名方法；本轮不修改解析器，也不把非空返回等同于准确关系。

### 实际上下文审计

258 次 Agent 侧模型 HTTP 请求全部返回 200，其中 234 次带工具请求、24 次无工具标题请求。
234/234 次带工具请求均确认：

- 安装 AGENTS.md 完整进入 system 消息。
- `<mcp_instructions>` 内包含对应候选的完整 MCP 指导；OpenCode 为多行文本增加缩进，
  去除该展示缩进后与冻结原文相同，没有把逐行缩进误报为缺指导。
- 两组预期的 zg 工具均存在；description 和 schema 中的参数说明与实际 tool surface 一致。
- `model=glm-5.2`、temperature=0、seed=42、high reasoning、max_tokens=32000、
  enable_thinking=true、tool_choice=auto 一致。

所以关系组的零采用在本轮不能解释为指导未送达、工具不可见或工具执行错误。
已观察到的路线仍是定位符号后继续 grep/read，尚未形成稳定的关系工具切换。

## 版本、执行与证据

共同 harness：`c53d0c4c8793cf38d3b2a2dec4cfbb47393516d6`，分支
`codex/direct-guidance-small-e2e-20261116`。原远端 `codex/caller-callee-e2e` 未被更新。

| 指导 | 工具组 | Actions run |
|---|---|---|
| 旧 | relationships | [43817222241](https://github.com/zhanglei1949/zvec-grep/actions/runs/43817222241) |
| 新 | relationships | [43817234744](https://github.com/zhanglei1949/zvec-grep/actions/runs/43817234744) |
| 旧 | agent | [43817869839](https://github.com/zhanglei1949/zvec-grep/actions/runs/43817869839) |
| 新 | agent | [43817802860](https://github.com/zhanglei1949/zvec-grep/actions/runs/43817802860) |

Setup 记录确认各组相同 embedding、graph=true、工作目录 `/app`、冻结 repository commit、
`@zvec/bindings-linux-x64@0.5.0` 和 ignore 规则摘要
`1c590c6f45e68bb88a78e0cc1aa2235360bc6070536eb1e0dcba2f686cc96cc9`。
同候选两组共享相同包与每题索引 seed identity；跨候选包哈希不同，索引实现与配置相同，
没有声称跨候选索引文件逐字节相同。

Endpoint 摘要为 `a1d7609aa49562eb2a283ab801e75bfa04ebf9c944ecbae9c41c673520cd9f74`。
模型与 judge 配置、run ID、候选包哈希和 setup 详见原始 task reports。

本地产物根目录：
`/path/to/local-user/.codex/visualizations/2026/11/16/01a1e225-1c10-7bd1-ae5c-3941501311dd/guidance-revision/`。

- `run-index.json`：四个 run、候选与共同 harness。
- `artifacts.json`：32 个已下载 artifact 的 ID、ZIP digest、过期时间及本地路径。
- `raw/`：24 次原始回答、模型请求、工具调用、会话用量、Harbor 日志及报告。
- `comparison.json`：完整逐 trial 指标、调用参数、上下文检查和请求文件 SHA-256。
- `aggregate-old/`、`aggregate-new/`：分别校验后生成的完整报告，不混合候选。
- `old/`、`new/`：从实际候选导出的 AGENTS.md、MCP instructions 与工具定义。
- `reproduce-analysis.py`、`download-artifacts.py`：本轮分析和增量下载脚本。

有一次 artifact 下载遇到 TLS 握手超时，重试下载后成功；没有因此重跑模型。
本地 benchmark 测试 222 项、跳过 2 项；回环 HTTP 测试初次被沙箱阻止，放行后通过。
Actions 固定 OpenCode 的完整测试 222 项、跳过 1 项，真实模型前 MCP 查询均通过。
Rust 指导、安装与 MCP 一致性测试沿用冻结候选前已通过的检查。

## 下一步判断

保留本轮 direct 候选与完整记录。组合组有继续验证的信号，关系组的目标尚未实现，
callers 的有效采用也尚未验证。三题两次不足以声称 QA20 总体质量或成本提升。

后续先在独立开发 fixture 检查“定位后何时切换关系工具”的指导，并单独处理 `len`
误连；下一次小规模对照固定 search 的 preview/limit，再区分关系策略与预览长度的贡献。
无需据此直接启动全量，也不在看到本轮结果后修改题面、参考答案或当前冻结指导。
