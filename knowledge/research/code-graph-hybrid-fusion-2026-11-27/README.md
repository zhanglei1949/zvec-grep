# 代码图谱系统调研（zg 聚焦版）：图扩展机制与 FTS + 向量 + 图融合排序

> **调研日期**：2026 年 11 月 27 日
> **核心问题**：市面上有代表性的代码图谱系统如何进行图谱扩展？图召回结果又如何与 FTS（全文检索）及向量召回结果融合排序？
> **文档定位**：本文为同日完整调研（覆盖约 18 个系统/工作）的聚焦版，仅保留对 `zg` 具有较高参考价值的系统；被剔除系统及原因见第 8 节。

- **取舍标准**：`zg` 定位为分数级融合的本地检索引擎（FTS + 向量 RRF + 有界图扩展，`GraphQueryMode{Off|Augment|Constrain}`）。因此，正文仅保留满足以下至少一项的系统：(a) 具备可核实的分数级融合公式或图参与排序机制；(b) 具备可核实的图扩展边界控制手段；(c) 提供免训练或低成本的图重排选项；(d) 具备“图扩展/图重排收益”的受控消融实验证据。LLM Agent 编排类系统（融合发生在模型推理阶段而非分数层，与 `zg` 定位不同构）及融合细节未公开的商业系统不收入正文。
- **证据分级**：
  - **【一手核实】**：机制描述直接源自官方博客、文档、论文或源码原文；
  - **【本地核实】**：引自本仓库 2026-11-13 源码级调研（`knowledge/research/code-graph-retrieval-2026-11-13/`，含固定 commit 的源码定位）；
  - **【官方宣称】**：厂商宣称具备某能力，但未公开具体算法细节。
- **来源说明**：所有来源 URL 见第 9 节清单，访问日期均为 2026-11-27。

## 核心结论（先读这里）

1. **“FTS + 向量 + 图三路并行进同一 RRF”尚无公开先例**
   公开资料中几乎不存在“FTS、向量、图三路对等并行召回后进入同一个排名融合公式”的已验证实现。与 `zg` 同构的成熟形态主要有三种：
   - **(a) 双路 RRF + 图二级组织**：FTS + 向量做双路 RRF 融合，图负责离线预聚合与第二级组织排序（GitNexus）；
   - **(b) 种子扩图 + 图原生打分**：词法/向量召回种子 → 有界图扩展 → 图原生打分（局部 RWR / 个性化 PageRank）参与统一选择，并保护显式命中（CodeGraph、Aider）；
   - **(c) 粗召回 + 图结构精排**：由低成本的词法/向量完成粗召回，昂贵的图结构度量仅用于小候选集精排（GraphCoder、RepoHyper）。
   - 商业系统中唯一公开多路融合机制的 Sourcegraph Cody 则走第四条路——训练统一重排器消化所有来源（需要标注数据），本文将其作为 `zg` 的远期路线对照保留（见第 4 节）。

2. **图扩展必须设置硬边界，无界扩展已被证实有害**
   图扩展的核心价值在于补回“结构上相关但文本上不相似”的证据（调用方、被调方、父类、跨文件实现）。所有工程化成熟的方案都对扩展施加了硬边界：跳数上限（普遍 1–2 跳，最多 3–4 跳）、节点预算、按种子分摊、路径类型模式过滤、高连接度节点限流。RepoGraph 的对照实验直接证明了无界扩展的负作用：将 2-hop ego-graph 直接平铺进 prompt，反而把 Agentless 在 SWE-bench 上的解决率从基线 27.33% 拉低至 26.00%。

3. **图信号进入排序的主流方式并非 RRF**
   RRF 几乎只用于“词法 + 向量”这两路量纲不可比的排名融合。图信号更常以三种方式进入最终排序：作为独立的结构相关性分数（RWR / PageRank / GNN）、作为粗召回后的精排依据（图编辑距离、链接预测）、或作为统一重排器的输入特征之一。由于图路候选的“排名”本身缺乏自然定义，这从结构上解释了为何“把图当第三路塞进 RRF”没有公开先例。

