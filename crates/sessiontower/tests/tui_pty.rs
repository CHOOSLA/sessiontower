//! Layer 2 blackbox E2E tests: spawn the real compiled `sessiontower` binary inside an OS
//! pseudo-terminal (Windows ConPTY / Unix PTY), parse output through `vt100`, inject real
//! ANSI keys, OSC 11 replies, live resizes, and (where the PTY translates them) SGR mouse
//! packets, and verify end-to-end exit and relay behavior.

mod common;

use common::TestHome;
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use serde_json::json;
use sessiontower_core::{
    state::{Background, LaunchStats, TerminalKey, TerminalTheme},
    text::timestamp,
};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    sync::{Arc, Condvar, Mutex},
    thread,
    time::{Duration, Instant},
};

struct PtyState {
    parser: vt100::Parser,
    raw: Vec<u8>,
    eof: bool,
    osc_replied: bool,
    dsr_scanned: usize,
}

struct PtyHarness {
    master: Option<Box<dyn MasterPty + Send>>,
    writer: Option<Arc<Mutex<Box<dyn Write + Send>>>>,
    shared: Arc<(Mutex<PtyState>, Condvar)>,
    child: Option<Box<dyn Child + Send + Sync>>,
    reader_thread: Option<thread::JoinHandle<()>>,
}

