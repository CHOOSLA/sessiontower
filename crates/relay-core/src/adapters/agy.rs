//! Antigravity CLI store adapter (research R5, "Antigravity decision").
//!
//! Sessions: only conversations with `<home>/brain/<id>/.system_generated/logs/transcript.jsonl`.
//! Titles: `<home>/annotations/<id>.pbtxt`, then the summary DB title, then the first prompt.
//! Folder and sub-agent marks: the summary DB, read from a validated copy in the cache dir
//! (the original is never opened with SQLite, Constitution II), then `<home>/history.jsonl`.

use super::{
    Adapter, BadRecord, Found, ScanState, Side, TurnRecord, found, full_tool_line, parse_iso_ms,
    push_turn,
};
use crate::model::{AgentId, Role, Turn};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub struct Agy;

const DB: &str = "conversation_summaries.db";
const SNAPSHOT_DIR: &str = "agy-summaries";
const TITLE_CACHE: &str = "titles-agy.bin";

fn re(cell: &'static OnceLock<Regex>, pat: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pat).expect("valid regex"))
}

/// The user's text inside `<USER_REQUEST>`, or the whole input.
pub fn clean_prompt(text: &str) -> String {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = re(&R, r"(?s)<USER_REQUEST>\s*(.*?)\s*</USER_REQUEST>");
    r.captures(text)
        .and_then(|c| c.get(1))
        .map_or(text, |m| m.as_str())
        .trim()
        .to_string()
}

/// A sub-agent conversation starts with a message from its parent (research R5).
fn is_subagent_start(v: &Value) -> bool {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = re(&R, r"\[Message\]\s+timestamp=\S+\s+sender=\S+");
    v.get("type").and_then(Value::as_str) == Some("SYSTEM_MESSAGE")
        && v.get("content")
            .and_then(Value::as_str)
            .is_some_and(|c| r.is_match(c))
}

fn time(v: &Value) -> Option<i64> {
    v.get("created_at")
        .and_then(Value::as_str)
        .and_then(parse_iso_ms)
}

/// Decodes a pbtxt string body: octal escapes are UTF-8 bytes.
pub fn decode_pbtxt(raw: &str) -> String {
    let b = raw.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 1 < b.len() {
            let n = b[i + 1];
            if (b'0'..=b'7').contains(&n) {
                let mut j = i + 1;
                let mut v: u32 = 0;
                while j < b.len() && j < i + 4 && (b'0'..=b'7').contains(&b[j]) {
                    v = v * 8 + (b[j] - b'0') as u32;
                    j += 1;
                }
                out.push((v & 0xff) as u8);
                i = j;
                continue;
            }
            let esc = match n {
                b'n' => Some(b'\n'),
                b'r' => Some(b'\r'),
                b't' => Some(b'\t'),
                b'"' => Some(b'"'),
                b'\'' => Some(b'\''),
                b'\\' => Some(b'\\'),
                _ => None,
            };
            if let Some(e) = esc {
                out.push(e);
                i += 2;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).trim().to_string()
}

pub fn pbtxt_title(text: &str) -> Option<String> {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = re(&R, r#"title\s*:\s*"((?:[^"\\]|\\.)*)""#);
    r.captures(text)
        .map(|c| decode_pbtxt(&c[1]))
        .filter(|t| !t.is_empty())
}

/// `file:///C:/x%20y` → `C:/x y`; `file:///home/u` → `/home/u`.
pub fn uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let b = rest.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        if b[i] == b'%'
            && i + 2 < b.len()
            && let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2]))
        {
            out.push((h * 16 + l) as u8);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    let s = String::from_utf8_lossy(&out).into_owned();
    let trimmed = s.trim_start_matches('/');
    Some(PathBuf::from(if trimmed.chars().nth(1) == Some(':') {
        trimmed.to_string()
    } else {
        s
    }))
}

// ------------------------------------------------------------- summary snapshot ---