4. **学术界已量化“受控扩展 + 结构重排”的收益，但未验证“图进 RRF”**
   学术侧给出了可复现的量化证据：RepoHyper 在同一编码器下检索准确率平均提升 49%；RepoGraph 作为插件为四类框架带来平均 32.8% 的相对解决率提升；GraphCoder 通过结构精排在降低检索时延与存储开销的同时提高了精确匹配率。目前尚无任何研究证明“将图作为第三路纳入 RRF”优于上述做法——这正是 `zg` G4 对照实验需要自行回答的问题。

## 1. 保留对象总览

| 系统 / 工作 | 类型 | 图参与方式 | 与 FTS / 向量的融合方式 | 对 `zg` 的参考价值 | 证据强度 |
| --- | --- | --- | --- | --- | --- |
| **GitNexus** | 开源 MCP | 离线 Process / 社区预聚合 | BM25 + 向量按符号身份 RRF，图做第二级聚合排序 | 与 `zg` 双路 RRF + Augment 形态最同构的已验证样本 | 本地核实 |
| **CodeGraph (getcodegraph)** | 开源 MCP | 双向 BFS 扩展 + 局部 RWR 重排 | 多渠道词法种子，图分数进入统一选择 + 显式命中保护 | 有界扩展 + 免训练图重排的最完整开源样本 | 本地核实 |
| **graphify** | 开源 MCP | 词法种子遍历 | 无向量；种子优先 + 跳数组织 | 高连接度节点限流（大扇出噪声控制） | 本地核实 |
| **codebase-memory-mcp** | 开源 MCP | 离线将调用上下文吸收进检索表示 | 在线 BM25 与语义检索互斥，无融合 | 索引侧“图信息离线吸收”路线参照 | 本地核实 |
| **Aider** | 开源 | 文件依赖图 + 个性化 PageRank | 无 FTS/向量召回，图排序即核心 | 免训练图打分 + token 预算裁剪的最简实现 | 一手核实（源码 `repomap.py`） |
| **RepoGraph** | 学术（ICLR 2025） | 行级 def/ref 图，k-hop ego-graph | 子图平铺/摘要后拼入 prompt（上下文级） | 扩展深度与裁剪方式的受控消融（含负收益证据） | 一手核实（论文） |
| **GraphCoder** | 学术（ASE 2024） | 语句级 CCG（CFG + CDG + DDG） | 词法/稠密粗召回 → 图编辑距离精排（两段级联） | “召回不动、图只精排小候选集”的最清晰学术样本 | 一手核实（论文） |
| **RepoHyper** | 学术（FORGE 2025） | 仓库级语义图 RSG | kNN 锚点 → 受控 BFS 扩展 → GNN 链接预测重排 | 深度/节点双上限 + 路径类型过滤 + 重排收益量化 | 一手核实（论文） |
| **Sourcegraph Cody** | 商业（路线对照） | 静态分析依赖图检索器 | 多路召回 → pointwise transformer 统一重排 | 学习式统一重排路线的天花板与成本参照 | 一手核实（机制层），内部参数未公开 |

## 2. 开源分数级融合样本（本地源码级核实）

### 2.1 GitNexus：双路 RRF + 图预聚合排序

- **检索与融合机制**（源自 11-13 调研源码核实 `GN1–GN7`）：
  - 主 `query` 入口将同一查询文本并行送入 BM25 与查询嵌入检索；FTS 侧按文件聚合最多 3 个最佳符号命中并恢复符号身份，向量侧取每节点最佳 chunk；随后按 `nodeId`（缺失时回退至文件路径）执行 RRF，累计项为 `1 / (60 + i)`（`i` 为从 0 开始的数组下标）。
  - 图侧为离线派生对象：建索引时从候选入口沿调用边执行有界 DFS，生成 `Process`（执行流程）与步骤成员，并通过社区分析赋予归属与凝聚度；在线检索时读取 `STEP_IN_PROCESS` / `MEMBER_OF` 将命中符号挂载到流程上，流程优先级计算公式为 `命中符号融合分数之和 + 0.1 × 最大社区凝聚度`；无流程归属的符号保留为 `definitions`。【本地核实，R1】