impl PtyHarness {
    fn spawn(
        home: &TestHome,
        cols: u16,
        rows: u16,
        args: &[&str],
        extra_env: &[(&str, &str)],
        osc_reply: Option<Vec<u8>>,
    ) -> Self {
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .expect("openpty");

        let path = home.temp.path();
        let mut cmd = CommandBuilder::new(assert_cmd::cargo::cargo_bin!("sessiontower"));
        cmd.cwd(path);
        for arg in args {
            cmd.arg(arg);
        }
        cmd.env("HOME", path);
        cmd.env("USERPROFILE", path);
        cmd.env("APPDATA", path.join("roaming"));
        cmd.env("LOCALAPPDATA", path.join("local"));
        cmd.env("XDG_CACHE_HOME", path.join("cache"));
        cmd.env("XDG_STATE_HOME", path.join("state"));
        cmd.env("SESSIONTOWER_CONFIG", path.join("config.toml"));
        cmd.env("CLAUDE_CONFIG_DIR", path.join("claude"));
        cmd.env("CODEX_HOME", path.join("codex"));
        cmd.env("TZ", "UTC0");
        cmd.env("TERM", "xterm-256color");
        cmd.env("TERM_PROGRAM", "SessionTowerPtyTest");
        cmd.env_remove("NO_COLOR");
        cmd.env_remove("COLORFGBG");
        for (k, v) in extra_env {
            cmd.env(k, v);
        }

        let child = pair.slave.spawn_command(cmd).expect("spawn in pty");
        // Drop slave in parent immediately so Windows ConPTY sends EOF when the child exits.
        drop(pair.slave);

        let mut reader = pair.master.try_clone_reader().expect("clone pty reader");
        let writer = Arc::new(Mutex::new(pair.master.take_writer().expect("pty writer")));
        let shared = Arc::new((
            Mutex::new(PtyState {
                parser: vt100::Parser::new(rows, cols, 0),
                raw: Vec::new(),
                eof: false,
                osc_replied: false,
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
                        let mut reply_now = None;
                        {
                            let (lock, cvar) = &*shared_bg;
                            let mut st = lock.lock().unwrap_or_else(|e| e.into_inner());
                            let old_dsr_scanned = st.dsr_scanned;
                            st.raw.extend_from_slice(&buf[..n]);
                            st.parser.process(&buf[..n]);
                            // Answer Windows Server 2022 ConPTY startup DSR (\x1b[6n) immediately.
                            let scan_start = old_dsr_scanned.saturating_sub(3);
                            let mut off = 0;
                            while let Some(pos) =
                                find_bytes(&st.raw[scan_start + off..], b"\x1b[6n")
                            {
                                let end_pos = scan_start + off + pos + 4;
                                if end_pos > old_dsr_scanned {
                                    dsr_count += 1;
                                }
                                off += pos + 4;
                            }
                            st.dsr_scanned = st.raw.len();
                            if let Some(ref reply) = osc_reply
                                && !st.osc_replied
                                && contains_bytes(&st.raw, b"\x1b]11;?")
                            {
                                st.osc_replied = true;
                                reply_now = Some(reply.clone());
                            }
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
                        if let Some(reply) = reply_now
                            && let Some(w_arc) = writer_bg.upgrade()
                            && let Ok(mut w) = w_arc.lock()
                        {
                            // Yield briefly so synthetic PTY replies do not race console setup.
                            thread::sleep(Duration::from_millis(15));
                            let _ = w.write_all(&reply);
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

    fn resize(&self, cols: u16, rows: u16) {
        self.master
            .as_ref()
            .expect("master present")
            .resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .expect("resize pty");
        let (lock, cvar) = &*self.shared;
        let mut st = lock.lock().expect("pty lock");
        st.parser.screen_mut().set_size(rows, cols);
        cvar.notify_all();
    }

    fn wait_until<F>(&self, timeout: Duration, mut pred: F)
    where
        F: FnMut(&vt100::Screen, &[u8]) -> bool,
    {
        let deadline = Instant::now() + timeout;
        let (lock, cvar) = &*self.shared;
        let mut st = lock.lock().expect("pty lock");
        loop {
            if pred(st.parser.screen(), &st.raw) {
                return;
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() || st.eof {
                let contents = st.parser.screen().contents();
                let raw_tail = String::from_utf8_lossy(&st.raw[st.raw.len().saturating_sub(400)..])
                    .into_owned();
                panic!(
                    "PTY wait timed out (eof={})\n--- screen ---\n{contents}\n--- raw tail ---\n{raw_tail:?}",
                    st.eof
                );
            }
            let (next, _) = cvar.wait_timeout(st, remaining).expect("condvar wait");
            st = next;
        }
    }

    fn wait_exit(&mut self, timeout: Duration) -> u32 {
        let deadline = Instant::now() + timeout;
        let child = self.child.as_mut().expect("child present");
        loop {
            if let Some(status) = child.try_wait().expect("try_wait") {
                self.child.take();
                // Closing writer + master lets Windows ConPTY deliver final bytes and EOF.
                self.writer.take();
                self.master.take();
                let (lock, cvar) = &*self.shared;
                let mut st = lock.lock().expect("pty lock");
                let drain_end = Instant::now() + Duration::from_secs(2);
                while !st.eof && Instant::now() < drain_end {
                    let left = drain_end.saturating_duration_since(Instant::now());
                    let (next, _) = cvar.wait_timeout(st, left).expect("drain wait");
                    st = next;
                }
                return status.exit_code();
            }
            if Instant::now() >= deadline {
                panic!("child process did not exit within {timeout:?}");
            }
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn raw_contains(&self, needle: &[u8]) -> bool {
        let (lock, _) = &*self.shared;
        let st = lock.lock().expect("pty lock");
        contains_bytes(&st.raw, needle)
    }

    fn raw_tail(&self, n: usize) -> String {
        let (lock, _) = &*self.shared;
        let st = lock.lock().expect("pty lock");
        String::from_utf8_lossy(&st.raw[st.raw.len().saturating_sub(n)..]).into_owned()
    }
}

impl Drop for PtyHarness {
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

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_millis() as i64
}

fn iso(ms: i64) -> String {
    timestamp(Some(ms)).expect("iso")
}

fn seed_claude_markdown_session(home: &TestHome, cwd: &Path, id: &str, title: &str) {
    let dir = home.temp.path().join("claude/projects/slot");
    fs::create_dir_all(&dir).expect("mkdir claude");
    let now = now_ms();
    let mut lines = Vec::new();
    lines.push(json!({"type": "custom-title", "customTitle": title}).to_string());
    for i in 0..15 {
        if i % 2 == 0 {
            lines.push(
                json!({
                    "type": "user",
                    "cwd": cwd,
                    "timestamp": iso(now - (40 - i) * 60_000),
                    "message": {"content": format!("prev question {i}")}
                })
                .to_string(),
            );
        } else {
            lines.push(
                json!({
                    "type": "assistant",
                    "timestamp": iso(now - (40 - i) * 60_000),
                    "message": {"content": [{"type": "text", "text": format!("prev reply {i}")}]}
                })
                .to_string(),
            );
        }
    }
    let markers: String = (0..170)
        .map(|n| format!("L{n:03} pty scroll check line padding"))
        .collect::<Vec<_>>()
        .join("\n");
    lines.push(
        json!({
            "type": "assistant",
            "timestamp": iso(now - 60_000),
            "message": {"content": [{"type": "text", "text": format!("# Heading\n\n{markers}")}]}
        })
        .to_string(),
    );
    fs::write(
        dir.join(format!("{id}.jsonl")),
        format!("{}\n", lines.join("\n")),
    )
    .expect("write claude session");
}

fn seed_codex_older_huge_session(home: &TestHome, cwd: &Path, id: &str, title: &str) {
    let dir = home.temp.path().join("codex/sessions/2026/12/30");
    fs::create_dir_all(&dir).expect("mkdir codex");
    let index_path = home.temp.path().join("codex/session_index.jsonl");
    fs::write(
        &index_path,
        format!("{}\n", json!({"id": id, "thread_name": title})),
    )
    .expect("write codex index");
    let now = now_ms();
    let mut lines = Vec::new();
    lines.push(
        json!({
            "timestamp": iso(now - 90 * 60_000),
            "type": "session_meta",
            "payload": {"id": id, "cwd": cwd}
        })
        .to_string(),
    );
    for i in 0..19 {
        let body = if i >= 12 {
            format!("OLD_{i}\n{}", "context line content\n".repeat(190))
        } else {
            format!("short {i}")
        };
        let (role, kind) = if i % 2 == 0 {
            ("user", "input_text")
        } else {
            ("assistant", "output_text")
        };
        lines.push(
            json!({
                "timestamp": iso(now - (80 - i) * 60_000),
                "type": "response_item",
                "payload": {
                    "type": "message",
                    "role": role,
                    "content": [{"type": kind, "text": body}]
                }
            })
            .to_string(),
        );
    }
    lines.push(
        json!({
            "timestamp": iso(now - 5 * 60_000),
            "type": "response_item",
            "payload": {
                "type": "message",
                "role": "assistant",
                "content": [{"type": "output_text", "text": "tail summary A\ntail summary B\ntail summary C"}]
            }
        })
        .to_string(),
    );
    fs::write(
        dir.join(format!("rollout-2026-12-30T00-00-00-{id}.jsonl")),
        format!("{}\n", lines.join("\n")),
    )
    .expect("write codex session");
}

fn state_dir(home: &TestHome) -> std::path::PathBuf {
    if cfg!(windows) {
        home.temp.path().join("local/sessiontower/state")
    } else {
        home.temp.path().join("state/sessiontower")
    }
}

fn screen_has_rgb_fg(screen: &vt100::Screen) -> bool {
    let (rows, cols) = screen.size();
    for r in 0..rows {
        for c in 0..cols {
            if let Some(cell) = screen.cell(r, c)
                && matches!(cell.fgcolor(), vt100::Color::Rgb(_, _, _))
            {
                return true;
            }
        }
    }
    false
}

fn bottom_l_marker(screen: &vt100::Screen, col_start: u16, row: u16) -> Option<usize> {
    let (_, cols) = screen.size();
    let line = screen.contents_between(row, col_start, row, cols);
    line.split_whitespace()
        .find_map(|tok| tok.strip_prefix('L')?.parse().ok())
}

#[test]
fn pty_osc11_handshake_ordering_and_late_reply_swallow() {
    let home = TestHome::new();
    home.config("[ui]\nlanguage = \"en\"\ntheme = \"auto\"\n");
    let proj = home.temp.path().join("proj");
    fs::create_dir_all(&proj).expect("mkdir proj");
    seed_claude_markdown_session(
        &home,
        &proj,
        "11111111-1111-4111-8111-111111111111",
        "alpha task",
    );

    // 1. Prompt OSC 11 reply records RGB(36, 39, 58) and renders truecolor cells.
    // Inbox Windows Server 2022 ConPTY swallows OSC 11 queries instead of forwarding them to
    // the PTY output pipe, so guard the query/persistence assertion only when Windows ConPTY
    // drops the query; Unix PTYs and modern Windows 11 ConPTY assert the full handshake.
    let mut pty = PtyHarness::spawn(
        &home,
        120,
        34,
        &[],
        &[],
        Some(b"\x1b]11;rgb:2424/2727/3a3a\x1b\\\x1b[?62;22c".to_vec()),
    );
    pty.wait_until(Duration::from_secs(10), |screen, _| {
        screen.contents().contains("alpha task")
    });
    let osc_forwarded = if cfg!(unix) {
        pty.wait_until(Duration::from_secs(10), |screen, raw| {
            contains_bytes(raw, b"\x1b]11;?") && screen_has_rgb_fg(screen)
        });
        true
    } else {
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut saw = false;
        while Instant::now() < deadline {
            if pty.raw_contains(b"\x1b]11;?") {
                saw = true;
                break;
            }
            thread::sleep(Duration::from_millis(25));
        }
        if saw {
            pty.wait_until(Duration::from_secs(10), |screen, _| {
                screen_has_rgb_fg(screen)
            });
        } else {
            eprintln!(
                "note: host ConPTY did not forward OSC 11 query; verifying LateReply swallow only"
            );
        }
        saw
    };
    #[cfg(unix)]
    {
        let (lock, _) = &*pty.shared;
        let st = lock.lock().expect("pty lock");
        let osc_pos = find_bytes(&st.raw, b"\x1b]11;?").expect("osc query");
        let mouse_pos = find_bytes(&st.raw, b"\x1b[?1000h").expect("mouse enable");
        assert!(
            osc_pos < mouse_pos,
            "OSC 11 query must precede mouse capture (osc={osc_pos}, mouse={mouse_pos})"
        );
    }
    let _ = find_bytes;
    pty.send(b"\x03");
    assert_eq!(pty.wait_exit(Duration::from_secs(5)), 0);

    if osc_forwarded {
        let theme_record = TerminalTheme::read(&state_dir(&home));
        let key = TerminalKey {
            term_program: "SessionTowerPtyTest".into(),
            term: "xterm-256color".into(),
            colorfgbg: String::new(),
        };
        let saved_bg = theme_record.get(&key).map(|entry| entry.background);
        assert_eq!(
            saved_bg,
            Some(Background::Rgb([36, 39, 58])),
            "expected detected background persisted in terminal-theme.toml"
        );
    }

    // 2. Late OSC 11 reply sent after THEME_WAIT (500 ms) must be swallowed cleanly.
    let mut pty2 = PtyHarness::spawn(&home, 120, 34, &[], &[], None);
    pty2.wait_until(Duration::from_secs(10), |screen, _| {
        screen.contents().contains("Search")
    });
    #[cfg(unix)]
    pty2.wait_until(Duration::from_secs(5), |_, raw| {
        contains_bytes(raw, b"\x1b[?1000h")
    });
    #[cfg(windows)]
    thread::sleep(Duration::from_millis(850));
    pty2.send(b"\x1b]11;rgb:2424/2727/3a3a\x1b\\alpha");
    pty2.wait_until(Duration::from_secs(5), |screen, _| {
        let text = screen.contents();
        text.contains("alpha") && !text.contains("11;rgb")
    });
    pty2.send(b"\x03");
    assert_eq!(pty2.wait_exit(Duration::from_secs(5)), 0);
}

#[test]
fn pty_keyboard_navigation_preview_scroll_and_live_language_toggle() {
    let home = TestHome::new();
    // Skip OSC 11 probing here so Ctrl+R reaches the event loop immediately (OSC 11 has its own test).
    home.config("[ui]\nlanguage = \"ko\"\ntheme = \"dark\"\n");
    let proj = home.temp.path().join("proj");
    fs::create_dir_all(&proj).expect("mkdir proj");
    seed_claude_markdown_session(
        &home,
        &proj,
        "22222222-2222-4222-8222-222222222222",
        "Markdown PTY Test",
    );
    seed_codex_older_huge_session(
        &home,
        &proj,
        "33333333-3333-4333-8333-333333333333",
        "Older Huge ZqFilter79 PTY",
    );

    let mut pty = PtyHarness::spawn(&home, 120, 34, &["--lang", "ko"], &[], None);
    pty.wait_until(Duration::from_secs(10), |screen, _| {
        let text = screen.contents();
        text.contains("검색") && bottom_l_marker(screen, 60, 31).is_some()
    });

    // Enter Preview focus with Ctrl+R (which triggers Stage 2) and wait for L169 to arrive.
    pty.send(b"\x12");
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        let text = screen.contents();
        text.contains("[스크롤]") && text.contains("L169")
    });
    let before = {
        let (lock, _) = &*pty.shared;
        let st = lock.lock().expect("pty lock");
        bottom_l_marker(st.parser.screen(), 60, 31).expect("L169 before scroll")
    };
    pty.send(b"\x1b[A");
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        bottom_l_marker(screen, 60, 31).is_some_and(|n| n < before)
    });
    let after = {
        let (lock, _) = &*pty.shared;
        let st = lock.lock().expect("pty lock");
        bottom_l_marker(st.parser.screen(), 60, 31).expect("marker after scroll")
    };
    assert!(
        before - after <= 3,
        "single Up step in preview jumped too far: {before} -> {after}"
    );

    // On Unix PTYs where SGR mouse capture is advertised in the stream, verify wheel up packet.
    #[cfg(unix)]
    if pty.raw_contains(b"\x1b[?1006h") {
        pty.send(b"\x1b[<64;100;16M");
        pty.wait_until(Duration::from_secs(5), |screen, _| {
            bottom_l_marker(screen, 60, 31).is_some_and(|n| n < after)
        });
    }

    // Return to List focus with Esc, type filter, clear with Ctrl+U, toggle language with Ctrl+L.
    pty.send(b"\x1b");
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        !screen.contents().contains("[스크롤]")
    });
    pty.send(b"ZqFilter79");
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        screen.contents().contains("1/1")
    });
    pty.send(b"\x15");
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        screen.contents().contains("1/2")
    });
    pty.send(b"\x1b[B");
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        screen.contents().contains("2/2")
    });
    pty.send(b"\x0c");
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        screen.contents().contains("検索")
    });
    pty.send(b"\x03");
    assert_eq!(pty.wait_exit(Duration::from_secs(5)), 0);
}

