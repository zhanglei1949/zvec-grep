# SWE-QA20 的 agent 什么时候能从调用图受益

2026-12-09。复用了两批真实 agent 运行，并在本地冻结仓库上重新查询 callers/callees。第一批回答“开放工具后发生了什么”，第二批回答“无图轨迹里原本有哪些机会”。两批的 ZG 版本和提示配置不同，不能相减。此次新增的是关系查询和轨迹分析，agent 回答和评分均沿用归档。

## 已做过的端到端工具对照

11 月的 ZG 提交为 c20f3bb。GLM-5.2 在同一套 20 题上运行，每种条件 60 次，每题 3 次，搜索参数由 agent 自选。四组共 240 次；在同一种提示下比较只增减 callers/callees 的两组。下表“使用”以一次 agent 运行为单位。成本为整段 agent 调查。

| 提示 | 平均评分，关 → 开 | 总输入 token 变化 | 未缓存输入变化 | 使用关系工具 |
|---|---:|---:|---:|---:|
| 无专项指引 | 87.73 → 84.87 | +3.1% | −8.0% | 4/60 |
| 有专项指引 | 84.90 → 82.40 | −26.9% | −29.4% | 59/60 |

无指引组归档按未舍入均分算出的差值为 −2.87 分。有指引时耗时缩短 22.7%，SymPy、Xarray 的三题贡献 86.6% 的输入节省。无指引对照含一次 600 秒搜索超时。对 240 份答复已有源码复核，原模型评分不等同于独立事实裁定。[原始实验和复核](/path/to/local-user/code/github/SWE-QA-Bench/evaluation/qa20_factorial_c20f3bb/report.md)

本次按实际调用步序重新检查。只把先前结果中完整限定名与后续关系查询相同、且后续步骤严格较晚的调用计为追问。无指引组 0/60；有指引组 6/60，覆盖五题。其中两次第二问返回零条边，一次沿相反方向回到刚查过的符号。Pylint 的两次运行确实向上游追到了新的调用者。一个触发样本内可以从不同查询命中同一后续查询；六次按 trial 去重。即使符号吻合，也不能由此判定模型因上一条返回才发起下一问。[逐次追问](/path/to/local-user/Documents/graph_rerank/agent-navigation-audit/observed-followups.json)

## 100 份无图回答里的机会

12 月 1 日归档来自 hk-g8a-2-zl 的 sweqa-nograph-r1-20261201T015618Z-LTTs，ZG 提交 8c125dc4。取 zvec-grep profile 全部 20 题 × 5 次，沿用逐 trial 原评分，各题等权平均 83.81。全部 100 条的索引关闭建图、搜索关闭图增强，子会话没有工具调用。工具日志仍记录 4 个 trial 发出共 6 次 callers 请求，轨迹里没有关联的调用结果。这是“没有可用图证据”的基线；严格隐藏工具的效果以上一节实验为准。

用本地已有的实验二进制在对应题目的冻结仓库执行只读关系查询。已逐题核对 Git HEAD 与全部参考实体的文件哈希。只把带文件、源码行号的实际工具返回视为已展示证据。查询参数、模型回复和参考答案都不作为已见起点。对于多行标注，须在对应文件的对应行号见到全部非空原文才算已完整展示；行可来自多次返回。源码以 read、grep 和 zg_search 的带行号文本为准。普通 bash 输出、同义描述及模型自行理解不在此计数中。

| 诊断方法 | 当时有路径通向尚未完整展示的标注实体 | 其中目标证据到基线结束仍未完整展示 |
|---|---:|---:|
| 在全程实际展示过的定义中找一跳路径 | 52/100 次，13/20 题 | 32/100 次，12/20 题 |
| 从首个 ZG 搜索的前三项和前三次源码读取中各自首个可识别定义出发，试一至两跳 | 14/100 次，5/20 题 | 7/100 次，3/20 题 |

