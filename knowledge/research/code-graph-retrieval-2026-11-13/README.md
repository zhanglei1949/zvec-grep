# 代码图谱检索流程与 zg 融合查询参考

整理日期：2026 年 11 月 13 日。用途：将自然语言或符号输入转换为可定位的代码证据，为 zg 主查询链路接入调用图提供参考。

最直接的参考组合是：用 CodeGraph 的方式扩展候选并按图结构排序，用 GitNexus 的方式组织流程与符号结果，再返回带文件、行号和源码的证据。graphify 提供词表约束、种子选择和遍历边界的参考；codebase-memory-mcp 展示调用上下文如何进入检索表示；LocAgent 展示外围 LLM 如何多轮规划检索。

## 阅读入口

| 内容 | 阅读方式 |
| --- | --- |
| 浏览器阅读版 | [打开完整可视化文档](index.html) |
| 系统流程、实现与边界 | 本文各系统章节，内嵌静态流程图 |
| 可缩放、可查看源码定位的交互图 | 各图下方的“打开交互图”链接 |
| 固定版本、文件、符号与行号 | [源码索引](SOURCES.md) |
| 图的可编辑定义 | 本目录 `.archify/workflow-code-retrieval-20261113-094416/` 中的 JSON |

流程图中的箭头表示输入、控制或证据的流转，不代表测量耗时。实现流程图的节点附源码定位；候选方案图单独标明尚未实现。示例里的重试函数是假设案例，不是参考项目的实测搜索结果。

## 结论与对照

自然语言检索通常先将问题落到少量代码实体，再利用关系查找缺失证据。图主要有四种参与方式：扩展候选、辅助排序、组织结果、丰富索引表示。外围 Agent 还可以根据已返回的证据决定下一次查询。

| 系统与入口 | 找到起点 | 图参与的环节 | 是否在该入口融合 FTS 和向量 | 返回源码的方式 |
| --- | --- | --- | --- | --- |
| CodeGraph `codegraph_explore` | 名称、FTS、词干、名称分词词表、模糊匹配 | 双向扩展、局部 RWR、文件排序、命名符号路径 | 无向量召回；其 hybrid 指多个词法渠道 | 单次结果组装相关源码、文件位置和关系 |
| graphify `query` / `query_graph` | 核心按词法与 IDF 评分；Agent 技能可先按图词表改写 | 从种子 BFS/DFS，组织局部子图 | 无 embedding 和向量召回 | 返回节点、边及源码位置；函数体由调用方另取 |
| GitNexus MCP `query` | BM25 与查询 embedding | 按预计算 Process 聚合和排序；可选补链 | 是，主入口按符号身份做 RRF | 默认定位；`include_content` 可补源码预览 |
| GitNexus Web Chat | LLM 选择 search、Cypher、read 等工具 | 模型选择结构查询并循环收集证据 | search 子工具支持混合检索；多轮策略由 LLM 决定 | read 后由模型生成带引用的回答 |
| codebase-memory-mcp `search_graph` | BM25、结构条件或关键词数组向量检索 | 调用邻居名称进入建索引表示；结构结果可选连接信息 | 否，`query` 与 `semantic_query` 明确互斥 | 先返回符号身份，再 `get_code_snippet` |
| LocAgent | LLM 提取问题关键词、实体与行号线索 | 模型选择有类型、有方向的多跳探索 | 观察到的是实体/内容 BM25 与图工具的编排 | 搜索与实体读取返回代码；模型最终输出位置 |

这些机制并不要求把三类物理索引合并。对 zg 而言，关键是统一查询计划、实体身份、候选排序和证据输出。具体检索收益需要单独评测。

## 先理解几个概念

### 词法命中与 BM25

词法命中是根据文字联系找到代码。查询 `request retry` 可以匹配名称 `retryRequest`、注释中的 `retry failed requests`，也可以匹配函数签名或路径中的词。分词、词干和模糊匹配能放宽文字形式；不能据此假定支持任意同义表达或跨语言理解。

FTS（Full-Text Search）是全文检索能力；BM25 是常用的文字相关性评分算法。FTS 建立文字索引并找出候选，BM25 根据词频、词的稀有程度和内容长度等信号排序。FTS 可以采用其他评分方式。

“BM25＋向量”通常表示两路召回：一路是 FTS 召回并按 BM25 排序，另一路是向量相似度排序，然后融合两路排名。BM25 分数和向量分数没有天然相同的量纲；RRF 使用各路排名累计分数，避免直接比较原始分值。

### 图扩展与图重排

图扩展可以加入最初没有命中的代码；图重排则给候选增加结构相关性信号。它们可以组合，也可以分别使用。

