//! Query parsing and matching (FR-003, research R13). Implemented in US1.
//! Shared folder and query matching for the list, search command and TUI.

use crate::model::{AgentId, ListScope, Session};
use nucleo_matcher::{
    Config, Matcher, Utf32Str,
    pattern::{Atom, AtomKind, CaseMatching, Normalization},
};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Default)]
pub struct Query {
    words: Vec<String>,
    folders: Vec<String>,
    agents: Vec<String>,
}

impl Query {
    pub fn parse(text: &str) -> Self {
        let mut query = Self::default();
        for word in text.split_whitespace() {
            if let Some(folder) = word
                .get(..4)
                .filter(|prefix| prefix.eq_ignore_ascii_case("dir:"))
                .map(|_| &word[4..])
            {
                if !folder.is_empty() {
                    query.folders.push(folder_text(folder));
                }
            } else if let Some(agent) = word
                .get(..6)
                .filter(|prefix| prefix.eq_ignore_ascii_case("agent:"))
                .map(|_| &word[6..])
            {
                if !agent.is_empty() {
                    query.agents.push(agent.to_lowercase());
                }
            } else {
                query.words.push(word.to_lowercase());
            }
        }
        query
    }

    /// Lowercased free-text search terms (excludes `dir:` and `agent:` prefixes).
    pub fn terms(&self) -> &[String] {
        &self.words
    }

    /// Whether `agent` matches every `agent:` filter token in the query.
    pub fn matches_agent(&self, agent: AgentId) -> bool {
        if self.agents.is_empty() {
            return true;
        }
        let short = agent.as_str();
        let display = agent.display_name().to_lowercase();
        self.agents
            .iter()
            .all(|token| short.starts_with(token) || display.starts_with(token))
    }

    /// Start a displayed excerpt near the first hit when the line is wider than the row.
    pub fn excerpt(&self, line: &str, cells: usize) -> String {
        use crate::text::{truncate, width};
        if width(line) <= cells {
            return line.into();
        }
        let lower = line.to_lowercase();
        let first = self
            .words
            .iter()
            .filter_map(|word| lower.find(word))
            .min()
            .unwrap_or(0);
        let mut lower_offset = 0;
        let mut left = line
            .char_indices()
            .take_while(|(_, character)| {
                let before_hit = lower_offset < first;
                lower_offset += character.to_lowercase().map(char::len_utf8).sum::<usize>();
                before_hit
            })
            .map(|(offset, _)| offset)
            .last()
            .unwrap_or(0);
        use unicode_segmentation::UnicodeSegmentation;
        if left > 0 && width(&line[..left]) > cells / 2 && cells > 1 {
            left = line[..left]
                .grapheme_indices(true)
                .rev()
                .nth((cells / 4).min(8))
                .map_or(0, |(offset, _)| offset);
            if left > 0 {
                return format!("…{}", truncate(&line[left..], cells - 1));
            }
        }
        truncate(line, cells)
    }
}

pub struct SearchMatch<'a> {
    pub index: usize,
    pub session: &'a Session,
    pub score: i64,
    pub via_message: Option<&'a str>,
}

fn folder_text(text: &str) -> String {
    let text = text.to_lowercase();
    if cfg!(windows) {
        text.replace('\\', "/")
    } else {
        text
    }
}

fn absolute_folder(path: &Path) -> PathBuf {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    #[cfg(windows)]
    let path = match path.to_str() {
        Some(s) if s.starts_with(r"\\?\UNC\") => PathBuf::from(format!(r"\\{}", &s[8..])),
        Some(s) if s.starts_with(r"\\?\") => PathBuf::from(&s[4..]),
        _ => path,
    };
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir if result.file_name().is_some() => {
                result.pop();
            }
            Component::ParentDir if result.has_root() => {}
            _ => result.push(component.as_os_str()),
        }
    }
    result
}

fn same_folder(a: &Path, b: &Path) -> bool {
    let a = absolute_folder(a);
    let b = absolute_folder(b);
    if cfg!(any(windows, target_os = "macos")) {
        folder_text(&a.to_string_lossy()) == folder_text(&b.to_string_lossy())
    } else {
        a == b
    }
}

pub fn in_scope(session: &Session, scope: &ListScope) -> bool {
    match scope {
        ListScope::All => true,
        ListScope::CurrentFolder(folder) => session
            .cwd
            .as_deref()
            .is_some_and(|cwd| same_folder(cwd, folder)),
    }
}

pub fn search<'a>(
    sessions: &'a [Session],
    query: &Query,
    scope: &ListScope,
) -> Vec<SearchMatch<'a>> {
    let atoms: Vec<_> = query
        .words
        .iter()
        .map(|word| {
            Atom::new(
                word,
                CaseMatching::Ignore,
                Normalization::Smart,
                AtomKind::Fuzzy,
                false,
            )
        })
        .collect();
    // Matcher allocates scratch space. The default unfiltered list needs none of it.
    let mut matcher = (!atoms.is_empty()).then(|| Matcher::new(Config::DEFAULT));
    let mut utf32 = Vec::new();
    let mut hits = Vec::new();

    for (index, session) in sessions
        .iter()
        .enumerate()
        .filter(|(_, session)| in_scope(session, scope) && query.matches_agent(session.agent))
    {
        let cwd = session
            .cwd
            .as_deref()
            .map(|p| p.to_string_lossy())
            .unwrap_or_default();
        if !query.folders.is_empty() {
            let folder = folder_text(&cwd);
            if !query.folders.iter().all(|needle| folder.contains(needle)) {
                continue;
            }
        }
        let mut score = 0;
        let mut missing = Vec::new();
        if let Some(matcher) = &mut matcher {
            for (word, atom) in query.words.iter().zip(&atoms) {
                let fields = [
                    session.title.as_str(),
                    cwd.as_ref(),
                    session.agent.display_name(),
                    session.agent.as_str(),
                ];
                match fields
                    .iter()
                    .filter_map(|field| atom.score(Utf32Str::new(field, &mut utf32), matcher))
                    .max()
                {
                    Some(value) => score += i64::from(value),
                    None => missing.push(word.as_str()),
                }
            }
        }
        let via_message = if missing.is_empty() {
            None
        } else {
            let Some(line) = matching_line(&session.user_texts, &missing) else {
                continue;
            };
            Some(line)
        };
        hits.push(SearchMatch {
            index,
            session,
            score,
            via_message,
        });
    }

    hits.sort_by(|a, b| {
        a.via_message
            .is_some()
            .cmp(&b.via_message.is_some())
            .then_with(|| {
                if a.via_message.is_none() {
                    b.score.cmp(&a.score)
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .then_with(|| b.session.last_at.cmp(&a.session.last_at))
    });
    hits
}

fn matching_line<'a>(messages: &'a [String], words: &[&str]) -> Option<&'a str> {
    let mut found = vec![false; words.len()];
    let mut best = (0, None);
    for line in messages.iter().flat_map(|message| message.lines()) {
        let mut count = 0;
        let lower = line.to_lowercase();
        for (word, seen) in words.iter().zip(&mut found) {
            if lower.contains(word) {
                *seen = true;
                count += 1;
            }
        }
        if count == words.len() {
            return Some(line);
        }
        if count > best.0 {
            best = (count, Some(line));
        }
    }
    found
        .into_iter()
        .all(|seen| seen)
        .then_some(best.1)
        .flatten()
}
