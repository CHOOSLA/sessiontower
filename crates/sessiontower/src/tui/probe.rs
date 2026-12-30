//! Layer 1 E2E probe: runs realistic adversarial transcripts across resolutions, themes,
//! languages, keyboard flows, and mouse interactions on `TestBackend`, asserting geometric,
//! wide-character, scrollbar, and WCAG 4.5:1 contrast invariants after every frame.

use super::{
    app::{App, Focus},
    picker::Picker,
    theme::{self, MIN_CONTRAST, Theme},
};
use crate::cmd::Context;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::{
    Terminal,
    backend::TestBackend,
    layout::Rect,
    style::{Color, Modifier},
};
use serde_json::json;
use sessiontower_core::{
    config::{Config, Env, Os, paths},
    i18n::I18n,
    model::{AgentId, Rgb, Session},
    state::{Background, now_ms},
    text::width,
};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};

struct AdversarialCorpus {
    _dir: tempfile::TempDir,
    home: PathBuf,
    sessions: Vec<Session>,
}

impl AdversarialCorpus {
    fn build() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().to_path_buf();
        let now = now_ms();
        let mut sessions = Vec::new();

        // 1. Antigravity: 15 normal turns followed by 35 consecutive 1-line tool turns.
        let agy_path = home.join("agy-tool-flood.jsonl");
        let mut agy_lines = Vec::new();
        for i in 0..15 {
            let at = iso_utc(now - (60 - i) * 60_000);
            agy_lines.push(
                json!({
                    "step_index": i * 2,
                    "source": "USER",
                    "type": "USER_INPUT",
                    "created_at": at,
                    "content": format!("agy user step {i}\nsecond line for step {i}")
                })
                .to_string(),
            );
            agy_lines.push(
                json!({
                    "step_index": i * 2 + 1,
                    "source": "PLANNER",
                    "type": "PLANNER_RESPONSE",
                    "created_at": at,
                    "content": format!("agy plan step {i}\nchecked module {i}")
                })
                .to_string(),
            );
        }
        for i in 0..35 {
            let at = iso_utc(now - (45 - i) * 1_000);
            agy_lines.push(
                json!({
                    "step_index": 100 + i,
                    "source": "PLANNER",
                    "type": "RUN_COMMAND",
                    "created_at": at,
                    "content": format!("cargo test step_{i}")
                })
                .to_string(),
            );
        }
        fs::write(&agy_path, format!("{}\n", agy_lines.join("\n"))).expect("write agy");
        let mut s_agy = Session::new(AgentId::Agy, "tool-flood", agy_path).expect("agy session");
        s_agy.set_title("Tool flood check").expect("title");
        s_agy.cwd = Some(home.join("work").join("agy-app"));
        s_agy.user_turns = 15;
        s_agy.first_at = Some(now - 60 * 60_000);
        s_agy.last_at = Some(now - 5 * 60_000);
        sessions.push(s_agy);

        // 2. Codex: older turns inside Stage 1's 8-turn brief exceed TURN_LIMIT (1,200 chars)
        //    with fenced Rust code blocks while turn 19 is a short 6-line summary.
        let codex_path = home.join("codex-older-huge.jsonl");
        let mut codex_lines = Vec::new();
        for i in 0..19 {
            let at = iso_utc(now - (120 - i) * 60_000);
            if i % 2 == 0 {
                let text = if i >= 12 {
                    format!(
                        "OLDER_USER_{i}\n{}",
                        "user detail context line\n".repeat(190)
                    )
                } else {
                    format!("older codex user {i}")
                };
                codex_lines.push(
                    json!({
                        "timestamp": at,
                        "type": "response_item",
                        "payload": {
                            "type": "message",
                            "role": "user",
                            "content": [{"type": "input_text", "text": text}]
                        }
                    })
                    .to_string(),
                );
            } else {
                let text = if i >= 12 {
                    let body = (0..110)
                        .map(|n| format!("    let item_{n} = compute({n}); // check bounds"))
                        .collect::<Vec<_>>()
                        .join("\n");
                    format!("OLDER_ASSISTANT_{i}\n```rust\nfn batch_{i}() {{\n{body}\n}}\n```")
                } else {
                    format!("older codex assistant {i}")
                };
                codex_lines.push(
                    json!({
                        "timestamp": at,
                        "type": "response_item",
                        "payload": {
                            "type": "message",
                            "role": "assistant",
                            "content": [{"type": "output_text", "text": text}]
                        }
                    })
                    .to_string(),
                );
            }
        }
        codex_lines.push(
            json!({
                "timestamp": iso_utc(now - 60_000),
                "type": "response_item",
                "payload": {
                    "type": "message",
                    "role": "assistant",
                    "content": [{
                        "type": "output_text",
                        "text": "summary line 1\nsummary line 2\nsummary line 3\nsummary line 4\nsummary line 5\nsummary line 6"
                    }]
                }
            })
            .to_string(),
        );
        fs::write(&codex_path, format!("{}\n", codex_lines.join("\n"))).expect("write codex");
        let mut s_codex =
            Session::new(AgentId::Codex, "older-huge-tail-short", codex_path).expect("codex");
        s_codex
            .set_title("Older huge turns summary")
            .expect("title");
        s_codex.cwd = Some(home.join("work").join("codex-core"));
        s_codex.user_turns = 10;
        s_codex.first_at = Some(now - 120 * 60_000);
        s_codex.last_at = Some(now - 10 * 60_000);
        sessions.push(s_codex);

