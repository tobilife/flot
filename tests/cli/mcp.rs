//! The server over MCP: the flow run through it, and the tools the plugin's skills name.

use crate::support::{flot_bin, Project, PROVEN};
use std::process::Command;

#[test]
fn the_mcp_server_handshakes_and_runs_the_flow_over_stdio() {
    use std::io::{BufRead, Write};

    let project = Project::new(PROVEN);
    project.write("seed.txt", "one");

    let mut child = Command::new(flot_bin())
        .arg("mcp")
        .current_dir(project.path())
        .env("FLOT_SIGNING_KEY", project.key_path())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("flot mcp starts");

    let requests = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"flot_run","arguments":{}}}"#,
    ];
    {
        let stdin = child.stdin.as_mut().expect("piped stdin");
        for request in requests {
            writeln!(stdin, "{request}").unwrap();
        }
    }
    // Closing stdin ends the session and drops a call not yet answered, so
    // the replies are read first.
    let mut stdout = std::io::BufReader::new(child.stdout.take().expect("piped stdout"));
    let replies: Vec<serde_json::Value> = (0..3)
        .map(|_| {
            let mut line = String::new();
            stdout.read_line(&mut line).unwrap();
            serde_json::from_str(&line).expect("each line is JSON-RPC")
        })
        .collect();
    drop(child.stdin.take());
    let mut rest = String::new();
    std::io::Read::read_to_string(&mut stdout, &mut rest).unwrap();
    assert_eq!(rest, "", "the notification must not be answered");
    assert!(child.wait().expect("mcp server exits").success());
    assert_eq!(replies[0]["result"]["serverInfo"]["name"], "flot");
    assert_eq!(replies[1]["result"]["tools"].as_array().unwrap().len(), 13);
    assert_eq!(
        replies[2]["result"]["structuredContent"]["manifest"]["verdict"],
        "passed"
    );
    assert!(project.path().join(".flot/runs").exists());
}

/// Started where no flow is, the server lists its tools, and each tool a
/// skill of the Claude Code plugin names is one of them.
#[test]
fn the_server_starts_without_a_flow_and_lists_every_tool_the_plugin_skills_name() {
    use std::io::Write;

    let nowhere = tempfile::tempdir().unwrap();
    let mut child = Command::new(flot_bin())
        .arg("mcp")
        .current_dir(nowhere.path())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("flot mcp starts");
    writeln!(
        child.stdin.as_mut().expect("piped stdin"),
        r#"{{"jsonrpc":"2.0","id":1,"method":"tools/list"}}"#
    )
    .unwrap();
    drop(child.stdin.take());
    let output = child.wait_with_output().expect("mcp server exits");
    assert!(output.status.success());
    let reply: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let listed: Vec<&str> = reply["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();

    let skills =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("plugins/claude-code/skills");
    let mut read = 0;
    for skill in std::fs::read_dir(skills).unwrap() {
        let path = skill.unwrap().path().join("SKILL.md");
        let text = std::fs::read_to_string(&path).unwrap();
        let named: Vec<&str> = text
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .filter(|word| word.starts_with("flot_"))
            .collect();
        assert!(!named.is_empty(), "{} names no tool", path.display());
        for name in named {
            assert!(
                listed.contains(&name),
                "{} names {name}, which is not a tool",
                path.display()
            );
        }
        read += 1;
    }
    assert_eq!(read, 2, "the flow's skill and the gate's");
}
