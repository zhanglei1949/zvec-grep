# 固定候选池图重排实验记录

实验基于 `zl/graph-rerank@ecd6fc9d`，使用 SWE-QA20 和 Quarry 的固定语料、原始查询与 Gold。每题每模式重复五次。SWE-QA20 有 17 道题参与 Entity 评分，Quarry 有 20 道。这些分数用于诊断检索效果。逐题召回先在五次请求内平均，再对题等权平均。

- [PPR 实验小结和参数图](graph-reranking-ppr-report.md)记录 PPR 的接入点、选参顺序和开发集结果。
- [设计、公式和参数](../design/graph-assisted-reranking.md)记录三种 PPR 种子、加分上限、池外桥梁、GCS 传播公式和配对协议。
- [PPR 首轮配对](graph-reranking-ppr-evaluation.md)有 Hybrid、FTS、Vector 的完整 Recall@10、触顶情况和回退统计。
- [PPR 各档 Gold 进出](graph-reranking-ppr-gold-movement.md)按数据集和检索模式拆开，包含 Recall 变化和逐题示例。
- [Hybrid Top‑10 掉榜审计](graph-reranking-hybrid-top10-loss-audit.md)记录加图分、同文件选榜和去重补位各阶段的变化。
- [PPR 与 Portfolio 的 Hybrid 后续对照](graph-reranking-ppr-portfolio-comparison.md)记录参数与 Gold 进出、Matplotlib 和 Conan 逐题归因、换位研究、自身原分封顶、类承接成员图分，以及纯静态、调用传播和 PageRank 的分项结果。
- [Quarry 12 题留出验证](graph-reranking-quarry-holdout.md)记录四组固定池 Hybrid 对照、逐题 Top‑10 Gold 进出和索引重建口径。
- [关闭同文件降权后的 PPR](graph-reranking-ppr-no-file-decay.md)记录留出集四组对照、开发集上限和种子实验，以及榜尾分差。

## PPR 的 Gold 进出汇总

池内 PPR 使用重启率 `0.35`，对每个请求的每种种子只计算一次传播，复用图分比较四档加分上限。同一配对固定候选池、同文件降权 `0.50` 和嵌套去重。每格是相对同一次请求无图榜单的 Gold ID 进出，先按题、模式平均五次重复，再在 SWE-QA20、Quarry 和 Hybrid、FTS、Vector 上加总。小数来自部分重复发生变化。同一个 Gold 换了一个能覆盖它的返回实体，仍记为同一个命中。

Top‑5 截取真实 `limit=10` 的前五。Top‑10、Top‑20、Top‑50 分别使用真实 `limit=10/20/50` 的请求，每档 600 次。同档组内固定候选池，不同 `limit` 可以形成不同池子。

| 种子 | 加分上限 | Top‑5 | Top‑10 | Top‑20 | Top‑50 |
| --- | --- | ---: | ---: | ---: | ---: |
| 全池加权 | 2.5% | +1 / −0 | +1 / −0 | +3 / −0 | +2 / −0 |
| 全池加权 | 5% | +1 / −0 | +4 / −4 | +7.4 / −4.6 | +2 / −1 |
| 全池加权 | 10% | +5 / −0 | +6 / −4 | +8.4 / −4.6 | +3 / −1 |
| 全池加权 | 不封顶 | +6 / −0 | +10 / −6 | +7.4 / −7.4 | +6 / −6 |
| 前 5 加权 | 2.5% | +3 / −2 | +3 / −4.8 | +2.6 / −2 | +1 / −0 |
| 前 5 加权 | 5% | +3 / −2 | +3 / −4.8 | +5.6 / −6 | +5 / −0 |
| 前 5 加权 | 10% | +4 / −2 | +5 / −7.8 | +9.6 / −10 | +6 / −2 |
| 前 5 加权 | 不封顶 | +34 / −76 | +34 / −69.6 | +34.4 / −51.4 | +30 / −44 |
| 精确符号优先 | 2.5% | +3 / −1 | +3 / −4.8 | +3.6 / −2 | +1 / −0 |
| 精确符号优先 | 5% | +3 / −1 | +3 / −4.8 | +6.6 / −6 | +5 / −0 |
| 精确符号优先 | 10% | +4 / −1 | +5 / −7.8 | +10.6 / −10 | +6 / −2 |
| 精确符号优先 | 不封顶 | +36 / −75 | +35 / −70.6 | +35.4 / −49.4 | +30 / −45 |

