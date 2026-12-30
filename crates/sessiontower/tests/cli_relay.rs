//! T057: `show --transcript`, `show --json`, `relay --print` and `new --print`
//! (contracts/cli.md, quickstart 7 and 13).

mod common;

use common::{TestHome, copy_executable, fixtures, write_executable};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn write_session(home: &TestHome, id: &str, title: &str, turns: usize, cwd: &Path) {
    let folder = home.temp.path().join("claude/projects/slot");
    fs::create_dir_all(&folder).unwrap();
    let mut text = format!("{}\n", json!({"type":"custom-title","customTitle":title}));
    for i in 0..turns {
        let user = json!({"type":"user","cwd":cwd,"timestamp":"2026-12-08T01:02:03Z",
            "message":{"content":format!("question {i} {}", "q".repeat(1000))}});
        let assistant = json!({"type":"assistant","timestamp":"2026-12-08T01:02:04Z",
            "message":{"content":[{"type":"text","text":format!("answer {i}")}]}});
        text.push_str(&format!("{user}\n{assistant}\n"));
    }
    fs::write(folder.join(format!("{id}.jsonl")), text).unwrap();
}

/// A file the tool accepts as an installed agent command.
fn fake_agent(dir: &Path, name: &str) {
    fs::create_dir_all(dir).unwrap();
    let path = if cfg!(windows) {
        dir.join(format!("{name}.cmd"))
    } else {
        dir.join(name)
    };
    // musl does not run a script without `#!` through the shell.
    write_executable(
        &path,
        if cfg!(windows) {
            "@exit 0\r\n"
        } else {
            "#!/bin/sh\nexit 0\n"
        },
    );
}

fn stdout(assert: assert_cmd::assert::Assert) -> String {
    String::from_utf8(assert.get_output().stdout.clone()).unwrap()
}

fn this_binary() -> PathBuf {
    assert_cmd::cargo::cargo_bin!().to_path_buf()
}

fn bin_text(path: &Path) -> String {
    let text = std::path::absolute(path)
        .unwrap()
        .to_string_lossy()
        .replace('\\', "/");
    let text = text.strip_prefix("//?/").unwrap_or(&text).to_string();
    if text.contains(' ') {
        format!("\"{text}\"")
    } else {
        text
    }
}

#[test]
fn transcript_pages_follow_the_contract_in_every_language() {
    let home = TestHome::new();
    write_session(&home, "abc", "Paging", 60, home.temp.path());
    let first = stdout(
        home.command()
            .args(["show", "claude:abc", "--transcript"])
            .assert()
            .success(),
    );
    assert!(first.starts_with("# sessiontower transcript v1\n"));
    assert!(first.chars().count() <= 20_000);
    // The sessiontower name is not on PATH here, so footers name this binary.
    let bin = bin_text(&this_binary());
    let footer = first.lines().last().unwrap();
    assert!(footer.starts_with("— page 1/"), "{footer}");
    assert!(
        footer.ends_with(&format!(
            "— next: {bin} show claude:abc --transcript --page 2"
        )),
        "{footer}"
    );
    let total: usize = footer["— page 1/".len()..]
        .split(' ')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(total >= 3);
    let mut pages = vec![first.clone()];
    for page in 2..=total {
        pages.push(stdout(
            home.command()
                .args(["show", "abc", "--transcript", "--page"])
                .arg(page.to_string())
                .assert()
                .success(),
        ));
    }
    assert_eq!(
        pages.last().unwrap().lines().last().unwrap(),
        format!("— page {total}/{total} — end —")
    );
    // Same pages in another interface language.
    let korean = stdout(
        home.command()
            .args(["--lang", "ko", "show", "abc", "--transcript", "--page", "2"])
            .assert()
            .success(),
    );
    assert_eq!(korean, pages[1]);
    // Out of range.
    for page in ["0", &(total + 1).to_string()] {
        home.command()
            .args(["show", "abc", "--transcript", "--page", page])
            .assert()
            .code(7);
    }
    home.command()
        .args(["show", "claude:zzz", "--transcript"])
        .assert()
        .code(3);
}

