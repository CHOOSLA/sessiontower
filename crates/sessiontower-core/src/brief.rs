//! Read a cleaned transcript tail and cache the default preview.

use crate::{
    adapters::{Adapter, TOOL_LINE_MAX, adapter, metadata_stamp, same_turn_text},
    i18n::I18n,
    mask::Masker,
    model::{AgentId, Role, Session, Turn, UNTITLED},
    state::write_atomic,
    text::{local_time, terminal_line},
};
use std::{
    collections::{HashSet, VecDeque},
    fs::{self, File},
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::OnceLock,
    time::SystemTime,
};

pub const DEFAULT_TURNS: usize = 8;
pub const TURN_LIMIT: usize = 1200;
const BLOCK: usize = 64 * 1024;
const CACHE_LIMIT: u64 = 50_000_000;
const MAX_ENTRY: u64 = 80 * 1024;
/// Fingerprint of the code that makes briefs (build.rs).
const BRIEF: u64 = include!(concat!(env!("OUT_DIR"), "/brief.rs"));

pub struct Brief {
    pub header: String,
    pub tail: Vec<Turn>,
    pub text: String,
}

impl Brief {
    pub fn new(session: &Session, tail: Vec<Turn>, lang: &I18n) -> Self {
        Self::from_header(header(session, lang, None), tail, lang)
    }

