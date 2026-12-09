mod app;
mod bench;
mod list;
mod memory;
mod preview;

use crate::cmd::{Context, resume};
use crossterm::{
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};
use relay_core::{config::agent_installed, text::terminal_line};
use std::{
    io::{self, IsTerminal},
    path::Path,
    process::ExitCode,
    time::Instant,
};

pub(crate) fn run(ctx: &Context, script: Option<&Path>, started: Instant) -> ExitCode {
    if ctx.agents.is_empty() {
        return ctx.error(9, "no_agents", &ctx.lang.t("tui-no-agents"), false);
    }
    let result = if let Some(script) = script {
        bench::run(ctx, script, started)
    } else if io::stdin().is_terminal() && io::stdout().is_terminal() {
        interactive(ctx, started)
    } else {
        let status = if ctx
            .agents
            .iter()
            .any(|agent| agent_installed(agent, &ctx.env))
            || !ctx.refresh().sessions.is_empty()
        {
            (2, "terminal_required", "tui-terminal-required")
        } else {
            (9, "no_agents", "tui-no-agents")
        };
        return ctx.error(status.0, status.1, &ctx.lang.t(status.2), false);
    };
    match result {
        Ok(app::Outcome::Resume(reference)) => resume::run(ctx, &reference, false),
        Ok(app::Outcome::Quit) => ExitCode::SUCCESS,
        Ok(app::Outcome::NoAgents) => {
            ctx.error(9, "no_agents", &ctx.lang.t("tui-no-agents"), false)
        }
        Err(error) => ctx.error(
            1,
            "terminal_error",
            &ctx.lang.t_args(
                "tui-error",
                &[("detail", terminal_line(&error.to_string()).into())],
            ),
            false,
        ),
    }
}

fn interactive(ctx: &Context, started: Instant) -> io::Result<app::Outcome> {
    enable_raw_mode()?;
    let _restore = RestoreTerminal;
    execute!(io::stdout(), EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    terminal.hide_cursor()?;
    let mut app = app::App::new(ctx, started);
    let result = app.interact(&mut terminal);
    app.save_stats();
    result
}

struct RestoreTerminal;

impl Drop for RestoreTerminal {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen, crossterm::cursor::Show);
    }
}
