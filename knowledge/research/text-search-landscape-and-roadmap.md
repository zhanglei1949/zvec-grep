# Agent 时代的本地文本检索：zvec-grep 现状、用户需求与演进路线

> **文档元信息**  
> - **版本记录**：初稿 2026-12-10，逻辑重构 2026-12-11，补充 Agent 检索案例与 P0 验收 2026-12-14。  
> - **代码基线**：实现说明以 [远端主线 `5164086b`](https://github.com/zvec-ai/zvec-grep/tree/5164086b6cc436e3f6d12a5b9a915cc4abe833bb) 为准（[Rust 工作区版本](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/Cargo.toml#L7)为 `0.3.1`）。  
> - **数据口径**：场景样例和历史评测沿用各自实际使用的版本与配置，文中与附录分别注明。

**全篇逻辑导览**：  
1. **[核心命题与判断](#summary)**：文本检索为什么“搜到相关段落依然答不对题”，以及今天最该拍板的五件事。  
2. **[三大结构性断层](#diagnosis)**：用真实任务、代码审计与六级归因漏斗，定位今天到底卡在“进不来”“用不对”还是“接不上”。  
3. **[外部参照与新机会](#ecosystem)**：看生态产品与研究如何解决这三类断层，并顺势打开“以文找文”与“变化感知”新场景。  
4. **[因果演进路线（P0–P3）](#roadmap)**：为什么必须先打通闭环、再并解硬缺口、最后建导航与多模态护城河。  
5. **参考附录**：[附录 A：实现与格式审计明细](#appendix-audit) · [附录 B：评测原始数据与研究映射](#appendix-evidence) · [附录 C：样例复现脚本](#appendix-repro)

---

<a id="summary"></a>

## 第一部分：核心命题与核心决策

### 1.1 一个令人警醒的现象：全部召回，依然答错

> 客户提问：**“标准版操作日志现在保留多久，试用工作区也一样吗？”**

在一个仅有 4 份 Markdown 文档（共 8 个 Entity）的本地知识库里，同时放着现行标准版条款（`90 天`）、现行试用版例外（`7 天`）、已失效旧版（`30 天`）以及尚未获批的十二月讨论（`180 天`）。直接对全库做混合搜索，Top-2 返回的是 **“试用 7 天”** 和 **“未获批准的 180 天提案”**——现行标准版 `90 天` 被挤到了第 3 名；只有显式限定到 `current/**` 目录，前两条才会直接覆盖全部现行条款。

这个最小样例揭示了本地文本检索与代码检索最本质的分歧：

> **核心命题**：在 Agent 时代，本地文本检索的终点不是“返回语义最像的 Top-K 片段”，而是**“在明确可信的资料范围内，找齐结论、适用条件与例外，交出可核验的原文出处，并让人或 Agent 知道何时可以安全停下来”**。

- **为什么文本比代码难在这里？** 代码有语法树（AST）和唯一编译期定义，一个函数通常语义自洽；日常文本却充满**版本真伪、适用例外、跨段指代、密闭文件容器**，以及**“跨源多样性”与“单文档全量核查”之间的排序冲突**。
- **首批建议聚焦的材料**：对研发人员和研究人员，建议先聚焦**项目文档、会议纪要、论文和手册**——依据是当前格式覆盖度与任务可验证性，真实使用频率与工时分布仍需在第一轮基线中实测确认。

### 1.2 今天需要拍板的五项决策

| 需要做的决定 | 已有依据 | 建议与下一步动作 |
| :--- | :--- | :--- |
| **1. 先优化哪个环节** | 历史 Agent 评测中，预建库后的输入 Token 减少 `37.56%`、工具调用减少 `43.52%`。[近期案例](#agent-retrieval-cases)还记录了静默零命中、找对文件却返回错段和查全漏报 | **P0** 先让 Agent 能判断查了哪些材料、从命中读到可引用原文。用[首批回归用例](#p0-acceptance)核对通路，再用 30 题真实任务基线校正优先级 |
| **2. 是否默认引入重排** | 在 `local/bekko-256-int8` 静态嵌入配置下，Hybrid 在中文段落召回较高，英文 BEIR 与 PDF 页召回中 FTS 略高；尚无法定位损失发生在哪一级 | 先分开检查抽取、分路召回与融合损失，再冻结同一批候选做 Cross-Encoder 精排收益与延迟消融 |
| **3. 先支持哪些新格式** | 缺少正文抽取时，排序再强也找不回原文；Office、扫描件、复杂表格缺失原因各异 | 统计真实任务中因格式失败的次数，**先选 1 个最高频格式**端到端打通解析、定位、预览与更新 |
| **4. Agent 如何精确核对已抽取的 PDF** | 默认 MCP 工具集引导 Agent 使用原生 Grep，无法沿用 zg 保存的 PDF 页码映射 | **P0** 对照“条件开放 `zvec_grep_rg`”与“为 `zvec_grep_search` 增加精确路由”，按命中页覆盖、误选率与 P1 无索引穿透兼容性决策 |
| **5. 首次建库时用户能做什么** | 10 万篇语料全量建库耗时约 `2.70 小时`、索引 `7.90 GB`，缺少首条有效结果出现时间 | **P0** 分阶段记录耗时；**P1** 试验“扫描期直搜 + FTS 先行快照 + 后台补算向量”，并验证中断恢复与版本一致性 |

---

<a id="diagnosis"></a>

## 第二部分：zvec-grep 在文本场景的三大结构性断层

要弄清 `zvec-grep` 今天到底卡在哪里，不能只看单一指标。在真实信息检索中，用户往往带着有限线索进入系统，沿着第一条结果里的人名、术语或引用不断跳转，直到条件核对完毕才停下来（即定向探索行为，参见 [Teevan 等，CHI 2004](https://www.microsoft.com/en-us/research/publication/perfect-search-engine-not-enough-study-orienteering-behavior-directed-search/)）。因此，评估必须覆盖**“首句原话 → 后续跳转 → 最终采纳”**全链路。

### 2.0 基准尺子：七类日常任务与六级失败归因

在分析断层前，先立住两把衡量尺子：

#### 尺子 A：七类核心文本任务，做到什么程度才能停下来？

*注：覆盖判断来自源码审计与本节实测样例，真实频次与收益待 P0 测量。*

| 搜索任务 | 用户典型问法 | 完成标准（可停下来的条件） | `zg` 当前能力边界 |
| :--- | :--- | :--- | :--- |
| **精确查找** | “这条错误码还在哪出现？” | 找全给定范围内所有出现点，标明未查部分 | 普通文本支持精确直搜，转换文档依赖可用抽取 |
| **记忆找回** | “哪种方法在所有设置下都有提升？” | 找回方法名、统计口径与原文出处 | 可先发现章节，再用原词或数字精确回溯 |
| **按说明办事** | “已有索引怎样换中文分词？” | 步骤适用于当前工作区状态，且知道如何验收 | 能读整节，但前提条件与例外常需继续核对 |
| **答复客户** | “标准版和试用版期限一样吗？” | 两项结论均有各自生效依据，能解释冲突版本 | 支持目录范围过滤，使用者需识别旧版与草案 |
| **追溯决策** | “当时为何暂缓，现在上线了吗？” | 当时的决定、后续变更与当前现状各有出处 | 可分别召回，跨版本演进关系需人工/Agent 核对 |
| **跨文档比较** | “哪些论文会把新对象加进候选池？” | 按同一口径列出各来源、输出边界与原文页 | 可找到方法与页码，缺乏跨来源证据组织 |
| **变更影响分析** | “修改期限后，哪些材料需要同步更新？” | 产出待改清单及无法核查的材料清单 | 可枚举原词并补查同义表达，覆盖度需独立检查 |

#### 尺子 B：一次失败究竟发生在哪一级？

| 漏斗层级 | 要核查的问题 | 最小排查证据 | 对应的改进手段 |
| :--- | :--- | :--- | :--- |
| **1. 准入** | 文件是否进入检索范围？ | 预期清单、忽略原因、索引版本、增删改记录 | 范围选择、扫描策略、状态诊断 |
| **2. 抽取** | 原文是否被正确抽取？ | 对照原文与抽取物，核对页码、块、列名与行号 | 格式适配器、OCR、结构恢复 |
| **3. 召回** | 正确片段是否进入候选池？ | 分路召回名次与融合前候选，首次出现位置 | 分词、召回深度、切片、查询改写 |
| **4. 排序** | 在池内为何没排进展示区？ | 冻结候选池，对比重排前后名次、重复项与被挤出项 | 文本规则、去重、Cross-Encoder |
| **5. 交付** | 返回内容是否足以支持判断？ | 实际预览文本、限定词/例外位置、下一次读取操作 | 续读、相邻章节、精确锚点引用 |
| **6. 消费** | Agent 是否采纳了正确证据？ | 工具调用轨迹、答案结论与引用对照 | 工具路由、来源选择、上层推理 |

> **关键归因原则**：如果正确证据根本没进 Top-50（第 1–3 级问题），在第 4 级怎么调 Reranker 都救不回来；如果证据已排在前三但短预览恰好截断了“尚未批准”（第 5 级问题），应先改预览与续读，而不是盲目改排序。

对照这两把尺子，把源码实现、本机案例和历史评测串起来，**`zvec-grep` 在文本场景暴露出三个清晰的结构性断层**：

---

<a id="gap-coverage"></a>

### 2.1 断层一：覆盖与冷启动断层——“答案进不来，或者进来太慢”

这是漏斗第 1、2、3 级的硬伤：大量日常文本要么直接被挡在门外，要么进来后被切碎、分错词，或者建库代价过高。

1. **格式覆盖高度失衡（仅 Markdown 与原生 PDF 有结构）**
   - **已武装**：Markdown/MDX 支持 ATX/Setext 标题分节（跳过围栏代码块）、保留 `heading/level/scope` 与原文坐标；原生文字 PDF 通过 `LiteParse` + `PDFium` + `PP-DocLayout-S`（过滤配图文字、保护原生表格）转成临时 Markdown 分节，保留 1-based 物理页码与 72-DPI 矩形框。
   - **退化为纯文本切块**：其余轻量文档（TXT/LOG/RST/Org/AsciiDoc/EML/MHTML/RTF/SRT/VTT）与结构化数据（CSV/TSV/JSON/JSONL/YAML/TOML/XML/INI/HCL）及 HTML/IPYNB/TeX 均回退为按行和字符预算切块——**后续切片丢失 CSV 表头、JSON/YAML 父级键、Notebook Cell 边界、邮件发件人与引用链、音视频时间戳以及网页去噪正文**。
   - **完全未接入**：DOCX、PPTX、XLSX 及旧版 Office、EPUB、ODF、Pages、Keynote、MSG 虽在格式目录中注册，但未进入正文抽取管线，**索引时静默跳过**；图像格式（JPEG/PNG/WebP）虽有整图抽取但被 `supports_text_indexing` 排除；扫描版 PDF 无原生文本时直接告警跳过。
   - *好消息*：引擎底层的通用章节切分与 `SegmentSourceMap<L>` 可直接复用（PDF 即是首个示范），新格式无需重造基础设施，只需各自补齐原生坐标定义（如 PPTX 按 Slide、XLSX 按 Sheet 与单元格，切忌强套标题树）。

2. **默认分词与默认忽略规则对非代码/中文工作区不够友好**
   - **中文默认分词盲区**：内置了 34 种词干预设与 `zh`（Jieba + lowercase），但**新建工作区未显式覆盖配置时，默认采用 `standard` + `lowercase`**。普通中文用户直接运行建库而不提前配 `--fts-lang zh`，词法索引质量会严重打折，且已有索引已固化分析器配置，事后必须重建。
   - **案例二（手册操作推演）**：用户问 *“已经建好索引，想换成中文分词，改默认值就行吗？”* 若只查到 `zg --config fts set --fts-lang zh`（仅作用于未来新建工作区）而漏掉“已有索引保留原配置”，就会执行无效操作；正确闭环是先 `zg --status` 核对，再执行 `zg --index /path/to/docs --rebuild --fts-lang zh` 并复查验证（参见 [全文分析手册](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/README.md#full-text-analysis)）。因此说明类检索必须保留所属章节并支持顺着读相邻段落。
   - **默认忽略干扰**：默认扫描规则会跳过 `logs/`、`locale/`、`translations/`、`*.po` 等路径，直接影响日志排障与本地化文档检索的覆盖度。

3. **大语料冷启动过重，且已有检索数据揭示了召回上限约束**
   - **冷启动痛点**：在 BrowseComp-Plus 评测中，10 万篇文档预建库耗时 **`9,721.01 秒`（约 `2.70 小时`）**、索引约 **`7.90 GB`**。对于临时收到的资料包，用户不可能干等两小时才能搜索，且目前缺乏扫描、抽取、向量推理、写入各阶段的拆分耗时统计。
   - **轻量模型纯检索信号**：在 PR #507 使用 `local/bekko-256-int8`（256 维静态词嵌入）的纯检索基准中，中文段落（DuRetrieval）Hybrid 达到 `60.30%` Recall@10（File Hit@10 100%），优于单路 FTS（`56.13%`）与 Vector（`54.23%`）；但在英文 BEIR 与 ViDoRe v3 PDF 上 FTS 反而略高于 Hybrid/Vector，且 PDF 出现 **`File MRR@10 = 87.20%` 而 `Page Recall@10 = 50.70%`（文件找对但正确页遗漏）** 的现象——这说明除了静态模型自身容量限制外，第 2/3 级的切片、页定位与混合深度仍有明显改善空间。

---

<a id="gap-ranking"></a>

### 2.2 断层二：排序、证据组织与预览断层——“进了候选池，依然用不对”

即使文件顺利抽取并进入候选池，文本世界的复杂干扰也会在第 4、5 级让结果“不可信”或“不够用”。

1. **普通文档缺少文本专属精排，也缺乏 Cross-Encoder 后端**
   - 召回在 Fragment 粒度进行，按 Entity ID 聚合后用 RRF（$\sum \frac{1}{60 + \text{rank}}$）融合（同一章节多片段合并为一个候选，不同章节、普通切块与文件副本各自占位）。
   - 目前精细规则重排（符号/定义加权、路径角色、同文件衰减、嵌套折叠）**全部只针对 `ContentKind::Code` 生效**；普通文本直接保留融合原始顺序与 RRF 分数，且在混合结果中代码与文档分值尺度不同。虽然代码里预留了 `RerankScore` 契约，但尚无可用的 Cross-Encoder 后端，作者、标签、业务状态、章节与页码过滤也未接入 `QueryFilter`。

2. **真实文本的四类强干扰 vs 两种互相伤害的排序诉求**
   日常目录混杂着**跨段指代/跨页表头丢失**、**近似副本/多层引用邮件**、**一字之差的否定词反转（正式版 vs 草案）**、以及**非 Git 目录的高频增删改**。更棘手的是，不同任务对结果组织有**互斥要求**：
   - **跨文档比较**（*“选两篇只在固定候选池重排的论文细读”*）：要求按来源分散（抑制单个文件占满 Top-K），避免只看到同一篇论文的多个章节；一旦选定进入**单篇精读**，又需要保留同文档多处互补证据。
   - **变更影响查全**（*“把对外承诺从 30 天改成 90 天，哪些材料要改？”*）：需要穷举`30 天` / `30天` / `三十天` 及`一个月后清除`等改写，并输出**“待改 / 历史 / 无关 / 待确认 + 未查附件清单”**——Top-K 语义排序只能补漏线索，决不能替代查全边界检查。

3. **案例实测直接印证了“排序 + 范围 + 续读”的联动缺失**

   <a id="case-policy"></a>

   - **案例一（客户答复，本机 `zg 0.3.0` + `local/potion-code-16m-v2` + Jieba + Direct 实测，[复现脚本见附录 C](#appendix-repro)）**：

     | 排名 | 全范围检索 | 限定现行目录 (`-g 'current/**'`) |
     | :---: | :--- | :--- |
     | **1** | 试用工作区 `7 天` | 试用工作区 `7 天` |
     | **2** | **未批准的 `180 天` 提案** | **现行标准版 `90 天`** |
     | **3** | 现行标准版 `90 天` | 指向试用说明的适用范围 |
     | **4** | 已失效的 `30 天` | 试用说明的文档标题 |
     | **5** | 指向试用说明的适用范围 | 日志规则的文档标题 |

     - **核心发现**：全范围只看前 2 条会误漏现行标准版，限定范围后前 2 条即可安全停下（可据此交付精确带行号话术：*“自 2026 年 11 月 1 日起，标准版操作日志保留 90 天（《日志保留规则》标准版，第 4 行）。试用工作区保留 7 天（《试用工作区说明》操作记录，第 4 行）。”*）；限定后第 4–5 条仅为纯标题，提示评测应分开计量“纯标题命中”与“正文证据”；若目录混放未分类，必须并列展示冲突条款并保留“尚未批准”等限定词，**切忌默认按修改时间加权**（否则新提案会被推到正式规则之前）。
   - **案例三（单文档结论找回，同配置本机实测）**：索引 9 个 Entity 的《固定候选池的图重排调研》，用*“有个方法所有实验设置都有提升，是哪个方法？”*混合搜得前三条为“报告开头 / PageRank 介绍 / 实验结果”，第 3 条第 53 行明确写出 **GCS** 在 `18/18` 个设置中优于基线，再用 `--rg -F '18/18'` 直接回到原行。说明**文档级命中率太粗，单文档测试需统计首次读到目标行段前的操作步数**。

---

<a id="gap-entry"></a>

### 2.3 断层三：人/Agent 入口与闭环断层——“各管一段，富文档核对断链”

#### 1) 先理清 `grep`、`rg`、`zg` 与三个核心术语

- **术语约定**：
  - **Direct 执行模式（`--mode direct`）**：CLI 在本进程执行（支持查已有混合索引，默认关闭自动刷新），无需常驻 daemon。
  - **精确直搜（`--rg`）**：按字面或正则扫描匹配位置；普通文件直接读磁盘，PDF 正文依赖已有抽取物。
  - **纯检索基准（无 Agent）**：评测程序直接经 CLI 或 MCP 发请求打分，不含 Agent 推理过程。

| 用户手里的线索 | 推荐入口 | 职责与边界 |
| :--- | :--- | :--- |
| 已有文本输入流，过滤含某词的行 | `grep` | 标准输入流按模式过滤，接 Unix 管道 |
| 找确切错误码、配置值、日期或全量字面出现点 | `rg` 或 `zg --rg -F` *(正则去掉 `-F`)* | 读当前普通文件；受忽略规则、二进制策略、范围与上限约束 |
| 记得方法/概念词，找最值得先读的节 | `zg --fts` | 词项相关性排序，标题参与匹配 |
| 只记得现象或用途 | `zg --hybrid` / `zg --vector` | 从索引发现语义片段；需警惕不同版本或适用对象混入 |
| 核实原句、限制条件或出处 | `--preview full` 后接 `--rg` 或原文阅读 | 完整预览展开当前命中单元；前后页与例外需继续阅读 |

> **CLI 默认位置参数路由细节**：`zg` 内嵌了 ripgrep 的 `grep` / `ignore` 等库，其中 `zg authentication` 走索引查询；仅当**单个位置参数满足路径特征**（如 `auth.ts`、`src/auth`）且无显式路由选项时，才优先查文件名并回退固定字符串搜索；`zg --hybrid "auth.ts"` 可强制走混合检索。

#### 2) 三方职责分工与“输入边界”

- **`zg` 负责**：文件选择、抽取、结构与原始坐标保留、索引刷新、召回与排序；并应将**原文续读、引用格式、覆盖清单与过期状态**做成 CLI 与 MCP 共享的能力。
- **人或上层 Agent 负责**：判断适用性、解释冲突、撰写答复与后续动作；业务系统负责维护发布状态、权限、版本与归属（文件修改时间不等于业务生效状态）。
- **输入边界**：零命中只代表“调用方可访问且纳入检索的正文”中未出现——未导出的群聊、无抽取正文的附件、企业连接器的权限变更与同步滞后必须显式提示，不能静默伪装成“确认不存在”。

#### 3) 当前最突出的闭环断点：MCP 工具面与富文档精确核对脱节

1. **原生 Grep 穿透不了 PDF**：默认 MCP `Agent` 工具集不暴露 `zvec_grep_rg`，而引导 Agent 用自带原生 Grep/rg 做精确核对——但原生 Grep 看不到 `zg` 保存的 PDF 页码映射；只有 `Full` 工具集才提供 `zvec_grep_rg`。
2. **精确直搜依赖索引状态**：目前 `zg --rg` 仅在工作区已建索引且保留抽取物时才能定位 PDF 页码（若源文件已改但未刷新，会返回 `possibly_stale` 并沿用旧坐标）；缺少抽取时则回退搜索原始文件（普通模式跳过二进制）。
3. **跨入口位置一致性待对齐**：CLI 的 Direct/Server 模式与 MCP（已通过 [#509](https://github.com/zvec-ai/zvec-grep/pull/509) 统一 `queries`/`fts`/`vector` 为字符串数组及 `globs` 规则）必须对同一处原文返回可互相核对的坐标，且在 P0 必须解决“Agent 如何精确核对富文档”的入口抉择。

---

<a id="ecosystem"></a>

## 第三部分：外部参照与新场景机会

前面剖析的三大断层并非 `zvec-grep` 独有。结合代表性产品、工程博客与前沿研究，我们可以看清行业是怎么补这些拼图的——以及补齐之后能自然解锁哪些新场景。

### 3.1 解法参照一：同题看 7 个生态产品如何应对“断层”

继续用第 1.1 节的[客户答复四文档问题](#case-policy)（确认当前口径，并解释为什么曾出现 `30 天` 或 `180 天`）。除 `zg` 外，其余产品均按官方功能推演：

| 产品与前置条件 | 如何找到并核实两条现行规则（及旧版/提案） | 精准回应了哪个断层？以及付出的代价 |
| :--- | :--- | :--- |
| **`zg`**<br>*(已索引 4 份 Markdown)* | 先混合搜读出 7/180/90 天；`-g 'current/**'` 读现行条款；`--rg` 核对历史数字 | 路径过滤有效，但缺乏**范围记忆与用途说明**，回读需手动记文件与章节 |
| **[QMD](https://github.com/tobi/qmd#context-management)**<br>*(维护者预设集合)* | 预设现行/归档/讨论集合并附说明；先 `-c current` 查询并用 `get` 读行范围，追问切归档 | **补断层 2/3**：具名范围 + 结果自带用途说明 + 轻量本地扩展/精排 MCP；代价是集合与说明需专人维护 |
| **[Obsidian](https://obsidian.md/help/plugins/search)**<br>*(同库笔记 + [内链](https://obsidian.md/help/links))* | 用 `path:current "操作日志"` 与 `section:` 限定同节共现；直接引用 `[[日志保留规则#标准版]]` | **补断层 2/3**：章节/块级稳定引用；代价是接收方需同库权限，改名与重名标题需额外定位策略 |
| **[NotebookLM](https://support.google.com/gemininotebook/answer/16179559?hl=en)**<br>*(已上传 4 份来源)* | 手动勾选现行文件提问并逐条点回引用；追问 180 天时再勾入讨论纪要 | **补断层 2/3**：显式展示本次使用范围 + 一键溯源原文；代价是漏选例外文件会直接漏结论 |
| **[Zotero](https://www.zotero.org/support/pdf_reader)**<br>*(面向 PDF 手册)* | 高亮两条条款并加笔记，保留跳回原页坐标的永久链接 | **补断层 1/2**：页码、选区坐标与引文一体带走；代价是换版后需校验旧位置有效性 |
| **[Glean](https://docs.glean.com/connectors/about)**<br>*(跨企业数据源)* | 按数据源与权限检索已同步文档，核查来源、更新时间与可见性 | **补断层 1/3**：统一企业连接器与权限边界；代价是重度依赖权限、撤回与同步工程 |
| **[ripgrep-all](https://github.com/phiresky/ripgrep-all)**<br>*(散落 PDF/Office/归档)* | 通过适配器按需转换文件，扫描数字与固定词后打开原件确认 | **补断层 1/3**：无索引穿透富文档；代价是需显式管理缓存有效性、转换失败与坐标精度 |

> **对 `zg` 性价比最高的交互借鉴**：  
> 允许用户将首次圈定的条件保存为**“具名范围 + 用途说明”**；每条命中携带**来源、版本线索、标题路径、短引文与精确坐标**；默认先读短预览，需要上下文时沿命中单元**原地续读**，切换范围则显式发起——既保住今天的高效，又能随时追溯历史。

<a id="agent-retrieval-cases"></a>

#### 3.1.1 近期 Agent 文本检索故障复盘

2026-10-14 至 2026-12-14 的定向调研补充了三类失败。前两例来自产品工单和复现，第三例来自公开评测的同题轨迹。归因沿用第 2.0 节的六级检查。原始材料、运行标识和数字口径见[附录 B.4](#appendix-agent-evidence)。

**案例一｜找对了文件，预览却没有答案**

- **任务**　查断电后照明会怎样。复现文档开头重复用户问题，灯靠电池继续工作的答案在后文。
- **首次断点**　QMD 2.9.0 的向量检索命中起点为 `6676`，附近有答案。SDK 的结构化搜索却选了起点 `0`，给出的预览是问题和无关的铅笔文字。按第 2.0 节归到**交付**。文件召回和 Agent 实际看到的正文应分别验收。
- **补救**　工单作者的原型把向量命中坐标保留到融合后，再按坐标选预览。在原切片方式下，17 题中返回正确章节的数量从 9 题变为 10–11 题。同时调整切片后是 14–15 题，包含两项改动。独立复现覆盖 SDK，未执行完整 MCP 问答。[QMD #1137 含独立复现](https://github.com/tobi/qmd/issues/1137)

**案例二｜文件更新成功，同一个中文词却搜不到**

- **任务**　将 HTML 转为 Markdown 并索引。修改原文后，继续用“搜索”定位新版内容。
- **首次断点**　QMD 2.9.0 首次能命中。改文件后，`update` 报告更新 1 个文件，中文词变为零命中，英文标题和向量路仍能查询。工单追到数据库更新顺序，触发器用未经中文规范化的正文覆盖了归一化索引。文件已准入，故障发生在全文索引更新后的**词法召回**。
- **补救**　报告者用全量重建中文全文索引暂时恢复，下一次文件更新仍可能重现。修复 PR 调整写入顺序，并补“首次建库、改内容、增量更新、再搜同词”的测试。另一个工单中，MCP 对不存在的集合返回普通零结果，改成有效集合后立即命中。这类范围错误应单独识别，便于 Agent 知道该修正范围还是换词。[QMD #1185](https://github.com/tobi/qmd/issues/1185) · [修复 PR #1186](https://github.com/tobi/qmd/pull/1186) · [集合工单 #1141](https://github.com/tobi/qmd/issues/1141)

**案例三｜查全条款，生成全量记录仍漏了标注证据**

- **任务**　MExAS 的 CUAD 用例要求在 4,153 个合同条款片段中，逐类列出待人工复核项。这里复盘管辖法律类，标注共 228 条。
- **首次断点**　Codex 枚举了文件并按常见法律措辞初筛，再分批查看候选。标注条款 `cec465d678` 提到适用于仲裁的意大利法，我没有在工具返回里找到这段正文，最终清单也未包含它。运行最后按已选名单生成了 4,153 条证据记录。仅凭记录数无法判断哪些正文真正送到了模型。
- **补救**　同一语料切分的 Claude Code 轨迹把文件分成 12 批，合并后再复核。回读时先把记录 ID 当成文件路径，失败后改用 ID 查找，找到了原文并纳入清单。对照标注重算，Codex 找回 225/228 条，Claude Code 找回 227/228 条。两条轨迹使用不同模型和流程，差值不能分配给某一项改动。[同题轨迹与标注](#appendix-agent-evidence)

这三例分别支持优先核对**输出正文、刷新后的实际覆盖、已查范围与未查项**。对跨文档纠错，另一项 BrowseComp-Plus 研究发现，加深候选列表提高了标注文档召回，答题正确率没有观察到明确改善。在选定的小样本干预里，直接给出关键段落比只把正确页面排在首位更有效。这些外部结果用于选择 P0 回归用例。zg 用户实际遇到各类故障的比例仍由真实任务基线估计。[证据交付实验 §5.2–5.5](https://arxiv.org/html/2611.30243v1#S5)

### 3.2 解法参照二：工程实践与前沿研究给出的四条铁律

*(具体论文数据与实验对照指标见[附录 B](#appendix-evidence))*

1. **先给轻量线索，按需读全，且工具宁简勿繁**  
   - **Anthropic**（Claude Code / [*Effective context engineering*](https://www.anthropic.com/engineering/effective-context-engineering-for-ai-agents)）与 **Manus**（[*Context Engineering*](https://manus.im/blog/Context-Engineering-for-AI-Agents-Lessons-from-Building-Manus)）验证了“索引线索先导 + 文件系统落盘 + 按需读范围”对防止上下文腐化的价值；**Vercel [`d0`](https://vercel.com/blog/we-removed-80-percent-of-our-agents-tools)** 砍掉约 80% 专用工具后反而更稳；而 **Cursor**（[*Semantic Search*](https://cursor.com/blog/semsearch)）证明语义召回在大型代码问答上仍有 `12.5%` 准确率增益。  
   - **落地启示**：`zg` 要把“短预览 / 完整章节 / 范围续读”做成可对比耗时的标准化原语，同时严格克制工具数量（避免 Agent 选错工具）。

2. **纯向量相似度在推理问题上会崩塌，必须靠“目录导航 + 上下文注入”补位**  
   - **[BRIGHT](https://arxiv.org/abs/2407.12883)** 表明现代 Embedding 在推理型检索上得分暴跌（`59.0 → 18.3`，查询推理改写可拉回 `+12.2`）；**[PageIndex](https://github.com/VectifyAI/PageIndex)** 证明长文档目录树逐层下钻极其有效；**[Anthropic Contextual Retrieval](https://www.anthropic.com/news/contextual-retrieval)** 与 **[Late Chunking](https://arxiv.org/abs/2409.04701)** 则分别从前缀注入与池化前长编码两条路解决跨段指代丢失。  
   - **落地启示**：不要把所有长文档难题都指望换 Embedding 模型解决；确定性元数据注入（路径/标题/表头/父键）与 P2 文档大纲树性价比极高。

3. **本地扩展/精排与 Agent 记忆有效，但必须通过离线回放证明净收益**  
   - **[QMD](https://github.com/tobi/qmd)** 证明了单机本地模型做查询扩展与 Cross-Encoder 重排的可行性；**[OpenClaw](https://docs.openclaw.ai/concepts/memory)**、**[memsearch](https://github.com/zilliztech/memsearch)** 与 **[A-MEM](https://arxiv.org/abs/2502.12110)** 展示了“Markdown 文件为真相源 + 混合索引 + 记忆更新”的范式。  
   - **落地启示**：先拿固定候选池离线消融重排增益与延迟；记忆场景由上层决定写入准入，底层专注高频率增删改与去重一致性。

4. **轻量文档图与视觉页面检索先做可控试点，不盲目上重基础设施**  
   - **[HippoRAG / HippoRAG 2](https://arxiv.org/abs/2502.14802)**（图 + PPR）与 **[LightRAG](https://arxiv.org/abs/2410.05779)**（双层图 + 增量更新）指出了免重型 GraphRAG 的路径；**[ColPali](https://arxiv.org/abs/2407.01449)** 用页面图像解决复杂排版与图表抽取脆性。  
   - **落地启示**：文档图先从零 LLM 成本的 Wikilink 与邮件回复链一跳实验起步；视觉检索先在图表与扫描件分层上测页命中与索引膨胀。

---

<a id="opportunities"></a>

### 3.3 从“搜问题”延伸出的四类新场景机会

一旦补齐了“范围控制、上下文续读、精排去重与增量基线”，`zg` 的输入就不再局限于一个问句，而是可以把**用户手头新写的一段文字、一条反馈或离开后的变更**直接当作查询：

| 场景模式 | 具体场景 | 场景输入与本机/推演观察 | 关键工程边界与验收指标 |
| :--- | :--- | :--- | :--- |
| **以文找文** | **写作复用**<br>*(基于 2.2 节单文档索引实测)* | 选中笔记 *“让相邻候选交换分数，用传播得到的分数修正原来的排名”*，前三条即命中“固定候选池重排 / PageRank / 邻居分数传播”，第 3 条第 39 行直接指出 `GraphER-GCS` | 扩展至多文档时**必须排除当前编辑选区的自匹配**，展示标题路径与段落；统计 Top-3 采用率、耗时与“均不合适”比例 |
| **以文找文** | **相似工单分流**<br>*(场景推演)* | 新反馈 *“导出的表格里中文全变成问号”*，历史库混有 Windows CSV 乱码、PDF 字体方框与 CSV 缺行。按工单归组保留症状与环境，辅助决定关联旧单、追问或新开单 | 历史回放评估**严禁泄漏新单后续处理记录**（仅用首次描述与当时已存在旧单）；统计正确旧单 `Recall@3` 与独立问题误合并建议率 |
| **变化感知** | **接续工作**<br>*(场景推演)* | 离开前关注 *“中文实验等结果、PDF 页码问题等复现”*，回来后由调用方传入上次 Git 提交或快照差异，在新增段落中筛出解除阻塞或待决策项 | 文件监听只管更新当前索引，历史对比需单独保存比较基线；输出“改变行动的事项 + 出处”并核查漏报率 |
| **变化感知** | **批量反馈发现**<br>*(场景推演)* | 集中排查 *“结果还是昨天的”“刚改的标题找不到”“已删文件仍出现”* 等反馈，由已知单条找同类并按来源与独立事件去重归组 | 明确区分“新增不可见”与“删除仍可见”两类故障；先抽检漏/误归组、未分类记录与客户身份去重，再基于统一时间基线出趋势 |

---

<a id="roadmap"></a>

## 第四部分：基于因果的演进路线与验收（P0–P3）

根据第二部分的三大断层与六级归因漏斗，研发顺序必须遵循**“先闭环基准与交付边界 → 再并行破解准入/冷启动/排序硬缺口 → 然后建长文档导航与图连接 → 最后攻克扫描件与视觉页面”**的因果依赖：

```text
[P0: 端到端基线 · 范围与续读 · 富文档核对决策]  <-- 先解决“交付断层”与“归因瞎子”，为后续建尺子
   │
   ├──▶ [P1-A: 冷启动分级建库与指纹复用]           <-- 解决“2.7 小时进不来”
   ├──▶ [P1-B: 高频格式穿透 & --rg 无索引读取]     <-- 解决“Office/结构化数据进不来”
   │       └──▶ [P2: 文档大纲 · Frontmatter · 文档图] ──▶ [P3: OCR & 视觉页面融合]
   └──▶ [P1-C: 文本规则 / 去重 / Reranker 消融]    <-- 解决“进了池排不好”
```

### 4.1 P0：打通从“问题”到“可用原文”的闭环

| 首批工作 | 交付内容 | 验收标准 |
| :--- | :--- | :--- |
| **1. 端到端基线** | 收集 30 个真实任务（项目资料、论文、办公混合目录各 10 个），保留原始问法、可用材料、必要证据、干扰材料与预期动作 | 每题具备可独立复核的完成条件与失败归因；合成样例单列为回归用例 |
| **2. 范围诊断** | 复用工作区、glob 与格式过滤。报告生效范围、实际执行的检索路线和可知的覆盖缺口。具名范围与用途说明可以随后复用这套语义 | 区分范围无效、索引未就绪、部分覆盖和成功查询零命中。查全只声明实际核查的范围，可列出待核对项 |
| **3. 命中续读与引用** | 预览保留实际命中的来源、位置和版本线索。先支持 Markdown 的段落、行范围与已抽取 PDF 的页范围 | 从同一命中可读到目标条款及邻近例外。引用可定位，源版本变化后可识别旧命中 |
| **4. 富文档精确核对** | 在已抽取 PDF 上完成下文方案 A 与 B 对照试验，保留默认工具集作基线 | 统计正确命中页、错误零命中、过期提示、工具选错率与每题调用次数 |
| **5. 分阶段冷启动计时** | 拆分扫描、抽取、分词、模型加载、向量推理与写入耗时，区分“首次可搜”与“全量就绪” | 对临时目录与长期工作区分别报告首次有效命中、热查询延迟、总成本与增删改可见性 |

- **P0 首轮评测纪律**：同题对比“人工常用工具”“人工用 `zg`”“同一 Agent 有无 `zg`”（人工与 Agent 分开汇报），同时**实测中文默认 `standard` 分词下的真实基线损耗**。遵循 [评测规则](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/benchmarks/AGENTS.md)，用原文位置及内容校验标注，禁止因切片变化重写标准答案。

<a id="p0-search-contract"></a>

#### 范围诊断与命中续读

**范围诊断。** 单次搜索回报请求的工作区及生效的路径、格式过滤，说明执行了哪条检索路和索引是否就绪。至少区分请求无效、索引未就绪、只覆盖部分资料或部分检索路线、有效范围内无匹配。语法有效的 glob 可能没选到任何文件，响应应能与“有可查文件但没有匹配”区分。知道有忽略、抽取失败、空正文或版本过期时，给原因和少量可核对的文件。覆盖信息不可用时明确标记未知。全文可用而向量未就绪时，允许返回全文结果并说明实际使用的路线。复用已有的新鲜度与覆盖信息，避免每次查询都额外调用状态工具。

**命中续读。** 搜索结果保留来源路径、标题路径、命中原文和位置，并携带足以判断是否同一源版本的线索。Agent 可以从这条命中按范围读前后文，Markdown 用章节或行范围，已抽取 PDF 用物理页和可用的区域映射。读到的附加段落也应带各自的出处。保持默认预览有界，对返回截断给出提示。命中对应的版本与当前文件不一致时，明确返回旧位置不可作为当前引用，并提供重新定位的路径。具体参数可以沿用现有工具或通过小范围试验选定。

**两类操作分别验收。** 命中续读回答“这处原文的上下文是什么”。下文的 PDF 精确核对回答“这个字面或正则在指定资料的哪些地方出现”。两者可以共享来源坐标和范围诊断。

<a id="p0-acceptance"></a>

#### 首批验收用例

| 固定输入 | 通过条件 | 保存的核验记录 |
| :--- | :--- | :--- |
| **无效范围与真实零命中**。同一已索引目录，分别传无效根目录、未选中任何文件的有效 glob、选中有正文文件的有效范围并查不存在的词 | 三类结果能区分。只有最后一类报告已覆盖范围内无匹配。若部分文件被跳过或索引未就绪，另给诊断 | 原请求、生效过滤、可查文件与返回状态 |
| **中文文件修改后重查**。先命中同一中文词，再修改原文并观察刷新前后 | 更新中或仍服务旧版本时可识别。更新后同一查询命中新正文，旧引文不会被当作新版证据。若某一路未就绪，响应指出实际使用的路线 | 两份原文、刷新状态、旧新响应及引用位置 |
| **文件对了，答案在另一节**。长 Markdown 开头重复问题，中间放干扰段，后文放标注答案 | 验收 Agent 实际收到的段落是否含答案。需要更多上下文时可沿正确命中读取相邻段落。改写文件后用旧命中续读，必须显式说明版本变化或定位失效 | 各路命中片段、最终预览、回读原文与发生变化的版本 |
| **PDF 相邻页上的例外**。已抽取的文字 PDF，主条款与例外分在相邻物理页 | 主条款命中后能原地续读到例外，两条引用都能打开核对。对同一原文，CLI 的 Direct/Server 与 MCP 使用可互相核对的页位置 | 原 PDF、标注页和引文、三种入口的搜索与续读响应 |
| **范围内枚举 PDF 字面命中**。固定条款编号与标注页，另做可读无匹配、抽取缺失、过期、输出截断的输入 | 完整覆盖时可枚举全部标注页。存在截断、不可读或过期时，报告尚未核查的范围。可读无匹配与未可靠核查分开呈现 | 查找条件、逐页预期、已命中页、未查范围及终止状态 |

首批用例是固定输入的回归检查，与 30 个真实任务的端到端基线分开汇报。端到端首轮记录**错误零命中率**（在已知有匹配材料的用例中，把范围或覆盖故障报成无匹配的比例）、**首条可引用证据耗时**、**必要证据找齐率**以及出处定位正确率。固定同一题的文档版本、Agent 配置和工具预算。记录候选、实际工具返回、后续读取与最终引用，按第 2.0 节标注第一次偏离预期的环节。

#### P0 关键待决策：Agent 怎样精确核对富文档？

以 *“请查出这份 PDF 里条款编号出现的所有页”* 为例，在同一批文档上比较默认工具集与两个候选方案（先验证已建索引的 PDF，待新格式打通后再扩展到 DOCX/PPTX）：

| 方案 | 接口约定 | 需要验证的代价与架构耦合 |
| :--- | :--- | :--- |
| **A. 按工作区能力条件开放 `zvec_grep_rg`** | 在包含富文档的工作区复用现有精确直搜工具；多工作区会话明确根目录与能力边界 | 动态工具变化能否被客户端稳定感知；普通代码任务会不会多绕一次工具 |
| **B. 在 `zvec_grep_search` 增加显式精确路由** | 通过参数指定字面或正则匹配，复用精确直搜实现，返回范围、截断与来源坐标 | Agent 是否混淆词法评分与精确枚举；在**未建索引目录**执行时是否与建库授权流冲突 |

- **淘汰线与选择依据**：固定 Agent、问题、文件版本与预算，覆盖原生文字、跨页命中、已改未刷新、零正文、无匹配五类输入，并用普通文本做回归。**直接淘汰**“把不可读正文静默报为零命中”“把旧坐标当作当前原文”或“静默截断”的方案；**决策时须确认能否平滑兼容 P1 的“未建索引单文件按需抽取”**。效果相近时优先复用已有工具且客户端发现最稳定的入口。

---

### 4.2 P1：按失败原因并行推进冷启动、格式穿透与排序实验

#### 1) 冷启动优化：先测多久能用，再测多久建完

以现有全量建库作对照，分开测**模型未缓存 / 已缓存 / 首次全量 / 小批增量**四种场景：

1. **分级建库**：扫描期间允许对普通文本立即 `--rg`；抽取分词后分批发布可查的 **FTS 快照**（标明已覆盖文件与失败项）；后台异步补算向量，未就绪前显式返回词法结果与进度，全量同版覆盖后再默认切回 Hybrid。
2. **控制重复计算**：按内容指纹、格式与解析器配置复用抽取结果；向量复用另须校验实际编码输入、模型版本与切片配置；不同路径保留各自坐标、过滤与删除状态（用改名、复制改单份、中断再恢复验证一致性）。
3. **模型档位对比**：独立评估轻量静态模型与上下文编码器的首次可用时间、全量建库耗时、内存与召回；若尝试“轻量首建 + 高阶后台切换”，需隔离向量空间并在全量校验后原子切换。
4. **验收口径**：从打开目录起记录首次正确匹配、首个 FTS 快照、全量 FTS 与 Hybrid 就绪时间，及峰值内存、写入量与前台查询 P95；中途文件变更时后台必须校验版本防止旧结果回写。

#### 2) 格式覆盖与 `--rg` 无索引穿透

按 P0 真实失败统计决定顺序（结论在演示文稿先做 PPTX，条款在 Word 先做 DOCX，文件对而页漏先改 PDF 定位），完成一项再选下一项：

| 格式方向 | 最小可用单位 | 必须一起验证的细节 |
| :--- | :--- | :--- |
| **DOCX / PPTX** | 节与段落；幻灯片及备注 | 标题层次、表格和批注归属；返回段落或 Slide 编号；原件更新后位置可复查 |
| **XLSX / CSV / TSV** | 工作表与行块，或带表头记录 | 列名、单元格范围、跨行字段；**补入的表头须标明来源，避免精确直搜误计为多次出现** |
| **HTML / MHTML / EPUB** | 去噪正文、Spine 顺序与章节 | 导航噪音剔除；原始位置与转换后正文的双向映射 |
| **EML / SRT / VTT** | 邮件正文与引用块；转录时间段 | 发件人、日期、会话、时间戳与多层引用块处理 |
| **IPYNB / JSON / YAML / TOML / XML** | Cell、记录、键路径或节点 | 区分代码与说明；保留父键路径与原始坐标；控制大记录切片 |

- **`--rg` 跨格式试点**：沿用 P0 选定入口，先试点**单个未建索引 PDF 的按需抽取**，测首次耗时、重复命中与缓存失效；严格区分当前文件、缓存抽取、过期抽取与原始字节匹配，在 CLI 与 MCP 页码/去重/截断完全对齐后再扩至其他格式，并评估纯 Rust 新增依赖与打包体积。

#### 3) 排序对照实验（与格式开发并行）

固定语料、查询、模型、分析器、预览预算与标注（换模型单列实验，不混入排序收益）：

| 实验 | 唯一变量 | 重点看什么 |
| :--- | :--- | :--- |
| **A. 基线** | 当前 Hybrid，保留 FTS、Vector 单路 | 分路丢失、RRF 融合损失、候选覆盖上限 |
| **B. 文本规则** | 对标题、祖先路径、文件名加权逐项消融 | 新增命中、误提纯标题/摘要、与已有元数据重复计权 |
| **C. 结果组织** | 近似副本去重、按文档归组、同文件衰减 | 多来源比较是否改善、单文档多证据是否受损、关键否定词是否被误折叠 |
| **D. Cross-Encoder** | 冻结 Top-50 候选，比对本地 Qwen3-Reranker / BGE 等 | `Recall@10`、`nDCG@10`、截断、冷启动、P50/P95 延迟、内存与模型体积 |
| **E. 上下文增强** | 注入路径、主标题、表头、父键并**重建索引** | 新增召回、建库成本、索引膨胀与映射（**与固定候选重排分开报告**） |
| **F. 组合验证** | 仅组合单项有效策略，在留出任务复验 | 端到端完成率、误用旧版比例、Agent 成本与退化案例 |

> **实验约束**：时间偏好仅在用户明确问近期材料时单测，并单列“最新草案与旧正式版冲突”样本；候选池内本身缺少证据时先修抽取与召回；远程重排另计数据发送范围、授权与调用成本。

---

### 4.3 P2–P3：导航、知识复用、显式图与视觉页面

- **P2（长文档导航、复用与显式文档图）**：
  1. **大纲与属性**：将基础续读扩为**章节树（Outline）+ 页码区间 + 长度提示**；解析 Markdown Frontmatter 的标签、别名、日期、作者与状态，并在非 Git 目录、高频追加日记、改名与删除下验证。
  2. **已有材料复用**：用 3.3 节的写作复用与工单分流任务实测按段落查旧材料、归组、排除自匹配与“无合适候选”表达；跨目录组合查询明示各范围状态。
  3. **显式文档图**：先解析 `[[Wikilinks]]`、相对链接与邮件 `Message-ID` / `In-Reply-To`，对照“纯混合 / 显式一跳 / 池内 PPR / 扩召回”并标注边来源；若一跳已覆盖主要缺口，优先保证改名、删除与重建后的边一致性。
- **P3（扫描件 OCR 与视觉页面检索）**：
  - 分建扫描文字、原生文字、跨页表格、图表与公式测试集；扫描件评估本地 OCR 识别与坐标回溯（`PP-DocLayout-S` 提供版面信号，识字需 OCR 或 VLM），配图与复杂表格对比正文检索、视觉页面检索与融合，同时计量页覆盖、定位正确率、单页耗时、索引膨胀与失败提示。

#### 阶段优先级动态调整触发器

- 真实任务大多因**扫描件不可读**中断 → **OCR 提前**；
- 使用者频繁从正确章节**反复翻找相邻页**才拿到答案 → **先强化续读与大纲**；
- 材料已抽取且证据稳定进池却**长期排在展示范围外** → **再重投精排**。  
*每轮迭代评审须明确列出：解决了哪些任务、引入了哪些退化，以及下轮选择的原因。*

---

<a id="appendix-audit"></a>

## 附录 A：代码实现与格式覆盖逐项审计（基线 `5164086b`）

### A.1 格式抽取路由与来源映射

索引以**文件**标识来源，**Entity** 为独立返回单元（如章节），**Fragment** 为实际进索引切片（长章节可拆多 Fragment，命中后可回读完整 Entity）。

| 材料 | 当前处理机制 | 边界说明 | 源码路径 |
| :--- | :--- | :--- | :--- |
| **Markdown、MDX 等** | 识别 ATX、Setext 标题，处理围栏代码块，保留 `heading`、`level`、祖先 `scope` 与原文坐标；无标题回退普通文本；精确直搜附带章节 | Frontmatter 属性、Wikilink 关系与跨片段表头缺专门处理 | [`catalog.rs`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/domain/source/format/catalog.rs) · [`markdown/mod.rs`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/extraction/extractors/markdown/mod.rs) · [`sections.rs`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/extraction/extractors/markdown/sections.rs) |
| **原生文字 PDF** | LiteParse + PDFium 提取结构、渲染页面，PP-DocLayout-S 辅助过滤配图文字并保护原生表格；转临时 Markdown 分节，映射回 1-based 物理页与左上角原点 72-DPI 矩形坐标 | 章节可跨多页；无原生文本时告警；复杂表格、公式与图中信息可能缺失；布局失败可回退原生文本 | [`pdf/README.md`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/extraction/extractors/pdf/README.md) · [`extraction/README.md`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/extraction/README.md) |
| **TXT、LOG、RST、Org、AsciiDoc、EML、MHTML、RTF、SRT、VTT** | 按行和长度预算切块，保留位置，过长单行另行拆分 | 邮件引用链、发言人、时间轴及富文本标记未转成独立可查字段 | [`plain_text.rs`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/extraction/extractors/plain_text.rs) |
| **CSV、TSV、JSON、JSONL、YAML、TOML、XML、INI、HCL；HTML、IPYNB、TeX** | 数据类走通用文本抽取；HTML/IPYNB/TeX 按类别路由后缺专用解析器时回退文本切分 | 后续块可能缺列名、父级键、Notebook Cell 与网页正文边界 | [`service/mod.rs`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/extraction/service/mod.rs) · [`extractors/mod.rs`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/extraction/extractors/mod.rs) |
| **DOCX、PPTX、XLSX、旧版 Office、EPUB、ODF、Pages、Keynote、MSG 等** | 格式目录可识别，普通文本索引缺正文解析入口 | 不能按扩展名断言覆盖；原始二进制匹配不保证正文覆盖 | [`catalog.rs`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/domain/source/format/catalog.rs) |
| **JPEG、PNG、WebP** | 远端主线已有整图抽取，保留图片字节和文件范围；当前 `supports_text_indexing` 排除图片 | 图中 OCR、PDF 图表检索与页面级视觉召回需分别建设 | [`image.rs`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/extraction/extractors/image.rs) · [`indexing/mod.rs`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/pipelines/indexing/mod.rs) |

### A.2 引擎关键参数、检索管线与入口规范

- **切片预算**：普通文本按 `185` UTF-16 码元 / 100 Token、高密度文本按 `100` 码元 / 100 Token 估算，重叠约 `15%` 向下取整；模型上限未知时采用 `3,600 / 540` 兜底；Markdown 向量元数据最多占预算 `1/4`。([`input_budget.rs`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/pipelines/indexing/input_budget.rs) · [`embedding_input.rs`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/extraction/embedding_input.rs))
- **分词与模型目录**：默认 `standard` + `lowercase`，内置 34 种词干预设与 `zh`（Jieba + lowercase），支持词典路径校验（[`fts_languages.rs`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/config/fts_languages.rs) · [`zvec.rs`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/storage/zvec.rs)）。远端主线模型目录共 17 个条目，涵盖 Potion、Bekko、BGE、MiniLM、Multilingual E5、GTE、Nomic、Jina Code、EmbeddingGemma、Qwen3 Embedding 与远程 Qwen（Model2Vec / ONNX / llama.cpp）([`entries.rs`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/models/catalog/entries.rs))。
- **召回、融合、排序与过滤**：[`context.rs`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/pipelines/indexed_search/context.rs) · [`indexing/pipeline.rs`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/pipelines/indexing/pipeline.rs) · [`indexed_search/pipeline.rs`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/pipelines/indexed_search/pipeline.rs) · [`ranking/README.md`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/pipelines/indexed_search/ranking/README.md) · [`reranking.rs`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/domain/model/reranking.rs) · [`api/context.rs`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/api/context.rs) · [`zg-engine/README.md`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/README.md)。
- **扫描、刷新、直搜与 MCP**：非 Git 索引存 `.zvec-grep/index`，默认忽略隐藏文件与 `logs/`、`locale/`、`translations/`、`*.po`。[`file_selection/README.md`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/file_selection/README.md) · [`policy.rs`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/file_selection/policy.rs) · [`zg-daemon/README.md`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-daemon/README.md) · [`direct_search/README.md`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/pipelines/direct_search/README.md) · [`zg-cli/src/lib.rs`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-cli/src/lib.rs) · [`zg-transport-mcp/src/lib.rs`](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-transport-mcp/src/lib.rs) · [MCP 参数变更 #509](https://github.com/zvec-ai/zvec-grep/pull/509)。

---

<a id="appendix-evidence"></a>

## 附录 B：评测原始数据与前沿研究映射

### B.1 纯检索基准（无 Agent，上游 PR #507）

运行 `48264153582`（基线 `0fd178ca`，候选 `4202b92d`），向量路使用 `local/bekko-256-int8`（256 维 INT8 静态嵌入，参见 [Bekko 说明](https://huggingface.co/hotchpotch/bekko-static-embedding-v1) 与 [模型配置](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/rust/crates/zg-engine/src/models/catalog/entries.rs)）。BEIR 与 DuRetrieval 经 MCP 每题每模式调用 5 次，PDF 经 CLI 调用 1 次，按独立问题计数。[原始评测评论](https://github.com/zvec-ai/zvec-grep/pull/507#issuecomment-7539107079) · [文本评测协议](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/benchmarks/zg-retrieval/expansion/README.md) · [PDF 页级协议](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/benchmarks/zg-retrieval/pdf/hr/README.md)

| 样本 | 指标 | FTS | Vector | Hybrid | 补充说明 |
| :--- | :--- | ---: | ---: | ---: | :--- |
| BEIR（4 个数据集共 20 题） | File Recall@10 | **71.04%** | 62.71% | 70.21% | 英文小样本 |
| DuRetrieval（10 个中文问题、100,001 段落） | File Recall@10 | 56.13% | 54.23% | **60.30%** | 每段单存一 Markdown；Hybrid File Hit@10 为 **100%** |
| ViDoRe v3 HR（50 题、14 份 PDF、1,110 页） | Page Recall@10 | **52.46%** | 37.30% | 50.70% | Hybrid File MRR@10 为 **87.20%** |

### B.2 Agent 端到端成本（BrowseComp-Plus 历史报告）

`zg 0.2.0` + `qwen/qwen3.7-text-embedding` + Jieba + `gpt-5.6-sol`（high），100,195 篇 Markdown 文档（213,103 个 Entity），100 题 × 3 次配对试验共 300 组。预建库耗时 **9,721.01 秒（约 2.70 小时）**、索引约 **7.90 GB**。[完整报告](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/benchmarks/browse-comp-plus/LATEST_REPORT.md) · [设计说明](https://github.com/zvec-ai/zvec-grep/blob/5164086b6cc436e3f6d12a5b9a915cc4abe833bb/benchmarks/browse-comp-plus/README_CN.md)

| 平均指标 | Baseline | 加入 `zg` | 变化 |
| :--- | ---: | ---: | ---: |
| 回答准确率 | 98.67% | 99.00% | +0.33 个百分点 |
| 输入 Token *(含缓存输入)* | 1,675,380 | 1,046,115 | **−37.56%** |
| 工具调用次数 | 25.42 | 14.36 | **−43.52%** |
| Agent 耗时 | 259.39 秒 | 159.31 秒 | **−38.58%** |

### B.3 研究成果与 `zg` 实验映射

| 方向 | 研究与系统线索 | 在 `zg` 上应验证的问题 |
| :--- | :--- | :--- |
| 推理型问题、长文档导航 | [BRIGHT](https://arxiv.org/abs/2407.12883)：SFR-Embedding-Mistral 的 nDCG@10 在 MTEB / BRIGHT 分别为 `59.0` / `18.3`，显式查询推理最高 `+12.2`；[PageIndex](https://github.com/VectifyAI/PageIndex) 用目录树逐层定位 | 同组长文档题测原始查询、查询改写与先读目录，计入多轮调用与时间 |
| 上下文化切片 | [Anthropic Contextual Retrieval](https://www.anthropic.com/news/contextual-retrieval)：Top-20 失败率 `5.7% → 2.9%`（上下文化向量+BM25 相对降 `49%`，加重排降 `67%`）；[Late Chunking](https://arxiv.org/abs/2409.04701)：长编码后、池化前切块 | 与 `zg` 现有标题/祖先前缀对照，分别测确定性元数据、上下文生成与延迟切片的建库成本和跨段指代收益 |
| 本地扩展与精排 | [QMD](https://github.com/tobi/qmd)：SQLite FTS5 + 向量 + 本地模型 + 查询扩展 + 重排 + MCP | 分别开关扩展和重排，测冷启动、内存、首条有效证据时间与长文本截断，先做固定候选离线回放 |
| Markdown 与 Agent 记忆 | [OpenClaw](https://docs.openclaw.ai/concepts/memory)、[memsearch](https://github.com/zilliztech/memsearch)（可读文件 + 混合索引）；[A-MEM](https://arxiv.org/abs/2502.12110)（动态关联更新） | 验证日记追加、改名、删除、近似副本与跨会话回查，写入准入交由调用方控制 |
| 多跳关联 | [HippoRAG](https://github.com/OSU-NLP-Group/HippoRAG) / [HippoRAG 2](https://arxiv.org/abs/2502.14802)（图 + PPR）；[LightRAG](https://arxiv.org/abs/2410.05779)（双层图与增量更新） | 先用显式链接与邮件回复关系做一跳实验，记录新增证据、无关扩展与建图/更新成本 |
| 视觉页面检索 | [ColPali](https://arxiv.org/abs/2407.01449)：页面图像与多向量匹配保留版面线索 | 按原生正文、扫描文字、图表与复杂版面分测页命中、可引用区域与索引膨胀，兼顾原页复核 |

<a id="appendix-agent-evidence"></a>

### B.4 近期外部案例的原始证据

**范围与证据类型。** 本轮检索窗口为 2026-10-14 至 2026-12-14。QMD 是用户工单及其复现或原型。MExAS 来自公开评测，本文检查了任务、标注、两条存档轨迹和预测，并从预测与标注的交集重算逐类命中。论文另有受控对照。本文未重跑第三方 Agent，这批定向样本也不能估计 zg 用户中的故障频率。

| 对应主文 | 可复核的记录 | 证据口径 |
| :--- | :--- | :--- |
| QMD 文件命中但预览错段 | [#1137](https://github.com/tobi/qmd/issues/1137) 保留 17 题章节命中表、原型方法、11 月 28 日的独立 SDK 复现脚本和偏移 `6676` / `0` | 原始切片只改预览选择是 `9/17 → 10–11/17`。`14–15/17` 同时改了切片。独立复现没有验证完整 MCP |
| QMD 更新与范围故障 | [#1185](https://github.com/tobi/qmd/issues/1185) 保留首次、改文件后两次查询、FTS 行变化和临时重建办法。[#1186](https://github.com/tobi/qmd/pull/1186) 是作者提交的修复与回归测试。[#1141](https://github.com/tobi/qmd/issues/1141) 保留错误集合与有效集合两次 MCP 请求 | 工单反馈与候选修复，未在 zg 上复现实例 |
| MExAS CUAD 查全 | [任务](https://huggingface.co/datasets/CogComp/MExAS/blob/main/data/cuad/question.json) · [50pct_s01 标注](https://huggingface.co/datasets/CogComp/MExAS/blob/main/data/cuad/corpora/50pct_s01.json) · [Codex run_1](https://huggingface.co/datasets/CogComp/MExAS/tree/main/agent_trajectories/gpt-6.1-sol_codex/cuad/50pct_s01/run_1) · [Claude Code run_1](https://huggingface.co/datasets/CogComp/MExAS/tree/main/agent_trajectories/opus-5.5_claude-code/cuad/50pct_s01/run_1) | 两组以各自的 `prediction.json` 的第 4 类与该切分标注取交集。`225/228` 与 `227/228` 是第 4 类的命中数，不能当作四类总分 |
| BrowseComp-Plus 纠错干预 | [论文 §5.2–5.5 和图 5](https://arxiv.org/html/2611.30243v1#S5) | 每次返回从 5 条增到 20 条，平均标注文档召回增 8.6 个百分点，正确页面打开率与正确率变化不明确。直接提供决定性片段在选定的 25 或 26 题干预中更有帮助，不能当作全量基准效果 |

**MExAS 定位与校验。** 记录号 `cec465d678` 属于第 4 类标注。Codex 解压后的轨迹第 34、41、55 行是按措辞初筛和补查，第 373 行生成最终答案与证据记录。Claude Code 主轨迹第 118–123 行记录了把 ID 当路径时的失败，以及改用 ID 查找后读到原文。复核可从各自运行目录取得预测和压缩轨迹，按下表校验本轮读取的原始文件。

| 原始文件 | SHA-256 |
| :--- | :--- |
| `50pct_s01.json` | `654c013e317bd90b5a27bba6b4baf299e901d4109c07cd6f0a0679d0426bd063` |
| Codex `trajectory/codex_session.jsonl.gz` | `0e7a6a58323fb2028d96b8aa9bef61e7edacbd2838609ef0a61d3639ca3b5699` |
| Claude Code `trajectory/main.jsonl.gz` | `c1bfee5db93ab425f3ee908438d5fccd4779ce176e171b403a099560c9ecb00b` |

---

<a id="appendix-repro"></a>

## 附录 C：四文件客户答复样例复现脚本（macOS / Linux）

请在**新开终端**中依次执行。脚本使用临时目录并通过 `ZVEC_GREP_HOME` 隔离配置，保留原始标题与空行以复现正文第 4 行坐标；复核结束后关闭终端即可（首次使用可能下载 `local/potion-code-16m-v2`；若 `zg` 版本或 `--status` 输出不同，排名可能变化）。

```bash
zg --version
sample_dir=$(mktemp -d) || exit 1
mkdir -p "$sample_dir/docs/current" "$sample_dir/docs/archive" "$sample_dir/docs/meetings"
cd "$sample_dir/docs" || exit 1
export ZVEC_GREP_HOME="$sample_dir/runtime"

cat > 'archive/七月版日志规则.md' <<'MARKDOWN'
# 七月版日志规则

## 标准版
标准版工作区的操作日志保留 30 天。本版于 2026 年 10 月 31 日停止适用。
MARKDOWN

cat > 'current/日志保留规则.md' <<'MARKDOWN'
# 日志保留规则

## 标准版
自 2026 年 11 月 1 日起，标准版工作区的操作日志保留 90 天。本条取代 7 月版规则。

## 适用范围
试用工作区单独执行《试用工作区说明》。
MARKDOWN

cat > 'current/试用工作区说明.md' <<'MARKDOWN'
# 试用工作区说明

## 操作记录
试用工作区的操作日志仅保留 7 天。标准版的保留期不适用于试用工作区。
MARKDOWN

cat > 'meetings/十二月讨论.md' <<'MARKDOWN'
# 十二月产品讨论

讨论建议把操作日志保留期统一延长到 180 天，覆盖标准版和试用工作区。提案尚未批准。
MARKDOWN

zg --index . --mode direct --embedding local/potion-code-16m-v2 --device cpu
zg --status --mode direct

zg --hybrid '客户问：标准版操作日志现在保留多久，试用工作区也一样吗？' --mode direct --limit 5 --preview full
zg --hybrid '客户问：标准版操作日志现在保留多久，试用工作区也一样吗？' -g 'current/**' --mode direct --limit 5 --preview full
zg --rg -n '90 天|7 天|30 天|180 天' .
```
