//! Traverse by entity identity while definitions, edges and stored source share one read view.
use super::*;
use crate::api::relationships::{CallPathEdge, CallPathResult};
use crate::domain::Content;
use std::{collections::VecDeque, path::Path};

const SITES: usize = 20;
const BRANCHES: usize = 3;
const EXTENSIONS: usize = 6;

pub(in crate::pipelines::relationships) fn query(
    store: &impl RelationshipStorage,
    name: &str,
    scope: Option<&str>,
    options: &RelationshipOptions,
    file: Option<&Path>,
    direction: Direction,
) -> EngineResult<CallPathResult> {
    store.read_snapshot(|view| {
        view.ensure_graph()?;
        let filter = file
            .map(|path| {
                view.exact_file_ids(path).map(|ids| StorageSearchFilter {
                    file_ids: Some(ids),
                    ..Default::default()
                })
            })
            .transpose()?;
        check_cancelled(options.signal.as_ref())?;
        let dotted = split_symbol(&options.symbol.trim().replace('.', "::"));
        let (mut name, mut scope) = (name, scope);
        let mut selected =
            select_symbols(view, name, scope, filter.as_ref(), MAX_SYMBOL_MATCHES + 1)?;
        if selected.is_empty() && name.contains('.') {
            name = &dotted.0;
            scope = dotted.1.as_deref();
            selected = select_symbols(view, name, scope, filter.as_ref(), MAX_SYMBOL_MATCHES + 1)?;
        }
        let overflow = selected.len() > MAX_SYMBOL_MATCHES;
        let mut definitions = prefer_definitions(load_symbols(view, selected)?);
        if overflow || definitions.len() > 1 {
            let mut locations: Vec<_> = definitions.iter().filter_map(describe).collect();
            locations.sort_by_key(|s| (s.file_path.clone(), s.start_line, s.name.clone()));
            locations.truncate(MAX_SYMBOL_MATCHES);
            return Ok(CallPathResult::Ambiguous {
                definitions: locations,
                truncated: overflow,
            });
        }
        let Some((stored, root)) = definitions.pop().and_then(|s| describe(&s).map(|d| (s, d)))
        else {
            let mut suggestions = Vec::new();
            if scope.is_some() {
                suggestions =
                    suggest_exact_symbols(view, name, filter.as_ref()).unwrap_or_default();
            }
            if suggestions.is_empty() {
                suggestions = suggest_symbols(view, name, filter.as_ref()).unwrap_or_default();
            }
            return Ok(CallPathResult::Missing(
                suggestions.iter().filter_map(describe).collect(),
            ));
        };
        expand(view, &stored, root, direction, options.signal.as_ref())
    })
}

pub(super) fn expand(
    view: &ReadView<'_>,
    stored: &StoredEntity,
    root: SymbolDefinition,
    direction: Direction,
    signal: Option<&CancellationToken>,
) -> EngineResult<CallPathResult> {
    let id = stored.entity.id().clone();
    let (first, mut truncated) = neighbors(view, &id, direction, signal)?;
    let mut branches = Vec::new();
    let mut direct = Vec::new();
    for (peer, edge) in first {
        if peer != id && edge.caller.is_some() && edge.callee.is_some() {
            if branches.len() < BRANCHES {
                let (items, omitted) = neighbors(view, &peer, direction, signal)?;
                truncated |= omitted;
                branches.push(
                    items
                        .into_iter()
                        .map(|(_, edge)| edge)
                        .collect::<VecDeque<_>>(),
                );
            } else {
                truncated = true;
            }
        }
        direct.push(edge);
    }
    let mut further = Vec::new();
    while further.len() < EXTENSIONS && branches.iter().any(|q| !q.is_empty()) {
        for queue in &mut branches {
            if let Some(edge) = queue.pop_front() {
                further.push(edge);
            }
            if further.len() == EXTENSIONS {
                break;
            }
        }
    }
    truncated |= branches.iter().any(|q| !q.is_empty());
    Ok(CallPathResult::Found {
        root,
        direct,
        further,
        truncated,
    })
}

fn neighbors(
    view: &ReadView<'_>,
    id: &EntityId,
    direction: Direction,
    signal: Option<&CancellationToken>,
) -> EngineResult<(Vec<(EntityId, CallPathEdge)>, bool)> {
    let mut sites = neighborhood(
        view,
        id.as_str(),
        direction,
        Some(&[GraphEdgeKind::Calls]),
        SITES + 1,
        signal,
    )?;
    let truncated = sites.len() > SITES;
    sites.truncate(SITES);
    let ids: HashSet<_> = sites
        .iter()
        .flat_map(|(e, _)| [&e.source, &e.target])
        .map(|s| EntityId::from_string(s.clone()))
        .collect();
    let endpoints = get_entities(view, &ids.into_iter().collect::<Vec<_>>())?;
    let mut edges: Vec<(EntityId, CallPathEdge)> = Vec::new();
    let mut seen_sites = HashSet::new();
    for (site, file) in sites {
        check_cancelled(signal)?;
        let source = EntityId::from_string(site.source);
        let target = EntityId::from_string(site.target);
        let peer = if direction == Direction::In {
            &source
        } else {
            &target
        };
        if !seen_sites.insert((peer.clone(), site.line, site.column)) {
            continue;
        }
        let caller = endpoints.get(&source);
        let callee = endpoints.get(&target);
        let snippet = caller.and_then(|s| source_line(s, site.line?, site.column));
        if let Some((_, existing)) = edges.iter_mut().find(|(key, _)| key == peer) {
            // Keep the relation's position, but show the most useful evidence seen.
            if (snippet.is_some(), site.line.is_some())
                > (existing.snippet.is_some(), existing.line.is_some())
            {
                existing.additional_sites += usize::from(existing.line.is_some());
                existing.file = file;
                existing.line = site.line;
                existing.column = site.column;
                existing.snippet = snippet;
            } else {
                existing.additional_sites += usize::from(site.line.is_some());
            }
            continue;
        }
        edges.push((
            peer.clone(),
            CallPathEdge {
                caller: caller.and_then(describe),
                callee: callee.and_then(describe),
                snippet,
                file,
                line: site.line,
                column: site.column,
                additional_sites: 0,
            },
        ));
    }
    Ok((edges, truncated))
}

pub(super) fn source_line(
    stored: &StoredEntity,
    line: usize,
    column: Option<usize>,
) -> Option<String> {
    let Range::Text(range) = stored.entity.source_range() else {
        return None;
    };
    let Content::Code(body) = stored.entity.content() else {
        return None;
    };
    if body.len()
        != range
            .end_byte_offset()
            .checked_sub(range.start_byte_offset())?
    {
        return None;
    }
    if line > range.end_line() || stored.entity.source_map().is_some() {
        return None;
    }
    let offset = line.checked_sub(range.start_line())?;
    let text = body.lines().nth(offset)?;
    if column.is_none() && text.chars().count() > 160 {
        return None;
    }
    let line_start = if offset == 0 {
        range.start_byte_column()
    } else {
        0
    };
    let col = column.unwrap_or(line_start).checked_sub(line_start)?;
    let before = text.get(..col)?.chars().count();
    Some(clipped(text, before))
}

fn clipped(text: &str, center: usize) -> String {
    let len = text.chars().count();
    if len <= 160 {
        return text.trim().to_owned();
    }
    let start = center.saturating_sub(79).min(len - 158);
    let mut out = String::new();
    if start > 0 {
        out.push('…');
    }
    out.extend(text.chars().skip(start).take(158));
    if start + 158 < len {
        out.push('…');
    }
    out
}