    pub fn from_header(header: String, tail: Vec<Turn>, lang: &I18n) -> Self {
        let text = tail
            .iter()
            .map(|turn| {
                let heading = turn_heading(turn, lang);
                let body: Vec<_> = turn.text.lines().map(terminal_line).collect();
                let body = body.join("\n");
                format!("{heading}\n{body}")
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        Self { header, tail, text }
    }
}

pub fn turn_heading(turn: &Turn, lang: &I18n) -> String {
    let role = lang.t(match turn.role {
        Role::User => "brief-user",
        Role::Assistant => "brief-assistant",
        Role::Tool => "brief-tool",
    });
    if let Some(at) = local_time(turn.at) {
        format!("{role} · {at}")
    } else {
        role
    }
}

pub fn header(session: &Session, lang: &I18n, mask: Option<&Masker>) -> String {
    let clean = |value: &str| {
        let value = mask.map_or_else(|| value.to_owned(), |mask| mask.mask_str(value));
        terminal_line(&value).into_owned()
    };
    let title = if session.title == UNTITLED {
        lang.t("untitled")
    } else {
        clean(&session.title)
    };
    let unknown = || lang.t("brief-unknown");
    let id: String = clean(&session.id).chars().take(12).collect();
    let cwd = session
        .cwd
        .as_deref()
        .map_or_else(unknown, |path| clean(&path.to_string_lossy()));
    lang.t_args(
        "brief-header",
        &[
            ("agent", session.agent.display_name().into()),
            ("title", title.into()),
            ("id", id.into()),
            ("cwd", cwd.into()),
            (
                "first",
                local_time(session.first_at).unwrap_or_else(unknown).into(),
            ),
            (
                "last",
                local_time(session.last_at).unwrap_or_else(unknown).into(),
            ),
            ("turns", session.user_turns.into()),
        ],
    )
}

pub struct Tail {
    pub turns: Vec<Turn>,
    pub truncated_older: bool,
    pub transcript_bytes: u64,
    pub bytes_read: u64,
}

/// For CLI output, mask the original turn before applying the preview limit.
pub fn read_tail(
    agent: AgentId,
    path: &Path,
    limit: usize,
    mask: Option<&Masker>,
) -> io::Result<Tail> {
    let mut lines = ReverseLines::open(path)?;
    let size = lines.start;
    let adapter = adapter(agent);
    let mut turns: Vec<Turn> = Vec::new();
    let mut previous: Option<(Role, String)> = None;
    let mut raw = Vec::new();
    let mut skip_identical = false;
    let mut keys = HashSet::new();
    let mut prefix_end = 0;
    let mut replay = false;
    let mut truncated_older = false;
    if limit > 0 {
        'records: while let Some((offset, line)) = lines.next_line()? {
            if (skip_identical && raw == line) || line.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            raw = line;
            skip_identical = false;
            let Ok(record) = adapter.turn_record(&raw) else {
                continue;
            };
            skip_identical = record.key.is_some() || record.turns.len() <= 1;
            let mut record_key = record.key;
            let mut inserted_key = false;
            if let Some(ref key) = record_key
                && keys.contains(key)
            {
                replay = true;
                break;
            }
            for mut turn in record.turns.into_iter().rev() {
                if turn.text.trim().is_empty() {
                    continue;
                }
                if previous.as_ref().is_some_and(|(role, text)| {
                    *role == turn.role && same_turn_text(*role, text, &turn.text)
                }) {
                    // Forward parsing keeps the older duplicate, including its full tool text.
                    let last = turns.last_mut().expect("previous turn was collected");
                    last.at = turn.at;
                    if turn.role == Role::Tool {
                        last.text = clip(turn.role, &turn.text, mask);
                        previous = Some((turn.role, turn.text));
                    }
                    if !inserted_key {
                        if let Some(key) = record_key.take() {
                            keys.insert(key);
                        }
                        inserted_key = true;
                    }
                    continue;
                }
                if turns.len() == limit {
                    truncated_older = true;
                    prefix_end = offset;
                    break 'records;
                }
                let text = std::mem::take(&mut turn.text);
                turn.text = clip(turn.role, &text, mask);
                previous = Some((turn.role, text));
                turns.push(turn);
                if !inserted_key {
                    if let Some(key) = record_key.take() {
                        keys.insert(key);
                    }
                    inserted_key = true;
                }
            }
        }
    }
    let mut bytes_read = size - lines.start;
    if !replay && prefix_end > 0 && !keys.is_empty() {
        let (found, checked) = prefix_replays(&mut lines.file, prefix_end, adapter, &keys)?;
        bytes_read = bytes_read.saturating_add(checked);
        replay = found;
    }
    if replay {
        // An earlier instance of a reused UUID controls forward transcript order.
        // Delegate exceptional replays to that same parser.
        let mut latest = VecDeque::new();
        truncated_older = false;
        adapter.visit_turns(path, &mut |turn| {
            if limit == 0 {
                truncated_older = true;
                return;
            }
            if latest.len() == limit {
                latest.pop_front();
                truncated_older = true;
            }
            latest.push_back(turn);
        })?;
        turns = latest.into();
        for turn in &mut turns {
            turn.text = clip(turn.role, &turn.text, mask);
        }
        bytes_read = bytes_read.saturating_add(size);
    } else {
        turns.reverse();
    }
    Ok(Tail {
        turns,
        truncated_older,
        transcript_bytes: size,
        bytes_read,
    })
}

fn clip(role: Role, text: &str, mask: Option<&Masker>) -> String {
    let limit = if role == Role::Tool {
        TOOL_LINE_MAX
    } else {
        TURN_LIMIT
    };
    match mask {
        Some(mask) => mask.mask(text).0.chars().take(limit).collect(),
        None => text.chars().take(limit).collect(),
    }
}

pub(crate) fn prefix_replays(
    file: &mut File,
    end: u64,
    adapter: &dyn Adapter,
    keys: &HashSet<String>,
) -> io::Result<(bool, u64)> {
    // Only Claude records populate `TurnRecord.key` from the JSON `uuid` field.
    static UUID_FIELD: OnceLock<regex::bytes::Regex> = OnceLock::new();
    let re = UUID_FIELD.get_or_init(|| {
        regex::bytes::Regex::new(r#""uuid"\s*:\s*""#).expect("valid static uuid field regex")
    });
    file.rewind()?;
    let mut reader = BufReader::new(file.take(end));
    let mut line = Vec::new();
    let mut checked = 0;
    loop {
        line.clear();
        let n = reader.read_until(b'\n', &mut line)?;
        if n == 0 {
            return Ok((false, checked));
        }
        checked += n as u64;
        let mut offset = 0usize;
        let mut candidate = false;
        while let Some(m) = re.find(&line[offset..]) {
            let abs_start = offset + m.start();
            let abs_end = offset + m.end();
            // Skip escaped occurrences embedded inside string literals.
            if abs_start > 0 && line[abs_start - 1] == b'\\' {
                offset = abs_end;
                continue;
            }
            let rest = &line[abs_end..];
            let mut saw_backslash = false;
            let mut closed = None;
            for (i, &b) in rest.iter().enumerate() {
                if b == b'\\' {
                    saw_backslash = true;
                    break;
                }
                if b == b'"' {
                    closed = Some(&rest[..i]);
                    break;
                }
            }
            if saw_backslash {
                candidate = true;
                break;
            }
            if let Some(raw_val) = closed {
                if std::str::from_utf8(raw_val)
                    .ok()
                    .is_some_and(|val| keys.contains(val))
                {
                    candidate = true;
                    break;
                }
                offset = abs_end + raw_val.len() + 1;
            } else {
                break;
            }
        }
        if candidate
            && let Ok(record) = adapter.turn_record(&line)
            && record.key.is_some_and(|key| keys.contains(&key))
        {
            return Ok((true, checked));
        }
    }
}

pub(crate) struct ReverseLines {
    pub(crate) file: File,
    pub(crate) start: u64,
    block: Vec<u8>,
    end: usize,
    partial: bool,
}

impl ReverseLines {
    pub(crate) fn open(path: &Path) -> io::Result<Self> {
        let file = File::open(path)?;
        let start = file.metadata()?.len();
        Ok(Self {
            file,
            start,
            block: vec![0; BLOCK],
            end: 0,
            partial: true,
        })
    }

    pub(crate) fn next_line(&mut self) -> io::Result<Option<(u64, Vec<u8>)>> {
        let mut reversed = Vec::new();
        loop {
            if self.end == 0 {
                if self.start == 0 {
                    reversed.reverse();
                    return Ok((!reversed.is_empty()).then_some((0, reversed)));
                }
                self.end = self.start.min(BLOCK as u64) as usize;
                self.start -= self.end as u64;
                self.file.seek(SeekFrom::Start(self.start))?;
                self.file.read_exact(&mut self.block[..self.end])?;
            }
            let end = self.end;
            if let Some(newline) = self.block[..end].iter().rposition(|byte| *byte == b'\n') {
                self.end = newline;
                if self.partial {
                    self.partial = false;
                    continue;
                }
                reversed.extend(self.block[newline + 1..end].iter().rev());
                reversed.reverse();
                return Ok(Some((self.start + newline as u64 + 1, reversed)));
            }
            self.end = 0;
            if !self.partial {
                reversed.extend(self.block[..end].iter().rev());
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BriefKey {
    digest: u64,
    pub transcript_bytes: u64,
}

pub struct BriefCache {
    dir: PathBuf,
}

impl BriefCache {
    pub fn new(cache: &Path) -> Self {
        Self {
            dir: cache.join("brief"),
        }
    }

    pub fn key(&self, session: &Session) -> io::Result<BriefKey> {
        Self::key_for(session.agent, &session.transcript, &session.title)
    }

    pub fn key_for(agent: AgentId, path: &Path, title: &str) -> io::Result<BriefKey> {
        let stamp = metadata_stamp(&fs::metadata(path)?);
        let mut hasher = DefaultHasher::new();
        // A brief made by other code is made again.
        (1u8, BRIEF, agent, path, stamp, title).hash(&mut hasher);
        Ok(BriefKey {
            digest: hasher.finish(),
            transcript_bytes: stamp.0,
        })
    }

    fn entry(&self, key: &BriefKey) -> PathBuf {
        self.dir.join(format!("{:016x}.txt", key.digest))
    }

    pub fn get(&self, key: &BriefKey) -> Option<Vec<Turn>> {
        let path = self.entry(key);
        if !fs::symlink_metadata(&path).ok()?.is_file() {
            return None;
        }
        let mut file = File::options()
            .read(true)
            .write(true)
            .open(&path)
            .or_else(|_| File::open(path))
            .ok()?;
        let mut data = Vec::new();
        (&mut file)
            .take(MAX_ENTRY + 1)
            .read_to_end(&mut data)
            .ok()?;
        if data.len() as u64 > MAX_ENTRY {
            return None;
        }
        let tail: Vec<Turn> = serde_json::from_slice(&data).ok()?;
        if tail.len() > DEFAULT_TURNS
            || tail
                .iter()
                .any(|turn| turn.text.chars().count() > TURN_LIMIT)
        {
            return None;
        }
        let _ = file.set_modified(SystemTime::now());
        Some(tail)
    }

    pub fn store(&self, key: &BriefKey, tail: &[Turn]) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.dir.join("prune.lock"))?;
        lock.try_lock().map_err(io::Error::from)?;
        let data = serde_json::to_vec(tail).map_err(io::Error::other)?;
        write_atomic(&self.entry(key), &data)?;
        self.prune()
    }

    fn prune(&self) -> io::Result<()> {
        let mut size = 0;
        let mut entries = Vec::new();
        for entry in fs::read_dir(&self.dir)?.flatten() {
            let path = entry.path();
            let is_entry = path.extension().is_some_and(|ext| ext == "txt")
                && path
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .is_some_and(|stem| {
                        stem.len() == 16 && stem.bytes().all(|b| b.is_ascii_hexdigit())
                    });
            if !is_entry || !entry.file_type().is_ok_and(|kind| kind.is_file()) {
                continue;
            }
            if let Ok(meta) = entry.metadata()
                && meta.is_file()
            {
                size += meta.len();
                entries.push((
                    meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                    meta.len(),
                    path,
                ));
            }
        }
        entries.sort_unstable();
        for (_, bytes, path) in entries {
            if size <= CACHE_LIMIT {
                break;
            }
            if fs::remove_file(path).is_ok() {
                size -= bytes;
            }
        }
        Ok(())
    }
}