- **对 `zg` 的参考要点**：
  - 图在这里并不负责“对所有调用邻居重新做相关性排序”，也不保证扩展邻居进入统一命中列表，而是承担聚合、排序与可选链补充（由 `chain_depth` 触发从流程入口的有界补链）。
  - 它是“FTS + 向量 RRF 之后，图作为第二级组织排序”的完整已验证样本，与 `zg` 的 `Augment` 形态最为接近；其“命中符号融合分之和 + 结构凝聚度加权”是图分数参与排序的显式可复用公式。

### 2.2 CodeGraph（getcodegraph）：词法种子 → 有界扩图 → 局部 RWR → 文件级规则重排

- **检索与扩展流程**（源自 11-13 调研源码核实 `CG1–CG7`）：
  - **查询解析与多渠道种子召回**：提取 CamelCase / snake_case / 限定名，拆词并去停用词生成词干；通过多渠道词法召回种子（精确名称、FTS5 前缀、`LIKE`、模糊匹配、名称分词词表），结合同文件共现与多词命中加权。
  - **有界双向扩图**：从入口执行双向 BFS（`codegraph_explore` 入口参数为 `searchLimit=8`、`traversalDepth=3`、`maxNodes=200`、`minScore=0.2`），补充类型层次，按入口分摊预算并控制单文件占用。
  - **局部 RWR 与规则重排**：在候选子图上运行局部 Random Walk with Restart：`s(t+1) = (1 - α)Pᵀs(t) + αr`（`α = 0.25`，迭代 25 轮），边集覆盖 `calls` / `references` / `extends` / `implements`（不含 `contains`），孤立节点保留传播质量；节点质量汇总为文件分数后，叠加“明确命名符号/路径保护、多词支持、生成代码/测试代码降权”等规则进行排序；最后合并源码区间，对大函数围绕相关调用点截取，外围代码骨架化。【本地核实，R1】
- **对 `zg` 的参考要点**：
  - 该系统不含向量召回，其“hybrid”指多个词法渠道的组合；但它是“图扩展候选与原候选进入同一选择过程”的最完整开源样本。
  - 明确保护用户显式指定的符号与文件（图分数不能挤掉显式命中），且局部 RWR 免训练、仅作用于候选子图，是 `zg` 若引入图重排时的最低成本参照。

### 2.3 graphify 与 codebase-memory-mcp：两个单点机制参照

- **graphify**：通过查询词法 + IDF 评分选出少量种子（得分窗口内），执行 BFS/DFS 遍历（默认深度 3、约 2000 token 预算），并将高连接度非种子节点按度数分布阈值（至少 50）限制为终点；无向量嵌入。对 `zg` 的价值单点而明确——提供了针对大扇出节点（工具函数、公共库）的度数限流手段。【本地核实，R1】
- **codebase-memory-mcp**：离线将 caller/callee 名称加入节点分词（将图信息吸收进检索表示），在线 `query`（BM25）与 `semantic_query`（关键词数组，per-keyword 最小余弦）互斥执行，不做统一 RRF；其 README 宣称的“11 信号 graph diffusion”不能视为在线查询逐项执行的融合算法。对 `zg` 的价值在于提供了一个索引侧“离线吸收图上下文进嵌入/分词表示”的已核实样本——若在索引期完成吸收，在线阶段便无需图与向量的分数融合。【本地核实，R1】

### 2.4 Aider：个性化 PageRank 实现“图排序即上下文选择”

- **核心机制**（源码 `repomap.py` 核实）：
  - 利用 tree-sitter tags 查询抽取每个文件的定义（`def`）与引用（`ref`），以文件为节点构建 `networkx` 多重图（引用方 → 定义方连边，边权 = 引用次数 × 权重因子）。
  - 为当前对话中的文件、被提及的文件名以及路径分量命中被提及标识符的文件赋予 `personalization` 分值（基准 `100 / 文件数`，可叠加），运行 `nx.pagerank(G, weight="weight", personalization=..., dangling=personalization)`。
  - 将文件级 rank 沿出边分摊到符号，得出“最重要的标识符”，再按 token 预算（`--map-tokens`，默认 1k）动态裁剪 repo map，仅保留关键定义行与签名；无引用时退化为使用定义集合自引用。【一手核实，R2–R3】