第一行用参考实体反查邻居，和先前可见的定义求交集，再从该定义正向执行对应的 callers 或 callees，验证真实接口确实返回目标。它描述可验证的机会，线上 agent 如何选中那个起点仍待测。第二行只用首搜前三项里的具名项，以及前三次 read 各自的首个 Python 定义。两种方向独立走，每个起点第一跳查最多 20 条，第二跳只跟进每个方向的前三个不同邻居，并保持方向一致。两行起点与搜索范围都不同，不能将差值全部归因于选点。两者都要求文件、名称和定义行对齐。受结果截断、解析覆盖和标注不全影响，零表示本规则没发现匹配。636 个去重关系请求中 4 个因符号匹配定义过多被拒绝，按无法验证处理。

32 次中有 19 次原评分已达 90 分。返回参考定义只能给 agent 一个可读位置，不证明问题答错、事实遗漏或图能涨分。对全部 20 题均保留原始记录。[逐题结果与观察](/path/to/local-user/Documents/graph_rerank/agent-navigation-audit/cases.md) · [逐 trial 的真实起点、步号和验证路径](/path/to/local-user/Documents/graph_rerank/agent-navigation-audit/navigation.json)

## 三个能区分机制的例子

- **SymPy 38，可能补到影响正确性的证据。** 五次工具返回都展示了 MatrixDeterminant.minor 转调 _minor 的证据行。23、28、29 分的三次未完整展示 _minor 的标注实现片段；80、88 分的两次读到了。23 分的回答选择了真实的 berkowitz_det → det → _det 路径，偏离参考入口。实查 MatrixDeterminant.minor 的 callees 返回 determinant.py:970 的 _minor，调用点在 matrices.py:88。对 MatrixDeprecated.minorEntry 查询则没有已解析调用边。旧有指引实验还表明，若从 det 开始，关系工具会协助追踪另一条真实路径。关键变量是起点选择及随后是否核对题目所指的计算。
- **Pylint 9，先要从样例走到检查器。** 五次都打开样例。三次一次搜索加一次读样例后结束，得 23、65、79 分。23 分的回答断言类作用域被跳过，与该题指定的类属性绑定冲突。85、96 分的两次都继续读 variables.py；96 分的第 6 步已出现 _should_node_be_skipped 的标注片段，第 7、9 步又各 grep 一次找辅助方法。实查该方法的 callees 同时返回 _ignore_class_scope 和 _defined_in_function_definition，带两个调用点。此处有省去定位步骤的机会；三个早停样本能否找到检查器起点是另一个问题。
- **Xarray 32，能找到下一站，仍可能解释错。** 11 月有指引开放工具的第 2 次运行从 Coordinates.update 的返回里找到 merge_coords，下一步就去读；本地版本也从 coordinates.py:591 定位到 merge.py:585。那轮四组的 12 份答案都把包装对象、更新坐标等行为过度解释为反复完整物化大数组。调用图能说明走到哪段代码，性能结论还需检查实际分配和触发计算的条件。[既有答案与源码核对](/path/to/local-user/code/github/SWE-QA-Bench/evaluation/qa20_factorial_c20f3bb/source-review-conclusions.md)

## 下一项端到端比较（拟议协议）

**要验证的问题。** 同一个 agent 可以在两组中沿调用关系任意追问。实验要测的是，把一至两跳调用路径和调用语句放在一次返回中，是否能让最终答案多答对关键事实，或在同等质量下少用资源。首轮比较整个工具设计。第二跳、代码片段和接口数量各自贡献多少，需另作消融。

### 两组工具

