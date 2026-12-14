use super::*;

#[test]
fn locate_cli_and_mcp_share_definitions_disambiguation_and_direct_type_edges()
-> Result<(), Box<dyn Error>> {
    let _permit = server_test_permit();
    let binary = PathBuf::from(env!("CARGO_BIN_EXE_zg"));
    let home = TempDir::new()?;
    let graph = TempDir::new()?;
    let plain = TempDir::new()?;
    for root in [graph.path(), plain.path()] {
        std::fs::write(
            root.join("compute.py"),
            "def compute(x: int = 1) -> int:\n    delta = 7\n    return x + delta\n",
        )?;
    }
    index_examples(&binary, &home, &graph, &plain)?;
    // Source display must use the indexed snapshot, even if the file has changed.
    std::fs::write(
        graph.path().join("compute.py"),
        "def compute(): return 999\n",
    )?;

    let (mut guard, _) = start_server(&binary, &home, "full", None, |_| {})?;
    let mut bridge =
        StdioBridge::spawn_with_toolset(&binary, home.path(), &guard.listen, Some("full"))?;
    bridge.request(&json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {"protocolVersion": "2025-03-26", "capabilities": {},
            "clientInfo": {"name": "locate-test", "version": "1"}}
    }))?;
    bridge.notify(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;

    for (id, root, symbol, file, expected) in [
        (
            2,
            graph.path(),
            "save",
            None,
            concat!(
                "Ambiguous starting symbol. Retry with a qualified name or exact file, or read a listed location.\n",
                "Definition: Other::save — Other.java:2-3\n",
                "Definition: Store::save — Store.java:4\n",
            ),
        ),
        (
            3,
            graph.path(),
            "save",
            Some("Store.java"),
            "Definition: Store::save — Store.java:4\nOwner: Store — Store.java:3\nSignature: void save()\n",
        ),
        (
            4,
            graph.path(),
            "Store",
            None,
            concat!(
                "Definition: Store — Store.java:3-5\n\n",
                "Base types:\n  Base — Store.java:2 (Clause: Store.java:3)\n",
                "Derived types:\n  Child — Store.java:6\n",
                "Implemented interfaces:\n  Counter — Store.java:1 (Clause: Store.java:3)\n",
            ),
        ),
        (
            5,
            graph.path(),
            "Counter",
            None,
            "Definition: Counter — Store.java:1\n\nImplementing types:\n  Store — Store.java:3\n",
        ),
        (
            6,
            graph.path(),
            "Base",
            None,
            "Definition: Base — Store.java:2\n\nDerived types:\n  Store — Store.java:3\n",
        ),
        (
            7,
            plain.path(),
            "Store",
            None,
            "Definition: Store — Store.java:3-5\nGraph relationships unavailable for this index.\n",
        ),
        (
            8,
            graph.path(),
            "Other",
            None,
            "Definition: Other — Other.java:1-4\nNo resolved direct type relationships in the index.\n",
        ),
        (
            9,
            graph.path(),
            "item_count",
            None,
            "Definition: item_count — count.c:1\nDeclaration: item_count — count.h:1\nSignature: int item_count(void)\n",
        ),
    ] {
        let mut arguments = json!({"root": root, "symbol": symbol});
        if let Some(file) = file {
            arguments["file"] = json!(file);
        }
        let mcp = bridge.request(&json!({
            "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": {"name": "zvec_grep_locate", "arguments": arguments}
        }))?;
        let text = mcp["result"]["content"][0]["text"]
            .as_str()
            .ok_or("locate text")?;
        assert_ne!(mcp["result"]["isError"], true, "{mcp:#}");
        assert_eq!(text, expected, "MCP: {symbol}");
        for mode in ["direct", "server"] {
            let mut command = Command::new(&binary);
            command
                .args(["--locate", symbol])
                .arg(root)
                .args(["--mode", mode, "--home"])
                .arg(home.path());
            if let Some(file) = file {
                command.args(["--file", file]);
            }
            let output = command.output()?;
            assert_command_success(&output);
            assert_eq!(String::from_utf8(output.stdout)?, text, "{mode}: {symbol}");
        }
    }
    check_batch(
        &mut bridge,
        &binary,
        home.path(),
        graph.path(),
        plain.path(),
    )?;
    bridge.close()?;
    assert_command_success(&guard.stop()?);
    Ok(())
}