#[test]
fn pty_live_resize_and_relay_launches_target_agent_end_to_end() {
    let home = TestHome::new();
    let proj = home.temp.path().join("proj");
    fs::create_dir_all(&proj).expect("mkdir proj");
    let marker = home.temp.path().join("relay-marker.txt");
    let tools = home.temp.path().join("tools");
    fs::create_dir_all(&tools).expect("mkdir tools");

    #[cfg(windows)]
    let (codex_start, path_env) = {
        let codex_cmd = tools.join("codex.cmd");
        let record_cmd = tools.join("record.cmd");
        fs::write(&codex_cmd, "@exit /b 0\r\n").expect("write codex.cmd");
        fs::write(
            &record_cmd,
            format!(
                "@echo off\r\nchcp 65001 >nul\r\n> \"{}\" echo %CD%\r\n>> \"{}\" echo %*\r\nexit /b 0\r\n",
                marker.display(),
                marker.display()
            ),
        )
        .expect("write record.cmd");
        let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        let cmd_exe = format!("{system_root}\\System32\\cmd.exe");
        let start = format!("{cmd_exe} /d /c {} {{prompt}}", record_cmd.display());
        let path_env = format!("{};{system_root}\\System32", tools.display());
        (start, path_env)
    };
    #[cfg(unix)]
    let (codex_start, path_env) = {
        let codex = tools.join("codex");
        common::write_executable(
            &codex,
            &format!(
                "#!/bin/sh\nprintf '%s\\n%s\\n' \"$PWD\" \"$1\" > \"{}\"\nexit 0\n",
                marker.display()
            ),
        );
        ("codex {prompt}".to_string(), tools.display().to_string())
    };

    home.config(&format!(
        "[ui]\nlanguage = \"en\"\ntheme = \"dark\"\nreduce_motion = true\n[agents.codex]\nstart = {}\n",
        serde_json::to_string(&codex_start).expect("quote start")
    ));
    seed_claude_markdown_session(
        &home,
        &proj,
        "44444444-4444-4444-8444-444444444444",
        "Relay E2E Session",
    );

    let mut pty = PtyHarness::spawn(
        &home,
        120,
        34,
        &["--after-exit", "close"],
        &[("PATH", &path_env)],
        None,
    );
    pty.wait_until(Duration::from_secs(10), |screen, _| {
        screen.contents().contains("Relay E2E Session")
    });

    // Resize below 80x24 -> wait for resized frame so SIGWINCH does not coalesce with Tab
    // in crossterm's edge-triggered kqueue/epoll poller -> Tab opens compact picker.
    pty.resize(70, 20);
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        screen.cell(0, 69).is_some_and(|c| c.contents() == "╮")
            && !screen.contents_between(4, 0, 4, 70).contains("Previ")
    });
    pty.send(b"\t");
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        let text = screen.contents();
        text.contains("1 Codex") && text.contains("2 Claude Code")
    });
    pty.send(b"\x1b");
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        !screen.contents().contains("2 Claude Code")
    });

    // Resize back to wide -> wait for 104x30 horizontal split redraw -> Tab -> Ctrl+L -> card 1.
    pty.resize(104, 30);
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        screen.cell(0, 103).is_some_and(|c| c.contents() == "╮")
            && screen.contents_between(4, 0, 4, 104).contains("Preview")
    });
    pty.send(b"\t");
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        screen.contents().contains("Relay here")
    });
    pty.send(b"\x0c");
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        screen.contents().contains("이 AI로 넘기기")
    });
    pty.send(b"1");

    let exit_code = pty.wait_exit(Duration::from_secs(10));
    assert_eq!(
        exit_code,
        0,
        "relay exited with {exit_code}; raw tail: {:?}",
        pty.raw_tail(600)
    );
    assert!(
        pty.raw_contains(b"\x1b[?1049l"),
        "expected LeaveAlternateScreen on exit"
    );
    let recorded = fs::read_to_string(&marker).expect("fake codex marker written");
    let lower = recorded.to_ascii_lowercase();
    assert!(
        lower.contains("proj"),
        "expected relay launched in project folder, got: {recorded:?}"
    );
    assert!(
        recorded.contains("sessiontower") && recorded.contains("이어서"),
        "expected Korean relay opening message, got: {recorded:?}"
    );
}

