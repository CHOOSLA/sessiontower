mod common;

use common::{TestHome, fixtures};
use serde_json::Value;

#[test]
fn reports_homes_counts_warnings_and_state() {
    let home = TestHome::new();
    home.config("[ui]\nunknown_key = true\n");
    let claude = fixtures().join("claude/v1").canonicalize().unwrap();
    let codex = fixtures().join("codex/v1").canonicalize().unwrap();
    let output = home
        .command()
        .env("CLAUDE_CONFIG_DIR", &claude)
        .env("CODEX_HOME", &codex)
        .args(["doctor", "--json"])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();
    let body: Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(body["version"], 1);
    for (name, root) in [("claude", claude), ("codex", codex)] {
        let row = body["agents"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == name)
            .unwrap();
        assert_eq!(row["root"], root.to_string_lossy().as_ref());
        assert!(row["sessions"].as_u64().unwrap() > 0);
        assert_eq!(row["installed"], false);
        assert!(row.get("skill_installed").is_some());
    }
    assert!(
        body["config_warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w.as_str().unwrap().contains("ui.unknown_key"))
    );
    assert!(body["cache"]["bytes"].is_u64());
    assert!(body["cache"]["entries"].is_u64());
    assert!(body["state"]["path"].is_string());
    assert!(body["last_launch"].is_null());
    assert!(body["handoff_bundles"]["active"].is_u64());
    assert!(body["handoff_bundles"]["expired_removed"].is_u64());
    assert!(body["handoff_bundles"]["roots"].is_u64());
    assert!(body["handoff_bundles"]["skipped_unverified"].is_u64());
    assert!(body["handoff_bundles"]["corrupt_backups"].is_u64());
}

#[test]
fn a_configured_colour_below_the_contrast_ratio_is_reported() {
    let home = TestHome::new();
    // dark grey on a declared dark background: far below 4.5:1; bright yellow passes.
    home.config(
        "[ui]\ntheme = \"dark\"\n[agents.codex]\ncolor = \"#303030\"\n[agents.claude]\ncolor = \"#ffff00\"\n",
    );
    let out = home.command().arg("doctor").assert().code(1);
    let text = String::from_utf8_lossy(&out.get_output().stdout).into_owned();
    assert!(
        text.contains("Colour warning · Codex colour #303030 is 1.59:1 against the background #000000 (needs 4.5:1)"),
        "{text}"
    );
    assert!(!text.contains("Claude Code colour"), "{text}");
    let out = home.command().args(["doctor", "--json"]).assert().code(1);
    let json: serde_json::Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
    assert_eq!(json["color_warnings"][0]["agent"], "codex");
    assert_eq!(json["color_warnings"].as_array().unwrap().len(), 1);
    // NO_COLOR shows no colours, so none is reported.
    let out = home
        .command()
        .args(["doctor", "--json"])
        .env("NO_COLOR", "1")
        .output()
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["color_warnings"], serde_json::json!([]));
}
