use super::*;

#[test]
fn locate_cli_and_mcp_share_definitions_disambiguation_and_direct_type_edges()
-> Result<(), Box<dyn Error>> {
    let _permit = server_test_permit();
    let binary = PathBuf::from(env!("CARGO_BIN_EXE_zg"));
    let home = TempDir::new()?;
    let graph = TempDir::new()?;
    let plain = TempDir::new()?;
    let embedding = EmbeddingServer::start()?;
    for (workspace, enable_graph) in [(graph.path(), "--graph"), (plain.path(), "--graph=false")] {
        std::fs::write(
            workspace.join("Store.java"),
            "interface Counter {}\nclass Base {}\nclass Store extends Base implements Counter {\n    void save() {}\n}\nclass Child extends Store {}\n",
        )?;
        std::fs::write(
            workspace.join("Other.java"),
            "class Other {\n    void save() {}\n}\n",
        )?;
        let output = Command::new(&binary)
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
    drop(embedding);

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
            &["Ambiguous starting symbol", "Store.java:4", "Other.java:2"][..],
        ),
        (
            3,
            graph.path(),
            "save",
            Some("Store.java"),
            &["Definition", "Store.java:4", "Owner", "Store.java:3"],
        ),
        (
            4,
            graph.path(),
            "Store",
            None,
            &[
                "Base types",
                "Store extends Base",
                "Derived types",
                "Child extends Store",
                "Implemented interfaces",
                "Store implements Counter",
                "Clause: Store.java:3",
            ],
        ),
        (
            5,
            graph.path(),
            "Counter",
            None,
            &[
                "Implementing types",
                "Definition: Store.java:3",
                "Clause: Store.java:3",
            ],
        ),
        (
            6,
            graph.path(),
            "Base",
            None,
            &["Derived types", "Definition: Store.java:3"],
        ),
        (
            7,
            plain.path(),
            "Store",
            None,
            &[
                "Definition",
                "Store.java:3",
                "Graph relationships unavailable",
            ],
        ),
        (
            8,
            graph.path(),
            "Other",
            None,
            &["No resolved direct type relationships"],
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
        for fragment in expected {
            assert!(
                text.contains(fragment),
                "{symbol} missing {fragment}: {text}"
            );
        }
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
    bridge.close()?;
    assert_command_success(&guard.stop()?);
    Ok(())
}
