//! Snippet smoke test (contracts/integrations.md "Contract checks"): every `integrate <target>`
//! output parses where a linter is installed, and the command it runs is exactly `sessiontower`
//! or this binary's absolute path, plus cwd and, for popups and shell widgets,
//! `--after-exit close`.

mod common;

use common::TestHome;
use std::path::{Path, PathBuf};
use std::process::Command;

const TARGETS: [&str; 9] = [
    "wezterm", "tmux", "zellij", "kitty", "wt", "zsh", "bash", "fish", "pwsh",
];

fn snippet(home: &TestHome, program: &Path, target: &str) -> String {
    let out = home
        .command_for(program)
        .args(["integrate", target])
        .assert()
        .success();
    String::from_utf8(out.get_output().stdout.clone()).unwrap()
}

/// How the snippet writes this binary's path.
fn path_text(exe: &Path) -> String {
    let path = std::path::absolute(exe).unwrap();
    if cfg!(windows) {
        path.to_string_lossy().replace('\\', "/")
    } else {
        path.to_string_lossy().into_owned()
    }
}

/// The lines that run something (no comments).
fn code(text: &str) -> Vec<&str> {
    text.lines()
        .map(str::trim)
        .filter(|l| {
            !l.is_empty() && !l.starts_with('#') && !l.starts_with("--") && !l.starts_with("//")
        })
        .collect()
}

/// `name` looked up on PATH first. Without an explicit PATH, Windows looks in System32 before
/// PATH and finds the WSL `bash` ahead of Git's.
fn on_path(name: &str) -> Command {
    let mut command = Command::new(name);
    command.env("PATH", std::env::var_os("PATH").unwrap_or_default());
    command
}

/// Whether `shell -c` works here. A WSL `bash` with no Linux distribution installed fails every
/// command.
fn shell_runs(shell: &str) -> bool {
    use std::process::Stdio;
    let runs = on_path(shell)
        .args(["-c", "exit 0"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if !runs {
        eprintln!("{shell} cannot run here; its syntax check is skipped");
    }
    runs
}

/// Runs `tool args…` with the text on stdin if the tool is installed; `None` when it is not.
fn lint(tool: &str, args: &[&str], text: &str) -> Option<std::process::Output> {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = on_path(tool)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    child.wait_with_output().ok()
}

fn check(home: &TestHome, program: &Path) {
    let abs = path_text(program);
    for target in TARGETS {
        let text = snippet(home, program, target);
        assert!(
            !text.contains("{{"),
            "{target}: placeholder left in\n{text}"
        );
        let lines = code(&text);
        match target {
            "wezterm" => {
                // Evaluate the snippet against a stub `wezterm` and read back the command.
                let stub = format!(
                    "local wezterm = {{ action = {{ SpawnCommandInNewTab = function(t) return t end }} }}\n\
                     local config = {{}}\n{text}\n\
                     local k = config.keys[1]\n\
                     assert(k.key == 'N' and k.mods == 'LEADER|SHIFT')\n\
                     assert(#k.action.args == 1)\n\
                     io.write(k.action.args[1])\n"
                );
                if let Some(out) = lint("lua", &["-"], &stub) {
                    assert!(
                        out.status.success(),
                        "{}",
                        String::from_utf8_lossy(&out.stderr)
                    );
                    assert_eq!(String::from_utf8_lossy(&out.stdout), abs);
                } else {
                    assert!(text.contains("args = { '"), "{text}");
                }
            }
            "tmux" => assert_eq!(
                lines,
                [
                    "bind-key R display-popup -E -w 90% -h 90% -d '#{pane_current_path}' sessiontower --after-exit close"
                ]
            ),
            "zellij" => {
                assert!(
                    lines.contains(&r#"Run "sessiontower" "--after-exit" "close" {"#),
                    "{text}"
                );
                assert!(lines.contains(&"close_on_exit true"));
                assert_eq!(text.matches('{').count(), text.matches('}').count());
            }
            "kitty" => {
                let words = shlex::split(lines[0]).unwrap();
                assert_eq!(
                    words,
                    [
                        "map",
                        "ctrl+shift+r",
                        "launch",
                        "--type=tab",
                        "--cwd=current",
                        abs.as_str()
                    ]
                );
            }
            "wt" => {
                let json: serde_json::Value = serde_json::from_str(&text).unwrap();
                let action = &json["actions"][0];
                assert_eq!(action["keys"], "ctrl+shift+r");
                assert_eq!(action["command"]["action"], "newTab");
                let line = action["command"]["commandline"].as_str().unwrap();
                let expected = if abs.contains(' ') {
                    format!("\"{abs}\"")
                } else {
                    abs.clone()
                };
                assert_eq!(line, expected);
            }
            "zsh" | "bash" | "fish" => {
                let runs: Vec<_> = lines
                    .iter()
                    .filter(|l| l.contains("sessiontower "))
                    .collect();
                assert_eq!(
                    runs,
                    [
                        &"sessiontower --after-exit close",
                        &"sessiontower --after-exit close </dev/tty"
                    ],
                    "{text}"
                );
                let out = shell_runs(target)
                    .then(|| lint(target, &["-n"], &text))
                    .flatten();
                if let Some(out) = out {
                    assert!(
                        out.status.success(),
                        "{target}: {}",
                        String::from_utf8_lossy(&out.stderr)
                    );
                }
            }
            "pwsh" => {
                assert!(lines.contains(&"sessiontower --after-exit close"), "{text}");
                let parse = "$e = $null; [void][System.Management.Automation.Language.Parser]::ParseInput([Console]::In.ReadToEnd(), [ref]$null, [ref]$e); if ($e.Count) { $e; exit 1 }";
                if let Some(out) = lint("pwsh", &["-NoProfile", "-Command", parse], &text) {
                    assert!(
                        out.status.success(),
                        "{}",
                        String::from_utf8_lossy(&out.stdout)
                    );
                }
            }
            _ => unreachable!(),
        }
    }
}

#[test]
fn every_snippet_runs_exactly_the_tool() {
    let home = TestHome::new();
    check(&home, &PathBuf::from(env!("CARGO_BIN_EXE_sessiontower")));
}

#[test]
fn snippets_quote_a_binary_path_with_spaces() {
    let home = TestHome::new();
    let dir = home.temp.path().join("my tools");
    std::fs::create_dir_all(&dir).unwrap();
    let exe = dir.join(
        Path::new(env!("CARGO_BIN_EXE_sessiontower"))
            .file_name()
            .unwrap(),
    );
    common::copy_executable(Path::new(env!("CARGO_BIN_EXE_sessiontower")), &exe);
    check(&home, &exe);
}
