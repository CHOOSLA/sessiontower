//! `relay` command (contracts/cli.md): stage two-tier handoff bundles, clean tracked bundles,
//! or start another agent on a session.

use super::Context;
use crate::clipboard::{ClipboardMethod, CopyEnv, SystemClipboardBackend, copy_with_backend};
use serde_json::json;
use sessiontower_core::{
    adapters::adapter,
    config::Os,
    handoff::{
        self, DeleteOutcome, ExportError, ExportTarget, HandoffOptions, HandoffRegistry,
        HandoffSlice, StagingMode, TargetFolderMode,
    },
    launch::{self, resume_available},
    mask::Masker,
    model::{AgentId, AgentSpec, Session},
    relay::{
        BIN_NAME, Bin, RelayError, Vars, check_windows_cmd_len, opening_message_bundle,
        opening_message_command_mode, render, session_name,
    },
    state,
    text::terminal_line,
};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    process::ExitCode,
};

pub(crate) struct RelayArgs<'a> {
    pub reference: Option<&'a str>,
    pub to: Option<AgentId>,
    pub copy: bool,
    pub output: Option<Option<PathBuf>>,
    pub note: Option<String>,
    pub last: Option<usize>,
    pub from_turn: Option<usize>,
    pub full: bool,
    pub cwd: Option<&'a str>,
    pub no_bundle: bool,
    pub print: bool,
    pub clean: bool,
    pub json: bool,
}

pub(crate) fn run(ctx: &Context, args: RelayArgs<'_>) -> ExitCode {
    if args.clean {
        return run_clean(ctx, args.json);
    }
    if args.to.is_some() && args.json && !args.print {
        return ctx.error(
            2,
            "usage",
            "relay --to <agent> --json requires --print",
            true,
        );
    }
    if (args.print || args.no_bundle) && args.to.is_none() {
        return ctx.error(
            2,
            "usage",
            "--print and --no-bundle require --to <agent>",
            args.json,
        );
    }
    let Some(reference) = args.reference else {
        return ctx.error(2, "usage", &ctx.lang.t("show-usage"), args.json);
    };
    let slice = match (args.last, args.from_turn, args.full) {
        (Some(n), None, false) => HandoffSlice::Last(n),
        (None, Some(n), false) => HandoffSlice::FromTurn(n),
        (None, None, true) => HandoffSlice::Full,
        (None, None, false) => HandoffSlice::Smart,
        _ => {
            return ctx.error(
                2,
                "usage",
                "choose at most one of --last, --from-turn, or --full",
                args.json,
            );
        }
    };
    let folder_mode = match args.cwd {
        None | Some("session") => TargetFolderMode::Session,
        Some("here") => TargetFolderMode::Current,
        Some(p) => {
            let path = PathBuf::from(p);
            if !path.is_dir() {
                let msg = ctx.lang.t_args(
                    "new-folder-missing",
                    &[("folder", terminal_line(&path.to_string_lossy()).into())],
                );
                return ctx.error(1, "folder_missing", &msg, args.json);
            }
            TargetFolderMode::Path(path)
        }
    };
    let Ok(masker) = Masker::new(&ctx.config.relay.extra_secret_patterns) else {
        return ctx.error(
            1,
            "masking_failed",
            &ctx.lang.t("masking-failed"),
            args.json,
        );
    };
    let refresh = ctx.refresh();
    let opts = HandoffOptions {
        slice,
        note: args.note.filter(|s| !s.trim().is_empty()),
        folder_mode,
        stage_bundle: ctx.config.relay.stage_bundle && !args.no_bundle,
    };
    let session = match ctx.resolve(&refresh.sessions, reference, Some(&masker), args.json) {
        Ok(s) => s,
        Err(status) => return status,
    };
    if let Some(to) = args.to {
        return selected_with_options(ctx, session, to, &masker, &opts, args.print, args.json);
    }
    if args.copy {
        return run_copy(ctx, session, &masker, &opts, args.json);
    }
    if let Some(explicit_opt) = args.output {
        return run_output(ctx, session, &masker, &opts, explicit_opt, args.json);
    }
    ctx.error(
        2,
        "usage",
        "choose one of --to, --copy, --output, or --clean",
        args.json,
    )
}

