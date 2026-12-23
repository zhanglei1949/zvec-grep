# 关闭同文件降权后的 PPR

关闭同文件降权后，2.5% 全池 PPR 在 SWE-QA20、Quarry20 和 Quarry 12 题留出集的 Hybrid Top‑10 都没有产生 Gold 进出。放到 10% 只在 Quarry20 多找回一个 Gold，同时在 SWE-QA20 换进和换出各两个 Gold。固定 2.5% 后，前 5 和前 10 种子都使 SWE-QA20 的 Top‑10 下降。

## 冻结输入和选榜

- 开发集复用 `ecd6fc9d` 上归档的 200 条 Hybrid `limit=10` 请求，合并成 42 份不同输入，SWE-QA20 计分 17 题，Quarry20 计分 20 题。留出集使用用于验证原配置的 12 份冻结输入。所有回放核对候选 ID、融合原位次、静态原分和索引指纹，沿用原生嵌套去重和补位。[原 PPR 网格](graph-reranking-ppr-report.md#怎么搜参数)
- PPR 固定池内调用边双向、重启率 `0.35`，将正增量按池最高静态分封顶。原生诊断先复现同文件降权 `0.50` 的无图榜与各 PPR 榜，再仅将降权系数改为 `0`。开发集复用归档图分和回退，命中数按题内五次请求先平均，Recall 再对题等权。Top‑1 和 Top‑5 截取真实 `limit=10` 的前缀。
- 留出集只复核事先锁定的 2.5% 全池配置。Gold 仍按该留出集的文件与完整源码行覆盖计分，开发集沿用各自原实验的 Gold 口径。 [冻结候选、图分、校验和原生榜](/path/to/local-user/Documents/graph_rerank/ppr-no-file-decay-replay/frozen-replays.json.gz)

## Quarry 12 题留出集

| 同文件降权 | 无图 Gold / Entity Recall@10 | 2.5% PPR Gold / Entity Recall@10 |
| --- | ---: | ---: |
| `0.50` | 37 / 80 · 48.96% | 37 / 80 · 48.96% |
| `0` | 49 / 80 · 65.38% | 49 / 80 · 65.38% |

关闭降权后，PPR 使 `fastjson2` 换了一条 Top‑10 结果，使 `JerryScript` 的榜内顺序发生变化。两题的 Gold 集合均没变，其余十题的完整顺序一致。关降权本身换进 12 个 Gold、挤出 0 个，两组得到了同一批 Gold。 [逐题完整榜单和 Gold](/path/to/local-user/Documents/graph_rerank/ppr-no-file-decay-replay/holdout-results.json)

## 开发集封顶和种子

| 关闭降权的 Hybrid | SWE-QA20 Recall@10 | Gold 进 / 出 | Quarry20 Recall@10 | Gold 进 / 出 |
| --- | ---: | ---: | ---: | ---: |
| 无图 | 49.93% | 0 / 0 | 53.94% | 0 / 0 |
| 全池线性，2.5% | 49.93% | 0 / 0 | 53.94% | 0 / 0 |
| 全池线性，5% | 49.93% | 0 / 0 | 53.94% | 0 / 0 |
| 全池线性，10% | 49.93% | 2 / 2 | 54.10% | 1 / 0 |
| 前 5 加权，2.5% | 49.14% | 0 / 0.8 | 53.94% | 0 / 0 |
| 前 10 加权，2.5% | 49.14% | 0 / 0.8 | 53.94% | 0 / 0 |

- **全池 10% 的 Top‑10 换位。** OPA 的 `insertIntoHTTPSendInterQueryCache` 进第 9，没有旧 Gold 被挤出。这和此前保留降权的 2.5% 组找回的 `checkHTTPSendInterQueryCache` 是同题的不同实体。`conan:19` 换进 `Requirement.__eq__`、`Requirement.__hash__`，挤出 `DepsGraphBuilder._create_new_node`、`DepsGraphBuilder._expand_require`。
- **2.5% 换种子。** 因为全池 5% 没有 Top‑10 收益并已在 Top‑5 产生 Gold 换位，种子实验固定较小的 2.5%。前 5 和前 10 都在 `django:21` 的五次请求中四次挤出 `Operation`，所以表里为 `0.8`。前 5 还把 Quarry 一题唯一标注的 `Fuzz` 从第 5 推到第 6，导致 Quarry Recall@5 从 43.99% 降到 38.99%。
- **Top‑1 与 Top‑5。** 所有组的 Top‑1 Gold 集合一致。全池 5% 和 10% 在 Matplotlib 一题把两个 `TruetypeFonts` 方法带入 Top‑5，两个 `Fonts` 方法降出 Top‑5，整体 Recall@5 不变。上述所有组都没有把原来 Top‑10 只命中一个 Gold 的题变成零命中。 [封顶逐题数据](/path/to/local-user/Documents/graph_rerank/ppr-no-file-decay-replay/caps-results.json) · [种子逐题数据](/path/to/local-user/Documents/graph_rerank/ppr-no-file-decay-replay/seeds-results.json)

## 榜尾分差

按题和 Gold 去重，开发集关闭降权后的无图 Top‑10 共漏掉 114 个 Gold。其中 77 个在候选池中至少有一条能够单独完整覆盖的结果。按加图分后的最高分取候选，在 2.5% 组里只有 22 个 Gold 的最佳覆盖候选拿到正增量。所有 77 个 Gold 的最佳覆盖候选加分后的分数仍低于无图第十条结果的自身原分。这里的分差用来定位接近榜尾的机会，实际进出由原生选榜回放判定。 [逐 Gold 候选数和分差](/path/to/local-user/Documents/graph_rerank/ppr-no-file-decay-replay/caps-results.json)

本轮数据没有显示值得继续扩大重启率或方向搜索的稳定收益。若要研究图分如何进入榜单，现有回放可先定位能覆盖漏榜 Gold、且接近同池榜尾的候选，再比较图分是否比静态分更能区分这些候选。

## 图分是否给到了能换进来的候选

对关闭降权的 SWE-QA20、Quarry20 Hybrid `limit=10`，按题和 Gold 去重。若同题有不同冻结输入，只看对应 Gold 在无图榜漏掉的请求。上面的 22 个只统计每个 Gold 得分最高的覆盖候选。这次查了池内所有能独立完整覆盖漏榜 Gold 的候选，并与归档的双向调用图、PPR 的先验和稳态分逐项对齐。 [逐 Gold 覆盖候选、分数和调用路径](/path/to/local-user/Documents/graph_rerank/ppr-no-file-decay-replay/missed-gold-paths.json)

| 114 个漏榜 Gold 的情况 | 数量 |
| --- | ---: |
| 池内没有单条候选能完整覆盖 | 37 |
| 池内有覆盖候选，但这些候选都没有合格的池内调用边 | 32 |
| 至少一个覆盖候选有调用边，但所有覆盖候选的 PPR 正增量都为 0 | 20 |
| 至少一个覆盖候选有正增量，但即使不封顶也没有超过无图第十条的自身原分 | 22 |
| 至少一个覆盖候选的未封顶加分足以越过这个静态参照 | 3 |

77 个有覆盖候选的 Gold 中，25 个曾有覆盖候选拿到正增量，18 个曾被 2.5% 上限截断。最后一行的 3 个 Gold 在实际 10% PPR 榜中都进了前十，其中两个 Conan Gold 伴随另两个 Gold 掉榜。2.5% PPR 在开发集改了 20 次请求的入榜成员，Gold 集合均没有变。

### 逐个候选加分的反事实

保持图分关闭，把每个候选单独加满指定比例，其他候选保持原分，再用保留去重的原生选榜器重排。表中按题和 Gold 去重，同一候选可以覆盖多个 Gold。每次试验只能抬一个候选，不能把可进数量当作同时可进。此诊断用 Gold 选候选，用于定位机会和风险。 [逐候选及逐 Gold 原生回放](/path/to/local-user/Documents/graph_rerank/ppr-no-file-decay-replay/missed-gold-oracle.json.gz)

| 对单个候选施加上限 | 能换进的漏榜 Gold | 有至少一种换入方式能保住原有 Gold |
| --- | ---: | ---: |
| 2.5% | 6 | 4 |
| 5% | 9 | 7 |
| 10% | 20 | 16 |

2.5% 档可以安全换进的四个 Gold，其可行候选在实际回放均没拿到正图分。`SIP.evaluate` 在合格调用图里没有边。`DataWithCoords.assign_coords` 有池内边，但与无图 Top‑10 不连通。另两个 Gold 是同一题里的 `sendRetry`、`sendServerBusy`，都能从榜内的 `handlePacketImpl` 经 `handleInitialImpl` 沿两跳调用到达。2.5% 上限相当于 `0.02679`，超过它们离无图第十条的 `0.01955` 和 `0.02008`。原生诊断逐个加分时都能排第 10 并保住已有 Gold；两次诊断都替换同一个席位。`sendRetry` 的 PPR 先验约 `0.00703`，稳态约 `0.00570`，因此正增量为零。

OPA 则是图信号对了、上限偏小的实例。榜内 `checkHTTPSendInterQueryCache` 直接调用漏榜的 `insertIntoHTTPSendInterQueryCache`。后者原分约 `0.56078`，无图第十条约 `0.63961`，差 `0.07883`。PPR 原始加分 `0.12283`，2.5% 只能加 `0.02485`。10% 下实际加 `0.09938`，终榜进第 9，挤出 `topdown/query.go:224–227`，未丢已有 Gold。

下一轮可对比“给接近榜尾的候选提供一至两跳的有向调用路径证据”与静态提名和 PPR 提名。沿用同一候选池、可竞争席位及选榜逻辑。对照必须逐题记录换入和挤出，且按仓库验证。调用图隔离或池内无覆盖的 Gold 可单独计数，以明确这条路线能触及的范围。