/// What identifies a version of the summary DB without opening it with SQLite: sizes,
/// modification times and header bytes (DB change counter, WAL salts), read as plain bytes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceSig {
    pub db: Option<(u64, i128, Vec<u8>)>,
    pub wal: Option<(u64, i128, Vec<u8>)>,
}

fn file_sig(
    path: &Path,
    range: std::ops::Range<usize>,
) -> io::Result<Option<(u64, i128, Vec<u8>)>> {
    let mut file = match fs::File::open(path) {
        Ok(file) => file,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(err),
    };
    let meta = file.metadata()?;
    let mtime = meta
        .modified()?
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos() as i128);
    let mut bytes = Vec::new();
    file.seek(SeekFrom::Start(range.start as u64))?;
    file.take(range.len() as u64).read_to_end(&mut bytes)?;
    Ok(Some((meta.len(), mtime, bytes)))
}

fn source_sig(home: &Path) -> io::Result<SourceSig> {
    Ok(SourceSig {
        db: file_sig(&home.join(DB), 24..28)?,
        wal: file_sig(&home.join(format!("{DB}-wal")), 16..24)?,
    })
}

/// Rows read from the summary DB.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Summaries {
    pub titles: HashMap<String, String>,
    pub cwds: HashMap<String, PathBuf>,
    pub subagents: std::collections::HashSet<String>,
}

/// Reads the summary rows. `check` runs `PRAGMA quick_check` first; a snapshot already validated
/// when it was published is read without it.
fn read_summaries(db: &Path, check: bool) -> rusqlite::Result<Summaries> {
    let con =
        rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    if check {
        let result: String = con.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
        if result != "ok" {
            return Err(rusqlite::Error::InvalidQuery);
        }
    }
    let cols: Vec<String> = con
        .prepare("PRAGMA table_info(conversation_summaries)")?
        .query_map([], |r| r.get::<_, String>(1))?
        .collect::<Result<_, _>>()?;
    let has = |c: &str| cols.iter().any(|x| x == c);
    let col = |c: &str, default: &str| {
        if has(c) {
            c.to_string()
        } else {
            default.to_string()
        }
    };
    let sql = format!(
        "SELECT conversation_id, {}, {}, {}, {}, {} FROM conversation_summaries",
        col("title", "NULL"),
        col("workspace_uris", "NULL"),
        col("parent_conversation_id", "NULL"),
        col("nesting_depth", "0"),
        col("agent_name", "NULL"),
    );
    let mut out = Summaries::default();
    let mut st = con.prepare(&sql)?;
    let rows = st.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, Option<String>>(1)?,
            r.get::<_, Option<String>>(2)?,
            r.get::<_, Option<String>>(3)?,
            r.get::<_, Option<i64>>(4)?,
            r.get::<_, Option<String>>(5)?,
        ))
    })?;
    for row in rows {
        let (id, title, uris, parent, depth, agent) = row?;
        if let Some(t) = title.filter(|t| !t.trim().is_empty()) {
            out.titles.insert(id.clone(), t);
        }
        if let Some(first) = uris
            .and_then(|u| serde_json::from_str::<Vec<String>>(&u).ok())
            .and_then(|v| v.iter().find_map(|u| uri_to_path(u)))
        {
            out.cwds.insert(id.clone(), first);
        }
        let sub = parent.is_some_and(|p| !p.is_empty())
            || depth.unwrap_or(0) > 0
            || agent.is_some_and(|a| !a.is_empty());
        if sub {
            out.subagents.insert(id);
        }
    }
    drop(st);
    let parents_table: bool = con
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='conversation_parents'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map(|n| n > 0)?;
    if parents_table {
        let mut st = con.prepare("SELECT conversation_id FROM conversation_parents")?;
        for id in st.query_map([], |r| r.get::<_, String>(0))? {
            out.subagents.insert(id?);
        }
    }
    Ok(out)
}

/// `cache/agy-summaries/source.json`: which generation folder is current, for which home, and
/// the source signature it was copied from.
#[derive(Serialize, Deserialize)]
struct Snapshot {
    home: PathBuf,
    generation: String,
    source: SourceSig,
}

