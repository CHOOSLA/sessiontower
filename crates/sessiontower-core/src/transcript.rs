//! Cleaned, paged transcript for relay and `show --transcript` (data-model `Transcript`,
//! contracts/cli.md "Transcript page format").
//!
//! The page format is part of the versioned CLI contract and is never translated: the agent
//! that reads it may run in any interface language.

use crate::{
    adapters::{TOOL_LINE_MAX, adapter},
    mask::Masker,
    model::{Role, Session, Turn, UNTITLED},
    text::{one_line, timestamp},
};
use std::io;

/// Most characters on one page, footer included (research R6).
pub const PAGE_LIMIT: usize = 20_000;
/// Page format version; follows the JSON schema MAJOR.
pub const FORMAT_VERSION: u32 = 1;

/// data-model `Transcript`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transcript {
    pub session: Session,
    /// Masked turns; tool calls are one line each.
    pub turns: Vec<Turn>,
    /// `[secret masked]` replacements in the turns and the page-1 header.
    pub masked: u32,
    /// Masked header fields.
    title: String,
    folder: Option<String>,
}

impl Transcript {
    /// Reads the session's transcript file through its adapter and masks every turn. Tool
    /// lines are masked before they are cut, so a cut never leaves part of a secret.
    pub fn load(session: &Session, masker: &Masker) -> io::Result<Transcript> {
        let mut turns = Vec::new();
        let mut masked = 0;
        adapter(session.agent).visit_turns(&session.transcript, &mut |turn| {
            let (text, count) = masker.mask(&turn.text);
            masked += count;
            let text = match turn.role {
                Role::Tool => one_line(&clean(&text))
                    .chars()
                    .take(TOOL_LINE_MAX)
                    .collect(),
                _ => clean(&text),
            };
            turns.push(Turn {
                role: turn.role,
                at: turn.at,
                text,
            });
        })?;
        Ok(Self::from_turns(session, turns, masked, masker))
    }

