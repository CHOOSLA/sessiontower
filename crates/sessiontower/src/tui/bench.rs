use super::app::{App, Outcome, TICK};
use super::theme;
use crate::cmd::Context;
use crossterm::{
    event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Terminal,
    backend::{Backend, CrosstermBackend, TestBackend},
};
use sessiontower_core::config::Theme as ThemeSetting;
use std::{
    fs,
    io::{self, IsTerminal},
    path::Path,
    time::{Duration, Instant},
};

struct LiveGuard;

impl Drop for LiveGuard {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), LeaveAlternateScreen, crossterm::cursor::Show);
        let _ = disable_raw_mode();
    }
}

pub(super) fn run(ctx: &mut Context, path: &Path, started: Instant) -> io::Result<Outcome> {
    let live = std::env::var("SESSIONTOWER_BENCH_LIVE").is_ok_and(|v| v == "1")
        && io::stdout().is_terminal();
    if live {
        enable_raw_mode()?;
        let _guard = LiveGuard;
        execute!(io::stdout(), EnterAlternateScreen)?;
        let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
        terminal.hide_cursor()?;
        let pace_ms = std::env::var("SESSIONTOWER_BENCH_PACE_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(20);
        run_with_terminal(ctx, path, started, &mut terminal, true, pace_ms)
    } else {
        let mut terminal = Terminal::new(TestBackend::new(104, 32))
            .expect("in-memory terminal creation is infallible");
        run_with_terminal(ctx, path, started, &mut terminal, false, 0)
    }
}

fn run_with_terminal<B: Backend>(
    ctx: &mut Context,
    path: &Path,
    started: Instant,
    terminal: &mut Terminal<B>,
    live: bool,
    pace_ms: u64,
) -> io::Result<Outcome> {
    let script = fs::read_to_string(path)?;
    let mut lines = script
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .peekable();
    if lines.next() != Some("open") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            ctx.lang.t("bench-missing-open"),
        ));
    }
    let mut app = App::new(ctx, started);
    if live {
        let setting = match ctx.config.ui.theme {
            ThemeSetting::Auto => ThemeSetting::Dark,
            other => other,
        };
        app.theme = theme::start(&ctx.env, setting, &ctx.paths.state).initial;
    }
    if let Some(count) = lines
        .peek()
        .and_then(|line| line.strip_prefix("expect-cached "))
    {
        let expected = count.parse::<usize>().map_err(|_| invalid(ctx, count))?;
        let actual = app.sessions.len();
        if actual != expected {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                ctx.lang.t_args(
                    "bench-cached-count",
                    &[
                        ("expected", (expected as u64).into()),
                        ("actual", (actual as u64).into()),
                    ],
                ),
            ));
        }
        lines.next();
    }
    let mut frame_ms: Vec<f64> = Vec::new();
    let outcome = run_script(ctx, &mut app, terminal, lines, pace_ms, &mut frame_ms)?;
    app.save_stats();
    ctx.lang = app.lang;
    if let Some(report_path) = std::env::var_os("SESSIONTOWER_BENCH_REPORT") {
        write_frame_report(Path::new(&report_path), &frame_ms)?;
    }
    Ok(outcome)
}