const LOCK_FILE: &str = "agy-summaries.lock";
const LOCK_WAIT: Duration = Duration::from_secs(5);

/// Exclusive lock shared by every launcher using this cache dir. The OS releases it when the
/// file is closed or the process dies, so a crash cannot leave it held.
fn lock_cache(cache: &Path) -> io::Result<fs::File> {
    fs::create_dir_all(cache)?;
    let file = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(cache.join(LOCK_FILE))?;
    let deadline = Instant::now() + LOCK_WAIT;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(fs::TryLockError::WouldBlock) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(fs::TryLockError::WouldBlock) => return Err(io::ErrorKind::WouldBlock.into()),
            Err(fs::TryLockError::Error(err)) => return Err(err),
        }
    }
}

/// Removes generation and staging folders other than `keep`. A crash or a reader that still had
/// an old generation open (Windows refuses to delete it) leaves them behind; the next refresh
/// under the lock retries. Returns whether everything could be removed.
fn sweep(dir: &Path, keep: Option<&str>) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return true;
    };
    let mut removed = true;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if (name.starts_with("snapshot-") || name.starts_with("staging-"))
            && keep != Some(name.as_ref())
        {
            removed &= fs::remove_dir_all(entry.path()).is_ok();
        }
    }
    removed
}

/// Brings `cache/agy-summaries/` up to date with the agent's summary DB and reads it.
/// Returns the rows and whether something went wrong (counted as a warning). Never opens the
/// original with SQLite; a failed refresh keeps the previous snapshot (research R5).
pub fn refresh_snapshot(home: &Path, cache: &Path) -> (Option<Summaries>, bool) {
    refresh_snapshot_with(home, cache, |src, dst| fs::copy(src, dst))
}

/// [`refresh_snapshot`] with the file copy replaced, so tests can change the source mid-copy.
#[doc(hidden)]
pub fn refresh_snapshot_with(
    home: &Path,
    cache: &Path,
    mut copy: impl FnMut(&Path, &Path) -> io::Result<u64>,
) -> (Option<Summaries>, bool) {
    let dir = cache.join(SNAPSHOT_DIR);
    if !dir.exists() && matches!(home.join(DB).try_exists(), Ok(false)) {
        return (None, false);
    }
    let manifest = dir.join("source.json");
    let read_manifest = || {
        fs::read(&manifest)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Snapshot>(&bytes).ok())
            .filter(|snap| {
                snap.generation.starts_with("snapshot-")
                    && snap
                        .generation
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            })
    };
    let current_rows = |stored: Option<&Snapshot>| {
        stored
            .filter(|snap| snap.home == home)
            .and_then(|snap| read_summaries(&dir.join(&snap.generation).join(DB), false).ok())
    };
    let Ok(_lock) = lock_cache(cache) else {
        // Another launcher holds the lock. It removes a generation only after publishing a
        // manifest that no longer names it, so rows read while the manifest stayed the same
        // come from a generation that existed for the whole read.
        for _ in 0..3 {
            let before = read_manifest();
            let rows = current_rows(before.as_ref());
            let after = read_manifest();
            if before.as_ref().map(|s| &s.generation) == after.as_ref().map(|s| &s.generation) {
                return (rows, true);
            }
        }
        return (None, true);
    };
    let stored = read_manifest();
    sweep(&dir, stored.as_ref().map(|snap| snap.generation.as_str()));
    let Ok(current) = source_sig(home) else {
        return (current_rows(stored.as_ref()), true);
    };
    if current.db.is_none() {
        // The source is gone, or the configured home has none: no snapshot is of use.
        let removed = fs::remove_dir_all(&dir).is_ok();
        return (None, !removed);
    }
    if stored
        .as_ref()
        .is_some_and(|snap| snap.home == home && snap.source == current)
        && let Some(rows) = current_rows(stored.as_ref())
    {
        return (Some(rows), false);
    }
    if fs::create_dir_all(&dir).is_err() {
        return (current_rows(stored.as_ref()), true);
    }

    let wal = format!("{DB}-wal");
    for _ in 0..3 {
        // Dropping `staging` removes it, so a failed try leaves nothing behind.
        let Ok(staging) = tempfile::Builder::new().prefix("staging-").tempdir_in(&dir) else {
            break;
        };
        let Ok(before) = source_sig(home) else {
            continue;
        };
        if before.db.is_none()
            || copy(&home.join(DB), &staging.path().join(DB)).is_err()
            || (before.wal.is_some() && copy(&home.join(&wal), &staging.path().join(&wal)).is_err())
            || !source_sig(home).is_ok_and(|now| now == before)
        {
            continue;
        }
        let Ok(rows) = read_summaries(&staging.path().join(DB), true) else {
            continue;
        };
        let Some(suffix) = staging.path().file_name().and_then(|name| name.to_str()) else {
            break;
        };
        let generation = suffix.replacen("staging-", "snapshot-", 1);
        let next = dir.join(&generation);
        if fs::rename(staging.path(), &next).is_err() {
            break;
        }
        if !source_sig(home).is_ok_and(|now| now == before) {
            let _ = fs::remove_dir_all(next);
            continue;
        }
        // Publishing the manifest makes the validated pair visible in one atomic write.
        let snapshot = Snapshot {
            home: home.to_owned(),
            generation,
            source: before,
        };
        let published = serde_json::to_vec(&snapshot)
            .ok()
            .is_some_and(|bytes| crate::state::write_atomic(&manifest, &bytes).is_ok());
        if !published {
            let _ = fs::remove_dir_all(next);
            break;
        }
        sweep(&dir, Some(&snapshot.generation));
        return (Some(rows), false);
    }
    (current_rows(stored.as_ref()), true)
}

