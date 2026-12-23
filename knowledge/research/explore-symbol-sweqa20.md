# Explore Symbol

## Locate V4｜在一个入口查看定义、源码和关系

用 `zg --server --stdio --mcp-toolset agent-locate` 启动实验工具集。它只开放 `zvec_grep_search` 和 `zvec_grep_locate`。已有 `agent-explore` 仍然单独提供 Explore，原有 CLI Locate 和其他 MCP 工具集保持原契约。

目标未知时用 Search。已经知道符号或源码位置时可直接调用 Locate。例如在已索引的 Requests 仓库中查询两个函数。

```json
{
  "root": "/app",
  "symbols": ["extract_cookies_to_jar", "merge_cookies"]
}
```

| 参数 | 行为 |
|---|---|
| `root` | 必填，MCP 服务可见的绝对工作区路径。 |
| `symbol` | 单个字符串。支持 `Class.method`、`Class::method`、`::top_level` 和仓库相对的 `file:line`。与 `symbols` 必须二选一。 |
| `symbols` | 1–32 个目标组成的原生 JSON 字符串数组，沿用单目标写法并保留输入顺序。把数组放进 `symbol` 或编码成字符串会返回参数错误。 |
| `file` | 可选，精确的仓库相对路径，对本批起点生效。与位置参数中的文件不能冲突。 |
| `preview` | 默认 `auto` 展示函数实现和类型签名。`short` 仅给出可用签名及导航信息。`full` 也展示类型正文。所有模式均受整次预算约束。 |
| `relation` | 默认 `overview`。选择 `callers` 或 `callees` 可追踪同向至多两跳。选择 `members`、`supertypes` 或 `subtypes` 可聚焦类型关系。 |

同批查询共享读快照，按输入顺序给出定义范围。位置查询选择最内层符号，歧义列出候选，重复请求引用首次出现的槽位。唯一匹配的声明可以跳到实现。关闭图索引仍然能定位和读取已索引源码。只有显式 `callees` 展示筛选后的未解析调用候选，它们不参与路径或共同调用者计算。

概览从每个目标每个方向至多 20 个调用点中识别目标间直接调用和共同调用者，不保证枚举完整调用图。箭头始终由调用方指向被调用方。按覆盖目标数优先展示至多两个共同调用者，附可核验的调用行。普通调用者和被调用者每个方向至多两个，仅给出名字和位置。下面节选冻结索引中的返回。

```text
Shared caller: SessionRedirectMixin::resolve_redirects (src/requests/sessions.py:159)
  → [1] @ src/requests/sessions.py:240,276
    240  extract_cookies_to_jar(prepared_request._cookies, req, resp.raw)
    276  extract_cookies_to_jar(self.cookies, prepared_request, resp.raw)
  → [2] @ src/requests/sessions.py:241
    241  merge_cookies(prepared_request._cookies, self.cookies)
```

每次最多输出 16,000 个 Unicode 字符。先为每个目标预留标题，概览关系最多占 2,000 字符，源码按需分配，短目标未用完的空间会分给长目标。截断标记会指出未显示的源码范围或关系。需要查看周围逻辑时，按位置补读文件。

### V4 冻结仓库功能验收（2026-12-14）

五个冻结仓库的提交、索引和 manifest 均已核验。通过 direct 与 server 两种 MCP 入口回放 27 条历史需求、9 条专项请求和 1 条压力请求，37 份返回逐字一致。历史需求中 40 个函数目标的源码与冻结提交逐行匹配。Requests 的两个 Cookie 函数能查到共同调用者，SymPy 的 `MatrixBase.minor` 能定位到 `_minor`，Pylint 显式查 `callers` 可看到两跳调用条件。32 个目标的压力请求保留全部定义位置，12 个实现完整、20 个标明截断，合计 13,515 个 Unicode 字符。

| 历史需求 | 完整覆盖的 read | 原查询与 read | V4 查询与保留的 read | 变化 |
|---|---:|---:|---:|---:|
| 16 次 qwen4-max Locate | 8 / 70 | 52,018 | 56,250 | +8.1% |
| 11 次 GLM grep | 6 / 14 | 11,461 | 16,857 | +47.1% |

两批轨迹分开计算。用 `cl100k_base` 估算工具返回的 token 数。只扣除在更早轮次已完整给出同一文件、行号和非空源码的阅读窗口，同轮并行和部分重叠的 read 全部保留。与合并前模拟覆盖的是同样的 14 个窗口。该结果只说明源码可提前拿到，无法判断 Agent 实际会少读几次或答案是否更好。本次没有运行模型或 Judge。

