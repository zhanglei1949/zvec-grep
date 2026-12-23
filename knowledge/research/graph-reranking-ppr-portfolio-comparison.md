# PPR 与 Portfolio 的 Hybrid 后续对照

完整 Portfolio 在 Quarry 的 Top‑10 Entity Recall 从 **48.05% 提到 52.71%**。只优先保留静态前 10 名就能达到 **54.50%**，并复现完整 Portfolio 在两套开发集上新增的 **11 个 Gold 中的 10 个**。在同一静态加权规则上，调用传播让 SWE-QA20 和 Quarry 的 Recall 分别下降 **0.65** 和 **2.50** 个百分点。PageRank 在 Quarry 保回 1 个旧 Gold，增加 **0.71** 个百分点。

## 实验口径

- 使用 SWE-QA20 和 Quarry 的归档 Hybrid `limit=10` 请求。每套 20 题，每题 5 次。SWE-QA20 有 17 道可评分题，Quarry 有 20 道。候选池、索引版本、原分、同文件降权 `0.50`、嵌套去重和补位均按同一请求配对。用归档的 ZG 原生选榜器复核榜单。
- Gold 按题和源码证据 ID 去重。一条类结果能覆盖多个方法 Gold。进出按五次请求先取平均，再对题求和，因而可以出现小数。Recall 对题等权，两个数据集的合计对数据集等权。
- Portfolio 的 200 条请求有 40 组相同题目下可合并的冻结输入。PPR 封顶和类承接实验保留 42 组不同的冻结输入，含既有回退。Quarry 有一道题的 Portfolio 图为空，沿用无图回退。两套数据参与过选参和诊断，目前结果限于开发集。

## 1. 参数变化时 Gold 怎么进出

### PPR

后续正式网格用池内调用边双向传播。5 种种子、5 档重启率、7 档封顶组成 **175 组**，另有 **25 组不封顶**诊断。SWE-QA20 Hybrid 的 175 组里 20 组 Recall 持平、155 组下降，25 组不封顶全部下降。下表固定重启率 `0.35`，每格是相对无图的「进 / 出」。 [完整联合网格](assets/ppr-experiments/parameter-grid.csv)

| 种子 | 2.5% | 5% | 10% | 20% | 不封顶 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 全池线性 | 0 / 0 | 3 / 4 | 3 / 4 | 3 / 4 | 3 / 4 |
| 全池平方 | 0 / 0 | 1 / 2 | 1 / 2 | 1 / 2 | 1 / 5 |
| 前 5 加权 | 0 / 0.8 | 1 / 2.8 | 1 / 2.8 | 1 / 3.8 | 1 / 18.6 |
| 前 10 加权 | 0 / 0.8 | 0 / 0.8 | 0 / 0.8 | 0 / 1.8 | 0 / 17.8 |
| 精确符号优先 | 0 / 0.8 | 1 / 2.8 | 1 / 2.8 | 1 / 3.8 | 1 / 19.6 |

全池线性的上限细扫中，0%–4% 的进出为 `0 / 0`，5%–20% 为 `3 / 4`。5% 下把重启率从 `0.15` 调到 `0.65`，全池线性的进出计数相同。稀疏种子对上限更敏感，前 10 不封顶时最高掉出 23.6 个 Gold。FTS 单独有过 `2 / 0`，所以表中的下降结论限于 Hybrid。 [上限细扫](/path/to/local-artifacts/zg-ppr-cap-grid-ecd6fc9d/recall.csv) · [PPR 选参小结](graph-reranking-ppr-report.md)

### Portfolio