fn export_target_dir<'a>(
    ctx: &'a Context,
    session: &'a Session,
    folder_mode: &'a TargetFolderMode,
    cur_dir: &'a Path,
) -> &'a Path {
    match folder_mode {
        TargetFolderMode::Session => session.cwd.as_deref().unwrap_or(ctx.env.home.as_path()),
        TargetFolderMode::Current => cur_dir,
        TargetFolderMode::Path(p) => p.as_path(),
    }
}

fn export_error(ctx: &Context, err: ExportError, json_out: bool) -> ExitCode {
    match err {
        ExportError::AlreadyExists(p) => {
            let msg = ctx.lang.t_args(
                "picker-export-error",
                &[(
                    "detail",
                    format!("{} already exists", terminal_line(&p.to_string_lossy())).into(),
                )],
            );
            ctx.error(1, "export_exists", &msg, json_out)
        }
        ExportError::UnsafeWriteTarget(detail) => {
            let msg = ctx.lang.t_args(
                "picker-export-error",
                &[("detail", terminal_line(&detail).into())],
            );
            ctx.error(1, "unsafe_write_target", &msg, json_out)
        }
        ExportError::Io(e) => {
            let msg = ctx.lang.t_args(
                "relay-io",
                &[("detail", terminal_line(&ctx.lang.error(&e)).into())],
            );
            ctx.error(1, "relay_io", &msg, json_out)
        }
    }
}

fn run_copy(
    ctx: &Context,
    session: &Session,
    masker: &Masker,
    opts: &HandoffOptions,
    json_out: bool,
) -> ExitCode {
    let raw_turns = match adapter(session.agent).turns(&session.transcript) {
        Ok(t) => t.turns,
        Err(error) => {
            let msg = ctx.lang.t_args(
                "transcript-io",
                &[("detail", terminal_line(&ctx.lang.error(&error)).into())],
            );
            return ctx.error(1, "transcript_io", &msg, json_out);
        }
    };
    let cur_dir = std::env::current_dir().unwrap_or_else(|_| ctx.env.home.clone());
    let target_dir = export_target_dir(ctx, session, &opts.folder_mode, &cur_dir);
    let protected = ctx.config.protected_paths(&ctx.env);
    let exp = handoff::build_handoff_export(
        session,
        &raw_turns,
        masker,
        opts,
        ctx.config.relay.brief_turns,
        ExportTarget::Clipboard,
        ctx.config.relay.clipboard_max_chars,
    );
    let copy_env = CopyEnv::from_process(!json_out && !ctx.config.ui.screen_reader);
    let fallback_err: RefCell<Option<ExportError>> = RefCell::new(None);
    let outcome = copy_with_backend(&exp.text, &copy_env, &SystemClipboardBackend, || {
        match handoff::write_export_auto(target_dir, &ctx.env.home, session, &exp.text, &protected)
        {
            Ok(path) => Some(path),
            Err(e) => {
                *fallback_err.borrow_mut() = Some(e);
                None
            }
        }
    });
    match outcome.method {
        ClipboardMethod::Native | ClipboardMethod::Osc52 => {
            if json_out {
                println!(
                    "{}",
                    json!({
                        "version": 1,
                        "mode": "copy",
                        "session": session.reference(),
                        "method": outcome.method.as_str(),
                        "delivery": outcome.delivery.as_str(),
                        "chars": exp.chars,
                        "omitted_older_turns": exp.omitted_older_turns,
                        "masked_secrets": exp.masked_secrets,
                        "fallback_path": null,
                    })
                );
            } else {
                let key = if outcome.method == ClipboardMethod::Native {
                    "picker-copy-confirmed"
                } else {
                    "picker-copy-osc52"
                };
                println!(
                    "{}",
                    ctx.lang.t_args(
                        key,
                        &[
                            ("chars", (exp.chars as u64).into()),
                            ("masked", (exp.masked_secrets as u64).into()),
                        ]
                    )
                );
            }
            ExitCode::SUCCESS
        }
        ClipboardMethod::FileFallback => {
            if let Some(path) = outcome.fallback_path {
                let msg = ctx.lang.t_args(
                    "picker-copy-fallback",
                    &[("path", terminal_line(&path.to_string_lossy()).into())],
                );
                if json_out {
                    println!(
                        "{}",
                        json!({
                            "version": 1,
                            "mode": "copy",
                            "session": session.reference(),
                            "method": "file_fallback",
                            "delivery": "saved_file",
                            "chars": exp.chars,
                            "omitted_older_turns": exp.omitted_older_turns,
                            "masked_secrets": exp.masked_secrets,
                            "fallback_path": path,
                        })
                    );
                }
                ctx.error(12, "clipboard_unavailable", &msg, json_out)
            } else if let Some(err) = fallback_err.into_inner() {
                export_error(ctx, err, json_out)
            } else {
                ctx.error(
                    12,
                    "clipboard_unavailable",
                    "clipboard unavailable and fallback write failed",
                    json_out,
                )
            }
        }
    }
}

