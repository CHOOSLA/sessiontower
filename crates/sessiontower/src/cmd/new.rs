//! `new` command (contracts/cli.md): a new session with no message (FR-006).

use super::{Context, relay};
use sessiontower_core::{
    launch,
    model::AgentId,
    relay::{Vars, render},
    text::terminal_line,
};
use std::{path::PathBuf, process::ExitCode};

pub(crate) fn run(ctx: &Context, agent: AgentId, cwd: Option<PathBuf>, print: bool) -> ExitCode {
    let folder = match cwd.map_or_else(std::env::current_dir, Ok) {
        Ok(folder) if folder.is_dir() => folder,
        Ok(folder) => {
            let message = ctx.lang.t_args(
                "new-folder-missing",
                &[("folder", terminal_line(&folder.to_string_lossy()).into())],
            );
            return ctx.error(1, "folder_missing", &message, false);
        }
        Err(_) => ctx.env.home.clone(),
    };
    start(ctx, agent, &folder, print)
}

pub(crate) fn start(ctx: &Context, id: AgentId, folder: &std::path::Path, print: bool) -> ExitCode {
    let Some(agent) = relay::target(ctx, id, |a| &a.new_cmd, folder) else {
        return relay::unavailable(ctx, id);
    };
    let vars = Vars::default();
    if print {
        println!("{}", render(&agent.new_cmd, &vars, ctx.env.os));
        return ExitCode::SUCCESS;
    }
    match launch::start_template(
        agent,
        &agent.new_cmd,
        &vars,
        &ctx.env,
        &ctx.config.launch,
        folder,
    ) {
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(error) => relay::io_error(ctx, error),
    }
}
