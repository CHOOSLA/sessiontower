//! `show` command (contracts/cli.md).

use super::{Context, list::Row};
use relay_core::{
    brief::{Brief, DEFAULT_TURNS, header, read_tail},
    mask::Masker,
    text::{terminal_line, timestamp},
};
use serde_json::json;
use std::process::ExitCode;

pub(crate) fn brief(ctx: &Context, reference: &str, last: Option<usize>, json: bool) -> ExitCode {
    let Ok(masker) = Masker::new(&ctx.config.extra_secret_patterns) else {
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
            let detail = terminal_line(&masker.mask_str(&error.to_string())).into_owned();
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