## PPR 重启率与桥梁

全池加权、5% 图加分上限、同文件降权 `0.50`。重启率对照只跑 Hybrid，四个值 `0.20 / 0.35 / 0.50 / 0.65` 在两套题上的 Recall@10 分别都为 **53.10%／48.20%**。桥梁对照用重启率 `0.35`，池外节点只传分。下表为 Entity Recall@10。原始产物还记录了关闭同文件降权的同池对照。[重启率逐题数据](/path/to/local-artifacts/zg-ppr-BzVRY5/restart-sweep/summary-recovered.json) · [桥梁逐题数据](/path/to/local-artifacts/zg-ppr-BzVRY5/bridge-experiment/summary-recovered.json)

| 数据集 | 模式 | 无图 | 池内 PPR | 桥梁 PPR |
| --- | --- | ---: | ---: | ---: |
| SWE-QA20 | Hybrid | 53.63% | 53.10% | 53.10% |
| SWE-QA20 | FTS | 39.62% | 39.62% | 39.62% |
| SWE-QA20 | Vector | 39.29% | 39.29% | 39.29% |
| Quarry | Hybrid | 48.05% | 48.20% | 48.05% |
| Quarry | FTS | 26.79% | 26.79% | 26.79% |
| Quarry | Vector | 39.54% | 39.54% | 39.54% |

## 池内 GCS 一轮与两轮

本轮 GCS 跑 Hybrid。用整池静态分作先验，自环权重为 `1`，每轮先对接收方的邻居做加权平均，再与先验按 `α=0.80` 混合。传播结束后，只把正增量加回静态分，上限为池内最高静态分的 `5%`。一轮与两轮复用同一池、关系边、同文件降权 `0.50` 和选榜器。实际 `limit=10/20/50` 各有 200 次请求，Top‑1 和 Top‑5 从 `limit=10` 结果截取。下表的成员变化分母为每套、每档的 100 次请求。

| 数据集 | 深度 | Entity Recall，无图／一轮／两轮 | 一轮换成员 | 两轮换成员 |
| --- | --- | ---: | ---: | ---: |
| SWE-QA20 | Top‑1 | 13.12% / 13.12% / 13.12% | 0/100 | 0/100 |
| SWE-QA20 | Top‑5 | 33.87% / 33.87% / 33.87% | 0/100 | 0/100 |
| SWE-QA20 | Top‑10 | 53.63% / 53.63% / 53.63% | 5/100 | 5/100 |
| SWE-QA20 | Top‑20 | 65.16% / 65.16% / 65.16% | 5/100 | 0/100 |
| SWE-QA20 | Top‑50 | 73.49% / 73.49% / 73.49% | 35/100 | 35/100 |
| Quarry | Top‑1 | 14.83% / 14.83% / 14.83% | 0/100 | 0/100 |
| Quarry | Top‑5 | 37.87% / 37.87% / 37.87% | 0/100 | 0/100 |
| Quarry | Top‑10 | 48.05% / 48.05% / 48.05% | 10/100 | 10/100 |
| Quarry | Top‑20 | 60.91% / 60.91% / 60.91% | 5/100 | 5/100 |
| Quarry | Top‑50 | 66.15% / 66.15% / 66.15% | 20/100 | 20/100 |

一轮和两轮在各深度的 Gold 集合均与无图一致。另做了一轮的 `α=0.50 / 0.65 / 0.80` 与 `5% / 10%` 上限组合，六组 Top‑10 的 Gold 进出都是 `0 / 0`。关闭同文件降权时，SWE-QA20 Hybrid 的一轮 GCS 从同配置无图的 49.93% 到 50.91%，Quarry 为 53.94% 持平。这个对照使用相同降权设置的无图组。[一轮与 PPR 配对](/path/to/local-artifacts/zg-ppr-BzVRY5/gcs-experiment/summary-recovered.json) · [一轮各深度](/path/to/local-artifacts/zg-ppr-BzVRY5/gcs-topk/gcs-vs-off.json) · [两轮各深度](/path/to/local-artifacts/zg-ppr-BzVRY5/gcs-rounds/two-vs-off.json) · [两轮逐请求](/path/to/local-artifacts/zg-ppr-BzVRY5/gcs-rounds/summary.json) · [系数与上限对照](/path/to/local-artifacts/zg-ppr-BzVRY5/gcs-alpha/summary.json)

## 无图 Top‑10 漏掉的 Gold

