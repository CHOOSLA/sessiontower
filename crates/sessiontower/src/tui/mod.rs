mod app;
mod art;
mod bench;
pub(crate) mod list;
mod markdown;
mod memory;
mod osc;
mod picker;
pub(crate) mod preview;
#[cfg(test)]
mod probe;
pub(crate) mod theme;

pub(crate) use app::Outcome;

use crate::cmd::{Context, new, relay, resume};
use crossterm::{
    event::{DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};
use sessiontower_core::{config::agent_installed, text::terminal_line};
use std::{
    io::{self, IsTerminal},
    path::Path,
    process::ExitCode,
    time::Instant,
};

pub(crate) fn run(ctx: &mut Context, script: Option<&Path>, started: Instant) -> ExitCode {
    if ctx.agents.is_empty() {
        return ctx.error(9, "no_agents", &ctx.lang.t("tui-no-agents"), false);
    }
    let result = if let Some(script) = script {
        bench::run(ctx, script, started)
    } else if ctx.config.ui.screen_reader {
        crate::plain::run(ctx, &mut io::stdin().lock(), &mut io::stdout().lock())
    } else if io::stdin().is_terminal() && io::stdout().is_terminal() {
        interactive(ctx, started)
    } else {
        let status = if ctx
            .agents
            .iter()
            .any(|agent| agent_installed(agent, &ctx.env))
            || !ctx.refresh().sessions.is_empty()
        {
            (11, "terminal_required", "tui-terminal-required")
        } else {
            (9, "no_agents", "tui-no-agents")
        };
        return ctx.error(status.0, status.1, &ctx.lang.t(status.2), false);
    };
    if script.is_some() {
        // A benchmark measures the list and picker; it never starts an agent.
        return match result {
            Ok(_) => ExitCode::SUCCESS,
            Err(error) => ctx.error(
                1,
                "terminal_error",
                &ctx.lang.t_args(
                    "tui-error",
                    &[("detail", terminal_line(&ctx.lang.error(&error)).into())],
                ),
                false,
            ),
        };
    }
    match result {
        Ok(app::Outcome::Resume(reference)) => resume::run(ctx, &reference, false),
        Ok(app::Outcome::Relay {
            reference,
            to,
            options,
            preview_anchor,
        }) => relay::run_from_tui(ctx, &reference, to, &options, preview_anchor.as_ref()),
        Ok(app::Outcome::New { agent, cwd }) => new::start(ctx, agent, &cwd, false),
        Ok(app::Outcome::Quit) => ExitCode::SUCCESS,
        Ok(app::Outcome::NoAgents) => {
            ctx.error(9, "no_agents", &ctx.lang.t("tui-no-agents"), false)
        }
        Err(error) => ctx.error(
            1,
            "terminal_error",
            &ctx.lang.t_args(
                "tui-error",
                &[("detail", terminal_line(&ctx.lang.error(&error)).into())],
            ),
            false,
        ),
    }
}

fn interactive(ctx: &mut Context, started: Instant) -> io::Result<app::Outcome> {
    enable_raw_mode()?;
    let mouse_captured = std::rc::Rc::new(std::cell::Cell::new(false));
    let _restore = RestoreTerminal {
        mouse_captured: std::rc::Rc::clone(&mouse_captured),
    };
    execute!(io::stdout(), EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    terminal.hide_cursor()?;
    let (result, lang) = {
        let mut app = app::App::new(ctx, started);
        let enable_mouse = std::rc::Rc::clone(&mouse_captured);
        let result = app.interact(&mut terminal, || {
            execute!(io::stdout(), EnableMouseCapture, EnableBracketedPaste)?;
            enable_mouse.set(true);
            Ok(())
        });
        app.save_stats();
        (result, app.lang)
    };
    // Propagate any in-TUI language switch to subsequent relay/resume commands.
    ctx.lang = lang;
    result
}

struct RestoreTerminal {
    mouse_captured: std::rc::Rc<std::cell::Cell<bool>>,
}

impl Drop for RestoreTerminal {
    fn drop(&mut self) {
        if self.mouse_captured.get() {
            let _ = execute!(io::stdout(), DisableBracketedPaste, DisableMouseCapture);
        }
        let _ = execute!(io::stdout(), LeaveAlternateScreen, crossterm::cursor::Show);
        let _ = disable_raw_mode();
    }
}