- **定位与参考价值**：这是“图原生打分”路线的最简实现——无 FTS 也无向量，查询意图直接通过 `personalization`（当前聊天文件/提及符号）注入图，PageRank 自动将“被当前上下文依赖最多”的代码排到前列。虽然它解决的是上下文预算分配而非候选召回，与 `zg` 的检索问题不完全同构，但“明确提及保护 + 结构分数 + token 预算裁剪”的组合与 `zg` 的 16 KiB 附加证据预算高度相关。

## 3. 学术工作：图扩展与融合排序的受控实验证据

### 3.1 RepoGraph（ICLR 2025）：行级图 + k-hop ego-graph 与扩展深度消融

- **图表示与集成方式**：基于 AST 构建行级图，节点分为 `definition` / `reference` 两类，边为 `invoke` / `contain`；SWE-bench 仓库平均包含 1419.3 个节点与 26392.1 条边。检索接口 `search_repograph(term)` 以搜索词定位节点，提取其 k-hop ego-graph，平铺成文本（或先由 LLM 摘要）后注入上下文。集成方式分为两类：procedural 框架（RAG / Agentless）在定位与编辑的每个阶段前插入子图上下文；agent 框架（SWE-agent / AutoCodeRover）则将 `search_repograph` 作为额外动作暴露给模型。【一手核实，R4】
- **受控消融数据**（Agentless + GPT-4o，SWE-bench Lite）：
  - 基线：27.33%
  - 1-hop 平铺（平均 11.6 节点 / 2310.7 token）：**29.67%**
  - 1-hop 摘要（717.5 token）：28.33%
  - 2-hop 平铺（54.5 节点 / 10505.3 token）：**26.00%**（低于基线）
  - 2-hop 摘要（1229.2 token）：28.67%
- **核心结论**：小而有界的 1 跳子图直接平铺效果最优；扩展范围变大后必须先做摘要或裁剪，否则噪声会造成反噬；作者明确因上下文与噪声问题不考虑 `k ≥ 3`。在四类框架上平均取得 32.8% 的相对解决率提升，且文件/函数/行三级定位准确率全面上升，证明收益源于更精准的定位而非单纯堆砌 token。

### 3.2 GraphCoder（ASE 2024）：词法/稠密粗召回 + 图结构精排的两段级联

- **图表示与索引**：构建语句级 code context graph（CCG），即控制流图（CFG）+ 控制依赖图（CDG）+ 数据依赖图（DDG）的叠加多重图；对目标语句提取 `h`-hop、最多 `l` 条语句的 CCG 切片（沿 CF 入邻居做 BFS，同时收集 DD/CD 入邻居）。索引以每条语句的切片为 key、前后 `l` 行源码为 value 构建 KV 库。【一手核实，R5】
- **两段检索与精排**：
  - **粗召回**：基于切片序列化后的文本相似度取 top-k，相似度函数可插拔（BM25、Jaccard 等词法度量，或 CodeBERT、GraphCodeBERT 等稠密度量均可）。
  - **图精排**：采用“随距离衰减的子图编辑距离”（decay-with-distance SED）——经 GA 贪心对齐后，顶点/边的删除与替换成本按 `γ^(到目标语句的跳数)` 加权累加，结构越近的差异惩罚越重。生成时按相似度升序（L2H）排列片段拼接 prompt。
  - 在 RepoEval-Updated（Python + Java 共 8000 任务）上，相对词法与稠密基线在提高 EM 的同时降低了检索时延与存储开销。【一手核实，R5】
- **对 `zg` 的参考要点**：这是“FTS/向量召回不动，图只做小候选集精排”的最清晰学术样本——昂贵的图结构度量（NP-hard 的近似）仅作用于粗排后的 top-k，成本可控；且粗排度量可插拔的设计与 `zg` 的多路由召回天然兼容。

### 3.3 RepoHyper（FORGE 2025）：kNN 锚点 → 受控扩展 → GNN 链接预测重排

