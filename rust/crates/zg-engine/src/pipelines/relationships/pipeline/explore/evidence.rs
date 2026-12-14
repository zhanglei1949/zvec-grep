//! Extra navigation evidence, confined to the selected symbol and read snapshot.
use super::*;
use crate::{
    api::relationships::UnresolvedCall,
    domain::CodeMetadata,
    pipelines::indexing::graph_resolver::same_symbol,
    storage::{graph::StoredPendingRef, outer_parameter_group, parameter_evidence},
};

const SCAN: usize = 32;
const MAX_PENDING: usize = 3;
const MAX_HINTS: usize = 2;

fn code(stored: &StoredEntity) -> Option<&CodeMetadata> {
    match stored.entity.metadata()? {
        EntityMetadata::Code(meta) => Some(meta),
        _ => None,
    }
}

fn language_matches(a: Option<Language>, b: Option<Language>) -> bool {
    a == b
        || matches!(
            (a, b),
            (
                Some(Language::C | Language::Cpp),
                Some(Language::C | Language::Cpp)
            )
        )
}

// Read only the cv/ref sequence after the declarator, before noexcept(...),
// attributes or a trailing return type. Whitespace and cv order are immaterial.
fn cpp_qualifiers(signature: &str) -> Option<(bool, bool, u8)> {
    let (_, end) = outer_parameter_group(signature)?;
    let mut tail = signature[end + 1..].trim_start();
    let (mut is_const, mut is_volatile) = (false, false);
    loop {
        if let Some(rest) = tail.strip_prefix("const") {
            is_const = true;
            tail = rest.trim_start();
        } else if let Some(rest) = tail.strip_prefix("volatile") {
            is_volatile = true;
            tail = rest.trim_start();
        } else {
            break;
        }
    }
    let reference = if tail.starts_with("&&") {
        2
    } else {
        u8::from(tail.starts_with('&'))
    };
    Some((is_const, is_volatile, reference))
}

#[test]
fn cpp_qualifiers_follow_the_declarator_not_noexcept_or_the_return_type() {
    for (signature, expected) in [
        ("int get() const noexcept(true);", (true, false, 0)),
        ("int get() noexcept(true)", (false, false, 0)),
        ("int get()const&noexcept(true);", (true, false, 1)),
        (
            "int get() volatile const && noexcept(ok(1))",
            (true, true, 2),
        ),
        ("auto get() const volatile&& -> int&", (true, true, 2)),
        ("auto operator()(int) -> const int&", (false, false, 0)),
    ] {
        assert_eq!(cpp_qualifiers(signature), Some(expected), "{signature}");
    }
}

pub(in super::super) fn compatible(declaration: &StoredEntity, definition: &StoredEntity) -> bool {
    let (Some(decl), Some(body)) = (code(declaration), code(definition)) else {
        return false;
    };
    if body.is_declaration
        || body.symbol_type != decl.symbol_type
        || body.symbol_name != decl.symbol_name
        || body.scope != decl.scope
        || !language_matches(decl.language, body.language)
        || (decl.has_internal_linkage != body.has_internal_linkage)
        || (decl.has_internal_linkage && declaration.file.id() != definition.file.id())
    {
        return false;
    }
    let params = parameter_evidence(decl.signature.as_deref());
    let other = parameter_evidence(body.signature.as_deref());
    if decl.symbol_type == Some(SymbolType::Function)
        && (params.is_none() || other.is_none() || decl.arity.is_none() || body.arity.is_none())
    {
        return false;
    }
    // C++ methods can also overload on cv/ref qualifiers after the parameter list.
    if (decl.language == Some(Language::Cpp) || body.language == Some(Language::Cpp))
        && decl.symbol_type == Some(SymbolType::Function)
        && decl.signature.as_deref().and_then(cpp_qualifiers)
            != body.signature.as_deref().and_then(cpp_qualifiers)
    {
        return false;
    }
    same_symbol(
        decl.arity.and_then(|n| n.try_into().ok()),
        params.as_deref(),
        body.arity.and_then(|n| n.try_into().ok()),
        other.as_deref(),
    )
}

pub(super) fn implementations(
    view: &ReadView<'_>,
    root: &StoredEntity,
    signal: Option<&CancellationToken>,
) -> EngineResult<(Vec<(StoredEntity, SymbolDefinition)>, bool)> {
    let decl = code(root).expect("described symbol");
    let name = decl.symbol_name.as_deref().expect("named declaration");
    // A file selector identifies the declaration, not the location of its body.
    let mut selected = select_symbols(
        view,
        name,
        Some(decl.scope.as_deref().unwrap_or("")),
        None,
        SCAN + 1,
    )?;
    let overflow = selected.len() > SCAN;
    selected.truncate(SCAN);
    let mut bodies = Vec::new();
    for candidate in load_symbols(view, selected)? {
        check_cancelled(signal)?;
        if compatible(root, &candidate)
            && let Some(symbol) = describe(&candidate)
        {
            bodies.push((candidate, symbol));
        }
    }
    bodies.sort_by_key(|(_, s)| (s.file_path.clone(), s.start_line));
    let truncated = overflow || bodies.len() > MAX_SYMBOL_MATCHES;
    Ok((bodies, truncated))
}