Hybrid 使用真实 `limit=10`，保留同文件降权 `0.50`。以无图前十的代码结果为起点找可用路径，五次重复按「题 × Gold」去重。可达性按当前边准入和已保留的桥梁计算。

| 漏检位置 | SWE-QA20 | Quarry | 合计 |
| --- | ---: | ---: | ---: |
| 固定代码候选池无法覆盖 | 16 | 21 | 37 |
| 固定池可覆盖，当前图和已保留桥梁中没有两跳内路径 | 22 | 34 | 56 |
| 池内一跳可达 | 4 | 11 | 15 |
| 池内最短两跳可达 | 0 | 11 | 11 |
| 额外经已保留的池外桥梁可达 | 0 | 1 | 1 |
| 合计 | 42 | 78 | 120 |

26 个池内短路径可达的 Gold 中，**25 个即使拿满 5% 图加分，也过不了冻结的无图最后一个代码席位**。这里固定了前序选择和同文件降权计数。完整重排会重新选择前面的席位，在这 26 个 Gold 的诊断回放中，全池 PPR 实际换进 2 个，一轮和两轮 GCS 均为 0 个。[覆盖和路径清单](/path/to/local-artifacts/zg-ppr-BzVRY5/bridge-preflight/opportunities.json) · [选榜边界逐项比较](/path/to/local-artifacts/zg-ppr-BzVRY5/graph-frontier-audit/audit.json)

| 案例 | 漏榜原因与换位结果 |
| --- | --- |
| Quarry · OPA | `checkHTTPSendInterQueryCache` 与无图榜尾有效分只差 `0.0036`。双向 GCS 加分为 `0`，仅沿调用正向时原始加分为 `0.01476`，五次都进第 10，替掉 `topdown/builtins/builtins.go:18`，已有 Gold 均保留。方向结论限于此题。 |
| Quarry · quic-go `e57caf0b…` | `sendRetry` 有两跳调用链，但一轮 GCS、两轮 GCS 和 PPR 的加分都是 `0`。它离无图边界差 `0.175`，在冻结的同文件降权下吃满上限也只能补 `0.036`。 |
| SWE-QA20 · `xarray:32` | 覆盖 `DatasetCoordinates._update_coords` 的候选静态排第 154，与榜内代码通过继承关系相连。实际封顶后仍比无图最后一个代码席位低 `0.469`。 |

[OPA 方向回放](/path/to/local-artifacts/zg-ppr-BzVRY5/graph-score-audit/audit.json) · [案例的路径、分差与竞争者](/path/to/local-artifacts/zg-ppr-BzVRY5/graph-frontier-audit/audit.json)

## 加 PPR 后被挤出 Top‑10 的 Gold

首轮 5% 对照记录了 58 次「请求 × 种子策略 × Gold」掉榜。8 次在加图分后的纯分顺序中已掉出，50 次发生在同文件逐位选榜阶段，去重补位阶段新增掉榜为 0。这里每次重复、每种策略分别计数。

- `matplotlib:37` 的全池 PPR 把 `TruetypeFonts._get_info` 推进第 9，原来第 9 的 `Fonts` 被挤出，随之丢了它覆盖的 `Fonts.get_metrics` 和 `Fonts.render_glyph` 两个 Gold。[Matplotlib 逐位比较](graph-reranking-hybrid-top10-loss-audit.md#首轮-5-逐题)
- Quarry 的 `2473eb08…` 在前 5 加权和精确优先下丢了唯一 Gold `ResetForRetry`。图分先抬高另一文件的 `maybeQueueAck`，`packetPacker` 顺延并占了第 10。[Quarry 逐位比较](graph-reranking-hybrid-top10-loss-audit.md#quarry-2473eb08)

## 逐请求数据入口

- PPR 的逐请求 Gold ID、符号、前后名次和原始响应位置可用于重算表格。同文件降权的独立无图对照可用于复查各模式基线。[PPR 逐请求数据](/path/to/local-artifacts/zg-ppr-BzVRY5/topk-audit/gold-movements.json) · [无图降权对照](/path/to/local-artifacts/zg-ppr-BzVRY5/file-decay-verification/all-modes-summary.json)

上面的设计和汇总保存在仓库目录里。`/path/to/local-artifacts/zg-ppr-BzVRY5` 链接指向这台机器上的临时逐请求产物，重新开会话时可先从 Markdown 复查，逐请求复算需临时目录仍可用。上述结果来自已跑的两套开发集。
