//! Resolve an exploration start and read its neighborhood in the same snapshot.
pub(super) mod evidence;
use super::*;
use crate::{
    api::relationships::{
        EXPLORE_CHAR_LIMIT, ExploreContext, ExploreDetail, ExploreRelation, ExploreResult,
        SymbolLocation,
    },
    domain::{Content, SymbolType},
};
use std::{
    collections::BTreeMap,
    path::{Component, Path},
    rc::Rc,
};

const DIRECT_LIMIT: usize = 20;
const OVERVIEW_LIMIT: usize = 5;
const TYPE_KINDS: &[GraphEdgeKind] = locate::TYPE_KINDS;

pub(in crate::pipelines::relationships) fn query(
    store: &impl RelationshipStorage,
    options: &RelationshipOptions,
    file: Option<&Path>,
    additional: &[String],
    relation: ExploreRelation,
    merged: bool,
) -> EngineResult<ExploreResult> {
    store.read_snapshot(|view| {
        let names = std::iter::once(&options.symbol).chain(additional);
        let positions = names
            .clone()
            .map(|name| position(name.trim(), file))
            .collect::<EngineResult<Vec<_>>>()?;
        let indexed = grouped_positions(&positions, |path, lines| {
            enclosing(view, path, lines, options.signal.as_ref())
        })?;
        let mut seen = HashMap::new();
        let mut current = options.clone();
        let mut results = Vec::new();
        for (i, (name, position)) in names.zip(positions).enumerate() {
            current.symbol.clone_from(name);
            let signal = current.signal.as_ref();
            check_cancelled(signal)?;
            let mut resolve = |root: &StoredEntity, symbol| {
                read(
                    view,
                    root,
                    symbol,
                    relation,
                    signal,
                    &mut seen,
                    i + 1,
                    merged,
                )
            };
            let result = if let Some((path, line)) = position {
                let matches = &indexed[path][&line];
                match matches.as_slice() {
                    [] => ExploreResult::NoEnclosingSymbol,
                    [(root, symbol)] => resolve(root, symbol.clone())?,
                    _ => ExploreResult::Ambiguous {
                        truncated: matches.len() > MAX_SYMBOL_MATCHES,
                        locations: matches
                            .iter()
                            .take(MAX_SYMBOL_MATCHES)
                            .map(|(root, definition)| SymbolLocation {
                                definition: definition.clone(),
                                declaration: is_declaration(root),
                            })
                            .collect(),
                    },
                }
            } else {
                locate::query_symbol(
                    view,
                    &current,
                    file,
                    merged,
                    ExploreResult::Missing,
                    |locations, truncated| ExploreResult::Ambiguous {
                        locations,
                        truncated,
                    },
                    |_, root, locations| {
                        let mut result = resolve(root, locations[0].definition.clone())?;
                        if merged
                            && let ExploreResult::Found(_, ctx) | ExploreResult::Calls(_, ctx) =
                                &mut result
                        {
                            ctx.declarations = locations
                                .into_iter()
                                .skip(1)
                                .map(|l| l.definition)
                                .collect();
                        }
                        Ok(result)
                    },
                )?
            };
            results.push((name.clone(), result));
        }
        // Match callers by entity ID before limiting the overview. Multiple sites on
        // one target must never count as a link between different requested targets.
        let mut callers = HashMap::new();
        if merged && relation == ExploreRelation::Overview {
            for (_, result) in &results {
                if let ExploreResult::Found(group, ctx) = result {
                    for (edge, detail) in group.edges.iter().zip(&ctx.details) {
                        if edge.direction == Direction::In
                            && edge.kind == GraphEdgeKind::Calls
                            && let Some(id) = &detail.peer
                            && !seen.contains_key(id)
                        {
                            *callers.entry(id.clone()).or_insert(0usize) += 1;
                        }
                    }
                }
            }
        }
        // All IDs are now known, including aliases and declaration jumps.
        for (i, (_, result)) in results.iter_mut().enumerate() {
            let ExploreResult::Found(group, ctx) = result else {
                continue;
            };
            let mut pairs: Vec<_> = group.edges.drain(..).zip(ctx.details.drain(..)).collect();
            for (_, detail) in &mut pairs {
                detail.shared_caller = detail
                    .peer
                    .as_ref()
                    .is_some_and(|id| callers.get(id).is_some_and(|n| *n > 1));
                detail.target_slot = detail
                    .peer
                    .as_ref()
                    .and_then(|id| seen.get(id))
                    .copied()
                    .filter(|slot| *slot != i + 1);
            }
            // Preserve index order within each priority. Apply the display limit only
            // after collecting repeat sites and links between requested targets.
            pairs.sort_by_key(|(_, detail)| (detail.target_slot.is_none(), !detail.shared_caller));
            let mut counts = HashMap::new();
            for (edge, detail) in pairs {
                if relation == ExploreRelation::Overview {
                    let kind = match edge.kind {
                        GraphEdgeKind::Contains => 0,
                        GraphEdgeKind::Calls => 1,
                        _ => 2,
                    };
                    let limit = if kind == 0 && edge.direction == Direction::In {
                        1
                    } else {
                        OVERVIEW_LIMIT
                    };
                    let count = counts.entry((kind, edge.direction as u8)).or_insert(0);
                    if *count >= limit
                        && !(merged && (detail.target_slot.is_some() || detail.shared_caller))
                    {
                        group.truncated = true;
                        continue;
                    }
                    *count += 1;
                }
                group.edges.push(edge);
                ctx.details.push(detail);
            }
        }
        if additional.is_empty() {
            return Ok(results.pop().expect("one target").1);
        }
        Ok(ExploreResult::Batch(results))
    })
}

