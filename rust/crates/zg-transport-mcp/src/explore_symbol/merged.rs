//! Locate V4 is opt-in. Legacy Locate and Explore keep their schemas and output.
use super::{Relation, budget, definition, rows, target};
use rmcp::ErrorData;
use schemars::JsonSchema;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, HashSet},
    fmt::Write,
};
use zg_engine::api::relationships::{
    Direction, EXPLORE_CHAR_LIMIT, ExploreContext, ExploreRelation, ExploreResult, GraphEdgeKind,
    MAX_LOCATE_SYMBOLS, MAX_RELATIONSHIP_SYMBOL_CHARS, SymbolDefinition,
};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Input {
    /// Absolute workspace root.
    pub root: String,
    /// One exact or qualified name, ::top_level or relative file:line. Omit when using symbols.
    #[schemars(length(min = 1, max = MAX_RELATIONSHIP_SYMBOL_CHARS), extend("type" = "string"))]
    pub symbol: Option<String>,
    /// JSON array of 1–32 names or file:line positions in output order. Omit symbol.
    #[schemars(length(min = 1, max = MAX_LOCATE_SYMBOLS), inner(length(min = 1, max = MAX_RELATIONSHIP_SYMBOL_CHARS)), extend("type" = "array"))]
    pub symbols: Option<Vec<String>>,
    /// Auto includes function bodies. Short shows signatures. Full also includes type bodies.
    #[serde(default)]
    pub preview: Preview,
    /// Omit for compact links. Choose callers or callees for up to two hops with call sites.
    #[serde(default)]
    pub relation: Relation,
    /// Exact repository-relative file shared by all names. Omit with file:line positions.
    #[schemars(extend("type" = "string"))]
    pub file: Option<String>,
}

pub(crate) const SINGLE_HINT: &str = r#"symbol must be one name or file:line. For multiple targets use "symbols": ["A.run", "B.run"]"#;

pub(crate) fn targets(
    symbol: Option<String>,
    symbols: Option<Vec<String>>,
) -> Result<(String, Vec<String>), ErrorData> {
    let names = match (symbol, symbols) {
        (Some(name), None) => vec![name],
        (None, Some(names)) => names,
        _ => {
            return Err(ErrorData::invalid_params(
                "Pass exactly one of symbol or symbols",
                None,
            ));
        }
    };
    if !(1..=MAX_LOCATE_SYMBOLS).contains(&names.len()) {
        return Err(ErrorData::invalid_params(
            format!("symbols must contain 1 to {MAX_LOCATE_SYMBOLS} targets"),
            None,
        ));
    }
    for name in &names {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > MAX_RELATIONSHIP_SYMBOL_CHARS {
            return Err(ErrorData::invalid_params(
                format!("Each symbol must contain 1 to {MAX_RELATIONSHIP_SYMBOL_CHARS} characters"),
                None,
            ));
        }
        // A JSON-encoded array is a valid string to serde, but never a batch lookup.
        if name.starts_with('[') && serde_json::from_str::<Vec<serde::de::IgnoredAny>>(name).is_ok()
        {
            return Err(ErrorData::invalid_params(SINGLE_HINT, None));
        }
    }
    let mut names = names.into_iter();
    Ok((names.next().expect("non-empty targets"), names.collect()))
}

#[derive(Clone, Copy, Default, Debug, Deserialize, serde::Serialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Preview {
    #[default]
    Auto,
    Short,
    Full,
}

fn context(r: &ExploreResult) -> Option<&ExploreContext> {
    match r {
        ExploreResult::Found(_, c) | ExploreResult::Calls(_, c) => Some(c),
        _ => None,
    }
}

fn location(s: &SymbolDefinition) -> String {
    format!("{} ({}:{})", s.name, s.file_path.display(), s.start_line)
}

fn clipped(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_owned();
    }
    let mut prefix: String = text.chars().take(limit.saturating_sub(16)).collect();
    prefix.push_str("… [truncated]");
    prefix
}