pub(super) fn pending(
    view: &ReadView<'_>,
    root: &StoredEntity,
    context: &mut ExploreContext,
    signal: Option<&CancellationToken>,
) -> EngineResult<()> {
    let Some(owner) = code(root).filter(|m| m.symbol_type == Some(SymbolType::Function)) else {
        return Ok(());
    };
    let rows = view.pending_calls(root.entity.id(), root.file.id(), SCAN + 1)?;
    context.truncated = rows.len() > SCAN;
    let mut sites = Vec::new();
    for row in rows.iter().take(SCAN) {
        check_cancelled(signal)?;
        let call = &row.reference;
        let Some(source) = paths::source_line(root, call.line, Some(call.column)) else {
            continue;
        };
        let raw = call
            .metadata
            .get("rawText")
            .and_then(|t| t.as_str())
            .unwrap_or(&call.ref_name);
        let name = if row.name_tail.is_empty() {
            &call.ref_name
        } else {
            &row.name_tail
        };
        if name.trim().is_empty() || raw.is_empty() || !source.contains(raw) {
            continue;
        }
        let receiver = call.receiver_name.as_deref().filter(|s| !s.is_empty());
        let forwarding = source.strip_prefix("return ").is_some_and(|rest| {
            rest.trim_start()
                .strip_prefix(raw)
                .is_some_and(|s| s.trim_start().starts_with('('))
        });
        if receiver.is_none() && !forwarding {
            continue;
        }
        let own = matches!(receiver, Some("self" | "this" | "cls" | "super"));
        sites.push((
            (!forwarding, !own, call.line, call.column),
            row,
            name,
            source,
        ));
    }
    sites.sort_by_key(|s| s.0);
    let mut seen = HashSet::new();
    for ((_, _, line, _), row, name, source) in sites {
        let call = &row.reference;
        if !seen.insert((name, &call.receiver_name, call.arity)) {
            continue;
        }
        if context.pending.len() == MAX_PENDING {
            context.truncated = true;
            break;
        }
        check_cancelled(signal)?;
        let (candidates, more) = hints(view, root, owner, name, row, signal)?;
        context.truncated |= more;
        context.pending.push(UnresolvedCall {
            line,
            column: call.column,
            source,
            candidates,
        });
    }
    check_cancelled(signal)
}

/// These are inspected as possible definitions only. In particular, a same-file
/// sibling class with a matching method does not establish the type of self.
fn hints(
    view: &ReadView<'_>,
    root: &StoredEntity,
    owner: &CodeMetadata,
    name: &str,
    row: &StoredPendingRef,
    signal: Option<&CancellationToken>,
) -> EngineResult<(Vec<SymbolDefinition>, bool)> {
    let receiver = row.reference.receiver_name.as_deref();
    let arity = row.reference.arity;
    // Never broaden a resolver-supplied candidate set to unrelated names.
    let (candidates, overflow) = if let Some(ids) = &row.candidates {
        let keys: Vec<_> = ids
            .iter()
            .take(SCAN)
            .cloned()
            .map(EntityId::from_string)
            .collect();
        (
            get_entities(view, &keys)?.into_values().collect(),
            ids.len() > SCAN,
        )
    } else {
        let mut selected = select_symbols(view, name, None, None, SCAN + 1)?;
        let overflow = selected.len() > SCAN;
        selected.truncate(SCAN);
        (load_symbols(view, selected)?, overflow)
    };
    let mut ranked = Vec::new();
    for candidate in candidates {
        check_cancelled(signal)?;
        let Some(meta) = code(&candidate) else {
            continue;
        };
        let same_file = root.file.id() == candidate.file.id();
        if !candidate.file.index_status().is_indexed()
            || meta.symbol_name.as_deref() != Some(name)
            || meta.is_declaration
            || meta.symbol_type != Some(SymbolType::Function)
            || !language_matches(owner.language, meta.language)
            || (receiver.is_some() && meta.scope.as_deref().is_none_or(str::is_empty))
            || (meta.has_internal_linkage && !same_file)
            || arity
                .zip(meta.arity)
                .is_some_and(|(given, expected)| given != expected)
        {
            continue;
        }
        let Some(symbol) = describe(&candidate) else {
            continue;
        };
        let same_owner = match receiver {
            Some("self" | "this" | "cls") => owner.scope == meta.scope,
            Some(r) => meta.scope.as_deref() == Some(r),
            None => false,
        };
        let nearby = symbol.file_path.parent() == root.file.relative_path().parent();
        ranked.push((
            (!same_owner, !same_file, !nearby, meta.arity.is_none()),
            symbol,
        ));
    }
    ranked.sort_by(|(a, x), (b, y)| {
        (a, &x.file_path, x.start_line, &x.name).cmp(&(b, &y.file_path, y.start_line, &y.name))
    });
    let truncated = overflow || ranked.len() > MAX_HINTS;
    Ok((
        ranked.into_iter().take(MAX_HINTS).map(|(_, s)| s).collect(),
        truncated,
    ))
}
