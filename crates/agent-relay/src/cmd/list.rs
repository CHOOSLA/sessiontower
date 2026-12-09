//! `list` command (contracts/cli.md).

use super::Context;
use relay_core::{
    mask::{MASK, Masker},
    model::{AgentId, ListScope, Session},
    search::in_scope,
    text::terminal_line,
};
use serde::Serialize;
use std::{path::PathBuf, process::ExitCode};

#[derive(Serialize)]
struct Row {
    agent: AgentId,
    id: String,
    title: String,
    cwd: Option<String>,
    first_at: Option<String>,
    last_at: Option<String>,
    user_turns: u32,
    transcript: String,
    warnings: u32,
    diverged: bool,
}

#[derive(Serialize)]
struct SearchRow {
    #[serde(flatten)]
    session: Row,
    via_message: Option<String>,
}

fn timestamp(at: Option<i64>) -> Option<String> {
    let at = time::OffsetDateTime::from_unix_timestamp_nanos(i128::from(at?) * 1_000_000).ok()?;
    let (year, month, day) = at.to_calendar_date();
    let (hour, minute, second, millis) = at.to_hms_milli();
    let month = u8::from(month);
    let fraction = if millis == 0 {
        String::new()
    } else {
        format!(".{millis:03}")
    };
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}{fraction}Z"
    ))
}

impl Row {
    fn new(session: &Session, mask: &Masker) -> Self {
        Self {
            agent: session.agent,
            id: mask.mask_str(&session.id),
            title: mask.mask_str(&session.title),
            cwd: session
                .cwd
                .as_deref()
                .map(|path| mask.mask_str(&path.to_string_lossy())),
            first_at: timestamp(session.first_at),
            last_at: timestamp(session.last_at),
            user_turns: session.user_turns,
            transcript: mask.mask_str(&session.transcript.to_string_lossy()),
            warnings: session.warnings,
            diverged: session.diverged,
        }
    }

    fn print(&self, ctx: &Context) {
        let mark = if self.diverged {
            format!(" · {}", ctx.lang.t("diverged-marker"))
        } else {
            String::new()
        };
        println!(
            "{}:{}\t{}\t{}\t{}{mark}",
            self.agent,
            terminal_line(&self.id),
            if self.title == relay_core::model::UNTITLED {
                ctx.lang.t("untitled").into()
            } else {
                terminal_line(&self.title)
            },
            terminal_line(self.cwd.as_deref().unwrap_or("")),
            self.last_at.as_deref().unwrap_or("")
        );
    }
}

fn masked_match(masker: &Masker, session: &Session, line: &str) -> String {
    // Mask in message context too: a single line might be inside a PEM block.
    let masked_line = masker.mask_str(line);
    if let Some(message) = session
        .user_texts
        .iter()
        .find(|text| text.lines().any(|candidate| std::ptr::eq(candidate, line)))
        && let (masked, count) = masker.mask(message)
        && count > 0
        && !masked.lines().any(|candidate| candidate == masked_line)
    {
        return MASK.into();
    }
    masked_line
}

pub(crate) fn print_rows<'a>(
    ctx: &Context,
    rows: impl Iterator<Item = (&'a Session, Option<&'a str>)>,
    json: bool,
    is_search: bool,
) -> ExitCode {
    let Ok(masker) = Masker::new(&ctx.config.extra_secret_patterns) else {
        return ctx.error(1, "masking_failed", &ctx.lang.t("masking-failed"), json);
    };
    let rows = rows.map(|(session, line)| SearchRow {
        session: Row::new(session, &masker),
        via_message: line.map(|line| masked_match(&masker, session, line)),
    });
    if json {
        let sessions = if is_search {
            serde_json::to_value(rows.collect::<Vec<_>>())
        } else {
            serde_json::to_value(rows.map(|row| row.session).collect::<Vec<_>>())
        }
        .expect("session display fields serialize");
        println!("{}", serde_json::json!({"version":1, "sessions":sessions}));
    } else {
        for row in rows {
            row.session.print(ctx);
            if let Some(line) = row.via_message {
                println!("  {}", terminal_line(&line));
            }
        }
    }
    ExitCode::SUCCESS
}

pub(crate) fn run(
    ctx: &Context,
    agents: &[AgentId],
    limit: Option<usize>,
    cwd: Option<PathBuf>,
    json: bool,
) -> ExitCode {
    let result = ctx.refresh();
    let scope = cwd.map_or(ListScope::All, ListScope::CurrentFolder);
    let rows = result.sessions.iter().filter(|session| {
        (agents.is_empty() || agents.contains(&session.agent)) && in_scope(session, &scope)
    });
    print_rows(
        ctx,
        rows.take(limit.unwrap_or(usize::MAX))
            .map(|row| (row, None)),
        json,
        false,
    )
}