fn run_output(
    ctx: &Context,
    session: &Session,
    masker: &Masker,
    opts: &HandoffOptions,
    explicit_opt: Option<PathBuf>,
    json_out: bool,
) -> ExitCode {
    let raw_turns = match adapter(session.agent).turns(&session.transcript) {
        Ok(t) => t.turns,
        Err(error) => {
            let msg = ctx.lang.t_args(
                "transcript-io",
                &[("detail", terminal_line(&ctx.lang.error(&error)).into())],
            );
            return ctx.error(1, "transcript_io", &msg, json_out);
        }
    };
    let cur_dir = std::env::current_dir().unwrap_or_else(|_| ctx.env.home.clone());
    let target_dir = export_target_dir(ctx, session, &opts.folder_mode, &cur_dir);
    let protected = ctx.config.protected_paths(&ctx.env);
    let exp = handoff::build_handoff_export(
        session,
        &raw_turns,
        masker,
        opts,
        ctx.config.relay.brief_turns,
        ExportTarget::File(target_dir.to_path_buf()),
        ctx.config.relay.clipboard_max_chars,
    );
    let written = match explicit_opt {
        Some(path) => handoff::write_export_file(&path, &exp.text, &protected).map(|()| path),
        None => {
            handoff::write_export_auto(target_dir, &ctx.env.home, session, &exp.text, &protected)
        }
    };
    let output_path = match written {
        Ok(p) => p,
        Err(err) => return export_error(ctx, err, json_out),
    };
    if json_out {
        println!(
            "{}",
            json!({
                "version": 1,
                "mode": "export",
                "session": session.reference(),
                "output_path": output_path,
                "chars": exp.chars,
                "omitted_older_turns": exp.omitted_older_turns,
                "masked_secrets": exp.masked_secrets,
            })
        );
    } else {
        println!(
            "{}",
            ctx.lang.t_args(
                "picker-export-saved",
                &[
                    ("path", terminal_line(&output_path.to_string_lossy()).into()),
                    ("chars", (exp.chars as u64).into()),
                    ("masked", (exp.masked_secrets as u64).into()),
                ]
            )
        );
    }
    ExitCode::SUCCESS
}

