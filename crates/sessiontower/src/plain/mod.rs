//! Screen-reader front-end (research R17, FR-022): the list's flow as plain lines read from
//! and written to the standard streams — numbered matches, typed answers, no alternate
//! screen, no cursor movement, no colour and no animation. It shares the TUI's search, the
//! picker's card order and notes, and the CLI's commands, so it adds no logic of its own.

use crate::cmd::{Context, show};
use crate::tui::{Outcome, list::elapsed};
use sessiontower_core::{
    config::agent_installed,
    handoff::{HandoffOptions, HandoffSlice, TargetFolderMode},
    launch::resume_available,
    model::{AgentId, AgentSpec, ListScope, Session, UNTITLED},
    search::{Query, search},
    state::now_ms,
    text::terminal_line,
};
use std::io::{self, BufRead, Write};

/// Matches shown per search; a narrower search shows the rest.
const SHOWN: usize = 10;
/// Cells of a matched message line, around the matched words (FR-003).
const MESSAGE_CELLS: usize = 100;

pub(crate) fn run(
    ctx: &Context,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> io::Result<Outcome> {
    let sessions = ctx.refresh().sessions;
    if sessions.is_empty() && !ctx.agents.iter().any(|a| agent_installed(a, &ctx.env)) {
        return Ok(Outcome::NoAgents);
    }
    let lang = &ctx.lang;
    let cwd = std::env::current_dir().unwrap_or_default();
    writeln!(out, "{}", lang.t("plain-intro"))?;
    let mut query = String::new();
    loop {
        let parsed = Query::parse(&query);
        let found = search(&sessions, &parsed, &ListScope::All);
        let matches: Vec<&Session> = found.iter().map(|m| &sessions[m.index]).collect();
        let messages: Vec<Option<String>> = found
            .iter()
            .map(|m| {
                m.via_message
                    .map(|line| parsed.excerpt(&terminal_line(line), MESSAGE_CELLS))
            })
            .collect();
        list(ctx, out, &matches, &messages)?;
        let Some(answer) = ask(out, input, &lang.t("plain-choose"))? else {
            return Ok(Outcome::Quit);
        };
        match answer.as_str() {
            "q" => return Ok(Outcome::Quit),
            "n" => {
                if let Some(agent) = choose_agent(ctx, input, out, None)? {
                    return Ok(Outcome::New { agent, cwd });
                }
            }
            "" => query.clear(),
            text => match number(text, matches.len().min(SHOWN)) {
                Some(i) => {
                    if let Some(outcome) = act(ctx, input, out, matches[i])? {
                        return Ok(outcome);
                    }
                }
                None if text.chars().all(|c| c.is_ascii_digit()) => {
                    writeln!(out, "{}", lang.t("plain-invalid"))?;
                }
                None => query = text.to_string(),
            },
        }
    }
}

/// `messages[i]`: the user message that made `matches[i]` match, when its title and folder
/// did not.
fn list(
    ctx: &Context,
    out: &mut dyn Write,
    matches: &[&Session],
    messages: &[Option<String>],
) -> io::Result<()> {
    let lang = &ctx.lang;
    if matches.is_empty() {
        return writeln!(out, "{}", lang.t("plain-no-matches"));
    }
    writeln!(
        out,
        "{}",
        lang.t_args("plain-matches", &[("count", (matches.len() as u64).into())])
    )?;
    let now = now_ms();
    for (i, (session, message)) in matches.iter().zip(messages).take(SHOWN).enumerate() {
        writeln!(out, "{}. {}", i + 1, line(ctx, session, now))?;
        if let Some(message) = message {
            writeln!(
                out,
                "   {}",
                lang.t_args("plain-via-message", &[("line", message.as_str().into())])
            )?;
        }
    }
    if matches.len() > SHOWN {
        let rest = (matches.len() - SHOWN) as u64;
        writeln!(
            out,
            "{}",
            lang.t_args("plain-more", &[("count", rest.into())])
        )?;
    }
    Ok(())
}

/// `Codex · Fix login redirect · app · 2 h ago`
fn line(ctx: &Context, session: &Session, now: i64) -> String {
    let title = if session.title == UNTITLED {
        ctx.lang.t("untitled")
    } else {
        terminal_line(&session.title).into_owned()
    };
    let mut parts = vec![session.agent.display_name().to_string(), title];
    if let Some(folder) = session.cwd.as_deref().and_then(|p| p.file_name()) {
        parts.push(terminal_line(&folder.to_string_lossy()).into_owned());
    }
    let time = elapsed(&ctx.lang, now, session.last_at);
    if !time.is_empty() {
        parts.push(time);
    }
    parts.join(" · ")
}

fn act(
    ctx: &Context,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    session: &Session,
) -> io::Result<Option<Outcome>> {
    let lang = &ctx.lang;
    writeln!(out, "{}", line(ctx, session, now_ms()))?;
    loop {
        let Some(answer) = ask(out, input, &lang.t("plain-actions"))? else {
            return Ok(Some(Outcome::Quit));
        };
        match answer.as_str() {
            "r" => return Ok(Some(Outcome::Resume(session.reference()))),
            "t" => {
                let mut opts = HandoffOptions {
                    stage_bundle: ctx.config.relay.stage_bundle,
                    ..Default::default()
                };
                if let Some(to) = choose_agent_for_relay(ctx, input, out, session, &mut opts)? {
                    return Ok(Some(Outcome::Relay {
                        reference: session.reference(),
                        to,
                        options: opts,
                        preview_anchor: None,
                    }));
                }
            }
            "p" => {
                out.flush()?;
                // The CLI's own brief, printed as plain lines.
                let _ = show::brief(ctx, &session.reference(), None, false);
            }
            "b" | "" => return Ok(None),
            "q" => return Ok(Some(Outcome::Quit)),
            _ => writeln!(out, "{}", lang.t("plain-invalid"))?,
        }
    }
}

/// The relay targets (source given) or new-session agents, in the picker's order and with its
/// notes; None when the user goes back.
fn choose_agent(
    ctx: &Context,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    source: Option<AgentId>,
) -> io::Result<Option<AgentId>> {
    let lang = &ctx.lang;
    let order: Vec<&AgentSpec> = AgentId::ALL
        .into_iter()
        .filter(|id| Some(*id) != source)
        .chain(source)
        .filter_map(|id| ctx.agents.iter().find(|a| a.id == id))
        .collect();
    let cwd = std::env::current_dir().unwrap_or_default();
    let use_shell = ctx.config.launch.use_shell;
    let enabled: Vec<bool> = order
        .iter()
        .map(|agent| {
            let template = if source.is_some() {
                &agent.start_cmd
            } else {
                &agent.new_cmd
            };
            resume_available(template, &ctx.env, &cwd, use_shell)
        })
        .collect();
    let heading = if source.is_some() {
        "plain-relay-to"
    } else {
        "plain-new-with"
    };
    print_agents(out, lang, heading, &order, &enabled, source)?;
    loop {
        let Some(answer) = ask(out, input, &lang.t("plain-agent-choose"))? else {
            return Ok(None);
        };
        if answer == "b" || answer.is_empty() {
            return Ok(None);
        }
        match number(&answer, order.len()) {
            Some(i) if enabled[i] => return Ok(Some(order[i].id)),
            Some(i) => writeln!(
                out,
                "{}",
                lang.t_args(
                    "picker-disabled",
                    &[("agent", order[i].display_name.as_str().into())]
                )
            )?,
            None => writeln!(out, "{}", lang.t("plain-invalid"))?,
        }
    }
}

fn print_agents(
    out: &mut dyn Write,
    lang: &sessiontower_core::i18n::I18n,
    heading: &str,
    order: &[&AgentSpec],
    enabled: &[bool],
    source: Option<AgentId>,
) -> io::Result<()> {
    writeln!(out, "{}", lang.t(heading))?;
    for (i, (agent, enabled)) in order.iter().zip(enabled).enumerate() {
        let note = if !enabled {
            Some(lang.t("picker-not-installed"))
        } else if Some(agent.id) == source {
            Some(lang.t("picker-same-agent"))
        } else {
            None
        };
        match note {
            Some(note) => writeln!(out, "{}. {} · {note}", i + 1, agent.display_name)?,
            None => writeln!(out, "{}. {}", i + 1, agent.display_name)?,
        }
    }
    // Before the choice, as in the card picker (FR-018).
    if source.is_some() {
        writeln!(out, "{}", lang.t("plain-relay-notice"))?;
    }
    Ok(())
}

fn choose_agent_for_relay(
    ctx: &Context,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    session: &Session,
    opts: &mut HandoffOptions,
) -> io::Result<Option<AgentId>> {
    let source = session.agent;
    let lang = &ctx.lang;
    let order: Vec<&AgentSpec> = AgentId::ALL
        .into_iter()
        .filter(|id| *id != source)
        .chain([source])
        .filter_map(|id| ctx.agents.iter().find(|a| a.id == id))
        .collect();
    let cwd = std::env::current_dir().unwrap_or_default();
    let use_shell = ctx.config.launch.use_shell;
    let enabled: Vec<bool> = order
        .iter()
        .map(|agent| resume_available(&agent.start_cmd, &ctx.env, &cwd, use_shell))
        .collect();
    print_agents(out, lang, "plain-relay-to", &order, &enabled, Some(source))?;
    loop {
        let Some(answer) = ask(out, input, &lang.t("plain-relay-choose"))? else {
            return Ok(None);
        };
        match answer.as_str() {
            "b" | "" => return Ok(None),
            "n" => {
                let Some(note) = ask(out, input, &lang.t("plain-note-prompt"))? else {
                    return Ok(None);
                };
                if note.is_empty() {
                    opts.note = None;
                    writeln!(out, "{}", lang.t("plain-note-cleared"))?;
                } else {
                    writeln!(
                        out,
                        "{}",
                        lang.t_args("plain-note-saved", &[("note", terminal_line(&note).into())])
                    )?;
                    opts.note = Some(note);
                }
            }
            "s" => {
                let Some(choice) = ask(out, input, &lang.t("plain-slice-prompt"))? else {
                    return Ok(None);
                };
                let (slice, label) = match choice.as_str() {
                    "1" => (HandoffSlice::Smart, lang.t("picker-slice-smart")),
                    "2" => (
                        HandoffSlice::Last(5),
                        lang.t_args("picker-slice-last", &[("count", 5u64.into())]),
                    ),
                    "3" => (
                        HandoffSlice::Last(15),
                        lang.t_args("picker-slice-last", &[("count", 15u64.into())]),
                    ),
                    "4" => (
                        HandoffSlice::Last(30),
                        lang.t_args("picker-slice-last", &[("count", 30u64.into())]),
                    ),
                    "5" => (HandoffSlice::Full, lang.t("picker-slice-full")),
                    "b" | "" => continue,
                    _ => {
                        writeln!(out, "{}", lang.t("plain-invalid"))?;
                        continue;
                    }
                };
                opts.slice = slice;
                writeln!(
                    out,
                    "{}",
                    lang.t_args("plain-slice-set", &[("slice", label.into())])
                )?;
            }
            "d" => {
                let label = if opts.folder_mode == TargetFolderMode::Session {
                    opts.folder_mode = TargetFolderMode::Current;
                    lang.t("picker-folder-current")
                } else {
                    opts.folder_mode = TargetFolderMode::Session;
                    lang.t("picker-folder-session")
                };
                writeln!(
                    out,
                    "{}",
                    lang.t_args("plain-folder-set", &[("folder", label.into())])
                )?;
            }
            "c" | "e" => {
                let is_copy = answer == "c";
                let Ok(masker) =
                    sessiontower_core::mask::Masker::new(&ctx.config.relay.extra_secret_patterns)
                else {
                    writeln!(out, "{}", lang.t("masking-failed"))?;
                    continue;
                };
                let raw_turns = sessiontower_core::adapters::adapter(session.agent)
                    .turns(&session.transcript)
                    .map(|t| t.turns)
                    .unwrap_or_default();
                let target_dir = match &opts.folder_mode {
                    TargetFolderMode::Session => {
                        session.cwd.as_deref().unwrap_or(ctx.env.home.as_path())
                    }
                    TargetFolderMode::Current => &cwd,
                    TargetFolderMode::Path(p) => p.as_path(),
                };
                let target = if is_copy {
                    sessiontower_core::handoff::ExportTarget::Clipboard
                } else {
                    sessiontower_core::handoff::ExportTarget::File(target_dir.to_path_buf())
                };
                let exp = sessiontower_core::handoff::build_handoff_export(
                    session,
                    &raw_turns,
                    &masker,
                    opts,
                    ctx.config.relay.brief_turns,
                    target,
                    ctx.config.relay.clipboard_max_chars,
                );
                let protected = ctx.config.protected_paths(&ctx.env);
                if is_copy {
                    // Plain/screen-reader mode NEVER emits OSC 52 escape sequences.
                    let env = crate::clipboard::CopyEnv::from_process(false);
                    let outcome = crate::clipboard::copy_with_backend(
                        &exp.text,
                        &env,
                        &crate::clipboard::SystemClipboardBackend,
                        || {
                            sessiontower_core::handoff::write_export_auto(
                                target_dir,
                                &ctx.env.home,
                                session,
                                &exp.text,
                                &protected,
                            )
                            .ok()
                        },
                    );
                    if outcome.method == crate::clipboard::ClipboardMethod::Native {
                        writeln!(
                            out,
                            "{}",
                            lang.t_args(
                                "picker-copy-confirmed",
                                &[
                                    ("chars", (exp.chars as u64).into()),
                                    ("masked", (exp.masked_secrets as u64).into()),
                                ]
                            )
                        )?;
                    } else if let Some(path) = outcome.fallback_path {
                        writeln!(
                            out,
                            "{}",
                            lang.t_args(
                                "picker-copy-fallback",
                                &[("path", path.to_string_lossy().into_owned().into())]
                            )
                        )?;
                    }
                } else {
                    match sessiontower_core::handoff::write_export_auto(
                        target_dir,
                        &ctx.env.home,
                        session,
                        &exp.text,
                        &protected,
                    ) {
                        Ok(path) => writeln!(
                            out,
                            "{}",
                            lang.t_args(
                                "picker-export-saved",
                                &[
                                    ("path", path.to_string_lossy().into_owned().into()),
                                    ("chars", (exp.chars as u64).into()),
                                    ("masked", (exp.masked_secrets as u64).into()),
                                ]
                            )
                        )?,
                        Err(e) => writeln!(
                            out,
                            "{}",
                            lang.t_args("picker-export-error", &[("detail", e.to_string().into())])
                        )?,
                    }
                }
            }
            other => match number(other, order.len()) {
                Some(i) if enabled[i] => return Ok(Some(order[i].id)),
                Some(i) => writeln!(
                    out,
                    "{}",
                    lang.t_args(
                        "picker-disabled",
                        &[("agent", order[i].display_name.as_str().into())]
                    )
                )?,
                None => writeln!(out, "{}", lang.t("plain-invalid"))?,
            },
        }
    }
}

/// `1`-based answer within `count`, as a 0-based index.
fn number(text: &str, count: usize) -> Option<usize> {
    let n: usize = text.parse().ok()?;
    (1..=count).contains(&n).then(|| n - 1)
}

/// Writes the prompt (no line break, so it is read before the answer) and reads one line;
/// None at the end of input.
fn ask(out: &mut dyn Write, input: &mut dyn BufRead, prompt: &str) -> io::Result<Option<String>> {
    write!(out, "{prompt} ")?;
    out.flush()?;
    let mut line = String::new();
    if input.read_line(&mut line)? == 0 {
        writeln!(out)?;
        return Ok(None);
    }
    Ok(Some(line.trim().to_string()))
}
