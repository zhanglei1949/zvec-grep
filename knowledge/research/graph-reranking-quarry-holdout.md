# Quarry 12 题留出验证

静态前 10 加权把 Entity Recall@10 从 **48.96% 提到 64.68%**，新增 11 个 Gold，原有 Gold 全部保留。加全局 PageRank 后，逐题命中的 Gold 集合与纯静态组一致。池最高分 2.5% 封顶的 PPR 与无图组的 12 份 Top‑10 榜单完全相同。

## 实验口径

- Quarry 留出集共 12 个仓库、12 题、80 个 Gold。按旧清单恢复题文和源码提交，12 个仓库重新建索引，索引均无文件处理失败。采用 Quarry 开发集的索引口径，每个仓库限定题目对应语言的文件后缀、单文件上限 1,000,000 字节、`local/potion-code-16m-v2` CPU、FTS 语言 `zh`，同时开启图索引。该留出集曾用于旧分支尾部换位评测，当前四组配置来自 SWE-QA20 和 Quarry20 的实验。
- 每题用真实的 Hybrid `limit=10` 调用 5 次。同题 5 次候选 ID、原分和无图榜一致。四组固定每题首次采集的候选池，大小为 217–386，保留 ZG 原生 `0.50` 同文件降权、嵌套去重和补位。重放核对候选 ID、融合位次、静态原分及索引指纹。
- 四组沿用已定参数。无图使用原分。静态组给静态前 10 的候选保留 `0.79 × 原分`，其他候选保留 `0.30 × 原分`。PageRank 组在静态分上叠加 `0.21 × 池最高原分 × 全局 PageRank / 全图最大 PageRank`，沿用无仓库调用边时回退无图原榜的规则。PPR 在池内双向调用边上运行，全池线性种子、重启率 `0.35`，以池最高原分的 `2.5%` 封顶正增量。沿用旧实验选择器传分接口，静态两个分支按需要整体乘同一个正比例后传入，以保留相对分数及原生后处理。
- Gold 按原 holdout 的仓库相对路径和完整源码行范围覆盖判定。同一条大范围代码结果可以覆盖多个实体。Recall 对 12 题等权，进出按题和 Gold ID 统计。原生无图榜的源码位置与 MCP 正文逐条一致。[冻结输入](/path/to/local-user/Documents/graph_rerank/quarry-holdout-replay/frozen.json) · [逐题榜单、Gold 和索引指纹](/path/to/local-user/Documents/graph_rerank/quarry-holdout-replay/results.json) · [候选、分数、原生选榜和索引日志](/path/to/local-user/Documents/graph_rerank/quarry-holdout-replay/replay-evidence.json.gz)

## 整体结果

| Hybrid Top‑10 | 命中 Gold | Entity Recall@10 | 相对无图进 / 出 | 按题升 / 平 / 降 |
| --- | ---: | ---: | ---: | ---: |
| 无图 | 37 / 80 | 48.96% | 0 / 0 | 0 / 12 / 0 |
| 静态前 10 加权 | 48 / 80 | 64.68% | 11 / 0 | 3 / 9 / 0 |
| 静态前 10 加权＋全局 PageRank | 48 / 80 | 64.68% | 11 / 0 | 3 / 9 / 0 |
| 池最高分 2.5% 封顶 PPR | 37 / 80 | 48.96% | 0 / 0 | 0 / 12 / 0 |

PageRank 组相对静态组有 4 道题的入榜成员变化，Gold 进出均为零。其中 `bitcoin-s` 没有仓库调用边，按既定规则回退无图。`KurrentDB` 同样回退，两条无图榜与静态榜恰好一致。其余 3 道榜单变化来自叠加图分的组。

PPR 在 9 道题上产生正增量，11–16 轮收敛。421 个候选获得正增量，其中 178 个触顶。`KurrentDB`、`aimeos-core`、`bitcoin-s` 没有合格的池内调用边。12 题的 Top‑10 成员和顺序均与无图组相同。

