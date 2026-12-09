//! One adapter per agent; the only code that reads agent stores (Constitution III, VI).
//!
//! An adapter finds transcript files under the agent's home, reads them line by line into a
//! [`ScanState`] (resumable from a byte offset, so the index can parse only appended lines),
//! turns that state into a [`Session`] with the agent's side files ([`Side`]), and reads the
//! full cleaned [`Turn`] list for preview and relay.

pub mod agy;
pub mod claude;
pub mod codex;

use crate::model::{AgentId, Role, Session, Turn};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Each user message kept for search is cut to this many characters (data-model
/// `Session.user_texts`).
pub const USER_TEXT_MAX: usize = 2000;
pub(crate) const TOOL_LINE_MAX: usize = 200;

/// A transcript file found under an agent home.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub id: String,
    pub path: PathBuf,
    pub size: u64,
    pub mtime_ns: i128,
}

/// What a scan has learned so far; stored in the index between runs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanState {
    pub cwd: Option<PathBuf>,
    pub first_at: Option<i64>,
    pub last_at: Option<i64>,
    pub user_turns: u32,
    pub user_texts: Vec<String>,
    pub first_prompt: Option<String>,
    /// Title recorded inside the transcript (e.g. Claude custom or AI title).
    pub title: Option<String>,
    /// Lower-priority title from the transcript (Claude AI title when a custom one exists).
    pub title_fallback: Option<String>,
    pub seen_prompt_ids: HashSet<String>,
    pub is_subagent: bool,
    pub warnings: u32,
    /// Lines seen so far (an agent may judge a record by its position).
    pub lines: u64,
}

impl ScanState {
    /// A user or assistant message at `at`.
    pub fn spoke(&mut self, at: Option<i64>) {
        if let Some(t) = at {
            self.first_at = Some(self.first_at.map_or(t, |f| f.min(t)));
            self.last_at = Some(self.last_at.map_or(t, |l| l.max(t)));
        }
    }

    /// A real user prompt (already cleaned).
    pub fn prompt(&mut self, at: Option<i64>, text: &str) {
        self.spoke(at);
        self.user_turns += 1;
        if self.first_prompt.is_none() {
            self.first_prompt = Some(crate::text::one_line(text).chars().take(200).collect());
        }
        self.user_texts
            .push(text.chars().take(USER_TEXT_MAX).collect());
    }
}

/// Titles, folders and sub-agent marks an agent keeps outside its transcripts.
#[derive(Debug, Clone, Default)]
pub struct Side {
    pub titles: HashMap<String, String>,
    /// Second-choice titles (used when `titles` has none).
    pub titles_fallback: HashMap<String, String>,
    pub cwds: HashMap<String, PathBuf>,
    pub subagents: HashSet<String>,
    pub warnings: u32,
}

/// The full cleaned conversation of one transcript.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Turns {
    pub turns: Vec<Turn>,
    pub warnings: u32,
}

/// A line was not what the adapter expected; counted in `Session.warnings`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadRecord(pub String);

/// Cleaned turns from one record, before cross-record de-duplication.
#[derive(Default)]
pub struct TurnRecord {
    pub(crate) key: Option<String>,
    pub(crate) turns: Vec<Turn>,
}

pub trait Adapter: Send + Sync {
    fn id(&self) -> AgentId;

    /// Every transcript file of top-level sessions and sub-agents the adapter lists.
    fn discover(&self, home: &Path) -> Vec<Found>;

    /// Reads one complete line into the state.
    fn scan_line(&self, line: &[u8], st: &mut ScanState) -> Result<(), BadRecord>;

    /// Side files (titles, folders, sub-agent marks). `cache` is the tool's cache dir.
    fn side(&self, _home: &Path, _cache: &Path) -> Side {
        Side::default()
    }

    /// The session as listed.
    fn finish(&self, found: &Found, st: &ScanState, side: &Side) -> Session {
        default_finish(self.id(), found, st, side)
    }

    fn turn_record(&self, line: &[u8]) -> Result<TurnRecord, BadRecord>;