        // 3. Claude: latest turn is rich Markdown + Korean + ZWJ/VS16 emoji + L000..L169.
        let md_path = home.join("claude-latest-markdown.jsonl");
        let mut md_lines = Vec::new();
        for i in 0..15 {
            if i % 2 == 0 {
                md_lines.push(
                    json!({
                        "type": "user",
                        "timestamp": iso_utc(now - (90 - i) * 60_000),
                        "message": {"content": format!("이전 질문 {i}")}
                    })
                    .to_string(),
                );
            } else {
                md_lines.push(
                    json!({
                        "type": "assistant",
                        "timestamp": iso_utc(now - (90 - i) * 60_000),
                        "message": {"content": [{"type": "text", "text": format!("이전 응답 {i}")}]}
                    })
                    .to_string(),
                );
            }
        }
        let markers: String = (0..170)
            .map(|n| format!("L{n:03} 마크다운 줄 확인용 긴 테스트 문장"))
            .collect::<Vec<_>>()
            .join("\n");
        let rich = format!(
            "# 설계 요약\n\n## 체크리스트\n\n- [x] 대비 검사\n- [ ] 실제 터미널 검증\n\n수식 *2 * 3* 와 링크 [Rust](https://en.wikipedia.org/wiki/Rust_(lang)) 및 이모지 👨‍👩‍👧 ❤️ 확인\n\n| 항목 | 상태 |\n|---|---|\n| 스크롤 | 통과 |\n\n```rust\nfn clamp_thumb(v: usize) -> usize {{ v.max(1) }}\n```\n\n{markers}"
        );
        assert!(rich.chars().count() > 4_000);
        md_lines.push(
            json!({
                "type": "assistant",
                "timestamp": iso_utc(now - 2 * 60_000),
                "message": {"content": [{"type": "text", "text": rich}]}
            })
            .to_string(),
        );
        fs::write(&md_path, format!("{}\n", md_lines.join("\n"))).expect("write md");
        let mut s_md =
            Session::new(AgentId::Claude, "latest-huge-markdown", md_path).expect("md session");
        s_md.set_title("마크다운 스크롤 검증").expect("title");
        s_md.cwd = Some(home.join("work").join("sessiontower"));
        s_md.user_turns = 8;
        s_md.first_at = Some(now - 90 * 60_000);
        s_md.last_at = Some(now - 2 * 60_000);
        sessions.push(s_md);

        // 4. Claude: diverged copies + long Korean/emoji title + 23h ago boundary.
        let div_path = home.join("claude-diverged.jsonl");
        let div_lines = [
            json!({
                "type": "user",
                "timestamp": iso_utc(now - 24 * 3_600_000),
                "message": {"content": "갈라진 사본 테스트"}
            })
            .to_string(),
            json!({
                "type": "assistant",
                "timestamp": iso_utc(now - 23 * 3_600_000),
                "message": {"content": [{"type": "text", "text": "사본이 서로 달라 이어 열기가 제한됩니다."}]}
            })
            .to_string(),
        ];
        fs::write(&div_path, format!("{}\n", div_lines.join("\n"))).expect("write div");
        let mut s_div =
            Session::new(AgentId::Claude, "diverged-korean", div_path).expect("div session");
        s_div
            .set_title("아주 긴 한국어 제목과 이모지 👨‍👩‍👧 테스트 케이스")
            .expect("title");
        s_div.cwd = Some(home.join("projects").join("deep-service"));
        s_div.diverged = true;
        s_div.user_turns = 1;
        s_div.first_at = Some(now - 24 * 3_600_000);
        s_div.last_at = Some(now - 23 * 3_600_000);
        sessions.push(s_div);