假设代码中有以下调用关系，查询为 `request retry`：

```text
RequestHandler → retryRequest → computeBackoff

retryPreview（另一个模块，与上面的调用链没有连接）
```

词法或向量召回先定位 `RequestHandler`、`retryRequest`。图扩展可以发现 `computeBackoff`。图评分再利用这些节点的连接关系辅助排序；孤立文字命中仍可能有用，不能仅因缺少连接就一律删除。

CodeGraph 使用局部 Random Walk with Restart（RWR，带重启的随机游走）：初始质量分配给查询种子，沿选定关系传播，每轮将一部分质量重新分配回种子。这里的“随机游走”是数学模型，代码用确定性的数值迭代计算，未执行被检索程序。

```text
s(t+1) = (1 − α) × Pᵀ × s(t) + α × r

r：种子上的重启分布
P：候选子图中的转移关系
s：节点结构相关性
```

在所核对的 CodeGraph 版本中，α 为 0.25，执行 25 轮，选定边按无向邻接传播；没有邻居的节点保留其传播质量。节点得分汇总到文件，并结合明确命名对象、多词支持等规则排序，见源码索引 CG4、CG5。图分数不是“正确答案概率”。

### 按文件和调用路径组织源码

这属于结果选择和返回阶段。按文件组织，是合并同一文件内相邻或重叠的源码区间，减少重复；按调用路径组织，是展示代码之间的连接，并优先为关键函数体、调用点分配输出预算。它也会决定哪些片段能够留在最终结果中。

一个结果可以同时包含调用关系、定义位置、调用发生的位置和相应函数体。定义行与调用行需要分别表达。静态调用路径只说明索引记录的关系，不证明某次运行一定经过这些函数。

## CodeGraph

**核心思路：多渠道词法召回建立种子，扩展局部图，用结构联系重排，再组装源码。查询链路无需生成式 LLM。**

![CodeGraph 查询流程](assets/codegraph.svg)

