//! Readable evidence for a bounded traversal. Arrows always point to the callee.
use schemars::JsonSchema;
use serde::Deserialize;
use std::fmt::Write;
use zg_engine::api::relationships::{CallPathEdge, CallPathResult, Direction, SymbolDefinition};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct CallPathInput {
    /// Absolute workspace root.
    pub root: String,
    /// Indexed symbol name, Class.method, Class::method or ::top_level.
    pub symbol: String,
    /// Follow incoming (callers) or outgoing (callees) calls.
    pub direction: CallDirection,
    /// Exact repository-relative definition file. Only limits the starting symbol.
    #[schemars(extend("type" = "string"))]
    pub file: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(super) enum CallDirection {
    Callers,
    Callees,
}

impl From<CallDirection> for Direction {
    fn from(d: CallDirection) -> Self {
        match d {
            CallDirection::Callers => Self::In,
            CallDirection::Callees => Self::Out,
        }
    }
}

fn definition(s: &SymbolDefinition) -> String {
    format!("{} ({}:{})", s.name, s.file_path.display(), s.start_line)
}

fn record(edge: &CallPathEdge) -> String {
    let endpoint = |s: &Option<SymbolDefinition>| {
        s.as_ref()
            .map(definition)
            .unwrap_or_else(|| "[definition unavailable]".into())
    };
    let mut out = format!(
        "  {} → {}\n    {}",
        endpoint(&edge.caller),
        endpoint(&edge.callee),
        edge.file.display()
    );
    if let Some(line) = edge.line {
        write!(out, ":{line}").unwrap();
        if let Some(column) = edge.column {
            write!(out, ":{}", column.saturating_add(1)).unwrap();
        }
    }
    if let Some(text) = &edge.snippet {
        write!(out, "  {text}").unwrap();
    } else {
        out.push_str("  [indexed call line unavailable]");
    }
    if edge.additional_sites > 0 {
        write!(
            out,
            "  (+{} other indexed call site(s) seen)",
            edge.additional_sites
        )
        .unwrap();
    }
    out
}

const LIMIT: usize = 4000;
const OMITTED: &str = "\nTruncated: traversal or display budget reached.";
pub(super) fn render(result: &CallPathResult, direction: Direction) -> String {
    let mut records = Vec::new();
    let mut truncated = false;
    match result {
        CallPathResult::Missing(suggestions) => {
            records.push("No matching starting symbol.".into());
            records.extend(
                suggestions
                    .iter()
                    .map(|s| format!("  Suggested: {}", definition(s))),
            );
        }
        CallPathResult::Ambiguous {
            definitions,
            truncated: more,
        } => {
            truncated = *more;
            records.push(
                "Ambiguous starting symbol. Retry with a qualified name or exact file.".into(),
            );
            records.extend(definitions.iter().map(definition));
        }
        CallPathResult::Found {
            root,
            direct,
            further,
            truncated: more,
        } => {
            truncated = *more;
            records.push(format!("Start: {}", definition(root)));
            if direct.is_empty() {
                records.push("No resolved calls in this direction in the index.".into());
            }
            for (label, edges) in [
                (
                    if direction == Direction::In {
                        "Direct callers"
                    } else {
                        "Direct callees"
                    },
                    direct,
                ),
                ("One more hop", further),
            ] {
                for (i, edge) in edges.iter().enumerate() {
                    let row = record(edge);
                    records.push(if i == 0 {
                        format!("{label}\n{row}")
                    } else {
                        row
                    });
                }
            }
        }
    }
    let mut output = String::new();
    let mut size = 0;
    for row in records {
        let extra = row.chars().count() + usize::from(!output.is_empty());
        if size + extra + OMITTED.len() > LIMIT {
            truncated = true;
            break;
        }
        if !output.is_empty() {
            output.push('\n');
        }
        output.push_str(&row);
        size += extra;
    }
    if truncated {
        output.push_str(OMITTED);
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PATH_TOOL_NAME, ZvecGrepMcpServer};
    use rmcp::{ServiceExt, model::CallToolRequestParams};
    use serde_json::{Value, json};
    use std::sync::Arc;
    use zg_engine::ZvecGrep;

    #[tokio::test]
    async fn agent_paths_protocol_exposes_only_the_expected_read_only_contract() {
        let server = ZvecGrepMcpServer::agent_paths_direct(Arc::new(ZvecGrep::new()));
        let (a, b) = tokio::io::duplex(32_768);
        let task = tokio::spawn(async move { server.serve(a).await.unwrap().waiting().await });
        let client = ().serve(b).await.unwrap();
        let instructions = client.peer_info().unwrap().instructions.clone().unwrap();
        assert!(instructions.contains(PATH_TOOL_NAME));
        assert!(!instructions.contains("zvec_grep_callers"));
        let tools = client.list_tools(Default::default()).await.unwrap().tools;
        assert_eq!(
            tools.iter().map(|t| t.name.as_ref()).collect::<Vec<_>>(),
            ["zvec_grep_search", PATH_TOOL_NAME]
        );
        let tool = &tools[1];
        assert!(
            tool.description
                .as_ref()
                .unwrap()
                .contains("no resolved calls")
        );
        assert_eq!(
            tool.annotations.as_ref().unwrap().read_only_hint,
            Some(true)
        );
        let schema = serde_json::to_value(&tool.input_schema).unwrap();
        let keys = |v: &Value| {
            v.as_array()
                .unwrap()
                .iter()
                .map(|s| s.as_str().unwrap().to_owned())
                .collect::<std::collections::BTreeSet<_>>()
        };
        assert_eq!(schema["properties"].as_object().unwrap().len(), 4);
        assert_eq!(
            keys(&schema["required"]),
            keys(&json!(["root", "symbol", "direction"]))
        );
        assert!(schema["properties"].get("file").is_some());
        for (name, args) in [
            ("zvec_grep_callers", json!({"root":"/repo","symbol":"a"})),
            (
                PATH_TOOL_NAME,
                json!({"root":"/repo","symbol":"a","direction":"both"}),
            ),
            (
                PATH_TOOL_NAME,
                json!({"root":"/repo","symbol":"a","direction":"callees","max_hops":2}),
            ),
        ] {
            let result = client
                .call_tool(
                    CallToolRequestParams::new(name)
                        .with_arguments(args.as_object().unwrap().clone()),
                )
                .await;
            assert!(
                result.is_err() || result.as_ref().is_ok_and(|r| r.is_error == Some(true)),
                "{name} accepted {args}: {result:?}"
            );
        }
        client.cancel().await.unwrap();
        task.await.unwrap().unwrap();
    }

    #[test]
    fn render_bounds_unicode_and_keeps_complete_edge_records() {
        let location = SymbolDefinition {
            name: "符".repeat(34),
            file_path: "入口.py".into(),
            start_line: 1,
            end_line: 2,
        };
        let edges = (0..100)
            .map(|_| CallPathEdge {
                caller: Some(location.clone()),
                callee: Some(location.clone()),
                file: "入口.py".into(),
                line: Some(2),
                column: Some(1),
                snippet: Some("界".repeat(160)),
                additional_sites: 0,
            })
            .collect();
        let text = render(
            &CallPathResult::Found {
                root: location,
                direct: edges,
                further: Vec::new(),
                truncated: false,
            },
            Direction::Out,
        );
        assert!(text.chars().count() <= LIMIT && text.ends_with(OMITTED));
        assert!(text.trim_end_matches(OMITTED).ends_with(&"界".repeat(160)));
    }

    // Point this at the saved daemon tools/call captures to check direct/server parity.
    #[tokio::test]
    #[ignore = "requires the frozen source indexes referenced by the local MCP capture"]
    async fn direct_matches_frozen_daemon_capture() {
        let examples: Vec<Value> = serde_json::from_slice(
            &std::fs::read(std::env::var("ZG_CALL_PATH_CAPTURE").unwrap()).unwrap(),
        )
        .unwrap();
        let server = ZvecGrepMcpServer::agent_paths_direct(Arc::new(ZvecGrep::new()));
        let (a, b) = tokio::io::duplex(32_768);
        let task = tokio::spawn(async move { server.serve(a).await.unwrap().waiting().await });
        let client = ().serve(b).await.unwrap();
        for example in examples {
            let actual =
                client
                    .call_tool(CallToolRequestParams::new(PATH_TOOL_NAME).with_arguments(
                        example["params"]["arguments"].as_object().unwrap().clone(),
                    ))
                    .await
                    .unwrap();
            assert_eq!(
                serde_json::to_value(actual).unwrap(),
                example["response"]["result"]
            );
        }
        client.cancel().await.unwrap();
        task.await.unwrap().unwrap();
    }
}