        // 5. Codex: untitled + warnings > 0.
        let untitled_path = home.join("codex-untitled.jsonl");
        let untitled_lines = [
            json!({
                "timestamp": iso_utc(now - 3 * 3_600_000),
                "type": "response_item",
                "payload": {
                    "type": "message",
                    "role": "user",
                    "content": [{"type": "input_text", "text": "untitled session prompt"}]
                }
            })
            .to_string(),
            json!({
                "timestamp": iso_utc(now - 3 * 3_600_000 + 30_000),
                "type": "response_item",
                "payload": {
                    "type": "message",
                    "role": "assistant",
                    "content": [{"type": "output_text", "text": "untitled reply"}]
                }
            })
            .to_string(),
        ];
        fs::write(&untitled_path, format!("{}\n", untitled_lines.join("\n"))).expect("untitled");
        let mut s_unt =
            Session::new(AgentId::Codex, "untitled-warnings", untitled_path).expect("unt");
        s_unt.cwd = Some(home.join("work").join("misc"));
        s_unt.user_turns = 1;
        s_unt.warnings = 3;
        s_unt.first_at = Some(now - 3 * 3_600_000);
        s_unt.last_at = Some(now - 3 * 3_600_000 + 30_000);
        sessions.push(s_unt);

        // 6. Claude: message-only match row (`via_message`).
        let msg_path = home.join("claude-msg-hit.jsonl");
        let msg_lines = [
            json!({
                "type": "user",
                "timestamp": iso_utc(now - 5 * 3_600_000),
                "message": {"content": "Please inspect quantum_token_42 in the config loader"}
            })
            .to_string(),
            json!({
                "type": "assistant",
                "timestamp": iso_utc(now - 5 * 3_600_000 + 20_000),
                "message": {"content": [{"type": "text", "text": "Inspected quantum_token_42."}]}
            })
            .to_string(),
        ];
        fs::write(&msg_path, format!("{}\n", msg_lines.join("\n"))).expect("msg");
        let mut s_msg =
            Session::new(AgentId::Claude, "message-only-hit", msg_path).expect("msg session");
        s_msg.set_title("Generic maintenance notes").expect("title");
        s_msg.cwd = Some(home.join("work").join("cfg"));
        s_msg.user_turns = 1;
        s_msg.user_texts = vec!["Please inspect quantum_token_42 in the config loader".into()];
        s_msg.first_at = Some(now - 5 * 3_600_000);
        s_msg.last_at = Some(now - 5 * 3_600_000 + 20_000);
        sessions.push(s_msg);

        // Sort newest first just like the index does.
        sessions.sort_by_key(|b| std::cmp::Reverse(b.last_at));

        Self {
            _dir: dir,
            home,
            sessions,
        }
    }
}

fn iso_utc(ms: i64) -> String {
    sessiontower_core::text::timestamp(Some(ms)).expect("valid timestamp")
}

struct Probe<'a> {
    app: App<'a>,
    terminal: Terminal<TestBackend>,
}

impl<'a> Probe<'a> {
    fn new(
        ctx: &'a Context,
        sessions: Vec<Session>,
        w: u16,
        h: u16,
        bg: Option<Background>,
    ) -> Self {
        let mut app = App::new(ctx, Instant::now());
        app.theme = Theme::for_background(bg);
        app.sessions = sessions;
        app.has_warnings = app.sessions.iter().any(|s| s.warnings > 0);
        app.probe_filter_rows();
        let terminal = Terminal::new(TestBackend::new(w, h)).expect("test backend");
        Self { app, terminal }
    }

    fn draw(&mut self) {
        // TestBackend::draw assigns cells without clearing stale wide-char continuation slots
        // skipped by Ratatui's Buffer::diff; clear so the buffer matches a real frame repaint.
        let _ = self.terminal.clear();
        self.app.draw(&mut self.terminal).expect("draw");
        self.assert_frame_invariants();
    }

    fn open_and_settle(&mut self) {
        self.draw();
        self.wait_preview_ready();
        self.draw();
    }