- **图表示**：仓库级语义图（Repo-level Semantic Graph，RSG），节点为函数/方法、类、脚本（import 与非函数代码），包含五族双向边：`Imports/Imported By`、`Caller/Callee`、`Owns/Owned By`、`Enclose/Enclosed By`、`Inherits/Inherited By`。节点自带名称、参数与函数体，无需手工分块。【一手核实，R6】
- **三段检索流程**：
  1. **Search**：对查询编码后通过 kNN 取少量锚点（`K` 值较小）；
  2. **Expand**：从锚点出发执行受控 BFS，受深度上限 `D` 与节点上限 `M` 双重约束（作者指出 `D ≥ 3` 时 BFS 可覆盖近 50% 的图，因此必须设置 `M`），或采用 **Pattern Search**——离线在训练集上统计“锚点 → 正确上下文”的高频边类型路径集 `P`，在线仅允许沿 `P` 内路径类型扩展（例如保留 `class → script → imported function`，过滤 `method → method → method` 链）；
  3. **Refine**：将查询作为虚拟节点接入 RSG（已有调用关系直接连边以避免重复预测），经 GraphSAGE 消息传递后用链接预测头 `s_i = Wᵀ concat(Z_i^L, Z_Q^L)` 打分（BCE 损失训练），取 top-N2 送入 prompt。作者明确验证过“按嵌入距离重排扩展候选”，效果不如链接预测。
- **关键数据**：同一编码器下检索准确率平均提升 49%（UniXcoder `acc@1` XF-F 由 25.94 升至 32.56）；端到端 RepoBench-P 上 EM +4.1、CodeBLEU +5.6；prompt 内片段按相关性升序（L2H）优于降序。消融显示 `D = 2` 时命中率仅 34%（`D = 4`、`M = 1000`、`K = 3` 时达 80%），说明跨文件补全的正确上下文常位于 3–4 跳外，但扩展必须配合重排裁剪（覆盖率 40% 的候选子图最终只取 top-N2）。此外，对“相似名称类”查询反而弱于纯 kNN（因锚点太少），作者建议按查询类型动态调整锚点数。【一手核实，R6】

## 4. 商业路线对照：Sourcegraph Cody 的统一学习重排（压缩保留）

- **保留理由**：Cody 是唯一公开多路融合机制的商业系统，代表了 `zg` 升级路线的天花板与成本参照；因其图遍历细节与重排器训练细节均未公开，不作为具体机制的设计依据。
- **检索架构演进**：2024-02 官方曾宣布 Cody Enterprise 放弃嵌入改用原生搜索（Zoekt trigram + 改编 BM25），但 2025-02 发布的 RecSys'24 配套博客确认嵌入检索器回归。最终形态为四路互补召回：Keyword（Zoekt trigram）、Embedding（专用代码嵌入模型）、Graph-based（静态分析构建并遍历代码依赖图，如查找函数全部调用点或类的实现位置，底层依托 SCIP 精确索引）、Local context（当前打开文件/光标/git 历史）。官方强调多路有效性的核心在于“互补性”——图检索器能够捕获另外两路都无法触及的关键依赖。【一手核实，R7–R10】
- **融合排序机制**：既非 RRF，也未公开显式融合公式。检索阶段以高 recall 为目标（可产出数千候选），排序阶段则采用一个 transformer encoder 进行 pointwise 相关性打分，按分数取 top-N 填入 token 预算。官方将该问题明确建模为背包问题（“最终顺序不重要，选对集合才重要”），重排层同时承担“合并不同检索器结果”与“最终过滤”两项职责，效果评估依赖内部众包查询数据集。
- **对 `zg` 的含义**：该路线高度依赖标注数据及模型训练/推理成本，重排器延迟必须纳入 SLA 考量；若 `zg` 的 G4 独立 oracle 标注流程能够建成，将成为未来迈向该路线的核心前置资产。

## 5. 横向对比：图扩展机制与融合排序机制