## V3-A｜一次阅读多个目标的实现与图关系

使用 `zg --server --stdio --mcp-toolset agent-explore` 启动，调用 `zvec_grep_explore_symbol`。已有的单字符串输入仍可用。批量查询用同一个 `symbol` 字段，传 1 至 3 个符号名或仓库相对位置，行号从 1 开始。位置选中包含该行的最内层符号。以下示例用于已建索引的 SymPy 工作区，调用时将 `/app` 换成该工作区的绝对路径。

```json
{
  "root": "/app",
  "symbol": ["sympy/matrices/matrices.py:88", "_minor", "MatrixBase.minor"]
}
```

所有目标共用一个索引读快照和一个可选的 `relation`。默认 `overview`，也支持 `callers`、`callees`、`members`、`supertypes` 和 `subtypes`。只有单目标可以附加精确路径 `file`。重名、未找到、没有包含该行的符号分别报告，其他目标照常返回。格式错误会拒绝整次请求。

每个目标按输入顺序给出定义范围、带行号的索引源码和关系。重复实体只展示一份实现。在概览扫描到的关系中，优先展示同批目标间的连接，用编号指向对方。以下是上述请求的几条关系，省略了实现和其他邻居。

```text
[1] Overview of MatrixDeterminant::minor (sympy/matrices/matrices.py:87-88)
  calls [2] _minor at sympy/matrices/matrices.py:88
[2] Overview of _minor (sympy/matrices/determinant.py:970-1004)
  called by [1] MatrixDeterminant::minor at sympy/matrices/matrices.py:88
  called by [3] MatrixBase::minor at sympy/matrices/matrixbase.py:3357
[3] Overview of MatrixBase::minor (sympy/matrices/matrixbase.py:3356-3357)
  calls [2] _minor at sympy/matrices/matrixbase.py:3357
```

- 只展示点名目标的实现。未点名邻居提供位置、可用的签名和调用现场。概览按方向和关系组最多扫描 20 条，通常显示 5 个邻居，Owner 最多 1 个。重复调用行归组。已展示源码的调用行只保留位置。
- 关图仍可阅读索引源码，明确提示图不可用。不会自动建图。唯一实现跳转、未核实调用和定向两跳沿用 V2 的规则。无法确认源码与索引位置一致时只给可核查的信息。
- 整次返回最多 16,000 个 Unicode 字符，含标题、行号与省略提示。先为关系预留最多 3,000 字符，按需均分源码空间，短目标的余额转给其他目标。剩余空间再用于完整关系记录。源码从定义开始连续返回，标明截断处和续读行号，超长首行可能在行内截断。图关系和源码分别提示省略。
- V3-A 不接受 `focus`，不按问题自动补充邻居实现。下文的 4,000 字符和关图报错仅适用于旧版 V2。

### 冻结仓库功能验收

2026-12-11 的 20 次 MCP 请求覆盖 SymPy、Astropy、Requests、xarray、Conan、Pylint。相同请求通过 direct 回放，与 server 的返回逐项一致。30 段带行号的源码共 1,278 行，经冻结提交的 Git 源文件核对。首行从符号起始列开始。长类 `Mul` 与两个短函数同查时，长类显示第 91–412 行，提示从第 413 行继续，两个函数均完整返回。Requests 的 `extract_cookies_to_jar` 同时显示第 240 和 276 行，`merge_cookies` 显示第 241 行。

复核数据位于本地冻结包 `sweqa20-call-navigation-v1` 的 `explore-symbol-v3a` 目录。`verify.py` 用本地 MCP 服务保存请求与返回，`check_source.py` 核对行号和 Git 原文。xarray 首次读取会产生空 SQLite WAL，核验只允许相对冻结包新增的零字节 WAL，不忽略任何有内容的 WAL。本次验收后已移出新增的 SQLite 临时文件，按冻结包原始算法重新计算，六组提交、清单及索引哈希均匹配。未运行 Agent 或 Judge。

## V2｜关系概览与按行探索

用 `zg --server --stdio --mcp-toolset agent-explore` 启动。工具集仍然提供 search、locate 和 explore_symbol。模型只需给出绝对工作区 `root` 和起点 `symbol`。可选的 `file` 只限定起点，`relation` 省略时等同于 `overview`。

已经读到调用行时，可以直接用从 1 开始的行号查询。

```json
{"root":"/app","symbol":"sympy/matrices/matrices.py:88"}
```