// ------------------------------------------------------------------ title cache ---

/// Titles read by other parsing code (`index::PARSER`) are read again.
#[derive(Debug, Default, Serialize, Deserialize)]
struct TitleCache {
    parser: u64,
    entries: HashMap<String, (u64, i128, String)>,
}

fn annotation_titles(home: &Path, cache: &Path) -> HashMap<String, String> {
    let cache_file = cache.join(TITLE_CACHE);
    let old: TitleCache = fs::read(&cache_file)
        .ok()
        .and_then(|b| postcard::from_bytes::<TitleCache>(&b).ok())
        .filter(|cache| cache.parser == crate::index::PARSER)
        .unwrap_or_default();
    let mut new = TitleCache {
        parser: crate::index::PARSER,
        ..TitleCache::default()
    };
    let mut titles = HashMap::new();
    if let Ok(rd) = fs::read_dir(home.join("annotations")) {
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            let Some(id) = name.strip_suffix(".pbtxt") else {
                continue;
            };
            let Some((size, mtime)) = super::stat(&p) else {
                continue;
            };
            let key = p.to_string_lossy().to_string();
            let title = match old.entries.get(&key) {
                Some((s, m, t)) if *s == size && *m == mtime => t.clone(),
                _ => fs::read_to_string(&p)
                    .ok()
                    .and_then(|t| pbtxt_title(&t))
                    .unwrap_or_default(),
            };
            if !title.is_empty() {
                titles.insert(id.to_string(), title.clone());
            }
            new.entries.insert(key, (size, mtime, title));
        }
    }
    if (new.parser, &new.entries) != (old.parser, &old.entries)
        && let Ok(b) = postcard::to_allocvec(&new)
    {
        let _ = crate::state::write_atomic(&cache_file, &b);
    }
    titles
}

fn history_cwds(home: &Path) -> HashMap<String, PathBuf> {
    let mut out = HashMap::new();
    let Ok(text) = fs::read_to_string(home.join("history.jsonl")) else {
        return out;
    };
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if let (Some(id), Some(ws)) = (
            v.get("conversationId").and_then(Value::as_str),
            v.get("workspace").and_then(Value::as_str),
        ) && !ws.is_empty()
        {
            out.insert(id.to_string(), PathBuf::from(ws));
        }
    }
    out
}