#[test]
fn footer_uses_the_bare_name_when_it_resolves_to_this_binary() {
    let home = TestHome::new();
    write_session(&home, "abc", "Paging", 30, home.temp.path());
    let bin_dir = home.temp.path().join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let name = if cfg!(windows) {
        "sessiontower.exe"
    } else {
        "sessiontower"
    };
    let copy = bin_dir.join(name);
    copy_executable(&this_binary(), &copy);
    let output = home
        .command_for(&copy)
        .env("PATH", &bin_dir)
        .args(["show", "abc", "--transcript"])
        .assert()
        .success()
        .get_output()
        .clone();
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.lines()
            .last()
            .unwrap()
            .ends_with("— next: sessiontower show claude:abc --transcript --page 2"),
        "{}",
        text.lines().last().unwrap()
    );
}

#[test]
fn show_json_has_every_turn_masked() {
    let home = TestHome::new();
    let output = home
        .command()
        .env("CLAUDE_CONFIG_DIR", fixtures().join("secrets/claude"))
        .args(["list", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let rows: Value = serde_json::from_slice(&output).unwrap();
    let rows = rows["sessions"].as_array().unwrap().clone();
    assert!(!rows.is_empty());
    let mut masked = 0;
    for row in rows {
        let reference = format!("claude:{}", row["id"].as_str().unwrap());
        let out = home
            .command()
            .env("CLAUDE_CONFIG_DIR", fixtures().join("secrets/claude"))
            .args(["show", &reference, "--json"])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        let doc: Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(doc["version"], 1);
        assert_eq!(doc["session"]["id"], row["id"]);
        let turns = doc["turns"].as_array().unwrap();
        assert!(!turns.is_empty());
        for turn in turns {
            assert!(["user", "assistant", "tool"].contains(&turn["role"].as_str().unwrap()));
            assert!(turn.get("at").is_some());
            let text = turn["text"].as_str().unwrap();
            masked += text.matches("[secret masked]").count();
            for prefix in ["ghp_", "sk-ant-", "AKIA", "xoxb-", "github_pat_"] {
                assert!(!text.contains(prefix), "{prefix} in {text}");
            }
        }
        // The pages hold the same turns.
        let page = stdout(
            home.command()
                .env("CLAUDE_CONFIG_DIR", fixtures().join("secrets/claude"))
                .args(["show", &reference, "--transcript"])
                .assert()
                .success(),
        );
        for turn in turns {
            let first_line = turn["text"].as_str().unwrap().lines().next().unwrap_or("");
            assert!(page.contains(first_line), "{first_line}");
        }
        assert!(page.contains("masked secrets: "));
    }
    assert!(masked > 0);
}

#[test]
fn relay_print_shows_the_target_command_with_the_opening_message() {
    let home = TestHome::new();
    let bin_dir = home.temp.path().join("tools");
    fake_agent(&bin_dir, "codex");
    fake_agent(&bin_dir, "claude");
    let key = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";
    write_session(&home, "abc", &format!("Rotate {key}"), 2, home.temp.path());
    let printed = stdout(
        home.command()
            .env("PATH", &bin_dir)
            .args([
                "relay",
                "claude:abc",
                "--to",
                "codex",
                "--no-bundle",
                "--print",
            ])
            .assert()
            .success(),
    );
    let printed = printed.trim_end();
    assert!(printed.starts_with("codex '[sessiontower] Continue my Claude Code conversation \"Rotate [secret masked]\" (abc, folder: "), "{printed}");
    assert!(printed.contains(&format!(
        "Load it first by running: {} show claude:abc --transcript\n",
        bin_text(&this_binary())
    )));
    assert!(!printed.contains("ghp_"));
    assert!(!printed.contains("question 0"), "no transcript body");
    let message = printed
        .strip_prefix("codex '")
        .unwrap()
        .strip_suffix('\'')
        .unwrap();
    assert!(message.chars().count() <= 1200);

    // Claude takes a session name; it is masked too.
    let printed = stdout(
        home.command()
            .env("PATH", &bin_dir)
            .args(["relay", "abc", "--to", "claude", "--no-bundle", "--print"])
            .assert()
            .success(),
    );
    assert!(
        printed.starts_with("claude -n 'relay: Rotate [secret masked]' '[sessiontower] "),
        "{printed}"
    );

    // Target not installed.
    home.command()
        .env("PATH", &bin_dir)
        .args(["relay", "abc", "--to", "agy", "--print"])
        .assert()
        .code(5);
    home.config("[agents.agy]\nenabled = true\n");
    home.command()
        .env("PATH", &bin_dir)
        .args(["relay", "abc", "--to", "agy", "--print"])
        .assert()
        .code(5);
    // Unknown target and unknown session.
    home.command()
        .args(["relay", "abc", "--to", "gemini", "--print"])
        .assert()
        .code(2);
    home.command()
        .env("PATH", &bin_dir)
        .args(["relay", "claude:nope", "--to", "codex", "--print"])
        .assert()
        .code(3);
}

#[test]
fn relay_refuses_a_binary_path_quotes_cannot_protect() {
    let home = TestHome::new();
    let tools = home.temp.path().join("tools");
    fake_agent(&tools, "codex");
    write_session(&home, "abc", "Title", 1, home.temp.path());
    let odd = home.temp.path().join("a$b");
    fs::create_dir_all(&odd).unwrap();
    let name = if cfg!(windows) {
        "sessiontower.exe"
    } else {
        "sessiontower"
    };
    let copy = odd.join(name);
    copy_executable(&this_binary(), &copy);
    let output = home
        .command_for(&copy)
        .env("PATH", &tools)
        .args(["relay", "abc", "--to", "codex", "--no-bundle", "--print"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(10));
    let err = String::from_utf8(output.stderr).unwrap();
    assert!(err.contains("PATH"), "{err}");
}

#[test]
fn new_print_starts_an_agent_with_no_message() {
    let home = TestHome::new();
    let tools = home.temp.path().join("tools");
    fake_agent(&tools, "codex");
    let printed = stdout(
        home.command()
            .env("PATH", &tools)
            .args(["new", "codex", "--print"])
            .assert()
            .success(),
    );
    assert_eq!(printed.trim_end(), "codex");
    let printed = stdout(
        home.command()
            .env("PATH", &tools)
            .args(["new", "codex", "--cwd"])
            .arg(home.temp.path())
            .arg("--print")
            .assert()
            .success(),
    );
    assert_eq!(printed.trim_end(), "codex");
    home.command()
        .env("PATH", &tools)
        .args(["new", "claude", "--print"])
        .assert()
        .code(5);
    home.command()
        .args(["new", "gemini", "--print"])
        .assert()
        .code(2);
}

/// npm installs agents as `.cmd` files on Windows; cmd.exe cannot receive the opening message's
/// line breaks, so a direct start (`use_shell = false`) refuses with a clear reason.
#[cfg(windows)]
#[test]
fn relay_without_a_shell_refuses_a_batch_file_target() {
    let home = TestHome::new();
    let bin_dir = home.temp.path().join("tools");
    fake_agent(&bin_dir, "codex");
    // npm's extensionless sh script next to the .cmd must not be picked either.
    std::fs::write(bin_dir.join("codex"), "#!/bin/sh\n").unwrap();
    write_session(&home, "abc", "Batch", 2, home.temp.path());
    home.config(""); // use_shell = false
    let assert = home
        .command()
        .env("PATH", &bin_dir)
        .args(["relay", "claude:abc", "--to", "codex"])
        .assert()
        .code(1);
    let stderr = String::from_utf8_lossy(&assert.get_output().stderr).into_owned();
    assert!(stderr.contains("codex.cmd is a batch file"), "{stderr}");
    assert!(stderr.contains("use_shell = true"), "{stderr}");
}

#[test]
fn relay_print_default_stages_nothing_and_clean_removes_only_verified_bundles() {
    let home = TestHome::new();
    let bin_dir = home.temp.path().join("tools");
    fake_agent(&bin_dir, "codex");
    let repo = home.temp.path().join("repo");
    fs::create_dir_all(&repo).unwrap();
    write_session(&home, "abc", "Bundle dry run", 2, &repo);

    // Default --print outputs relay_plan JSON with zero bundle/registry/workspace writes.
    let out = stdout(
        home.command()
            .env("PATH", &bin_dir)
            .args(["relay", "claude:abc", "--to", "codex", "--print", "--json"])
            .assert()
            .success(),
    );
    let plan: Value = serde_json::from_slice(out.as_bytes()).unwrap();
    assert_eq!(plan["version"], 1);
    assert_eq!(plan["mode"], "relay_plan");
    assert_eq!(plan["staging"], "workspace");
    assert!(!repo.join(".sessiontower").exists());
    assert!(
        !home
            .temp
            .path()
            .join("state/sessiontower/handoff-registry.json")
            .exists()
    );

    // --clean --json removes zero on empty state and preserves foreign files when tracked.
    let clean_out = stdout(
        home.command()
            .args(["relay", "--clean", "--json"])
            .assert()
            .success(),
    );
    let clean: Value = serde_json::from_slice(clean_out.as_bytes()).unwrap();
    assert_eq!(clean["version"], 1);
    assert_eq!(clean["mode"], "clean");
    assert_eq!(clean["remaining_bundles"], 0);
    assert_eq!(clean["skipped_unverified"], 0);
}

#[test]
fn relay_unified_cli_truth_table_rejects_invalid_combinations() {
    let home = TestHome::new();
    let bin_dir = home.temp.path().join("tools");
    fake_agent(&bin_dir, "codex");
    write_session(&home, "abc", "Truth Table", 4, home.temp.path());

    let cases: &[&[&str]] = &[
        // Missing mode
        &["relay", "claude:abc"],
        // --output <ref> parses <ref> as PATH and misses positional <ref>
        &["relay", "--output", "claude:abc"],
        // Conflicting modes
        &["relay", "claude:abc", "--to", "codex", "--copy"],
        &["relay", "claude:abc", "--to", "codex", "--output"],
        &["relay", "claude:abc", "--copy", "--output"],
        // --to --json without --print
        &["relay", "claude:abc", "--to", "codex", "--json"],
        // --print / --no-bundle only valid with --to
        &["relay", "claude:abc", "--copy", "--print"],
        &["relay", "claude:abc", "--output", "--print"],
        &["relay", "claude:abc", "--copy", "--no-bundle"],
        &["relay", "claude:abc", "--output", "--no-bundle"],
        // --clean conflicts with <ref> and other flags
        &["relay", "claude:abc", "--clean"],
        &["relay", "--clean", "--note", "hi"],
        &["relay", "--clean", "--print"],
        &["relay", "--clean", "--no-bundle"],
        // Slice validation
        &["relay", "claude:abc", "--to", "codex", "--last", "0"],
        &["relay", "claude:abc", "--to", "codex", "--from-turn", "0"],
        &[
            "relay",
            "claude:abc",
            "--to",
            "codex",
            "--last",
            "5",
            "--full",
        ],
        &[
            "relay",
            "claude:abc",
            "--to",
            "codex",
            "--last",
            "5",
            "--from-turn",
            "2",
        ],
    ];

    for args in cases {
        home.command()
            .env("PATH", &bin_dir)
            .args(*args)
            .assert()
            .code(2);
    }
}

#[test]
fn relay_output_supports_default_explicit_equals_and_refuses_overwrite_or_protected_paths() {
    let home = TestHome::new();
    let repo = home.temp.path().join("repo");
    fs::create_dir_all(repo.join(".git")).unwrap();
    write_session(&home, "abc12345", "Export Test", 5, &repo);
    // Disable codex to test unsafe_write_target on disabled agent root.
    let disabled_codex = home.temp.path().join("codex-disabled");
    fs::create_dir_all(&disabled_codex).unwrap();
    home.config(&format!(
        "[agents.codex]\nenabled = false\nroot = {}\n",
        serde_json::to_string(&disabled_codex.to_string_lossy().into_owned()).unwrap()
    ));

    // --output --json writes default non-overwriting file inside repo (session cwd).
    let out1 = stdout(
        home.command()
            .args(["relay", "claude:abc12345", "--output", "--json"])
            .assert()
            .success(),
    );
    let doc1: Value = serde_json::from_slice(out1.as_bytes()).unwrap();
    assert_eq!(doc1["version"], 1);
    assert_eq!(doc1["mode"], "export");
    assert_eq!(doc1["session"], "claude:abc12345");
    assert!(doc1["chars"].as_u64().unwrap() > 0);
    let p1 = PathBuf::from(doc1["output_path"].as_str().unwrap());
    assert!(p1.is_file(), "missing {}", p1.display());
    assert!(
        p1.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("sessiontower-handoff-claude-abc12345")
    );

    // Second --output (without --json) creates non-overwriting -2 file.
    home.command()
        .args(["relay", "claude:abc12345", "--output"])
        .assert()
        .success();
    let p2 = repo.join("sessiontower-handoff-claude-abc12345-2.md");
    assert!(p2.is_file(), "missing {}", p2.display());

    // --output result.md and --output=result2.md <ref>
    let explicit1 = repo.join("result.md");
    home.command()
        .args(["relay", "claude:abc12345", "--output"])
        .arg(&explicit1)
        .assert()
        .success();
    assert!(explicit1.is_file());

    let explicit2 = repo.join("result2.md");
    home.command()
        .args([
            "relay",
            &format!("--output={}", explicit2.display()),
            "claude:abc12345",
        ])
        .assert()
        .success();
    assert!(explicit2.is_file());

    // Re-running explicit --output fails with export_exists (exit 1).
    let exists_out = home
        .command()
        .args(["relay", "claude:abc12345", "--output"])
        .arg(&explicit1)
        .arg("--json")
        .assert()
        .code(1)
        .get_output()
        .clone();
    let err: Value = serde_json::from_slice(&exists_out.stderr).unwrap();
    assert_eq!(err["error"]["code"], "export_exists");

    // Refuses .git/, disabled agent root, and cache_dir with unsafe_write_target (exit 1).
    let cache_target = if cfg!(windows) {
        home.temp.path().join("local/sessiontower/cache/leak.md")
    } else {
        home.temp.path().join("cache/sessiontower/leak.md")
    };
    for bad in [
        repo.join(".git/leak.md"),
        disabled_codex.join("leak.md"),
        cache_target,
    ] {
        let out = home
            .command()
            .args(["relay", "claude:abc12345", "--output"])
            .arg(&bad)
            .arg("--json")
            .assert()
            .code(1)
            .get_output()
            .clone();
        let err: Value = serde_json::from_slice(&out.stderr).unwrap();
        assert_eq!(err["error"]["code"], "unsafe_write_target", "{bad:?}");
    }

    // --cwd <missing> exits 1 with folder_missing.
    let missing_dir = home.temp.path().join("does-not-exist");
    let miss_out = home
        .command()
        .args(["relay", "claude:abc12345", "--output", "--cwd"])
        .arg(&missing_dir)
        .arg("--json")
        .assert()
        .code(1)
        .get_output()
        .clone();
    let err: Value = serde_json::from_slice(&miss_out.stderr).unwrap();
    assert_eq!(err["error"]["code"], "folder_missing");

    // --full --output --json writes the full slice (omitted_older_turns == 0).
    let full_out = stdout(
        home.command()
            .args(["relay", "claude:abc12345", "--full", "--output", "--json"])
            .assert()
            .success(),
    );
    let full_doc: Value = serde_json::from_slice(full_out.as_bytes()).unwrap();
    assert_eq!(full_doc["version"], 1);
    assert_eq!(full_doc["mode"], "export");
    assert_eq!(full_doc["omitted_older_turns"], 0);
    let full_path = PathBuf::from(full_doc["output_path"].as_str().unwrap());
    assert!(full_path.is_file(), "missing {}", full_path.display());

    // --from-turn 2 --cwd <valid_dir> --output --json skips Turn #1 and writes into <valid_dir>.
    let custom_dir = home.temp.path().join("exports");
    fs::create_dir_all(&custom_dir).unwrap();
    let ft_out = stdout(
        home.command()
            .args(["relay", "claude:abc12345", "--from-turn", "2", "--cwd"])
            .arg(&custom_dir)
            .args(["--output", "--json"])
            .assert()
            .success(),
    );
    let ft_doc: Value = serde_json::from_slice(ft_out.as_bytes()).unwrap();
    assert_eq!(ft_doc["version"], 1);
    assert_eq!(ft_doc["mode"], "export");
    assert_eq!(ft_doc["omitted_older_turns"], 1);
    let ft_path = PathBuf::from(ft_doc["output_path"].as_str().unwrap());
    assert!(ft_path.is_file(), "missing {}", ft_path.display());
    assert_eq!(ft_path.parent(), Some(custom_dir.as_path()));
}

#[test]
fn relay_no_bundle_preserves_last_slice_and_truncates_long_note_with_stderr_warning() {
    let home = TestHome::new();
    let bin_dir = home.temp.path().join("tools");
    fake_agent(&bin_dir, "codex");
    write_session(&home, "slice1", "Note Slice", 8, home.temp.path());

    let long_note = "n".repeat(340);
    let out = home
        .command()
        .env("PATH", &bin_dir)
        .args([
            "relay",
            "claude:slice1",
            "--to",
            "codex",
            "--no-bundle",
            "--last",
            "5",
            "--note",
            &long_note,
            "--print",
        ])
        .assert()
        .success()
        .get_output()
        .clone();
    let stdout_text = String::from_utf8(out.stdout).unwrap();
    let stderr_text = String::from_utf8(out.stderr).unwrap();
    assert!(
        stdout_text.contains("--transcript --last 5"),
        "{stdout_text}"
    );
    assert!(!stdout_text.contains(&long_note), "note must be truncated");
    assert!(
        stderr_text.contains("300"),
        "expected 300-char truncation warning on stderr, got: {stderr_text:?}"
    );
}

#[test]
fn relay_copy_under_ssh_json_emits_exit_12_dual_stream_without_osc_escapes() {
    let home = TestHome::new();
    let repo = home.temp.path().join("repo");
    fs::create_dir_all(&repo).unwrap();
    write_session(&home, "sshcopy1", "SSH Copy", 4, &repo);

    let out = home
        .command()
        .env("SSH_CONNECTION", "127.0.0.1 12345 127.0.0.1 22")
        .env_remove("SSH_TTY")
        .args(["relay", "claude:sshcopy1", "--copy", "--json"])
        .assert()
        .code(12)
        .get_output()
        .clone();

    assert!(
        !out.stdout.contains(&0x1b),
        "stdout under --copy --json must never emit ESC/OSC 52"
    );
    let stdout_json: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(stdout_json["version"], 1);
    assert_eq!(stdout_json["mode"], "copy");
    assert_eq!(stdout_json["session"], "claude:sshcopy1");
    assert_eq!(stdout_json["method"], "file_fallback");
    assert_eq!(stdout_json["delivery"], "saved_file");
    let fb = PathBuf::from(stdout_json["fallback_path"].as_str().unwrap());
    assert!(fb.is_file(), "missing fallback {}", fb.display());

    let stderr_json: Value = serde_json::from_slice(&out.stderr).unwrap();
    assert_eq!(stderr_json["error"]["code"], "clipboard_unavailable");
}
