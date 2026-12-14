//! MCP schema and direct structure evidence for symbol navigation.
mod budget;
pub(super) mod merged;
use schemars::JsonSchema;
use serde::Deserialize;
use std::fmt::Write;
use zg_engine::api::relationships::{
    CallPathResult, MAX_EXPLORE_SYMBOLS, MAX_RELATIONSHIP_SYMBOL_CHARS,
};
use zg_engine::api::relationships::{
    Direction, ExploreContext, ExploreRelation, ExploreResult, GraphEdgeKind, SymbolDefinition,
};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct ExploreInput {
    /// Absolute workspace root.
    pub root: String,
    /// One name or an array of up to three names or repository-relative file:line locations (1-based enclosing symbol). Accepts Class.method, Class::method and ::top_level.
    pub symbol: Targets,
    /// Omit for an overview. Focus on one relation to see more results.
    #[serde(default)]
    pub relation: Relation,
    /// Exact repository-relative definition file, only for a single target.
    #[schemars(extend("type" = "string"))]
    pub file: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
#[schemars(inline)]
pub(super) enum Targets {
    One(#[schemars(length(min = 1, max = MAX_RELATIONSHIP_SYMBOL_CHARS))] String),
    Many(#[schemars(length(min = 1, max = MAX_EXPLORE_SYMBOLS))] Vec<String>),
}

impl Targets {
    pub fn split(self) -> Option<(String, Vec<String>)> {
        match self {
            Self::One(name) => Some((name, vec![])),
            Self::Many(names) if names.len() <= MAX_EXPLORE_SYMBOLS => {
                let mut names = names.into_iter();
                Some((names.next()?, names.collect()))
            }
            Self::Many(_) => None,
        }
    }
}

#[derive(Debug, Default, Deserialize, serde::Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(super) enum Relation {
    #[default]
    Overview,
    Callers,
    Callees,
    Members,
    Supertypes,
    Subtypes,
}

impl From<Relation> for ExploreRelation {
    fn from(value: Relation) -> Self {
        match value {
            Relation::Overview => Self::Overview,
            Relation::Callers => Self::Callers,
            Relation::Callees => Self::Callees,
            Relation::Members => Self::Members,
            Relation::Supertypes => Self::Supertypes,
            Relation::Subtypes => Self::Subtypes,
        }
    }
}

fn definition(symbol: &SymbolDefinition) -> String {
    let location = format!("{}:{}", symbol.file_path.display(), symbol.start_line);
    if symbol.start_line == symbol.end_line {
        format!("{} ({location})", symbol.name)
    } else {
        format!("{} ({location}-{})", symbol.name, symbol.end_line)
    }
}

pub(super) fn render(result: &ExploreResult, relation: ExploreRelation) -> String {
    let targets: Vec<_> = match result {
        ExploreResult::Batch(items) => items
            .iter()
            .map(|(name, result)| (Some(name.as_str()), result))
            .collect(),
        _ => vec![(None, result)],
    };
    budget::render(&targets, relation)
}

fn target(result: &ExploreResult) -> Option<(&SymbolDefinition, Option<&str>)> {
    match result {
        ExploreResult::Declaration {
            declaration,
            source,
            ..
        } => Some((declaration, source.as_deref())),
        ExploreResult::Found(m, ctx) => Some((&m.symbol, ctx.source.as_deref())),
        ExploreResult::Calls(CallPathResult::Found { root, .. }, ctx) => {
            Some((root, ctx.source.as_deref()))
        }
        _ => None,
    }
}

fn rows(
    result: &ExploreResult,
    relation: ExploreRelation,
    shown: &[budget::Shown],
) -> (Vec<String>, bool) {
    let label = match relation {
        ExploreRelation::Overview => "Overview",
        ExploreRelation::Callers => "Callers",
        ExploreRelation::Callees => "Callees",
        ExploreRelation::Members => "Members",
        ExploreRelation::Supertypes => "Supertypes",
        ExploreRelation::Subtypes => "Subtypes",
    };
    let mut rows = Vec::new();
    let truncated = match result {
        ExploreResult::Batch(_) => unreachable!("batch already flattened"),
        ExploreResult::Duplicate(slot) => {
            return (vec![format!("Same indexed target as [{slot}].")], false);
        }
        ExploreResult::NoEnclosingSymbol => {
            return (vec!["No indexed symbol encloses this line. Check the repository-relative path and line, or try a symbol name.".into()], false);
        }
        ExploreResult::Declaration {
            declaration,
            implementations,
            truncated,
            ..
        } => {
            rows.push(format!("Declaration: {}", definition(declaration)));
            rows.push("No unique compatible implementation identified. No jump made.".into());
            rows.extend(
                implementations
                    .iter()
                    .map(|s| format!("  Possible implementation: {}", definition(s))),
            );
            *truncated
        }
        ExploreResult::Calls(result, context) => {
            let direction = if relation == ExploreRelation::Callers {
                Direction::In
            } else {
                Direction::Out
            };
            let (records, more) = super::call_paths::rows_with_source(result, direction, |edge| {
                !shown.iter().any(|s| s.contains(&edge.file, edge.line))
            });
            rows = records;
            if let zg_engine::api::relationships::CallPathResult::Found { root, .. } = result {
                rows[0] = format!("{label} of {}", definition(root));
                add_context(&mut rows, label, root, context, shown);
            }
            more || context.truncated
        }
        ExploreResult::Missing(suggestions) => {
            rows.push("No indexed definition matched.".into());
            rows.extend(
                suggestions
                    .iter()
                    .map(|symbol| format!("  Try {}", definition(symbol))),
            );
            false
        }
        ExploreResult::Ambiguous {
            locations,
            truncated,
        } => {
            rows.push(
                "Ambiguous symbol. Retry with a qualified name or an exact definition file.".into(),
            );
            rows.extend(
                locations
                    .iter()
                    .map(|location| format!("  {}", definition(&location.definition))),
            );
            *truncated
        }
        ExploreResult::Found(matched, context) => {
            rows.push(format!("{label} of {}", definition(&matched.symbol)));
            if context.graph_unavailable {
                rows.push("Graph unavailable or disabled. Only indexed source is shown.".into());
            }
            for (index, edge) in matched.edges.iter().enumerate() {
                let Some(symbol) = &edge.symbol else { continue };
                let verb = match (edge.kind, edge.direction) {
                    (GraphEdgeKind::Contains, Direction::In) => "owner",
                    (GraphEdgeKind::Contains, _) => "contains",
                    (GraphEdgeKind::Calls, Direction::In) => "called by",
                    (GraphEdgeKind::Calls, Direction::Out) => "calls",
                    (GraphEdgeKind::Calls, Direction::Both) => "recursive call",
                    (GraphEdgeKind::Extends, Direction::In) => "extended by",
                    (GraphEdgeKind::Implements, Direction::In) => "implemented by",
                    (GraphEdgeKind::Extends, _) => "extends",
                    (GraphEdgeKind::Implements, _) => "implements",
                    _ => continue,
                };
                let detail = context.details.get(index);
                let mut row = if let Some(slot) = detail.and_then(|d| d.target_slot) {
                    format!("  {verb} [{slot}] {}", symbol.name)
                } else {
                    let mut text = format!("  {verb} {}", definition(symbol));
                    if let Some(signature) = detail.and_then(|d| d.signature.as_deref()) {
                        write!(
                            text,
                            "  {}",
                            signature.split_whitespace().collect::<Vec<_>>().join(" ")
                        )
                        .unwrap();
                    }
                    text
                };
                if edge.kind == GraphEdgeKind::Calls
                    && let Some(line) = edge.line
                {
                    write!(row, " at {}:{line}", edge.file_path.display()).unwrap();
                    if let Some(detail) = detail {
                        for extra in &detail.other_lines {
                            write!(row, ",{extra}").unwrap();
                        }
                        if !shown
                            .iter()
                            .any(|s| s.contains(&edge.file_path, Some(line)))
                            && let Some(text) = &detail.snippet
                        {
                            write!(row, "  {text}").unwrap();
                        }
                    }
                }
                rows.push(row);
            }
            if rows.len() == 1 && context.pending.is_empty() {
                rows.push("No resolved relationships in this mode in the index.".into());
            }
            add_context(&mut rows, label, &matched.symbol, context, shown);
            matched.truncated || context.truncated
        }
    };
    (rows, truncated)
}

fn add_context(
    rows: &mut Vec<String>,
    label: &str,
    root: &SymbolDefinition,
    context: &ExploreContext,
    shown: &[budget::Shown],
) {
    if let Some(declaration) = &context.declaration {
        rows[0] = format!(
            "{}\nDeclaration: {}\nImplementation: {}",
            label,
            definition(declaration),
            definition(root)
        );
    }
    for (i, call) in context.pending.iter().enumerate() {
        let mut record = String::new();
        if i == 0 {
            record.push_str("Unresolved calls (targets unverified)\n");
        }
        record.push_str(&format!(
            "  {}:{}:{}  {}",
            root.file_path.display(),
            call.line,
            call.column.saturating_add(1),
            if shown
                .iter()
                .any(|s| s.contains(&root.file_path, Some(call.line)))
            {
                "(see indexed source)"
            } else {
                &call.source
            }
        ));
        for candidate in &call.candidates {
            record.push_str(&format!(
                "\n    Possible definition: {}",
                definition(candidate)
            ));
        }
        rows.push(record);
    }
}

#[cfg(test)]
mod tests {
    use crate::{EXPLORE_TOOL_NAME, PATH_TOOL_NAME, ZvecGrepMcpServer};
    use rmcp::{ServiceExt, model::CallToolRequestParams};
    use serde_json::json;
    use std::sync::Arc;
    use zg_engine::ZvecGrep;

    #[tokio::test]
    async fn explore_protocol_exposes_search_locate_and_five_relations() {
        let server = ZvecGrepMcpServer::agent_explore_direct(Arc::new(ZvecGrep::new()));
        let (a, b) = tokio::io::duplex(32_768);
        let task = tokio::spawn(async move { server.serve(a).await.unwrap().waiting().await });
        let client = ().serve(b).await.unwrap();
        let info = client.peer_info().unwrap();
        let instructions = info.instructions.as_ref().unwrap();
        assert!(instructions.contains(EXPLORE_TOOL_NAME));
        assert!(!instructions.contains(PATH_TOOL_NAME));
        let tools = client.list_tools(Default::default()).await.unwrap().tools;
        let mut names = tools
            .iter()
            .map(|tool| tool.name.as_ref())
            .collect::<Vec<_>>();
        names.sort_unstable();
        assert_eq!(
            names,
            [EXPLORE_TOOL_NAME, "zvec_grep_locate", "zvec_grep_search"]
        );
        let explore = tools
            .iter()
            .find(|tool| tool.name.as_ref() == EXPLORE_TOOL_NAME)
            .unwrap();
        assert_eq!(
            explore.annotations.as_ref().unwrap().read_only_hint,
            Some(true)
        );
        let schema = serde_json::to_value(&explore.input_schema).unwrap();
        assert!(instructions.contains("file:line"));
        assert!(
            explore
                .description
                .as_deref()
                .unwrap()
                .contains("Omit relation")
        );
        assert_eq!(schema["properties"]["relation"]["default"], "overview");
        assert_eq!(schema["properties"].as_object().unwrap().len(), 4);
        assert_eq!(schema["required"], json!(["root", "symbol"]));
        let forms = &schema["properties"]["symbol"]["anyOf"];
        assert_eq!(forms[0]["type"], "string", "{schema}");
        assert_eq!(forms[1]["type"], "array");
        assert_eq!(forms[1]["minItems"], 1);
        assert_eq!(forms[1]["maxItems"], 3);
        assert!(instructions.contains("up to three"));
        assert_eq!(
            schema["$defs"]["Relation"]["enum"],
            json!([
                "overview",
                "callers",
                "callees",
                "members",
                "supertypes",
                "subtypes"
            ])
        );
        for (tool, args) in [
            (EXPLORE_TOOL_NAME, json!({"root":"/repo","symbol":[]})),
            (
                EXPLORE_TOOL_NAME,
                json!({"root":"/repo","symbol":["a","b","c","d"]}),
            ),
            (
                EXPLORE_TOOL_NAME,
                json!({"root":"/repo","symbol":["a","b"],"file":"a.rs"}),
            ),
            (
                EXPLORE_TOOL_NAME,
                json!({"root":"/repo","symbol":"a","focus":"b"}),
            ),
            (
                PATH_TOOL_NAME,
                json!({"root":"/repo","symbol":"A","direction":"callees"}),
            ),
            (
                EXPLORE_TOOL_NAME,
                json!({"root":"/repo","symbol":"A","relation":"imports"}),
            ),
            (
                EXPLORE_TOOL_NAME,
                json!({"root":"/repo","symbol":"A","relation":"members","depth":2}),
            ),
        ] {
            let result = client
                .call_tool(
                    CallToolRequestParams::new(tool)
                        .with_arguments(args.as_object().unwrap().clone()),
                )
                .await;
            assert!(result.is_err() || result.is_ok_and(|r| r.is_error == Some(true)));
        }
        client.cancel().await.unwrap();
        task.await.unwrap().unwrap();
    }
}
