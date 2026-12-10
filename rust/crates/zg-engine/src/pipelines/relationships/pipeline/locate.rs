//! Read indexed symbol locations with optional direct graph relationships.
use super::*;
use crate::{
    api::relationships::{LocateRelationships, LocateResult, SymbolLocation},
    domain::SymbolType,
};
use std::path::Path;

const DIRECT_TYPE_LIMIT: usize = 20;

pub(in crate::pipelines::relationships) fn query(
    store: &impl RelationshipStorage,
    options: &RelationshipOptions,
    file: Option<&Path>,
) -> EngineResult<LocateResult> {
    let signal = options.signal.as_ref();
    let (mut name, mut scope) = normalize(options)?;
    store.read_snapshot(|view| {
        check_cancelled(signal)?;
        let filter = file
            .map(|path| {
                view.exact_file_ids(path).map(|ids| StorageSearchFilter {
                    file_ids: Some(ids),
                    ..Default::default()
                })
            })
            .transpose()?;
        let mut selected = select_symbols(
            view,
            &name,
            scope.as_deref(),
            filter.as_ref(),
            MAX_SYMBOL_MATCHES + 1,
        )?;
        if selected.is_empty()
            && name
                .rsplit_once('.')
                .is_some_and(|(scope, name)| !scope.is_empty() && !name.is_empty())
        {
            (name, scope) = split_symbol(&options.symbol.trim().replace('.', "::"));
            selected = select_symbols(
                view,
                &name,
                scope.as_deref(),
                filter.as_ref(),
                MAX_SYMBOL_MATCHES + 1,
            )?;
        }
        let truncated = selected.len() > MAX_SYMBOL_MATCHES;
        let mut matches: Vec<_> = load_symbols(view, selected)?
            .into_iter()
            .filter_map(|stored| {
                let location = SymbolLocation {
                    definition: describe(&stored)?,
                    declaration: is_declaration(&stored),
                };
                Some((stored, location))
            })
            .collect();
        matches.sort_by(|(_, a), (_, b)| {
            (
                a.declaration,
                &a.definition.file_path,
                a.definition.start_line,
                &a.definition.name,
            )
                .cmp(&(
                    b.declaration,
                    &b.definition.file_path,
                    b.definition.start_line,
                    &b.definition.name,
                ))
        });
        check_cancelled(signal)?;

        let Some((root, first)) = matches.first() else {
            let mut suggestions = if scope.is_some() {
                suggest_exact_symbols(view, &name, filter.as_ref()).unwrap_or_default()
            } else {
                Vec::new()
            };
            if suggestions.is_empty() {
                suggestions = suggest_symbols(view, &name, filter.as_ref()).unwrap_or_default();
            }
            check_cancelled(signal)?;
            return Ok(LocateResult::Missing(
                suggestions.iter().filter_map(describe).collect(),
            ));
        };

        // A body can be accompanied by declarations of the same qualified name.
        // Other bodies and unrelated declarations can denote a different start.
        let ambiguous = truncated
            || matches.iter().skip(1).any(|(_, other)| {
                first.declaration
                    || !other.declaration
                    || first.definition.name != other.definition.name
            });
        if ambiguous {
            return Ok(LocateResult::Ambiguous {
                locations: matches
                    .into_iter()
                    .take(MAX_SYMBOL_MATCHES)
                    .map(|(_, location)| location)
                    .collect(),
                truncated,
            });
        }

        let relationships = read_relationships(view, root, signal).ok();
        // Graph errors are optional, but cancellation must still abort the request.
        check_cancelled(signal)?;
        Ok(LocateResult::Found {
            locations: matches.into_iter().map(|(_, location)| location).collect(),
            relationships,
        })
    })
}

fn read_relationships(
    view: &ReadView<'_>,
    root: &StoredEntity,
    signal: Option<&CancellationToken>,
) -> EngineResult<LocateRelationships> {
    view.ensure_graph()?;
    let owner = collect_match(
        view,
        root,
        1,
        Direction::In,
        Some(&[GraphEdgeKind::Contains]),
        signal,
    )?
    .and_then(|matched| matched.edges.into_iter().find_map(|edge| edge.symbol));

    let is_type = matches!(
        root.entity.metadata(),
        Some(EntityMetadata::Code(metadata))
            if matches!(metadata.symbol_type, Some(SymbolType::Class | SymbolType::Interface | SymbolType::Enum))
    );
    let relationships = if is_type {
        collect_match(
            view,
            root,
            DIRECT_TYPE_LIMIT,
            Direction::Both,
            Some(&[GraphEdgeKind::Extends, GraphEdgeKind::Implements]),
            signal,
        )?
    } else {
        None
    };
    let truncated = relationships
        .as_ref()
        .is_some_and(|matched| matched.truncated);
    let types = is_type.then(|| {
        relationships
            .map(|matched| {
                matched
                    .edges
                    .into_iter()
                    .filter(|edge| edge.symbol.is_some())
                    .collect()
            })
            .unwrap_or_default()
    });
    Ok(LocateRelationships {
        owner,
        types,
        truncated,
    })
}
