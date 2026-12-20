//! `search` command (contracts/cli.md).

use super::{Context, list::print_rows};
use sessiontower_core::{
    model::{AgentId, ListScope},
    search::{Query, search},
};
use std::process::ExitCode;

pub(crate) fn run(
    ctx: &Context,
    query: &str,
    agents: &[AgentId],
    limit: Option<usize>,
    json: bool,
) -> ExitCode {
    let refresh = ctx.refresh();
    let hits = search(&refresh.sessions, &Query::parse(query), &ListScope::All);
    let mut rows = hits
        .iter()
        .filter(|hit| agents.is_empty() || agents.contains(&hit.session.agent))
        .peekable();
    if rows.peek().is_none() {
        return ctx.error(1, "no_match", &ctx.lang.t("search-no-match"), json);
    }
    print_rows(
        ctx,
        rows.take(limit.unwrap_or(usize::MAX))
            .map(|hit| (hit.session, hit.via_message)),
        json,
        true,
    )
}