## 逐题 Top‑10 Gold 进出

表格中的数量是命中 Gold 数。四组均保留所有无图已命中的 Gold。右列列出静态组和静态＋PageRank 组共同新增的 Gold。PPR 无新增。

| 仓库 | Gold 总数 | 无图 | 静态 | 静态＋PageRank | PPR | 新增 Gold |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `dovecot/core` | 4 | 1 | 1 | 1 | 1 | — |
| `LizardByte/Sunshine` | 11 | 4 | 11 | 11 | 4 | `plane_props`、`props`、`fb`、`connector_props`、`get_panel_orientation`、`prop_value_by_name`、`is_cursor` |
| `kurrent-io/KurrentDB` | 7 | 3 | 3 | 3 | 3 | — |
| `afadesigns/zshellcheck` | 2 | 1 | 1 | 1 | 1 | — |
| `alibaba/fastjson2` | 10 | 10 | 10 | 10 | 10 | — |
| `OWASP/threat-dragon` | 3 | 2 | 2 | 2 | 2 | — |
| `aimeos/aimeos-core` | 4 | 1 | 4 | 4 | 1 | `_saveSubProducts`、`_saveSubProductsChunk`、`_writeIndex` |
| `gaphor/gaphor` | 12 | 3 | 3 | 3 | 3 | — |
| `godot-rust/gdext` | 5 | 5 | 5 | 5 | 5 | — |
| `bitcoin-s/bitcoin-s` | 5 | 2 | 2 | 2 | 2 | — |
| `Yeachan-Heo/oh-my-claudecode` | 15 | 4 | 4 | 4 | 4 | — |
| `jerryscript-project/jerryscript` | 2 | 1 | 2 | 2 | 1 | `lexer_expect_object_literal_id` |

- **Sunshine**。`kmsgrab.cpp:281–519` 在静态组排第 5，一条结果覆盖 7 个此前榜外的 Gold。
- **aimeos-core**。第 3 位从 `Default.php:324–396` 换成 `Default.php:17–649`，保住已有的 `rebuildIndex`，也覆盖 3 个之前漏掉的成员。
- **JerryScript**。`js-lexer.c:2303–2425` 进第 9，覆盖 `lexer_expect_object_literal_id`，原有的 `parser_parse_class_literal` 仍排第 1。

11 个新增 Gold 来自 3 道题。其中两条外层代码结果覆盖 10 个新增 Gold。这批留出结果复现了静态规则的收益，图分在固定参数下没有带来额外 Gold。

## 关闭同文件降权的对照

在同一批冻结候选上，用原生选榜器把同文件降权系数从 `0.50` 切到 `0`，保留嵌套去重和补位。开启降权的两组回放逐题复现了此前完整 Top‑10。

| 同文件降权 | 原分命中 / Recall@10 | 静态加权命中 / Recall@10 |
| --- | ---: | ---: |
| 开启 | 37 / 80 · 48.96% | 48 / 80 · 64.68% |
| 关闭 | 49 / 80 · 65.38% | 49 / 80 · 65.38% |

关闭降权后，原分组找回了静态加权换进的全部 11 个 Gold，另找回 Gaphor 的 `compile_rules`，没有挤掉已有 Gold。关闭降权时，静态加权前后 12 题的 Top‑10 成员和顺序全部一致。

在开启降权的两组中，aimeos-core 和 JerryScript 获益的候选在初选时就进榜。Sunshine 的 `kmsgrab.cpp:281–519` 在加权后仍在初选榜外，直到去重补位时才进入最终榜。因此这批题的静态加权收益来自它和同文件降权的相互作用，其中 Sunshine 的收益通过后续去重补位实现。[逐题四组榜单和 Gold 进出](/path/to/local-user/Documents/graph_rerank/quarry-holdout-replay/decay-contrast-results.json)