| 项目 | A · 现有接口 | B · 路径接口 |
|---|---|---|
| 暴露给模型的关系工具 | 原版 callers、callees | 一个实验接口 traverse_calls，取代前两者 |
| agent 的选择 | 自选符号和方向，每次一跳，可连续查 | 自选符号和方向，一次自动查一至两跳，可从返回的符号继续查 |
| 返回 | 沿用原格式，对端定义及可用的调用点文件、行列 | 先列直接关系，再按分支轮流给出第二层，每条边附定义位置、调用点和可用源码 |
| 共同条件 | 同一构建、任务提交、启用图索引的同一份快照、同一无图增强的 Hybrid 搜索、同一读取及原生工具、模型快照、采样、上下文和整题执行预算 | 同左 |

两组都从仓库图查已解析的 calls 边，可以走出首次搜索池。任务提示中用相同的一句话说明“需要确认谁调用谁时，可以使用关系查询，并按需读源码”。名称和参数留在各自的工具说明中。自然语言题目不透露起点，agent 可从搜索、读源码、题干或其他工具发现符号，也可直接回答。记录实际下发的工具定义，检查主会话和子会话是否一致。预算作用于整个任务，不给任何一组保留额外的关系调用额度。

### 调用路径工具 v1

**接口设计的来源。** `traverse_calls` 是 ZG 实验工具的简称。开源 MCP 系统 codebase-memory-mcp 的 `trace_path`（别名 `trace_call_path`）是最接近的公开接口：从具名函数出发，选择方向和深度，一次获取调用关系。LocAgent 的 `TraverseGraph` 提供更通用的先例，接受起点、方向、深度以及实体和关系类型过滤，按起点返回局部子图；其开源 `explore_tree_structure` 允许用文件路径和限定符号名指定实体。ZG 首轮把关系类型固定为调用，以便与已有工具公平比较。[codebase-memory-mcp 工具文档](https://github.com/DeusData/codebase-memory-mcp#querying) · [LocAgent 的工具实现](https://github.com/gersteinlab/LocAgent/blob/master/plugins/location_tools/repo_ops/repo_ops.py) · [LocAgent 论文附录 A.1.2](https://aclanthology.org/2025.acl-long.426.pdf#page=13)

**结果语义。** LSP Call Hierarchy 区分定义位置和调用发生的位置，并允许同一对符号有多个调用范围。ZG 应保留这种区别；如果显示预算只容得下一处，其他位置须标记为省略。CodeGraph 的 `codegraph_explore` 提供在同一结果中呈现调用路径和带行号源码的先例。给每条边附一行源码、限制第二层分支和响应字符数都是本实验的设计选择。下文的 20 沿用 ZG 单跳接口默认值，3、6、4,000 和 160 均为待验证的工程初值。[LSP 3.17 Call Hierarchy](https://github.com/microsoft/language-server-protocol/blob/gh-pages/_specifications/lsp/3.17/language/callHierarchy.md) · [CodeGraph MCP 文档](https://github.com/colbymchenry/codegraph/blob/main/site/src/content/docs/reference/mcp-server.md)

通过 Rust 版 `zg --server --stdio --mcp-toolset agent-paths` 启用。该工具集仅开放 `zvec_grep_search` 和 `zvec_grep_traverse_calls`。前者用来找符号，后者用来回答已知符号的调用关系。已有图索引即可查询。需要多个工具集同时运行时，为实验服务指定独立的 `--home` 和回环 `--listen` 地址。

在 MCP 客户端执行一次 `tools/call`，将 `root` 换成已启用图索引的仓库绝对路径。

```json
{
  "name": "zvec_grep_traverse_calls",
  "arguments": {
    "root": "/absolute/path/to/pylint",
    "symbol": "VariablesChecker._ignore_class_scope",
    "direction": "callers"
  }
}
```

- **起点。** 三个必填参数为 `root`、`symbol`、`direction`。支持 `Class.method`、`Class::method` 和 `::name`。同名时工具列出定义地点，可用限定名或可选的 `file` 重试。`file` 是仓库相对路径，按字面匹配，只限定起点。符号无匹配时返回可用的拼写建议。
- **遍历。** 在同一个索引读快照中先查直接关系，再按第一跳的实体 ID 查同方向第二跳。第一层按现有单跳顺序取前 20 个调用点。在前三个不同且可定位的非起点邻居中，每个最多考察 20 个调用点。三个分支轮流各出一条，第二层合计最多 6 条。递归边可见，回到当前路径已有节点即停止。两条路径若汇入同一符号，分别保留各自真实的入边。
- **阅读。** 箭头左边是调用方，右边是被调用方。括号中是定义位置，下一行是调用方的文件、行、一基字节列和可用源码。同一对符号归组，保持首次出现的顺序，优先展示有可靠源码的位置，其次展示有行号的位置，并标明额外看到的调用位置数。同等条件下保留最早的一条。源码取自该快照的调用方实体，过长时围绕调用列取最多 160 个 Unicode 字符。缺失源码或位置时显示已有证据。整次返回最多 4,000 个 Unicode 字符，优先直接关系，按完整记录截断。
- **结果含义。** `No resolved calls` 表示找到了起点，但这个方向没有已解析调用。`Ambiguous` 表示有多个起点。`Truncated` 表示展开或展示达到了预算，仍可指定一个已返回的符号继续查询。缺索引或图未启用时返回错误，工具本身只读。

**冻结仓库验收。** Pylint 的一次 `callers` 返回 `_should_node_be_skipped → _ignore_class_scope`（`variables.py:1763:40`）和 `_undefined_and_used_before_checker → _should_node_be_skipped`（`:1711:16`），两条源码分别显示短路条件和调用参数。SymPy 的 `MatrixDeterminant.minor` 在 `matrices.py:88:16` 调用 `_minor`，定义在 `determinant.py:970`。`MatrixDeprecated.minorEntry` 有定义，索引没有已解析的出边。请求、完整 MCP 返回、仓库提交和旧单跳命令输出见[验收记录](assets/traverse-calls-v1.json)。

### 符号定位工具 `locate` v1（设计草案）

`locate` 返回已知符号的定义位置、直接所属容器和直接类型关系。MCP 工具名拟为 `zvec_grep_locate`，CLI 对应 `zg --locate <symbol> [root] [--file <path>]`。CLI、MCP、direct 和 server 共用查找逻辑和结果语义。此节为接口草案，当前 A/B 对照沿用各自的调用工具。

| 参数 | 必填 | 行为 |
| --- | --- | --- |
| `root` | MCP 必填 | 工作区绝对路径，沿用现有关系查询约定 |
| `symbol` | 是 | 精确符号名，支持 `Class.method`、`Class::method` 和 `::name` |
| `file` | 否 | 仓库相对的精确定义文件路径，用于同名消歧。相关类型可以位于其他文件 |

```json
{
  "name": "zvec_grep_locate",
  "arguments": {
    "root": "/absolute/path/to/pylint",
    "symbol": "VariablesChecker._should_node_be_skipped",
    "file": "pylint/checkers/variables.py"
  }
}
```

返回可读短文本。每条位置使用仓库相对路径和一基行号，符号名可以直接复用于后续查询。上例的拟议返回如下。

```text
Definition
  VariablesChecker::_should_node_be_skipped
  pylint/checkers/variables.py:1746

Owner
  VariablesChecker
  pylint/checkers/variables.py:1200
```

命中类型时，在定义和所属容器之后按需列出 `Base types`、`Derived types`、`Implemented interfaces`、`Implementing types`。每项给出对端限定名、定义位置，以及可用的继承或实现语句位置。下面用示意符号说明关系与位置的写法。

```text
Definition
  Store
  src/Store.java:8

Implementing types
  FileStore implements Store
    Definition: src/FileStore.java:12
    Clause: src/FileStore.java:12
```

- 唯一匹配时先显示定义，同时保留可用的声明位置。只有声明时标为 `Declaration`。
- 有多个起点时列出限定名、文件和定义行，提示用限定名或 `file` 重试。同文件内仍有重载时保留各位置供读源码。起点有歧义时等消歧后再查图。
- 未找到符号时沿用现有建议逻辑。没有工作区索引时说明索引不可用。
- 图关闭或关系读取失败时保留定义位置，并说明图关系不可用。类型图可读但查不到边时，说明索引中没有已解析的直接类型关系。普通方法仅展示定义和可用的所属容器。

#### 复用索引和关系边

先用现有符号匹配、精确文件过滤和定义位置读取确定起点，再按实体 ID 读关系。复用 `prefer_definitions` 的声明判断来排序，保留声明记录。当前关系入口在图关闭时会提前报错，`locate` 需要先取得符号结果，再在同一个索引读快照中按需补图。 [符号匹配](../../rust/crates/zg-engine/src/pipelines/relationships/pipeline.rs#L366) · [声明判断](../../rust/crates/zg-engine/src/pipelines/relationships/pipeline.rs#L179) · [关系读取入口](../../rust/crates/zg-engine/src/pipelines/relationships/service.rs#L81)

| 边 | 查询方向 | 返回含义 |
| --- | --- | --- |
| `contains` | 沿起点入边查直接父节点 | 类或函数等直接容器。父节点是文件时，定义路径已经表达归属 |
| `extends` | 以类型为起点查出边和入边 | 边从派生类型指向父类型。出边显示直接父类型，入边显示直接派生类型 |
| `implements` | 以类型为起点查出边和入边 | 边从显式实现类型指向接口。出边显示实现的接口，入边显示其直接实现类型 |

只展示索引已解析且端点可见的直接关系。类型实现覆盖取决于各语言已索引的显式关系。容器归属和类型关系用于定位代码，方法覆写、运行时分派和词法名称绑定需要各自的解析证据。 [边类型](../../rust/crates/zg-engine/src/domain/graph.rs#L35) · [边方向与已解析过滤](../../rust/crates/zg-engine/src/storage/graph/reader.rs#L24)

#### 和 `traverse_calls` 配合

- 符号还未知时用 `search`。已知符号、想找定义、所属类或直接类型实现时用 `locate`。拿到位置后可按需读源码。
- 需要追调用点时，把 `locate` 返回的限定名传给 `traverse_calls`，有同名时一并传 `file`。沿用 `callers` 或 `callees` 选择方向。搜索结果已经给出唯一符号时可以直接查调用链。
- 在 `pylint:9` 中，`locate` 给出 `_should_node_be_skipped` 的定义位置 `variables.py:1746`。要知道谁传入 `i == start_index`，对同一符号查 `callers`，得到 `:1711` 的调用点。随后可读 `:1763` 附近的条件，核对这份实参何时影响作用域检查。 [Pylint 调用路径样例](assets/traverse-calls-v1.json)

### 本轮 A/B 预检与评分冻结（2026-12-09）

A 使用 `agent`，B 使用 `agent-paths`。两组复用 SWE-QA 的 Harbor 命令生成器、OpenCode 1.18.4 适配器和会话用量采集。共用的路由说明放在 OpenCode 的 `instructions` 文件中，20 道题保留原文。两个配置都使用 `custom-openai/glm-5.2`、温度 0、相同采样参数及每题 1,800 秒预算。原生工具和子会话设置相同。允许混合查询附带 FTS/vector 子查询，纯单路搜索会提示补充混合查询。共用转发器固定 `ZG_GRAPH_RERANK=off`、`autoUpdate=false` 和 `freshness=eventual`。每个任务从同一只读种子复制自己的索引，模型缓存和种子均已封存。每题 5 个配对，100 对中各有 50 对先运行 A 或 B。

**提示和工具实际送达。** 用隔离的本地模拟响应器接收真实 OpenCode 请求，分别触发 build、explore 和 general。三种会话均收到各自的完整工具定义和同一公共路由说明；两组的 search 定义一致。OpenCode 没有在这些请求的系统消息中逐字转发 `initialize.instructions`。首版只把公共指引附在用户题面，两个子会话均未收到；移入宿主指引后复测通过。实际从冻结种子装载 Pylint，并从 OpenCode 调用各组关系工具，验证 `variables.py:1763` 出现在可导出的调用结果里。用量继续按根和子会话统计，`call-evidence.json` 另存每次工具调用的会话、时间、参数及返回，供回答评分之后归因。以上均为合成协议请求，模型作答次数为 0。

**评分冻结。** 20 题每题 4 项主事实，判定依据为这 11 个仓库的固定提交。复用既有 20 题源码核查清单，对照 Git 内容核验 74 段代码的范围及摘要。修正 `conan:1` 的两段越过文件末尾的旧行号。为两道 Streamlink 题、`django:32` 和 `astropy:38` 加入可接受的替代解释；四项评分在同一条解释路径上计算。Pylint 的条件判断可以用等价表述；工具名、调用次数和复述源码不单独给分。此次冻结未做新的独立双人评审。

[逐题盲评表](/path/to/local-user/Documents/graph_rerank/sweqa20-call-navigation-v1/scoring.md) · [带源码摘要的评分定义](experiments/call-navigation-v1/rubric.json) · [A 配置](/path/to/local-user/Documents/graph_rerank/sweqa20-call-navigation-v1/agent.opencode.json) · [B 配置](/path/to/local-user/Documents/graph_rerank/sweqa20-call-navigation-v1/agent-paths.opencode.json) · [实际 MCP 与模型请求中的工具清单](/path/to/local-user/Documents/graph_rerank/sweqa20-call-navigation-v1/wire.json) · [冻结清单](/path/to/local-user/Documents/graph_rerank/sweqa20-call-navigation-v1/freeze.json) · [配对检查](/path/to/local-user/Documents/graph_rerank/sweqa20-call-navigation-v1/checks.json)

**复查。** 在仓库根目录执行以下命令，复用已有包环境。第一条以空目录为目标，生成逐题运行参数、盲评表和只读索引副本。第二条需要支持本机回环通信，全程由脚本模拟模型响应。第三条检查配对、配置、工具定义和冻结摘要。

```bash
py=benchmarks/swe-qa-bench/.venv/bin/python
exp=knowledge/research/experiments/call-navigation-v1
"$py" "$exp/prepare.py" --corpus "$corpus" --output "$output"
"$py" "$exp/preflight.py" --output "$output" --zg "$zg_binary" --opencode "$opencode_1_18_4" --root "$corpus/pylint-dev__pylint"
"$py" "$exp/verify.py" "$output"
"$py" -B -m unittest discover -s "$exp" -v
```

预检按作业核对数据集、题目和实际引用的挂载，重新计算索引、manifest、模型缓存和实验脚本摘要。每组都须有 build、explore 和 general 的完整工具定义与公共指引记录。MCP 请求超时会结束探针并报告所在组与方法。正式作业的 `call-evidence-status.json` 单独记录调用证据的导出结果和耗时。导出失败保留原作答结果或异常，统计作答耗时时扣除该次导出。

本次实际核验的平台为 macOS arm64。正式 Harbor 作业使用 Linux amd64 和同一份 `ZG_NAV_RUNTIME`（含 `bin/zg` 及其运行库），执行前须在执行机固定该产物的摘要和模型部署，核验容器中的索引及工具注册。生成的 `jobs.jsonl` 每行包含一个任务的完整 Harbor 参数，顺序就是配对执行顺序。宿主运行环境提供 `SWE_QA_MODEL_BASE_URL` 和 `OPENAI_API_KEY`；评分表与报告均在任务挂载之外。

### 运行批次

1. **离线验收。** 用已有轨迹覆盖真实二跳、单跳已经足够、空边、同名定义、高出度截断和循环。在同一索引上逐条核验 B 的边、方向、调用位置和片段；未截断的一跳单起点用例与 A 的对应结果核对。对直接调用和服务模式复用同一查询实现。另用 MCP 实际投递一次工具定义和结果，核验模型侧看得到的内容。失败先修正确性。
2. **首轮端到端。** SWE-QA20 全 20 题，A/B 各题各 5 次，共 200 次。每个题目和重复号形成一个区组，交错并随机化组内顺序；独立会话、同样的索引预热及缓存策略。若执行器支持可复现种子则配对；即使种子相同也将模型运行视为有噪声。先看这一轮的轨迹，不把 5 次重复当作 5 道新题。正式开发集复测可沿用 3 轮 × 5 次，首轮计入，共 600 次。修接口或改参数之后重新标记版本，旧轮不得并入。
3. **冻结后验证。** 预先选好开发集之外的仓库和题目，按仓库隔离，包含需要跨函数追踪和单文件即可回答的问题。运行前封存题目、关键事实清单、可接受替代实现和评分规则。按相同模型预算做配对。正式结论基于该组独立数据。若目标扩到修复任务，需另用测试通过率判定修复成功；本轮只测问答。

### 计分、归因与是否继续

**主结果**为最终回答的关键事实覆盖率。每题预先列出可按源码判定的必要事实，盲评每项为 1（正确完整）、0.5（正确但不完整）或 0（遗漏或错误）。允许源码支持的等价答案。以必要事实数归一到 0–100，再先在题内平均、最后对题等权。另列造成实质误解的错误断言率，防止答得更长占便宜。以随机顺序、隐藏组别的最终答案和冻结源码评分；分歧复核，模型原有 judge 分并列作为历史参照。所有题均入主表；超时或预算耗尽无有效答案记 0，基础设施失败保留日志、按共同重试策略处理，列出未配对项和最坏情形敏感性。高分差和高 token 样本均保留。

**成本**包括未缓存输入、缓存读取、输出 token、工具调用和端到端耗时，覆盖主会话和子会话。主要效率指标用未缓存输入 token；模型价格一致且账单可得时同时列实际费用。另列路径工具内发生的底层边查询数和工具耗时。报告全题配对差、逐题改善与退步、按仓库聚类的区间；少量仓库时再列逐仓结果和留一仓库敏感性。工具使用者的子集只作机制诊断。

**逐题归因。** 两组都记录首次有用起点出现的位置、实际选的起点和方向、到首段关键证据用了几步、接下来读了什么及答案中的对应事实。B 逐次记录起点、方向、实际返回的层数和截断标记。对第二层返回的调用点，先在此前可见的工具结果中核对它是否首次出现，再看后续阅读及最终答案是否用它解释了一个正确事实；分别记录“已展示”“已阅读”“用于作答”。只要提到符号名不算正确利用。对于疑似受益或受损的题，由审阅者复核原始工具消息和答复。对照问题包括：SymPy 是否选对入口，Pylint 是否少做重复定位，Xarray 是否避免依据调用关系推断内存分配，以及原本很快答对的 Conan 39 是否徒增调用。

**决策。** 建议运行前冻结质量容忍度 2 分（0–100 量表）和最小有意义的未缓存输入节省 10%；均为业务初值。正式留出集上优先看两种结果：质量增益的 95% 区间下界高于 0；或质量差的区间下界高于 −2 且未缓存输入相对节省的区间下界达到 10%。同时复核实质错误率、耗时和逐仓退步；存在集中、可复现的错误需修正后重验。若区间跨越界限，报告不确定。若 B 有信号，再固定 B 的名称、提示、源码片段和预算，仅把最大深度从 2 限为 1，并同步更新对外深度说明，量化允许第二跳的增量；如有必要，再固定深度检验调用行片段。若两组很少使用关系工具，先诊断起点、工具可见性及使用时机。所有结论区分端到端结果与人工选点的离线机会。