fn run_clean(ctx: &Context, json_out: bool) -> ExitCode {
    let protected = ctx.config.protected_paths(&ctx.env);
    let roots = vec![handoff::temp_handoff_root(&ctx.env, &ctx.paths.state)];
    let report = match HandoffRegistry::sweep_and_save(
        &ctx.paths.state,
        &roots,
        &protected,
        state::now_ms(),
        ctx.config.relay.bundle_ttl_hours,
        ctx.config.relay.max_bundles,
        true,
    ) {
        Ok(r) => r,
        Err(e) => return io_error(ctx, e),
    };
    if json_out {
        println!(
            "{}",
            json!({
                "version": 1,
                "mode": "clean",
                "removed_bundles": report.removed_bundles,
                "pruned_entries": report.pruned_entries,
                "remaining_bundles": report.remaining_bundles,
                "skipped_unverified": report.skipped_unverified,
            })
        );
    } else {
        println!(
            "{}",
            ctx.lang.t_args(
                "relay-clean-summary",
                &[
                    ("removed", (report.removed_bundles as u64).into()),
                    ("pruned", (report.pruned_entries as u64).into()),
                    ("remaining", (report.remaining_bundles as u64).into()),
                    ("skipped", (report.skipped_unverified as u64).into()),
                ]
            )
        );
    }
    ExitCode::SUCCESS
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

fn compose_command_fallback(
    ctx: &Context,
    session: &Session,
    masker: &Masker,
    cwd: &Path,
    opts: &HandoffOptions,
) -> Result<Composed, ExitCode> {
    let exe = std::env::current_exe().map_err(|error| io_error(ctx, error))?;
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
    let slice_opt = match opts.slice {
        HandoffSlice::Smart | HandoffSlice::Full => None,
        other => Some(other),
    };
    let (message, note_truncated) = match opening_message_command_mode(
        &ctx.lang,
        session,
        masker,
        &bin,
        slice_opt,
        opts.note.as_deref(),
    ) {
        Ok(res) => res,
        Err(RelayError::TooLong) => return Err(refused("relay-too-long")),
        Err(RelayError::UnsafePath(_)) => return Err(refused("relay-unsafe-path")),
    };
    if note_truncated {
        eprintln!("{}", ctx.lang.t("relay-note-truncated"));
    }
    Ok(Composed {
        message,
        name: session_name(session, masker, &ctx.lang),
    })
}

pub(crate) fn io_error(ctx: &Context, error: std::io::Error) -> ExitCode {
    let message = ctx.lang.t_args(
        "relay-io",
        &[("detail", terminal_line(&ctx.lang.error(&error)).into())],
    );
    ctx.error(1, "relay_io", &message, false)
}

fn slice_json(slice: HandoffSlice, brief_turns: usize) -> serde_json::Value {
    match slice {
        HandoffSlice::Smart => json!({ "kind": "smart", "turns": brief_turns }),
        HandoffSlice::Last(n) => json!({ "kind": "last", "turns": n }),
        HandoffSlice::FromTurn(n) => json!({ "kind": "from_turn", "from_turn": n }),
        HandoffSlice::Full => json!({ "kind": "full" }),
    }
}

pub(crate) fn run_from_tui(
    ctx: &Context,
    reference: &str,
    to: AgentId,
    opts: &HandoffOptions,
    preview_anchor: Option<&crate::tui::preview::PreviewAnchor>,
) -> ExitCode {
    let Ok(masker) = Masker::new(&ctx.config.relay.extra_secret_patterns) else {
        return ctx.error(1, "masking_failed", &ctx.lang.t("masking-failed"), false);
    };
    let refresh = ctx.refresh();
    let session = match ctx.resolve(&refresh.sessions, reference, Some(&masker), false) {
        Ok(s) => s,
        Err(status) => return status,
    };
    let mut resolved_opts = opts.clone();
    if let Some(anchor) = preview_anchor {
        match adapter(session.agent)
            .turns(&session.transcript)
            .ok()
            .and_then(|t| anchor.resolve(&t.turns).ok())
        {
            Some(slice) => resolved_opts.slice = slice,
            None => {
                eprintln!("{}", ctx.lang.t("picker-anchor-fallback"));
                resolved_opts.slice = HandoffSlice::Smart;
            }
        }
    }
    selected_with_options(ctx, session, to, &masker, &resolved_opts, false, false)
}

pub(crate) fn selected_with_options(
    ctx: &Context,
    session: &Session,
    to: AgentId,
    masker: &Masker,
    opts: &HandoffOptions,
    print: bool,
    json_out: bool,
) -> ExitCode {
    let cur_dir;
    let (cwd, fallback) = match &opts.folder_mode {
        handoff::TargetFolderMode::Session => {
            launch::resume_folder(session.cwd.as_deref(), &ctx.env.home)
        }
        handoff::TargetFolderMode::Current => {
            cur_dir = std::env::current_dir().unwrap_or_else(|_| ctx.env.home.clone());
            (cur_dir.as_path(), false)
        }
        handoff::TargetFolderMode::Path(p) => {
            if !p.is_dir() {
                let msg = ctx.lang.t_args(
                    "new-folder-missing",
                    &[("folder", terminal_line(&p.to_string_lossy()).into())],
                );
                return ctx.error(1, "folder_missing", &msg, json_out);
            }
            (p.as_path(), false)
        }
    };
    let Some(agent) = target(ctx, to, |a| &a.start_cmd, cwd) else {
        return unavailable(ctx, to);
    };
    let protected = ctx.config.protected_paths(&ctx.env);
    let now_ms = state::now_ms();
    let brief_turns = ctx.config.relay.brief_turns;

    // Read raw turns once (None if unreadable so resolve_masked_title falls back to <short-id>).
    let raw_turns = adapter(session.agent)
        .turns(&session.transcript)
        .ok()
        .map(|t| t.turns);

    if print {
        let (staging, bundle_dir, brief_path, transcript_path, composed, masked_secrets) =
            if opts.stage_bundle {
                let (st, bdir, bp, tp) = handoff::plan_bundle_paths(
                    session,
                    cwd,
                    fallback,
                    &ctx.env,
                    &ctx.paths.state,
                    &protected,
                    now_ms,
                );
                let msg = match (bp.as_deref(), tp.as_deref()) {
                    (Some(b), Some(t)) => opening_message_bundle(
                        &ctx.lang,
                        session,
                        raw_turns.as_deref(),
                        masker,
                        b,
                        t,
                        opts.note.as_deref(),
                    ),
                    _ => Err(RelayError::TooLong),
                };
                match msg {
                    Ok(message) => {
                        let brief_masked = raw_turns
                            .as_deref()
                            .map(|turns| {
                                let (_, t_m) =
                                    handoff::render_handoff_transcript(session, turns, masker);
                                let n_m = opts.note.as_deref().map_or(0, |n| masker.mask(n).1);
                                t_m + n_m
                            })
                            .unwrap_or(0);
                        (
                            st,
                            bdir,
                            bp,
                            tp,
                            Composed {
                                message,
                                name: session_name(session, masker, &ctx.lang),
                            },
                            brief_masked,
                        )
                    }
                    Err(_) => {
                        let c = match compose_command_fallback(ctx, session, masker, cwd, opts) {
                            Ok(c) => c,
                            Err(status) => return status,
                        };
                        let m = masker.mask(&c.message).1;
                        (StagingMode::CommandFallback, None, None, None, c, m)
                    }
                }
            } else {
                let c = match compose_command_fallback(ctx, session, masker, cwd, opts) {
                    Ok(c) => c,
                    Err(status) => return status,
                };
                let m = masker.mask(&c.message).1;
                (StagingMode::CommandFallback, None, None, None, c, m)
            };
        let vars = Vars {
            prompt: Some(&composed.message),
            name: Some(&composed.name),
        };
        if ctx.env.os == Os::Windows
            && check_windows_cmd_len(&agent.start_cmd, &vars, ctx.config.launch.use_shell).is_err()
        {
            return ctx.error(
                10,
                "relay_too_long",
                &ctx.lang.t("relay-too-long"),
                json_out,
            );
        }
        let command = render(&agent.start_cmd, &vars, ctx.env.os);
        if json_out {
            println!(
                "{}",
                json!({
                    "version": 1,
                    "mode": "relay_plan",
                    "session": session.reference(),
                    "to": to.as_str(),
                    "cwd": cwd,
                    "staging": staging.as_str(),
                    "bundle_dir": bundle_dir,
                    "brief_path": brief_path,
                    "transcript_path": transcript_path,
                    "slice": slice_json(opts.slice, brief_turns),
                    "masked_secrets": masked_secrets,
                    "command": command,
                })
            );
        } else {
            println!("{command}");
        }
        return ExitCode::SUCCESS;
    }

    // Automatic 60s-grace sweep before launching (never blocks first TUI frame).
    let roots = vec![handoff::temp_handoff_root(&ctx.env, &ctx.paths.state)];
    let _ = HandoffRegistry::sweep_and_save(
        &ctx.paths.state,
        &roots,
        &protected,
        now_ms,
        ctx.config.relay.bundle_ttl_hours,
        ctx.config.relay.max_bundles,
        false,
    );

    let composed = if opts.stage_bundle
        && let Some(turns) = raw_turns.as_deref()
    {
        let mut bundle = handoff::stage_bundle(
            session,
            turns,
            masker,
            opts,
            brief_turns,
            cwd,
            fallback,
            &ctx.env,
            &ctx.paths.state,
            &protected,
            now_ms,
        );
        if let Some(entry) = handoff::bundle_registry_entry(&bundle)
            && let Err(e) = HandoffRegistry::record(&ctx.paths.state, entry.clone(), &protected)
        {
            if handoff::remove_verified_bundle(&entry, &protected)
                == DeleteOutcome::SkippedUnverified
            {
                eprintln!(
                    "{}",
                    ctx.lang.t_args(
                        "relay-rollback-partial",
                        &[(
                            "path",
                            terminal_line(&entry.bundle_dir.to_string_lossy()).into()
                        )]
                    )
                );
            }
            bundle.staging = StagingMode::CommandFallback;
            bundle.fallback_reason = Some(format!("registry record failed: {e}"));
        }
        if let Some(reason) = bundle.fallback_reason.as_deref()
            && reason != "disabled"
        {
            eprintln!(
                "{}",
                ctx.lang
                    .t_args("relay-staging-fallback", &[("reason", reason.into())])
            );
        }
        match (
            bundle.staging,
            bundle.brief_path.as_deref(),
            bundle.transcript_path.as_deref(),
        ) {
            (StagingMode::Workspace | StagingMode::UserTemp, Some(bp), Some(tp)) => {
                match opening_message_bundle(
                    &ctx.lang,
                    session,
                    Some(turns),
                    masker,
                    bp,
                    tp,
                    opts.note.as_deref(),
                ) {
                    Ok(message) => Composed {
                        message,
                        name: session_name(session, masker, &ctx.lang),
                    },
                    Err(_) => match compose_command_fallback(ctx, session, masker, cwd, opts) {
                        Ok(c) => c,
                        Err(status) => return status,
                    },
                }
            }
            _ => match compose_command_fallback(ctx, session, masker, cwd, opts) {
                Ok(c) => c,
                Err(status) => return status,
            },
        }
    } else {
        match compose_command_fallback(ctx, session, masker, cwd, opts) {
            Ok(c) => c,
            Err(status) => return status,
        }
    };

    let vars = Vars {
        prompt: Some(&composed.message),
        name: Some(&composed.name),
    };
    if ctx.env.os == Os::Windows
        && check_windows_cmd_len(&agent.start_cmd, &vars, ctx.config.launch.use_shell).is_err()
    {
        return ctx.error(10, "relay_too_long", &ctx.lang.t("relay-too-long"), false);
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
