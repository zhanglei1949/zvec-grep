use super::*;
use crate::api::relationships::{ExploreRelation, ExploreResult, GraphEdgeKind, LocateOptions};

#[tokio::test]
async fn explore_symbol_uses_exact_root_and_direct_typed_edges() {
    let f = Fixture::new();
    let symbols = f.add_symbols(
        "store[1].py",
        &[
            ("Store", None, 1, "class Store:"),
            ("save", Some("Store"), 2, "  def save(): pass"),
            ("nested", Some("Store::save"), 3, "    def nested(): pass"),
            ("Child", None, 4, "class Child(Store): pass"),
        ],
    );
    let types = f.add_symbols(
        "base.py",
        &[
            ("Base", None, 1, "class Base: pass"),
            ("Counter", None, 2, "class Counter: pass"),
        ],
    );
    f.add_symbols("store1.py", &[("Store", None, 1, "class Store: pass")]);
    let db = rusqlite::Connection::open(&f.graph_path).unwrap();
    for (a, b, kind) in [
        (&symbols[0], &symbols[1], "contains"),
        (&symbols[1], &symbols[2], "contains"),
        (&symbols[3], &symbols[0], "extends"),
        (&symbols[0], &types[0], "extends"),
        (&symbols[0], &types[1], "implements"),
        (&symbols[0], &symbols[3], "calls"),
    ] {
        db.execute(
            "INSERT INTO edges(file_id,source,target,kind,status,provenance) VALUES(?,?,?,?,'resolved','file_local')",
            rusqlite::params![a.file_id().get(), a.id().as_str(), b.id().as_str(), kind],
        ).unwrap();
    }
    drop(db);

    let mut options = LocateOptions {
        root: f.root.clone(),
        symbol: "Store".into(),
        file: None,
        ..Default::default()
    };
    assert!(matches!(
        f.engine.explore_symbol(options.clone(), ExploreRelation::Members).await.unwrap(),
        ExploreResult::Ambiguous { locations, truncated: false } if locations.len() == 2
    ));

    options.file = Some("store[1].py".into());
    for (relation, expected) in [
        (
            ExploreRelation::Members,
            vec![(
                GraphEdgeKind::Contains,
                Direction::Out,
                "Store::save",
                "store[1].py",
            )],
        ),
        (
            ExploreRelation::Supertypes,
            vec![
                (GraphEdgeKind::Extends, Direction::Out, "Base", "base.py"),
                (
                    GraphEdgeKind::Implements,
                    Direction::Out,
                    "Counter",
                    "base.py",
                ),
            ],
        ),
        (
            ExploreRelation::Subtypes,
            vec![(
                GraphEdgeKind::Extends,
                Direction::In,
                "Child",
                "store[1].py",
            )],
        ),
    ] {
        let ExploreResult::Found(matched, _) = f
            .engine
            .explore_symbol(options.clone(), relation)
            .await
            .unwrap()
        else {
            panic!("expected a unique resolved symbol");
        };
        assert!(!matched.truncated);
        assert_eq!(
            matched.symbol.file_path,
            std::path::Path::new("store[1].py")
        );
        let edges: Vec<_> = matched
            .edges
            .iter()
            .map(|edge| {
                let symbol = edge.symbol.as_ref().unwrap();
                (
                    edge.kind,
                    edge.direction,
                    symbol.name.as_str(),
                    symbol.file_path.to_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(edges.len(), expected.len(), "{relation:?}");
        for expected in expected {
            assert!(edges.contains(&expected), "{edges:?}");
        }
    }
    let token = CancellationToken::new();
    token.cancel();
    options.signal = Some(token);
    assert_eq!(
        f.engine
            .explore_symbol(options, ExploreRelation::Members)
            .await
            .unwrap_err()
            .code(),
        EngineError::CANCELLED
    );
}

fn start(f: &Fixture, symbol: &str) -> LocateOptions {
    LocateOptions {
        root: f.root.clone(),
        symbol: symbol.into(),
        file: None,
        ..Default::default()
    }
}

#[tokio::test]
async fn overview_and_focused_calls_keep_the_exact_enclosing_entity() {
    use crate::api::relationships::CallPathResult;
    let f = Fixture::new();
    let local = f.add_symbols(
        "a[1].py",
        &[
            ("same", Some("C"), 2, "def same(): pass"),
            ("same", Some("C"), 5, "def same(): next()"),
        ],
    );
    f.add_symbols("a1.py", &[("wrong", None, 5, "def wrong(): pass")]);
    let peers = f.add_symbols(
        "b.py",
        &[
            ("caller", None, 1, "def caller(): same()"),
            ("next", None, 2, "def next(): last()"),
            ("last", None, 3, "def last(): pass"),
        ],
    );
    for (from, to) in [
        (&peers[0], &local[1]),
        (&local[1], &peers[1]),
        (&peers[1], &peers[2]),
    ] {
        insert_call(
            &f,
            from.file_id().get(),
            from.id().as_str(),
            to.id().as_str(),
        );
    }
    let explore = |symbol, relation| f.engine.explore_symbol(start(&f, symbol), relation);
    assert!(
        matches!(explore("C::same", ExploreRelation::Overview).await.unwrap(),
        ExploreResult::Ambiguous { locations, .. } if locations.len() == 2)
    );
    let ExploreResult::Found(group, _) = explore("a[1].py:5", ExploreRelation::Overview)
        .await
        .unwrap()
    else {
        panic!("expected the second method")
    };
    assert_eq!(group.symbol.start_line, 5);
    assert_eq!(group.symbol.name, "C::same");
    assert_eq!(group.edges.len(), 2);
    assert!(!group.truncated);
    assert_eq!(group.edges[0].direction, Direction::In);
    assert_eq!(group.edges[0].symbol.as_ref().unwrap().name, "caller");
    assert_eq!(group.edges[1].direction, Direction::Out);
    assert_eq!(group.edges[1].symbol.as_ref().unwrap().name, "next");
    assert!(
        matches!(explore("a[1].py:2", ExploreRelation::Overview).await.unwrap(),
        ExploreResult::Found(group, _) if group.edges.is_empty())
    );
    assert!(matches!(
        explore("a[1].py:3", ExploreRelation::Overview)
            .await
            .unwrap(),
        ExploreResult::NoEnclosingSymbol
    ));
    assert!(
        matches!(explore("a[1].py:5", ExploreRelation::Callees).await.unwrap(),
        ExploreResult::Calls(CallPathResult::Found { root, direct, further, .. }, _)
        if root.start_line == 5 && direct.len() == 1 && further.len() == 1
        && further[0].callee.as_ref().unwrap().name == "last")
    );
    assert!(
        matches!(explore("b.py:3", ExploreRelation::Callers).await.unwrap(),
        ExploreResult::Calls(CallPathResult::Found { further, .. }, _)
        if further[0].caller.as_ref().unwrap().start_line == 5)
    );
}

#[tokio::test]
async fn overview_budgets_directions_separately_and_groups_repeated_calls() {
    let f = Fixture::new();
    let a = f.add_symbols(
        "group.py",
        &[
            ("entry", None, 1, "def entry(): pass"),
            ("leaf", None, 2, "def leaf(): pass"),
            ("a", None, 3, "def a(): pass"),
            ("b", None, 4, "def b(): pass"),
            ("c", None, 5, "def c(): pass"),
            ("d", None, 6, "def d(): pass"),
            ("e", None, 7, "def e(): pass"),
            ("f", None, 8, "def f(): pass"),
        ],
    );
    for caller in &a[2..] {
        insert_call(
            &f,
            caller.file_id().get(),
            caller.id().as_str(),
            a[0].id().as_str(),
        );
    }
    insert_call(
        &f,
        a[0].file_id().get(),
        a[0].id().as_str(),
        a[1].id().as_str(),
    );
    let ExploreResult::Found(group, _) = f
        .engine
        .explore_symbol(start(&f, "::entry"), ExploreRelation::Overview)
        .await
        .unwrap()
    else {
        panic!("missing overview")
    };
    assert!(group.truncated);
    assert_eq!(
        group
            .edges
            .iter()
            .filter(|edge| edge.direction == Direction::In)
            .count(),
        5
    );
    assert_eq!(
        group.edges.last().unwrap().symbol.as_ref().unwrap().name,
        "leaf"
    );
    // The fixture has 25 calls to the same first target. Show one row and flag the scan cap.
    let ExploreResult::Found(group, _) = f
        .engine
        .explore_symbol(start(&f, "invoke"), ExploreRelation::Overview)
        .await
        .unwrap()
    else {
        panic!("missing repeated sites")
    };
    assert!(group.truncated);
    assert_eq!(group.edges.len(), 1);
}

#[tokio::test]
async fn pending_calls_are_bounded_unverified_root_only_evidence() {
    use crate::api::relationships::CallPathResult;
    let f = Fixture::new();
    let source = "assert(v); self.a(); self.a(); self.b(); self.c(); self.d();";
    let entry = &f.add_symbols("entry.py", &[("wrapper", Some("C"), 1, source)])[0];
    let defs = f.add_symbols(
        "peer.py",
        &[
            ("a", Some("C"), 1, "def a(): pass"),
            ("a", Some("Other"), 2, "def a(): pass"),
            ("a", Some("Third"), 3, "def a(): pass"),
            ("b", Some("C"), 4, "def b(): pass"),
            ("b", Some("Other"), 5, "def b(): pass"),
            ("leaf", None, 6, "def leaf(): pass"),
        ],
    );
    insert_call(
        &f,
        defs[0].file_id().get(),
        defs[0].id().as_str(),
        defs[5].id().as_str(),
    );
    let db = rusqlite::Connection::open(&f.graph_path).unwrap();
    for (col, raw) in source.match_indices('(').map(|(i, _)| {
        let raw = source[..i].split_whitespace().next_back().unwrap();
        (i - raw.len(), raw)
    }) {
        let (receiver, name) = raw
            .split_once('.')
            .map_or((None, raw), |(r, n)| (Some(r), n));
        let candidates =
            (name == "b").then(|| serde_json::json!([defs[4].id().as_str()]).to_string());
        db.execute(
            "INSERT INTO edges(file_id,source,kind,status,reference_name,receiver_name,line,col,candidates) VALUES(?,?,'calls','pending',?,?,1,?,?)",
            rusqlite::params![entry.file_id().get(),entry.id().as_str(),name,receiver,col,candidates],
        ).unwrap();
    }
    drop(db);
    let opts = start(&f, "C.wrapper");
    let ExploreResult::Calls(
        CallPathResult::Found {
            direct, further, ..
        },
        ctx,
    ) = f
        .engine
        .explore_symbol(opts.clone(), ExploreRelation::Callees)
        .await
        .unwrap()
    else {
        panic!("expected a unique wrapper")
    };
    assert!(direct.is_empty() && further.is_empty());
    assert!(ctx.truncated);
    assert_eq!(ctx.pending.len(), 3);
    assert_eq!(ctx.pending[0].candidates.len(), 2);
    assert_eq!(ctx.pending[0].candidates[0].name, "C::a");
    assert_eq!(ctx.pending[1].candidates.len(), 1);
    assert_eq!(ctx.pending[1].candidates[0].name, "Other::b");
    assert!(ctx.pending[2].candidates.is_empty());
    assert!(
        matches!(f.engine.explore_symbol(opts.clone(),ExploreRelation::Callers).await.unwrap(),
        ExploreResult::Calls(_, ctx) if ctx.pending.is_empty())
    );
    assert!(
        matches!(f.engine.explore_symbol(opts,ExploreRelation::Members).await.unwrap(),
        ExploreResult::Found(_, ctx) if ctx.pending.is_empty())
    );
}

#[tokio::test]
async fn explore_batch_keeps_partial_results_and_validates_request_limits() {
    let f = Fixture::new();
    let mut opts = start(&f, "run");
    opts.additional_symbols = vec!["invoke".into(), "not_a_real_symbol".into()];
    let ExploreResult::Batch(items) = f
        .engine
        .explore_symbol(opts.clone(), ExploreRelation::Overview)
        .await
        .unwrap()
    else {
        panic!("expected batch")
    };
    assert!(matches!(items[0].1, ExploreResult::Ambiguous { .. }));
    assert!(
        matches!(&items[1].1, ExploreResult::Found(_,ctx) if ctx.source.as_deref()==Some("fn invoke() { run(); }"))
    );
    assert!(matches!(items[2].1, ExploreResult::Missing(_)));
    opts.file = Some("a.rs".into());
    assert!(
        f.engine
            .explore_symbol(opts.clone(), ExploreRelation::Overview)
            .await
            .is_err()
    );
    opts.file = None;
    opts.additional_symbols.push("invoke".into());
    assert!(
        f.engine
            .explore_symbol(opts.clone(), ExploreRelation::Overview)
            .await
            .is_err()
    );
    opts.additional_symbols.pop();
    let signal = CancellationToken::new();
    signal.cancel();
    opts.signal = Some(signal);
    assert_eq!(
        f.engine
            .explore_symbol(opts, ExploreRelation::Overview)
            .await
            .unwrap_err()
            .code(),
        EngineError::CANCELLED
    );
}
