//! Open the indexed workspace and read a consistent relationship snapshot off the async workers.

use std::path::Path;

use crate::{
    EngineError, EngineResult,
    api::relationships::{
        CallPathOptions, CallPathResult, Direction, LocateOptions, LocateResult,
        RelationshipOptions, RelationshipResult,
    },
    domain::IndexDescriptor,
    pipelines::{
        indexing::service::WorkspaceIndexService,
        read_access::{ReadSource, acquire_read_source},
    },
    storage::{
        IndexStore,
        read_session::{ReadSessionCache, ReadSessionLease},
    },
    utils::{directory_exists, resolve_directory},
    workspace::{find_nearest_workspace, lock::LockWait, manifest::read_workspace_manifest},
};

use super::pipeline::{normalize, query_symbols};

pub(crate) async fn query(
    indexing: &WorkspaceIndexService,
    options: &RelationshipOptions,
    read_sessions: Option<&ReadSessionCache>,
    direction: Direction,
) -> EngineResult<RelationshipResult> {
    let (name, scope) = normalize(options)?;
    with_store(
        indexing,
        options,
        read_sessions,
        true,
        move |store, request| query_symbols(store, &name, scope.as_deref(), request, direction),
    )
    .await
}

pub(crate) async fn traverse(
    indexing: &WorkspaceIndexService,
    paths: CallPathOptions,
    read_sessions: Option<&ReadSessionCache>,
) -> EngineResult<CallPathResult> {
    if !paths.root.is_absolute() {
        return Err(EngineError::invalid_argument(
            "root must be an absolute workspace path",
        ));
    }
    if paths.direction == Direction::Both {
        return Err(EngineError::invalid_argument("choose callers or callees"));
    }
    if let Some(file) = &paths.file
        && (file.as_os_str().is_empty()
            || file
                .components()
                .any(|part| !matches!(part, std::path::Component::Normal(_))))
    {
        return Err(EngineError::invalid_argument(
            "file must be an exact workspace-relative path",
        ));
    }
    let options = RelationshipOptions {
        root: Some(paths.root),
        symbol: paths.symbol,
        signal: paths.signal,
        ..RelationshipOptions::default()
    };
    let (name, scope) = normalize(&options)?;
    with_store(
        indexing,
        &options,
        read_sessions,
        true,
        move |store, request| {
            super::pipeline::paths::query(
                store,
                &name,
                scope.as_deref(),
                request,
                paths.file.as_deref(),
                paths.direction,
            )
        },
    )
    .await
}

pub(crate) async fn locate(
    indexing: &WorkspaceIndexService,
    request: LocateOptions,
    read_sessions: Option<&ReadSessionCache>,
) -> EngineResult<LocateResult> {
    request.validate()?;
    let options = RelationshipOptions {
        root: Some(request.root),
        symbol: request.symbol,
        signal: request.signal,
        ..RelationshipOptions::default()
    };
    with_store(
        indexing,
        &options,
        read_sessions,
        false,
        move |store, request_options| {
            super::pipeline::locate::query(
                store,
                request_options,
                request.file.as_deref(),
                &request.additional_symbols,
                request.full_source,
            )
        },
    )
    .await
}

pub(crate) async fn explore_symbol(
    indexing: &WorkspaceIndexService,
    request: LocateOptions,
    relation: crate::api::relationships::ExploreRelation,
    merged: bool,
    read_sessions: Option<&ReadSessionCache>,
) -> EngineResult<crate::api::relationships::ExploreResult> {
    request.validate()?;
    if !merged
        && (request.additional_symbols.len() >= crate::api::relationships::MAX_EXPLORE_SYMBOLS
            || (!request.additional_symbols.is_empty() && request.file.is_some())
            || request.full_source)
    {
        return Err(crate::EngineError::invalid_argument(
            "Explore accepts 1–3 targets, file only for a single target, and no preview option",
        ));
    }
    let options = RelationshipOptions {
        root: Some(request.root),
        symbol: request.symbol,
        signal: request.signal,
        ..RelationshipOptions::default()
    };
    with_store(
        indexing,
        &options,
        read_sessions,
        false,
        move |store, options| {
            super::pipeline::explore::query(
                store,
                options,
                request.file.as_deref(),
                &request.additional_symbols,
                relation,
                merged,
            )
        },
    )
    .await
}

async fn with_store<T: Send + 'static>(
    indexing: &WorkspaceIndexService,
    options: &RelationshipOptions,
    read_sessions: Option<&ReadSessionCache>,
    graph_required: bool,
    operation: impl FnOnce(&IndexStore, &RelationshipOptions) -> EngineResult<T> + Send + 'static,
) -> EngineResult<T> {
    let wait = LockWait::new(options.signal.as_ref(), options.lock_timeout_ms)?;
    wait.check_cancelled()?;
    let requested = resolve_directory(options.root.as_deref())?;
    let (source_root, layout) = find_nearest_workspace(&requested)?.ok_or_else(missing_index)?;
    let workspace = read_workspace_manifest(&source_root, &layout)?.ok_or_else(missing_index)?;
    if !workspace.index_enabled() {
        return Err(missing_index());
    }
    // Reject disabled workspaces before waiting for a reader or borrowing a writer.
    // Storage still uses the current configuration after admission, since a rebuild may intervene.
    if graph_required
        && !workspace
            .index()
            .descriptor()
            .is_some_and(IndexDescriptor::graph)
    {
        return Err(workspace_error(
            EngineError::unsupported("graph support is disabled")
                .with_help("Rebuild the index with `zg --index --rebuild --graph`."),
            &source_root,
        ));
    }
    let source = acquire_read_source(
        &source_root,
        &layout,
        &wait,
        "relationships",
        Some(&indexing.writers),
        |_| Ok(Some(())),
    )
    .await?;
    let request = options.clone();
    let read_sessions = read_sessions.cloned();
    // The blocking task owns admission and storage leases. Aborting the async
    // caller must not release them while native reads are still running.
    let result = tokio::task::spawn_blocking(move || {
        let run = |storage: &IndexStore| {
            operation(storage, &request).map_err(|error| workspace_error(error, &source_root))
        };
        let _lock = match source {
            ReadSource::Writer { lease, .. } => return run(&lease.session.storage),
            ReadSource::Read(lock) => lock,
        };
        let workspace =
            read_workspace_manifest(&source_root, &layout)?.ok_or_else(missing_index)?;
        if !workspace.index_enabled() || !directory_exists(workspace.layout().index_dir())? {
            return Err(missing_index());
        }
        let storage = ReadSessionLease::for_workspace(&workspace, read_sessions.as_ref())?;
        let result = run(storage.storage());
        let close = storage.close();
        let result = result?;
        close?;
        Ok(result)
    })
    .await
    .map_err(|error| {
        EngineError::internal(format!("relationship query worker failed: {error}"))
    })??;
    wait.check_cancelled()?;
    Ok(result)
}

fn workspace_error(error: EngineError, root: &Path) -> EngineError {
    let help = error
        .help()
        .map(|help| format!("{help} Run this command in workspace '{}'.", root.display()));
    let error = if let Some(help) = help {
        error.with_help(help)
    } else {
        error
    };
    error.with_workspace_root(root)
}

fn missing_index() -> EngineError {
    EngineError::not_found("workspace index is unavailable; run `zg --index` first")
}
