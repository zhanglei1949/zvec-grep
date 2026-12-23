# 给定函数能力检查与 Xarray 单步重放，2026-11-16

执行前冻结的诊断协议。产品 Rust 源码保持 `85cb58345dac16ac62d85ae99365869cebcc8304`。
不修改产品代码，不跑全量，不重新回答或评分三题。

第一阶段为 retrieval-only：沿用 matplotlib:37、sympy:38、xarray:32 的固定仓库提交，
完整仓库、`local/potion-code-16m-v2`、graph=true、bindings 0.5.0、原 suite ignore。
17 个人工给定且先经固定源文件 AST 验证的函数，双向查询，共 34 次 MCP tools/call；
limit=20，globs 限定定义文件。所有空结果、错误、截断都保留，不为获得正结果增加查询。
原始请求、响应、工具面、安装指导、索引状态和固定源文件都输出到制品。

人工复核将分别记录：位置是否对应真实调用、是否与题目相关、是否提供此前分叉上下文没有的位置。
同名不能证明绑定正确；抽象方法、动态分派及字段传播不可按静态图空结果推断不存在。
这是给定正确函数的工具能力诊断，不能算自主 E2E 收益。

第二阶段只选最新 relationships Xarray 实际 trial `xarray-32__wp7vyRX`，
来源 Actions run `43824775591` 的 request id=16（第 15 个带工具请求）。
其上一条结果为 common.py:655–684，包含第 664 行 `data.coords.update(results)`；
原本下一步为 rg 查找 coordinates.py 的 `def update`。
整个原始请求捕获文件 SHA256 为
`2b151a1e8c17c2f988335619f31a6c8359c8c7591f39888c0577d5ea80247033`，
单条请求 body SHA256 为
`a497d31eae098b2c2dd854cd5ca7748a9fced2ecc20d1630c93012b11cac8c75`。

2×2 条件：baseline 原文、ready 只补图就绪事实、directive 只补明确调用指令、both 两者都补。
ready 说明 /app 已构建图且已通过就绪检查，无需重建或额外授权；
directive 明确指定下一步调用 `zvec_grep_zvec_grep_callees`，
参数 root=/app、symbol=Coordinates.update、globs=xarray/core/coordinates.py、limit=20。
因此 directive 同时提供正确目标，是显式指令依从性诊断。
附加文字只追加到首条 system 消息，其他消息、工具 schema、模型参数都不变；
baseline 恢复原始序列化字节并验证 SHA256。

每条件 5 次，按 repeat 轮转 baseline → ready → directive → both，共 20 请求。
GLM-5.2、temperature=0、seed=42、max_tokens=32000、thinking=true、reasoning_effort=high、
tool_choice=auto、stream=true 都保持原始值。不强制 API tool_choice，不进行结果导向重试。
每请求仅生成一个 assistant completion；执行其发出的只读工具动作后立即停止，不将结果回灌模型。
工具列表保留原文，写入/子代理等非只读动作记录但不执行。
原生工具使用受限的诊断执行器；不是从 OpenCode 数据库恢复完整会话。
这一差异发生在模型决策之后，原始请求直接重放给同一模型端点。

分母包括全部预定请求；HTTP、流中断和工具错误独立报告，不能混作“无调用”。
报告每条件关系工具选择数/5、目标及参数是否正确、调用是否返回有效位置、下一步工具和 usage；
缓存 token 另列。单步 token 不代表完整答题节省，5 次同 seed 不是独立大样本。
所有批量数据保存在 Git 外，并给出 Actions run 与本地绝对路径及 SHA256 清单。

执行：在隔离评测分支运行现有 SWE-QA Bench workflow，phase=oracle-capability，固定 candidate；
完成并审查结果后再 phase=branch-replay，`diagnostic_capability_run` 指向前者成功的 run。
回放作业验证前阶段仓库/候选/embedding/binding/ignore 身份相同。

执行记录：首轮单步重放 20/20 HTTP 200，但 runner 缺少 ripgrep 导致 18 个动作执行失败，
另 2 个动作使用 `head -20`，被受限执行器记录为不支持。原始模型决策及错误全部保留。
补充 `branch-execute` 阶段只下载已保存的 20 个 completion、核对请求摘要、
在同版本 /app 源码执行这些只读动作；不提供模型密钥，也不产生额外模型请求。
执行器增加 `head -20` 支持并保留原生匹配参数；这些修复不影响已经取得的工具选择数据。

## 结果：有局部信息价值，但两个补充都未改变本次下一步选择

完成 34 次 retrieval-only MCP 查询与 20 次单步模型请求，没有重新答题或评分。
产品 Rust 仍为 `85cb5834`。只改动 benchmark 脚本、测试、工作流和本报告。

### 给定正确函数时能返回什么

| 题目 | 查询数 | 非空查询 | 返回记录数 | 已确认错误绑定 |
|---|---:|---:|---:|---:|
| matplotlib:37 | 10 | 6 | 11 | 未在重点复核中发现 |
| sympy:38 | 10 | 5 | 11 | 未在重点复核中发现 |
| xarray:32 | 14 | 10 | 52 | 3 |