| 系统 | 图扩展机制 | 扩展边界控制 | 图结果与 FTS / 向量的融合排序 |
| --- | --- | --- | --- |
| **GitNexus** | 离线有界 DFS 生成 Process / 社区 | 建索引期预算 | BM25 + 向量按 `nodeId` RRF（`1/(60+i)`）→ 流程分 = `Σ融合分 + 0.1×凝聚度` |
| **CodeGraph** | 种子双向 BFS + 类型层次 | `depth=3`、`maxNodes=200`、按入口分摊 | 局部 RWR（`α=0.25`，25 轮）→ 文件分 + 显式命中保护规则 |
| **graphify** | 词法种子 BFS/DFS | `depth=3`、约 2k token、度数 `≥ 50` 限流 | 无向量；种子优先 + 跳数组织 |
| **codebase-memory-mcp** | 离线将 caller/callee 名加入分词 | 离线完成 | 在线 BM25 与语义检索互斥，无融合 |
| **Aider** | 文件依赖图全图打分 | 全图（无跳数概念） | 个性化 PageRank 即排序；`personalization` 注入聊天上下文 |
| **RepoGraph** | 搜索词 → k-hop ego-graph | `k=1` 最优，`k ≥ 3` 不用 | 子图平铺/摘要后拼入 prompt（上下文级） |
| **GraphCoder** | 语句 CCG 切片（CF 入邻居 + DD/CD） | `h` hop + `l` 语句 | 词法/稠密粗召回 top-k → 衰减 SED 图精排 |
| **RepoHyper** | kNN 锚点 → BFS / 模式路径扩展 | `D ≤ 4` + `M` 节点上限 + 路径类型过滤 | GraphSAGE + 链接预测头重排，取 top-N2，L2H 进 prompt |
| **Cody** | 静态分析依赖图遍历（调用点/实现） | 未公开 | pointwise transformer 统一重排 + token 背包选择 |

## 6. 可迁移的设计要点

### 6.1 图扩展的六种边界控制手段（均有一手样本）
1. **跳数上限**：RepoGraph `k=1`、CodeGraph `depth=3`、RepoHyper `D ≤ 4`；
2. **节点总预算**：CodeGraph `maxNodes=200`、RepoHyper 节点上限 `M`；
3. **按种子分摊预算 + 单文件占用控制**：CodeGraph；
4. **边类型路径模式过滤**：RepoHyper Pattern Search（离线挖掘高频路径）；
5. **高连接度节点限流**：graphify 将度数阈值 `≥ 50` 的非种子节点设为遍历终点；
6. **离线预聚合替代在线遍历**：GitNexus Process。

### 6.2 融合排序的四条路线与适用前提
- **排名级 RRF**：前提是各路能产出可比的排名，图路候选需先具备排序依据；公开样本目前仅见于 FTS + 向量；
- **图原生打分**：免训练（PageRank / RWR）或需训练（GNN 链接预测），适合“结构相关性本身即核心目标”的场景；
- **粗召回 → 图精排级联**：图度量只作用于小候选集，与现有多路召回框架兼容性最佳（GraphCoder / RepoHyper）；
- **学习式统一重排**：前提是具备标注数据（如 Cody 内部众包数据集）与充足的推理延迟预算。

### 6.3 跨系统的五条共同不变量
1. **身份对齐是融合前提**：GitNexus 按 `nodeId`（缺失回退文件路径）、CodeGraph 保护命名符号、`zg` 按 `publicEntityId` / `EntityId` 去重；
2. **显式命中必须保护**：CodeGraph 规则重排与 Aider `personalization` 均确保显式命中不被图扩展挤掉；
3. **扩展收益依赖噪声控制**：RepoGraph 2-hop 平铺呈负收益，RepoHyper 必须依赖重排裁剪；
4. **图信息可离线吸收进检索表示以省去在线融合**：codebase-memory-mcp 将调用上下文吸收进分词，而被剔除的 Greptile 与 Potpie 采用“图结构 → NL 摘要 → 嵌入”亦是殊途同归（详见第 8 节）；
5. **图证据与文本证据合并的最简形态是配额式**：Microsoft GraphRAG local search 按证据类型分路排序并分配配额，与 `zg` Augment 模式的 16 KiB 附加证据本质同构【一手核实，R11】。

## 7. 对 `zg` 的启示（结合当前实现现状）

> **`zg` 现状（经源码核实）**：主链路为 FTS + 向量自适应召回（200 起步 ×2 至 2000）→ RRF（`K=60`，实体级去重）→ 规则排序；图以 `GraphQueryMode{Off|Augment|Constrain}` 接入 `indexed_search`，`GraphExecution` 与文本召回共享 `ReadSessionLease` / deadline / 预算，图不可用或代次落后时降级保留原始召回；G3 扩展硬上限为 5 种子 / 2 跳 / 20 补充节点 / 100 关系检查 / 16 KiB 附加证据；G4 收益对照尚未测量。

