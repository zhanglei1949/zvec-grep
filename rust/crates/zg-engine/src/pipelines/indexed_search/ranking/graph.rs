//! Personalized `PageRank` on resolved edges between loaded code candidates.

use std::{
    collections::{BTreeMap, HashMap},
    time::{Duration, Instant},
};

use super::{Scored, compare};
use crate::domain::{EdgeProvenance, EntityMetadata, FileEdge, GraphEdgeKind};

use super::super::{pipeline::ResolvedSearchRoute, storage::SearchStorage};

pub(super) const DEFAULT_CAP: f64 = 0.05;
const BUDGET: Duration = Duration::from_millis(30);
const RESTART: f64 = 0.35;
const MAX_ITERATIONS: usize = 80;
const TOLERANCE: f64 = 1e-6;
const TOP_SEEDS: usize = 5;
const EXACT_SHARE: f64 = 0.70;

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SeedStrategy {
    All,
    Top5,
    Exact,
}

impl SeedStrategy {
    pub(super) const ALL: [Self; 3] = [Self::All, Self::Top5, Self::Exact];

    pub(super) fn configured() -> Option<Self> {
        match std::env::var("ZG_GRAPH_RERANK").as_deref() {
            Ok("all") => Some(Self::All),
            Ok("top5") => Some(Self::Top5),
            Ok("exact") => Some(Self::Exact),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Fallback {
    NoEdges,
    GraphUnavailable,
    InvalidScores,
    BudgetExceeded,
    NoConvergence,
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub(crate) struct Propagation {
    pub(crate) restart: Vec<f64>,
    pub(crate) probabilities: Vec<f64>,
    pub(crate) exact_seed: Option<usize>,
    pub(crate) iterations: usize,
    pub(crate) residual: f64,
}

impl Propagation {
    pub(super) fn gains(&self, total: f64) -> Vec<f64> {
        self.probabilities
            .iter()
            .zip(&self.restart)
            .map(|(p, prior)| (total * (p - prior)).max(0.0))
            .collect()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Intent {
    Callers,
    Callees,
    Implementations,
    General,
}

impl Intent {
    fn from_routes(routes: &[ResolvedSearchRoute]) -> Self {
        let mut incoming = false;
        let mut downstream = false;
        let mut implementations = false;
        for route in routes {
            let query = route
                .query
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_ascii_lowercase();
            incoming |= mentions(&query, &["who calls", "callers of"], &["谁调用", "调用方"]);
            downstream |= mentions(&query, &["callees of"], &["调用了什么", "被调用函数"]);
            implementations |= mentions(
                &query,
                &["implementers of", "subclasses of"],
                &["接口实现", "有哪些子类"],
            );
        }
        match (incoming, downstream, implementations) {
            (true, false, false) => Self::Callers,
            (false, true, false) => Self::Callees,
            (false, false, true) => Self::Implementations,
            _ => Self::General,
        }
    }
}

fn mentions(query: &str, english: &[&str], chinese: &[&str]) -> bool {
    fn word_character(c: char) -> bool {
        c.is_alphanumeric() || c == '_'
    }
    chinese.iter().any(|phrase| query.contains(phrase))
        || english.iter().any(|phrase| {
            query.match_indices(phrase).any(|(start, text)| {
                !query[..start]
                    .chars()
                    .next_back()
                    .is_some_and(word_character)
                    && !query[start + text.len()..]
                        .chars()
                        .next()
                        .is_some_and(word_character)
            })
        })
}

pub(super) struct PoolGraph {
    transitions: Vec<Vec<(usize, f64)>>,
    budget_remaining: Duration,
    pub(super) edge_count: usize,
}

impl PoolGraph {
    pub(super) fn load(
        storage: &dyn SearchStorage,
        scored: &[Scored],
        routes: &[ResolvedSearchRoute],
    ) -> Result<Self, Fallback> {
        let deadline = Instant::now() + BUDGET;
        let ids = scored
            .iter()
            .map(|item| item.hit.entity.id().as_str())
            .collect::<Vec<_>>();
        if ids.len() < 2 {
            return Err(Fallback::NoEdges);
        }
        let edges = storage.pool_graph_edges(&ids, deadline);
        if Instant::now() >= deadline {
            return Err(Fallback::BudgetExceeded);
        }
        let edges = edges.map_err(|_| Fallback::GraphUnavailable)?;
        let mut graph = Self::build(&ids, edges, Intent::from_routes(routes))?;
        graph.budget_remaining = deadline.saturating_duration_since(Instant::now());
        if graph.budget_remaining.is_zero() {
            return Err(Fallback::BudgetExceeded);
        }
        Ok(graph)
    }

    fn build(ids: &[&str], edges: Vec<FileEdge>, intent: Intent) -> Result<Self, Fallback> {
        let nodes = ids
            .iter()
            .enumerate()
            .map(|(i, &id)| (id, i))
            .collect::<HashMap<_, _>>();
        let mut weights = vec![BTreeMap::<usize, f64>::new(); ids.len()];
        for edge in edges {
            let (Some(&source), Some(&target)) = (
                nodes.get(edge.source.as_str()),
                nodes.get(edge.target.as_str()),
            ) else {
                continue;
            };
            if source == target {
                continue;
            }
            let weight = match edge.provenance {
                EdgeProvenance::FileLocal
                | EdgeProvenance::QualifiedNameMatch
                | EdgeProvenance::ImportBound
                | EdgeProvenance::ImportScoped => 1.0,
                EdgeProvenance::FileScoped
                | EdgeProvenance::ArityBound
                | EdgeProvenance::ExportBound => 0.5,
                EdgeProvenance::WorkspaceUnique => continue,
            };
            let mut insert = |from: usize, to: usize| {
                let current = weights[from].entry(to).or_default();
                *current = current.max(weight);
            };
            match (edge.kind, intent) {
                (GraphEdgeKind::Calls, Intent::Callers)
                | (GraphEdgeKind::Extends | GraphEdgeKind::Implements, Intent::Implementations) => {
                    insert(target, source);
                }
                (GraphEdgeKind::Calls, Intent::Callees) => insert(source, target),
                (
                    GraphEdgeKind::Calls | GraphEdgeKind::Extends | GraphEdgeKind::Implements,
                    Intent::General,
                ) => {
                    insert(source, target);
                    insert(target, source);
                }
                _ => {}
            }
        }
        let edge_count = weights.iter().map(BTreeMap::len).sum();
        if edge_count == 0 {
            return Err(Fallback::NoEdges);
        }
        let transitions = weights
            .into_iter()
            .enumerate()
            .map(|(i, mut outgoing)| {
                outgoing.insert(i, 1.0);
                let total = outgoing.values().sum::<f64>();
                outgoing
                    .into_iter()
                    .map(|(target, weight)| (target, weight / total))
                    .collect()
            })
            .collect();
        Ok(Self {
            transitions,
            edge_count,
            budget_remaining: BUDGET,
        })
    }

    pub(super) fn propagate(
        &self,
        candidates: &[Scored],
        strategy: SeedStrategy,
    ) -> Result<Propagation, Fallback> {
        let deadline = Instant::now() + self.budget_remaining;
        let scores = candidates
            .iter()
            .map(|item| item.static_score)
            .collect::<Vec<_>>();
        let mut sorted = scores
            .iter()
            .enumerate()
            .filter_map(|(i, score)| (*score > 0.0).then_some(i))
            .collect::<Vec<_>>();
        sorted.sort_by(|&a, &b| compare(&candidates[a], &candidates[b], scores[a], scores[b]));
        let mut matches = candidates.iter().enumerate().filter_map(|(i, item)| {
            (matches!(item.symbol_match, "exact" | "qualified_exact")
                && matches!(item.hit.entity.metadata(), Some(EntityMetadata::Code(code)) if !code.is_declaration && code.symbol_type.is_some()))
                .then_some(i)
        });
        let exact = matches.next().filter(|_| matches.next().is_none());
        let (restart, exact_seed) = restart_weights(&scores, &sorted, strategy, exact)?;
        self.solve(restart, exact_seed, deadline)
    }

    fn solve(
        &self,
        restart: Vec<f64>,
        exact_seed: Option<usize>,
        deadline: Instant,
    ) -> Result<Propagation, Fallback> {
        let base = restart
            .iter()
            .map(|value| RESTART * value)
            .collect::<Vec<_>>();
        let mut probabilities = restart.clone();
        let mut next = base.clone();
        for iterations in 1..=MAX_ITERATIONS {
            if Instant::now() >= deadline {
                return Err(Fallback::BudgetExceeded);
            }
            next.copy_from_slice(&base);
            for (edges, probability) in self.transitions.iter().zip(&probabilities) {
                let mass = (1.0 - RESTART) * probability;
                for &(target, p) in edges {
                    next[target] += mass * p;
                }
            }
            let residual = next
                .iter()
                .zip(&probabilities)
                .map(|(a, b)| (a - b).abs())
                .sum();
            std::mem::swap(&mut next, &mut probabilities);
            if residual <= TOLERANCE {
                if Instant::now() >= deadline {
                    return Err(Fallback::BudgetExceeded);
                }
                return Ok(Propagation {
                    restart,
                    probabilities,
                    exact_seed,
                    iterations,
                    residual,
                });
            }
        }
        Err(Fallback::NoConvergence)
    }
}

fn restart_weights(
    scores: &[f64],
    sorted: &[usize],
    strategy: SeedStrategy,
    exact: Option<usize>,
) -> Result<(Vec<f64>, Option<usize>), Fallback> {
    if sorted.is_empty()
        || scores
            .iter()
            .any(|score| !score.is_finite() || *score < 0.0)
        || !scores.iter().sum::<f64>().is_finite()
    {
        return Err(Fallback::InvalidScores);
    }
    let exact = if strategy == SeedStrategy::Exact {
        exact
    } else {
        None
    };
    let seed_limit = if strategy == SeedStrategy::All {
        sorted.len()
    } else {
        TOP_SEEDS
    };
    let other_seeds = sorted
        .iter()
        .copied()
        .filter(|&i| Some(i) != exact)
        .take(seed_limit)
        .collect::<Vec<_>>();
    let other_total = other_seeds.iter().map(|&i| scores[i]).sum::<f64>();
    let exact_share = exact.map_or(0.0, |_| {
        if other_seeds.is_empty() {
            1.0
        } else {
            EXACT_SHARE
        }
    });
    let mut restart = vec![0.0; scores.len()];
    if let Some(exact) = exact {
        restart[exact] = exact_share;
    }
    for i in other_seeds {
        restart[i] = (1.0 - exact_share) * (scores[i] / other_total);
    }
    Ok((restart, exact))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(source: &str, target: &str, provenance: EdgeProvenance) -> FileEdge {
        FileEdge {
            kind: GraphEdgeKind::Calls,
            source: source.into(),
            target: target.into(),
            line: None,
            column: None,
            provenance,
            metadata: BTreeMap::new(),
        }
    }

    #[test]
    fn propagates_on_pool_edges_with_one_weight_per_directed_pair() {
        let graph = PoolGraph::build(
            &["A", "B", "D", "X"],
            vec![
                call("A", "B", EdgeProvenance::FileLocal),
                call("A", "B", EdgeProvenance::ArityBound),
                call("B", "D", EdgeProvenance::FileLocal),
                call("B", "outside", EdgeProvenance::FileLocal),
                call("D", "X", EdgeProvenance::WorkspaceUnique),
            ],
            Intent::Callees,
        )
        .unwrap();
        assert_eq!(graph.edge_count, 2);
        let total = 1.98;
        let restart = [0.90, 0.0, 0.52, 0.56].map(|score| score / total).to_vec();
        let output = graph.solve(restart, None, Instant::now() + BUDGET).unwrap();
        assert!((output.probabilities.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        assert!((output.probabilities[2] * total - 0.728_642).abs() < 1e-5);
        assert!(output.gains(total)[3] < 1e-12);
        assert!(matches!(
            PoolGraph::build(
                &["A", "D"],
                vec![call("A", "B", EdgeProvenance::FileLocal)],
                Intent::General
            ),
            Err(Fallback::NoEdges),
        ));
    }

    #[test]
    fn restarts_at_top_five_or_gives_the_unique_exact_definition_seventy_percent() {
        let scores = [1.0, 0.9, 0.8, 0.7, 0.6, 0.5, 0.4];
        let sorted = [0, 1, 2, 3, 4, 5, 6];
        let all = restart_weights(&scores, &sorted, SeedStrategy::All, None).unwrap();
        let top = restart_weights(&scores, &sorted, SeedStrategy::Top5, None).unwrap();
        let exact = restart_weights(&scores, &sorted, SeedStrategy::Exact, Some(6)).unwrap();
        assert_eq!(all.0.iter().filter(|&&p| p > 0.0).count(), 7);
        assert_eq!(top.0.iter().filter(|&&p| p > 0.0).count(), 5);
        assert_eq!(exact.0.iter().filter(|&&p| p > 0.0).count(), 6);
        assert_eq!(exact.1, Some(6));
        assert!((exact.0[6] - 0.7).abs() < 1e-12);
        assert!((exact.0.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        assert_eq!(
            restart_weights(&scores, &sorted, SeedStrategy::Exact, None).unwrap(),
            top
        );
    }
}