// Never splice working-tree text or mapped/generated content into indexed coordinates.
fn source(root: &StoredEntity) -> Option<String> {
    let (Content::Code(body), Range::Text(range)) =
        (root.entity.content(), root.entity.source_range())
    else {
        return None;
    };
    if root.entity.source_map().is_some()
        || body.is_empty()
        || body.len()
            != range
                .end_byte_offset()
                .checked_sub(range.start_byte_offset())?
    {
        return None;
    }
    // One lookahead character guarantees the renderer can detect a clipped last line.
    Some(body.chars().take(EXPLORE_CHAR_LIMIT + 1).collect())
}

fn position<'a>(symbol: &'a str, file: Option<&Path>) -> EngineResult<Option<(&'a Path, usize)>> {
    let Some((path, number)) = symbol.rsplit_once(':') else {
        return Ok(None);
    };
    // Keep C++/Rust qualification and the top-level ::name spelling intact.
    if path.ends_with(':') {
        return Ok(None);
    }
    let invalid = || {
        EngineError::invalid_argument(
            "Use a workspace-relative path and a positive line number, e.g. src/lib.rs:42",
        )
    };
    let line = number.parse::<usize>().map_err(|_| invalid())?;
    if line == 0
        || !number.bytes().all(|b| b.is_ascii_digit())
        || path.is_empty()
        || path.contains(':')
    {
        return Err(invalid());
    }
    let path = Path::new(path);
    if path
        .components()
        .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err(invalid());
    }
    if file.is_some_and(|f| f != path) {
        return Err(EngineError::invalid_argument(
            "file conflicts with the source position in symbol",
        ));
    }
    Ok(Some((path, line)))
}

type LineMatches = BTreeMap<usize, Vec<(Rc<StoredEntity>, SymbolDefinition)>>;

// Hydrate each file once per snapshot. Retain only matches, sharing a body
// across lines. Resolve slots in the original order so aliases stay stable.
fn grouped_positions<'a>(
    positions: &[Option<(&'a Path, usize)>],
    mut load: impl FnMut(&Path, &mut LineMatches) -> EngineResult<()>,
) -> EngineResult<BTreeMap<&'a Path, LineMatches>> {
    let mut files = BTreeMap::<_, LineMatches>::new();
    for &(path, line) in positions.iter().flatten() {
        files.entry(path).or_default().entry(line).or_default();
    }
    for (path, lines) in &mut files {
        load(path, lines)?;
    }
    Ok(files)
}

fn enclosing(
    view: &ReadView<'_>,
    path: &Path,
    lines: &mut LineMatches,
    signal: Option<&CancellationToken>,
) -> EngineResult<()> {
    check_cancelled(signal)?;
    let ids = view.exact_file_ids(path)?;
    for file in view
        .fetch_files(&ids)?
        .into_values()
        .filter(|f| f.index_status().is_indexed())
    {
        for entity in view.entities_for_file(file.id())? {
            check_cancelled(signal)?;
            let Range::Text(range) = entity.source_range() else {
                continue;
            };
            let start = range.start_line();
            let end = range
                .end_line()
                .saturating_sub(usize::from(range.end_byte_column() == 0));
            if entity.file_id() != file.id() || start > end {
                continue;
            }
            let mut hits = lines.range_mut(start..=end).peekable();
            if hits.peek().is_none() {
                continue;
            }
            let stored = Rc::new(StoredEntity {
                entity,
                file: file.clone(),
            });
            if let Some(symbol) = describe(&stored) {
                for (_, candidates) in hits {
                    candidates.push((Rc::clone(&stored), symbol.clone()));
                }
            }
        }
    }
    for candidates in lines.values_mut() {
        retain_innermost(candidates);
    }
    Ok(())
}