fn run_script<'a, B: Backend>(
    ctx: &Context,
    app: &mut App<'_>,
    terminal: &mut Terminal<B>,
    lines: impl Iterator<Item = &'a str>,
    pace_ms: u64,
    frame_ms: &mut Vec<f64>,
) -> io::Result<Outcome> {
    app.open(terminal)?;
    for line in lines {
        if let Some(outcome) = app.tick(terminal)? {
            return Ok(outcome);
        }
        let (action, arg) = line.split_once(' ').unwrap_or((line, ""));
        if action == "burst" {
            let (kind, count_str) = arg.split_once(' ').ok_or_else(|| invalid(ctx, line))?;
            let count = count_str
                .parse::<usize>()
                .ok()
                .filter(|&n| n > 0 && n <= 2_000)
                .ok_or_else(|| invalid(ctx, line))?;
            for _ in 0..count {
                let (outcome, redraw) = match kind {
                    "list-down" => app.key(key(KeyCode::Down), Instant::now()),
                    "list-up" => app.key(key(KeyCode::Up), Instant::now()),
                    "wheel-up" | "wheel-down" => {
                        let (col, row) = app
                            .layout_rects
                            .preview
                            .map(|r| (r.x + r.width / 2, r.y + r.height / 2))
                            .unwrap_or((80, 15));
                        let ev = MouseEvent {
                            kind: if kind == "wheel-up" {
                                MouseEventKind::ScrollUp
                            } else {
                                MouseEventKind::ScrollDown
                            },
                            column: col,
                            row,
                            modifiers: KeyModifiers::NONE,
                        };
                        app.mouse(ev, Instant::now())
                    }
                    _ => return Err(invalid(ctx, line)),
                };
                if redraw {
                    let t0 = Instant::now();
                    app.draw(terminal)?;
                    frame_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
                }
                if let Some(outcome) = outcome {
                    return Ok(outcome);
                }
                if pace_ms > 0 {
                    std::thread::sleep(Duration::from_millis(pace_ms));
                }
            }
            continue;
        }
        let keys: Vec<KeyEvent> = match (action, arg) {
            ("filter", text) => text.chars().map(|ch| key(KeyCode::Char(ch))).collect(),
            ("move", "up") => vec![key(KeyCode::Up)],
            ("move", "down") => vec![key(KeyCode::Down)],
            ("key", "esc") => vec![key(KeyCode::Esc)],
            ("key", "pgup") => vec![key(KeyCode::PageUp)],
            ("key", "pgdn") => vec![key(KeyCode::PageDown)],
            ("key", "home") => vec![key(KeyCode::Home)],
            ("key", "end") => vec![key(KeyCode::End)],
            ("key", "ctrl-d") => vec![KeyEvent::new(KeyCode::Char('d'), KeyModifiers::CONTROL)],
            ("key", "ctrl-r") => vec![KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL)],
            ("key", "ctrl-t") => vec![KeyEvent::new(KeyCode::Char('t'), KeyModifiers::CONTROL)],
            ("key", "ctrl-o") => vec![KeyEvent::new(KeyCode::Char('o'), KeyModifiers::CONTROL)],
            ("key", "ctrl-u") => vec![KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL)],
            ("key", "ctrl-l") => vec![KeyEvent::new(KeyCode::Char('l'), KeyModifiers::CONTROL)],
            ("key", "alt-up") => vec![KeyEvent::new(KeyCode::Up, KeyModifiers::ALT)],
            ("key", "alt-home") => vec![KeyEvent::new(KeyCode::Home, KeyModifiers::ALT)],
            ("key", "tab") => vec![key(KeyCode::Tab)],
            ("key", "enter") => vec![key(KeyCode::Enter)],
            ("key", ch) if ch.chars().count() == 1 => {
                vec![key(KeyCode::Char(ch.chars().next().unwrap()))]
            }
            ("picker-note", text) => std::iter::once(key(KeyCode::Char('n')))
                .chain(text.chars().map(|ch| key(KeyCode::Char(ch))))
                .chain(std::iter::once(key(KeyCode::Enter)))
                .collect(),
            ("quit", "") => vec![KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)],
            ("select", reference) => {
                if !app.select_reference(reference) {
                    return Err(invalid(ctx, line));
                }
                app.draw(terminal)?;
                continue;
            }
            ("wait", "preview") => {
                let until = Instant::now() + Duration::from_secs(10);
                while app.preview_waiting() {
                    if Instant::now() >= until {
                        return Err(io::Error::new(
                            io::ErrorKind::TimedOut,
                            ctx.lang.t("bench-preview-timeout"),
                        ));
                    }
                    std::thread::sleep(TICK);
                    if let Some(outcome) = app.tick(terminal)? {
                        return Ok(outcome);
                    }
                }
                if !app.preview_ready() {
                    return Err(io::Error::other(ctx.lang.t("bench-preview-failed")));
                }
                continue;
            }
            ("wait", "preview-window") => {
                let until = Instant::now() + Duration::from_secs(10);
                while app.preview_loading_window() {
                    if Instant::now() >= until {
                        return Err(io::Error::new(
                            io::ErrorKind::TimedOut,
                            ctx.lang.t("bench-preview-timeout"),
                        ));
                    }
                    std::thread::sleep(TICK);
                    if let Some(outcome) = app.tick(terminal)? {
                        return Ok(outcome);
                    }
                }
                app.draw(terminal)?;
                continue;
            }
            ("wait", "refresh") => {
                let until = Instant::now() + Duration::from_secs(60);
                while app.refreshing() {
                    if Instant::now() >= until {
                        return Err(io::Error::new(
                            io::ErrorKind::TimedOut,
                            ctx.lang.t("bench-refresh-timeout"),
                        ));
                    }
                    std::thread::sleep(TICK);
                    if let Some(outcome) = app.tick(terminal)? {
                        return Ok(outcome);
                    }
                }
                continue;
            }
            ("wait", millis) => {
                let ms = millis
                    .parse::<u64>()
                    .ok()
                    .filter(|&ms| ms <= 60_000)
                    .ok_or_else(|| invalid(ctx, line))?;
                let until = Instant::now() + Duration::from_millis(ms);
                while Instant::now() < until {
                    std::thread::sleep(TICK.min(until.saturating_duration_since(Instant::now())));
                    if let Some(outcome) = app.tick(terminal)? {
                        return Ok(outcome);
                    }
                }
                continue;
            }
            _ => return Err(invalid(ctx, line)),
        };
        for key in keys {
            let (outcome, redraw) = app.key(key, Instant::now());
            if redraw {
                let t0 = Instant::now();
                app.draw(terminal)?;
                frame_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
            }
            if let Some(outcome) = outcome {
                return Ok(outcome);
            }
        }
    }
    Ok(Outcome::Quit)
}

fn write_frame_report(path: &Path, samples: &[f64]) -> io::Result<()> {
    let mut sorted = samples.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let count = sorted.len();
    let percentile = |p: f64| -> f64 {
        if sorted.is_empty() {
            return 0.0;
        }
        let idx = ((count.saturating_sub(1)) as f64 * p).round() as usize;
        sorted[idx.min(count - 1)]
    };
    let p50_ms = percentile(0.50);
    let p95_ms = percentile(0.95);
    let max_ms = sorted.last().copied().unwrap_or(0.0);
    let over_16_67_ms = sorted.iter().filter(|&&ms| ms > 16.67).count();
    let payload = serde_json::json!({
        "count": count,
        "p50_ms": p50_ms,
        "p95_ms": p95_ms,
        "max_ms": max_ms,
        "over_16_67_ms": over_16_67_ms,
    });
    fs::write(
        path,
        serde_json::to_vec_pretty(&payload).map_err(io::Error::other)?,
    )
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn invalid(ctx: &Context, line: &str) -> io::Error {
    let detail = sessiontower_core::text::terminal_line(line);
    io::Error::new(
        io::ErrorKind::InvalidData,
        ctx.lang
            .t_args("bench-invalid", &[("step", detail.into_owned().into())]),
    )
}
