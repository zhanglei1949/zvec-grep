# 代码图谱检索源码索引

定位基于下列固定快照。行号是该快照的行号，GitHub 链接固定到提交；本地路径不承担版本固定。行范围为闭区间。

## 版本

| 系统 | 固定提交 | 本地源码位置 |
| --- | --- | --- |
| CodeGraph | `f72c9d2efb14454ff4f9fd7b8460abd82f19a287` | `/path/to/local-user/code/alibaba/dev/codegraph` |
| graphify | `33362d969292b57eda82f3fbd9eb5f3f5bc9bbc2` | `/path/to/local-user/code/alibaba/dev/graphify` |
| GitNexus | `d9d5775cdd2ad1633035f74f7fdf9b0d553bbb2f` | 指定版本的临时稀疏 checkout；后续使用固定链接 |
| codebase-memory-mcp | `ff812bfdf07b24b94a6210ed7d6bc27d6c5b8ebd` | 指定版本的临时稀疏 checkout；后续使用固定链接 |
| LocAgent | `4935b557326c154bad8e8dcf3747cc8d32d1f387` | 指定版本的临时稀疏 checkout；后续使用固定链接 |
| zg 当前 main | `08120405e7c324eb0ae54dc95fa0c2fa0bd49954` | `/path/to/local-user/code/github/zvec-grep` |
| zg 先前图功能分支 | `3f01d0b1350ada0354ab285bf2403a500727a333` | Git 历史对象；不对应当前工作树 |

CodeGraph 和 graphify 的未跟踪 `.zvec-grep/` 缓存不参与源码证据。zg 工作树原有未跟踪的 knowledge 构建记录与 rust/thirdparty 内容不参与上述版本的实现判断。

## CodeGraph