    fn wait_preview_ready(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(3);
        while self.app.preview_waiting() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
            self.app.tick(&mut self.terminal).expect("tick");
        }
        self.draw();
        assert!(self.app.preview_ready(), "preview did not become ready");
    }

    fn wait_window_loaded(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(3);
        while self.app.preview_loading_window() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
            self.app.tick(&mut self.terminal).expect("tick");
        }
        self.draw();
        assert!(
            self.app.probe_preview_window_loaded(),
            "Stage 2 window did not finish loading"
        );
    }

    fn press(&mut self, code: KeyCode, mods: KeyModifiers) {
        self.app.key(
            KeyEvent::new(code, mods),
            Instant::now() + Duration::from_secs(1),
        );
        self.draw();
    }

    fn type_str(&mut self, s: &str) {
        let now = Instant::now() + Duration::from_secs(1);
        for ch in s.chars() {
            self.app
                .key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE), now);
        }
        self.draw();
    }

    fn wheel_up(&mut self, col: u16, row: u16) {
        self.app.mouse(
            MouseEvent {
                kind: MouseEventKind::ScrollUp,
                column: col,
                row,
                modifiers: KeyModifiers::NONE,
            },
            Instant::now(),
        );
        self.draw();
    }

    fn click(&mut self, col: u16, row: u16) {
        self.app.mouse(
            MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: col,
                row,
                modifiers: KeyModifiers::NONE,
            },
            Instant::now(),
        );
        self.draw();
    }

    fn resize(&mut self, w: u16, h: u16) {
        self.terminal = Terminal::new(TestBackend::new(w, h)).expect("resized backend");
        self.draw();
    }

    fn set_theme(&mut self, bg: Option<Background>) {
        self.app.theme = Theme::for_background(bg);
        self.draw();
    }

    fn screen_text(&self) -> String {
        let buf = self.terminal.backend().buffer();
        let area = buf.area;
        let mut lines = Vec::with_capacity(usize::from(area.height));
        for y in 0..area.height {
            let mut row = String::new();
            let mut skip_wide = false;
            for x in 0..area.width {
                if skip_wide {
                    skip_wide = false;
                    continue;
                }
                let sym = buf[(x, y)].symbol();
                row.push_str(sym);
                if width(sym) == 2 {
                    skip_wide = true;
                }
            }
            lines.push(row);
        }
        lines.join("\n")
    }

    fn assert_frame_invariants(&self) {
        let buf = self.terminal.backend().buffer();
        let area = buf.area;
        let w = area.width;
        let h = area.height;
        let modal_open = self.app.picker.is_some();

        // 1. Wide-char and border cell integrity.
        for y in 0..h {
            let mut prev_wide = false;
            for x in 0..w {
                let sym = buf[(x, y)].symbol();
                if prev_wide {
                    assert!(
                        !matches!(sym, "│" | "╭" | "╮" | "╰" | "╯" | "▐"),
                        "border glyph {sym:?} collided with wide-char continuation at ({x},{y}) prev={:?} on {w}x{h} modal={modal_open}\n{}",
                        buf[(x - 1, y)].symbol(),
                        self.screen_text()
                    );
                    prev_wide = false;
                    continue;
                }
                if width(sym) == 2 {
                    assert!(
                        x + 1 < w,
                        "wide glyph {sym:?} clipped at right edge ({x},{y}) on {w}x{h}"
                    );
                    prev_wide = true;
                }
            }
        }

        // 2 & 3. Panel box geometry and scrollbar thumb invariants.
        if modal_open {
            if Picker::modal(area)
                && let Some(modal) = self.app.picker.as_ref().and_then(|p| p.modal_rect)
            {
                assert_box_corners(
                    buf,
                    modal,
                    &format!("picker_modal lang={} rect={modal:?}", self.app.lang.lang()),
                    w,
                    h,
                );
            }
        } else if w >= 36 && h >= 12 {
            if let Some(sb) = self.app.layout_rects.search_box {
                assert_box_corners(buf, sb, "search_box", w, h);
            }
            if let Some(lp) = self.app.layout_rects.list_panel {
                assert_box_corners(buf, lp, "list_panel", w, h);
                assert_scrollbar_invariants(buf, lp, None, "list_panel", w, h);
            }
            if let Some(pr) = self.app.layout_rects.preview {
                assert_box_corners(buf, pr, "preview", w, h);
                assert_scrollbar_invariants(
                    buf,
                    pr,
                    Some(self.app.probe_preview_scroll_offset()),
                    "preview",
                    w,
                    h,
                );
            }
        }

        // 4. Per-cell WCAG 4.5:1 contrast and no Modifier::DIM over explicit Color::Rgb.
        if let Some(theme_bg) = self.app.theme.background() {
            for y in 0..h {
                let mut prev_wide = false;
                for x in 0..w {
                    let cell = &buf[(x, y)];
                    if prev_wide {
                        prev_wide = false;
                        continue;
                    }
                    let sym = cell.symbol();
                    if width(sym) == 2 {
                        prev_wide = true;
                    }
                    if sym.trim().is_empty()
                        || matches!(sym, "╭" | "╮" | "╰" | "╯" | "─" | "│" | "▏" | "╵" | "╷")
                    {
                        continue;
                    }
                    if let Color::Rgb(fr, fg, fb) = cell.fg {
                        assert!(
                            !cell.modifier.contains(Modifier::DIM),
                            "Modifier::DIM stacked on explicit RGB at ({x},{y}) sym={sym:?} on {w}x{h}"
                        );
                        let eff_bg = match cell.bg {
                            Color::Rgb(br, bg, bb) => Rgb(br, bg, bb),
                            _ => theme_bg,
                        };
                        let ratio = theme::contrast(Rgb(fr, fg, fb), eff_bg);
                        assert!(
                            ratio >= MIN_CONTRAST,
                            "low contrast {ratio:.2}:1 at ({x},{y}) sym={sym:?} fg=({fr},{fg},{fb}) bg={eff_bg:?} on {w}x{h} modal={modal_open} lang={}\n{}",
                            self.app.lang.lang(),
                            self.screen_text()
                        );
                    }
                }
            }
        }

        // 5. Korean relative age column integrity.
        if self.app.lang.lang() == "ko"
            && let Some(lp) = self.app.layout_rects.list_panel
            && lp.width >= 46
        {
            let screen = self.screen_text();
            for bad in ["시간 …", "분 …", "일 …"] {
                assert!(
                    !screen.contains(bad),
                    "Korean age truncated ({bad}) on {w}x{h}:\n{screen}"
                );
            }
        }
    }
}