impl Adapter for Agy {
    fn id(&self) -> AgentId {
        AgentId::Agy
    }

    fn discover(&self, home: &Path) -> Vec<Found> {
        let mut out = Vec::new();
        let Ok(rd) = fs::read_dir(home.join("brain")) else {
            return out;
        };
        for e in rd.flatten() {
            if !e.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let id = e.file_name().to_string_lossy().to_string();
            let p = e
                .path()
                .join(".system_generated")
                .join("logs")
                .join("transcript.jsonl");
            out.extend(found(id, p));
        }
        out
    }

    fn scan_line(&self, line: &[u8], st: &mut ScanState) -> Result<(), BadRecord> {
        let v: Value = serde_json::from_slice(line).map_err(|e| BadRecord(e.to_string()))?;
        let kind = v
            .get("type")
            .and_then(Value::as_str)
            .ok_or(BadRecord("record without type".into()))?;
        if st.lines == 1 && is_subagent_start(&v) {
            st.is_subagent = true;
        }
        match kind {
            // A prompt the user withdrew keeps its step with no content.
            "USER_INPUT" if v.get("status").and_then(Value::as_str) == Some("CLEARED") => {}
            "USER_INPUT" => {
                let c = v
                    .get("content")
                    .and_then(Value::as_str)
                    .ok_or(BadRecord("USER_INPUT without content".into()))?;
                let p = clean_prompt(c);
                if !p.is_empty() {
                    st.prompt(time(&v), &p);
                }
            }
            "PLANNER_RESPONSE" => {
                if v.get("content")
                    .and_then(Value::as_str)
                    .is_some_and(|c| !c.trim().is_empty())
                {
                    st.spoke(time(&v));
                }
            }
            "GENERIC" | "SYSTEM_MESSAGE" | "EPHEMERAL_MESSAGE" | "CHECKPOINT" | "ERROR_MESSAGE" => {
            }
            // Tool results and the restored history at the top of a resumed conversation; the
            // calls themselves are in `PLANNER_RESPONSE.tool_calls`.
            "CONVERSATION_HISTORY"
            | "RUN_COMMAND"
            | "VIEW_FILE"
            | "CODE_ACTION"
            | "LIST_DIRECTORY"
            | "MCP_TOOL"
            | "GREP_SEARCH"
            | "SEARCH_WEB"
            | "READ_URL_CONTENT"
            | "ASK_QUESTION"
            | "INVOKE_SUBAGENT"
            | "GENERATE_IMAGE"
            | "LIST_RESOURCES"
            | "READ_RESOURCE"
            | "FIND" => {}
            kind => return Err(BadRecord(format!("unknown record type {kind}"))),
        }
        Ok(())
    }

    fn side(&self, home: &Path, cache: &Path) -> Side {
        let mut side = Side {
            titles: annotation_titles(home, cache),
            cwds: history_cwds(home),
            ..Side::default()
        };
        let (rows, failed) = refresh_snapshot(home, cache);
        if failed {
            side.warnings += 1;
        }
        if let Some(rows) = rows {
            side.titles_fallback = rows.titles;
            // The summary DB is preferred over history.jsonl for folders.
            side.cwds.extend(rows.cwds);
            side.subagents = rows.subagents;
        }
        side
    }