冻结 SymPy 索引中，传入 `MatrixDeterminant.minor` 和上面的位置得到相同的结果。

```text
Overview of MatrixDeterminant::minor (sympy/matrices/matrices.py:87-88)
  owner MatrixDeterminant (sympy/matrices/matrices.py:47-108)
  calls _minor (sympy/matrices/determinant.py:970-1004) at sympy/matrices/matrices.py:88
```

### 如何选起点

- 符号名支持简单名称、`Class.method`、`Class::method` 和 `::name`。同名时可补限定名或用仓库相对路径 `file` 消歧。
- `路径:行号` 在同一份索引快照中选出包含该行的最内层符号，直接按实体 ID 查关系。第 88 行的起点是包含这行的 `minor`，行内调用的 `_minor` 属于下一跳。索引未刷新时，行号仍以索引版本为准。
- 多个并列符号覆盖同一行时，列出候选。没有符号覆盖时，提示检查路径和行号。拒绝绝对文件路径、越级路径、零行号，以及与位置冲突的 `file`。不按距离猜测附近符号。

### 如何读取结果

| 起点或意图 | 返回内容 |
|---|---|
| 函数、方法的默认概览 | 所属符号（若有）、直接调用者和被调用者，附定义范围和可用的调用位置 |
| 类、接口、枚举、模块的默认概览 | 所属符号（若有）、直接父类型与子类型、实现关系和直接成员 |
| 查看具体调用 | 传 `callers` 或 `callees`，沿指定方向最多两跳，附可用的调用行源码 |
| 只看一类结构关系 | 传 `members`、`supertypes` 或 `subtypes`，最多 20 条直接关系 |

概览每组最多扫描 20 条可见关系，重复调用同一目标只展示一次。每组最多返回 5 个邻居，所属符号最多 1 个。入向、出向分别限量，总输出沿用 4,000 字符上限，超限标记截断。只沿已解析的图关系展开。空结果不能排除动态调用。关图时返回图不可用错误，查询不触发建图。

V2 已同步 MCP 工具描述、会话提示和安装指引。冻结的 SymPy、Conan、Astropy、Pylint 四个仓库均验证了按名和按行查询，21 条 MCP 请求的 direct 与 server 返回一致。仅做功能验证。下方 V1 的调用率和 Judge 分数不能用于判断 V2 的效果。

### V2 增补｜未解析调用和声明跳转

这两项只改变 Explore 的证据展示。无需新增参数、重建索引或调整 Search。下列样例均来自 2026-12-11 冻结索引，已将工作区根路径简写为 `/app`。

**SymPy:38**　只知道调用表达式时，可以把它当作源码线索。对 `overview` 和 `callees`，只检查起点函数自己的 pending 调用，在已解析关系之后单列。反查调用者时没有可靠目标，不能反向推导。候选定义不参与任何一跳遍历。

```json
{"root":"/app","symbol":"MatrixDeprecated.minorEntry","relation":"callees"}
```

```text
Callees of MatrixDeprecated::minorEntry — sympy/matrices/matrices.py:675
No resolved calls in this direction in the index.
Unresolved calls (targets unverified)
  sympy/matrices/matrices.py:676:16  return self.minor(i, j, method=method)
    Possible definition: MatrixDeterminant::minor (sympy/matrices/matrices.py:87-88)
    Possible definition: MatrixBase::minor (sympy/matrices/matrixbase.py:3356-3357)
```

- 每次最多检查 32 条 pending 调用。仅展示能在已索引源码中核对的带接收者调用或直接 return 转发调用。优先直接转发，其次是 self、this、cls、super 等接收者。按接收者、名称、参数个数去重，最多 3 条。
- 有已记录的候选集合时只在集合内筛选，否则查索引中的同名实体。最多检查 32 个匹配，过滤语言不兼容、已知参数个数不符、无函数体等结果，优先同一所属类型、同文件、同目录，最多给 2 个可能定义。该规则可能漏掉默认参数、变长参数等情况。缺少候选时仍可核对调用行。
- 这个例子不能证明 `MatrixDeprecated` 的动态分派目标。作为对照，`MatrixBase.minorEntry` 的两跳已解析，仍能返回 `MatrixBase.minor → _minor`。

**Astropy:38**　通过头文件行号或 `symbol` 加 `file` 选定声明后，在同一索引快照中跨文件寻找实现。检查名称、作用域、类型、语言、内部链接限制和规范化的参数类型。只在唯一匹配时跳转。没有匹配、存在多个实现或候选扫描不完整时保留声明，说明没有跳转。仅凭这些静态证据不能断定运行时链接的是哪个版本。

