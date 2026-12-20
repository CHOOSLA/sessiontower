//! `resume` command (contracts/cli.md).

use super::Context;
use sessiontower_core::{
    adapters::claude::{Relocation, RelocationError, relocate},
    launch::{self, resume_available},
    model::{AgentId, AgentSpec, Session},
    text::terminal_line,
};
use std::{path::Path, process::ExitCode};

pub(crate) fn run(ctx: &Context, reference: &str, print: bool) -> ExitCode {
    let refresh = ctx.refresh();
    match ctx.resolve(&refresh.sessions, reference, None, false) {
        Ok(session) => selected(ctx, session, print),
        Err(status) => status,
    }
}

fn divergence(ctx: &Context) -> ExitCode {
    ctx.error(8, "diverged", &ctx.lang.t("resume-diverged"), false)
}

fn io_error(ctx: &Context, error: std::io::Error) -> ExitCode {
    let message = ctx.lang.t_args(
        "resume-io",
        &[("detail", terminal_line(&ctx.lang.error(&error)).into())],
    );
    ctx.error(1, "resume_io", &message, false)
}

pub(crate) fn selected(ctx: &Context, session: &Session, print: bool) -> ExitCode {
    if session.diverged {
        return divergence(ctx);
    }
    let agent = ctx
        .agents
        .iter()
        .find(|agent| agent.id == session.agent)
        .expect("row is from an enabled agent");
    let (cwd, fallback) = launch::resume_folder(session.cwd.as_deref(), &ctx.env.home);
    let command = match launch::resume_command(&agent.resume_cmd, &session.id, ctx.env.os) {
        Ok(command) => command,
        Err(error) => return io_error(ctx, error),
    };
    if !resume_available(
        &agent.resume_cmd,
        &ctx.env,
        cwd,
        ctx.config.launch.use_shell,
    ) {
        let message = ctx.lang.t_args(
            "resume-unavailable",
            &[("agent", agent.display_name.as_str().into())],
        );
        return ctx.error(5, "agent_unavailable", &message, false);
    }
    if print {
        println!("{command}");
        return ExitCode::SUCCESS;
    }
    if fallback {
        if agent.id == AgentId::Claude
            && let Err(status) = relocate_claude(ctx, session, agent, cwd)
        {
            return status;
        }
        eprintln!(
            "{}",
            ctx.lang.t_args(
                "resume-home",
                &[("folder", terminal_line(&cwd.to_string_lossy()).into())]
            )
        );
    }
    match launch::resume(agent, &session.id, &ctx.env, &ctx.config.launch, cwd) {
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(error) => io_error(ctx, error),
    }
}

fn relocate_claude(
    ctx: &Context,
    session: &Session,
    agent: &AgentSpec,
    cwd: &Path,
) -> Result<(), ExitCode> {
    let (key, path) = match relocate(session, &agent.home, cwd, &ctx.paths.cache) {
        Ok(Relocation::InPlace) => return Ok(()),
        Ok(Relocation::Copied(path)) => ("resume-copied", path),
        Ok(Relocation::Updated(path)) => ("resume-updated", path),
        Err(RelocationError::Diverged) => return Err(divergence(ctx)),
        Err(RelocationError::Io(error)) => return Err(io_error(ctx, error)),
    };
    eprintln!(
        "{}",
        ctx.lang.t_args(
            key,
            &[("path", terminal_line(&path.to_string_lossy()).into())]
        )
    );
    Ok(())
}