    /// For tests and callers that already hold masked turns.
    pub fn from_turns(
        session: &Session,
        turns: Vec<Turn>,
        mut masked: u32,
        masker: &Masker,
    ) -> Transcript {
        let mut field = |value: &str| {
            let (value, count) = masker.mask(value);
            masked += count;
            one_line(&clean(&value))
        };
        let title = if session.title == UNTITLED {
            UNTITLED.to_string()
        } else {
            field(&session.title)
        };
        let folder = session
            .cwd
            .as_deref()
            .map(|cwd| field(&cwd.to_string_lossy()));
        Transcript {
            session: session.clone(),
            turns,
            masked,
            title,
            folder,
        }
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    /// Renders every page. `bin` is how the reader calls this tool (contracts/cli.md `<bin>`);
    /// it only appears in footers.
    pub fn pages(&self, bin: &str) -> Vec<String> {
        let reference = self.session.reference();
        let header = self.header();
        // Reserve room for the longest footer this transcript could need.
        // +1 for the line end added before the footer when a split piece lacks one.
        let reserve = footer(bin, &reference, 999_999, 1_000_000).chars().count() + 1;
        let budget = PAGE_LIMIT.saturating_sub(reserve).max(2);

        let mut pages: Vec<String> = Vec::new();
        let mut page = header;
        let header_len = page.chars().count();
        let mut used = header_len;
        for turn in &self.turns {
            let block = block(turn);
            let len = block.chars().count();
            // A blank line before every headed turn that is not first on its page.
            let gap = |used: usize| usize::from(turn.role != Role::Tool && used > 0);
            let only_header = pages.is_empty() && used == header_len;
            if used > 0 && used + gap(used) + len > budget && !only_header {
                pages.push(std::mem::take(&mut page));
                used = 0;
            }
            if used + gap(used) + len <= budget {
                if gap(used) == 1 {
                    page.push('\n');
                }
                used += gap(used) + len;
                page.push_str(&block);
                continue;
            }
            // A turn longer than the room left is split inside, preferably at a line end.
            if gap(used) == 1 {
                page.push('\n');
                used += 1;
            }
            let mut rest = block.as_str();
            while !rest.is_empty() {
                let room = budget.saturating_sub(used);
                if room == 0 {
                    pages.push(std::mem::take(&mut page));
                    used = 0;
                    continue;
                }
                let piece = split_once(rest, room);
                page.push_str(piece);
                used += piece.chars().count();
                rest = &rest[piece.len()..];
                if !rest.is_empty() {
                    pages.push(std::mem::take(&mut page));
                    used = 0;
                }
            }
        }
        pages.push(page);
        let total = pages.len();
        pages
            .into_iter()
            .enumerate()
            .map(|(i, mut page)| {
                if !page.ends_with('\n') {
                    page.push('\n');
                }
                page.push_str(&footer(bin, &reference, i + 1, total));
                page
            })
            .collect()
    }

    /// The page-1 header (contracts/cli.md): agent, title, folder, time span, turn count and
    /// number of masked secrets.
    fn header(&self) -> String {
        let s = &self.session;
        let time = |at| timestamp(at).unwrap_or_else(|| "-".into());
        let tools = self.turns.iter().filter(|t| t.role == Role::Tool).count();
        format!(
            "# sessiontower transcript v{FORMAT_VERSION}\n\
             agent: {} ({})\n\
             session: {}\n\
             title: {}\n\
             folder: {}\n\
             time: {} → {}\n\
             turns: {} ({} user, {} tool calls)\n\
             masked secrets: {}\n",
            s.agent,
            s.agent.display_name(),
            s.reference(),
            self.title,
            self.folder.as_deref().unwrap_or("-"),
            time(s.first_at),
            time(s.last_at),
            self.turns.len(),
            self.turns.iter().filter(|t| t.role == Role::User).count(),
            tools,
            self.masked,
        )
    }
}

/// `— page i/n — next: …` or, on the last page, `— page n/n — end —`.
pub fn footer(bin: &str, reference: &str, page: usize, total: usize) -> String {
    if page >= total {
        format!("— page {page}/{total} — end —\n")
    } else {
        format!(
            "— page {page}/{total} — next: {bin} show {reference} --transcript --page {}\n",
            page + 1
        )
    }
}

/// One turn as text: `### <role> · <time>` and the text, or `· <tool>: <target>`.
fn block(turn: &Turn) -> String {
    match turn.role {
        Role::Tool => format!("· {}\n", turn.text),
        role => {
            let role = match role {
                Role::User => "user",
                _ => "assistant",
            };
            let heading = match timestamp(turn.at) {
                Some(at) => format!("### {role} · {at}"),
                None => format!("### {role}"),
            };
            let text = turn.text.trim_end_matches('\n');
            format!("{heading}\n{text}\n")
        }
    }
}

/// The first piece of `text` with at most `max` (≥ 1) characters: all of it when it fits,
/// else cut after the last line end in the piece's second half, else at `max` characters.
fn split_once(text: &str, max: usize) -> &str {
    let Some((end, _)) = text.char_indices().nth(max) else {
        return text;
    };
    let half = text.char_indices().nth(max / 2).map_or(0, |(i, _)| i);
    match text[half..end].rfind('\n') {
        Some(nl) => &text[..half + nl + 1],
        None => &text[..end],
    }
}

/// Keeps line breaks and tabs; other control characters (terminal escapes) become spaces.
fn clean(text: &str) -> String {
    let text = text.replace("\r\n", "\n");
    if text
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        text.chars()
            .map(|c| {
                if c.is_control() && c != '\n' && c != '\t' {
                    ' '
                } else {
                    c
                }
            })
            .collect()
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_prefers_line_ends() {
        let text = format!("{}\n{}", "a".repeat(8), "b".repeat(8));
        assert_eq!(split_once(&text, 10), "aaaaaaaa\n");
        assert_eq!(split_once("abcdefghij", 4), "abcd");
        assert_eq!(split_once("한글한글", 3), "한글한");
        assert_eq!(split_once("ab", 4), "ab");
    }

    #[test]
    fn control_characters_are_removed() {
        assert_eq!(clean("a\u{1b}[31mb\r\nc\td"), "a [31mb\nc\td");
    }
}