fn check_batch(
    bridge: &mut StdioBridge,
    binary: &Path,
    home: &Path,
    graph: &Path,
    plain: &Path,
) -> Result<(), Box<dyn Error>> {
    let names = ["compute", "save", "missing_example", "Other.save"];
    for (id, root, preview) in [
        (10, graph, None),
        (11, graph, Some("full")),
        (12, plain, Some("short")),
        (13, plain, Some("full")),
    ] {
        let mut arguments = json!({"root": root, "symbols": names});
        if let Some(value) = preview {
            arguments["preview"] = json!(value);
        }
        let reply = bridge.request(&json!({
            "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": {"name": "zvec_grep_locate", "arguments": arguments}
        }))?;
        let text = reply["result"]["content"][0]["text"]
            .as_str()
            .ok_or("batch text")?;
        assert_ne!(reply["result"]["isError"], true, "{reply:#}");
        let blocks: Vec<_> = text.split("\n\nSymbol: ").collect();
        assert_eq!(blocks.len(), 4, "{text}");
        assert!(
            blocks[0].starts_with("Symbol: compute\nDefinition: compute — compute.py:1-3\n"),
            "{text}"
        );
        assert!(
            blocks[1].starts_with("save\nAmbiguous starting symbol."),
            "{text}"
        );
        assert!(
            blocks[2].starts_with("missing_example\nNo matching indexed symbol."),
            "{text}"
        );
        assert!(
            blocks[3].starts_with("Other.save\nDefinition: Other::save"),
            "{text}"
        );
        assert!(!text.contains("999"));
        if preview == Some("full") {
            assert_eq!(text.matches("Source:\n").count(), 2, "{text}");
            assert!(
                blocks[0].ends_with(
                    "Source:\ndef compute(x: int = 1) -> int:\n    delta = 7\n    return x + delta"
                ),
                "{text}"
            );
            assert!(
                blocks[3].ends_with("Source:\nvoid save() {\n    }\n"),
                "{text}"
            );
            assert!(!text.contains("Signature:"));
        } else {
            assert_eq!(text.matches("Signature:").count(), 2, "{text}");
            assert!(
                blocks[0].ends_with("Signature: def compute(x: int = 1) -> int:"),
                "{text}"
            );
            assert!(!text.contains("delta") && !text.contains("Source:"));
        }
        for mode in ["direct", "server"] {
            let mut cmd = Command::new(binary);
            cmd.args(["--locate", names[0]])
                .arg(root)
                .args(["--mode", mode, "--home"])
                .arg(home);
            for symbol in &names[1..] {
                cmd.args(["--symbol", symbol]);
            }
            if let Some(value) = preview {
                cmd.args(["--preview", value]);
            }
            let output = cmd.output()?;
            assert_command_success(&output);
            assert_eq!(
                String::from_utf8(output.stdout)?,
                text,
                "{mode}: {preview:?}"
            );
        }
    }
    for (id, mut args) in [
        json!({}),
        json!({"symbols":[]}),
        json!({"symbol":"compute","symbols":["save"]}),
        json!({"symbols":["compute"," "]}),
        json!({"symbols":vec!["save";33]}),
        json!({"symbol":"compute","preview":"detail"}),
    ]
    .into_iter()
    .enumerate()
    {
        args["root"] = json!(graph);
        let reply = bridge.request(&json!({
            "jsonrpc":"2.0","id":id + 20,"method":"tools/call",
            "params":{"name":"zvec_grep_locate","arguments":args}
        }))?;
        assert!(
            reply.get("error").is_some() || reply["result"]["isError"] == true,
            "{reply:#}"
        );
    }
    Ok(())
}