fn retain_innermost(candidates: &mut Vec<(Rc<StoredEntity>, SymbolDefinition)>) {
    // Drop strict containers, never select between adjacent definitions on one line.
    let bounds = |stored: &StoredEntity| {
        let Range::Text(r) = stored.entity.source_range() else {
            unreachable!()
        };
        (r.start_byte_offset(), r.end_byte_offset())
    };
    candidates.sort_by_key(|(stored, symbol)| {
        let (start, end) = bounds(stored);
        (std::cmp::Reverse(start), end, symbol.name.clone())
    });
    let mut inner = None;
    candidates.retain(|(stored, _)| {
        let span = bounds(stored);
        if let Some((start, end)) = inner
            && end <= span.1
            && (start, end) != span
        {
            return false;
        }
        inner = Some(span);
        true
    });
    candidates.sort_by_key(|(stored, _)| bounds(stored));
}

fn call_direction(relation: ExploreRelation) -> Option<Direction> {
    match relation {
        ExploreRelation::Callers => Some(Direction::In),
        ExploreRelation::Callees => Some(Direction::Out),
        _ => None,
    }
}

fn signature(root: &StoredEntity) -> Option<String> {
    let EntityMetadata::Code(m) = root.entity.metadata()? else {
        return None;
    };
    let s = m.signature.as_ref()?;
    let mut sig: String = s.chars().take(512).collect();
    if sig.len() < s.len() {
        sig.push('…');
    }
    Some(sig)
}

fn read(
    view: &ReadView<'_>,
    root: &StoredEntity,
    symbol: SymbolDefinition,
    relation: ExploreRelation,
    signal: Option<&CancellationToken>,
    seen: &mut HashMap<EntityId, usize>,
    slot: usize,
    merged: bool,
) -> EngineResult<ExploreResult> {
    check_cancelled(signal)?;
    let mut duplicate = |entity: &StoredEntity| match seen.entry(entity.entity.id().clone()) {
        std::collections::hash_map::Entry::Occupied(e) => Some(ExploreResult::Duplicate(*e.get())),
        std::collections::hash_map::Entry::Vacant(e) => {
            e.insert(slot);
            None
        }
    };
    let mut context = ExploreContext::default();
    let implementation;
    let (root, symbol) = if is_declaration(root) {
        let (mut bodies, truncated) = evidence::implementations(view, root, signal)?;
        if truncated || bodies.len() != 1 {
            if let Some(result) = duplicate(root) {
                return Ok(result);
            }
            return Ok(ExploreResult::Declaration {
                source: source(root),
                signature: signature(root),
                declaration: symbol,
                implementations: bodies
                    .into_iter()
                    .map(|(_, definition)| definition)
                    .take(MAX_SYMBOL_MATCHES)
                    .collect(),
                truncated,
            });
        }
        context.declaration = Some(symbol);
        let (body, definition) = bodies.pop().expect("one implementation");
        implementation = body;
        (&implementation, definition)
    } else {
        (root, symbol)
    };
    if let Some(result) = duplicate(root) {
        return Ok(result);
    }
    context.source = source(root);
    if merged && let Some(EntityMetadata::Code(m)) = root.entity.metadata() {
        context.is_container = matches!(
            m.symbol_type,
            Some(SymbolType::Class | SymbolType::Interface | SymbolType::Enum | SymbolType::Module)
        );
        context.signature = signature(root);
    }
    if view.ensure_graph().is_err() {
        context.graph_unavailable = true;
        return Ok(ExploreResult::Found(
            SymbolRelationships {
                symbol,
                edges: Vec::new(),
                truncated: false,
            },
            context,
        ));
    }
    if relation == ExploreRelation::Callees || (!merged && relation == ExploreRelation::Overview) {
        evidence::pending(view, root, &mut context, signal)?;
    }
    if let Some(direction) = call_direction(relation) {
        let path = paths::expand(view, root, symbol, direction, signal)?;
        check_cancelled(signal)?;
        return Ok(ExploreResult::Calls(path, context));
    }
    let group = direct(view, root, symbol, relation, signal, &mut context.details)?;
    Ok(ExploreResult::Found(group, context))
}

