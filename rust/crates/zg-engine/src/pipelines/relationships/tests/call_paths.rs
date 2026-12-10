use super::*;
use crate::api::relationships::{CallPathOptions, CallPathResult};

fn request(f: &Fixture, name: &str, dir: Direction) -> CallPathOptions {
    CallPathOptions {
        root: f.root.clone(),
        symbol: name.into(),
        file: None,
        direction: dir,
        signal: None,
    }
}

fn edge(f: &Fixture, a: &Entity, b: &Entity, line: Option<usize>, col: Option<usize>) {
    rusqlite::Connection::open(&f.graph_path).unwrap().execute(
        "INSERT INTO edges(file_id,source,target,kind,status,line,col,provenance) VALUES(?,?,?,'calls','resolved',?,?,'file_local')",
        rusqlite::params![a.file_id().get(),a.id().as_str(),b.id().as_str(),line,col],
    ).unwrap();
}

#[tokio::test]
async fn call_paths_disambiguate_only_the_root_and_follow_entity_identity_in_both_directions() {
    let f = Fixture::new();
    let a = &f.add_symbols(
        "a[1].py",
        &[("entry", Some("T"), 1, "def entry(): other()")],
    )[0];
    f.add_symbols("a1.py", &[("entry", Some("T"), 1, "def entry(): pass")]);
    let b = &f.add_symbols("middle.py", &[("other", None, 2, "def other(): leaf()")])[0];
    f.add_symbols("duplicate.py", &[("other", None, 2, "def other(): pass")]);
    let c = &f.add_symbols("leaf.py", &[("leaf", None, 3, "def leaf(): pass")])[0];
    edge(&f, a, b, Some(1), Some(13));
    edge(&f, b, c, Some(2), Some(13));
    let mut options = request(&f, "T.entry", Direction::Out);
    assert!(
        matches!(f.engine.traverse_calls(options.clone()).await.unwrap(), CallPathResult::Ambiguous { definitions, truncated:false } if definitions.len()==2)
    );
    options.file = Some("a[1].py".into());
    let check = |result: CallPathResult, reverse: bool| {
        let CallPathResult::Found {
            direct,
            further,
            truncated,
            ..
        } = result
        else {
            panic!("expected unique start")
        };
        assert!(!truncated);
        assert_eq!((direct.len(), further.len()), (1, 1));
        let (ab, bc) = if reverse {
            (&further[0], &direct[0])
        } else {
            (&direct[0], &further[0])
        };
        assert_eq!(ab.file.to_str(), Some("a[1].py"));
        assert_eq!(bc.file.to_str(), Some("middle.py"));
        assert_eq!(ab.snippet.as_deref(), Some("def entry(): other()"));
        assert_eq!(bc.snippet.as_deref(), Some("def other(): leaf()"));
        assert_eq!(ab.callee, bc.caller);
    };
    check(
        f.engine.traverse_calls(options.clone()).await.unwrap(),
        false,
    );
    check(
        f.engine
            .traverse_calls(request(&f, "leaf", Direction::In))
            .await
            .unwrap(),
        true,
    );
    // Compare all reported source sites with the existing one-hop API.
    for (name, pattern, path, line) in [
        ("T.entry", "a[[]1].py", "a[1].py", 1),
        ("other", "middle.py", "middle.py", 2),
    ] {
        let result = f
            .engine
            .callees(RelationshipOptions {
                globs: vec![pattern.into()],
                ..f.options(name)
            })
            .await
            .unwrap();
        let single = &result.matches[0].edges[0];
        assert_eq!(
            (single.file_path.to_str(), single.line, single.column),
            (Some(path), Some(line), Some(13))
        );
    }
    // The working tree may have moved ahead of the saved index.
    fs::write(f.root.join("a[1].py"), "changed on disk").unwrap();
    check(
        f.engine.traverse_calls(options.clone()).await.unwrap(),
        false,
    );
    options.file = Some("missing.py".into());
    assert!(matches!(
        f.engine.traverse_calls(options).await.unwrap(),
        CallPathResult::Missing(_)
    ));
}

