//! Open the indexed workspace and read a consistent relationship snapshot off the async workers.

use std::path::Path;

use crate::{
    EngineError, EngineResult,
    api::relationships::{DefinitionMatch, Direction, RelationshipOptions, RelationshipResult},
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

use super::pipeline;

pub(crate) async fn query(
    indexing: &WorkspaceIndexService,
    options: &RelationshipOptions,
    read_sessions: Option<&ReadSessionCache>,
    direction: Direction,
) -> EngineResult<RelationshipResult> {
    read_index(
        indexing,
        options,
        read_sessions,
        true,
        move |storage, request| pipeline::query_symbols(storage, request, direction),
    )
    .await
}

pub(crate) async fn find_definition(
    indexing: &WorkspaceIndexService,
    options: &RelationshipOptions,
    read_sessions: Option<&ReadSessionCache>,
) -> EngineResult<Vec<DefinitionMatch>> {
    read_index(
        indexing,
        options,
        read_sessions,
        false,
        pipeline::definitions,
    )
    .await
}

async fn read_index<T: Send + 'static>(
    indexing: &WorkspaceIndexService,
    options: &RelationshipOptions,
    read_sessions: Option<&ReadSessionCache>,
    require_graph: bool,
    query: impl Fn(&IndexStore, &RelationshipOptions) -> EngineResult<T> + Send + 'static,
) -> EngineResult<T> {
    options.validate()?;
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
    if require_graph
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
            query(storage, &request).map_err(|error| workspace_error(error, &source_root))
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