fn heading(r: &ExploreResult, name: Option<&str>, i: usize, preview: Preview) -> (String, bool) {
    let ctx = context(r);
    let show = preview == Preview::Full
        || (preview == Preview::Auto && !ctx.is_some_and(|c| c.is_container));
    let mut h = match r {
        ExploreResult::Missing(_) => "No matching indexed symbol.".into(),
        ExploreResult::NoEnclosingSymbol => "No indexed symbol encloses this line.".into(),
        ExploreResult::Ambiguous { .. } => "Ambiguous. Qualify the name or specify file.".into(),
        ExploreResult::Duplicate(n) => format!("Same indexed target as [{n}]."),
        ExploreResult::Declaration { declaration, .. } => format!(
            "Declaration: {} (no unique implementation)",
            definition(declaration)
        ),
        _ => target(r).map_or_else(
            || "No matching indexed symbol.".to_owned(),
            |(s, _)| format!("Definition: {}", definition(s)),
        ),
    };
    if let Some(n) = name {
        if target(r).is_none() {
            h = format!("{}  {h}", clipped(n, 80));
        }
        h = format!("[{i}] {h}");
    }
    if let Some(c) = ctx {
        if c.graph_unavailable {
            h.push_str("\nGraph unavailable or disabled.");
        }
        if let Some(d) = &c.declaration {
            write!(h, "\nDeclaration: {}", definition(d)).unwrap();
        }
    }
    let signature = match r {
        ExploreResult::Declaration { signature, .. } => signature.as_deref(),
        _ => ctx.and_then(|c| c.signature.as_deref()),
    };
    if !show && let Some(sig) = signature {
        write!(
            h,
            "\nSignature: {}",
            sig.split_whitespace().collect::<Vec<_>>().join(" ")
        )
        .unwrap();
    }
    (h, show && target(r).is_some())
}

fn overview(targets: &[(&ExploreResult, Option<&str>)]) -> (Vec<String>, bool) {
    let mut direct = Vec::new();
    let mut structure = Vec::new();
    let mut ordinary = Vec::new();
    let mut shared: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut links = HashSet::new();
    let mut omitted = false;
    for (idx, (r, _)) in targets.iter().enumerate() {
        let ExploreResult::Found(group, c) = r else {
            continue;
        };
        omitted |= group.truncated;
        let i = idx + 1;
        let mut counts = [0; 3];
        for (edge, d) in group.edges.iter().zip(&c.details) {
            let Some(sym) = &edge.symbol else { continue };
            let incoming = edge.direction == Direction::In;
            let peer = d
                .target_slot
                .map_or_else(|| location(sym), |slot| format!("[{slot}]"));
            if edge.kind != GraphEdgeKind::Calls {
                let verb = match (edge.kind, incoming) {
                    (GraphEdgeKind::Contains, true) => "owner",
                    (GraphEdgeKind::Contains, false) => {
                        counts[2] += 1;
                        if counts[2] > 2 && d.target_slot.is_none() {
                            omitted = true;
                            continue;
                        }
                        "contains"
                    }
                    (GraphEdgeKind::Extends, true) => "extended by",
                    (GraphEdgeKind::Extends, false) => "extends",
                    (GraphEdgeKind::Implements, true) => "implemented by",
                    (GraphEdgeKind::Implements, false) => "implements",
                    _ => continue,
                };
                // When the owner is also a target, its matching contains edge can
                // already be present. Emit a single link, even if seen in both directions.
                if edge.kind == GraphEdgeKind::Contains
                    && let Some(slot) = d.target_slot
                {
                    let (u, v) = if incoming { (slot, i) } else { (i, slot) };
                    if links.insert((u, v, false)) {
                        structure.push(format!("[{u}] contains [{v}]"));
                    }
                } else {
                    structure.push(format!("[{i}] {verb} {peer}"));
                }
                continue;
            }
            let mut sites = String::new();
            if let Some(line) = edge.line {
                write!(sites, " @ {}:{line}", edge.file_path.display()).unwrap();
                for n in &d.other_lines {
                    write!(sites, ",{n}").unwrap();
                }
            }
            if let Some(slot) = d.target_slot {
                let (u, v) = if incoming { (slot, i) } else { (i, slot) };
                if links.insert((u, v, true)) {
                    direct.push(format!("[{u}] → [{v}]{sites}"));
                }
            } else if incoming && d.shared_caller {
                let mut row = format!("  → [{i}]{sites}");
                if let (Some(n), Some(s)) = (edge.line, &d.snippet) {
                    write!(row, "\n    {n}  {s}").unwrap();
                }
                for (n, s) in &d.other_sites {
                    write!(row, "\n    {n}  {s}").unwrap();
                }
                shared.entry(peer).or_default().push(row);
            } else {
                let count = &mut counts[usize::from(incoming)];
                *count += 1;
                if *count > 2 {
                    omitted = true;
                    continue;
                }
                ordinary.push(if incoming {
                    format!("{peer} → [{i}]{sites}")
                } else {
                    format!("[{i}] → {peer}{sites}")
                });
            }
        }
    }
    let mut hubs: Vec<_> = shared.into_iter().collect();
    hubs.sort_by_key(|(_, v)| std::cmp::Reverse(v.len()));
    omitted |= hubs.len() > 2;
    for (caller, group) in hubs.into_iter().take(2) {
        direct.push(format!("Shared caller: {caller}\n{}", group.join("\n")));
    }
    direct.extend(structure);
    direct.extend(ordinary);
    (direct, omitted)
}