fn assert_box_corners(buf: &ratatui::buffer::Buffer, rect: Rect, name: &str, w: u16, h: u16) {
    if rect.width < 2 || rect.height < 2 {
        return;
    }
    let rx = rect.right() - 1;
    let by = rect.bottom() - 1;
    assert_eq!(
        buf[(rect.x, rect.y)].symbol(),
        "╭",
        "{name} top-left corner on {w}x{h}"
    );
    assert_eq!(
        buf[(rx, rect.y)].symbol(),
        "╮",
        "{name} top-right corner on {w}x{h}"
    );
    assert_eq!(
        buf[(rect.x, by)].symbol(),
        "╰",
        "{name} bottom-left corner on {w}x{h}"
    );
    assert_eq!(
        buf[(rx, by)].symbol(),
        "╯",
        "{name} bottom-right corner on {w}x{h}"
    );
    for y in (rect.y + 1)..by {
        assert_eq!(
            buf[(rect.x, y)].symbol(),
            "│",
            "{name} left edge broken at ({},{y}) on {w}x{h}",
            rect.x
        );
        let right = buf[(rx, y)].symbol();
        assert!(
            matches!(right, "│" | "▐"),
            "{name} right edge has unexpected glyph {right:?} at ({rx},{y}) on {w}x{h}"
        );
    }
}

fn assert_scrollbar_invariants(
    buf: &ratatui::buffer::Buffer,
    rect: Rect,
    preview_scroll_offset: Option<usize>,
    name: &str,
    w: u16,
    h: u16,
) {
    if rect.width < 2 || rect.height < 4 {
        return;
    }
    let rx = rect.right() - 1;
    let top = rect.y + 1;
    let bottom = rect.bottom() - 1;
    let track_h = usize::from(bottom - top);
    let max_thumb = (track_h / 3).max(2);

    let thumb_rows: Vec<usize> = (top..bottom)
        .enumerate()
        .filter(|(_, y)| buf[(rx, *y)].symbol() == "▐")
        .map(|(i, _)| i)
        .collect();
    if thumb_rows.is_empty() {
        return;
    }
    assert!(
        thumb_rows.len() <= max_thumb,
        "{name} thumb bloated: {} > {max_thumb} (track_h={track_h}) on {w}x{h}",
        thumb_rows.len()
    );
    let first = *thumb_rows.first().expect("non-empty");
    let last = *thumb_rows.last().expect("non-empty");
    assert_eq!(
        last - first + 1,
        thumb_rows.len(),
        "{name} thumb is not contiguous: {thumb_rows:?} on {w}x{h}"
    );
    if let Some(offset) = preview_scroll_offset {
        if offset == 0 {
            assert_eq!(
                last,
                track_h - 1,
                "{name} thumb not flush at bottom when scroll_offset == 0 (last={last}, track_h={track_h})"
            );
        } else if track_h >= 4 {
            assert!(
                last < track_h - 1,
                "{name} thumb still flush at bottom when scroll_offset == {offset} (last={last}, track_h={track_h})"
            );
        }
    }
}

fn make_ctx(home: &std::path::Path, lang: &str, reduce_motion: bool) -> Context {
    let env = Env::new(home, Os::current());
    let cfg = Config::parse(&format!(
        "[ui]\nlanguage = \"{lang}\"\nreduce_motion = {reduce_motion}\n"
    ));
    let agents = cfg.configured_agents(&env);
    Context {
        paths: paths(&env),
        env,
        config: cfg,
        agents,
        lang: I18n::new(lang),
    }
}

fn bottom_marker_num(probe: &Probe<'_>, pr: Rect) -> usize {
    let buf = probe.terminal.backend().buffer();
    let y = pr.bottom() - 2;
    let mut line = String::new();
    let mut skip_wide = false;
    for x in pr.x..pr.right() {
        if skip_wide {
            skip_wide = false;
            continue;
        }
        let sym = buf[(x, y)].symbol();
        line.push_str(sym);
        if width(sym) == 2 {
            skip_wide = true;
        }
    }
    line.split_whitespace()
        .find_map(|tok| tok.strip_prefix('L')?.parse().ok())
        .unwrap_or_else(|| panic!("expected Lnnn marker on bottom row: {line:?}"))
}