```json
{"root":"/app","symbol":"astropy/wcs/include/astropy_wcs/sip.h:114"}
```

```text
Overview
Declaration: sip_pix2deltas (astropy/wcs/include/astropy_wcs/sip.h:113-119)
Implementation: sip_pix2deltas (astropy/wcs/src/sip.c:261-279)
  called by pipeline_pix2foc (astropy/wcs/src/pipeline.c:174-271) at astropy/wcs/src/pipeline.c:247
  called by sip_pix2foc (astropy/wcs/src/sip.c:301-316) at astropy/wcs/src/sip.c:315
  calls sip_compute (astropy/wcs/src/sip.c:183-259) at astropy/wcs/src/sip.c:273
```

声明跳转不占用调用深度。用 `pipeline.h:98` 查询 `callees` 仍可看到 `pipeline_pix2foc → sip_pix2deltas → sip_compute`。确认坐标平移需要继续阅读 `sip.c:228–229`。

冻结包内 `explore-symbol-v2-p0/captures.json` 保存 22 条 MCP 请求和返回，`verification.json` 记录二进制及冻结索引哈希。direct 回放与 server 的 22 条返回逐条相同，验证前后索引哈希一致。可在本机仓库根目录运行该目录的 `verify.py` 复查冻结样例。本次只做功能验证。

## V1 接口与历史实验

`zg --server --stdio --mcp-toolset agent-explore` exposes indexed search, definition lookup, and `zvec_grep_explore_symbol`. The tool accepts an absolute workspace `root`, a known `symbol`, a `relation`, and an optional exact repository-relative `file` to disambiguate the starting symbol.

| Relation | Query | Evidence returned |
| --- | --- | --- |
| `callers` / `callees` | Follow resolved calls up to two hops in one direction | Caller and callee, actual call-site location, and available indexed source line |
| `members` | Follow outgoing `Contains` edges one hop | Member name and definition range |
| `supertypes` | Follow outgoing `Extends` and `Implements` edges one hop | Base types and explicitly implemented types with definition ranges |
| `subtypes` | Follow incoming `Extends` and `Implements` edges one hop | Direct subtypes and explicit implementing types with definition ranges |

The call modes share the existing call path query and renderer. Structure modes share the symbol matching and graph reads used by `locate`. The structure query and each call path read use one index snapshot. The structure modes read at most 20 edges. Both renderers cap text at 4,000 Unicode characters and mark omitted records. A graph index is required for relationships. Definition lookup is also available with graph indexing off.

Use search to identify the starting symbol. Use locate for the definition of a known symbol. Use explore when its relationship would identify which source to inspect next. Read the cited source if the answer depends on an argument, branch, or runtime dispatch.

### Small paired evaluation

| Case | Historical motivation | Frozen function check |
| --- | --- | --- |
| `astropy:38` | The graph-enabled acquisition comparison averaged 47/100. None of the three graph-arm runs read the C coordinate shift. | `pipeline_pix2foc → sip_pix2deltas → sip_compute`. The shift itself requires reading `astropy/wcs/src/sip.c:228–229`. |
| `sympy:38` | Three old-format runs scored 82, 33, and 31. The two low-scoring runs never read the core operation. | `MatrixDeterminant.minor → _minor` returns the relevant implementation location. The frozen graph has no resolved outgoing call for `MatrixDeprecated.minorEntry`. |
| `conan:1` | The earlier search-only profile averaged 90.8/100. This case checks type navigation with little headroom on Judge score. | `AuthorizationHeader` returns the two direct subtypes. `HttpBasicAuthentication` returns the base class and the member range for `parse_authorization_value`. |

The two arms share one binary, the same Hybrid search and locate routes, native literal grep and source reads, the original question, the same prompt, and the frozen index. Graph reranking is off. The control exposes `zvec_grep_traverse_calls`. The experiment exposes `zvec_grep_explore_symbol`, which changes the name, description, and supported relations together. Two pairs per case alternate arm order. Both answer and Judge use the pinned qwen4-max deployment. The runner uses the SWE-QA reference Judge and real MCP in a direct tool loop. It uses a fixed limit of ten source-tool requests and pairs results from this harness.

Start by comparing whether the agent read the key source, whether it stated the corresponding fact, where the evidence first appeared, and how many tools and tokens it consumed. Read Judge scores alongside those facts. For a skipped relationship call, check whether the start symbol was visible. For a call that returns no edge, check index coverage. For a correct edge followed by an incomplete answer, check whether the tool output included the fact or only a location.