| ID | 文件与行号 | 符号与支持的结论 | 固定源码 |
| --- | --- | --- | --- |
| CG1 | `src/context/index.ts:65–181`；`src/search/query-utils.ts:230–307` | `extractSymbolsFromQuery`、`extractSearchTerms`，符号提取、复合名拆词与词干 | [符号提取](https://github.com/colbymchenry/codegraph/blob/f72c9d2efb14454ff4f9fd7b8460abd82f19a287/src/context/index.ts#L65-L181) · [查询分词](https://github.com/colbymchenry/codegraph/blob/f72c9d2efb14454ff4f9fd7b8460abd82f19a287/src/search/query-utils.ts#L230-L307) |
| CG2 | `src/db/queries.ts:1875–1940,2238–2326` | `searchNodes`、`searchNodesFTS`，FTS、LIKE、模糊回退与字段权重 | [搜索渠道](https://github.com/colbymchenry/codegraph/blob/f72c9d2efb14454ff4f9fd7b8460abd82f19a287/src/db/queries.ts#L1875-L1940) · [FTS](https://github.com/colbymchenry/codegraph/blob/f72c9d2efb14454ff4f9fd7b8460abd82f19a287/src/db/queries.ts#L2238-L2326) |
| CG3 | `src/index.ts:3242–3263`；`src/context/index.ts:498–565,1080–1305` | 名称分词词表补充、种子合并与双向 BFS；按入口与文件控制候选 | [词表种子](https://github.com/colbymchenry/codegraph/blob/f72c9d2efb14454ff4f9fd7b8460abd82f19a287/src/index.ts#L3242-L3263) · [图扩展](https://github.com/colbymchenry/codegraph/blob/f72c9d2efb14454ff4f9fd7b8460abd82f19a287/src/context/index.ts#L1215-L1305) |
| CG4 | `src/mcp/tools.ts:4343–4397,4552–4557` | `computeGraphRelevance`，边集合、无向邻接、α=0.25、25 轮；explore 的参数 | [RWR](https://github.com/colbymchenry/codegraph/blob/f72c9d2efb14454ff4f9fd7b8460abd82f19a287/src/mcp/tools.ts#L4343-L4397) · [入口参数](https://github.com/colbymchenry/codegraph/blob/f72c9d2efb14454ff4f9fd7b8460abd82f19a287/src/mcp/tools.ts#L4552-L4557) |
| CG5 | `src/mcp/tools.ts:5200–5425` | 节点质量汇总到文件、命名对象保护、相关性过滤与文件排序 | [文件排名](https://github.com/colbymchenry/codegraph/blob/f72c9d2efb14454ff4f9fd7b8460abd82f19a287/src/mcp/tools.ts#L5200-L5425) |
| CG6 | `src/mcp/tools.ts:3705–3760`；`src/graph/named-symbol-flow.ts:121–168` | 命名符号路径和调用点；普通 explore 路径最多一个连续未命名桥接节点 | [路径渲染](https://github.com/colbymchenry/codegraph/blob/f72c9d2efb14454ff4f9fd7b8460abd82f19a287/src/mcp/tools.ts#L3705-L3760) · [路径约束](https://github.com/colbymchenry/codegraph/blob/f72c9d2efb14454ff4f9fd7b8460abd82f19a287/src/graph/named-symbol-flow.ts#L121-L168) |
| CG7 | `src/mcp/tools.ts:5508–5585,6806–6845` | `bodyFocusLines` 与源码区间，围绕锚点和调用行组织内容 | [关注行](https://github.com/colbymchenry/codegraph/blob/f72c9d2efb14454ff4f9fd7b8460abd82f19a287/src/mcp/tools.ts#L5508-L5585) · [代码区间](https://github.com/colbymchenry/codegraph/blob/f72c9d2efb14454ff4f9fd7b8460abd82f19a287/src/mcp/tools.ts#L6806-L6845) |

本地入口：[ContextBuilder](/path/to/local-user/code/alibaba/dev/codegraph/src/context/index.ts:498)、[explore](/path/to/local-user/code/alibaba/dev/codegraph/src/mcp/tools.ts:4409)、[RWR](/path/to/local-user/code/alibaba/dev/codegraph/src/mcp/tools.ts:4343)。

## graphify

| ID | 文件与行号 | 符号与支持的结论 | 固定源码 |
| --- | --- | --- | --- |
| GF1 | `graphify/skills/codex/references/query.md:23–80` | 技能要求从实际词表选择最多 12 个 token；CLI 缺少同义和跨语言语义转换 | [Agent 查询改写](https://github.com/Graphify-Labs/graphify/blob/33362d969292b57eda82f3fbd9eb5f3f5bc9bbc2/graphify/skills/codex/references/query.md#L23-L80) |
| GF2 | `graphify/serve.py:272–323,472–639` | `_query_terms`、`_compute_idf`、`_score_query`，词法层级与覆盖率 | [查询词与 IDF](https://github.com/Graphify-Labs/graphify/blob/33362d969292b57eda82f3fbd9eb5f3f5bc9bbc2/graphify/serve.py#L272-L323) · [评分](https://github.com/Graphify-Labs/graphify/blob/33362d969292b57eda82f3fbd9eb5f3f5bc9bbc2/graphify/serve.py#L472-L639) |
| GF3 | `graphify/serve.py:666–755` | `_pick_seeds`，得分窗口和逐词代表种子 | [种子选择](https://github.com/Graphify-Labs/graphify/blob/33362d969292b57eda82f3fbd9eb5f3f5bc9bbc2/graphify/serve.py#L666-L755) |
| GF4 | `graphify/serve.py:934–990,1197–1256` | BFS/DFS、hub 阈值、查询深度与上下文过滤的主调用链 | [遍历](https://github.com/Graphify-Labs/graphify/blob/33362d969292b57eda82f3fbd9eb5f3f5bc9bbc2/graphify/serve.py#L934-L990) · [查询入口](https://github.com/Graphify-Labs/graphify/blob/33362d969292b57eda82f3fbd9eb5f3f5bc9bbc2/graphify/serve.py#L1197-L1256) |
| GF5 | `graphify/serve.py:992–1155` | `_subgraph_to_text`，种子优先、源码与关系位置、输出预算分支 | [结果渲染](https://github.com/Graphify-Labs/graphify/blob/33362d969292b57eda82f3fbd9eb5f3f5bc9bbc2/graphify/serve.py#L992-L1155) |

本地入口：[主查询](/path/to/local-user/code/alibaba/dev/graphify/graphify/serve.py:1197)、[技能改写](/path/to/local-user/code/alibaba/dev/graphify/graphify/skills/codex/references/query.md:23)。

## GitNexus

| ID | 文件与行号 | 符号与支持的结论 | 固定源码 |
| --- | --- | --- | --- |
| GN1 | `gitnexus/src/mcp/local/local-backend.ts:3700–3848` | `_queryImpl`，双路召回、按 nodeId 合并、主入口 RRF | [主查询](https://github.com/abhigyanpatwari/GitNexus/blob/d9d5775cdd2ad1633035f74f7fdf9b0d553bbb2f/gitnexus/src/mcp/local/local-backend.ts#L3700-L3848) |
| GN2 | `gitnexus/src/core/search/bm25-index.ts:226–261`；`gitnexus/src/core/search/fts-schema.ts:24–60` | 按文件累计最佳 3 个符号命中；全文索引字段 | [FTS 聚合](https://github.com/abhigyanpatwari/GitNexus/blob/d9d5775cdd2ad1633035f74f7fdf9b0d553bbb2f/gitnexus/src/core/search/bm25-index.ts#L226-L261) · [索引字段](https://github.com/abhigyanpatwari/GitNexus/blob/d9d5775cdd2ad1633035f74f7fdf9b0d553bbb2f/gitnexus/src/core/search/fts-schema.ts#L24-L60) |
| GN3 | `gitnexus/src/mcp/local/local-backend.ts:4490–4555,4683–4735,4850–4893` | `bm25Search`、`semanticSearch`，符号恢复与最佳 chunk 的位置 | [词法符号恢复](https://github.com/abhigyanpatwari/GitNexus/blob/d9d5775cdd2ad1633035f74f7fdf9b0d553bbb2f/gitnexus/src/mcp/local/local-backend.ts#L4490-L4555) · [向量检索](https://github.com/abhigyanpatwari/GitNexus/blob/d9d5775cdd2ad1633035f74f7fdf9b0d553bbb2f/gitnexus/src/mcp/local/local-backend.ts#L4683-L4735) |
| GN4 | `gitnexus/src/mcp/local/local-backend.ts:3888–3945,3970–4024,4118–4128` | STEP_IN_PROCESS、MEMBER_OF 与 priority 的实际公式 | [图成员查询](https://github.com/abhigyanpatwari/GitNexus/blob/d9d5775cdd2ad1633035f74f7fdf9b0d553bbb2f/gitnexus/src/mcp/local/local-backend.ts#L3888-L3945) · [流程排名](https://github.com/abhigyanpatwari/GitNexus/blob/d9d5775cdd2ad1633035f74f7fdf9b0d553bbb2f/gitnexus/src/mcp/local/local-backend.ts#L4118-L4128) |
| GN5 | `gitnexus/src/mcp/local/local-backend.ts:3742–3751,4207–4288` | 内容开关、可选链补充、返回三类对象、字符预算 | [默认内容策略](https://github.com/abhigyanpatwari/GitNexus/blob/d9d5775cdd2ad1633035f74f7fdf9b0d553bbb2f/gitnexus/src/mcp/local/local-backend.ts#L3742-L3751) · [结果与源码](https://github.com/abhigyanpatwari/GitNexus/blob/d9d5775cdd2ad1633035f74f7fdf9b0d553bbb2f/gitnexus/src/mcp/local/local-backend.ts#L4207-L4288) |
| GN6 | `gitnexus/src/mcp/local/query-process-attaches.ts:51–103` | 每个流程挂接命中，保留多流程归属，去重内容 | [process_symbols 组装](https://github.com/abhigyanpatwari/GitNexus/blob/d9d5775cdd2ad1633035f74f7fdf9b0d553bbb2f/gitnexus/src/mcp/local/query-process-attaches.ts#L51-L103) |
| GN7 | `gitnexus/src/core/ingestion/process-processor.ts:144–221,349–380`；`gitnexus/src/core/embeddings/text-generator.ts:118–166` | 离线流程检测；代码 embedding 的名称、注释和位置头部 | [静态流程](https://github.com/abhigyanpatwari/GitNexus/blob/d9d5775cdd2ad1633035f74f7fdf9b0d553bbb2f/gitnexus/src/core/ingestion/process-processor.ts#L144-L221) · [embedding 文本](https://github.com/abhigyanpatwari/GitNexus/blob/d9d5775cdd2ad1633035f74f7fdf9b0d553bbb2f/gitnexus/src/core/embeddings/text-generator.ts#L118-L166) |
| GN8 | `gitnexus-web/src/core/llm/agent.ts:71–112,384–405` | 调查循环提示与 `createReactAgent` 装配 | [规划与工具策略](https://github.com/abhigyanpatwari/GitNexus/blob/d9d5775cdd2ad1633035f74f7fdf9b0d553bbb2f/gitnexus-web/src/core/llm/agent.ts#L71-L112) · [Agent 创建](https://github.com/abhigyanpatwari/GitNexus/blob/d9d5775cdd2ad1633035f74f7fdf9b0d553bbb2f/gitnexus-web/src/core/llm/agent.ts#L384-L405) |
| GN9 | `gitnexus-web/src/core/llm/tools.ts:62–89,244–280,430–449` | search、Cypher、read 的执行位置 | [search](https://github.com/abhigyanpatwari/GitNexus/blob/d9d5775cdd2ad1633035f74f7fdf9b0d553bbb2f/gitnexus-web/src/core/llm/tools.ts#L62-L89) · [Cypher](https://github.com/abhigyanpatwari/GitNexus/blob/d9d5775cdd2ad1633035f74f7fdf9b0d553bbb2f/gitnexus-web/src/core/llm/tools.ts#L244-L280) · [read](https://github.com/abhigyanpatwari/GitNexus/blob/d9d5775cdd2ad1633035f74f7fdf9b0d553bbb2f/gitnexus-web/src/core/llm/tools.ts#L430-L449) |
| GN10 | `gitnexus-web/src/core/llm/tools.ts:250–276` | QUERY_VECTOR 分支直接返回 semantic search，没有继续执行余下 Cypher | [分支边界](https://github.com/abhigyanpatwari/GitNexus/blob/d9d5775cdd2ad1633035f74f7fdf9b0d553bbb2f/gitnexus-web/src/core/llm/tools.ts#L250-L276) |

## codebase-memory-mcp

| ID | 文件与行号 | 符号与支持的结论 | 固定源码 |
| --- | --- | --- | --- |
| CB1 | `src/pipeline/pass_semantic_edges.c:405–494` | `tokenize_call_neighbors`、`tokenize_node`，caller/callee 名称进入分词 | [调用上下文](https://github.com/DeusData/codebase-memory-mcp/blob/ff812bfdf07b24b94a6210ed7d6bc27d6c5b8ebd/src/pipeline/pass_semantic_edges.c#L405-L494) |
| CB2 | `src/pipeline/pass_semantic_edges.c:691–749,1253–1277,1389–1415`；`src/semantic/semantic.c:439–467` | IDF 加权词向量、节点和词向量的量化存储、预训练 token 与随机回退 | [节点表示](https://github.com/DeusData/codebase-memory-mcp/blob/ff812bfdf07b24b94a6210ed7d6bc27d6c5b8ebd/src/pipeline/pass_semantic_edges.c#L691-L749) · [词向量来源](https://github.com/DeusData/codebase-memory-mcp/blob/ff812bfdf07b24b94a6210ed7d6bc27d6c5b8ebd/src/semantic/semantic.c#L439-L467) |
| CB3 | `src/mcp/mcp.c:5488–5573,5633–5679` | 入口参数、FTS/语义互斥、关键词数组与独立结果集合 | [互斥检查](https://github.com/DeusData/codebase-memory-mcp/blob/ff812bfdf07b24b94a6210ed7d6bc27d6c5b8ebd/src/mcp/mcp.c#L5550-L5573) · [语义模式](https://github.com/DeusData/codebase-memory-mcp/blob/ff812bfdf07b24b94a6210ed7d6bc27d6c5b8ebd/src/mcp/mcp.c#L5633-L5679) |
| CB4 | `src/store/store.c:12704–12740,12773–12836,12916–13034` | token_vectors 查找、随机回退、最小余弦、自适应候选与 top-k | [关键词与评分](https://github.com/DeusData/codebase-memory-mcp/blob/ff812bfdf07b24b94a6210ed7d6bc27d6c5b8ebd/src/store/store.c#L12773-L12836) · [候选扩容](https://github.com/DeusData/codebase-memory-mcp/blob/ff812bfdf07b24b94a6210ed7d6bc27d6c5b8ebd/src/store/store.c#L12916-L13034) |
| CB5 | `src/mcp/mcp.c:5368–5379` | 语义结果列为 qn、label、file、score | [语义返回](https://github.com/DeusData/codebase-memory-mcp/blob/ff812bfdf07b24b94a6210ed7d6bc27d6c5b8ebd/src/mcp/mcp.c#L5368-L5379) |
| CB6 | `src/mcp/mcp.c:655–674,15044–15139` | `get_code_snippet`、源码/大纲模式、限定名与重载解析 | [接口](https://github.com/DeusData/codebase-memory-mcp/blob/ff812bfdf07b24b94a6210ed7d6bc27d6c5b8ebd/src/mcp/mcp.c#L655-L674) · [身份解析](https://github.com/DeusData/codebase-memory-mcp/blob/ff812bfdf07b24b94a6210ed7d6bc27d6c5b8ebd/src/mcp/mcp.c#L15044-L15139) |
| CB7 | `src/mcp/mcp.c:4494–4571`；`src/pipeline/pass_semantic_edges.c:906–930` | BM25 排序与名称类型加权；离线候选对调用多信号评分 | [BM25](https://github.com/DeusData/codebase-memory-mcp/blob/ff812bfdf07b24b94a6210ed7d6bc27d6c5b8ebd/src/mcp/mcp.c#L4494-L4571) · [离线评分](https://github.com/DeusData/codebase-memory-mcp/blob/ff812bfdf07b24b94a6210ed7d6bc27d6c5b8ebd/src/pipeline/pass_semantic_edges.c#L906-L930) |

## LocAgent

| ID | 文件与行号 | 符号与支持的结论 | 固定源码 |
| --- | --- | --- | --- |
| LA1 | `util/prompts/pipelines/auto_search_prompt.py:1–39,63–69` | 问题分解、模块线索、调用流程分析、最终位置输出与继续搜索提示 | [定位任务](https://github.com/gersteinlab/LocAgent/blob/4935b557326c154bad8e8dcf3747cc8d32d1f387/util/prompts/pipelines/auto_search_prompt.py#L1-L39) |
| LA2 | `plugins/location_tools/repo_ops/repo_ops.py:287–412,490–525,571–587` | `search_entity`、`search_code_snippets`，实体搜索与内容回退 | [实体搜索](https://github.com/gersteinlab/LocAgent/blob/4935b557326c154bad8e8dcf3747cc8d32d1f387/plugins/location_tools/repo_ops/repo_ops.py#L287-L412) · [统一搜索](https://github.com/gersteinlab/LocAgent/blob/4935b557326c154bad8e8dcf3747cc8d32d1f387/plugins/location_tools/repo_ops/repo_ops.py#L490-L525) |
| LA3 | `plugins/location_tools/repo_ops/repo_ops.py:969–1065` | `explore_tree_structure` 的方向、深度、类型过滤与依赖树输出 | [图探索](https://github.com/gersteinlab/LocAgent/blob/4935b557326c154bad8e8dcf3747cc8d32d1f387/plugins/location_tools/repo_ops/repo_ops.py#L969-L1065) |
| LA4 | `plugins/location_tools/repo_ops/repo_ops.py:689–710` | `get_entity_contents`，按实体 ID 读取完整内容 | [读取实体](https://github.com/gersteinlab/LocAgent/blob/4935b557326c154bad8e8dcf3747cc8d32d1f387/plugins/location_tools/repo_ops/repo_ops.py#L689-L710) |
| LA5 | `plugins/location_tools/retriever/bm25_retriever.py:72–110,123–163` | 源码分块 BM25 与实体 ID BM25；Python 和测试过滤边界 | [内容索引](https://github.com/gersteinlab/LocAgent/blob/4935b557326c154bad8e8dcf3747cc8d32d1f387/plugins/location_tools/retriever/bm25_retriever.py#L72-L110) · [实体索引](https://github.com/gersteinlab/LocAgent/blob/4935b557326c154bad8e8dcf3747cc8d32d1f387/plugins/location_tools/retriever/bm25_retriever.py#L123-L163) |

## zg

| ID | 版本与文件行号 | 符号与支持的结论 | 固定源码 |
| --- | --- | --- | --- |
| ZG1 | 当前 main；`rust/crates/zg-engine/src/pipelines/indexed_search/pipeline.rs:205–245` | 主链路的候选召回、RRF、规则排序与返回 | [主搜索](https://github.com/zhanglei1949/zvec-grep/blob/08120405e7c324eb0ae54dc95fa0c2fa0bd49954/rust/crates/zg-engine/src/pipelines/indexed_search/pipeline.rs#L205-L245) |
| ZG2 | 当前 main；`rust/crates/zg-engine/src/pipelines/indexed_search/service.rs:119–139,201–236` | 查询存储与上下文构造，打开图存储不等于执行图扩展 | [主查询服务](https://github.com/zhanglei1949/zvec-grep/blob/08120405e7c324eb0ae54dc95fa0c2fa0bd49954/rust/crates/zg-engine/src/pipelines/indexed_search/service.rs#L119-L139) |
| ZG3 | 当前 main；`rust/crates/zg-transport-mcp/src/lib.rs:372–438` | 独立 `relationship_query`、callers、callees 工具入口 | [关系查询入口](https://github.com/zhanglei1949/zvec-grep/blob/08120405e7c324eb0ae54dc95fa0c2fa0bd49954/rust/crates/zg-transport-mcp/src/lib.rs#L372-L438) |
| ZG4 | 先前图分支；`rust/crates/zg-knowledge/src/query/explore/augment.rs:35–118` | augment 的种子扩展与 `hits: hits.clone()` | [该分支增强实现](https://github.com/zhanglei1949/zvec-grep/blob/3f01d0b1350ada0354ab285bf2403a500727a333/rust/crates/zg-knowledge/src/query/explore/augment.rs#L35-L118) |
| ZG5 | 先前图分支；`rust/crates/zg-engine/src/pipelines/indexed_search/service.rs:292–345` | constrain 先解析 scope，再通过 scoped_storage 检索 | [该分支范围约束](https://github.com/zhanglei1949/zvec-grep/blob/3f01d0b1350ada0354ab285bf2403a500727a333/rust/crates/zg-engine/src/pipelines/indexed_search/service.rs#L292-L345) |

本地当前入口：[搜索流水线](/path/to/local-user/code/github/zvec-grep/rust/crates/zg-engine/src/pipelines/indexed_search/pipeline.rs:205)、[关系工具](/path/to/local-user/code/github/zvec-grep/rust/crates/zg-transport-mcp/src/lib.rs:403)。历史分支对象可在仓库内用 `git show 3f01d0b1:<文件路径>` 检查；历史链接的远端可见性取决于该提交是否仍在远端可访问历史中。
