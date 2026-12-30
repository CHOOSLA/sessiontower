//! T070: screen-reader mode (FR-022, research R17). The whole find → choose → preview → resume
//! and relay flow is plain lines and newlines only — no escape sequences, no carriage returns,
//! the same at 40×10 — and its exact text is a snapshot.

mod common;

use common::TestHome;
use serde_json::json;
use std::{fs, path::Path};

fn write_session(home: &TestHome, id: &str, title: &str, at: &str, folder: &Path) {
    let dir = home.temp.path().join("claude/projects/slot");
    fs::create_dir_all(&dir).unwrap();
    let text = format!(
        "{}\n{}\n{}\n",
        json!({"type":"custom-title","customTitle":title}),
        json!({"type":"user","cwd":folder,"timestamp":at,"message":{"content":format!("about {title}")}}),
        json!({"type":"assistant","timestamp":at,"message":{"content":[{"type":"text","text":"done"}]}}),
    );
    fs::write(dir.join(format!("{id}.jsonl")), text).unwrap();
}

fn fake_agent(dir: &Path, name: &str) {
    fs::create_dir_all(dir).unwrap();
    let path = if cfg!(windows) {
        dir.join(format!("{name}.cmd"))
    } else {
        dir.join(name)
    };
    common::write_executable(
        &path,
        if cfg!(windows) {
            "@exit 0\r\n"
        } else {
            "#!/bin/sh\nexit 0\n"
        },
    );
}

struct Run {
    stdout: String,
    stderr: String,
    code: Option<i32>,
}

fn run(home: &TestHome, input: &str, size: Option<(u16, u16)>) -> Run {
    let tools = home.temp.path().join("tools");
    let mut cmd = home.command();
    // The agent's own output after a resume is not this tool's; `close` keeps no shell open.
    cmd.env("PATH", &tools)
        .args(["--screen-reader", "--after-exit", "close"])
        .write_stdin(input);
    if let Some((cols, rows)) = size {
        cmd.env("COLUMNS", cols.to_string())
            .env("LINES", rows.to_string());
    }
    let out = cmd.assert().get_output().clone();
    let stdout = String::from_utf8(out.stdout).unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(
        !stdout.contains(['\u{1b}', '\r']),
        "only plain lines and newlines: {stdout:?}"
    );
    Run {
        stdout,
        stderr,
        code: out.status.code(),
    }
}

/// Relative times change from day to day, and the folder is a temporary one.
fn stable(home: &TestHome, text: &str) -> String {
    let text = text
        .replace(&home.temp.path().to_string_lossy().into_owned(), "<temp>")
        .replace('\\', "/");
    regex::Regex::new(r"\d+ d ago")
        .unwrap()
        .replace_all(&text, "N d ago")
        .into_owned()
}

fn setup() -> TestHome {
    let home = TestHome::new();
    let tools = home.temp.path().join("tools");
    fake_agent(&tools, "claude");
    fake_agent(&tools, "codex");
    let app = home.temp.path().join("app");
    fs::create_dir_all(&app).unwrap();
    write_session(
        &home,
        "aaa11111",
        "Fix login redirect",
        "2026-12-08T01:02:03Z",
        &app,
    );
    write_session(
        &home,
        "bbb22222",
        "Write release notes",
        "2026-12-07T01:02:03Z",
        &app,
    );
    home.config("");
    home
}

#[test]
fn search_choose_preview_relay_targets_and_back() {
    let home = setup();
    // Everything, search "login", choose 1, preview, relay targets, back, back, quit.
    let input = "\nlogin\n1\np\nt\nb\nb\nq\n";
    let first = run(&home, input, None);
    assert_eq!(first.code, Some(0));
    insta::assert_snapshot!(stable(&home, &first.stdout));
    let narrow = run(&home, input, Some((40, 10)));
    assert_eq!(narrow.stdout, first.stdout, "the size does not matter");
}

#[test]
fn resume_and_relay_end_the_flow_with_the_cli_command() {
    let home = setup();
    let resumed = run(&home, "1\nr\n", None);
    assert_eq!(resumed.code, Some(0), "{}", resumed.stdout);
    let relayed = run(&home, "2\nt\n1\n", None);
    // The notice comes before the question that chooses the target (FR-018).
    assert!(
        relayed.stdout.contains(
            "The agent you choose will read this conversation (secrets in known formats are \
             masked).\nType the number of an agent"
        ),
        "{}",
        relayed.stdout
    );
    // A session found only through a message says which message (FR-003).
    let messages = run(&home, "about\nq\n", None);
    assert!(
        messages.stdout.contains("Fix login redirect · app · ")
            && messages
                .stdout
                .contains("\n   Matched in a message: about Fix login redirect\n"),
        "{}",
        messages.stdout
    );
    // Wrong answers are refused in words, and the end of input quits.
    let wrong = run(&home, "9\nzzz-nothing\n", None);
    assert!(wrong.stdout.contains("That is not one of the choices."));
    assert!(wrong.stdout.contains("No sessions match."));
    assert_eq!(wrong.code, Some(0));
}

#[test]
fn plain_us2_supports_note_slice_and_folder_options_before_choosing_agent() {
    let home = setup();
    let input = "1\nt\nn\nKeep API stable\ns\n2\nd\n1\n";
    let res = run(&home, input, None);
    #[cfg(unix)]
    assert_eq!(
        res.code,
        Some(0),
        "stdout={} stderr={}",
        res.stdout,
        res.stderr
    );
    #[cfg(windows)]
    assert!(
        res.code == Some(0) || res.stderr.contains("is a batch file"),
        "stdout={} stderr={}",
        res.stdout,
        res.stderr
    );
    assert!(res.stdout.contains("n for note"), "{}", res.stdout);
    assert!(res.stdout.contains("s for slice"), "{}", res.stdout);
    assert!(res.stdout.contains("d for folder"), "{}", res.stdout);
    assert!(res.stdout.contains("Keep API stable"), "{}", res.stdout);
}

#[test]
fn plain_us3_copy_under_ssh_emits_zero_escapes_and_saves_fallback_and_export() {
    let home = setup();
    let tools = home.temp.path().join("tools");
    let out = home
        .command()
        .env("PATH", &tools)
        .env("SSH_TTY", "/dev/pts/1")
        .args(["--screen-reader", "--after-exit", "close"])
        .write_stdin("1\nt\nc\ne\nb\nb\nq\n")
        .assert()
        .success()
        .get_output()
        .clone();
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
        !stdout.contains(['\u{1b}', '\r']),
        "zero escapes: {stdout:?}"
    );
    assert!(
        stdout.contains("Clipboard unavailable; saved to"),
        "{stdout}"
    );
    assert!(stdout.contains("Saved handoff to"), "{stdout}");
}
