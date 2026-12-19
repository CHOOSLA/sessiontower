//! Session index cache, incremental parse and de-duplication (data-model `IndexEntry`).

use crate::adapters::{Adapter, Found, ScanState, adapter, metadata_stamp, scan_open_file};
use crate::model::{AgentId, AgentSpec, Session};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// The index file; the version in the name changes whenever the stored layout or the meaning of
/// a field (such as the fingerprint) changes, so an old file is never misread.
pub const INDEX_FILE: &str = "index-v4.bin";
const OLD_INDEX_FILES: &[&str] = &["index-v1.bin", "index-v2.bin", "index-v3.bin"];
type EntryKey = (AgentId, PathBuf);

#[derive(Debug, Serialize, Deserialize)]
struct IndexEntry {
    size: u64,
    mtime_ns: i128,
    offset: u64,
    fingerprint: u64,
    state: ScanState,
    id: String,
    title: String,
    cwd: Option<PathBuf>,
    is_subagent: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Index {
    entries: BTreeMap<EntryKey, IndexEntry>,
    selected: Vec<(EntryKey, bool)>,
}

#[derive(Debug, Default)]
pub struct Refresh {
    pub sessions: Vec<Session>,
    /// Store errors, including unreadable transcripts and unavailable side files.
    /// Record errors are reported separately in `Session::warnings`.
    pub store_warnings: BTreeMap<AgentId, u32>,
}

impl Index {
    /// A missing, incompatible or corrupt cache is an empty index.
    pub fn load(cache: &Path) -> Self {
        fs::read(cache.join(INDEX_FILE))
            .ok()
            .and_then(|bytes| postcard::from_bytes(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, cache: &Path) -> io::Result<()> {
        let bytes = postcard::to_allocvec(self).map_err(io::Error::other)?;
        crate::state::write_atomic(&cache.join(INDEX_FILE), &bytes)?;
        for old in OLD_INDEX_FILES {
            let _ = fs::remove_file(cache.join(old));
        }
        Ok(())
    }

    /// Rows cached by the last refresh, in descending order of last activity.
    pub fn sessions(&self) -> Vec<Session> {
        self.read_selected(|_| true)
    }

    /// Warm-cache rows for the current configuration, including home overrides.
    pub fn sessions_for(&self, agents: &[AgentSpec]) -> Vec<Session> {
        self.read_selected(|(id, path)| {
            agents
                .iter()
                .any(|spec| spec.id == *id && path.starts_with(&spec.home))
        })
    }

    fn read_selected(&self, include: impl Fn(&EntryKey) -> bool) -> Vec<Session> {
        self.selected
            .iter()
            .filter(|(key, _)| include(key))
            .filter_map(|(key, diverged)| {
                let entry = self.entries.get(key)?;
                let mut session = Session::new(key.0, entry.id.clone(), key.1.clone()).ok()?;
                session.title = entry.title.clone();
                session.cwd = entry.cwd.clone();
                session.is_subagent = entry.is_subagent;
                session.first_at = entry.state.first_at;
                session.last_at = entry.state.last_at;
                session.user_turns = entry.state.user_turns;
                session.user_texts.clone_from(&entry.state.user_texts);
                session.warnings = entry.state.warnings;
                session.diverged = *diverged;
                Some(session)
            })
            .collect()
    }

    /// Rescans the configured agent homes. Call in the background after displaying warm rows.
    pub fn refresh(&mut self, agents: &[AgentSpec], cache: &Path) -> Refresh {
        self.refresh_only(agents, None, cache)
    }

    /// Like `refresh`, but rescans only `only`'s store when given and keeps the other configured
    /// agents' cached entries as they are (a transcript read needs one agent, not all).
    pub fn refresh_only(
        &mut self,
        agents: &[AgentSpec],
        only: Option<AgentId>,
        cache: &Path,
    ) -> Refresh {
        let mut previous = std::mem::take(&mut self.entries);
        let mut store_warnings = BTreeMap::new();
        if let Some(only) = only {
            let kept: Vec<EntryKey> = previous
                .keys()
                .filter(|(id, path)| {
                    *id != only
                        && agents
                            .iter()
                            .any(|spec| spec.id == *id && path.starts_with(&spec.home))
                })
                .cloned()
                .collect();
            for key in kept {
                let entry = previous.remove(&key).expect("key was just listed");
                self.entries.insert(key, entry);
            }
        }
        for spec in agents
            .iter()
            .filter(|spec| only.is_none_or(|id| spec.id == id))
        {
            let reader = adapter(spec.id);
            let side = reader.side(&spec.home, cache);
            let mut warnings = side.warnings;
            for file in reader.discover(&spec.home) {
                let key = (spec.id, file.path.clone());
                let old = previous.remove(&key);
                let mut entry = match scan_entry(reader, &file, old.as_ref()) {
                    Ok(Some(entry)) => entry,
                    Ok(None) => old.expect("unchanged file had a cached entry"),
                    Err(_) => {
                        warnings += 1;
                        let Some(entry) = old else { continue };
                        entry
                    }
                };
                let session = reader.finish(&file, &entry.state, &side);
                entry.title = session.title;
                entry.cwd = session.cwd;
                entry.is_subagent = session.is_subagent;
                self.entries.insert(key, entry);
            }
            store_warnings.insert(spec.id, warnings);
        }
        self.select_sessions();
        Refresh {
            sessions: self.sessions(),
            store_warnings,
        }
    }

    fn select_sessions(&mut self) {
        let mut groups: BTreeMap<_, Vec<(&EntryKey, &IndexEntry)>> = BTreeMap::new();
        for (key, entry) in &self.entries {
            if !entry.is_subagent {
                groups
                    .entry((key.0, entry.id.as_str()))
                    .or_default()
                    .push((key, entry));
            }
        }
        let mut selected = Vec::with_capacity(groups.len());
        for copies in groups.values() {
            let longest = copies.iter().max_by_key(|(_, entry)| entry.size).unwrap();
            let diverged = copies.iter().any(|(key, entry)| {
                // A copy that cannot be read now (deleted, locked) is not evidence of divergence.
                key != &longest.0 && !is_prefix(&key.1, &longest.0.1, entry.size).unwrap_or(true)
            });
            let (key, entry) = if diverged {
                copies
                    .iter()
                    .max_by_key(|(_, entry)| (entry.state.last_at, entry.size))
                    .unwrap()
            } else {
                longest
            };
            selected.push((entry.state.last_at, (*key).clone(), diverged));
        }
        selected.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        self.selected = selected
            .into_iter()
            .map(|(_, key, diverged)| (key, diverged))
            .collect();
    }
}

fn scan_entry(
    reader: &dyn Adapter,
    found: &Found,
    previous: Option<&IndexEntry>,
) -> io::Result<Option<IndexEntry>> {
    if previous.is_some_and(|entry| {
        entry.id == found.id && entry.size == found.size && entry.mtime_ns == found.mtime_ns
    }) {
        return Ok(None);
    }
    let mut file = File::open(&found.path)?;
    let (size, mtime_ns) = metadata_stamp(&file.metadata()?);
    let append = match previous {
        Some(entry) if entry.id == found.id && size > entry.size => {
            (fingerprint(&mut file, entry.offset)? == entry.fingerprint).then_some(entry)
        }
        _ => None,
    };
    let mut state = append.map_or_else(ScanState::default, |entry| entry.state.clone());
    let start = append.map_or(0, |entry| entry.offset);
    // Parsing stops at `size`: lines the agent appends meanwhile are read by the next refresh,
    // which sees a larger file and continues from `offset`.
    let offset = scan_open_file(reader, &mut file, start, size, &mut state)?;
    let fingerprint = fingerprint(&mut file, offset)?;
    Ok(Some(IndexEntry {
        size,
        mtime_ns,
        offset,
        fingerprint,
        state,
        id: found.id.clone(),
        title: String::new(),
        cwd: None,
        is_subagent: false,
    }))
}

const FNV_OFFSET: u64 = 0xcbf29ce484222325;
const HEAD: u64 = 4 * 1024;
const TAIL: u64 = 64 * 1024;

/// A growth in size can also be a replacement. Before reusing parsed state and parsing only the
/// new records, the bytes before `offset` are compared by their first 4 KiB and the last 64 KiB
/// before `offset`; hashing the whole prefix would cost a full read on every refresh.
fn fingerprint(file: &mut File, offset: u64) -> io::Result<u64> {
    let hash = fingerprint_range(file, 0, offset.min(HEAD), FNV_OFFSET)?;
    let hash = fingerprint_range(
        file,
        offset.saturating_sub(TAIL).max(offset.min(HEAD)),
        offset,
        hash,
    )?;
    Ok(hash ^ offset)
}

fn fingerprint_range(file: &mut File, start: u64, end: u64, mut hash: u64) -> io::Result<u64> {
    file.seek(SeekFrom::Start(start))?;
    let mut remaining = end - start;
    let mut buffer = [0; 32 * 1024];
    while remaining != 0 {
        let n = remaining.min(buffer.len() as u64) as usize;
        file.read_exact(&mut buffer[..n])?;
        for byte in &buffer[..n] {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3);
        }
        remaining -= n as u64;
    }
    Ok(hash)
}

fn is_prefix(short: &Path, long: &Path, bytes: u64) -> io::Result<bool> {
    same_bytes(File::open(short)?, File::open(long)?, bytes)
}

pub(crate) fn same_bytes(
    mut short: impl Read,
    mut long: impl Read,
    mut bytes: u64,
) -> io::Result<bool> {
    let (mut a, mut b) = ([0; 16 * 1024], [0; 16 * 1024]);
    while bytes != 0 {
        let n = bytes.min(a.len() as u64) as usize;
        short.read_exact(&mut a[..n])?;
        long.read_exact(&mut b[..n])?;
        if a[..n] != b[..n] {
            return Ok(false);
        }
        bytes -= n as u64;
    }
    Ok(true)
}