34 次均无 MCP 错误、无截断。74 条为返回记录次数，包含双向重复，不能当作独立关系数。
下载了返回位置涉及的 23 个固定提交源文件；74 个调用点都能匹配 Python AST 的行/字节列。
这只证明调用位置存在，不等于目标绑定正确；未完成全部动态接收者的精度标注。

**Matplotlib 有导航价值，但核心字段传播仍要读代码。**
`TruetypeFonts::_get_info` 能找到 FontMetrics:179、FontInfo:211、_get_glyph:368、_get_offset:362；
`Output::to_raster` 能找到 ship:1585。
但 `Fonts::render_glyph` 只指到基类 `_get_info`:257，没有把运行时调用接到 TruetypeFonts 的实现；
to_vector、to_raster 和 get_glyphs_mathtext 的 callers 都为空。
postscript_name、info.font、metrics、glyph 等字段的具体传递与条件分支仍依赖 grep/read。
最新两个实际 trial 已经读过大部分 _mathtext 核心范围，关系结果中的很多位置会重复已有上下文；
ship 的定义位置可以新增导航入口，但不能据此推断答题评分或 token 一定改善。

**SymPy 能完成正确模块跳转，但题目关键起点没连通。**
`MatrixDeterminant::minor` → determinant.py:970 `_minor` 正确，调用点为 matrices.py:88。
相比最新两条实际轨迹主要停留在 determinant.py:585–764，这提供了相关的新位置。
但 matrices.py:675 的 `MatrixDeprecated::minorEntry` 明明在 676 调用 self.minor，callees 仍为空；
`_minor` 没有返回其在 1004 调用的 minor_submatrix/det；
`_minor_submatrix` 没有返回其在 1046 调用的 extract。
所以提供正确 minor 可以得到有用跳转，不能靠当前图把题目整条路径补齐。

**Xarray 的 update 有明确新增价值，另两个题面 API 的动态边仍缺失。**
`Coordinates::update` 返回 6 条，其中 5 条调用点经源码确认：

| 目标 | 定义 | update 中调用位置 |
|---|---|---|
| create_coords_with_default_indexes | coordinates.py:1068 | 579:28 |
| drop_indexed_coords | coordinates.py:1009 | 589:27 |
| merge_coords | structure/merge.py:585 | 591:27 |
| Coordinates::_drop_coords | coordinates.py:494 | 601:9 |
| Coordinates::_update_coords | coordinates.py:488 | 603:9 |

这 5 个目标的名字和定义位置都没有出现在所选分叉的既有工具结果中，确实能提供新增入口。
后两个为基类转发入口，具体 Dataset/DataArray 接收者仍需核对，不能当作完整运行时分派。
另外 1 条将 coordinates.py:570 的内置 `len(other)` 错连到 StringAccessor::len。
PandasIndex::from_variables 返回的 2 个 callees 也都是内置 `len(variables)` 的同类误连。

与此同时，`Coordinates::from_xindex` 的 callees 为空，漏掉 378 行 index.create_variables()；
`DataWithCoords::assign_coords` 的 callees 只有 either_dict_or_kwargs、_calc_assign_results，
没有 664 行 data.coords.update(results)；`Index::create_variables` 双向均为空。
关系图可以辅助 update 内部导航，不能替代题目的整体物化路径分析。

### Xarray 实际分叉的 2×2 重放

| 条件 | 关系工具选择 | 下一步 rg | 平均输入 token | 平均输出 token |
|---|---:|---:|---:|---:|
| 原始上下文 | 0/5 | 5/5 | 18,153 | 44.2 |
| 仅补图就绪 | 0/5 | 5/5 | 18,190 | 61.4 |
| 仅明确调用指令 | 0/5 | 5/5 | 18,204 | 52.4 |
| 两者都补 | 0/5 | 5/5 | 18,241 | 46.4 |

20/20 HTTP 200，20 个完整 completion，全部选择 bash/rg 查找 update 或相邻方法定义；
没有关系工具尝试，因此没有关系调用的有效性或参数失败可评分。
相对完整回答，这里只生成了一次下一步决定，表中 token 不能作为 E2E 节省结论。
本轮没有继续后续会话，因此也不能据此断言这些后缀在更后面的步骤仍完全不起作用。
baseline 平均 cached tokens=14,745.6，其余三组均为 16,281.6，
受固定轮转顺序和相同历史前缀缓存影响，不能把 uncached token 的下降归因于干预。

已逐条核对原始请求：

- baseline 五次均恢复原始 body 字节，SHA256 完全一致。
- 其余十五次严格等于“原文 + 预先冻结的 system 后缀”，无额外消息变化。
- tools、schema、tool_choice=auto、seed、温度、thinking、输出上限全部保持原样；
  两个关系工具的完整 schema/描述也与新启动 MCP 的实际工具面一致。