#[tokio::test]
async fn call_paths_stop_cycles_group_sites_and_round_robin_diamond_branches() {
    let f = Fixture::new();
    let nodes = f.add_symbols(
        "chain.py",
        &[
            ("a", None, 1, "a()"),
            ("b", None, 2, "b()"),
            ("c", None, 3, "c()"),
            ("d", None, 4, "d()"),
            ("e", None, 5, "e()"),
            ("outside", None, 6, "outside()"),
        ],
    );
    // Self call and three distinct branches. A fourth branch is visible but isn't extended.
    for (i, j) in [
        (0, 0),
        (0, 1),
        (0, 2),
        (0, 3),
        (0, 4),
        (1, 0),
        (1, 5),
        (2, 5),
        (3, 5),
        (4, 5),
    ] {
        edge(&f, &nodes[i], &nodes[j], Some(i + 1), Some(0));
    }
    for i in 1..=4 {
        for j in 1..=3 {
            edge(&f, &nodes[i], &nodes[j], Some(i + 1), Some(1));
        }
    }
    // Two records for the same source position contribute just one site.
    edge(&f, &nodes[0], &nodes[1], Some(1), Some(0));
    edge(&f, &nodes[0], &nodes[1], Some(1), Some(1));
    let CallPathResult::Found {
        direct,
        further,
        truncated,
        ..
    } = f
        .engine
        .traverse_calls(request(&f, "a", Direction::Out))
        .await
        .unwrap()
    else {
        panic!()
    };
    assert!(truncated);
    assert_eq!(direct.len(), 5);
    assert!(direct.iter().any(|x| x.caller == x.callee));
    assert_eq!(direct.iter().map(|x| x.additional_sites).sum::<usize>(), 1);
    assert_eq!(further.len(), 6);
    let expected: Vec<_> = direct
        .iter()
        .filter(|x| x.caller != x.callee)
        .take(3)
        .map(|x| x.callee.as_ref().unwrap().name.as_str())
        .collect();
    assert_eq!(
        further
            .iter()
            .take(3)
            .map(|x| x.caller.as_ref().unwrap().name.as_str())
            .collect::<Vec<_>>(),
        expected
    );
    assert!(
        further
            .iter()
            .all(|x| x.caller.as_ref().unwrap().name != "a")
    );
}

#[tokio::test]
async fn call_paths_prefer_locatable_sites_with_source_without_changing_the_group_order() {
    let f = Fixture::new();
    let nodes = f.add_symbols(
        "calls.py",
        &[
            ("start", None, 1, "def start(): target(); target()"),
            ("target", None, 2, "def target(): pass"),
            ("other", None, 3, "def other(): pass"),
        ],
    );
    let [start, target, other] = nodes.as_slice() else {
        panic!("expected three symbols");
    };
    edge(&f, start, target, None, None);
    edge(&f, start, other, Some(1), Some(13));
    // A stale/out-of-range position has a line number but cannot supply source.
    edge(&f, start, target, Some(9), Some(13));
    edge(&f, start, target, Some(1), Some(13));
    edge(&f, start, target, Some(1), Some(23));
    edge(&f, start, target, Some(1), Some(23));

    let CallPathResult::Found { direct, .. } = f
        .engine
        .traverse_calls(request(&f, "start", Direction::Out))
        .await
        .unwrap()
    else {
        panic!("expected a path result");
    };
    assert_eq!(direct.len(), 2);
    assert_eq!(direct[0].callee.as_ref().unwrap().name, "target");
    assert_eq!(direct[1].callee.as_ref().unwrap().name, "other");
    assert_eq!((direct[0].line, direct[0].column), (Some(1), Some(13)));
    assert_eq!(
        direct[0].snippet.as_deref(),
        Some("def start(): target(); target()")
    );
    assert_eq!(direct[0].additional_sites, 2);
}

#[tokio::test]
async fn call_paths_bound_sites_and_source_and_handle_missing_evidence() {
    let f = Fixture::new();
    let long = format!("{}target(){}", "字".repeat(210), "語".repeat(205));
    let nodes = f.add_symbols(
        "long.py",
        &[
            ("start", None, 1, &long),
            ("target", None, 2, "target()"),
            ("unknown", None, 3, "unknown()"),
        ],
    );
    for i in 0..22 {
        edge(&f, &nodes[0], &nodes[1], Some(1), Some(630 + i));
    }
    edge(&f, &nodes[1], &nodes[2], None, None);
    let CallPathResult::Found {
        direct,
        further,
        truncated,
        ..
    } = f
        .engine
        .traverse_calls(request(&f, "start", Direction::Out))
        .await
        .unwrap()
    else {
        panic!()
    };
    assert!(truncated);
    assert_eq!(direct[0].additional_sites, 19);
    let snippet = direct[0].snippet.as_ref().unwrap();
    assert!(snippet.contains("target()") && snippet.chars().count() <= 160);
    assert_eq!(further[0].line, None);
    assert_eq!(further[0].snippet, None);
    let token = CancellationToken::new();
    token.cancel();
    let mut options = request(&f, "start", Direction::Out);
    options.signal = Some(token);
    assert_eq!(
        f.engine.traverse_calls(options).await.unwrap_err().code(),
        EngineError::CANCELLED
    );
    fs::remove_file(&f.graph_path).unwrap();
    assert!(
        f.engine
            .traverse_calls(request(&f, "start", Direction::Out))
            .await
            .is_err()
    );
    assert!(!f.graph_path.exists());
}
