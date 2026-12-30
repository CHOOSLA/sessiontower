//! Substantive snippet verification suite (contracts/integrations.md "Contract checks"):
//! every `integrate <target>` output (17 canonical targets + 4 CLI aliases) parses in its host
//! format or runtime harness, preserves built-in host shortcuts (e.g. WezTerm ReloadConfiguration,
//! PowerShell Ctrl+X Cut), quotes paths with spaces safely, and executes exactly `sessiontower`
//! or this binary's absolute path. Live PTY tests feed the exact bridge bytes parsed from
//! Ghostty/Rio/foot (`\x1bN`) into real interactive shells and verify the TUI opens and returns
//! cleanly to the prompt.

mod common;

use common::TestHome;
use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use serde_json::json;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const TARGETS: [&str; 17] = [
    "wezterm",
    "ghostty",
    "kitty",
    "alacritty",
    "rio",
    "foot",
    "wt",
    "tmux",
    "zellij",
    "zsh",
    "bash",
    "fish",
    "pwsh",
    "nushell",
    "elvish",
    "xonsh",
    "clink",
];

const ALIASES: [(&str, &str); 4] = [
    ("windows-terminal", "wt"),
    ("powershell", "pwsh"),
    ("nu", "nushell"),
    ("cmd", "clink"),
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

fn tool_exists(tool: &str, args: &[&str]) -> bool {
    on_path(tool)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Whether `shell -c` works here. A WSL `bash` with no Linux distribution installed fails every
/// command.
fn shell_runs(shell: &str) -> bool {
    let runs = tool_exists(shell, &["-c", "exit 0"]);
    if !runs {
        eprintln!("{shell} cannot run here; its syntax/PTY check is skipped");
    }
    runs
}

/// Finds a working Python executable. On Windows, `python3.exe` may be the Microsoft Store stub.
fn working_python() -> Option<&'static str> {
    ["python3", "python"]
        .into_iter()
        .find(|&candidate| tool_exists(candidate, &["-c", "import ast"]))
}

/// Runs `tool args...` with the text on stdin if the tool is installed; `None` when it is not.
fn lint(tool: &str, args: &[&str], text: &str) -> Option<std::process::Output> {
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

/// Decodes `\xNN` escapes from Ghostty/foot config strings into raw PTY bytes.
fn decode_hex_escapes(raw: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 3 < bytes.len() && bytes[i + 1] == b'x' {
            let hex = std::str::from_utf8(&bytes[i + 2..i + 4]).unwrap();
            out.push(u8::from_str_radix(hex, 16).unwrap());
            i += 4;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    out
}

/// Extracts and cross-checks the bridge escape sequence emitted by Ghostty, Rio, and foot.
fn extract_bridge_bytes(home: &TestHome, program: &Path) -> Vec<u8> {
    let ghostty_text = snippet(home, program, "ghostty");
    let ghostty_raw = code(&ghostty_text)
        .into_iter()
        .find_map(|l| l.strip_prefix("keybind = alt+shift+n=text:"))
        .expect("ghostty alt+shift+n text binding");
    let ghostty_bytes = decode_hex_escapes(ghostty_raw);

    let rio_text = snippet(home, program, "rio");
    let rio_toml: toml::Value = toml::from_str(&rio_text).expect("valid rio TOML");
    let rio_bytes = rio_toml["bindings"]["keys"][0]["esc"]
        .as_str()
        .expect("rio esc")
        .as_bytes()
        .to_vec();

    let foot_text = snippet(home, program, "foot");
    let foot_raw = code(&foot_text)
        .into_iter()
        .find_map(|l| l.strip_suffix(" = Mod1+Shift+n"))
        .expect("foot Mod1+Shift+n binding");
    let foot_bytes = decode_hex_escapes(foot_raw);

    assert_eq!(ghostty_bytes, b"\x1bN");
    assert_eq!(rio_bytes, ghostty_bytes);
    assert_eq!(foot_bytes, ghostty_bytes);
    ghostty_bytes
}

fn check_wezterm(home: &TestHome, text: &str, abs: &str) {
    let run_lua = |triple: &str,
                   expected_mods: &str,
                   domain: &str,
                   file_path: &str,
                   expect_cwd: Option<&str>| {
        let expect_cwd_lua = match expect_cwd {
            Some(c) => format!(
                "assert(captured.cwd == {c:?}, 'got cwd=' .. tostring(captured.cwd)); assert(captured.domain == nil)"
            ),
            None => "assert(captured.cwd == nil, 'expected nil cwd'); assert(captured.domain == 'DefaultDomain')".to_string(),
        };
        let stub = format!(
            "local captured = nil\n\
             local wezterm = {{\n\
               target_triple = {triple:?},\n\
               action_callback = function(fn) return fn end,\n\
               action = {{ SpawnCommandInNewTab = function(t) return t end }},\n\
             }}\n\
             local config = {{}}\n\
             {text}\n\
             local k = config.keys[1]\n\
             assert(k.key == 'phys:N', 'got key=' .. tostring(k.key))\n\
             assert(k.mods == {expected_mods:?}, 'got mods=' .. tostring(k.mods))\n\
             local win = {{ perform_action = function(_, act, _) captured = act end }}\n\
             local pane = {{\n\
               get_domain_name = function() return {domain:?} end,\n\
               get_current_working_dir = function() return {{ file_path = {file_path:?} }} end,\n\
             }}\n\
             k.action(win, pane)\n\
             assert(#captured.args == 1)\n\
             {expect_cwd_lua}\n\
             io.write(captured.args[1])\n"
        );
        if let Some(out) = lint("lua", &["-"], &stub) {
            assert!(
                out.status.success(),
                "wezterm lua harness ({triple}/{domain}) failed: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            assert_eq!(String::from_utf8_lossy(&out.stdout), abs);
        }
    };

    if tool_exists("lua", &["-v"]) {
        run_lua(
            "x86_64-pc-windows-msvc",
            "ALT|SHIFT",
            "local",
            "/C:/work/app",
            Some("C:/work/app"),
        );
        run_lua(
            "x86_64-pc-windows-msvc",
            "ALT|SHIFT",
            "SSH:prod",
            "/home/ubuntu/app",
            None,
        );
        run_lua(
            "aarch64-apple-darwin",
            "SUPER|SHIFT",
            "local",
            "/Users/me/app",
            Some("/Users/me/app"),
        );
        run_lua(
            "aarch64-apple-darwin",
            "SUPER|SHIFT",
            "SSH:staging",
            "/srv/app",
            None,
        );
    } else {
        assert!(text.contains("phys:N"), "{text}");
        assert!(text.contains("args = { '"), "{text}");
    }

    if tool_exists("wezterm", &["--version"]) {
        let cfg_path = home.temp.path().join("wezterm-check.lua");
        let full_cfg = format!(
            "local wezterm = require 'wezterm'\n\
             local config = wezterm.config_builder()\n\
             {text}\n\
             return config\n"
        );
        std::fs::write(&cfg_path, full_cfg).unwrap();
        let out = on_path("wezterm")
            .args(["--config-file"])
            .arg(&cfg_path)
            .args(["show-keys", "--lua"])
            .output()
            .expect("run wezterm show-keys");
        assert!(
            out.status.success(),
            "wezterm show-keys failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let keys = String::from_utf8_lossy(&out.stdout);
        let lower = keys.to_ascii_lowercase();
        assert!(
            lower.contains("phys:n") && keys.contains("EmitEvent"),
            "phys:n EmitEvent missing from `wezterm show-keys --lua` without config.leader:\n{keys}"
        );
        assert!(
            keys.contains("ReloadConfiguration"),
            "default ReloadConfiguration binding should stay intact"
        );
    }
}

fn check(home: &TestHome, program: &Path) {
    let abs = path_text(program);
    for (alias, canonical) in ALIASES {
        assert_eq!(
            snippet(home, program, alias),
            snippet(home, program, canonical),
            "alias {alias} must match canonical target {canonical}"
        );
    }
    let _ = extract_bridge_bytes(home, program);

    for target in TARGETS {
        let text = snippet(home, program, target);
        assert!(
            !text.contains("{{"),
            "{target}: placeholder left in\n{text}"
        );
        let lines = code(&text);
        match target {
            "wezterm" => check_wezterm(home, &text, &abs),
            "ghostty" => {
                assert_eq!(
                    lines,
                    [
                        "keybind = alt+shift+n=text:\\x1bN",
                        "keybind = super+shift+n=text:\\x1bN"
                    ],
                    "{text}"
                );
                let example = text
                    .lines()
                    .find_map(|l| l.trim().strip_prefix("# Linux OS/WM hotkey (D-Bus IPC):"))
                    .expect("ghostty Linux IPC example comment")
                    .trim();
                let words = shlex::split(example).expect("ghostty example shlex");
                assert_eq!(words, ["ghostty", "+new-window", "-e", abs.as_str()]);
                assert!(
                    text.contains("new surface configuration")
                        && text.contains("working directory"),
                    "ghostty macOS AppleScript example missing:\n{text}"
                );
                if tool_exists("ghostty", &["--version"]) {
                    let cfg_path = home.temp.path().join("ghostty-check.conf");
                    std::fs::write(&cfg_path, &text).unwrap();
                    let out = on_path("ghostty")
                        .arg("+validate-config")
                        .arg(format!("--config-file={}", cfg_path.display()))
                        .output()
                        .expect("run ghostty +validate-config");
                    assert!(
                        out.status.success(),
                        "ghostty validate-config failed: {}{}",
                        String::from_utf8_lossy(&out.stdout),
                        String::from_utf8_lossy(&out.stderr)
                    );
                }
            }
            "kitty" => {
                assert_eq!(lines.len(), 2, "{text}");
                assert!(
                    !text.contains("ctrl+shift+r"),
                    "must not shadow kitty resize"
                );
                for (line, key) in lines.iter().zip(["alt+shift+n", "super+shift+n"]) {
                    let words = shlex::split(line).unwrap();
                    assert_eq!(
                        words,
                        [
                            "map",
                            key,
                            "launch",
                            "--type=tab",
                            "--cwd=current",
                            abs.as_str()
                        ]
                    );
                }
                if tool_exists("kitty", &["--version"]) {
                    let cfg_path = home.temp.path().join("kitty-check.conf");
                    std::fs::write(&cfg_path, &text).unwrap();
                    let py = format!(
                        "from kitty.config import load_config; opts = load_config({:?}); assert len(opts.keyboard_modes[''].keymap) > 0",
                        cfg_path.to_string_lossy()
                    );
                    let out = on_path("kitty")
                        .args(["+runpy", &py])
                        .output()
                        .expect("run kitty +runpy");
                    assert!(
                        out.status.success(),
                        "kitty load_config failed: {}{}",
                        String::from_utf8_lossy(&out.stdout),
                        String::from_utf8_lossy(&out.stderr)
                    );
                }
            }
            "alacritty" => {
                let parsed: toml::Value = toml::from_str(&text).expect("valid alacritty TOML");
                let bindings = parsed["keyboard"]["bindings"].as_array().unwrap();
                assert_eq!(bindings.len(), 2);
                for (binding, mods) in bindings.iter().zip(["Alt|Shift", "Super|Shift"]) {
                    assert_eq!(binding["key"].as_str(), Some("N"));
                    assert_eq!(binding["mods"].as_str(), Some(mods));
                    assert_eq!(binding["command"]["program"].as_str(), Some("alacritty"));
                    let args: Vec<&str> = binding["command"]["args"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_str().unwrap())
                        .collect();
                    assert_eq!(args, ["-e", abs.as_str()]);
                }
            }
            "rio" => {
                let parsed: toml::Value = toml::from_str(&text).expect("valid rio TOML");
                let keys = parsed["bindings"]["keys"].as_array().unwrap();
                assert_eq!(keys.len(), 2);
                for (key, with) in keys.iter().zip(["alt | shift", "super | shift"]) {
                    assert_eq!(key["key"].as_str(), Some("n"));
                    assert_eq!(key["with"].as_str(), Some(with));
                    assert_eq!(key["esc"].as_str(), Some("\u{001b}N"));
                }
            }
            "foot" => {
                assert!(
                    !text.contains("Control+Shift+r"),
                    "must not shadow foot search-start"
                );
                assert_eq!(
                    lines,
                    ["[text-bindings]", "\\x1bN = Mod1+Shift+n"],
                    "{text}"
                );
                if tool_exists("foot", &["--version"]) {
                    let cfg_path = home.temp.path().join("foot-check.ini");
                    std::fs::write(&cfg_path, &text).unwrap();
                    let out = on_path("foot")
                        .arg("--check-config")
                        .arg(format!("--config={}", cfg_path.display()))
                        .output()
                        .expect("run foot --check-config");
                    assert!(
                        out.status.success(),
                        "foot --check-config failed: {}{}",
                        String::from_utf8_lossy(&out.stdout),
                        String::from_utf8_lossy(&out.stderr)
                    );
                }
            }
            "wt" => {
                let json: serde_json::Value = serde_json::from_str(&text).unwrap();
                let action = &json["actions"][0];
                let binding = &json["keybindings"][0];
                assert_eq!(action["id"], "User.sessiontower");
                assert_eq!(action["name"], "sessiontower");
                assert_eq!(action["command"]["action"], "newTab");
                let line = action["command"]["commandline"].as_str().unwrap();
                let expected = if abs.contains(' ') {
                    format!("\"{abs}\"")
                } else {
                    abs.clone()
                };
                assert_eq!(line, expected);
                assert_eq!(binding["id"], "User.sessiontower");
                assert_eq!(binding["keys"], "alt+shift+n");
            }
            "tmux" => {
                assert_eq!(
                    lines,
                    [
                        "bind-key -n M-N display-popup -E -w 90% -h 90% -d '#{pane_current_path}' sessiontower --after-exit close",
                        "bind-key R display-popup -E -w 90% -h 90% -d '#{pane_current_path}' sessiontower --after-exit close"
                    ]
                );
                #[cfg(unix)]
                if tool_exists("tmux", &["-V"]) {
                    let cfg_path = home.temp.path().join("tmux-check.conf");
                    std::fs::write(&cfg_path, &text).unwrap();
                    let sock_dir = home.temp.path().file_name().unwrap().to_string_lossy();
                    let socket = format!("sessiontower-test-{}-{sock_dir}", std::process::id());
                    let out = on_path("tmux")
                        .args(["-L", &socket, "-f"])
                        .arg(&cfg_path)
                        .args([
                            "start-server",
                            ";",
                            "list-keys",
                            "-T",
                            "root",
                            "M-N",
                            ";",
                            "list-keys",
                            "-T",
                            "prefix",
                            "R",
                            ";",
                            "kill-server",
                        ])
                        .output()
                        .expect("run tmux list-keys");
                    assert!(
                        out.status.success(),
                        "tmux list-keys failed: {}",
                        String::from_utf8_lossy(&out.stderr)
                    );
                    let listed = String::from_utf8_lossy(&out.stdout);
                    assert_eq!(
                        listed.matches("display-popup").count(),
                        2,
                        "expected both root M-N and prefix R bindings:\n{listed}"
                    );
                }
            }
            "zellij" => {
                assert!(lines.contains(&r#"bind "Alt N" {"#), "{text}");
                assert!(
                    lines.contains(&r#"Run "sessiontower" "--after-exit" "close" {"#),
                    "{text}"
                );
                assert!(lines.contains(&"close_on_exit true"));
                assert_eq!(text.matches('{').count(), text.matches('}').count());
                if tool_exists("zellij", &["--version"]) {
                    let cfg_path = home.temp.path().join("zellij-check.kdl");
                    std::fs::write(&cfg_path, &text).unwrap();
                    let out = on_path("zellij")
                        .args(["--config"])
                        .arg(&cfg_path)
                        .args(["setup", "--check"])
                        .output()
                        .expect("run zellij setup --check");
                    assert!(
                        out.status.success(),
                        "zellij setup --check failed: {}{}",
                        String::from_utf8_lossy(&out.stdout),
                        String::from_utf8_lossy(&out.stderr)
                    );
                }
            }
            "zsh" | "bash" | "fish" => {
                let runs: Vec<_> = lines
                    .iter()
                    .filter(|l| l.contains("sessiontower "))
                    .collect();
                let expected_runs: Vec<&str> = if target == "zsh" {
                    vec![
                        "sessiontower --after-exit close",
                        r#"sessiontower --after-exit close <"$TTY""#,
                        "sessiontower --after-exit close </dev/tty",
                    ]
                } else {
                    vec![
                        "sessiontower --after-exit close",
                        "sessiontower --after-exit close </dev/tty",
                    ]
                };
                assert_eq!(runs, expected_runs.iter().collect::<Vec<_>>(), "{text}");
                match target {
                    "zsh" => {
                        for req in [
                            "bindkey -M emacs '^[N' sessiontower-widget",
                            "bindkey -M viins '^[N' sessiontower-widget",
                            "bindkey -M emacs '^Xr' sessiontower-widget",
                            "bindkey -M emacs '^XR' sessiontower-widget",
                            "bindkey -M viins '^Xr' sessiontower-widget",
                            "bindkey -M viins '^XR' sessiontower-widget",
                        ] {
                            assert!(lines.contains(&req), "missing `{req}` in:\n{text}");
                        }
                    }
                    "bash" => {
                        for req in [
                            r#"bind -m emacs -x '"\eN": sessiontower_widget'"#,
                            r#"bind -m vi-insert -x '"\eN": sessiontower_widget'"#,
                            r#"bind -m emacs -x '"\C-xr": sessiontower_widget'"#,
                            r#"bind -m emacs -x '"\C-xR": sessiontower_widget'"#,
                            r#"bind -m vi-insert -x '"\C-xr": sessiontower_widget'"#,
                            r#"bind -m vi-insert -x '"\C-xR": sessiontower_widget'"#,
                        ] {
                            assert!(lines.contains(&req), "missing `{req}` in:\n{text}");
                        }
                    }
                    "fish" => {
                        for req in [
                            "bind -M default alt-shift-n sessiontower_widget",
                            "bind -M insert alt-shift-n sessiontower_widget",
                            "bind -M default ctrl-x,r sessiontower_widget",
                            "bind -M default ctrl-x,shift-r sessiontower_widget",
                            "bind -M insert ctrl-x,r sessiontower_widget",
                            "bind -M insert ctrl-x,shift-r sessiontower_widget",
                            r"bind -M default \eN sessiontower_widget",
                            r"bind -M insert \eN sessiontower_widget",
                            r"bind -M default \cxr sessiontower_widget",
                            r"bind -M default \cxR sessiontower_widget",
                            r"bind -M insert \cxr sessiontower_widget",
                            r"bind -M insert \cxR sessiontower_widget",
                        ] {
                            assert!(lines.contains(&req), "missing `{req}` in:\n{text}");
                        }
                    }
                    _ => unreachable!(),
                }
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
                assert!(
                    lines.contains(&"Start-Process -NoNewWindow -Wait -WorkingDirectory $wd -FilePath 'sessiontower' -ArgumentList '--after-exit', 'close'"),
                    "{text}"
                );
                assert!(text.contains("'Alt+N'"), "{text}");
                assert!(
                    !text.contains("'Ctrl+x,r'"),
                    "pwsh snippet must not clobber Windows mode Ctrl+X Cut"
                );
                let parse = "$e = $null; [void][System.Management.Automation.Language.Parser]::ParseInput([Console]::In.ReadToEnd(), [ref]$null, [ref]$e); if ($e.Count) { $e; exit 1 }";
                if let Some(out) = lint("pwsh", &["-NoProfile", "-Command", parse], &text) {
                    assert!(
                        out.status.success(),
                        "{}",
                        String::from_utf8_lossy(&out.stdout)
                    );
                    // Substantive PSReadLine verification: confirm Alt+N binds across all three
                    // edit modes and Windows mode's Ctrl+x (Cut) remains intact.
                    let script_path = home.temp.path().join("pwsh-collision-check.ps1");
                    std::fs::write(&script_path, &text).unwrap();
                    let verify_cmd = format!(
                        "Import-Module PSReadLine; \
                         foreach ($m in 'Windows','Emacs','Vi') {{ \
                           Set-PSReadLineOption -EditMode $m; \
                           . '{}'; \
                           $st = Get-PSReadLineKeyHandler -Bound | Where-Object {{ $_.Key -eq 'Alt+N' -and $_.Function -eq 'sessiontower' }}; \
                           if (-not $st) {{ Write-Error \"Alt+N missing in $m mode\"; exit 1 }}; \
                           if ($m -eq 'Windows') {{ \
                             $cut = Get-PSReadLineKeyHandler -Bound | Where-Object {{ $_.Key -eq 'Ctrl+x' -and $_.Function -eq 'Cut' }}; \
                             if (-not $cut) {{ Write-Error 'Windows mode Ctrl+x Cut was clobbered!'; exit 1 }} \
                           }} \
                         }}",
                        script_path.display()
                    );
                    let out = on_path("pwsh")
                        .args(["-NoProfile", "-Command", &verify_cmd])
                        .output()
                        .expect("run pwsh collision check");
                    assert!(
                        out.status.success(),
                        "pwsh PSReadLine verification failed: {}{}",
                        String::from_utf8_lossy(&out.stdout),
                        String::from_utf8_lossy(&out.stderr)
                    );
                }
            }
            "nushell" => {
                for req in [
                    "$env.config.keybindings ++=",
                    "modifier: alt_shift",
                    "keycode: char_n",
                    "modifier: control",
                    "keycode: char_o",
                    "mode: [emacs vi_normal vi_insert]",
                    "send: executehostcommand",
                    r#"cmd: "sessiontower --after-exit close""#,
                ] {
                    assert!(text.contains(req), "missing `{req}` in:\n{text}");
                }
                if tool_exists("nu", &["--version"]) {
                    let check_cmd = format!(
                        "$env.config = ($env.config? | default {{ keybindings: [] }}); {text}"
                    );
                    let out = on_path("nu")
                        .args(["--commands", &check_cmd])
                        .output()
                        .expect("run nu --commands");
                    assert!(
                        out.status.success(),
                        "nu failed: {}",
                        String::from_utf8_lossy(&out.stderr)
                    );
                }
            }
            "elvish" => {
                for req in [
                    "edit:insert:binding[Alt-N]",
                    "edit:insert:binding[Ctrl-O]",
                    "sessiontower --after-exit close",
                    "edit:redraw &full=$true",
                ] {
                    assert!(text.contains(req), "missing `{req}` in:\n{text}");
                }
            }
            "xonsh" => {
                let python = working_python().expect("working python for xonsh verification");
                let harness = r#"
import ast, sys, types

src = sys.stdin.read()
ast.parse(src)

# If real prompt_toolkit is installed, validate actual KeyBindings registration too.
try:
    from prompt_toolkit.key_binding import KeyBindings as RealKeyBindings
    class RealCheckEvents:
        def on_ptk_create(self, fn):
            self.handler = fn
            return fn
    real_events = RealCheckEvents()
    exec(compile(src, "xonsh.xsh", "exec"), {"events": real_events})
    real_kb = RealKeyBindings()
    real_events.handler(real_kb)
    assert len(real_kb.bindings) == 3, f"expected 3 real ptk bindings, got {len(real_kb.bindings)}"
except ImportError:
    pass

registered = []
executed = []
ran_in_terminal = []

class FakeEvents:
    def on_ptk_create(self, fn):
        self.handler = fn
        return fn

class FakeBindings:
    def add(self, *keys):
        def decorator(fn):
            registered.append((keys, fn))
            return fn
        return decorator

def fake_run_in_terminal(fn):
    ran_in_terminal.append(True)
    fn()

def fake_subprocess_run(cmd, check=False):
    executed.append((cmd, check))

ptk_mod = types.ModuleType("prompt_toolkit.application.run_in_terminal")
ptk_mod.run_in_terminal = fake_run_in_terminal
sub_mod = types.ModuleType("subprocess")
sub_mod.run = fake_subprocess_run

sys.modules["prompt_toolkit"] = types.ModuleType("prompt_toolkit")
sys.modules["prompt_toolkit.application"] = types.ModuleType("prompt_toolkit.application")
sys.modules["prompt_toolkit.application.run_in_terminal"] = ptk_mod
sys.modules["subprocess"] = sub_mod

events = FakeEvents()
ns = {"events": events}
exec(compile(src, "xonsh.xsh", "exec"), ns)

bindings = FakeBindings()
events.handler(bindings)
keys = [k for k, _ in registered]
assert keys == [("escape", "N"), ("c-x", "r"), ("c-x", "R")], f"unexpected keys: {keys}"
registered[0][1](None)
assert ran_in_terminal == [True]
assert executed == [(["sessiontower", "--after-exit", "close"], False)], f"unexpected exec: {executed}"
"#;
                let out = lint(python, &["-c", harness], &text).expect("run python harness");
                assert!(
                    out.status.success(),
                    "xonsh python harness failed: {}",
                    String::from_utf8_lossy(&out.stderr)
                );
            }
            "clink" => {
                let harness = format!(
                    "local bindings = {{}}\n\
                     local executed = {{}}\n\
                     local refreshed = 0\n\
                     rl = {{ setbinding = function(k, v) bindings[k] = v end }}\n\
                     os = {{ execute = function(cmd) table.insert(executed, cmd) end }}\n\
                     {text}\n\
                     assert(bindings['\\\\eN'] == '\"luafunc:sessiontower_widget\"', tostring(bindings['\\\\eN']))\n\
                     assert(bindings['\\\\C-xr'] == '\"luafunc:sessiontower_widget\"', tostring(bindings['\\\\C-xr']))\n\
                     assert(bindings['\\\\C-xR'] == '\"luafunc:sessiontower_widget\"', tostring(bindings['\\\\C-xR']))\n\
                     sessiontower_widget({{ refreshline = function() refreshed = refreshed + 1 end }})\n\
                     assert(#executed == 1 and executed[1] == 'sessiontower --after-exit close')\n\
                     assert(refreshed == 1)\n"
                );
                if let Some(out) = lint("lua", &["-"], &harness) {
                    assert!(
                        out.status.success(),
                        "clink lua harness failed: {}",
                        String::from_utf8_lossy(&out.stderr)
                    );
                } else {
                    assert!(text.contains(r"rl.setbinding([[\eN]]"), "{text}");
                    assert!(text.contains(r"rl.setbinding([[\C-xr]]"), "{text}");
                    assert!(text.contains(r"rl.setbinding([[\C-xR]]"), "{text}");
                    assert!(text.contains("sessiontower --after-exit close"), "{text}");
                    assert!(text.contains("refreshline"), "{text}");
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

// --- Live PTY Hotkey E2E Helpers ---

/// Seeds 5 realistic sessions across Claude Code (3) and Codex (2) with English and Korean titles,
/// multiple turns, and multiple project folders so live PTY tests exercise real multi-agent lists.
fn seed_sessions(home: &TestHome) {
    let cwd = home.temp.path();
    let claude_dir = cwd.join("claude/projects/slot");
    std::fs::create_dir_all(&claude_dir).expect("mkdir claude");

    let write_claude = |id: &str, title: &str, folder: &Path, ts_min: u32, prompt: &str| {
        let lines = [
            json!({"type": "custom-title", "customTitle": title}).to_string(),
            json!({
                "type": "user",
                "cwd": folder,
                "timestamp": format!("2026-12-30T12:{ts_min:02}:00.000Z"),
                "message": {"content": prompt}
            })
            .to_string(),
            json!({
                "type": "assistant",
                "timestamp": format!("2026-12-30T12:{ts_min:02}:10.000Z"),
                "message": {"content": [{"type": "text", "text": format!("Reply for {title}")}]}
            })
            .to_string(),
            json!({
                "type": "user",
                "cwd": folder,
                "timestamp": format!("2026-12-30T12:{ts_min:02}:20.000Z"),
                "message": {"content": "follow-up verification turn"}
            })
            .to_string(),
            json!({
                "type": "assistant",
                "timestamp": format!("2026-12-30T12:{ts_min:02}:30.000Z"),
                "message": {"content": [{"type": "text", "text": "confirmed second turn"}]}
            })
            .to_string(),
        ];
        std::fs::write(
            claude_dir.join(format!("{id}.jsonl")),
            format!("{}\n", lines.join("\n")),
        )
        .expect("write claude session");
    };

    let api_dir = cwd.join("api-server");
    let cli_dir = cwd.join("cli-tools");
    let web_dir = cwd.join("web-app");
    let _ = std::fs::create_dir_all(&api_dir);
    let _ = std::fs::create_dir_all(&cli_dir);
    let _ = std::fs::create_dir_all(&web_dir);

    write_claude(
        "integrate-pty-001",
        "Integrate PTY Session",
        cwd,
        50,
        "verify live terminal hotkey launch",
    );
    write_claude(
        "integrate-pty-003",
        "한글 제목 세션 검증 테스트",
        &api_dir,
        30,
        "한글 검색과 미리보기 확인",
    );
    write_claude(
        "integrate-pty-005",
        "WezTerm Hotkey Refactor",
        &cli_dir,
        10,
        "refactor phys:N keymap",
    );

    let codex_dir = cwd.join("codex/sessions/2026/12/30");
    std::fs::create_dir_all(&codex_dir).expect("mkdir codex");
    let codex_id_2 = "019b0000-0000-7000-8000-000000000002";
    let codex_id_4 = "019b0000-0000-7000-8000-000000000004";
    let codex_index = [
        json!({"id": codex_id_2, "thread_name": "Codex API Migration Plan"}).to_string(),
        json!({"id": codex_id_4, "thread_name": "Docker PTY Verification"}).to_string(),
    ];
    std::fs::write(
        cwd.join("codex/session_index.jsonl"),
        format!("{}\n", codex_index.join("\n")),
    )
    .expect("write codex index");

    let write_codex = |id: &str, folder: &Path, ts_min: u32, prompt: &str, reply: &str| {
        let lines = [
            json!({
                "timestamp": format!("2026-12-30T12:{ts_min:02}:00.000Z"),
                "type": "session_meta",
                "payload": {"id": id, "cwd": folder}
            })
            .to_string(),
            json!({
                "timestamp": format!("2026-12-30T12:{ts_min:02}:10.000Z"),
                "type": "response_item",
                "payload": {
                    "type": "message",
                    "role": "user",
                    "content": [{"type": "input_text", "text": prompt}]
                }
            })
            .to_string(),
            json!({
                "timestamp": format!("2026-12-30T12:{ts_min:02}:20.000Z"),
                "type": "response_item",
                "payload": {
                    "type": "message",
                    "role": "assistant",
                    "content": [{"type": "output_text", "text": reply}]
                }
            })
            .to_string(),
        ];
        std::fs::write(
            codex_dir.join(format!("rollout-2026-12-30T12-{ts_min:02}-00-{id}.jsonl")),
            format!("{}\n", lines.join("\n")),
        )
        .expect("write codex session");
    };

    write_codex(
        codex_id_2,
        cwd,
        40,
        "migrate auth handler to v2",
        "migration steps verified",
    );
    write_codex(
        codex_id_4,
        &web_dir,
        20,
        "run docker integration tests",
        "all containers green",
    );
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

struct ShellPtyState {
    parser: vt100::Parser,
    raw: Vec<u8>,
    eof: bool,
    dsr_scanned: usize,
}

struct ShellPty {
    master: Option<Box<dyn portable_pty::MasterPty + Send>>,
    writer: Option<Arc<Mutex<Box<dyn Write + Send>>>>,
    shared: Arc<(Mutex<ShellPtyState>, Condvar)>,
    child: Option<Box<dyn portable_pty::Child + Send + Sync>>,
    reader_thread: Option<thread::JoinHandle<()>>,
}

impl ShellPty {
    fn spawn(home: &TestHome, program: &str, args: &[&str]) -> Self {
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: 30,
                cols: 100,
                pixel_width: 0,
                pixel_height: 0,
            })
            .expect("openpty");

        let bin = PathBuf::from(env!("CARGO_BIN_EXE_sessiontower"));
        let bin_dir = bin.parent().expect("bin parent");
        let existing_path = std::env::var_os("PATH").unwrap_or_default();
        let mut paths = vec![bin_dir.to_path_buf()];
        paths.extend(std::env::split_paths(&existing_path));
        let joined_path = std::env::join_paths(paths).expect("join PATH");

        let path = home.temp.path();
        let mut cmd = CommandBuilder::new(program);
        cmd.cwd(path);
        for arg in args {
            cmd.arg(arg);
        }
        cmd.env("PATH", joined_path);
        cmd.env("HOME", path);
        cmd.env("USERPROFILE", path);
        cmd.env("APPDATA", path.join("roaming"));
        cmd.env("LOCALAPPDATA", path.join("local"));
        cmd.env("XDG_CONFIG_HOME", path.join("xdg-config"));
        cmd.env("XDG_CACHE_HOME", path.join("cache"));
        cmd.env("XDG_STATE_HOME", path.join("state"));
        cmd.env("SESSIONTOWER_CONFIG", path.join("config.toml"));
        cmd.env("CLAUDE_CONFIG_DIR", path.join("claude"));
        cmd.env("CODEX_HOME", path.join("codex"));
        cmd.env("TZ", "UTC0");
        cmd.env("TERM", "xterm-256color");

        let child = pair.slave.spawn_command(cmd).expect("spawn shell in pty");
        drop(pair.slave);

        let mut reader = pair.master.try_clone_reader().expect("clone reader");
        let writer = Arc::new(Mutex::new(pair.master.take_writer().expect("take writer")));
        let shared = Arc::new((
            Mutex::new(ShellPtyState {
                parser: vt100::Parser::new(30, 100, 0),
                raw: Vec::new(),
                eof: false,
                dsr_scanned: 0,
            }),
            Condvar::new(),
        ));
        let shared_bg = Arc::clone(&shared);
        let writer_bg = Arc::downgrade(&writer);

        let reader_thread = thread::spawn(move || {
            let mut buf = [0u8; 4096];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => {
                        let (lock, cvar) = &*shared_bg;
                        let mut st = lock.lock().unwrap_or_else(|e| e.into_inner());
                        st.eof = true;
                        cvar.notify_all();
                        break;
                    }
                    Ok(n) => {
                        let mut dsr_count = 0usize;
                        {
                            let (lock, cvar) = &*shared_bg;
                            let mut st = lock.lock().unwrap_or_else(|e| e.into_inner());
                            let old_scanned = st.dsr_scanned;
                            st.raw.extend_from_slice(&buf[..n]);
                            st.parser.process(&buf[..n]);
                            let scan_start = old_scanned.saturating_sub(3);
                            let mut off = 0;
                            while let Some(pos) =
                                find_bytes(&st.raw[scan_start + off..], b"\x1b[6n")
                            {
                                let end_pos = scan_start + off + pos + 4;
                                if end_pos > old_scanned {
                                    dsr_count += 1;
                                }
                                off += pos + 4;
                            }
                            st.dsr_scanned = st.raw.len();
                            cvar.notify_all();
                        }
                        if dsr_count > 0
                            && let Some(w_arc) = writer_bg.upgrade()
                            && let Ok(mut w) = w_arc.lock()
                        {
                            for _ in 0..dsr_count {
                                let _ = w.write_all(b"\x1b[1;1R");
                            }
                            let _ = w.flush();
                        }
                    }
                }
            }
        });

        Self {
            master: Some(pair.master),
            writer: Some(writer),
            shared,
            child: Some(child),
            reader_thread: Some(reader_thread),
        }
    }

    fn send(&self, bytes: &[u8]) {
        let mut w = self
            .writer
            .as_ref()
            .expect("writer present")
            .lock()
            .expect("writer lock");
        w.write_all(bytes).expect("write pty");
        w.flush().expect("flush pty");
    }

    fn raw_count(&self, needle: &[u8]) -> usize {
        let (lock, _) = &*self.shared;
        let st = lock.lock().expect("pty lock");
        st.raw
            .windows(needle.len())
            .filter(|w| *w == needle)
            .count()
    }

    fn wait_for_tui_ready(&self, before_paste_count: usize, label: &str, title: &str) {
        let deadline = Instant::now() + Duration::from_secs(10);
        let (lock, cvar) = &*self.shared;
        let mut st = lock.lock().expect("pty lock");
        loop {
            let paste_count = st
                .raw
                .windows(b"\x1b[?2004h".len())
                .filter(|w| *w == b"\x1b[?2004h")
                .count();
            let c = st.parser.screen().contents();
            if paste_count > before_paste_count && c.contains(title) && c.contains("All 5") {
                return;
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() || st.eof {
                let raw_tail = String::from_utf8_lossy(&st.raw[st.raw.len().saturating_sub(400)..]);
                panic!(
                    "timed out waiting for {label} (eof={}, paste_count={paste_count}/{before_paste_count}); raw_tail={raw_tail:?}; screen:\n{c}",
                    st.eof
                );
            }
            let (next, _) = cvar.wait_timeout(st, remaining).expect("condvar wait");
            st = next;
        }
    }

    fn wait_until<F>(&self, timeout: Duration, label: &str, mut pred: F)
    where
        F: FnMut(&vt100::Screen) -> bool,
    {
        let deadline = Instant::now() + timeout;
        let (lock, cvar) = &*self.shared;
        let mut st = lock.lock().expect("pty lock");
        loop {
            if pred(st.parser.screen()) {
                return;
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() || st.eof {
                let raw_tail = String::from_utf8_lossy(&st.raw[st.raw.len().saturating_sub(400)..]);
                panic!(
                    "timed out waiting for {label} (eof={}); raw_tail={raw_tail:?}; screen:\n{}",
                    st.eof,
                    st.parser.screen().contents()
                );
            }
            let (next, _) = cvar.wait_timeout(st, remaining).expect("condvar wait");
            st = next;
        }
    }

    fn close(mut self) {
        let deadline = Instant::now() + Duration::from_secs(5);
        let child = self.child.as_mut().expect("child present");
        loop {
            if child.try_wait().expect("try_wait").is_some() {
                self.child.take();
                break;
            }
            if Instant::now() >= deadline {
                panic!("shell process did not exit within 5s");
            }
            thread::sleep(Duration::from_millis(20));
        }
        // Drop writer and master before joining so Windows ConPTY closes the read pipe.
        self.writer.take();
        self.master.take();
        if let Some(handle) = self.reader_thread.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for ShellPty {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        // Drop writer and master before joining so Windows ConPTY closes the read pipe.
        self.writer.take();
        self.master.take();
        if let Some(handle) = self.reader_thread.take() {
            let _ = handle.join();
        }
    }
}

#[test]
fn pty_pwsh_key_widget_opens_tui_and_returns_to_prompt() {
    if !tool_exists("pwsh", &["-NoProfile", "-Command", "exit 0"]) {
        eprintln!("pwsh not installed; skipping PTY E2E test");
        return;
    }

    let home = TestHome::new();
    let first_title = "Integrate PTY Session";
    let second_title = "Codex API Migration Plan";
    seed_sessions(&home);

    let bin = PathBuf::from(env!("CARGO_BIN_EXE_sessiontower"));
    let bridge_bytes = extract_bridge_bytes(&home, &bin);
    let script = snippet(&home, &bin, "pwsh");
    let script_path = home.temp.path().join("integrate_pwsh.ps1");
    std::fs::write(&script_path, script).unwrap();
    let bootstrap_path = home.temp.path().join("bootstrap_pwsh.ps1");
    std::fs::write(
        &bootstrap_path,
        format!(
            "Import-Module PSReadLine\n. '{}'\nWrite-Output ('WIDGET' + '_READY')\n",
            script_path.display()
        ),
    )
    .unwrap();
    let bootstrap_arg = bootstrap_path.to_string_lossy().into_owned();

    let pty = ShellPty::spawn(
        &home,
        "pwsh",
        &["-NoLogo", "-NoProfile", "-NoExit", "-File", &bootstrap_arg],
    );
    pty.wait_until(Duration::from_secs(10), "WIDGET_READY and prompt", |s| {
        let c = s.contents();
        c.contains("WIDGET_READY") && c.contains("PS ")
    });
    // Wait briefly so PSReadLine finishes entering ReadKey on Unix and Windows ConPTY.
    thread::sleep(Duration::from_millis(200));

    // Send the exact Alt+Shift+N bridge bytes parsed from Ghostty/Rio/foot (\x1bN).
    let before = pty.raw_count(b"\x1b[?2004h");
    pty.send(&bridge_bytes);

    pty.wait_for_tui_ready(before, "multi-agent TUI list", first_title);
    pty.wait_until(Duration::from_secs(5), "agent counts", |s| {
        let c = s.contents();
        c.contains("Claude 3") && c.contains("Codex 2")
    });
    // Navigate down to verify interactive movement across multi-agent sessions.
    pty.send(b"\x1b[B");
    pty.wait_until(Duration::from_secs(5), "second session preview", |s| {
        s.contents().contains(second_title)
    });

    pty.send(b"\x03");
    pty.wait_until(Duration::from_secs(5), "TUI exit", |s| {
        !s.contents().contains("All 5")
    });

    thread::sleep(Duration::from_millis(100));
    pty.send(b"Write-Output ('AFTER_PWSH' + '_WIDGET_OK')");
    thread::sleep(Duration::from_millis(50));
    pty.send(b"\r");
    pty.wait_until(Duration::from_secs(10), "AFTER_PWSH_WIDGET_OK", |s| {
        s.contents().contains("AFTER_PWSH_WIDGET_OK")
    });

    pty.send(b"exit");
    thread::sleep(Duration::from_millis(50));
    pty.send(b"\r");
    pty.close();
}

#[cfg(unix)]
#[test]
fn pty_unix_shell_widgets_open_tui_and_return_to_prompt() {
    let shells: [(&str, &[&str]); 3] = [
        ("bash", &["--norc", "--noprofile", "-i"]),
        ("zsh", &["-f", "-i"]),
        ("fish", &["--no-config", "-i"]),
    ];

    let bin = PathBuf::from(env!("CARGO_BIN_EXE_sessiontower"));
    let first_title = "Integrate PTY Session";
    let second_title = "Codex API Migration Plan";

    for (shell, args) in shells {
        if !shell_runs(shell) {
            continue;
        }
        let home = TestHome::new();
        seed_sessions(&home);

        let bridge_bytes = extract_bridge_bytes(&home, &bin);
        let script = snippet(&home, &bin, shell);
        let script_path = home.temp.path().join(format!("integrate_{shell}.sh"));
        std::fs::write(&script_path, script).unwrap();

        let pty = ShellPty::spawn(&home, shell, args);
        let ready = format!("READY_{shell}");
        let after = format!("AFTER_{shell}_WIDGET_OK");
        let load_cmd = format!(
            "source '{}'; echo 'READY''_'{shell}\r",
            script_path.display()
        );
        pty.send(load_cmd.as_bytes());
        pty.wait_until(Duration::from_secs(10), &ready, |s| {
            s.contents().contains(&ready)
        });
        thread::sleep(Duration::from_millis(120));

        // 1) Test the exact Alt+Shift+N bridge bytes parsed from Ghostty/Rio/foot (\x1bN).
        let before = pty.raw_count(b"\x1b[?2004h");
        pty.send(&bridge_bytes);
        pty.wait_for_tui_ready(before, "TUI via Alt+Shift+N", first_title);
        pty.send(b"\x1b[B");
        pty.wait_until(
            Duration::from_secs(5),
            "second session via Alt+Shift+N",
            |s| s.contents().contains(second_title),
        );
        pty.send(b"\x03");
        pty.wait_until(Duration::from_secs(5), "TUI exit after Alt+Shift+N", |s| {
            !s.contents().contains("All 5")
        });
        thread::sleep(Duration::from_millis(150));

        // 2) Test the macOS-safe Ctrl+X, r chord fallback.
        let before = pty.raw_count(b"\x1b[?2004h");
        pty.send(b"\x18");
        thread::sleep(Duration::from_millis(40));
        pty.send(b"r");
        pty.wait_for_tui_ready(before, "TUI via Ctrl+X r", first_title);
        pty.send(b"\x03");
        pty.wait_until(Duration::from_secs(5), "TUI exit after Ctrl+X r", |s| {
            !s.contents().contains("All 5")
        });

        pty.send(format!("echo 'AFTER_'{shell}'_WIDGET_OK'\r").as_bytes());
        pty.wait_until(Duration::from_secs(10), &after, |s| {
            s.contents().contains(&after)
        });

        pty.send(b"exit\r");
        pty.close();
        eprintln!("PTY E2E OK: {shell} (Alt+Shift+N bridge + Ctrl+X r)");
    }

    // 3) Live Nushell PTY test (Alt+Shift+N bridge + Ctrl+O fallback).
    if tool_exists("nu", &["--version"]) {
        let home = TestHome::new();
        seed_sessions(&home);
        let bridge_bytes = extract_bridge_bytes(&home, &bin);
        let nu_cfg = home.temp.path().join("config.nu");
        std::fs::write(&nu_cfg, snippet(&home, &bin, "nushell")).unwrap();

        let cfg_str = nu_cfg.to_string_lossy().into_owned();
        let pty = ShellPty::spawn(&home, "nu", &["--no-std-lib", "--config", &cfg_str]);
        pty.send(b"print ('READY' + '_nu')\r");
        pty.wait_until(Duration::from_secs(10), "READY_nu", |s| {
            s.contents().contains("READY_nu")
        });
        thread::sleep(Duration::from_millis(150));

        let before = pty.raw_count(b"\x1b[?2004h");
        pty.send(&bridge_bytes);
        pty.wait_for_tui_ready(before, "nu TUI via Alt+Shift+N", first_title);
        pty.send(b"\x03");
        pty.wait_until(Duration::from_secs(5), "nu TUI exit", |s| {
            !s.contents().contains("All 5")
        });
        thread::sleep(Duration::from_millis(150));

        let before = pty.raw_count(b"\x1b[?2004h");
        pty.send(b"\x0f");
        pty.wait_for_tui_ready(before, "nu TUI via Ctrl+O", first_title);
        pty.send(b"\x03");
        pty.wait_until(Duration::from_secs(5), "nu TUI exit after Ctrl+O", |s| {
            !s.contents().contains("All 5")
        });

        pty.send(b"print ('AFTER_nu' + '_WIDGET_OK')\r");
        pty.wait_until(Duration::from_secs(10), "AFTER_nu_WIDGET_OK", |s| {
            s.contents().contains("AFTER_nu_WIDGET_OK")
        });
        pty.send(b"exit\r");
        pty.close();
        eprintln!("PTY E2E OK: nushell (Alt+Shift+N bridge + Ctrl+O)");
    }

    // 4) Live Elvish PTY test (Alt+Shift+N bridge + Ctrl+O fallback).
    if tool_exists("elvish", &["-version"]) {
        let home = TestHome::new();
        seed_sessions(&home);
        let bridge_bytes = extract_bridge_bytes(&home, &bin);
        let elv_dir = home.temp.path().join("xdg-config/elvish");
        std::fs::create_dir_all(&elv_dir).unwrap();
        std::fs::write(elv_dir.join("rc.elv"), snippet(&home, &bin, "elvish")).unwrap();

        let pty = ShellPty::spawn(&home, "elvish", &[]);
        pty.send(b"echo READY''_elvish\r");
        pty.wait_until(Duration::from_secs(10), "READY_elvish", |s| {
            s.contents().contains("READY_elvish")
        });
        thread::sleep(Duration::from_millis(150));

        let before = pty.raw_count(b"\x1b[?2004h");
        pty.send(&bridge_bytes);
        pty.wait_for_tui_ready(before, "elvish TUI via Alt+Shift+N", first_title);
        pty.send(b"\x03");
        pty.wait_until(Duration::from_secs(5), "elvish TUI exit", |s| {
            !s.contents().contains("All 5")
        });
        thread::sleep(Duration::from_millis(150));

        let before = pty.raw_count(b"\x1b[?2004h");
        pty.send(b"\x0f");
        pty.wait_for_tui_ready(before, "elvish TUI via Ctrl+O", first_title);
        pty.send(b"\x03");
        pty.wait_until(
            Duration::from_secs(5),
            "elvish TUI exit after Ctrl+O",
            |s| !s.contents().contains("All 5"),
        );

        pty.send(b"echo AFTER_elvish''_WIDGET_OK\r");
        pty.wait_until(Duration::from_secs(10), "AFTER_elvish_WIDGET_OK", |s| {
            s.contents().contains("AFTER_elvish_WIDGET_OK")
        });
        pty.send(b"exit\r");
        pty.close();
        eprintln!("PTY E2E OK: elvish (Alt+Shift+N bridge + Ctrl+O)");
    }
}