    /// The cleaned turns of one transcript, in order, duplicates removed.
    fn turns(&self, path: &Path) -> std::io::Result<Turns> {
        let mut out = Turns::default();
        out.warnings = self.visit_turns(path, &mut |mut turn| {
            if turn.role == Role::Tool
                && let Some((end, _)) = turn.text.char_indices().nth(TOOL_LINE_MAX)
            {
                turn.text.truncate(end);
            }
            out.turns.push(turn);
        })?;
        Ok(out)
    }

    /// Stream cleaned turns in forward order without holding the entire transcript in memory.
    fn visit_turns(&self, path: &Path, emit: &mut dyn FnMut(Turn)) -> std::io::Result<u32> {
        let file = File::open(path)?;
        let end = file.metadata()?.len();
        let mut reader = BufReader::new(file.take(end));
        let mut line = Vec::new();
        let mut seen = HashSet::new();
        let mut previous: Option<Turn> = None;
        let mut warnings = 0;
        loop {
            line.clear();
            if reader.read_until(b'\n', &mut line)? == 0 || !line.ends_with(b"\n") {
                break;
            }
            let body = trim_eol(&line);
            if body.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            let record = match self.turn_record(body) {
                Ok(record) => record,
                Err(_) => {
                    warnings += 1;
                    continue;
                }
            };
            if record.key.is_some_and(|key| !seen.insert(key)) {
                continue;
            }
            for turn in record.turns {
                if !retain_turn(previous.as_ref(), &turn) {
                    continue;
                }
                if let Some(prev) = previous.replace(turn) {
                    emit(prev);
                }
            }
        }
        if let Some(prev) = previous {
            emit(prev);
        }
        Ok(warnings)
    }
}

/// Title, folder and sub-agent rules shared by every agent (data-model `Session`).
pub fn default_finish(agent: AgentId, found: &Found, st: &ScanState, side: &Side) -> Session {
    let mut s = Session::new(agent, found.id.clone(), found.path.clone())
        .unwrap_or_else(|_| Session::new(agent, "?", found.path.clone()).expect("non-empty id"));
    let title = [
        side.titles.get(&found.id),
        st.title.as_ref(),
        side.titles_fallback.get(&found.id),
        st.title_fallback.as_ref(),
        st.first_prompt.as_ref(),
    ]
    .into_iter()
    .flatten()
    .find(|t| !t.trim().is_empty());
    if let Some(title) = title {
        let _ = s.set_title(crate::text::one_line(title));
    }
    s.cwd = side.cwds.get(&found.id).cloned().or_else(|| st.cwd.clone());
    s.first_at = st.first_at;
    s.last_at = st.last_at;
    s.user_turns = st.user_turns;
    s.user_texts = st.user_texts.clone();
    s.is_subagent = st.is_subagent || side.subagents.contains(&found.id);
    s.warnings = st.warnings;
    s
}

/// Reads complete lines from `start`; returns the offset after the last complete line. A last
/// line without a newline is still being written and is left for the next scan.
pub fn scan_file(
    adapter: &dyn Adapter,
    path: &Path,
    start: u64,
    st: &mut ScanState,
) -> std::io::Result<u64> {
    let mut file = File::open(path)?;
    let size = file.metadata()?.len();
    scan_open_file(adapter, &mut file, start, size, st)
}

pub(crate) fn scan_open_file(
    adapter: &dyn Adapter,
    file: &mut File,
    start: u64,
    size: u64,
    st: &mut ScanState,
) -> std::io::Result<u64> {
    file.seek(SeekFrom::Start(start))?;
    let mut r = BufReader::with_capacity(64 * 1024, file).take(size.saturating_sub(start));
    let mut pos = start;
    let mut line = Vec::new();
    loop {
        line.clear();
        let n = r.read_until(b'\n', &mut line)?;
        if n == 0 || line.last() != Some(&b'\n') {
            break;
        }
        pos += n as u64;
        let body = trim_eol(&line);
        if body.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        st.lines += 1;
        if adapter.scan_line(body, st).is_err() {
            st.warnings += 1;
        }
    }
    Ok(pos)
}

/// Complete lines of a file (partial last line dropped), for `turns`.
pub fn complete_lines(path: &Path) -> std::io::Result<Vec<Vec<u8>>> {
    let data = std::fs::read(path)?;
    let mut out = Vec::new();
    let mut rest: &[u8] = &data;
    while let Some(i) = rest.iter().position(|&b| b == b'\n') {
        let body = trim_eol(&rest[..=i]);
        if !body.iter().all(u8::is_ascii_whitespace) {
            out.push(body.to_vec());
        }
        rest = &rest[i + 1..];
    }
    Ok(out)
}