// Select in rounds, then print each target together. A long record can end
// its own group, but must not suppress a later target's first edge or status.
fn focused_links(
    targets: &[(&ExploreResult, Option<&str>)],
    relation: ExploreRelation,
    shown: &[budget::Shown],
    limit: usize,
) -> String {
    let mut groups = Vec::new();
    let mut truncated = false;
    for (i, &(r, _)) in targets.iter().enumerate() {
        if context(r).is_none() {
            continue;
        }
        let (mut records, cut) = rows(r, relation, shown);
        truncated |= cut;
        let title = format!(
            "[{}] {}",
            i + 1,
            records[0].lines().next().unwrap_or_default()
        );
        // The heading and the first record must be admitted together.
        if records.len() > 1 {
            records.remove(0);
            records[0] = format!("{title}\n{}", records[0]);
        } else {
            records[0] = title;
        }
        groups.push(records);
    }
    let cost = |row: &String| 1 + row.chars().count();
    truncated |= groups.iter().flatten().map(cost).sum::<usize>() > limit;
    let mut left = if truncated {
        limit.saturating_sub(budget::OMITTED.len())
    } else {
        limit
    };
    let mut counts = vec![0; groups.len()];
    for round in 0..groups.iter().map(Vec::len).max().unwrap_or(0) {
        for (group, count) in groups.iter().zip(&mut counts) {
            if *count == round
                && let Some(record) = group.get(round)
            {
                let size = cost(record);
                if size <= left {
                    left -= size;
                    *count += 1;
                }
            }
        }
    }
    let mut out = String::new();
    for (group, count) in groups.iter().zip(counts) {
        for row in &group[..count] {
            out.push('\n');
            out.push_str(row);
        }
    }
    if truncated {
        out.push_str(budget::OMITTED);
    }
    out
}

