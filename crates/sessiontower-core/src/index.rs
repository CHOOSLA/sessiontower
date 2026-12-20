//! Session index cache, incremental parse and de-duplication (data-model `IndexEntry`).

use crate::adapters::{Adapter, Found, ScanState, adapter, metadata_stamp, scan_open_file};
use crate::model::{AgentId, AgentSpec, Session};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The index file; the version in the name changes whenever the stored layout or the meaning of
/// a field (such as the fingerprint) changes, so an old file is never misread.
pub const INDEX_FILE: &str = "index-v6.bin";
const OLD_INDEX_FILES: &[&str] = &[
    "index-v1.bin",
    "index-v2.bin",
    "index-v3.bin",
    "index-v4.bin",
    "index-v5.bin",
];
type EntryKey = (AgentId, PathBuf);
type Stamp = (u64, i128);

/// Fingerprint of the code that parses entries: the adapters, this module and what they use
/// (build.rs). Entries parsed by other code, such as an older release, are parsed again, so a
/// fix to an adapter reaches every session.
pub(crate) const PARSER: u64 = include!(concat!(env!("OUT_DIR"), "/parser.rs"));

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
    /// Set by the scan that continued this file from its cached entry: that entry's stamp and
    /// parse offset. The bytes before the offset passed the same check the scan trusts
    /// (`fingerprint`), so a copy no longer than that compares as it did. Not stored, and
    /// cleared when the entry is reused: it describes this refresh's scan.
    #[serde(skip)]
    grew_from: Option<(Stamp, u64)>,
}

/// Whether the shorter of two copies of a session is a prefix of the longer one, as found when
/// both had these stamps. Comparing reads the whole shorter copy, too much for every refresh.
#[derive(Debug, Serialize, Deserialize)]
struct PrefixCheck {
    short: Stamp,
    long: Stamp,
    same: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Index {
    parser: u64,
    entries: BTreeMap<EntryKey, IndexEntry>,
    selected: Vec<(EntryKey, bool)>,
    prefixes: BTreeMap<(EntryKey, EntryKey), PrefixCheck>,
}

/// A list row as the last refresh left it. The file stores these ahead of the index, so the
/// list's first frame decodes them alone; the user's message texts come with the index.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedRow {
    agent: AgentId,
    transcript: PathBuf,
    id: String,
    title: String,
    cwd: Option<PathBuf>,
    is_subagent: bool,
    first_at: Option<i64>,
    last_at: Option<i64>,
    user_turns: u32,
    warnings: u32,
    diverged: bool,
}

impl CachedRow {
    /// Rows of the configured agents, including home overrides.
    fn listed(&self, agents: &[AgentSpec]) -> bool {
        agents
            .iter()
            .any(|spec| spec.id == self.agent && self.transcript.starts_with(&spec.home))
    }

    fn into_session(self) -> Option<Session> {
        let mut session = Session::new(self.agent, self.id, self.transcript).ok()?;
        session.title = self.title;
        session.cwd = self.cwd;
        session.is_subagent = self.is_subagent;
        session.first_at = self.first_at;
        session.last_at = self.last_at;
        session.user_turns = self.user_turns;
        session.warnings = self.warnings;
        session.diverged = self.diverged;
        Some(session)
    }
}

/// The index file read for the list: its rows at once, the rest when the refresh needs it.
/// Reading and decoding a whole index of real stores took longer than the first frame may
/// (research R3). The file is `[rows length: u64 LE][rows][index]`, all postcard.
#[derive(Debug, Default)]
pub struct Warm {
    rows: Vec<CachedRow>,
    /// Open at the index, so the index comes from the same file as the rows even if a save
    /// replaces it meanwhile.
    rest: Option<File>,
}

impl Warm {
    /// A missing, incompatible or corrupt cache has no rows and an empty index.
    pub fn load(cache: &Path) -> Self {
        Self::read(&cache.join(INDEX_FILE)).unwrap_or_default()
    }

    fn read(path: &Path) -> Option<Self> {
        let mut file = File::open(path).ok()?;
        let total = file.metadata().ok()?.len();
        let mut len = [0; 8];
        file.read_exact(&mut len).ok()?;
        let len = u64::from_le_bytes(len);
        if len > total.saturating_sub(8) {
            return None;
        }
        let mut rows = vec![0; usize::try_from(len).ok()?];
        file.read_exact(&mut rows).ok()?;
        Some(Self {
            rows: postcard::from_bytes(&rows).ok()?,
            rest: Some(file),
        })
    }

    /// Rows of the configured agents, including home overrides, without message texts.
    pub fn sessions_for(&self, agents: &[AgentSpec]) -> Vec<Session> {
        self.rows
            .iter()
            .filter(|row| row.listed(agents))
            .filter_map(|row| row.clone().into_session())
            .collect()
    }