fn trim_eol(line: &[u8]) -> &[u8] {
    let mut end = line.len();
    while end > 0 && (line[end - 1] == b'\n' || line[end - 1] == b'\r') {
        end -= 1;
    }
    &line[..end]
}

/// File size and modification time in nanoseconds.
pub fn stat(path: &Path) -> Option<(u64, i128)> {
    Some(metadata_stamp(&std::fs::metadata(path).ok()?))
}

pub(crate) fn metadata_stamp(m: &std::fs::Metadata) -> (u64, i128) {
    let mtime = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos() as i128)
        .unwrap_or(0);
    (m.len(), mtime)
}

pub fn found(id: impl Into<String>, path: PathBuf) -> Option<Found> {
    let meta = std::fs::symlink_metadata(&path).ok()?;
    found_with_metadata(id, path, &meta)
}

pub fn found_entry(id: impl Into<String>, entry: &std::fs::DirEntry) -> Option<Found> {
    found_with_metadata(id, entry.path(), &entry.metadata().ok()?)
}

fn found_with_metadata(
    id: impl Into<String>,
    path: PathBuf,
    meta: &std::fs::Metadata,
) -> Option<Found> {
    if !meta.is_file() {
        return None;
    }
    let (size, mtime_ns) = metadata_stamp(meta);
    Some(Found {
        id: id.into(),
        path,
        size,
        mtime_ns,
    })
}

/// The adapter for an agent.
pub fn adapter(id: AgentId) -> &'static dyn Adapter {
    match id {
        AgentId::Claude => &claude::Claude,
        AgentId::Codex => &codex::Codex,
        AgentId::Agy => &agy::Agy,
    }
}

// ------------------------------------------------------------------------- time ---

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn num(s: &str) -> Option<i64> {
    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().ok())?
}

/// `YYYY-MM-DDTHH:MM:SS[.fff][Z|±HH:MM]` → Unix milliseconds. No zone = UTC.
pub fn parse_iso_ms(s: &str) -> Option<i64> {
    let s = s.trim();
    if s.len() < 19 || !s.is_ascii() {
        return None;
    }
    let (date, rest) = s.split_at(10);
    let mut dp = date.split('-');
    let (y, mo, d) = (num(dp.next()?)?, num(dp.next()?)?, num(dp.next()?)?);
    let rest = rest.strip_prefix(['T', ' '])?;
    if rest.as_bytes().get(2) != Some(&b':') || rest.as_bytes().get(5) != Some(&b':') {
        return None;
    }
    let (h, mi, sec) = (num(&rest[0..2])?, num(&rest[3..5])?, num(&rest[6..8])?);
    let mut tail = &rest[8..];
    let mut ms = 0;
    if let Some(frac) = tail.strip_prefix('.') {
        let digits: String = frac.chars().take_while(char::is_ascii_digit).collect();
        tail = &frac[digits.len()..];
        ms = num(&format!("{digits:0<3}")[..3]).unwrap_or(0);
    }
    let offset_min = match tail {
        "" | "Z" | "z" => 0,
        t if t.starts_with(['+', '-']) && matches!(t.len(), 3 | 5 | 6) => {
            let sign = if t.starts_with('-') { -1 } else { 1 };
            let body = t[1..].replace(':', "");
            let hh = num(body.get(0..2)?)?;
            let mm = if body.len() == 2 {
                0
            } else {
                num(body.get(2..4)?)?
            };
            if hh > 23 || mm > 59 {
                return None;
            }
            sign * (hh * 60 + mm)
        }
        _ => return None,
    };
    if dp.next().is_some()
        || !(1..=12).contains(&mo)
        || !(1..=31).contains(&d)
        || h > 23
        || mi > 59
        || sec > 60
    {
        return None;
    }
    let days = days_from_civil(y, mo, d);
    Some(((days * 86_400 + h * 3600 + mi * 60 + sec - offset_min * 60) * 1000) + ms)
}