fn index_examples(
    binary: &Path,
    home: &TempDir,
    graph: &TempDir,
    plain: &TempDir,
) -> Result<(), Box<dyn Error>> {
    std::fs::write(
        graph.path().join("count.c"),
        "int item_count(void) { return 1; }\n",
    )?;
    std::fs::write(graph.path().join("count.h"), "int item_count(void);\n")?;
    let embedding = EmbeddingServer::start()?;
    for (workspace, enable_graph) in [(graph.path(), "--graph"), (plain.path(), "--graph=false")] {
        std::fs::write(
            workspace.join("Store.java"),
            "interface Counter {}\nclass Base {}\nclass Store extends Base implements Counter {\n    void save() {}\n}\nclass Child extends Store {}\n",
        )?;
        std::fs::write(
            workspace.join("Other.java"),
            "class Other {\n    void save() {\n    }\n}\n",
        )?;
        let output = Command::new(binary)
            .current_dir(workspace)
            .env("ZVEC_GREP_HOME", home.path())
            .env(
                "ZVEC_GREP_WORKSPACE_REGISTRY",
                home.path().join("workspaces.json"),
            )
            .env("ZVEC_GREP_API_KEY", "local-test-key")
            .args([
                "--index",
                enable_graph,
                "--mode",
                "direct",
                "--allow-remote",
                "--embedding",
                "qwen/text-embedding-v4",
                "--endpoint",
            ])
            .arg(format!("http://{}/embeddings", embedding.address))
            .output()?;
        assert_command_success(&output);
    }
    Ok(())
}

#[test]
fn explore_symbol_overview_selects_innermost_definitions_and_rejects_ambiguous_lines()
-> Result<(), Box<dyn Error>> {
    let _permit = server_test_permit();
    let binary = PathBuf::from(env!("CARGO_BIN_EXE_zg"));
    let home = TempDir::new()?;
    let graph = TempDir::new()?;
    let plain = TempDir::new()?;
    std::fs::write(
        graph.path().join("Two.java"),
        "class Two { void first() {} void second() {} }\n",
    )?;
    std::fs::write(
        graph.path().join("probe.h"),
        "int bridge(int x);\nint missing(int x);\nint duplicate(int x);\nint wrong(int x);\n",
    )?;
    std::fs::write(
        graph.path().join("one.c"),
        "int leaf(int v) { return v; }\nint bridge(int y) { return leaf(y); }\nint duplicate(int v) { return v; }\nint wrong(char *s) { return 0; }\n",
    )?;
    std::fs::write(
        graph.path().join("two.c"),
        "int duplicate(int z) { return z; }\n",
    )?;
    std::fs::write(
        graph.path().join("legacy.py"),
        "class Wrapper:\n    def old(self, i):\n        return self.helper(i)\nclass Peer:\n    def helper(self, i):\n        return i\nclass Wrong:\n    def helper(self, i, j):\n        return i + j\n",
    )?;
    index_examples(&binary, &home, &graph, &plain)?;
    let (mut guard, _) = start_server(&binary, &home, "agent-explore", None, |_| {})?;
    let mut bridge = StdioBridge::spawn_with_toolset(
        &binary,
        home.path(),
        &guard.listen,
        Some("agent-explore"),
    )?;
    bridge.request(&json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {"protocolVersion": "2025-03-26", "capabilities": {},
            "clientInfo": {"name": "explore-test", "version": "2"}}
    }))?;
    bridge.notify(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
    let mut id = 1;
    let mut explore =
        |root: &Path, symbol: &str, relation: Option<&str>| -> Result<String, Box<dyn Error>> {
            id += 1;
            let mut arguments = json!({"root":root, "symbol":symbol});
            if let Some(r) = relation {
                arguments["relation"] = json!(r);
            }
            let response = bridge.request(&json!({
                "jsonrpc":"2.0", "id":id, "method":"tools/call",
                "params":{"name":"zvec_grep_explore_symbol","arguments":arguments}
            }))?;
            assert_ne!(response["result"]["isError"], true, "{response}");
            Ok(response["result"]["content"][0]["text"]
                .as_str()
                .ok_or("missing explore text")?
                .to_owned())
        };
    let root = graph.path();
    let class = explore(root, "Store", None)?;
    assert_eq!(class, explore(root, "Store.java:3", Some("overview"))?);
    for expected in [
        "extends Base",
        "implements Counter",
        "extended by Child",
        "contains Store::save",
    ] {
        assert!(class.contains(expected), "{class}");
    }
    let method = explore(root, "Other.java:3", None)?;
    assert_eq!(method, explore(root, "Other.save", None)?);
    assert!(method.contains("owner Other"), "{method}");
    assert!(explore(root, "save", None)?.contains("Ambiguous"));
    let ambiguous = explore(root, "Two.java:1", None)?;
    assert!(
        ambiguous.contains("Ambiguous")
            && ambiguous.contains("Two::first")
            && ambiguous.contains("Two::second")
            && !ambiguous.contains("  Two ("),
        "{ambiguous}"
    );
    assert!(explore(root, "Store.java:1000", None)?.contains("No indexed symbol"));
    let without_graph = explore(plain.path(), "Store.java:4", None)?;
    assert!(
        without_graph.contains("disabled") && without_graph.contains("void save()"),
        "{without_graph}"
    );
    let via_header = explore(root, "probe.h:1", Some("callees"))?;
    for expected in [
        "Declaration: bridge (probe.h:1)",
        "Implementation: bridge (one.c:2)",
        "return leaf(y)",
    ] {
        assert!(via_header.contains(expected), "{via_header}");
    }
    for symbol in ["probe.h:2", "probe.h:4"] {
        let result = explore(root, symbol, None)?;
        assert!(
            result.contains("No unique compatible implementation")
                && !result.contains("Implementation:"),
            "{result}"
        );
    }
    let dup = explore(root, "probe.h:3", None)?;
    assert!(
        dup.contains("one.c:3") && dup.contains("two.c:1") && dup.contains("No jump made"),
        "{dup}"
    );
    for mode in [None, Some("callees")] {
        let result = explore(root, "Wrapper.old", mode)?;
        assert!(
            result.contains("Unresolved calls")
                && result.contains("return self.helper(i)")
                && result.contains("Possible definition: Peer::helper")
                && !result.contains("Wrong::helper")
                && !result.contains("→"),
            "{result}"
        );
    }
    bridge.close()?;
    assert_command_success(&guard.stop()?);
    Ok(())
}

