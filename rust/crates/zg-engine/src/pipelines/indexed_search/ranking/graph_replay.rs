//! Opt-in ranking diagnostics. All caps reuse a strategy's propagation result.

use serde::Serialize;

use super::{
    GroupSelection, Policy, Scored, SearchHit,
    graph::{DEFAULT_CAP, Fallback, PoolGraph, Propagation, SeedStrategy},
    merge_slots,
    query::QueryFeatures,
    select,
};
use crate::api::context::result::ContentRange;

const CAPS: [Option<f64>; 4] = [Some(0.025), Some(DEFAULT_CAP), Some(0.10), None];

pub(super) fn enabled() -> bool {
    std::env::var_os("ZG_TRACE_PPR").is_some_and(|value| value == "1")
}

pub(super) struct Scoring {
    pub(super) total: f64,
    maximum: f64,
}

impl Scoring {
    pub(super) fn new(scored: &[Scored]) -> Self {
        Self {
            total: scored.iter().map(|item| item.static_score).sum(),
            maximum: scored
                .iter()
                .map(|item| item.static_score)
                .fold(0.0, f64::max),
        }
    }

    pub(super) fn apply(&self, scored: &mut [Scored], gains: &[f64], cap: Option<f64>) {
        let upper = cap.map_or(f64::INFINITY, |proportion| proportion * self.maximum);
        for (item, gain) in scored.iter_mut().zip(gains) {
            item.graph_bonus = gain.min(upper);
        }
    }
}

#[derive(Serialize)]
struct Candidate<'a> {
    id: &'a str,
    path: String,
    source_range: Option<ContentRange>,
    rrf_rank: usize,
    static_score: Option<f64>,
}

fn candidate(hit: &SearchHit, static_score: Option<f64>) -> Candidate<'_> {
    Candidate {
        id: hit.entity.id().as_str(),
        path: hit
            .file
            .relative_path()
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/"),
        source_range: super::super::context::hit_source_ranges(hit)
            .ok()
            .map(|(range, _)| range),
        rrf_rank: hit.rank,
        static_score,
    }
}

#[derive(Serialize)]
struct CapRanking {
    cap: Option<f64>,
    ranked_ids: Vec<String>,
}

#[derive(Serialize)]
struct StrategyReplay {
    strategy: SeedStrategy,
    fallback: Option<Fallback>,
    propagation: Option<Propagation>,
    gains: Vec<f64>,
    rankings: Vec<CapRanking>,
}

#[derive(Serialize)]
struct Replay<'a> {
    version: u32,
    edge_count: usize,
    total: f64,
    maximum: f64,
    code: Vec<Candidate<'a>>,
    documents: Vec<Candidate<'a>>,
    baseline: Vec<String>,
    strategies: Vec<StrategyReplay>,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn capture(
    graph: &Result<PoolGraph, Fallback>,
    scoring: &Scoring,
    scored: &[Scored],
    documents: &[SearchHit],
    query: &QueryFeatures,
    code_ranks: &[usize],
    selection: GroupSelection,
    active: Option<SeedStrategy>,
) -> (serde_json::Value, Option<Vec<f64>>) {
    let rank = |pool| {
        let code = select(pool, query, code_ranks, Policy::CURRENT, selection);
        merge_slots(
            code,
            documents.to_vec(),
            (scored.len() + documents.len()).min(selection.limit),
            selection.limit,
        )
        .into_iter()
        .map(|hit| hit.entity.id().as_str().to_owned())
        .collect::<Vec<_>>()
    };
    let baseline = rank(scored.to_vec());
    let mut active_gains = None;
    let strategies = SeedStrategy::ALL
        .into_iter()
        .map(|strategy| {
            let output = graph
                .as_ref()
                .map_err(|reason| *reason)
                .and_then(|graph| graph.propagate(scored, strategy));
            let (propagation, fallback) = match output {
                Ok(propagation) => (Some(propagation), None),
                Err(fallback) => (None, Some(fallback)),
            };
            let gains = propagation
                .as_ref()
                .map_or_else(|| vec![0.0; scored.len()], |p| p.gains(scoring.total));
            let rankings = CAPS
                .into_iter()
                .map(|cap| {
                    let ranked_ids = if propagation.is_some() {
                        let mut pool = scored.to_vec();
                        scoring.apply(&mut pool, &gains, cap);
                        rank(pool)
                    } else {
                        baseline.clone()
                    };
                    CapRanking { cap, ranked_ids }
                })
                .collect();
            if active == Some(strategy) && propagation.is_some() {
                active_gains = Some(gains.clone());
            }
            StrategyReplay {
                strategy,
                fallback,
                propagation,
                gains,
                rankings,
            }
        })
        .collect();
    let result = Replay {
        version: 1,
        edge_count: graph.as_ref().map_or(0, |graph| graph.edge_count),
        total: scoring.total,
        maximum: scoring.maximum,
        code: scored
            .iter()
            .map(|item| candidate(&item.hit, Some(item.static_score)))
            .collect(),
        documents: documents.iter().map(|hit| candidate(hit, None)).collect(),
        baseline,
        strategies,
    };
    (
        serde_json::to_value(result).expect("serialize ranking replay"),
        active_gains,
    )
}