#[test]
fn probe_scroll_continuity_across_stage1_to_stage2_on_all_boundary_shapes() {
    let corpus = AdversarialCorpus::build();
    let ctx = make_ctx(&corpus.home, "ko", true);
    let mut probe = Probe::new(
        &ctx,
        corpus.sessions.clone(),
        120,
        34,
        Some(Background::Rgb([36, 39, 58])),
    );

    // 1. agy:tool-flood (Stage 1 fits in viewport, Stage 2 expands to 50 turns).
    assert!(probe.app.select_reference("agy:tool-flood"));
    probe.open_and_settle();
    let pr = probe.app.layout_rects.preview.expect("preview rect");
    probe.wheel_up(pr.x + 4, pr.y + 4);
    probe.wait_window_loaded();
    assert_eq!(probe.app.probe_preview_scroll_offset(), 3);
    probe.wheel_up(pr.x + 4, pr.y + 4);
    assert_eq!(probe.app.probe_preview_scroll_offset(), 6);
    probe.wheel_up(pr.x + 4, pr.y + 4);
    assert_eq!(probe.app.probe_preview_scroll_offset(), 9);

    // 2. codex:older-huge-tail-short (older Stage 1 turns clipped at 1,200 chars, tail short).
    assert!(probe.app.select_reference("codex:older-huge-tail-short"));
    probe.open_and_settle();
    let pr = probe.app.layout_rects.preview.expect("preview rect");
    probe.wheel_up(pr.x + 4, pr.y + 4);
    probe.wait_window_loaded();
    assert_eq!(probe.app.probe_preview_scroll_offset(), 3);
    probe.wheel_up(pr.x + 4, pr.y + 4);
    assert_eq!(probe.app.probe_preview_scroll_offset(), 6);
    probe.wheel_up(pr.x + 4, pr.y + 4);
    assert_eq!(probe.app.probe_preview_scroll_offset(), 9);

    // 3. claude:latest-huge-markdown (latest turn itself > 4,000 chars with L000..L169).
    assert!(probe.app.select_reference("claude:latest-huge-markdown"));
    probe.open_and_settle();
    let pr = probe.app.layout_rects.preview.expect("preview rect");
    let m0 = bottom_marker_num(&probe, pr);
    probe.wheel_up(pr.x + 4, pr.y + 4);
    probe.wait_window_loaded();
    let m1 = bottom_marker_num(&probe, pr);
    assert_eq!(m0.saturating_sub(m1), 3, "first notch jumped: {m0} -> {m1}");
    probe.wheel_up(pr.x + 4, pr.y + 4);
    let m2 = bottom_marker_num(&probe, pr);
    assert_eq!(
        m1.saturating_sub(m2),
        3,
        "second notch jumped: {m1} -> {m2}"
    );
    probe.wheel_up(pr.x + 4, pr.y + 4);
    let m3 = bottom_marker_num(&probe, pr);
    assert_eq!(m2.saturating_sub(m3), 3, "third notch jumped: {m2} -> {m3}");

    // Rapid 3-notch wheel burst before Stage 2 finishes on a fresh Probe.
    let mut burst = Probe::new(
        &ctx,
        corpus.sessions.clone(),
        120,
        34,
        Some(Background::Dark),
    );
    assert!(burst.app.select_reference("codex:older-huge-tail-short"));
    burst.open_and_settle();
    let bpr = burst.app.layout_rects.preview.expect("preview rect");
    burst.wheel_up(bpr.x + 4, bpr.y + 4);
    burst.wheel_up(bpr.x + 4, bpr.y + 4);
    burst.wheel_up(bpr.x + 4, bpr.y + 4);
    burst.wait_window_loaded();
    assert_eq!(burst.app.probe_preview_scroll_offset(), 9);
}

#[test]
fn probe_resolution_and_theme_matrix_upholds_every_frame_invariant() {
    let corpus = AdversarialCorpus::build();
    let sizes = [
        (34u16, 10u16),
        (46, 18),
        (70, 24),
        (86, 25),
        (100, 30),
        (104, 30),
        (120, 36),
        (160, 50),
    ];
    let themes = [
        None,
        Some(Background::Dark),
        Some(Background::Light),
        Some(Background::Rgb([0xfd, 0xf6, 0xe3])),
        Some(Background::Rgb([0x00, 0x2b, 0x36])),
        Some(Background::Rgb([0x24, 0x27, 0x3a])),
    ];

    for lang in ["ko", "en", "ja", "zh", "es"] {
        let ctx = make_ctx(&corpus.home, lang, true);
        let mut probe = Probe::new(&ctx, corpus.sessions.clone(), 120, 36, None);
        for &(w, h) in &sizes {
            probe.resize(w, h);
            for &bg in &themes {
                probe.set_theme(bg);
                if probe.app.layout_rects.preview.is_some() {
                    probe.wait_preview_ready();
                }
                // Exercise message-only hit row.
                probe.type_str("quantum_token_42");
                if probe.app.layout_rects.preview.is_some() {
                    probe.wait_preview_ready();
                }
                // Exercise 0-match empty state.
                probe.type_str("_nomatch");
                // Clear filter.
                probe.press(KeyCode::Char('u'), KeyModifiers::CONTROL);
                if probe.app.layout_rects.preview.is_some() {
                    probe.wait_preview_ready();
                }
                // Open and close Relay picker.
                probe.press(KeyCode::Tab, KeyModifiers::NONE);
                probe.press(KeyCode::Esc, KeyModifiers::NONE);
            }
        }
    }
}