The evaluation runner is in `knowledge/research/experiments/explore-symbol-v1/evaluate.py`. It verifies commit IDs and hashes each frozen manifest and index before the run. It records the model-visible tool catalogs and saves candidates independently of Judge results. The model relay can reuse the credential on the evaluation machine over SSH. The key stays on that machine.

### 结果

2026-12-11 完成 3 题 × 2 对，共 12 次有效答题和评分。macOS 上运行真实 MCP 和冻结的 SWE-QA20 仓库，模型请求经 SSH 交给原评测机上的 qwen4-max 部署。两组使用同一份代码和索引。评测前后核对了整个索引和 manifest 的哈希。一次 SymPy 对照组尝试在工具预算用尽后仍请求工具，没有产生答卷。修复收尾处理后仅补跑 SymPy 的缺失配对，保留已完成的 10 次。最终计入的 12 次都在正常收尾时给出答案。

| 题目 | 旧调用工具 Judge | Explore Symbol Judge | 逐对差值 |
| --- | --- | --- | --- |
| Astropy `astropy:38` | 43、72 | 86、51 | +43、−21 |
| SymPy `sympy:38` | 28、72 | 35、35 | +7、−37 |
| Conan `conan:1` | 93、92 | 96、93 | +3、+1 |
| 均值 | 66.7 | 66.0 | −0.7 |

| 行为或用量 | 旧调用工具 | Explore Symbol |
| --- | --- | --- |
| 使用调用路径或结构探索的试验 | 0/6 | 0/6 |
| 总工具调用 | 40 | 39 |
| Search / grep / read / locate | 6 / 16 / 18 / 0 | 6 / 15 / 17 / 1 |
| 答题输入 token | 197,135 | 189,077 |
| 其中未缓存输入 token | 53,775 | 57,237 |
| 答题输出 token | 10,712 | 10,906 |
| Judge 输入 / 输出 token | 9,937 / 1,402 | 10,656 / 1,223 |

用量只统计 12 次已完成试验。总输入下降约 4%，未缓存输入增加约 6%，工具总调用差 1 次。这个样本无法支持答题质量或成本收益。

### 逐题核对

- **Astropy**。有三次首轮结果已经展示 `pipeline_pix2foc`，模型仍未查询调用关系。两组各有一次在第 4 个工具操作通过 `grep crpix` 找到 `sip.c:228–229`，并在第 5 步读入相邻代码。对照组的读取止于第 260 行。实验组还读到第 273 行 `sip_pix2deltas` 转发到 `sip_compute` 的源码。其余两次围绕 Python 的 `SIP.evaluate` 作答。预检能返回从 `pipeline_pix2foc` 到 `sip_compute` 的调用路径。
- **SymPy**。四次都读到了 `MatrixDeterminant.minor` 向 `_minor` 转发的那行。只有拿到 72 分的对照组进一步读到了旧入口 `MatrixDeprecated.minorEntry`，也查到了 `_minor` 的定义位置，最后仍未读取 `determinant.py:1004`。其他三次主要沿 `det`、`_det` 或 `_mat` 作答。实际上从已看到的 `MatrixDeterminant.minor` 出发可以找到 `_minor`。反过来从旧入口查，索引没有解析 `self.minor()` 这条边。
- **Conan**。两组都在第 4 次工具操作之前看到子类解析和基类 `apply` 的实现，之后的差异主要是有没有继续核查注册位置。预检能通过 `subtypes` 找到 Basic 和 JWT 子类，通过 `members` 给出 Basic 解析函数的行范围。所有答题轨迹均通过 Search、grep、read 获取证据。

### V1 实验后的备选方向

保留 `agent-explore` 作为独立工具集。下一轮优先测模型没有主动用图时，**提供一条可读的、已经解析的关系能否改变它接着读哪里**。在未参与本轮挑题的题目中，用冻结索引找确有关键跨文件证据的题。对同一份检索输出配对，实验组只补从真实命中符号出发的一条已解析关系路径，附边类型和源码位置。主指标是首次读到关键源码的步骤和关键事实覆盖。保留 Judge、工具调用和未缓存 token，并计录无关路径是否引起额外读取。遇到 SymPy 这样的未解析分派时，把图缺边和模型跳过证据分开统计。

原始数据位于本地评测包的 `explore-symbol-v1` 子目录。`preflight.json` 记录了冻结输入、真实关系和模型收到的工具目录。`report.json` 包含 12 次评测的逐轮工具输出、答案和 Judge。