fn direct(
    view: &ReadView<'_>,
    root: &StoredEntity,
    symbol: SymbolDefinition,
    relation: ExploreRelation,
    signal: Option<&CancellationToken>,
    details: &mut Vec<ExploreDetail>,
) -> EngineResult<SymbolRelationships> {
    let mut result = SymbolRelationships {
        symbol,
        edges: Vec::new(),
        truncated: false,
    };
    // Give each direction its own budget so a popular symbol still shows its callees.
    let mut add = |direction, kinds: &[GraphEdgeKind]| -> EngineResult<()> {
        let mut evidence = Vec::new();
        let group = collect_match_with(
            view,
            root,
            DIRECT_LIMIT,
            direction,
            Some(kinds),
            signal,
            |edge, peer| {
                let signature = peer.and_then(|p| match p.entity.metadata()? {
                    EntityMetadata::Code(code)
                        if code.symbol_type == Some(SymbolType::Function) =>
                    {
                        code.signature.as_ref().map(|s| {
                            let mut text: String = s.chars().take(200).collect();
                            if text.len() < s.len() {
                                text.push('…');
                            }
                            text
                        })
                    }
                    _ => None,
                });
                let caller = if edge.direction == Direction::In {
                    peer
                } else {
                    Some(root)
                };
                let snippet = caller
                    .filter(|_| edge.kind == GraphEdgeKind::Calls)
                    .and_then(|s| paths::source_line(s, edge.line?, edge.column));
                evidence.push(ExploreDetail {
                    peer: peer.map(|p| p.entity.id().clone()),
                    signature,
                    snippet,
                    ..Default::default()
                });
            },
        )?
        .ok_or_else(|| EngineError::not_found("starting definition is no longer available"))?;
        result.truncated |= group.truncated;
        for (edge, detail) in group.edges.into_iter().zip(evidence) {
            if edge.symbol.is_none() {
                continue;
            }
            if relation == ExploreRelation::Overview
                && let Some(index) = result.edges.iter().position(|e| {
                    e.kind == edge.kind && e.direction == edge.direction && e.symbol == edge.symbol
                })
            {
                if result.edges[index].line.is_none() && edge.line.is_some() {
                    result.edges[index] = edge;
                    details[index] = detail;
                } else if let Some(line) = edge.line
                    && edge.line != result.edges[index].line
                    && !details[index].other_lines.contains(&line)
                {
                    details[index].other_lines.push(line);
                    if let Some(snippet) = detail.snippet {
                        details[index].other_sites.push((line, snippet));
                    }
                }
                continue;
            }
            details.push(detail);
            result.edges.push(edge);
        }
        Ok(())
    };
    match relation {
        ExploreRelation::Overview => {
            add(Direction::In, &[GraphEdgeKind::Contains])?;
            if matches!(root.entity.metadata(), Some(EntityMetadata::Code(m))
                if matches!(m.symbol_type, Some(SymbolType::Class | SymbolType::Interface | SymbolType::Enum | SymbolType::Module)))
            {
                add(Direction::Out, TYPE_KINDS)?;
                add(Direction::In, TYPE_KINDS)?;
                add(Direction::Out, &[GraphEdgeKind::Contains])?;
            } else {
                add(Direction::In, &[GraphEdgeKind::Calls])?;
                add(Direction::Out, &[GraphEdgeKind::Calls])?;
            }
        }
        ExploreRelation::Members => add(Direction::Out, &[GraphEdgeKind::Contains])?,
        ExploreRelation::Supertypes => add(Direction::Out, TYPE_KINDS)?,
        ExploreRelation::Subtypes => add(Direction::In, TYPE_KINDS)?,
        ExploreRelation::Callers | ExploreRelation::Callees => unreachable!(),
    }
    check_cancelled(signal)?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn locate_positions_load_each_file_once_even_for_duplicate_lines() {
        let a = Path::new("src/a.cc");
        let b = Path::new("src/b.cc");
        let mut positions: Vec<_> = (1..=29).map(|n| Some((a, n))).collect();
        positions.extend([Some((a, 1)), None, Some((b, 8))]);
        let mut reads = Vec::new();
        let files = grouped_positions(&positions, |path, lines| {
            reads.push((path.to_owned(), lines.len()));
            Ok(())
        })
        .unwrap();
        assert_eq!(reads, [(a.to_owned(), 29), (b.to_owned(), 1)]);
        assert!(files[b].contains_key(&8));
    }

    #[test]
    fn positions_are_one_based_exact_paths_and_do_not_shadow_qualified_names() {
        for name in ["a.b", "A::b", "::foo", "b"] {
            assert_eq!(position(name, None).unwrap(), None);
        }
        let file = Path::new("a[1]/文件.py");
        assert_eq!(
            position("a[1]/文件.py:88", Some(file)).unwrap(),
            Some((file, 88))
        );
        assert!(position("other.py:1", Some(file)).is_err());
        for bad in [
            "a.py:0",
            "a.py:-1",
            "a.py:12:3",
            "a.py:q",
            "/app/a.py:1",
            "a/../b.py:1",
            ":8",
            "a.py:9999999999999999999999999999",
        ] {
            assert!(position(bad, None).is_err(), "{bad}");
        }
    }
}