#[test]
fn probe_mouse_and_keyboard_full_journey_and_live_i18n() {
    let corpus = AdversarialCorpus::build();
    let ctx = make_ctx(&corpus.home, "ko", true);
    let mut probe = Probe::new(
        &ctx,
        corpus.sessions.clone(),
        120,
        34,
        Some(Background::Rgb([0x24, 0x27, 0x3a])),
    );
    probe.open_and_settle();

    // Click Codex tab, then click again to reset to All.
    let codex_tab = probe
        .app
        .layout_rects
        .agent_tabs
        .iter()
        .find(|(_, id)| *id == Some(AgentId::Codex))
        .map(|(r, _)| *r)
        .expect("codex tab");
    probe.click(codex_tab.x, codex_tab.y);
    assert_eq!(probe.app.agent_filter, Some(AgentId::Codex));
    probe.click(codex_tab.x, codex_tab.y);
    assert_eq!(probe.app.agent_filter, None);

    // Click scope pill twice.
    let sp = probe.app.layout_rects.scope_pill.expect("scope pill");
    probe.click(sp.x, sp.y);
    probe.click(sp.x, sp.y);

    // Click language pill across all 5 shipped languages back to KO.
    for expected in ["ja", "zh", "es", "en", "ko"] {
        let lp = probe.app.layout_rects.lang_pill.expect("lang pill");
        probe.click(lp.x, lp.y);
        assert_eq!(probe.app.lang.lang(), expected);
    }

    // Click preview -> navigate with PgUp/PgDn/Home/End -> click search box to restore List focus.
    assert!(probe.app.select_reference("claude:latest-huge-markdown"));
    probe.open_and_settle();
    let pr = probe.app.layout_rects.preview.expect("preview rect");
    probe.click(pr.x + 4, pr.y + 4);
    assert_eq!(probe.app.focus, Focus::Preview);
    probe.wait_window_loaded();
    probe.press(KeyCode::PageUp, KeyModifiers::NONE);
    assert!(probe.app.probe_preview_scroll_offset() > 0);
    probe.press(KeyCode::PageDown, KeyModifiers::NONE);
    probe.press(KeyCode::Home, KeyModifiers::NONE);
    probe.press(KeyCode::End, KeyModifiers::NONE);
    assert_eq!(probe.app.probe_preview_scroll_offset(), 0);
    let sb = probe.app.layout_rects.search_box.expect("search box");
    probe.click(sb.x + 4, sb.y + 1);
    assert_eq!(probe.app.focus, Focus::List);

    // Type message query -> clear with Ctrl+U.
    probe.type_str("quantum_token_42");
    assert_eq!(probe.app.rows.len(), 1);
    probe.press(KeyCode::Char('u'), KeyModifiers::CONTROL);
    assert_eq!(probe.app.rows.len(), corpus.sessions.len());

    // Open picker on (untitled) session -> Ctrl+L updates localized untitled label live.
    assert!(probe.app.select_reference("codex:untitled-warnings"));
    probe.open_and_settle();
    probe.press(KeyCode::Tab, KeyModifiers::NONE);
    assert!(probe.screen_text().contains("(제목 없음)"));
    for (expected_lang, expected_label) in [
        ("ja", "(無題)"),
        ("zh", "(无标题)"),
        ("es", "(sin título)"),
        ("en", "(untitled)"),
        ("ko", "(제목 없음)"),
    ] {
        probe.press(KeyCode::Char('l'), KeyModifiers::CONTROL);
        assert_eq!(probe.app.lang.lang(), expected_lang);
        assert!(
            probe.screen_text().contains(expected_label),
            "expected {expected_label} for {expected_lang}"
        );
    }

    // Click outside modal dismisses picker.
    probe.click(0, 0);
    assert!(probe.app.picker.is_none());
}

