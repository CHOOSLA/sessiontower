//! T084: `skill install` (contracts/cli.md, contracts/skill.md, data-model.md `SkillMarker`,
//! research R9; quickstart 12 and the skill line of 24).

mod common;

use common::TestHome;
use serde_json::Value;
use std::{fs, path::PathBuf};

const SKILL: &str = include_str!("../skills/sessiontower/SKILL.md");

/// A test home whose Claude Code and Codex homes exist, so both count as in use.
fn setup() -> (TestHome, PathBuf, PathBuf) {
    let home = TestHome::new();
    let claude = home.temp.path().join("claude");
    let codex = home.temp.path().join("codex");
    fs::create_dir_all(&claude).unwrap();
    fs::create_dir_all(&codex).unwrap();
    (
        home,
        claude.join("skills").join("sessiontower"),
        codex.join("skills").join("sessiontower"),
    )
}

fn stdout(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn doctor(home: &TestHome) -> Value {
    let out = home.command().args(["doctor", "--json"]).output().unwrap();
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn writes_into_absent_folders_and_upgrades_its_own() {
    let (home, claude, codex) = setup();
    let out = home.command().args(["skill", "install"]).output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", stdout(&out));
    for folder in [&claude, &codex] {
        assert_eq!(fs::read_to_string(folder.join("SKILL.md")).unwrap(), SKILL);
        let marker: Value =
            serde_json::from_slice(&fs::read(folder.join(".sessiontower-skill")).unwrap()).unwrap();
        assert_eq!(marker["schema_version"], 1);
        assert_eq!(marker["files"][0]["path"], "SKILL.md");
        assert_eq!(marker["files"][0]["sha256"].as_str().unwrap().len(), 64);
    }
    assert!(
        stdout(&out).contains("Claude Code: skill written to"),
        "{}",
        stdout(&out)
    );
    let report = doctor(&home);
    for agent in report["agents"].as_array().unwrap() {
        assert_eq!(agent["skill_installed"], true, "{agent}");
    }
    assert_eq!(report["skill_warnings"], serde_json::json!([]));

    // Again: nothing to do.
    let out = home.command().args(["skill", "install"]).output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(stdout(&out).contains("is up to date"), "{}", stdout(&out));

    // An older install (earlier schema, files unchanged since written): doctor warns and
    // `skill install` upgrades it.
    let marker = codex.join(".sessiontower-skill");
    let old = fs::read_to_string(&marker)
        .unwrap()
        .replace("\"schema_version\": 1", "\"schema_version\": 0");
    fs::write(&marker, old).unwrap();
    let out = home.command().arg("doctor").output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stdout(&out).contains("Skill warning · the Codex skill in"),
        "{}",
        stdout(&out)
    );
    let warnings = &doctor(&home)["skill_warnings"];
    assert_eq!(warnings.as_array().unwrap().len(), 1);
    assert_eq!(warnings[0]["agent"], "codex");
    let out = home.command().args(["skill", "install"]).output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(
        stdout(&out).contains("Codex: skill updated in"),
        "{}",
        stdout(&out)
    );
    assert_eq!(doctor(&home)["skill_warnings"], serde_json::json!([]));
}

#[test]
fn edited_or_foreign_folders_are_left_alone() {
    let (home, claude, codex) = setup();
    home.command().args(["skill", "install"]).assert().success();
    fs::write(claude.join("SKILL.md"), "my own notes").unwrap();
    let marker = fs::read(claude.join(".sessiontower-skill")).unwrap();
    // Codex: a folder of the same name that this tool did not write.
    fs::remove_dir_all(&codex).unwrap();
    fs::create_dir_all(&codex).unwrap();
    fs::write(codex.join("SKILL.md"), "someone else's").unwrap();

    let out = home.command().args(["skill", "install"]).output().unwrap();
    assert_eq!(out.status.code(), Some(6), "{}", stdout(&out));
    let text = stdout(&out);
    assert!(
        text.contains("Claude Code: SKILL.md in") && text.contains("was changed or removed since"),
        "{text}"
    );
    assert!(
        text.contains("Codex:") && text.contains("was not written by sessiontower"),
        "{text}"
    );
    assert_eq!(
        fs::read_to_string(claude.join("SKILL.md")).unwrap(),
        "my own notes"
    );
    assert_eq!(
        fs::read(claude.join(".sessiontower-skill")).unwrap(),
        marker
    );
    assert_eq!(
        fs::read_to_string(codex.join("SKILL.md")).unwrap(),
        "someone else's"
    );
    assert!(!codex.join(".sessiontower-skill").exists());
    // Neither is the tool's to update, so doctor does not ask for one.
    assert_eq!(doctor(&home)["skill_warnings"], serde_json::json!([]));
}

#[test]
fn dry_run_names_each_skill_folder_and_writes_nothing() {
    let (home, claude, codex) = setup();
    let agy_skills = home.temp.path().join("my agy skills");
    let agy_home = home.temp.path().join("agy");
    fs::create_dir_all(&agy_home).unwrap();
    home.config(&format!(
        "[agents.agy]\nroot = {:?}\nskills = {:?}\n",
        agy_home.to_string_lossy(),
        agy_skills.to_string_lossy()
    ));
    let out = home
        .command()
        .args(["skill", "install", "--dry-run"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", stdout(&out));
    let text = stdout(&out);
    assert!(text.starts_with("Dry run: nothing is written."), "{text}");
    for folder in [&claude, &codex, &agy_skills.join("sessiontower")] {
        assert!(
            text.contains(&format!("would write the skill to {}", folder.display())),
            "{} not in\n{text}",
            folder.display()
        );
        assert!(!folder.exists());
    }

    // --agent limits it to that agent.
    let out = home
        .command()
        .args(["skill", "install", "--agent", "codex"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(codex.join("SKILL.md").is_file());
    assert!(!claude.exists());
}

#[test]
fn the_skill_calls_only_the_cli() {
    assert!(SKILL.starts_with("---\nname: sessiontower\ndescription: "));
    for command in [
        "sessiontower list --json",
        "sessiontower search \"<words>\" --json",
        "sessiontower list --json --limit 20",
        "— page n/n — end —",
        "sessiontower show <reference> --transcript",
        "--transcript --page N",
    ] {
        assert!(SKILL.contains(command), "{command}");
    }
    // No store paths and nothing to parse but the CLI's JSON (Constitution VI).
    for store in [
        ".claude",
        ".codex",
        ".gemini",
        "projects/",
        "sessions/",
        ".jsonl",
    ] {
        assert!(!SKILL.contains(store), "{store}");
    }
}

#[test]
fn a_newer_install_is_left_alone_and_not_reported() {
    let (home, _, codex) = setup();
    home.command()
        .args(["skill", "install", "--agent", "codex"])
        .assert()
        .success();
    let marker = codex.join(".sessiontower-skill");
    let newer = fs::read_to_string(&marker).unwrap().replace(
        &format!("\"version\": \"{}\"", env!("CARGO_PKG_VERSION")),
        "\"version\": \"99.0.0\"",
    );
    assert!(newer.contains("99.0.0"));
    fs::write(&marker, &newer).unwrap();
    fs::write(codex.join("SKILL.md"), "").unwrap();
    // The file still matches the newer marker's hash only if we leave the hash alone, so
    // record the empty file under that version, as a newer sessiontower would have.
    let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    let mut json: Value = serde_json::from_str(&newer).unwrap();
    json["files"][0]["sha256"] = empty.into();
    fs::write(&marker, serde_json::to_vec_pretty(&json).unwrap()).unwrap();

    let out = home
        .command()
        .args(["skill", "install", "--agent", "codex"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(
        stdout(&out).contains("was written by a newer sessiontower"),
        "{}",
        stdout(&out)
    );
    assert_eq!(fs::read_to_string(codex.join("SKILL.md")).unwrap(), "");
    assert_eq!(doctor(&home)["skill_warnings"], serde_json::json!([]));
}

#[test]
fn removed_files_and_dry_runs_still_refuse_and_disabled_agents_are_named() {
    let (home, claude, _) = setup();
    home.command().args(["skill", "install"]).assert().success();
    fs::remove_file(claude.join("SKILL.md")).unwrap();
    let out = home
        .command()
        .args(["skill", "install", "--dry-run", "--agent", "claude"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(6), "{}", stdout(&out));
    assert!(
        stdout(&out).contains("was changed or removed"),
        "{}",
        stdout(&out)
    );
    assert!(!claude.join("SKILL.md").exists());

    // agy is off in the test config: asking for it by name says so.
    let out = home
        .command()
        .args(["skill", "install", "--agent", "agy"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("Antigravity is turned off in the config (agents.agy.enabled = false)"),
        "{err}"
    );
    assert!(!err.contains("No agent to install"), "{err}");
}