1. **现行契约与业界成熟实践同构，但可进一步释放图分数价值**
   `zg` 当前“图为增强项而非对等第三路”的契约，与 GitNexus（图做聚合排序）、CodeGraph（图扩展进统一选择但保护显式命中）及 GraphRAG local（配额式）的方向一致，并不孤立。不过 GitNexus 证明了“双路 RRF 之后由图分数参与第二级排序”是可落地的中间形态——`zg` 若希望图新增候选真正影响排序，可参考其“命中符号融合分之和 + 结构凝聚度加权”的显式公式，而不止步于将图证据作为附加文本。

2. **扩展预算已有直接参照，下一步可补齐路径与扇出控制**
   `zg` 当前的 2 跳 / 20 节点上限正好落在 RepoGraph（1 跳最优、2 跳需裁剪）与 RepoHyper（`D ≤ 4` + `M` 上限）的实证区间内。后续可重点评估 RepoHyper 式的路径类型过滤（如 `calls`/`imports`/`extends` 的组合模式）与 graphify 式的高度数限流，针对 `zg` 六语言图中的大扇出节点（工具函数、公共库）做好噪声控制。

3. **若 G4 验证“只补证据不改排序”收益有限，建议按成本梯次升级**
   推荐的演进路径按成本由低到高排列：**免训练图重排**（CodeGraph 局部 RWR、Aider 个性化 PageRank，将 FTS/向量命中作为种子或重启分布）→ **图精排级联**（GraphCoder 式，仅对 RRF 后 top-k 做结构度量）→ **学习式重排**（Cody / RepoHyper 路线，需先建标注集，`zg` 的 G4 独立 oracle 标注流程可直接复用）。公开资料中尚无任何系统验证过“图作为第三路进 RRF”的收益，`zg` 不应将该形态预设为最佳实践。

4. **对齐消融评测口径，严防“召回变多”掩盖“答案变差”**
   RepoGraph 与 RepoHyper 的消融实验均坚持“同基线、同预算、逐项加组件”，与 `zg` G4 协议（普通 vs 图增强、固定参数、同候选预算）完全一致。建议额外分离“图扩展”与“图重排”两个变量（11-13 调研已提出三组对照），并纳入负例测试（无图、图过期、大扇出、同名消歧），避免将“召回增多”误判为“效果变好”。

5. **守住证据边界，拒绝未经核实的参数推测**
   Cody 的重排器特征与训练数据规模均未公开，本文不做任何推测；`zg` 的架构决策应建立在开源可核实样本与学术受控实验之上，而非厂商营销表述。同时需注意，文中学术指标均取自各论文原文的特定实验设置（语言、基准、模型版本各异），跨论文数据不可直接横向比较。

## 8. 被剔除系统与理由（完整调研的可追溯记录）

以下系统在 2026-11-27 完整调研中已完成一手来源核实，因对 `zg`（分数级融合检索引擎）参考价值较低而移出正文；此处保留一句话结论与剔除理由，来源 URL 不再重复列出。