#[test]
fn locate_v4_server_supports_locations_batches_and_graph_fallback() -> Result<(), Box<dyn Error>> {
    let _permit = server_test_permit();
    let binary = PathBuf::from(env!("CARGO_BIN_EXE_zg"));
    let home = TempDir::new()?;
    let graph = TempDir::new()?;
    let plain = TempDir::new()?;
    std::fs::write(
        graph.path().join("probe.h"),
        "int wrong(int x);\nint missing(int x);\n",
    )?;
    std::fs::write(
        graph.path().join("one.c"),
        "int wrong(char *s) { return 42; }\n",
    )?;
    std::fs::write(
        graph.path().join("getter.hpp"),
        "struct Getter {\n    int get() const noexcept(true);\n    int get() noexcept(true);\n};\n",
    )?;
    std::fs::write(
        graph.path().join("getter.cpp"),
        "#include \"getter.hpp\"\nint Getter::get() noexcept(true) { return 99; }\n",
    )?;
    for root in [&graph, &plain] {
        std::fs::write(
            root.path().join("chain.py"),
            "def leaf():\n    return 7\ndef middle():\n    return leaf()\ndef outer():\n    return middle()\ndef common():\n    leaf()\n    middle()\n    leaf()\n",
        )?;
    }
    index_examples(&binary, &home, &graph, &plain)?;
    std::fs::write(graph.path().join("chain.py"), "def leaf(): return 999\n")?;
    let (guard, _) = start_server(&binary, &home, "agent-locate", None, |_| {})?;
    let mut bridge =
        StdioBridge::spawn_with_toolset(&binary, home.path(), &guard.listen, Some("agent-locate"))?;
    bridge.request(&json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"locate-test","version":"4"}}}))?;
    bridge.notify(&json!({"jsonrpc":"2.0","method":"notifications/initialized"}))?;
    let mut id = 1;
    let mut call = |root: &TempDir,
                    mut args: serde_json::Value|
     -> Result<String, Box<dyn Error>> {
        id += 1;
        args["root"] = json!(root.path());
        let reply=bridge.request(&json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":"zvec_grep_locate","arguments":args}}))?;
        assert_ne!(reply["result"]["isError"], true, "{reply}");
        Ok(reply["result"]["content"][0]["text"]
            .as_str()
            .ok_or("missing text")?
            .to_owned())
    };
    let text = call(&graph, json!({"symbols":["leaf","middle","chain.py:2"]}))?;
    for needle in [
        "return 7",
        "[2] → [1]",
        "Shared caller: common",
        "8  leaf()",
        "10  leaf()",
        "Same indexed target as [1]",
    ] {
        assert!(text.contains(needle), "{needle}: {text}");
    }
    assert!(!text.contains("999"));
    let c = call(&graph, json!({"symbol":"leaf","relation":"callers"}))?;
    assert!(c.contains("Second hop") && c.contains("outer"), "{c}");
    let ambiguous = call(&graph, json!({"symbol":"save"}))?;
    assert!(
        ambiguous.contains("Ambiguous")
            && ambiguous.contains("Store::save")
            && ambiguous.contains("Other::save")
    );
    let scoped = call(
        &graph,
        json!({"symbols":["save","Store"],"file":"Store.java"}),
    )?;
    assert!(scoped.contains("Store::save") && !scoped.contains("Other::save"));
    let class = call(&graph, json!({"symbol":"Store"}))?;
    for expected in [
        "extends Base",
        "implements Counter",
        "extended by Child",
        "contains Store::save",
    ] {
        assert!(class.contains(expected), "{class}");
    }
    // The class signature remains visible. Only full includes the method body.
    assert!(!class.contains("void save() {}"), "{class}");
    assert!(call(&graph, json!({"symbol":"Store","preview":"full"}))?.contains("void save() {}"));
    let disabled = call(&plain, json!({"symbol":"chain.py:2","relation":"callers"}))?;
    assert!(
        disabled.contains("Graph unavailable") && disabled.contains("return 7"),
        "{disabled}"
    );
    let simple = call(&plain, json!({"symbol":"leaf","preview":"short"}))?;
    assert!(
        simple.contains("Signature:") && !simple.contains("return 7"),
        "{simple}"
    );
    let decl = call(&graph, json!({"symbol":"item_count","file":"count.h"}))?;
    assert!(
        decl.contains("count.c") && decl.contains("count.h") && decl.contains("return 1"),
        "{decl}"
    );
    let paired = call(&graph, json!({"symbol":"item_count"}))?;
    assert!(
        paired.contains("count.h") && paired.contains("return 1"),
        "{paired}"
    );
    let wrong = call(&graph, json!({"symbol":"wrong"}))?;
    assert!(
        wrong.contains("Ambiguous")
            && wrong.contains("one.c")
            && wrong.contains("probe.h")
            && !wrong.contains("return 42"),
        "{wrong}"
    );
    for name in ["probe.h:1", "getter.hpp:2"] {
        let unpaired = call(&graph, json!({"symbol":name}))?;
        assert!(
            unpaired.contains("no unique implementation") && !unpaired.contains("return "),
            "{unpaired}"
        );
    }
    let getter = call(&graph, json!({"symbol":"getter.hpp:3"}))?;
    assert!(getter.contains("return 99"), "{getter}");
    let short = call(&graph, json!({"symbol":"missing","preview":"short"}))?;
    assert!(
        short.contains("Signature: int missing(int x)")
            && short.matches("int missing").count() == 1,
        "{short}"
    );
    let positions = call(
        &graph,
        json!({"symbols":["chain.py:7","chain.py:9","leaf","chain.py:1","chain.py:5"]}),
    )?;
    for needle in [
        "[1] Definition: common",
        "[2] chain.py:9  Same indexed target as [1]",
        "[3] Definition: leaf",
        "[4] chain.py:1  Same indexed target as [3]",
        "[5] Definition: outer",
    ] {
        assert!(positions.contains(needle), "{positions}");
    }
    for mut args in [
        json!({"symbol":r#"["leaf","middle"]"#}),
        json!({"symbols":r#"["leaf","middle"]"#}),
        json!({"symbol":["leaf","middle"]}),
    ] {
        id += 1;
        args["root"] = json!(graph.path());
        let reply = bridge.request(&json!({
            "jsonrpc":"2.0","id":id,"method":"tools/call",
            "params":{"name":"zvec_grep_locate","arguments":args}
        }))?;
        assert_eq!(reply["error"]["code"], -32602, "{reply}");
        assert!(
            reply["error"]["message"]
                .as_str()
                .unwrap()
                .contains("symbols"),
            "{reply}"
        );
    }
    Ok(())
}