pub(crate) fn render(
    result: &ExploreResult,
    relation: ExploreRelation,
    preview: Preview,
) -> String {
    let targets: Vec<_> = match result {
        ExploreResult::Batch(items) => items.iter().map(|(n, r)| (r, Some(n.as_str()))).collect(),
        r => vec![(r, None)],
    };
    let count = targets.len();
    const OVERVIEW_BUDGET: usize = 2000;
    const FOCUSED_BUDGET: usize = 6000;
    const HEADER_BUDGET: usize = 6400;
    const MIN_SOURCE_SHARE: usize = 210;
    // Reserve each heading before spending on bodies. With 32 targets even the smallest
    // share still fits the continuation notice and the first source line prefix.
    let mut sections = Vec::new();
    let mut needs = Vec::new();
    let mut extras = Vec::new();
    let mut truncated = false;
    for (i, &(r, n)) in targets.iter().enumerate() {
        let (title, show) = heading(r, n, i + 1, preview);
        let prefix = if count == 1 {
            format!("[1] {title}")
        } else {
            title
        };
        sections.push(clipped(&prefix, (HEADER_BUDGET / count).min(1200)));
        if let Some(c) = context(r) {
            for decl in &c.declarations {
                extras.push(format!("[{}] Declaration: {}", i + 1, definition(decl)));
            }
        } else {
            let (lines, more) = rows(r, relation, &[]);
            truncated |= more;
            for row in lines.into_iter().skip(1) {
                extras.push(format!("[{}] {}", i + 1, row.trim_start()));
            }
        }
        let need = if show {
            match target(r) {
                Some((symbol, Some(s))) => s
                    .lines()
                    .enumerate()
                    .map(|(j, line)| {
                        3 + (symbol.start_line + j).to_string().len() + line.chars().count()
                    })
                    .sum(),
                _ => 64,
            }
        } else {
            0
        };
        needs.push(need);
    }
    let fixed =
        sections.iter().map(|s| s.chars().count()).sum::<usize>() + 2 * count.saturating_sub(1);
    let available = EXPLORE_CHAR_LIMIT - fixed;
    let focused = relation != ExploreRelation::Overview;
    let mut reserve = if focused {
        FOCUSED_BUDGET.min(available.saturating_sub(MIN_SOURCE_SHARE * count))
    } else {
        OVERVIEW_BUDGET
    };
    let overview = (!focused).then(|| overview(&targets));
    let has_links = match &overview {
        Some((links, more)) => !links.is_empty() || *more,
        None => targets.iter().any(|(r, _)| context(r).is_some()),
    };
    let label = if focused {
        "\n\nRelationships"
    } else {
        "\n\nLinks"
    };
    let mut out = String::new();
    let mut extra_text = String::new();
    // Measure the real navigation after suppressing snippets already visible
    // in source. Reclaim its unused reservation once, without re-querying.
    for pass in 0..2 {
        out.clear();
        let allocations = budget::allocate(&needs, available - reserve);
        let mut shown = Vec::new();
        for (i, &(r, _)) in targets.iter().enumerate() {
            if i > 0 {
                out.push_str("\n\n");
            }
            out.push_str(&sections[i]);
            if needs[i] != 0 {
                let (source, span) = budget::source(r, allocations[i], needs[i] > allocations[i]);
                out.push_str(&source);
                shown.push(span);
            }
        }
        let left = EXPLORE_CHAR_LIMIT - out.chars().count();
        let nav_start = out.len();
        if pass == 0 {
            let extra_limit = if has_links { left / 2 } else { left };
            extra_text = budget::navigation(&extras, truncated, extra_limit);
        }
        out.push_str(&extra_text);
        if has_links {
            let space = left - extra_text.chars().count();
            out.push_str(label);
            match &overview {
                Some((links, more)) => out.push_str(&budget::navigation(
                    links,
                    *more,
                    space.min(OVERVIEW_BUDGET) - label.len(),
                )),
                None => out.push_str(&focused_links(
                    &targets,
                    relation,
                    &shown,
                    space - label.len(),
                )),
            }
        }
        let used = out[nav_start..].chars().count();
        if pass == 1 || used >= reserve || needs == allocations {
            break;
        }
        reserve = used;
    }
    debug_assert!(out.chars().count() <= EXPLORE_CHAR_LIMIT);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ZvecGrepMcpServer;
    use rmcp::{ServiceExt, model::CallToolRequestParams};
    use serde_json::json;
    use std::sync::Arc;
    use zg_engine::{ZvecGrep, api::relationships::SymbolRelationships};

    fn function(name: &str, chars: usize, callers: usize) -> ExploreResult {
        use zg_engine::api::relationships::{CallPathEdge, CallPathResult};
        let root = SymbolDefinition {
            name: name.into(),
            file_path: "lib.py".into(),
            start_line: 1,
            end_line: 1,
        };
        let ctx = ExploreContext {
            source: Some(format!("{}END_{name}", "字".repeat(chars))),
            ..Default::default()
        };
        let direct = (0..callers)
            .map(|i| CallPathEdge {
                caller: Some(SymbolDefinition {
                    name: format!("caller_{name}_{i}"),
                    file_path: "external.py".into(),
                    start_line: i + 1,
                    end_line: i + 1,
                }),
                callee: Some(root.clone()),
                file: "external.py".into(),
                line: Some(i + 1),
                column: None,
                snippet: Some("字".repeat(160)),
                additional_sites: 0,
            })
            .collect();
        ExploreResult::Calls(
            CallPathResult::Found {
                root,
                direct,
                further: vec![],
                truncated: false,
            },
            ctx,
        )
    }

    #[test]
    fn locate_v4_reuses_unused_navigation_for_source() {
        use zg_engine::api::relationships::CallPathResult;
        let isolated = function("isolated", 14_500, 0);
        let text = render(&isolated, ExploreRelation::Callers, Preview::Full);
        assert!(text.contains("END_isolated") && text.contains("No resolved calls"));
        assert!(!text.contains("truncated") && text.chars().count() <= EXPLORE_CHAR_LIMIT);
        let ExploreResult::Calls(CallPathResult::Found { root, .. }, mut ctx) = isolated else {
            unreachable!()
        };
        ctx.graph_unavailable = true;
        let plain = ExploreResult::Found(
            SymbolRelationships {
                symbol: root,
                edges: vec![],
                truncated: false,
            },
            ctx,
        );
        let text = render(&plain, ExploreRelation::Overview, Preview::Auto);
        assert!(text.contains("END_isolated") && text.contains("Graph unavailable"));
        assert!(!text.contains("truncated") && text.chars().count() <= EXPLORE_CHAR_LIMIT);
    }

    #[test]
    fn locate_v4_shares_focused_budget_before_showing_more_callers() {
        let result = ExploreResult::Batch(vec![
            ("A".into(), function("A", 9000, 20)),
            ("B".into(), function("B", 9000, 20)),
            ("C".into(), function("C", 9000, 1)),
            ("D".into(), function("D", 9000, 0)),
        ]);
        let text = render(&result, ExploreRelation::Callers, Preview::Auto);
        for marker in [
            "caller_A_0",
            "caller_B_0",
            "caller_C_0",
            "[4] Callers of D",
            "No resolved calls",
            "Relationships or matches truncated.",
        ] {
            assert!(text.contains(marker), "missing {marker}");
        }
        let a = text.matches("caller_A_").count();
        let b = text.matches("caller_B_").count();
        assert!(a > 1 && a.abs_diff(b) <= 1);
        assert!(text.chars().count() <= EXPLORE_CHAR_LIMIT);
    }

    #[tokio::test]
    async fn locate_v4_direct_contract_and_isolation() {
        let server = ZvecGrepMcpServer::agent_locate_direct(Arc::new(ZvecGrep::new()));
        let (a, b) = tokio::io::duplex(65536);
        let task = tokio::spawn(async move { server.serve(a).await.unwrap().waiting().await });
        let client = ().serve(b).await.unwrap();
        let tools = client.list_tools(Default::default()).await.unwrap().tools;
        assert_eq!(tools.len(), 2);
        assert!(tools.iter().any(|t| t.name == "zvec_grep_search"));
        let lookup = tools.iter().find(|t| t.name == "zvec_grep_locate").unwrap();
        let schema = serde_json::to_value(&lookup.input_schema).unwrap();
        let fields = &schema["properties"];
        assert_eq!(fields["symbol"]["type"], "string");
        assert_eq!(fields["symbols"]["type"], "array");
        assert_eq!(fields["symbols"]["minItems"], 1);
        assert_eq!(fields["symbols"]["maxItems"], 32);
        assert_eq!(fields["symbols"]["items"]["type"], "string");
        for field in ["symbol", "symbols"] {
            assert!(fields[field].get("anyOf").is_none());
            assert!(fields[field].get("oneOf").is_none());
        }
        let validator = jsonschema::validator_for(&schema).unwrap();
        assert!(validator.is_valid(&json!({"root":"/repo","symbol":"src/a.py:12"})));
        assert!(validator.is_valid(&json!({"root":"/repo","symbols":vec!["A.run";32]})));
        assert!(!validator.is_valid(&json!({"root":"/repo","symbol":["a","b"]})));
        assert!(!validator.is_valid(&json!({"root":"/repo","symbols":"a"})));
        assert_eq!(schema["properties"]["preview"]["default"], "auto");
        assert_eq!(schema["properties"]["relation"]["default"], "overview");
        assert_eq!(
            lookup.annotations.as_ref().unwrap().read_only_hint,
            Some(true)
        );
        let peer = client.peer_info().unwrap();
        let prompt = peer.instructions.as_deref().unwrap();
        assert!(prompt.contains("zvec_grep_locate") && !prompt.contains("explore_symbol"));
        assert!(prompt.contains("symbols as a JSON array"));
        for (mut args, hint) in [
            (json!({}), "exactly one"),
            (json!({"symbol":"a","symbols":["b"]}), "exactly one"),
            (json!({"symbol":null}), "cannot be null"),
            (json!({"symbols":null}), "cannot be null"),
            (json!({"symbol":["a","b"]}), SINGLE_HINT),
            (
                json!({"symbol":r#" ["SIP.evaluate", "SIP.__call__"] "#}),
                SINGLE_HINT,
            ),
            (
                json!({"symbols":r#"["a","b"]"#}),
                "symbols must be an array",
            ),
            (json!({"symbols":"a"}), "symbols must be an array"),
            (json!({"symbols":["a",1]}), "symbols must be an array"),
            (json!({"symbols":[]}), "1 to 32"),
            (json!({"symbols":vec!["a";33]}), "1 to 32"),
            (json!({"symbols":["a"," "]}), "characters"),
            (
                json!({"symbol": "x".repeat(MAX_RELATIONSHIP_SYMBOL_CHARS+1)}),
                "characters",
            ),
        ] {
            args["root"] = json!(std::env::temp_dir());
            let request = CallToolRequestParams::new("zvec_grep_locate")
                .with_arguments(args.as_object().unwrap().clone());
            let err = client
                .call_tool(request)
                .await
                .expect_err("invalid locate targets");
            let rmcp::ServiceError::McpError(err) = err else {
                panic!("expected parameter error for {args}, got {err:?}");
            };
            assert_eq!(err.code, rmcp::model::ErrorCode::INVALID_PARAMS);
            assert!(err.message.contains(hint), "{args}: {err:?}");
        }
        for name in [
            "zvec_grep_explore_symbol",
            "locate_v4",
            "zvec_grep_traverse_calls",
        ] {
            let args = json!({"symbol":"x","root":"/repo"});
            let result = client
                .call_tool(
                    CallToolRequestParams::new(name)
                        .with_arguments(args.as_object().unwrap().clone()),
                )
                .await;
            assert!(result.is_err(), "{name} unexpectedly routed");
        }
        client.cancel().await.unwrap();
        task.await.unwrap().unwrap();
    }

    #[test]
    fn locate_v4_keeps_all_32_slots_under_unicode_pressure() {
        let items = (0..32)
            .map(|i| {
                let name = format!("f{i}{}", "字".repeat(500));
                (
                    name.clone(),
                    ExploreResult::Found(
                        SymbolRelationships {
                            symbol: SymbolDefinition {
                                name,
                                file_path: "a.py".into(),
                                start_line: 1,
                                end_line: 1,
                            },
                            edges: Vec::new(),
                            truncated: false,
                        },
                        ExploreContext {
                            source: Some("例🧩".repeat(9000)),
                            ..Default::default()
                        },
                    ),
                )
            })
            .collect();
        let result = ExploreResult::Batch(items);
        for relation in [ExploreRelation::Overview, ExploreRelation::Callers] {
            let text = render(&result, relation, Preview::Auto);
            assert!(text.chars().count() <= EXPLORE_CHAR_LIMIT);
            assert_eq!(text.matches("Source truncated").count(), 32);
            for i in 1..=32 {
                assert!(text.contains(&format!("[{i}] Definition: f{}", i - 1)));
            }
        }
    }
}
