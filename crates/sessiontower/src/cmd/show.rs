//! `show` command (contracts/cli.md).

use super::{Context, list::Row};
use serde_json::json;
use sessiontower_core::{
    brief::{Brief, DEFAULT_TURNS, header, read_tail},
    mask::Masker,
    model::Session,
    relay::{BIN_NAME, Bin},
    text::{terminal_line, timestamp},
    transcript::Transcript,
};
use std::process::ExitCode;

pub(crate) fn brief(ctx: &Context, reference: &str, last: Option<usize>, json: bool) -> ExitCode {
    let Ok(masker) = Masker::new(&ctx.config.relay.extra_secret_patterns) else {
        return ctx.error(1, "masking_failed", &ctx.lang.t("masking-failed"), json);
    };
    let snapshot = ctx.refresh();
    let session = match ctx.resolve(&snapshot.sessions, reference, Some(&masker), json) {
        Ok(session) => session,
        Err(error) => return error,
    };
    let tail = match read_tail(
        session.agent,
        &session.transcript,
        last.unwrap_or(DEFAULT_TURNS),
        Some(&masker),
    ) {
        Ok(tail) => tail.turns,
        Err(error) => {
            let detail = terminal_line(&masker.mask_str(&ctx.lang.error(&error))).into_owned();
            let message = ctx.lang.t_args("brief-io", &[("detail", detail.into())]);
            return ctx.error(1, "brief_io", &message, json);
        }
    };
    if json {
        let tail: Vec<_> = tail
            .into_iter()
            .map(|turn| json!({"role":turn.role,"at":timestamp(turn.at),"text":turn.text}))
            .collect();
        println!(
            "{}",
            json!({"version":1,"session":Row::new(session, &masker),"tail":tail})
        );
    } else {
        let brief = Brief::from_header(header(session, &ctx.lang, Some(&masker)), tail, &ctx.lang);
        println!("{}", brief.header);
        if !brief.text.is_empty() {
            println!("\n{}", brief.text);
        }
    }
    ExitCode::SUCCESS
}

/// `<bin>` as the reading agent should call this tool: the bare name when `sessiontower` on this
/// process's PATH is this binary, else its absolute path (contracts/cli.md).
pub(crate) fn footer_bin(ctx: &Context) -> Bin {
    let Ok(exe) = std::env::current_exe() else {
        return Bin::bare();
    };
    Bin::decide(&exe, ctx.env.which(BIN_NAME).as_deref()).unwrap_or_else(|_| Bin::bare())
}

fn load(ctx: &Context, reference: &str, json: bool) -> Result<(Session, Transcript), ExitCode> {
    let Ok(masker) = Masker::new(&ctx.config.relay.extra_secret_patterns) else {
        return Err(ctx.error(1, "masking_failed", &ctx.lang.t("masking-failed"), json));
    };
    let session = ctx.resolve_fresh(reference, Some(&masker), json)?;
    match Transcript::load(&session, &masker) {
        Ok(transcript) => Ok((session, transcript)),
        Err(error) => {
            let detail = terminal_line(&masker.mask_str(&ctx.lang.error(&error))).into_owned();
            let message = ctx
                .lang
                .t_args("transcript-io", &[("detail", detail.into())]);
            Err(ctx.error(1, "transcript_io", &message, json))
        }
    }
}

/// `show <ref> --transcript [--last N | --from-turn N] [--page N]`: one page of the versioned page format.
pub(crate) fn transcript(
    ctx: &Context,
    reference: &str,
    last: Option<usize>,
    from_turn: Option<usize>,
    page: Option<usize>,
) -> ExitCode {
    let (_, transcript) = match load(ctx, reference, false) {
        Ok(loaded) => loaded,
        Err(status) => return status,
    };
    let slice = last
        .map(sessiontower_core::handoff::HandoffSlice::Last)
        .or_else(|| from_turn.map(sessiontower_core::handoff::HandoffSlice::FromTurn));
    let pages = match transcript.pages_with_slice(&footer_bin(ctx).text, slice) {
        Ok(pages) => pages,
        Err(_) => return ctx.error(10, "relay_refused", &ctx.lang.t("relay-unsafe-path"), false),
    };
    let page = page.unwrap_or(1);
    let Some(text) = page.checked_sub(1).and_then(|i| pages.get(i)) else {
        let message = ctx.lang.t_args(
            "transcript-page-range",
            &[("page", page.into()), ("total", pages.len().into())],
        );
        return ctx.error(7, "page_out_of_range", &message, false);
    };
    print!("{text}");
    ExitCode::SUCCESS
}

/// `show <ref> --json`: the whole cleaned transcript, unpaged.
pub(crate) fn json(ctx: &Context, reference: &str) -> ExitCode {
    let (session, transcript) = match load(ctx, reference, true) {
        Ok(loaded) => loaded,
        Err(status) => return status,
    };
    let Ok(masker) = Masker::new(&ctx.config.relay.extra_secret_patterns) else {
        return ctx.error(1, "masking_failed", &ctx.lang.t("masking-failed"), true);
    };
    let turns: Vec<_> = transcript
        .turns
        .iter()
        .map(|turn| json!({"role":turn.role,"at":timestamp(turn.at),"text":turn.text}))
        .collect();
    println!(
        "{}",
        json!({"version":1,"session":Row::new(&session, &masker),"turns":turns})
    );
    ExitCode::SUCCESS
}
