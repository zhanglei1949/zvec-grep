//! Read operations used by indexed search, independently of indexing writes.

use std::{collections::HashSet, path::PathBuf, time::Instant};

use crate::{
    EngineError, EngineResult,
    domain::{Direction, FileEdge, FileId, GraphEdgeKind},
    storage::{
        IndexStore, IndexedSourceFile,
        types::{StorageSearchFilter, StorageSearchHit, StoredFileAttributes, StoredSearchData},
    },
};

pub(crate) trait SearchStorage: Send + Sync {
    fn list_file_paths(&self) -> EngineResult<Vec<(FileId, PathBuf)>>;
    fn list_file_attributes(&self) -> EngineResult<Vec<StoredFileAttributes>>;
    fn has_non_unicode_file_names(&self) -> EngineResult<bool>;
    fn load_search_hits(&self, hits: &[StorageSearchHit]) -> EngineResult<StoredSearchData>;
    fn indexed_sources(&self, _paths: &HashSet<PathBuf>) -> EngineResult<Vec<IndexedSourceFile>> {
        Err(EngineError::unsupported(
            "stage index observation unavailable",
        ))
    }
    fn pool_graph_edges(&self, _ids: &[&str], _deadline: Instant) -> EngineResult<Vec<FileEdge>> {
        Err(EngineError::unsupported("search graph unavailable"))
    }
    fn search_fts(
        &self,
        query: &str,
        limit: usize,
        filter: Option<&StorageSearchFilter>,
    ) -> EngineResult<Vec<StorageSearchHit>>;
    fn search_vector(
        &self,
        model: &str,
        vector: &[f32],
        limit: usize,
        filter: Option<&StorageSearchFilter>,
    ) -> EngineResult<Vec<StorageSearchHit>>;
}

impl SearchStorage for IndexStore {
    fn list_file_paths(&self) -> EngineResult<Vec<(FileId, PathBuf)>> {
        self.list_file_paths()
    }

    fn list_file_attributes(&self) -> EngineResult<Vec<StoredFileAttributes>> {
        self.list_file_attributes()
    }

    fn has_non_unicode_file_names(&self) -> EngineResult<bool> {
        self.has_non_unicode_file_names()
    }

    fn load_search_hits(&self, hits: &[StorageSearchHit]) -> EngineResult<StoredSearchData> {
        self.load_search_hits(hits)
    }

    fn indexed_sources(&self, paths: &HashSet<PathBuf>) -> EngineResult<Vec<IndexedSourceFile>> {
        self.indexed_sources(paths)
    }

    fn pool_graph_edges(&self, ids: &[&str], deadline: Instant) -> EngineResult<Vec<FileEdge>> {
        let pool: HashSet<_> = ids.iter().copied().collect();
        let kinds = [
            GraphEdgeKind::Calls,
            GraphEdgeKind::Extends,
            GraphEdgeKind::Implements,
        ];
        let check_budget = || {
            if Instant::now() >= deadline {
                return Err(EngineError::storage_failure(
                    "search graph read exceeded its budget",
                ));
            }
            Ok(())
        };
        self.read_snapshot(|view| {
            view.ensure_graph()?;
            let mut edges = Vec::new();
            for id in ids {
                check_budget()?;
                view.neighborhood(id, Direction::Out, Some(&kinds), |rows| {
                    for edge in rows {
                        check_budget()?;
                        let edge = edge?;
                        if edge.source != edge.target && pool.contains(edge.target.as_str()) {
                            edges.push(edge);
                        }
                    }
                    Ok(())
                })?;
            }
            Ok(edges)
        })
    }

    fn search_fts(
        &self,
        query: &str,
        limit: usize,
        filter: Option<&StorageSearchFilter>,
    ) -> EngineResult<Vec<StorageSearchHit>> {
        self.search_fts(query, limit, filter)
    }

    fn search_vector(
        &self,
        model: &str,
        vector: &[f32],
        limit: usize,
        filter: Option<&StorageSearchFilter>,
    ) -> EngineResult<Vec<StorageSearchHit>> {
        self.search_vector(model, vector, limit, filter)
    }
}