| 系统 | 一句话结论（已核实） | 剔除理由 |
| --- | --- | --- |
| **Greptile** | 全仓图用于评审影响面分析；检索表示为函数级 NL 摘要嵌入（query-描述相似度 0.8152 vs query-代码 0.7280），pgvector 存储 | 图与向量融合算法未公开；NL 摘要嵌入洞察已吸收进第 6 节 |
| **Augment Code** | 实时个人索引 + 自研嵌入 + 量化 ANN（2GB → 250MB、2s → <200ms、99.9% 保真） | 图能力仅官方宣称，无 schema/遍历/融合细节；检索工程与图融合无关 |
| **Cursor** | Merkle 增量 + 语法分块嵌入 + simhash 索引复用，语义检索 +12.5% 准确率 | 无公开图融合证据，仅作纯嵌入路线对照 |
| **GitHub Copilot / Amazon Q** | 仓库级检索内部机制未公开 | 无一手资料 |
| **bloop** | Tantivy + Qdrant + tree-sitter 导航，LLM 迭代“搜索 → 读结果 → 再搜索” | Agent 编排，无分数层融合 |
| **Continue.dev** | LanceDB 嵌入 + 关键词 + LLM 重排（25 → 5），`@Codebase` 已弃用 | 无图；LLM 重排的每查询延迟与费用不适合本地引擎 |
| **Potpie** | Neo4j 调用图 + 入口点 flow → LLM 流级 NL 解释 → Weaviate，ReAct agent | Agent 编排；“弃逐函数选流级”的成本取舍与 NL 摘要洞察已吸收进第 6 节 |
| **FalkorDB code-graph** | GraphBLAS 稀疏矩阵遍历 + NL2Cypher；官方立场“向量找入口、图走关系” | Chat 链路无分数融合；混合立场与 `zg` Augment 方向一致但缺机制细节 |
| **code-graph-rag (vitali87)** | Tree-sitter + 编译器前端 + 运行时 trace 补边，NL2Cypher agent + 独立 `semantic_search` | Agent 编排两个独立工具，无统一融合公式 |
| **LocAgent** | LLM 多轮调用实体 BM25 / 内容 BM25 / 图探索工具 | Agent 编排，停止时机与探索方向由模型决定 |
| **CodexGraph (NAACL 2025)** | Neo4j + write-then-translate 双 agent 迭代；EM 27.90 vs BM25 21.20，但 token 102.25k vs 14.76k | 纯图查询路线，无 FTS/向量融合；token 成本与 `zg` 引擎定位冲突 |
| **HybridRAG** | GraphRAG + VectorRAG 上下文拼接（金融域） | 通用域、上下文级拼接无排名公式；配额与拼接洞察已吸收进第 6 节 |

> 另注：Tabby、Codeium/Windsurf、`claude-context` 未检索到公开的图融合机制一手资料，故未纳入本次调研。

## 9. 来源清单（访问日期均为 2026-11-27）

- **R1.** 本仓库 11-13 源码级调研：`knowledge/research/code-graph-retrieval-2026-11-13/README.md` 与 `SOURCES.md`（GitNexus `GN1–GN10`、CodeGraph `CG1–CG7`、graphify `GF1–GF5`、codebase-memory-mcp `CB1–CB7`，均含固定 commit 的源码定位）
- **R2.** Aider 文档 Repository map：https://aider.chat/docs/repomap.html ；博客 Building a better repository map with tree sitter（2023-10-22）：https://aider.chat/2023/10/22/repomap.html
- **R3.** Aider 源码 `repomap.py`（`main` 分支）：https://github.com/Aider-AI/aider/blob/main/aider/repomap.py （`personalization=100/n`、`nx.pagerank`、`dangling`、边权）
- **R4.** RepoGraph（ICLR 2025）：https://arxiv.org/html/2410.14684v2 、https://github.com/ozyyshr/RepoGraph
- **R5.** GraphCoder（ASE 2024）：https://arxiv.org/html/2406.07003v2 、https://github.com/oceaneLIU/GraphCoder
- **R6.** RepoHyper（FORGE 2025）：https://arxiv.org/html/2403.06095v3 、https://github.com/FSoft-AI4Code/RepoHyper
- **R7.** Sourcegraph 博客 Lessons from building AI coding assistants（2025-02-20，RecSys'24 配套）：https://sourcegraph.com/blog/lessons-from-building-ai-coding-assistants-context-retrieval-and-evaluation （四路召回、pointwise transformer、背包式选择）
- **R8.** Sourcegraph 博客 How Cody understands your codebase（2024-02-15）：https://sourcegraph.com/blog/how-cody-understands-your-codebase （嵌入弃用声明、改编 BM25）
- **R9.** Cody Context 官方文档：https://sourcegraph.com/docs/cody/core-concepts/context
- **R10.** RecSys'24 论文 AI-assisted Coding with Cody（arXiv 2408.05344）：https://arxiv.org/html/2408.05344v1
- **R11.** Microsoft GraphRAG Local Search 文档：https://microsoft.github.io/graphrag/query/local_search/