- 输入 token 分别增加 37、51、88，与不同后缀相符。不能把零选择解释为本地未加上文字。
- 实际注册端点配置摘要与原 trial 的 endpoint_sha256 一致：
  `a1d7609aa49562eb2a283ab801e75bfa04ebf9c944ecbae9c41c673520cd9f74`；
  未固定远端服务内部的模型部署版本。

首次原生动作执行的环境错误发生在模型 completion 之后，结果没有回灌给模型，
所以不会造成这 20 个下一步选择为零。原始失败、补执行记录分开保存。
已完成补执行：同一 /app 固定提交环境下 20/20 动作成功，额外模型请求为 0。
其间远端排队超过 6 分钟，先在本机对同提交的两个被查询源文件完成了只读执行，显式记录 /app 路径映射；
原排队作业随后启动并成功结束。核对路径映射后，本机与远端 20 个输出逐一一致。

### 结论与下一步边界

1. 本次没有支持“只要告诉模型图已就绪，就会开始调用”的结果。
2. 即使在 system 末尾点名真实工具和正确目标，当前历史下的下一步仍是 rg。
   这说明继续在同一位置叠加通用说明，缺少收益证据；不能推广成所有 prompt 都无效。
3. baseline 分叉尚未看到 update 的具体定义。directive 同时补充正确目标及定义文件，
   这是目标信息和调用指令的整体干预；不能解释为纯措辞效应。
4. 模型是否因历史路径、提示位置、原生工具偏好或远端处理而忽略该指令，
   现有记录无法唯一归因。实际观察只确认它继续选择“定位 update 定义”的动作。
5. 后续应分开处理两件事：在工具侧审查关键漏边与 len 误绑；在路由侧验证靠近分叉的最新消息/决策钩子。
   若继续做诊断，可以固定在 rg 已返回 update 定义之后的真实请求，比较最近消息提醒与 system 后缀；
   API 强制 tool_choice 只能算协议/调用可用性检查，不能算自主采用率。
   这些都只是建议，本轮没有修改产品或追加模型实验。

### 版本、测试和原始证据

- 能力查询：[Actions 43831936772](https://github.com/zhanglei1949/zvec-grep/actions/runs/43831936772)，harness `800822a3`。
- 20 次重放：[Actions 43832245823](https://github.com/zhanglei1949/zvec-grep/actions/runs/43832245823)，harness `213b1b30`。
- 只读动作补执行：[Actions 43833091253](https://github.com/zhanglei1949/zvec-grep/actions/runs/43833091253)，harness `79f4f937`，成功，不调用模型。
- 隔离评测分支：`codex/direct-guidance-small-e2e-20261116`；原远端工作分支未更新。
- 三题使用同一个编译包，SHA256 `9712f545ed211190ebbf5ab2a895e46a2e1d10e25543834894aa2a6c17a10cbb`。
- 源提交：Matplotlib `a5e1f6086e92d5cc0a23f85685d03d85b89a8395`；
  SymPy `3c817ed8ab551d71e36907ce869afe5e4ca789ff`；
  Xarray `40119bf35c53fc222934894d842cfc07b2e264bf`。
- ignore SHA256 `1c590c6f45e68bb88a78e0cc1aa2235360bc6070536eb1e0dcba2f686cc96cc9`；
  index 文件数分别 1867、1880、354，无索引失败；各自就绪检查成功。
- 最终离线检查：230 tests，2 skipped，全部执行项通过；
  另有 20 项共享 workflow Node 测试通过。
  首次沙箱内完整测试受回环端口限制，并发现诊断 job 未复用既有授权 guard；
  已保留该失败结果，修复 guard 后在允许回环端口的环境重跑通过。

本地证据根目录：
`/path/to/local-user/.codex/visualizations/2026/11/16/01a1e225-1c10-7bd1-ae5c-3941501311dd/oracle-replay/`。

- `capability-all/`：34 次请求/响应、实时 surface、索引/安装日志及固定源文件。
- `source-context/`：完整历史请求捕获、原始 request-id16.json、既有调用轨迹。
- `replay/diagnostic/replay/`：20 个实际 request.json、response.sse、completion.json 与首次动作执行记录。
- `analysis/capability-audit.json`：74 条返回记录的 AST 检查与已确认误绑。
- `analysis/replay-audit.json`：逐请求不变量、工具选择与 usage。
- `analysis/audit-oracle.py`、`analysis/audit-replay.py`：分析脚本。
- `execution-remote/`：在同一 /app 下重新执行既有 20 个动作的完整轨迹，保留原调用 id 和参数。
- `execution-local/`：同提交文件上的本机交叉核对，含路径映射及 rg 版本。
- `analysis/execution-audit.json`：原请求/响应摘要核对、20 个远端动作成功记录、本机与远端输出一致性。
- `SHA256SUMS`：本地全部归档文件的校验清单；`EVIDENCE.md` 为入口。

原始数据留在 Git 外，没有送入被索引仓库。五次同 seed 重放只来自一个历史分叉，
不是独立的大样本，也不构成 SWE-QA20 整体增益结论。