#[test]
fn probe_visual_snapshots_for_wide_markdown_and_korean_columns() {
    let corpus = AdversarialCorpus::build();
    let ctx = make_ctx(&corpus.home, "ko", true);
    let mut probe = Probe::new(
        &ctx,
        corpus.sessions.clone(),
        104,
        30,
        Some(Background::Rgb([0x24, 0x27, 0x3a])),
    );
    assert!(probe.app.select_reference("claude:latest-huge-markdown"));
    probe.open_and_settle();

    // Normalize volatile clock timestamps so snapshots stay deterministic across runs.
    let raw = probe.screen_text();
    let ts_re = regex::Regex::new(r"\d{4}-\d{2}-\d{2} \d{2}:\d{2}").expect("ts regex");
    let normalized = ts_re.replace_all(&raw, "<ts>").into_owned();
    assert!(normalized.contains("23시간 전"), "{normalized}");
    assert!(normalized.contains("[갈라진"), "{normalized}");
    assert!(normalized.contains("▐"), "{normalized}");
    assert!(
        !normalized.contains('\u{00b7}') && !normalized.contains('\u{318d}'),
        "unexpected middle dot in snapshot:\n{normalized}"
    );
    insta::assert_snapshot!("probe_korean_104x30_markdown", normalized);

    // Verify centered Relay modal layout at 100x28 with still art (reduce_motion = true).
    probe.app.probe_set_all_available();
    probe.resize(100, 28);
    probe.press(KeyCode::Tab, KeyModifiers::NONE);
    let modal = probe.screen_text();
    assert!(modal.contains("넘기기"), "{modal}");
    assert!(modal.contains("이 AI로 넘기기"), "{modal}");
    assert!(modal.contains("검색"), "background kept behind modal");
    assert!(
        probe
            .app
            .picker
            .as_ref()
            .is_some_and(|p| p.modal_rect.is_some())
    );
}

#[test]
fn probe_us2_relay_picker_controls_layouts_and_paste_limit() {
    let corpus = AdversarialCorpus::build();
    let sizes = [
        // Compact (< 80x24)
        (70u16, 20u16),
        (92, 20),
        (79, 30),
        // Modal (>= 92x27)
        (92, 27),
        (104, 30),
        (120, 36),
        // Standard (remaining >= 80x24)
        (80, 24),
        (91, 26),
        (92, 24),
        (92, 26),
        (90, 30),
    ];

    for lang in ["en", "ko", "ja", "zh", "es"] {
        let ctx = make_ctx(&corpus.home, lang, true);
        let mut probe = Probe::new(
            &ctx,
            corpus.sessions.clone(),
            104,
            30,
            Some(Background::Rgb([0x24, 0x27, 0x3a])),
        );
        probe.app.probe_set_all_available();
        assert!(probe.app.select_reference("claude:latest-huge-markdown"));
        probe.open_and_settle();

        // Open Relay picker with visible Preview -> FromPreviewTop must be included in cycle.
        probe.press(KeyCode::Tab, KeyModifiers::NONE);
        assert!(
            probe
                .app
                .picker
                .as_ref()
                .and_then(|p| p.preview_anchor.as_ref())
                .is_some(),
            "expected PreviewAnchor when preview is visible"
        );

        // Cycle slice via s, toggle folder via d, test note limit + atomic paste rejection.
        for _ in 0..6 {
            probe.press(KeyCode::Char('s'), KeyModifiers::NONE);
        }
        probe.press(KeyCode::Char('d'), KeyModifiers::NONE);
        assert!(probe.app.picker.as_ref().unwrap().folder_current);

        // Enter note edit mode, type short text, reject oversized paste atomically.
        probe.press(KeyCode::Char('n'), KeyModifiers::NONE);
        probe.type_str("keep API");
        let huge_paste = "p".repeat(5000);
        let rejected = !probe.app.picker.as_mut().unwrap().paste(&huge_paste);
        assert!(rejected, "oversized paste must be rejected atomically");
        assert_eq!(
            probe.app.picker.as_ref().unwrap().editing_note.as_deref(),
            Some("keep API")
        );
        assert!(probe.app.picker.as_ref().unwrap().note_limit_notice);
        probe.press(KeyCode::Enter, KeyModifiers::NONE);
        assert_eq!(
            probe.app.picker.as_ref().unwrap().note.as_deref(),
            Some("keep API")
        );

        // Live Ctrl+L preserves note/slice/folder.
        probe.press(KeyCode::Char('l'), KeyModifiers::CONTROL);
        assert_eq!(
            probe.app.picker.as_ref().unwrap().note.as_deref(),
            Some("keep API")
        );

        // Check exhaustive layouts with active pill controls.
        for &(w, h) in &sizes {
            probe.resize(w, h);
            probe.assert_frame_invariants();
        }
        probe.press(KeyCode::Esc, KeyModifiers::NONE);
    }

    // Hidden preview omits FromPreviewTop anchor.
    let ctx = make_ctx(&corpus.home, "en", true);
    let mut hidden = Probe::new(
        &ctx,
        corpus.sessions.clone(),
        104,
        30,
        Some(Background::Dark),
    );
    hidden.open_and_settle();
    hidden.press(KeyCode::Char('t'), KeyModifiers::CONTROL); // hide preview
    hidden.press(KeyCode::Tab, KeyModifiers::NONE);
    assert!(hidden.app.picker.as_ref().unwrap().preview_anchor.is_none());
}