#[test]
fn pty_startup_escape_guard_and_launch_stats_persistence() {
    let home = TestHome::new();
    // Write config.toml directly so TestHome::config does not emit a duplicate [launch] header.
    fs::write(
        home.temp.path().join("config.toml"),
        "[launch]\nuse_shell = false\nignore_esc_ms = 1500\n[ui]\nlanguage = \"en\"\ntheme = \"dark\"\n[agents.agy]\nenabled = false\n",
    )
    .expect("write config.toml");
    let proj = home.temp.path().join("proj");
    fs::create_dir_all(&proj).expect("mkdir proj");
    seed_claude_markdown_session(
        &home,
        &proj,
        "55555555-5555-4555-8555-555555555555",
        "Escape Guard Session",
    );

    let mut pty = PtyHarness::spawn(&home, 104, 30, &[], &[], None);
    pty.wait_until(Duration::from_secs(10), |screen, _| {
        screen.contents().contains("Escape Guard Session")
    });
    // Immediate Esc within ignore_esc_ms (1500 ms) must not quit.
    pty.send(b"\x1b");
    thread::sleep(Duration::from_millis(200));
    pty.send(b"Escape");
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        screen.contents().contains("Escape") && screen.contents().contains("1/1")
    });
    // After ignore_esc_ms elapses, Esc quits cleanly and persists LaunchStats.
    thread::sleep(Duration::from_millis(1400));
    pty.send(b"\x1b");
    assert_eq!(pty.wait_exit(Duration::from_secs(5)), 0);

    let stats = LaunchStats::read(&state_dir(&home)).expect("last-launch.json persisted");
    assert!(
        stats.first_frame_ms.is_some(),
        "expected first_frame_ms recorded in {stats:?}"
    );
}

