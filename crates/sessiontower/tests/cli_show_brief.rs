mod common;

use common::{TestHome, fixtures};
use serde_json::{Value, json};
use std::fs;

#[test]
fn brief_json_and_human_output_mask_complete_values() {
    let home = TestHome::new();
    assert!(fixtures().join("secrets/claude").is_dir());
    let project = home.temp.path().join("claude/projects/brief");
    fs::create_dir_all(&project).unwrap();
    let key = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";
    let first = json!({
        "type": "user", "timestamp": "2026-12-08T01:02:03Z",
        "message": { "content": format!("Check {key}") },
    });
    let second = json!({
        "type": "assistant", "timestamp": "2026-12-08T01:03:04Z",
        "message": {"content":[
            {"type":"tool_use","name":"Bash","input":{"command":format!("{} {key}", "x".repeat(175))}},
            {"type":"text","text": "password = \"two secret words\""}
        ]},
    });
    fs::write(project.join("abc.jsonl"), format!("{first}\n{second}\n")).unwrap();
    fs::write(project.join("abd.jsonl"), format!("{first}\n")).unwrap();

    let output = home
        .command()
        .args(["show", "claude:abc", "--brief", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let doc: Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(doc["version"], 1);
    assert_eq!(doc["session"]["id"], "abc");
    assert_eq!(doc["session"]["title"], "Check [secret masked]");
    assert_eq!(
        doc["tail"][0],
        json!({"role":"user","at":"2026-12-08T01:02:03Z","text":"Check [secret masked]"})
    );
    assert_eq!(
        doc["tail"][1]["text"],
        format!("Bash: {} [secret masked]", "x".repeat(175))
    );
    assert_eq!(doc["tail"][2]["text"], "password = \"[secret masked]\"");

    let one = home
        .command()
        .args(["show", "abc", "--brief", "--last", "1", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let one: Value = serde_json::from_slice(&one).unwrap();
    assert_eq!(one["tail"].as_array().unwrap().len(), 1);
    assert_eq!(one["tail"][0]["role"], "assistant");
    let human = home
        .command()
        .args(["show", "abc", "--brief"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let human = String::from_utf8(human).unwrap();
    assert!(!human.contains("ghp_"));
    assert!(!human.contains("two secret words"));
    assert!(human.contains("[secret masked]"));
    // People read local times; JSON above keeps UTC (research R16).
    assert!(
        human.contains("2026-12-08 01:02 → 2026-12-08 01:03"),
        "{human}"
    );
    let seoul = home
        .command()
        .env("TZ", "KST-9")
        .args(["show", "abc", "--brief"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let seoul = String::from_utf8(seoul).unwrap();
    assert!(
        seoul.contains("2026-12-08 10:02 → 2026-12-08 10:03"),
        "{seoul}"
    );
    assert!(seoul.contains("User · 2026-12-08 10:02"), "{seoul}");

    home.command()
        .args(["show", "missing", "--brief", "--json"])
        .assert()
        .code(3);
    home.command()
        .args(["show", "ab", "--brief", "--json"])
        .assert()
        .code(4);
    let error = home
        .command()
        .args(["show", key, "--brief", "--json"])
        .assert()
        .code(3)
        .get_output()
        .stderr
        .clone();
    let error: Value = serde_json::from_slice(&error).unwrap();
    let message = error["error"]["message"].as_str().unwrap();
    assert!(message.contains("[secret masked]"));
    assert!(!message.contains("ghp_"));
}

#[test]
fn the_anonymized_secret_fixture_has_masked_briefs() {
    let home = TestHome::new();
    let claude = fixtures().join("secrets/claude");
    let output = home
        .command()
        .env("CLAUDE_CONFIG_DIR", &claude)
        .args(["list", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let output: Value = serde_json::from_slice(&output).unwrap();
    let row = output["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| {
            row["title"]
                .as_str()
                .is_some_and(|title| title.contains("[secret masked]"))
        })
        .unwrap();
    let id = row["id"].as_str().unwrap();
    let output = home
        .command()
        .env("CLAUDE_CONFIG_DIR", claude)
        .args(["show", id, "--brief", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let brief: Value = serde_json::from_slice(&output).unwrap();
    assert!(brief["tail"].as_array().unwrap().iter().any(|turn| {
        turn["text"]
            .as_str()
            .is_some_and(|text| text.contains("[secret masked]"))
    }));
}
