//! `relay` command (contracts/cli.md): start another agent on a session.

use super::Context;
use relay_core::{
    launch::{self, resume_available},
    mask::Masker,
    model::{AgentId, AgentSpec, Session},
    relay::{BIN_NAME, Bin, RelayError, Vars, opening_message, render, session_name},
    text::terminal_line,
};
use std::{path::Path, process::ExitCode};

pub(crate) fn run(ctx: &Context, reference: &str, to: AgentId, print: bool) -> ExitCode {
    let Ok(masker) = Masker::new(&ctx.config.extra_secret_patterns) else {
        return ctx.error(1, "masking_failed", &ctx.lang.t("masking-failed"), false);
    };
    let refresh = ctx.refresh();
    match ctx.resolve(&refresh.sessions, reference, Some(&masker), false) {
        Ok(session) => selected(ctx, session, to, &masker, print),
        Err(status) => status,
    }
}

/// A target that is disabled or not installed (exit 5).
pub(crate) fn unavailable(ctx: &Context, agent: AgentId) -> ExitCode {
    let message = ctx.lang.t_args(
        "resume-unavailable",
        &[("agent", agent.display_name().into())],
    );
    ctx.error(5, "agent_unavailable", &message, false)
}

/// The installed, enabled agent `id`, as the picker and the commands see it.
pub(crate) fn target<'a>(
    ctx: &'a Context,
    id: AgentId,
    template: impl Fn(&AgentSpec) -> &str,
    cwd: &Path,
) -> Option<&'a AgentSpec> {
    let agent = ctx.agents.iter().find(|agent| agent.id == id)?;
    resume_available(template(agent), &ctx.env, cwd, ctx.config.launch.use_shell).then_some(agent)
}

/// Everything a relay needs before it starts: the command line, and what it substitutes.
pub(crate) struct Composed {
    pub message: String,
    pub name: String,
}

pub(crate) fn compose(
    ctx: &Context,
    session: &Session,
    masker: &Masker,
    cwd: &Path,
) -> Result<Composed, ExitCode> {
    let exe = std::env::current_exe().map_err(|error| io_error(ctx, error))?;
    // The agent starts from the login shell when `use_shell` is on, and that shell may
    // rebuild PATH, so it is asked once; otherwise this process's PATH is what it inherits.
    let resolved = if ctx.config.launch.use_shell {
        launch::resolve_in_shell(BIN_NAME, &ctx.env, cwd)
    } else {
        ctx.env.which(BIN_NAME)
    };
    let refused = |key: &str| ctx.error(10, "relay_refused", &ctx.lang.t(key), false);
    let bin = match Bin::decide(&exe, resolved.as_deref()) {
        Ok(bin) => bin,
        Err(_) => return Err(refused("relay-unsafe-path")),
    };
    let message = match opening_message(&ctx.lang, session, masker, &bin) {
        Ok(message) => message,
        Err(RelayError::TooLong) => return Err(refused("relay-too-long")),
        Err(RelayError::UnsafePath(_)) => return Err(refused("relay-unsafe-path")),
    };
    Ok(Composed {
        message,
        name: session_name(session, masker, &ctx.lang),
    })
}

pub(crate) fn io_error(ctx: &Context, error: std::io::Error) -> ExitCode {
    let batch = error
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<launch::BatchFile>());
    let message = match batch {
        Some(launch::BatchFile(program)) => ctx.lang.t_args(
            "relay-batch-file",
            &[("program", terminal_line(&program.to_string_lossy()).into())],
        ),
        None => ctx.lang.t_args(
            "relay-io",
            &[("detail", terminal_line(&error.to_string()).into())],
        ),
    };
    ctx.error(1, "relay_io", &message, false)
}

pub(crate) fn selected(
    ctx: &Context,
    session: &Session,
    to: AgentId,
    masker: &Masker,
    print: bool,
) -> ExitCode {
    let (cwd, fallback) = launch::resume_folder(session.cwd.as_deref(), &ctx.env.home);
    let Some(agent) = target(ctx, to, |a| &a.start_cmd, cwd) else {
        return unavailable(ctx, to);
    };
    let composed = match compose(ctx, session, masker, cwd) {
        Ok(composed) => composed,
        Err(status) => return status,
    };
    let vars = Vars {
        prompt: Some(&composed.message),
        name: Some(&composed.name),
    };
    if print {
        println!("{}", render(&agent.start_cmd, &vars, ctx.env.os));
        return ExitCode::SUCCESS;
    }
    if fallback {
        eprintln!(
            "{}",
            ctx.lang.t_args(
                "resume-home",
                &[("folder", terminal_line(&cwd.to_string_lossy()).into())]
            )
        );
    }
    match launch::start_template(
        agent,
        &agent.start_cmd,
        &vars,
        &ctx.env,
        &ctx.config.launch,
        cwd,
    ) {
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(error) => io_error(ctx, error),
    }
}