/// Milliseconds from a number that may be seconds or milliseconds.
pub fn epoch_ms(n: i64) -> i64 {
    if n.unsigned_abs() > 100_000_000_000 {
        n
    } else {
        n * 1000
    }
}

// --------------------------------------------------------------------- helpers ---

/// Text of a message `content`: a string, or the `text` of blocks whose type is in `kinds`.
pub fn block_text(content: &serde_json::Value, kinds: &[&str]) -> String {
    match content {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(blocks) => blocks
            .iter()
            .filter_map(|b| match b {
                serde_json::Value::String(s) => Some(s.as_str()),
                serde_json::Value::Object(o) => {
                    let t = o.get("type").and_then(|t| t.as_str()).unwrap_or("");
                    kinds
                        .contains(&t)
                        .then(|| o.get("text").and_then(|x| x.as_str()))
                        .flatten()
                }
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// One line for a tool call: `<tool>: <target>` (data-model `Transcript.turns`).
pub fn tool_line(name: &str, input: &serde_json::Value) -> String {
    full_tool_line(name, input)
        .chars()
        .take(TOOL_LINE_MAX)
        .collect()
}

/// Keep the complete summary until consumers have masked it.
pub(crate) fn full_tool_line(name: &str, input: &serde_json::Value) -> String {
    const KEYS: &[&str] = &[
        "command",
        "cmd",
        "file_path",
        "path",
        "filePath",
        "pattern",
        "url",
        "query",
        "description",
        "prompt",
        "input",
        "CommandLine",
        "AbsolutePath",
        "TargetFile",
        "Path",
        "SearchPath",
        "Url",
        "Query",
        "Message",
    ];
    let input = match input {
        serde_json::Value::String(s) => {
            serde_json::from_str(s).unwrap_or_else(|_| serde_json::Value::String(s.clone()))
        }
        v => v.clone(),
    };
    let target = match &input {
        serde_json::Value::Object(o) => KEYS.iter().find_map(|k| match o.get(*k)? {
            serde_json::Value::String(s) => Some(s.clone()),
            serde_json::Value::Array(a) => Some(
                a.iter()
                    .filter_map(|x| x.as_str())
                    .collect::<Vec<_>>()
                    .join(" "),
            ),
            _ => None,
        }),
        serde_json::Value::String(s) => Some(s.clone()),
        _ => None,
    };
    match target {
        Some(t) if !t.trim().is_empty() => format!("{name}: {}", crate::text::one_line(&t)),
        _ => name.to_string(),
    }
}

/// Drops a turn that repeats the previous one exactly (resumed or re-written records).
pub fn push_turn(turns: &mut Vec<Turn>, turn: Turn) {
    if retain_turn(turns.last(), &turn) {
        turns.push(turn);
    }
}

fn retain_turn(previous: Option<&Turn>, turn: &Turn) -> bool {
    !turn.text.trim().is_empty()
        && previous
            .is_none_or(|t| t.role != turn.role || !same_turn_text(turn.role, &t.text, &turn.text))
}

pub(crate) fn same_turn_text(role: Role, left: &str, right: &str) -> bool {
    left == right
        || (role == Role::Tool
            && left
                .chars()
                .take(TOOL_LINE_MAX)
                .eq(right.chars().take(TOOL_LINE_MAX)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_times() {
        assert_eq!(parse_iso_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_iso_ms("1970-01-01T00:00:01.5Z"), Some(1500));
        assert_eq!(
            parse_iso_ms("2026-12-09T09:00:00+09:00"),
            parse_iso_ms("2026-12-09T00:00:00Z")
        );
        assert_eq!(
            parse_iso_ms("2026-09-18T07:31:21.000Z"),
            Some(1_789_716_681_000)
        );
        assert_eq!(parse_iso_ms("not a time"), None);
    }

    #[test]
    fn tool_lines() {
        let v = serde_json::json!({"command": "cargo test\n  -q"});
        assert_eq!(tool_line("Bash", &v), "Bash: cargo test -q");
        let v = serde_json::json!("{\"cmd\":[\"git\",\"status\"]}");
        assert_eq!(tool_line("shell", &v), "shell: git status");
        assert_eq!(tool_line("Think", &serde_json::json!({})), "Think");
    }
}
