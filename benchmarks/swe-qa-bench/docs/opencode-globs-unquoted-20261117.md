# OpenCode + globs 缺引号：MCP 参数兼容性问题

记录日期：2026-11-17。用于跟踪 zvec-grep 的 Agent/MCP 兼容性；产品修复未实施，没有追加模型请求或评测。

## 已确认的现象

在 OpenCode 1.18.4 + GLM-5.2/MaaS 流式接口下，Agent 已选择 callees，但上游 SSE 返回的 `globs` 路径缺少 JSON 引号。OpenCode 在执行前解析失败，未发送 MCP `tools/call`。

合法示例已经同时进入实际请求的 AGENTS.md 和 MCP instructions：

```json
{"root":"/app","symbol":"Coordinates.update","globs":"xarray/core/coordinates.py","limit":20}
```

实际接口参数：

```text
{"root": "/app", "symbol": "Coordinates.update", "globs": xarray/core/coordinates.py, "limit": 20}
```

错误为 `JSON Parse error: Unexpected identifier "xarray"`。5 个预定新会话中，8 次 callees 尝试全部因此失败，实际 MCP 关系查询为 0；4 个会话完成回答，1 个在 900 秒终止。

超时会话先出现 4 次非法 callees 参数，随后上游连续 264 次返回内部工具名 `invalid`。OpenCode 的错误回填与跨消息重复检测未能终止该循环。这是独立的客户端恢复问题，zg 没有收到这些查询。

## 已确认与待确认的边界

- 请求中的 `$defs` 和 `$ref` 完整保留，合法示例符合实际 schema。
- 原始接口 SSE 已经缺引号，不能归因于 OpenCode 的本地 JSON 解析器去掉了引号。
- GLM/MaaS 的转换前 XML/token 和部署 parser 版本未取得，不能认定基础模型或某个服务端解析器为唯一根因。
- zg 的 `globs` 是合法的字符串／数组／规则对象数组联合类型，但可能触发服务端工具解析兼容问题。
- 当前没有关系查询执行或返回，因此不能据此判断图索引或 caller/callee 返回质量。

## 版本与历史复现条件

- Rust candidate：`85cb58345dac16ac62d85ae99365869cebcc8304`。
- Harness：`16d0b34262f115dc47946231534a09c40e7623b1`。
- OpenCode：1.18.4；GLM-5.2；`@ai-sdk/openai-compatible`；流式 SSE。
- temperature=0，seed=42，thinking=true，reasoning_effort=high，max_tokens=32000，tool_choice=auto。
- Xarray：`40119bf35c53fc222934894d842cfc07b2e264bf`，原题 `xarray:32`，relationships 工具组，图索引就绪。
- 各会话使用独立 config/data/state/cache，首个答题请求只有 system/user，包含两层一致指导与合法调用示例。
- 启动使用 `--dangerously-skip-permissions`，没有配置 agent steps 上限，外部超时为 900 秒。
- 历史 Actions：[43846728650](https://github.com/zhanglei1949/zvec-grep/actions/runs/43846728650)。此版本证据不代表当前 main、其他 provider 或 OpenCode V2。

## 离线检查的含义

离线脚本读取归档的真实 schema，用人为构造的 GLM XML 工具参数驱动公开 vLLM parser 的相关函数。它不运行 OpenCode、不调用模型，也不执行 MCP。

公开实现对直接 `type: string` 与嵌套引用联合类型的处理不同，可产生不带引号的部分 JSON。该合成样本还可能因前缀不一致而缺少结束括号，不是线上 SSE 的逐字复现。

30 组合法参数、4 种字符分块宽度的结果：

| Schema 候选 | 合法 JSON | 原参数值保持一致 |
|---|---:|---:|
| 原 schema | 105/120 | 96/120 |
| 展开引用与 union | 120/120 | 36/120 |
| 补充直接 type 联合声明 | 120/120 | 36/120 |
| 规范规则数组 | 120/120 | 120/120 |

简单展开 union 会把部分数组转成字符串，不能仅凭 JSON 合法判定修复。提取的现有 Rust 反序列化和归一化逻辑检查了 50 组参数，30 组接收、20 组拒绝；30 组合法旧输入转为规范表示后的过滤规则完全一致。

## zg 侧候选路线，尚未实施

保留旧 `/mcp` 的 schema、参数及默认行为，另提供显式选择的规范 schema 入口。同名 callers/callees 使用内联规则数组表示 `globs`，继续复用 `RelationshipInput`、归一化及查询执行逻辑，保留规则顺序、排除项和大小写标志。

这是候选兼容措施，不是已验证的线上修复；仅调整 zg 也无法终止尚未到达 MCP 的 OpenCode `invalid` 循环。

## 本地证据

- [五会话报告](caller-callee-fresh-json-20261116.md)。
- [原始请求、响应和工具轨迹入口](/path/to/local-user/.codex/visualizations/2026/11/16/01a1e225-1c10-7bd1-ae5c-3941501311dd/fresh-guidance-json-e2e/EVIDENCE.md)。
- [客户端与公开解析器检查](/path/to/local-user/.codex/visualizations/2026/11/16/01a1e225-1c10-7bd1-ae5c-3941501311dd/parameter-parser-audit-20261117/summary.json)。
- [zg 兼容方案离线检查](/path/to/local-user/.codex/visualizations/2026/11/16/01a1e225-1c10-7bd1-ae5c-3941501311dd/zg-only-schema-offline-20261117/summary.json)。

原始 Actions artifact 为 `zg-diagnostic-fresh-guidance-e2e-xarray-32-43846728650`，archive SHA256：`d0a979440fd1a4cd69e654ded2954c45082a567ecc911ddfda802eb6e74089b2`。

## Issue

已创建上游 [zvec-ai/zvec-grep #426](https://github.com/zvec-ai/zvec-grep/issues/426)：
`[Bug]: OpenCode + GLM: unquoted globs blocks relationship tool calls`。

公开 issue 使用独立的精简脱敏正文，通用示例为 `Example.update` 和 `src/example.py`，不是声称可独立复现的原始请求。完整评测题目、运行标识、会话轨迹、本机路径、密钥和 MaaS 私有 endpoint 未加入公开正文；详细证据保留在本地记录中。未修改产品代码或启动新评测。