#[test]
fn pty_us2_relay_picker_note_slice_folder_toggle_writes_brief() {
    let home = TestHome::new();
    let proj = home.temp.path().join("proj");
    fs::create_dir_all(&proj).expect("mkdir proj");
    let tools = home.temp.path().join("tools");
    fs::create_dir_all(&tools).expect("mkdir tools");
    let marker = home.temp.path().join("us2-marker.txt");

    #[cfg(windows)]
    let (codex_start, path_env) = {
        let codex_cmd = tools.join("codex.cmd");
        let record_cmd = tools.join("record.cmd");
        fs::write(&codex_cmd, "@exit /b 0\r\n").unwrap();
        fs::write(
            &record_cmd,
            format!(
                "@echo off\r\n> \"{}\" echo %CD%\r\n>> \"{}\" echo %*\r\nexit /b 0\r\n",
                marker.display(),
                marker.display()
            ),
        )
        .unwrap();
        let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        let cmd_exe = format!("{system_root}\\System32\\cmd.exe");
        let start = format!("{cmd_exe} /d /c {} {{prompt}}", record_cmd.display());
        let path_env = format!("{};{system_root}\\System32", tools.display());
        (start, path_env)
    };
    #[cfg(unix)]
    let (codex_start, path_env) = {
        let codex = tools.join("codex");
        common::write_executable(
            &codex,
            &format!(
                "#!/bin/sh\nprintf '%s\\n%s\\n' \"$PWD\" \"$1\" > \"{}\"\nexit 0\n",
                marker.display()
            ),
        );
        ("codex {prompt}".to_string(), tools.display().to_string())
    };

    home.config(&format!(
        "[ui]\nlanguage = \"en\"\ntheme = \"dark\"\nreduce_motion = true\n[agents.codex]\nstart = {}\n",
        serde_json::to_string(&codex_start).unwrap()
    ));
    seed_claude_markdown_session(
        &home,
        &proj,
        "66666666-6666-4666-8666-666666666666",
        "US2 Controls Session",
    );

    let mut pty = PtyHarness::spawn(
        &home,
        104,
        30,
        &["--after-exit", "close"],
        &[("PATH", &path_env)],
        None,
    );
    pty.wait_until(Duration::from_secs(10), |screen, _| {
        screen.contents().contains("US2 Controls Session")
    });
    pty.send(b"\t");
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        let text = screen.contents();
        text.contains("Relay here") && text.contains("[c Copy]")
    });
    // Cycle slice once (Smart -> Last 5), toggle folder (Session -> Current), add note, launch 1.
    pty.send(b"s");
    pty.send(b"d");
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        let text = screen.contents();
        text.contains("Last 5") && text.contains("Current")
    });
    pty.send(b"n");
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        let text = screen.contents();
        text.contains("Note:") && !text.contains("[c Copy]")
    });
    pty.send(b"Ship safely\r");
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        let text = screen.contents();
        text.contains("[c Copy]") && text.contains("Ship safely")
    });
    // Verify Esc inside note edit cancels edit without closing modal or coalescing with '1'.
    pty.send(b"n");
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        !screen.contents().contains("[c Copy]")
    });
    pty.send(b"discarded");
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        screen.contents().contains("discarded")
    });
    pty.send(b"\x1b");
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        let text = screen.contents();
        text.contains("[c Copy]") && text.contains("Ship safely") && !text.contains("discarded")
    });
    pty.send(b"1");
    assert_eq!(pty.wait_exit(Duration::from_secs(10)), 0);

    let recorded = fs::read_to_string(&marker).unwrap();
    // Target launched in toggled Current folder (temp home root, NOT proj/).
    let first_line = recorded.lines().next().unwrap_or("");
    assert!(
        !first_line.to_ascii_lowercase().ends_with("proj"),
        "expected toggled Current folder, got: {recorded:?}"
    );
    // Verify staged BRIEF.md holds the steering note and Last 5 slice.
    let sys_temp_root = sessiontower_core::handoff::temp_handoff_root(
        &sessiontower_core::config::Env::from_process(),
        &state_dir(&home),
    );
    let mut brief_found = None;
    for root in [
        home.temp.path().join(".sessiontower/handoff"),
        state_dir(&home).join("handoff-temp"),
        sys_temp_root.clone(),
    ] {
        if let Ok(rd) = fs::read_dir(&root) {
            for ent in rd.flatten() {
                let name = ent.file_name().to_string_lossy().into_owned();
                if !name.contains("66666666") {
                    continue;
                }
                let p = ent.path().join("BRIEF.md");
                if p.is_file() {
                    brief_found = Some(fs::read_to_string(&p).unwrap());
                    if root == sys_temp_root {
                        let _ = fs::remove_dir_all(ent.path());
                    }
                }
            }
        }
    }
    let brief = brief_found.expect("expected staged BRIEF.md");
    assert!(
        brief.contains("## Steering instruction\nShip safely"),
        "{brief}"
    );
    assert!(brief.contains("slice: last 5"), "{brief}");
}

