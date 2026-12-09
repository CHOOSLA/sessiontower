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
}