    pub fn into_index(self) -> Index {
        let mut bytes = Vec::new();
        self.rest
            .and_then(|mut file| file.read_to_end(&mut bytes).ok())
            .and_then(|_| postcard::from_bytes(&bytes).ok())
            .unwrap_or_default()
    }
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
        Warm::load(cache).into_index()
    }

    pub fn save(&self, cache: &Path) -> io::Result<()> {
        let rows: Vec<CachedRow> = self.rows().map(|(row, _)| row).collect();
        let rows = postcard::to_allocvec(&rows).map_err(io::Error::other)?;
        let index = postcard::to_allocvec(self).map_err(io::Error::other)?;
        let mut bytes = Vec::with_capacity(8 + rows.len() + index.len());
        bytes.extend_from_slice(&(rows.len() as u64).to_le_bytes());
        bytes.extend_from_slice(&rows);
        bytes.extend_from_slice(&index);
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
        self.read_selected(|row| row.listed(agents))
    }

    /// The selected sessions with their message texts. Sub-agent transcripts are never
    /// selected (`select_sessions`); rows keep the mark anyway, so a row never differs from
    /// the session it stands for.
    fn rows(&self) -> impl Iterator<Item = (CachedRow, &[String])> {
        self.selected.iter().filter_map(|(key, diverged)| {
            let entry = self.entries.get(key)?;
            let row = CachedRow {
                agent: key.0,
                transcript: key.1.clone(),
                id: entry.id.clone(),
                title: entry.title.clone(),
                cwd: entry.cwd.clone(),
                is_subagent: entry.is_subagent,
                first_at: entry.state.first_at,
                last_at: entry.state.last_at,
                user_turns: entry.state.user_turns,
                warnings: entry.state.warnings,
                diverged: *diverged,
            };
            Some((row, entry.state.user_texts.as_slice()))
        })
    }

    fn read_selected(&self, include: impl Fn(&CachedRow) -> bool) -> Vec<Session> {
        self.rows()
            .filter(|(row, _)| include(row))
            .filter_map(|(row, texts)| {
                let mut session = row.into_session()?;
                session.user_texts = texts.to_vec();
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
        // Rows parsed by other code still show until this refresh, which parses every store.
        let reuse = self.parser == PARSER;
        let only = only.filter(|_| reuse);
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
        let mut sides = BTreeMap::new();
        let mut jobs = Vec::new();
        for spec in agents
            .iter()
            .filter(|spec| only.is_none_or(|id| spec.id == id))
        {
            let reader = adapter(spec.id);
            let side = reader.side(&spec.home, cache);
            store_warnings.insert(spec.id, side.warnings);
            sides.insert(spec.id, side);
            for found in reader.discover(&spec.home) {
                let old = previous.remove(&(spec.id, found.path.clone()));
                jobs.push(Job {
                    agent: spec.id,
                    found,
                    old,
                });
            }
        }
        for (job, scanned) in scan_all(jobs, reuse) {
            let Job { agent, found, old } = job;
            let mut entry = match scanned {
                Ok(Some(entry)) => entry,
                Ok(None) => {
                    let mut entry = old.expect("unchanged file had a cached entry");
                    entry.grew_from = None;
                    entry
                }
                Err(_) => {
                    *store_warnings.entry(agent).or_default() += 1;
                    let Some(mut entry) = old else { continue };
                    entry.grew_from = None;
                    // Parsed by other code: a stamp no file has makes the next refresh
                    // parse it, though the file has not changed.
                    if !reuse {
                        entry.mtime_ns = i128::MIN;
                    }
                    entry
                }
            };
            let session = adapter(agent).finish(&found, &entry.state, &sides[&agent]);
            entry.title = session.title;
            entry.cwd = session.cwd;
            entry.is_subagent = session.is_subagent;
            self.entries.insert((agent, found.path), entry);
        }
        self.parser = PARSER;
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
        let mut prefixes = BTreeMap::new();
        for copies in groups.values() {
            let longest = copies.iter().max_by_key(|(_, entry)| entry.size).unwrap();
            let mut diverged = false;
            for (key, entry) in copies.iter().filter(|(key, _)| key != &longest.0) {
                let pair = ((*key).clone(), longest.0.clone());
                let (short, long) = (stamp(entry), stamp(longest.1));
                // A copy in use grows on every refresh; reading the shorter one each time is
                // what the kept result avoids, so growth by appending keeps it too.
                // A kept divergence stands for the same reason.
                let grew = |check: &PrefixCheck| {
                    longest
                        .1
                        .grew_from
                        .is_some_and(|(from, offset)| from == check.long && offset >= entry.size)
                };
                let check = match self.prefixes.remove(&pair) {
                    Some(check) if check.short == short && (check.long == long || grew(&check)) => {
                        Some(PrefixCheck { long, ..check })
                    }
                    _ => is_prefix(&key.1, &longest.0.1, entry.size)
                        .ok()
                        .map(|same| PrefixCheck { short, long, same }),
                };
                // A copy that cannot be read now (deleted, locked) is not evidence of
                // divergence, and is compared again next time.
                diverged |= check.as_ref().is_some_and(|check| !check.same);
                if let Some(check) = check {
                    prefixes.insert(pair, check);
                }
            }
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
        // Pairs that are gone (a copy removed or no longer the longest) are dropped.
        self.prefixes = prefixes;
        selected.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        self.selected = selected
            .into_iter()
            .map(|(_, key, diverged)| (key, diverged))
            .collect();
    }
}

fn stamp(entry: &IndexEntry) -> Stamp {
    (entry.size, entry.mtime_ns)
}

/// A transcript to scan, with its cached entry.
struct Job {
    agent: AgentId,
    found: Found,
    old: Option<IndexEntry>,
}

/// Most parallel scans: past this, reading competes for the disk more than parsing gains.
const SCAN_THREADS: usize = 8;

/// Scans the jobs, parsing the files that changed on several threads: after an upgrade every
/// file has, and one thread took 20 s for the 7 GB of a real store with the files in the OS
/// cache, up to 84 s without (quickstart-results). Largest files go first, so the last thread
/// is not left with the biggest one. The calling thread works too, so the scan finishes even
/// if no other thread can be started.
fn scan_all(jobs: Vec<Job>, reuse: bool) -> Vec<(Job, io::Result<Option<IndexEntry>>)> {
    let scan = |job: &Job| {
        let old = job.old.as_ref().filter(|_| reuse);
        scan_entry(adapter(job.agent), &job.found, old)
    };
    let (mut parse, same): (Vec<Job>, Vec<Job>) = jobs.into_iter().partition(|job| {
        !job.old
            .as_ref()
            .filter(|_| reuse)
            .is_some_and(|old| unchanged(old, &job.found))
    });
    let mut done: Vec<_> = same.into_iter().map(|job| (job, Ok(None))).collect();
    parse.sort_by_key(|job| std::cmp::Reverse(job.found.size));
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(SCAN_THREADS)
        .min(parse.len());
    if threads <= 1 {
        done.extend(parse.into_iter().map(|job| {
            let scanned = scan(&job);
            (job, scanned)
        }));
        return done;
    }
    let next = AtomicUsize::new(0);
    let mut results: Vec<Option<io::Result<Option<IndexEntry>>>> =
        std::iter::repeat_with(|| None).take(parse.len()).collect();
    let work = || {
        let mut out = Vec::new();
        loop {
            let at = next.fetch_add(1, Ordering::Relaxed);
            let Some(job) = parse.get(at) else { break out };
            out.push((at, scan(job)));
        }
    };
    std::thread::scope(|scope| {
        let workers: Vec<_> = (1..threads)
            .filter_map(|_| std::thread::Builder::new().spawn_scoped(scope, work).ok())
            .collect();
        let mut done = work();
        for worker in workers {
            done.extend(
                worker
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
            );
        }
        for (at, scanned) in done {
            results[at] = Some(scanned);
        }
    });
    done.extend(
        parse
            .into_iter()
            .zip(results)
            .map(|(job, scanned)| (job, scanned.expect("every job was scanned"))),
    );
    done
}

fn unchanged(entry: &IndexEntry, found: &Found) -> bool {
    entry.id == found.id && entry.size == found.size && entry.mtime_ns == found.mtime_ns
}

fn scan_entry(
    reader: &dyn Adapter,
    found: &Found,
    previous: Option<&IndexEntry>,
) -> io::Result<Option<IndexEntry>> {
    if previous.is_some_and(|entry| unchanged(entry, found)) {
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
        grew_from: append.map(|entry| (stamp(entry), entry.offset)),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, Env, Os};

    #[test]
    fn entries_parsed_by_other_code_are_parsed_again() {
        let tmp = tempfile::tempdir().unwrap();
        let agent = Config::parse("")
            .agents(&Env::new(tmp.path(), Os::Linux))
            .into_iter()
            .find(|agent| agent.id == AgentId::Claude)
            .unwrap();
        let folder = agent.home.join("projects/p");
        fs::create_dir_all(&folder).unwrap();
        fs::write(
            folder.join("00000000-0000-4000-8000-000000000001.jsonl"),
            r#"{"type":"user","message":{"content":"hi"},"timestamp":"2026-12-01T01:00:00Z"}"#
                .to_owned()
                + "\n",
        )
        .unwrap();
        let cache = tmp.path().join("cache");
        let agents = std::slice::from_ref(&agent);
        let mut index = Index::default();
        assert_eq!(index.refresh(agents, &cache).sessions[0].user_turns, 1);
        // What an older parser might have stored for the same unchanged file.
        let stale = |index: &mut Index| {
            index.entries.values_mut().next().unwrap().state.user_turns = 7;
        };
        stale(&mut index);
        assert_eq!(index.refresh(agents, &cache).sessions[0].user_turns, 7);
        stale(&mut index);
        index.parser = PARSER ^ 1;
        let rows = index.refresh_only(agents, Some(AgentId::Codex), &cache);
        assert_eq!(
            rows.sessions[0].user_turns, 1,
            "every store is parsed again"
        );
        assert_eq!(index.parser, PARSER);
    }
}