#[test]
fn pty_us3_copy_emits_osc52_and_export_writes_non_overwriting_files() {
    let home = TestHome::new();
    let proj = home.temp.path().join("proj");
    fs::create_dir_all(&proj).expect("mkdir proj");
    home.config("[ui]\nlanguage = \"en\"\ntheme = \"dark\"\nreduce_motion = true\n");
    seed_claude_markdown_session(
        &home,
        &proj,
        "77777777-7777-4777-8777-777777777777",
        "US3 Copy Export Session",
    );

    let mut pty = PtyHarness::spawn(&home, 104, 30, &[], &[("SSH_TTY", "/dev/pts/9")], None);
    pty.wait_until(Duration::from_secs(10), |screen, _| {
        screen.contents().contains("US3 Copy Export Session")
    });
    pty.send(b"\t");
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        screen.contents().contains("[c Copy]")
    });
    // Non-terminating Copy under SSH_TTY emits OSC 52 and keeps modal open.
    // On Unix PTYs the raw escape sequence is always captured; Windows ConPTY may intercept OSC
    // sequences on the output pipe (matching the OSC 11 check above).
    pty.send(b"c");
    #[cfg(unix)]
    pty.wait_until(Duration::from_secs(5), |screen, raw| {
        contains_bytes(raw, b"\x1b]52;c;") && screen.contents().contains("OSC 52")
    });
    #[cfg(not(unix))]
    {
        pty.wait_until(Duration::from_secs(5), |screen, _| {
            screen.contents().contains("OSC 52")
        });
        if !pty.raw_contains(b"\x1b]52;c;") {
            eprintln!(
                "note: host ConPTY did not forward OSC 52 sequence; verified Osc52 branch via status line"
            );
        }
    }
    // Non-terminating Export twice creates two distinct non-overwriting files.
    let first_export = proj.join("sessiontower-handoff-claude-77777777.md");
    let second_export = proj.join("sessiontower-handoff-claude-77777777-2.md");
    pty.send(b"e");
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        screen.contents().contains("Saved handoff to") && first_export.is_file()
    });
    pty.send(b"e");
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        screen.contents().contains("Saved handoff to") && second_export.is_file()
    });
    assert!(first_export.is_file(), "missing {}", first_export.display());
    assert!(
        second_export.is_file(),
        "missing {}",
        second_export.display()
    );
    pty.send(b"\x1b");
    pty.wait_until(Duration::from_secs(5), |screen, _| {
        !screen.contents().contains("[c Copy]")
    });
    pty.send(b"\x03");
    assert_eq!(pty.wait_exit(Duration::from_secs(5)), 0);
}
