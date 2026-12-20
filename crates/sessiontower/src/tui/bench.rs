use super::app::{App, Outcome, TICK};
use crate::cmd::Context;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{Terminal, backend::TestBackend};
use std::{
    fs, io,
    path::Path,
    time::{Duration, Instant},
};

pub(super) fn run(ctx: &Context, path: &Path, started: Instant) -> io::Result<Outcome> {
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
    let mut terminal = Terminal::new(TestBackend::new(100, 32))
        .expect("in-memory terminal creation is infallible");
    let mut app = App::new(ctx, started);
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
    app.open(&mut terminal)?;
    for line in lines {
        if let Some(outcome) = app.tick(&mut terminal)? {
            app.save_stats();
            return Ok(outcome);
        }
        let (action, arg) = line.split_once(' ').unwrap_or((line, ""));
        let keys: Vec<KeyEvent> = match (action, arg) {
            ("filter", text) => text.chars().map(|ch| key(KeyCode::Char(ch))).collect(),
            ("move", "up") => vec![key(KeyCode::Up)],
            ("move", "down") => vec![key(KeyCode::Down)],
            ("key", "esc") => vec![key(KeyCode::Esc)],
            ("key", "ctrl-d") => vec![KeyEvent::new(KeyCode::Char('d'), KeyModifiers::CONTROL)],
            ("key", "ctrl-t") => vec![KeyEvent::new(KeyCode::Char('t'), KeyModifiers::CONTROL)],
            ("key", "ctrl-o") => vec![KeyEvent::new(KeyCode::Char('o'), KeyModifiers::CONTROL)],
            ("key", "tab") => vec![key(KeyCode::Tab)],
            ("quit", "") => vec![KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)],
            ("select", reference) => {
                if !app.select_reference(reference) {
                    return Err(invalid(ctx, line));
                }
                app.draw(&mut terminal)?;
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
                    if let Some(outcome) = app.tick(&mut terminal)? {
                        app.save_stats();
                        return Ok(outcome);
                    }
                }
                if !app.preview_ready() {
                    return Err(io::Error::other(ctx.lang.t("bench-preview-failed")));
                }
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
                    if let Some(outcome) = app.tick(&mut terminal)? {
                        app.save_stats();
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
                    if let Some(outcome) = app.tick(&mut terminal)? {
                        app.save_stats();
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
                app.draw(&mut terminal)?;
            }
            if let Some(outcome) = outcome {
                app.save_stats();
                return Ok(outcome);
            }
        }
    }
    app.save_stats();
    Ok(Outcome::Quit)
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