Portfolio 的 ZG 离线版用静态原分代替词法搜索分。在反向调用图上，从靠前的函数或类出发，沿路径逐跳衰减，取到达候选的最强路径分。另算仓库调用图上的全局 PageRank。池外节点可用于部分实验的中间路径，终榜候选仍来自原池。 [Portfolio 原论文 §4](https://www.cs.wm.edu/~denys/pubs/TOSEM-Portfolio-Preprint.pdf#page=7)

参数搜索包括 **486 组正增量叠加**与 **90 组插值**。前者扫描种子数 `5/10/20`、跳数 `2/4/8`、逐跳衰减 `0.6/0.8/0.95`、池内或仓库传播、叠加强度及 PageRank 占比。后者固定前 10 种子和衰减 `0.8`，扫描跳数、范围、混合权重与 PageRank 占比。SWE-QA20 Hybrid 上，576 组有 324 组持平、252 组下降。叠加强度 5% 的 162 组都是 `0 / 0`。最优插值配置按两套数据集等权选出，取池内前 10、最多 2 跳、逐跳乘 `0.8`，最后用 **30% 原分 + 49% SAN + 21% PageRank**，三项按池最高原分对齐到同一分数尺度。 [576 组参数与逐题结果](/path/to/local-user/Documents/graph_rerank/portfolio-replay/results.json) · [冻结输入与原生排序](/path/to/local-user/Documents/graph_rerank/portfolio-replay/rank-evidence.json.gz)

固定池内前 10 种子、2 跳、衰减 `0.8` 和图分内部 30% PageRank 时，图分占最终分的 15%、30%、50%、70%、85%，SWE-QA20 的 Gold 进出分别为 `0 / 1`、`1 / 5`、`2 / 4`、`3 / 4`、`2 / 5`。在这组配比下改为 4 跳或 8 跳，进出计数相同。486 组叠加里单组最多换进 1 个 Gold，90 组插值里最多换进 3 个。这两个网格都没有出现换进 Gold 同时零掉榜的配置。

| 对照 | SWE-QA20 进 / 出 | Recall@10 | Quarry 进 / 出 | Recall@10 |
| --- | ---: | ---: | ---: | ---: |
| 无图 | 0 / 0 | 53.63% | 0 / 0 | 48.05% |
| 全池 PPR，池最高分 5% | 3 / 4 | 53.10% | 1 / 0 | 48.20% |
| 论文式 SAN，8 跳 | 2 / 12 | 38.32% | 11 / 2 | 57.66% |
| 论文式 70% SAN + 30% PageRank | 2 / 12 | 38.32% | 10 / 3 | 51.94% |
| 等权最优插值，后文称完整 Portfolio | 3 / 4 | 52.87% | 8 / 1 | 52.71% |

在 SWE-QA20 上，5% 全池 PPR 和最优 Portfolio 都是 `3 / 4`，两个配置新增的 Gold 仅共同命中 `_get_info`。PPR 另外换进 Conan 的 `Requirement.__eq__`、`Requirement.__hash__`，Portfolio 另外换进 Matplotlib 的 `_get_offset` 和 `xarray:46` 的 `cumprod`。总数相同会掩盖证据差异。

## 2. 两道题的换位归因与研究参考

| 题目 | 无图 Gold | 5% 全池 PPR | 完整 Portfolio |
| --- | --- | --- | --- |
| `matplotlib:37` | 3/11。`Fonts` 第 9，覆盖 `get_metrics` 和 `render_glyph` | 2/11。`_get_info` 第 9，挤掉 `Fonts` | 5/11。`TruetypeFonts` 第 6，同时覆盖 `_get_info`、`_get_offset`，`Fonts` 留在第 9 |
| `conan:19` | 4/10。`Requirements` 第 10，覆盖 `__call__` 和 `tool_require` | 4/10。`Requirement` 第 10，二者换成 `__eq__`、`__hash__` | 2/10。`_BazelDepBuildGenerator.dep_context` 占一个席位，`Requirements` 掉榜 |

- Matplotlib 的 `_get_info` 沿构造 `FontInfo` 的调用边拿到图分，封顶加 `0.07252`。第 9 席应用同文件降权后，它以 `0.61116` 超过 `Fonts` 的 `0.60516`。`Fonts` 同一次 Hybrid 请求中为 FTS 第 3、Vector 第 12。在仅调用图里类节点孤立，较早 5% 审计的图含继承边，类节点净变化为负，截断后图加分仍为零。带继承边和仅调用边的 5% 回放在这两题上得到相同终榜。 [Matplotlib PPR 逐位审计](graph-reranking-hybrid-top10-loss-audit.md#matplotlib37) · [Portfolio 单题分数和阶段](/path/to/local-user/Documents/graph_rerank/portfolio-replay/matplotlib-score-ablation.json)
- Conan 的 `Requirement` 主要从调用其构造函数的 `Requirements.build_require` 得到图分。封顶后加 `0.04116`，以 `0.47687` 超过 `Requirements` 的 `0.47088`。旧类在图索引中没有调用、继承或实现边，Hybrid 中为 FTS 第 90、Vector 第 54。Portfolio 让缺少种子路径和 PageRank 的旧类只保留 `0.14126`，`dep_context` 作为前 10 种子占了初选末席，补位也没有救回旧类。 [Conan PPR 逐位审计](graph-reranking-hybrid-top10-loss-audit.md#conan19) · [两题的逐阶段与流量明细](/path/to/local-artifacts/zg-swe-three-rank-audit/analysis.log)

据此讨论了单次换位，即用图提名挑战者，以实际终榜的查询证据增减决定是否接受。Borodin 等的 Max-Sum Diversification（PODS 2012，CCF B）提供单次交换的算法先例，近似保证针对其集合目标。xQuAD 的 WWW 2010 版本（CCF A，另有 ECIR 2010 版本）提供按查询方面计算新增覆盖的先例。Code Search Debiasing 出现在 EMNLP 2023 Findings 官方录用名单，可核验全文是预印本，提供代码搜索按需改分的先例。这些参考分别支撑交换动作、覆盖目标和触发方式。ZG 的图提名结合源码证据门槛仍是待验证方案。 [Max-Sum §5](https://www.cs.toronto.edu/~bor/Papers/PODS-version.pdf#page=5) · [xQuAD §4](https://terrierteam.dcs.gla.ac.uk/publications/santos10www.pdf#page=3) · [Code Search Debiasing](https://arxiv.org/abs/2311.14901) · [Findings 录用名单](https://2023.emnlp.org/program/accepted_findings/)

如果后续评估语义证据门槛，应先冻结规则、允许损失幅度和候选配额，在未参与设计的新仓库上对比无图、简单加权、静态提名＋换位、图提名＋同一换位。除 Recall 差值和按仓库分组的置信区间，还要看逐题 Gold 损失、唯一 Gold 掉到零和实际触发率。第 8 章已有的只换最后一席诊断在 Matplotlib、Conan 两题都保留原榜。 [第 8 章既有协议](../design/graph-assisted-reranking.md#84-三组配对与留出集) · [第 8 章逐题回放](/path/to/local-artifacts/zg-short-path-walk.KHo1CR/report.md) · [TREC 风险敏感评估](https://trec.nist.gov/pubs/trec23/papers/overview-web.pdf#page=12)

## 3. 两个 PPR 变种和 Matplotlib 上限细扫

### 按候选自身原分封顶

保持既有 PPR 正增量，只把上限从 `η × 池最高原分` 改为 `η × 候选自身原分`。表中的进出均相对无图。 [逐题结果](/path/to/local-user/Documents/graph_rerank/ppr-own-cap-replay/results.json) · [冻结分数和原生回放](/path/to/local-user/Documents/graph_rerank/ppr-own-cap-replay/replay-evidence.json.gz)

| 封顶 | SWE-QA20 进 / 出 | Recall@10 | Quarry 进 / 出 | Recall@10 |
| --- | ---: | ---: | ---: | ---: |
| 池最高分 2.5% | 0 / 0 | 53.63% | 1 / 0 | 48.20% |
| 自身原分 2.5% | 0 / 0 | 53.63% | 1 / 0 | 48.20% |
| 池最高分 5% | 3 / 4 | 53.10% | 1 / 0 | 48.20% |
| 自身原分 5% | 0 / 0 | 53.63% | 1 / 0 | 48.20% |

自身 5% 保住 `Fonts` 和 `Requirements` 的旧 Gold，同时撤销了原先对应的换入。四组都让 OPA 的 `checkHTTPSendInterQueryCache` 五次进到第 9，命中由 1/32 到 2/32。自身 5% 与池最高分 2.5% 的 **200 次 Top‑10 成员完全相同**，仅 5 次榜内顺序不同。

### 类承接成员图分

分数仍按池最高分 2.5% 封顶。类用自身增量和池内直接方法的原始增量取最大值，要求同文件、有已解析的 `contains` 边、方法源码完整包含在该候选里。固定 PPR 分数后，方法继续按原有分数参与选榜，沿用嵌套去重。开启前后，SWE-QA20 的 Recall 都是 **53.63%**，Quarry 都是 **48.20%**。逐题 Gold 集合完全一致，Top‑10 成员仍在 SWE-QA20 的 **25/100** 次和 Quarry 的 **5/100** 次发生了变化。 [逐请求结果](/path/to/local-user/Documents/graph_rerank/ppr-class-member-replay/results.json) · [候选、包含关系和原生选榜](/path/to/local-user/Documents/graph_rerank/ppr-class-member-replay/replay-evidence.json.gz)

Matplotlib 的 `Fonts` 与 `TruetypeFonts` 都拿满 `0.03626`。`Fonts` 先占第 9，`TruetypeFonts` 在第 10 席吃过两次同文件降权，有效分 `0.46676`，低于该席的 `0.56652`，命中仍是 3/11。Conan 的 `Requirements` 承接 `tool_require` 的 `0.00661` 后仍第 10，`DepsGraphBuilder` 从第 9 到第 8，命中仍是 4/10。OPA 完整榜单相同。

随后只对 `matplotlib:37` 从 0.5% 到 30% 每 0.5 个百分点扫一次，另跑不封顶，普通 PPR 和类承接各 61 档。普通 PPR 最早在 **4.5%** 直接把 `_get_info` 推到第 9，同时挤出 `Fonts`。类承接在 **3.5%–6.5%** 保住 `Fonts`，新增的两个 Gold 都由 `TextToPath` 覆盖，`_get_info` 仍在榜外。到 **7%** 时，`TruetypeFonts` 第 9 并覆盖 `_get_info`、`_get_offset`，`Fonts` 此时掉榜。扫到的各档中，`Fonts` 和 `_get_info` 都未同时留在榜内。 [Matplotlib 122 组定点回放](/path/to/local-user/Documents/graph_rerank/ppr-class-member-replay/matplotlib-cap-sweep.json)

## 4. Portfolio 的得分拆解和全量纯静态对照

先在 `matplotlib:37` 逐项拆开。`TruetypeFonts` 和 `Fonts` 分别是静态原分第 6 和第 5，两者都来自种子起点。仅保留种子起点时，静态前 10 名保留 79% 原分，其他候选只保留 30%。这已经让 `TruetypeFonts` 最终第 9、`Fonts` 第 6，命中 **5/11**。加调用传播后，`_get_info` 由反向一跳多得约 `0.15487`，初选第 6。`Fonts`、`TruetypeFonts` 在初选第 9、10 入围。原有去重保留外层 `TruetypeFonts` 作为方法代表并沿用较高分，补位重算后类到第 6，`Fonts` 在第 9。移除全局 PageRank，完整 Top‑10 顺序相同。 [单题分数、反事实和逐席回放](/path/to/local-user/Documents/graph_rerank/portfolio-replay/matplotlib-score-ablation.json)

把同一纯静态规则扩到两套。沿边传播诊断保留 `30% 原分 + 49% SAN`，把 PageRank 系数置零。只加 PageRank 的诊断保留种子起点并加原权重的全局 PageRank。表中进出均相对无图。 [全量逐题结果](/path/to/local-user/Documents/graph_rerank/portfolio-replay/static-control-results.json) · [冻结输入、脚本和原生回放](/path/to/local-user/Documents/graph_rerank/portfolio-replay/static-control-evidence.json.gz)

| Hybrid Top‑10 | SWE-QA20 进 / 出 | Recall@10 | Quarry 进 / 出 | Recall@10 | 两套等权 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 无图原榜 | 0 / 0 | 53.63% | 0 / 0 | 48.05% | 50.84% |
| 静态前 10 加权 | 3 / 3 | 53.52% | 9 / 1 | 54.50% | 54.01% |
| 静态加权＋沿边传播 | 3 / 4 | 52.87% | 8 / 2 | 52.00% | 52.44% |
| 静态加权＋PageRank | 3 / 3 | 53.52% | 9 / 0 | 55.21% | 54.37% |
| 完整 Portfolio | 3 / 4 | 52.87% | 8 / 1 | 52.71% | 52.79% |

- **完整 Portfolio 相对纯静态。** SWE-QA20 进 0、出 1，下降 0.65 个百分点。Quarry 进 2、出 3，下降 1.79 个百分点。两套等权下降 1.22 个百分点。纯静态复现了完整 Portfolio 相对无图新增的 10/11 个 Gold，包含 Matplotlib 的两个和 OPA 的四个。两题分别从 3/11 到 5/11、从 1/32 到 5/32。
- **沿边传播的净影响。** 无论是否保留 PageRank，SWE-QA20 都进 0、出 1，掉的是 `xarray:32` 的 `assign_coords`。Quarry 都进 1、出 3，下降 2.50 个百分点。新增为 Vue 的 `mountSuspense`，掉榜为 Boa 的 `visit_function_like`、`escape_all_bindings` 和 s2n-tls 的 `s2n_server_cert_recv`。
- **PageRank 的影响。** SWE-QA20 的 Gold 集合相同。Quarry 都保回静态加权挤掉的 quic-go `getClient`，进 1、出 0，提升 0.71 个百分点。这是相对静态加权的复得，无图已经命中该 Gold。

这批结果支持把纯静态加权列入图重排基线。它本身也会掉 Gold，例如 `conan:19` 的两个声明入口和 `requests:16` 的 `Session.send`。判断是否值得上线，需要在新仓库里同时看静态加权本身的收益，以及图信号相对它的增量和掉榜风险。