[打开交互图](.archify/workflow-code-retrieval-20261113-094416/codegraph.html) · [源码索引 CG1 至 CG7](SOURCES.md#codegraph)

| 步骤 | 输入与处理 | 输出 | 实现定位 |
| --- | --- | --- | --- |
| 1 解析问题 | 提取 CamelCase、snake_case、限定名称；拆词、去常见词、生成词干；路径可固定文件 | 符号、普通查询词、文件锚点 | CG1 `extractSymbolsFromQuery`、`extractSearchTerms` |
| 2 召回种子 | 精确名称、FTS5 前缀、LIKE、模糊匹配；名称分词词表补充；同文件共现及多词命中加权 | 去重、排序后的种子节点 | CG2 `searchNodes`；CG3 `findRelevantContext` |
| 3 扩展图 | 从入口双向 BFS，并补充类型层次；按入口分摊预算，控制单文件占用 | 候选节点、边、roots | CG3；CG4 的 explore 调用参数 |
| 4 结构重排 | 在候选子图上传播种子相关性，将节点质量汇总为文件分数；保护命名文件和符号 | 文件顺序、中心文件、相关性过滤结果 | CG4 `computeGraphRelevance`；CG5 |
| 5 组织证据 | 连接问题命名的符号；合并源码区间；大函数可围绕相关调用点截取，外围代码可骨架化 | 带位置的代码、关系和路径 | CG6 `buildFlowFromNamedSymbols`；CG7 `bodyFocusLines` 与源码组装 |

`codegraph_explore` 当前向上下文构建器传入 `searchLimit=8`、`traversalDepth=3`、`maxNodes=200`、`minScore=0.2`。这些是该入口的参数，不表示所有库接口都使用同一组默认值。

RWR 的关系集合包括 calls、references、extends、implements 等，不包含 contains。召回阶段的遍历与重排阶段使用的边集合需要分别理解。最终文件排序也并非单独按 RWR：明确指定的路径和符号、多词支持、生成代码或测试代码等规则仍会影响结果。

名称与问题缺少词汇联系时，种子仍可能不可靠。zg 已有向量召回，可以借鉴它的后半段，将语义命中作为另一种图种子来源。

## graphify

**核心思路：把查询落到少量名称匹配节点，遍历并返回可定位的子图；跨语言或同义改写由外围 Agent 技能承担。**

![graphify 查询流程](assets/graphify.svg)

[打开交互图](.archify/workflow-code-retrieval-20261113-094416/graphify.html) · [源码索引 GF1 至 GF5](SOURCES.md#graphify)

| 步骤 | 输入与处理 | 输出 | 实现定位 |
| --- | --- | --- | --- |
| 1 可选的 Agent 前处理 | 按配套技能读取图词表，挑选最多 12 个相关且实际存在的 token | 改写后的查询词 | GF1；这是技能流程，不是 CLI 内置调用 |
| 2 查询词处理 | 分词、去问句和停用词；可做中文分词 | 内容词 terms | GF2 `_query_terms` |
| 3 节点评分 | 名称精确、前缀、子串及路径匹配，结合 IDF 与词覆盖率 | ranked 与每个词的代表节点 | GF2 `_score_query` |
| 4 选择种子并遍历 | 得分窗口内优先选少量种子，补充不同词的代表；应用上下文过滤；BFS 或 DFS | 局部节点集合和边 | GF3 `_pick_seeds`；GF4 `_query_graph_text` |
| 5 格式化 | 种子优先，随后按跳数等组织；保留关系方向、置信标签和来源位置 | NODE/EDGE 文本 | GF5 `_subgraph_to_text` |

默认深度为 3，默认输出预算约 2,000 token。遍历将部分高连接度非种子节点限制为终点，阈值来自图度数分布且至少为 50；种子本身仍可展开。渲染会尽量保留种子，并存在完整节点结果超过名义预算的分支，不能把 token_budget 当作所有情况下的严格上限。

CLI 的匹配核心没有查询 embedding、通用同义词扩展或跨语言语义转换。直接把完整问题交给 CLI，与先执行 Agent 技能的词表改写，不是同一条链路。通用查询输出携带源码位置，但不组装相关函数体；读取源码是调用方的后续工作。

## GitNexus 单次 query

**核心思路：在线融合 BM25 和向量命中，再利用离线生成的执行流程及社区组织结果。**

![GitNexus query 流程](assets/gitnexus-query.svg)

[打开交互图](.archify/workflow-code-retrieval-20261113-094416/gitnexus-query.html) · [源码索引 GN1 至 GN7](SOURCES.md#gitnexus)

建索引时，从候选入口沿调用边进行有界 DFS，产生 Process、步骤成员及入口信息；社区分析提供归属和凝聚度。这些是静态派生对象。缺失流程、预算截断和解析覆盖都会影响后续分组。

| 步骤 | 输入与处理 | 输出 | 实现定位 |
| --- | --- | --- | --- |
| 1 双路召回 | 同一查询文本并行进入 BM25 与查询 embedding 检索 | 两路有序命中 | GN1 `_queryImpl` |
| 2 对齐符号 | FTS 按文件聚合最多 3 个最佳符号命中并恢复符号；向量侧选择每个节点的最佳 chunk | nodeId、文件、名称、chunk 行号等 | GN2 `searchFTSFromLbug`；GN3 `bm25Search`、`semanticSearch` |
| 3 RRF 融合 | 主入口按 nodeId 合并，没有 nodeId 时回退到文件路径 | 融合后的符号候选 | GN1，直接使用该入口实现，不以通用 helper 代替 |
| 4 图聚合与排序 | 读取 STEP_IN_PROCESS 和 MEMBER_OF，累积流程得分与社区信息 | 排序后的流程卡片 | GN4 |
| 5 构造返回 | 生成 processes、process_symbols、definitions；可选补调用链与源码 | 流程、符号、文件位置与可选内容 | GN5、GN6 |

当前流程优先级为 `命中符号融合分数之和 + 0.1 × 最大社区凝聚度`。主 query 的 RRF 使用从 0 开始的数组下标，累计项是 `1 / (60 + i)`；不应将其他 helper 的公式不加区分地写成这个入口的精确实现。

`process_symbols` 是命中符号在流程中的挂接，带 `step_index`；默认不是把流程的所有步骤全部返回。没有流程归属的符号继续保留为 definitions。`include_content` 默认为 false，启用后仍受内容保留设置和字符预算约束。`chain_depth` 可触发从流程入口开始的有界链补充。

图在这条入口中主要负责聚合、排序和补充关系。它不等于对所有调用邻居重新执行自然语言相关性排序，也不保证扩展邻居加入统一源码命中列表。

## GitNexus Web Chat

**核心思路：在检索与图工具上方增加 LLM 规划循环。**

![GitNexus 自然语言 Agent 流程](assets/gitnexus-agent.svg)

[打开交互图](.archify/workflow-code-retrieval-20261113-094416/gitnexus-agent.html) · [源码索引 GN8 至 GN10](SOURCES.md#gitnexus)

自然语言问题与代码库上下文进入 Agent。模型选择 search、Cypher、grep、read、explore 等工具，读取工具结果后更新判断，需要时继续调查，证据足够时生成带位置引用的回答。源码使用 `createReactAgent`；模型的工具选择不是单次 query 的固定检索算法。

search 子工具调用混合检索并组织流程、社区和连接上下文；read 读取具体文件；Cypher 可执行结构查询。某一轮是否调用某个工具，由模型决定，图中将工具选择画成一个可选动作集合，避免误画为每次必须依次执行 search、Cypher、read。

`{{QUERY_VECTOR}}` 分支会调用后端 semantic search 并直接返回，未继续执行余下 Cypher。因此这段实现不能证明支持任意向量条件与多跳 Cypher 的联合执行。

## codebase-memory-mcp

**核心思路：离线表示吸收调用上下文，在线按所选模式定位符号，再读取代码。**

![codebase-memory-mcp 索引与检索流程](assets/codebase-memory-mcp.svg)

[打开交互图](.archify/workflow-code-retrieval-20261113-094416/codebase-memory-mcp.html) · [源码索引 CB1 至 CB7](SOURCES.md#codebase-memory-mcp)

| 步骤 | 输入与处理 | 输出 | 实现定位 |
| --- | --- | --- | --- |
| 1 建立节点词汇 | 名称、限定名称、路径、签名、注释、参数、函数体 token，并加入 caller/callee 名称 | 带调用上下文的 token 序列 | CB1 `tokenize_node` |
| 2 建立向量表示 | 预训练 token 向量及语料共现增强、IDF 加权等；保存量化节点与词向量 | node_vectors、token_vectors | CB2 `vec_build_worker` 等 |
| 3 选择查询模式 | query 走 FTS/BM25；semantic_query 走关键词数组；两字段同时出现会拒绝 | 一种查询路径 | CB3 `handle_search_graph` |
| 4 语义排名 | 查项目词向量，未命中时回退稀疏随机向量；计算节点对各关键词的最小余弦；自适应扩大候选窗口 | 语义符号排名 | CB4 `vs_build_keyword_vectors`、`vs_min_cosine_score`、`cbm_store_vector_search` |
| 5 取代码 | 语义结果返回 qn、label、file、score；按限定名称定位定义，可处理部分名称与重载 | 源码或大型容器成员大纲，附带位置 | CB5、CB6 `get_code_snippet` |

`semantic_query` 的形式是 `['send', 'pubsub', 'publish']`。后端要求调用方拆出关键词，不会在这个入口内自动把任意自然语言问题转换为检索计划。多词取最小余弦强调每个概念都得到一定支持；一个不合适的关键词也可能压低整个结果。

节点表示的调用上下文增强，具体体现为将调用邻居名称加入分词。源码包含扩散辅助函数，但这里不能把 README 的“11 信号、graph diffusion”直接当作在线查询逐项执行的融合算法。在线 `semantic_query` 的已确认评分是 per-keyword min-cosine；多信号评分还用于离线实体相似关系构建。

BM25 与语义分支互斥，结构条件和语义结果在组合情形下也保留各自结果集合，不能据此称为一份统一 RRF 排名。结构结果的可选连接信息不等于语义命中自动进行多跳扩展。

## LocAgent

**核心思路：由 LLM 把问题逐步缩小为实体与依赖路径，循环检索后输出代码位置。**

![LocAgent 定位循环](assets/locagent.svg)

[打开交互图](.archify/workflow-code-retrieval-20261113-094416/locagent.html) · [源码索引 LA1 至 LA5](SOURCES.md#locagent)

| 步骤 | 输入与处理 | 输出 | 实现定位 |
| --- | --- | --- | --- |
| 1 问题分析 | LLM 从问题描述、报错、复现代码提取模块、关键词、位置线索 | 下一次搜索或探索的参数 | LA1 任务提示 |
| 2 搜索实体或内容 | 文件或限定名可精确定位；名称可用精确、BM25、模糊方式；必要时回退内容 BM25 | 实体身份和代码片段 | LA2 `search_entity`、`search_code_snippets` |
| 3 图探索 | 按实体、方向、深度、实体类型及关系类型探索 | 依赖树与新实体 | LA3 `explore_tree_structure` |
| 4 读取证据 | 用 file_path:QualifiedName 获取实体内容 | 函数、类或文件的具体内容 | LA4 `get_entity_contents` |
| 5 继续或输出 | 模型检查证据并继续工具调用；最后排列相关位置 | 文件、类、函数、代码行 | LA1 的最终输出要求 |

名称索引与内容索引并不相同：图实体 BM25 可基于实体 ID 文本，内容 BM25 则基于分块后的源码；不能将二者合并描述为一个纯符号名索引，见 LA5。所核对实现主要面向 Python，内容索引存在 `.py` 扩展名限制，并过滤测试文件，这些约束影响适用范围。

LocAgent 适合参考 Agent 层的查询规划和收敛方式；若把同类循环直接加入 zg 的单次搜索，需要重新决定模型依赖、延迟、停止条件和输出预算。

## zg 的对应位置与版本差异

### 当前 main

本地写入文档时的 main 是 `08120405e7c324eb0ae54dc95fa0c2fa0bd49954`。其主查询执行 FTS/向量召回、RRF、规则排序，再组织上下文；caller/callee 通过独立关系查询入口暴露。打开图存储用于查询，并不能直接证明主搜索已自动扩图或利用调用关系重排。

![当前 zg main 的检索与关系查询](assets/zg-current.svg)

[打开交互图](.archify/workflow-code-retrieval-20261113-094416/zg-current.html) · [源码索引 ZG1 至 ZG3](SOURCES.md#zg)

### 前一轮调研分支

2026 年 11 月 12 日分析的图功能分支快照是 `3f01d0b1350ada0354ab285bf2403a500727a333`。在该快照中，augment 在文本检索之后补充图节点、关系和证据，保留原始 hits；constrain 先解析明确图范围，再在范围内检索。这两项结论只对应该快照，不能写成当前 main 或已安装二进制的现状，见 ZG4、ZG5。

### 可借鉴的主查询方向

下图是待验证的方案，不表示 zg 已实现，也不预设固定的边权、跳数或融合权重。

![zg 图与向量全文融合候选方案](assets/zg-proposal.svg)

[打开交互图](.archify/workflow-code-retrieval-20261113-094416/zg-proposal.html)

| 环节 | 预期行为 | 主要参考 |
| --- | --- | --- |
| 种子召回 | FTS 与向量继续发现相关实体，并保留明确符号与路径 | zg、GitNexus |
| 身份映射 | 将命中片段映射到定义节点；保留命中片段与调用点的区别 | 各项目的符号身份和位置字段 |
| 有界扩图 | 从可靠种子发现尚未命中的代码，限制范围、跳数、扇出与高连接度节点 | CodeGraph、graphify |
| 联合排序 | 图新增候选与原候选进入同一选择过程，保护明确命中并记录关联原因 | CodeGraph |
| 证据组装 | 按文件去重，围绕有关路径和调用点返回源码，保留新增原因与位置 | CodeGraph、GitNexus |
| 可选离线增强 | 尝试把受控调用上下文加入 embedding 文本，独立评估噪声 | codebase-memory-mcp |

最需要验证的变化是：图发现的节点是否进入最终候选池，是否在相同预算下增加有用证据，而不是只增加关系文本的数量。

## 评测与保留边界

先比较当前 FTS＋向量、加入图重排、加入图扩展与重排三组，保持相同的候选和输出预算口径。离线表示增强单独作为另一组，以免无法区分收益来自哪项变化。

| 场景 | 关注点 |
| --- | --- |
| 直接符号或路径 | 图不能挤掉用户明确指定的定义 |
| 自然语言描述与名称差异大 | 向量能否找到正确种子，图能否补齐实现 |
| 跨文件调用与委托 | 新增代码是否补足关键中间实现 |
| 通用工具函数或大扇出 | 是否引入大量无关邻居 |
| 同名定义、重载、动态分派 | 身份消歧和边可信程度是否影响排序 |
| 无图、图过期、部分边缺失 | 返回的完成度和降级行为是否可检查 |

检索侧衡量文件与符号召回、nDCG、跨文件证据覆盖、无关邻居比例、延迟和输出体积。Agent 问答质量需另做端到端验证；召回增加不直接等于答案更好。静态图的缺边或错误绑定也可能放大检索噪声。

## 文件与复现

正文与源码索引可直接在本地阅读；静态 SVG 不依赖外部 CDN。交互 HTML 自包含，源码按钮链接到固定版本的 GitHub 位置。本地路径用于源码导航，文件移动后优先使用固定版本链接。

README.md 与 SOURCES.md 是正文源文件。在已有 `markdown-it-py` 的 Python 环境执行 `python render_document.py`，可重新生成 index.html 与 sources.html。图 JSON 是可编辑定义，交互 HTML 与静态 SVG 是生成产物。

最新的图验证回执位于 `.archify/workflow-code-retrieval-20261113-094416/checks-v2/<图名>/`，与各 HTML 旁的 delivery 回执配套；早期检查记录保留在原位置。`assets/document-validation.json` 记录静态图身份和整篇文档的浏览器检查。上述检查验证图文件、链接、图片和浏览器呈现，不验证检索效果。

本目录只固化调研与候选方向，不修改 zg 检索实现。
