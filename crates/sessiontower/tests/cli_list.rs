mod common;

use common::{TestHome, fixtures};
use serde_json::{Value, json};
use std::{fs, path::Path};

fn sessions(out: &[u8]) -> Vec<Value> {
    let response: Value = serde_json::from_slice(out).unwrap();
    assert_eq!(response["version"], 1);
    response["sessions"].as_array().unwrap().clone()
}

fn claude_row(store: &Path, folder: &str, id: &str, cwd: &Path, prompt: &str) {
    let folder = store.join("projects").join(folder);
    fs::create_dir_all(&folder).unwrap();
    let row = json!({
        "type": "user", "cwd": cwd, "timestamp": "2026-12-08T01:02:03Z",
        "message": {"content": prompt}
    });
    fs::write(folder.join(format!("{id}.jsonl")), format!("{row}\n")).unwrap();
}

#[test]
fn list_contract_filters_and_masks() {
    let home = TestHome::new();
    let output = home
        .command()
        .env("CLAUDE_CONFIG_DIR", fixtures().join("secrets/claude"))
        .env("CODEX_HOME", fixtures().join("codex/v1"))
        .args(["list", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let rows = sessions(&output);
    assert!(rows.iter().any(|r| r["agent"] == "codex"));
    assert!(
        rows.iter()
            .any(|r| r["title"].as_str().unwrap().contains("[secret masked]"))
    );
    for key in [
        "agent",
        "id",
        "title",
        "cwd",
        "first_at",
        "last_at",
        "user_turns",
        "transcript",
        "warnings",
        "diverged",
    ] {
        assert!(rows[0].get(key).is_some(), "missing {key}");
    }
    assert!(rows[0].get("user_texts").is_none());
    assert!(rows[0].get("via_message").is_none());
    let store = home.temp.path().join("claude");
    claude_row(&store, "slot", "test-id", home.temp.path(), "A title");
    claude_row(&store, "slot", "away-id", Path::new("/away"), "Away");
    let output = home
        .command()
        .args(["list", "--agent", "claude", "--limit", "1", "--cwd"])
        .arg(home.temp.path())
        .arg("--json")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(sessions(&output)[0]["id"], "test-id");
}

#[test]
fn search_contract_includes_masked_matching_line_and_errors_in_json() {
    let home = TestHome::new();
    let row = json!({"type":"custom-title","customTitle":"Notes"});
    let folder = home.temp.path().join("claude/projects/slot");
    claude_row(
        &home.temp.path().join("claude"),
        "slot",
        "test-id",
        home.temp.path(),
        r#"Look for xylophone with token=MockPass12345 and password="two \"quoted\" words""#,
    );
    use std::io::Write;
    writeln!(
        fs::OpenOptions::new()
            .append(true)
            .open(folder.join("test-id.jsonl"))
            .unwrap(),
        "{row}"
    )
    .unwrap();
    home.config("[relay]\nextra_secret_patterns = ['MockPass[0-9]+']\n");
    let out = home
        .command()
        .args(["search", "xylophone", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let rows = sessions(&out);
    assert_eq!(
        rows[0]["via_message"],
        "Look for xylophone with token=[secret masked] and password=\"[secret masked]\""
    );
    let human = home
        .command()
        .args(["search", "xylophone"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let human = String::from_utf8(human).unwrap();
    assert!(human.contains("password=\"[secret masked]\""));
    assert!(!human.contains("quoted"));
    let out = home
        .command()
        .args(["search", "qzweqzwe", "--json"])
        .assert()
        .code(1)
        .get_output()
        .stderr
        .clone();
    let body: Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(body["error"]["code"], "no_match");
    home.command()
        .args(["list", "--agent", "unknown"])
        .assert()
        .code(2);
}

#[test]
fn resume_resolves_references_and_refuses_unavailable_or_diverged_sessions() {
    let home = TestHome::new();
    let store = home.temp.path().join("claude");
    let cwd = home.temp.path();
    claude_row(&store, "one", "aa-test", cwd, "A title");
    claude_row(&store, "one", "ab-test", cwd, "B title");
    home.command()
        .args(["resume", "missing", "--print"])
        .assert()
        .code(3);
    home.command()
        .args(["resume", "claude:a", "--print"])
        .assert()
        .code(4);
    home.command()
        .args(["resume", "claude:ab", "--print"])
        .assert()
        .code(5);
    claude_row(&store, "two", "aa-test", cwd, "Diverged title");
    home.command()
        .args(["resume", "claude:aa", "--print"])
        .assert()
        .code(8);
    home.config("[agents.claude]\nenabled = false\n[agents.codex]\nenabled = false\n[agents.agy]\nenabled = false\n");
    home.command().assert().code(9);
}

/// A fake Claude Code that prints its session id and `CLAUDE_CONFIG_DIR`, or `unset`.
fn fake_claude_printing_its_home(home: &TestHome) -> String {
    #[cfg(windows)]
    {
        let path = home.temp.path().join("fake-home.cmd");
        common::write_executable(
            &path,
            "@echo off\r\necho %~1\r\nif defined CLAUDE_CONFIG_DIR (echo %CLAUDE_CONFIG_DIR%) else (echo unset)\r\nexit /b 17\r\n",
        );
        let path = path.to_string_lossy();
        if path.contains(' ') {
            format!("'{path}' {{id}}")
        } else {
            format!("{path} {{id}}")
        }
    }
    #[cfg(unix)]
    {
        common::write_executable(
            &home.temp.path().join("fake-home"),
            "#!/bin/sh\nprintf '%s\\n' \"$1\" \"${CLAUDE_CONFIG_DIR-unset}\"\nexit 17\n",
        );
        "fake-home {id}".to_owned()
    }
}

/// The home variable is passed on only for `agents.<id>.root`; otherwise the agent gets the
/// environment the user had, so Claude Code keeps reading its usual `~/.claude.json`.
#[test]
fn resume_leaves_an_unconfigured_agent_home_alone() {
    let home = TestHome::new();
    let resume = fake_claude_printing_its_home(&home);
    home.config(&format!(
        "[agents.claude]\nresume = {}\n",
        serde_json::to_string(&resume).unwrap()
    ));
    let run = |command: &mut assert_cmd::Command| {
        let output = command
            .args(["--after-exit", "close", "resume", "claude:test-id"])
            .assert()
            .code(17)
            .get_output()
            .stdout
            .clone();
        String::from_utf8(output).unwrap()
    };
    // Default home: no variable before, none after.
    claude_row(
        &home.temp.path().join(".claude"),
        "one",
        "test-id",
        home.temp.path(),
        "A",
    );
    let mut command = home.command();
    command.env_remove("CLAUDE_CONFIG_DIR");
    let output = run(&mut command);
    assert_eq!(output.lines().collect::<Vec<_>>(), ["test-id", "unset"]);
    // Home from the variable: passed on exactly as the user set it.
    claude_row(
        &home.temp.path().join("claude"),
        "one",
        "test-id",
        home.temp.path(),
        "A",
    );
    let output = run(&mut home.command());
    let given = home.temp.path().join("claude");
    assert_eq!(output.lines().nth(1), Some(given.to_str().unwrap()));
}

/// Exit 2 is kept for usage errors; a list with no terminal to draw on has its own code.
#[test]
fn the_list_without_a_terminal_exits_11() {
    let home = TestHome::new();
    claude_row(
        &home.temp.path().join("claude"),
        "one",
        "test-id",
        home.temp.path(),
        "A",
    );
    let stderr = home.command().assert().code(11).get_output().stderr.clone();
    assert!(
        String::from_utf8(stderr)
            .unwrap()
            .contains("interactive terminal")
    );
}

#[test]
fn resume_starts_the_configured_agent_in_the_sessions_folder() {
    let home = TestHome::new();
    let cwd = home.temp.path().join("selected folder");
    let store = home.temp.path().join("configured-store");
    fs::create_dir(&cwd).unwrap();
    claude_row(&store, "one", "test-id", &cwd, "A title");
    #[cfg(windows)]
    let resume = {
        let path = home.temp.path().join("fake-agent.cmd");
        let path = path.to_string_lossy();
        if path.contains(' ') {
            format!("'{path}' {{id}}")
        } else {
            format!("{path} {{id}}")
        }
    };
    #[cfg(not(windows))]
    let resume = "fake-agent {id}".to_owned();
    home.config(&format!(
        "[agents.claude]\nroot = {}\nresume = {}\n",
        serde_json::to_string(&store).unwrap(),
        serde_json::to_string(&resume).unwrap(),
    ));
    #[cfg(windows)]
    fs::write(
        home.temp.path().join("fake-agent.cmd"),
        "@echo off\r\necho %~1\r\necho %CD%\r\necho %CLAUDE_CONFIG_DIR%\r\nexit /b 17\r\n",
    )
    .unwrap();
    #[cfg(unix)]
    common::write_executable(
        &home.temp.path().join("fake-agent"),
        "#!/bin/sh\nprintf '%s\\n' \"$1\" \"$PWD\" \"$CLAUDE_CONFIG_DIR\"\nexit 17\n",
    );
    let output = home
        .command()
        .args(["--after-exit", "close", "resume", "claude:test-id"])
        .assert()
        .code(17)
        .get_output()
        .stdout
        .clone();
    let output = String::from_utf8(output).unwrap();
    let lines: Vec<_> = output.lines().collect();
    assert_eq!(lines[0], "test-id");
    assert_eq!(
        Path::new(lines[1]).canonicalize().unwrap(),
        cwd.canonicalize().unwrap()
    );
    assert_eq!(
        Path::new(lines[2]).canonicalize().unwrap(),
        store.canonicalize().unwrap()
    );
}