    fn turn_record(&self, line: &[u8]) -> Result<TurnRecord, BadRecord> {
        let v: Value = serde_json::from_slice(line).map_err(|e| BadRecord(e.to_string()))?;
        let mut out = TurnRecord::default();
        let at = time(&v);
        match v.get("type").and_then(Value::as_str) {
            // Withdrawn: not counted as a prompt by `scan_line`, so not shown either.
            Some("USER_INPUT") if v.get("status").and_then(Value::as_str) == Some("CLEARED") => {}
            Some("USER_INPUT") => {
                let text = clean_prompt(v.get("content").and_then(Value::as_str).unwrap_or(""));
                push_turn(
                    &mut out.turns,
                    Turn {
                        role: Role::User,
                        at,
                        text,
                    },
                );
            }
            Some("PLANNER_RESPONSE") => {
                let text = v
                    .get("content")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                push_turn(
                    &mut out.turns,
                    Turn {
                        role: Role::Assistant,
                        at,
                        text: text.to_string(),
                    },
                );
                for call in v
                    .get("tool_calls")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    let name = call.get("name").and_then(Value::as_str).unwrap_or("tool");
                    let args = call.get("args").cloned().unwrap_or(Value::Null);
                    push_turn(
                        &mut out.turns,
                        Turn {
                            role: Role::Tool,
                            at,
                            text: full_tool_line(name, &args),
                        },
                    );
                }
            }
            // The user's choice among the agent's offered answers, after the step's time lines.
            Some("ASK_QUESTION") => {
                let content = v.get("content").and_then(Value::as_str).unwrap_or("");
                let answer: Vec<&str> = content
                    .lines()
                    .filter(|l| !l.starts_with("Created At:") && !l.starts_with("Completed At:"))
                    .filter(|l| !l.trim().is_empty())
                    .collect();
                if !answer.is_empty() {
                    push_turn(
                        &mut out.turns,
                        Turn {
                            role: Role::Tool,
                            at,
                            text: format!("ask_question → {}", answer.join(" / ")),
                        },
                    );
                }
            }
            _ => {}
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn withdrawn_prompts_are_hidden_and_picked_answers_shown() {
        let cleared = br#"{"step_index":0,"source":"USER_EXPLICIT","type":"USER_INPUT","status":"CLEARED","created_at":"2026-05-27T11:52:25Z","content":"never sent"}"#;
        assert!(Agy.turn_record(cleared).unwrap().turns.is_empty());
        let asked = "{\"step_index\":8,\"source\":\"MODEL\",\"type\":\"ASK_QUESTION\",\"status\":\"DONE\",\"created_at\":\"2026-07-13T01:12:08Z\",\"content\":\"Created At: 2026-07-13T10:12:08+09:00\\nCompleted At: 2026-07-13T10:12:12+09:00\\nA1: (Recommended) write the summary\"}";
        let turns = Agy.turn_record(asked.as_bytes()).unwrap().turns;
        assert_eq!(turns.len(), 1);
        assert_eq!(
            turns[0].text,
            "ask_question → A1: (Recommended) write the summary"
        );
    }

    #[test]
    fn pbtxt_titles_decode_octal_utf8() {
        assert_eq!(
            pbtxt_title("title: \"Fixture \\353\\214\\200\\355\\231\\224\"\n").as_deref(),
            Some("Fixture 대화")
        );
        assert_eq!(
            pbtxt_title("title: \"a \\\"q\\\"\""),
            Some("a \"q\"".into())
        );
        assert_eq!(pbtxt_title("other: 1"), None);
    }

    #[test]
    fn uris_become_paths() {
        assert_eq!(
            uri_to_path("file:///C:/work/a%20b").unwrap(),
            PathBuf::from("C:/work/a b")
        );
        assert_eq!(
            uri_to_path("file:///home/u").unwrap(),
            PathBuf::from("/home/u")
        );
        assert!(uri_to_path("C:/x").is_none());
    }

    #[test]
    fn user_request_is_unwrapped() {
        assert_eq!(
            clean_prompt("<USER_REQUEST>\nhi\n</USER_REQUEST>\n<ctx/>"),
            "hi"
        );
        assert_eq!(clean_prompt(" plain "), "plain");
    }

    #[test]
    fn timestamps_are_iso_8601() {
        let utc_ms = Some(1_789_716_681_000);
        assert_eq!(
            time(&serde_json::json!({"created_at": "2026-09-18T07:31:21Z"})),
            utc_ms
        );
        assert_eq!(
            time(&serde_json::json!({"created_at": "09/18/2026 07:31:21"})),
            None
        );
    }
}
