//! Two-tier sandbox-safe handoff bundles, local Git exclusion, locked cleanup registry, and
//! standalone Markdown export (specs/002-relay-handoff). Zero terminal code lives here.
//! Kept outside `parser` and `brief` fingerprint closures in `build.rs`.

use crate::{
    config::Env,
    mask::Masker,
    model::{Role, Session, Turn, UNTITLED},
    relay::{cut, cut_middle, resolve_masked_title},
    text::{one_line, timestamp},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::ops::RangeInclusive;
use std::path::{Component, Path, PathBuf};

pub const BRIEF_FILE: &str = "BRIEF.md";
pub const TRANSCRIPT_FILE: &str = "TRANSCRIPT.md";
pub const BUNDLE_META_FILE: &str = "bundle.json";
pub const REGISTRY_FILE: &str = "handoff-registry.json";
pub const REGISTRY_LOCK_FILE: &str = "handoff-registry.lock";
pub const GRACE_MS: i64 = 60_000;
pub const META_MAX_BYTES: u64 = 64 * 1024;
pub const BRIEF_CAP: usize = 24_000;
pub const META_BUDGET_MAX: usize = 650;
pub const NOTE_MAX_CHARS: usize = 1_000;
pub const OPENING_GOAL_MAX: usize = 1_200;
pub const FOOTPRINT_MAX_ITEMS: usize = 30;
pub const FOOTPRINT_LABEL_MAX: usize = 160;
pub const TOOL_BULLET_MAX: usize = 200;

// ---------------------------------------------------------------- shared types ---

/// Selects which conversational turns populate `BRIEF.md` and exported Markdown documents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandoffSlice {
    Smart,
    Last(usize),
    FromTurn(usize),
    Full,
}

/// Determines target agent `launch_cwd` separately from bundle `StagingMode`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetFolderMode {
    Session,
    Current,
    Path(PathBuf),
}

/// Optional user instruction attached to a handoff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteeringNote {
    pub raw: String,
}

/// Shared input struct passed identically by TUI, plain/screen-reader mode, and CLI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandoffOptions {
    pub slice: HandoffSlice,
    pub note: Option<String>,
    pub folder_mode: TargetFolderMode,
    pub stage_bundle: bool,
}

impl Default for HandoffOptions {
    fn default() -> Self {
        HandoffOptions {
            slice: HandoffSlice::Smart,
            note: None,
            folder_mode: TargetFolderMode::Session,
            stage_bundle: true,
        }
    }
}

// ---------------------------------------------------------------- ids & hashes ---

/// Lowercase hex SHA-256 digest (64 characters).
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(digest.len() * 2);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Sanitizes a session ID to 1..=8 lowercase ASCII alphanumeric or `-` characters.
pub fn safe_id_slug(id: &str) -> String {
    let slug: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(8)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if slug.is_empty() {
        "session".to_string()
    } else {
        slug
    }
}

/// Matches `^[0-9]{8}-[0-9]{6}-(claude|codex|agy)-[a-z0-9-]{1,8}-[0-9a-f]{4}$`.
pub fn is_valid_bundle_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    // YYYYMMDD-HHMMSS-(claude|codex|agy)-<1..=8>-<4> => min 16+4+1+1+4=26, max 16+7+8+1+4=36.
    if bytes.len() < 26 || bytes.len() > 36 {
        return false;
    }
    // YYYYMMDD-HHMMSS-
    if !bytes[0..8].iter().all(u8::is_ascii_digit)
        || bytes[8] != b'-'
        || !bytes[9..15].iter().all(u8::is_ascii_digit)
        || bytes[15] != b'-'
    {
        return false;
    }
    let rest = &id[16..];
    let after_agent = if let Some(r) = rest.strip_prefix("claude-") {
        r
    } else if let Some(r) = rest.strip_prefix("codex-") {
        r
    } else if let Some(r) = rest.strip_prefix("agy-") {
        r
    } else {
        return false;
    };
    let Some((slug, seq)) = after_agent.rsplit_once('-') else {
        return false;
    };
    if slug.is_empty() || slug.len() > 8 {
        return false;
    }
    if !slug
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return false;
    }
    seq.len() == 4
        && seq
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

// ---------------------------------------------------------------- write guards ---

fn strip_verbatim(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let s = path.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{rest}"));
        }
        if let Some(rest) = s.strip_prefix(r"\\?\") {
            return PathBuf::from(rest);
        }
    }
    path.to_path_buf()
}

fn is_symlink_or_reparse(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        meta.file_type().is_symlink()
            || (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0)
    }
    #[cfg(not(windows))]
    {
        meta.file_type().is_symlink()
    }
}

fn is_git_component(path: &Path) -> bool {
    path.components().any(|c| match c {
        Component::Normal(s) => {
            if cfg!(windows) {
                s.to_string_lossy().eq_ignore_ascii_case(".git")
            } else {
                s == ".git"
            }
        }
        _ => false,
    })
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn path_starts_with(candidate: &Path, root: &Path) -> bool {
    let mut cand = candidate.components();
    for r in root.components() {
        let Some(c) = cand.next() else {
            return false;
        };
        if cfg!(windows) {
            if !c
                .as_os_str()
                .to_string_lossy()
                .eq_ignore_ascii_case(&r.as_os_str().to_string_lossy())
            {
                return false;
            }
        } else if c != r {
            return false;
        }
    }
    true
}

fn is_macos_root_symlink(path: &Path) -> bool {
    #[cfg(target_os = "macos")]
    {
        if path.parent() == Some(Path::new("/"))
            && let Some(name) = path.file_name().and_then(|s| s.to_str())
        {
            return matches!(name, "var" | "tmp" | "etc");
        }
    }
    let _ = path;
    false
}

fn resolve_for_check(path: &Path) -> io::Result<PathBuf> {
    if path.as_os_str().is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "empty path"));
    }
    let abs = if path.is_relative() {
        std::env::current_dir()?.join(path)
    } else {
        path.to_path_buf()
    };

    let mut existing = PathBuf::new();
    let mut missing_tail: Vec<std::ffi::OsString> = Vec::new();
    let mut missing_depth: usize = 0;

    for comp in abs.components() {
        match comp {
            Component::Prefix(prefix) => {
                // On Windows, wait for RootDir so we never probe bare "C:".
                existing.push(prefix.as_os_str());
            }
            Component::RootDir => {
                existing.push(comp.as_os_str());
            }
            Component::CurDir => {}
            Component::ParentDir => {
                if missing_depth > 0 {
                    missing_depth -= 1;
                    missing_tail.pop();
                } else {
                    existing.pop();
                }
            }
            Component::Normal(part) => {
                if missing_depth > 0 {
                    missing_depth += 1;
                    missing_tail.push(part.to_os_string());
                } else {
                    let next = existing.join(part);
                    match fs::symlink_metadata(&next) {
                        Ok(meta) => {
                            if is_symlink_or_reparse(&meta) && !is_macos_root_symlink(&next) {
                                return Err(io::Error::new(
                                    io::ErrorKind::PermissionDenied,
                                    "symlink or reparse point rejected",
                                ));
                            }
                            existing = next;
                        }
                        Err(e) if e.kind() == io::ErrorKind::NotFound => {
                            missing_depth = 1;
                            missing_tail.push(part.to_os_string());
                        }
                        Err(e) => return Err(e),
                    }
                }
            }
        }
    }

    let mut resolved = if existing.as_os_str().is_empty() {
        normalize_lexical(&abs)
    } else {
        strip_verbatim(&fs::canonicalize(&existing)?)
    };
    for part in missing_tail {
        resolved.push(part);
    }
    Ok(resolved)
}

fn canonicalize_existing_prefix(path: &Path) -> PathBuf {
    let abs = if path.is_relative() {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    } else {
        path.to_path_buf()
    };
    let norm = normalize_lexical(&abs);
    let mut cur = norm.clone();
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    loop {
        if let Ok(canon) = fs::canonicalize(&cur) {
            let mut out = strip_verbatim(&canon);
            for part in tail.into_iter().rev() {
                out.push(part);
            }
            return out;
        }
        let Some(name) = cur.file_name().map(|s| s.to_os_string()) else {
            return norm;
        };
        tail.push(name);
        if !cur.pop() {
            return norm;
        }
    }
}

/// Validates that `candidate` is not inside `.git/`, does not traverse symlinks/reparse points,
/// and does not fall within any path in `protected` (`Config::protected_paths()`).
/// Note: `state_dir` is intentionally absent from `protected` so registry/lock files are allowed.
pub fn ensure_safe_write_target(candidate: &Path, protected: &[PathBuf]) -> io::Result<()> {
    if candidate.as_os_str().is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "empty path"));
    }
    if is_git_component(candidate) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "refusing to write inside .git",
        ));
    }
    let resolved = resolve_for_check(candidate)?;
    if is_git_component(&resolved) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "refusing to write inside .git",
        ));
    }
    for root in protected {
        let prot_resolved = canonicalize_existing_prefix(root);
        if path_starts_with(&resolved, &prot_resolved) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "refusing to write inside protected path",
            ));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- registry ---

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandoffRegistryEntry {
    pub bundle_dir: PathBuf,
    pub root_dir: PathBuf,
    pub created_at_ms: i64,
    pub meta_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandoffRegistry {
    pub version: u32,
    pub bundles: Vec<HandoffRegistryEntry>,
}

impl Default for HandoffRegistry {
    fn default() -> Self {
        HandoffRegistry {
            version: 1,
            bundles: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SweepReport {
    pub removed_bundles: usize,
    pub pruned_entries: usize,
    pub remaining_bundles: usize,
    pub skipped_unverified: usize,
    pub corrupt_backups: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteOutcome {
    Removed,
    PrunedMissing,
    SkippedUnverified,
}

fn write_registry_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    let tmp_path = tmp.into_temp_path();
    for attempt in 0..12u32 {
        match fs::rename(&tmp_path, path) {
            Ok(()) => return Ok(()),
            Err(e)
                if cfg!(windows) && e.kind() == io::ErrorKind::PermissionDenied && attempt < 11 =>
            {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            Err(e) => return Err(e),
        }
    }
    unreachable!("retry loop always returns on final attempt")
}

impl HandoffRegistry {
    pub fn path(state_dir: &Path) -> PathBuf {
        state_dir.join(REGISTRY_FILE)
    }

    pub fn lock_path(state_dir: &Path) -> PathBuf {
        state_dir.join(REGISTRY_LOCK_FILE)
    }

    /// Reads the registry without creating or modifying any file.
    pub fn read_only(state_dir: &Path) -> io::Result<HandoffRegistry> {
        let path = Self::path(state_dir);
        let bytes = match fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e),
        };
        parse_registry_bytes(&bytes)
    }

    /// Loads the registry; on parse/schema corruption, writes a mandatory non-overwriting
    /// `.corrupt-<timestamp>.json` backup (preserving the original if backup fails), salvages
    /// valid entries, scans deterministic roots, and saves the recovered registry.
    /// Transient I/O errors are returned untouched.
    pub fn load_and_recover(
        state_dir: &Path,
        roots: &[PathBuf],
        protected: &[PathBuf],
        now_ms: i64,
    ) -> io::Result<(HandoffRegistry, usize, bool)> {
        let path = Self::path(state_dir);
        let bytes = match fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return Ok((Self::default(), 0, false));
            }
            Err(e) => return Err(e),
        };
        if let Ok(reg) = parse_registry_bytes(&bytes) {
            return Ok((reg, 0, false));
        }

        // Mandatory non-overwriting backup before any recovery mutation.
        write_corrupt_backup(state_dir, &bytes, now_ms)?;

        let mut recovered = HandoffRegistry::default();
        let mut seen = HashSet::new();

        // 1. Salvage valid entries from raw JSON if readable as an object.
        if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&bytes)
            && let Some(arr) = val.get("bundles").and_then(|v| v.as_array())
        {
            for item in arr {
                if let Ok(entry) = serde_json::from_value::<HandoffRegistryEntry>(item.clone())
                    && seen.insert(entry.bundle_dir.clone())
                {
                    recovered.bundles.push(entry);
                }
            }
        }

        // 2. Scan deterministic handoff roots for verified bundles.
        for root in roots {
            if ensure_safe_write_target(root, protected).is_err() {
                continue;
            }
            let Ok(rd) = fs::read_dir(root) else {
                continue;
            };
            for dent in rd.flatten() {
                let name = dent.file_name().to_string_lossy().into_owned();
                if !is_valid_bundle_id(&name) {
                    continue;
                }
                let bundle_dir = root.join(&name);
                if seen.contains(&bundle_dir) {
                    continue;
                }
                if let Some((created_at_ms, meta_sha256)) =
                    verify_meta_for_salvage(&bundle_dir, root, &name)
                {
                    seen.insert(bundle_dir.clone());
                    recovered.bundles.push(HandoffRegistryEntry {
                        bundle_dir,
                        root_dir: root.clone(),
                        created_at_ms,
                        meta_sha256,
                    });
                }
            }
        }

        let json = serde_json::to_vec_pretty(&recovered).map_err(io::Error::other)?;
        write_registry_atomic(&path, &json)?;
        Ok((recovered, 1, true))
    }

    /// Opens and acquires an exclusive advisory lock on `state_dir/handoff-registry.lock`.
    pub fn lock(state_dir: &Path, protected: &[PathBuf]) -> io::Result<File> {
        let lock_path = Self::lock_path(state_dir);
        ensure_safe_write_target(&lock_path, protected)?;
        fs::create_dir_all(state_dir)?;
        let mut file = None;
        for attempt in 0..12u32 {
            match OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(&lock_path)
            {
                Ok(f) => {
                    file = Some(f);
                    break;
                }
                Err(e)
                    if cfg!(windows)
                        && e.kind() == io::ErrorKind::PermissionDenied
                        && attempt < 11 =>
                {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                Err(e) => return Err(e),
            }
        }
        let file = file.expect("retry loop either sets file or returns error");
        file.lock()?;
        Ok(file)
    }

    /// Appends an entry under the registry lock and writes atomically.
    pub fn record(
        state_dir: &Path,
        entry: HandoffRegistryEntry,
        protected: &[PathBuf],
    ) -> io::Result<()> {
        let reg_path = Self::path(state_dir);
        ensure_safe_write_target(&reg_path, protected)?;
        let _guard = Self::lock(state_dir, protected)?;
        let mut reg = Self::read_only(state_dir)?;
        reg.bundles.retain(|b| b.bundle_dir != entry.bundle_dir);
        reg.bundles.push(entry);
        let json = serde_json::to_vec_pretty(&reg).map_err(io::Error::other)?;
        write_registry_atomic(&reg_path, &json)
    }

    /// Sweeps expired or over-cap bundles (or all verified bundles when `clean_all` is true).
    /// Honors the 60-second grace window on automatic sweeps (`!clean_all`).
    pub fn sweep(
        &mut self,
        protected: &[PathBuf],
        now_ms: i64,
        ttl_hours: u64,
        max_bundles: usize,
        clean_all: bool,
    ) -> SweepReport {
        let mut report = SweepReport::default();
        let ttl_ms = (ttl_hours as i64).saturating_mul(3600 * 1000);

        // Rank indices per root_dir newest-first.
        let mut by_root: BTreeMap<PathBuf, Vec<usize>> = BTreeMap::new();
        for (idx, entry) in self.bundles.iter().enumerate() {
            by_root.entry(entry.root_dir.clone()).or_default().push(idx);
        }
        let mut rank = vec![0usize; self.bundles.len()];
        for indices in by_root.values_mut() {
            indices.sort_by(|&a, &b| {
                self.bundles[b]
                    .created_at_ms
                    .cmp(&self.bundles[a].created_at_ms)
            });
            for (r, &idx) in indices.iter().enumerate() {
                rank[idx] = r;
            }
        }

        let mut keep = Vec::with_capacity(self.bundles.len());
        let bundles = std::mem::take(&mut self.bundles);
        for (idx, entry) in bundles.into_iter().enumerate() {
            let age_ms = now_ms.saturating_sub(entry.created_at_ms);
            let eligible = if clean_all {
                true
            } else {
                age_ms >= GRACE_MS && (age_ms > ttl_ms || rank[idx] >= max_bundles)
            };
            if !eligible {
                keep.push(entry);
                continue;
            }
            match remove_verified_bundle(&entry, protected) {
                DeleteOutcome::Removed => {
                    report.removed_bundles += 1;
                }
                DeleteOutcome::PrunedMissing => {
                    report.pruned_entries += 1;
                }
                DeleteOutcome::SkippedUnverified => {
                    report.skipped_unverified += 1;
                    keep.push(entry);
                }
            }
        }
        self.bundles = keep;
        report.remaining_bundles = self.bundles.len();
        report
    }

    /// Locked load, recovery, sweep, and atomic save.
    pub fn sweep_and_save(
        state_dir: &Path,
        roots: &[PathBuf],
        protected: &[PathBuf],
        now_ms: i64,
        ttl_hours: u64,
        max_bundles: usize,
        clean_all: bool,
    ) -> io::Result<SweepReport> {
        let reg_path = Self::path(state_dir);
        ensure_safe_write_target(&reg_path, protected)?;
        let _guard = Self::lock(state_dir, protected)?;
        let (mut reg, corrupt_backups, _) =
            Self::load_and_recover(state_dir, roots, protected, now_ms)?;
        let before = reg.bundles.len();
        let mut report = reg.sweep(protected, now_ms, ttl_hours, max_bundles, clean_all);
        report.corrupt_backups = corrupt_backups;
        if reg.bundles.len() != before || corrupt_backups > 0 {
            let json = serde_json::to_vec_pretty(&reg).map_err(io::Error::other)?;
            write_registry_atomic(&reg_path, &json)?;
        }
        Ok(report)
    }
}

fn parse_registry_bytes(bytes: &[u8]) -> io::Result<HandoffRegistry> {
    let reg: HandoffRegistry =
        serde_json::from_slice(bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    if reg.version != 1 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "unsupported handoff registry version",
        ));
    }
    Ok(reg)
}

fn write_corrupt_backup(state_dir: &Path, bytes: &[u8], now_ms: i64) -> io::Result<PathBuf> {
    fs::create_dir_all(state_dir)?;
    for suffix in 0..100u32 {
        let name = if suffix == 0 {
            format!("handoff-registry.corrupt-{now_ms}.json")
        } else {
            format!("handoff-registry.corrupt-{now_ms}-{suffix}.json")
        };
        let path = state_dir.join(name);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                use std::io::Write;
                f.write_all(bytes)?;
                f.sync_all()?;
                return Ok(path);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not allocate unique corrupt registry backup filename",
    ))
}

fn expected_staging_for_root(root_dir: &Path) -> Option<&'static str> {
    let name = root_dir.file_name()?.to_string_lossy();
    let parent_name = root_dir
        .parent()
        .and_then(|p| p.file_name())
        .map(|s| s.to_string_lossy());
    if name == "handoff" && parent_name.as_deref() == Some(".sessiontower") {
        return Some("workspace");
    }
    #[cfg(unix)]
    if name.starts_with("sessiontower-handoff-") {
        return Some("user_temp");
    }
    #[cfg(windows)]
    if name == "sessiontower-handoff" || name == "handoff-temp" {
        return Some("user_temp");
    }
    None
}

fn read_bounded_regular(path: &Path, max_bytes: u64) -> io::Result<Vec<u8>> {
    let meta = fs::symlink_metadata(path)?;
    if is_symlink_or_reparse(&meta) || !meta.is_file() || meta.len() > max_bytes {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "file is not a bounded regular file",
        ));
    }
    let file = open_regular_nofollow(path)?;
    let mut buf = Vec::with_capacity(meta.len().min(max_bytes) as usize);
    file.take(max_bytes + 1).read_to_end(&mut buf)?;
    if buf.len() as u64 > max_bytes {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "file exceeded size limit",
        ));
    }
    Ok(buf)
}

fn verify_meta_for_salvage(
    bundle_dir: &Path,
    root_dir: &Path,
    bundle_id: &str,
) -> Option<(i64, String)> {
    let expected_staging = expected_staging_for_root(root_dir)?;
    let meta_bytes =
        read_bounded_regular(&bundle_dir.join(BUNDLE_META_FILE), META_MAX_BYTES).ok()?;
    let meta_val: serde_json::Value = serde_json::from_slice(&meta_bytes).ok()?;
    if meta_val.get("version")?.as_u64()? != 1 {
        return None;
    }
    if meta_val.get("bundle_id")?.as_str()? != bundle_id {
        return None;
    }
    if meta_val.get("staging")?.as_str()? != expected_staging {
        return None;
    }
    let created_at_ms = meta_val.get("created_at_ms")?.as_i64()?;
    let brief_sha = meta_val.get("brief_sha256")?.as_str()?;
    let transcript_sha = meta_val.get("transcript_sha256")?.as_str()?;
    let brief_bytes = read_regular_all(&bundle_dir.join(BRIEF_FILE)).ok()?;
    let transcript_bytes = read_regular_all(&bundle_dir.join(TRANSCRIPT_FILE)).ok()?;
    if sha256_hex(&brief_bytes) != brief_sha || sha256_hex(&transcript_bytes) != transcript_sha {
        return None;
    }
    Some((created_at_ms, sha256_hex(&meta_bytes)))
}

fn read_regular_all(path: &Path) -> io::Result<Vec<u8>> {
    let meta = fs::symlink_metadata(path)?;
    if is_symlink_or_reparse(&meta) || !meta.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "not a regular file",
        ));
    }
    let mut file = open_regular_nofollow(path)?;
    let mut buf = Vec::new();
    file.read_to_end(&mut buf)?;
    Ok(buf)
}

#[cfg(unix)]
fn open_regular_nofollow(path: &Path) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
}

#[cfg(windows)]
fn open_regular_nofollow(path: &Path) -> io::Result<File> {
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::FromRawHandle;
    use windows_sys::Win32::Foundation::{GENERIC_READ, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_REPARSE_POINT, FILE_SHARE_DELETE, FILE_SHARE_READ,
        FILE_SHARE_WRITE, GetFileInformationByHandle, OPEN_EXISTING,
    };
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let handle = unsafe {
        CreateFileW(
            wide.as_ptr(),
            GENERIC_READ,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    let mut info = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetFileInformationByHandle(handle, &mut info) };
    let file = unsafe { File::from_raw_handle(handle as _) };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    if info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "reparse point refused",
        ));
    }
    Ok(file)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ObjectId {
    #[cfg(unix)]
    dev: u64,
    #[cfg(unix)]
    ino: u64,
    #[cfg(windows)]
    volume: u32,
    #[cfg(windows)]
    index_high: u32,
    #[cfg(windows)]
    index_low: u32,
}

#[cfg(unix)]
fn object_id_from_file(file: &File) -> io::Result<ObjectId> {
    use std::os::unix::fs::MetadataExt;
    let m = file.metadata()?;
    Ok(ObjectId {
        dev: m.dev(),
        ino: m.ino(),
    })
}

#[cfg(unix)]
fn object_id_of_path(path: &Path) -> io::Result<ObjectId> {
    use std::os::unix::fs::MetadataExt;
    let m = fs::symlink_metadata(path)?;
    if is_symlink_or_reparse(&m) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "symlink refused",
        ));
    }
    Ok(ObjectId {
        dev: m.dev(),
        ino: m.ino(),
    })
}

#[cfg(windows)]
fn open_for_verified_delete(path: &Path, is_dir: bool) -> io::Result<(File, ObjectId)> {
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::FromRawHandle;
    use windows_sys::Win32::Foundation::{GENERIC_READ, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, CreateFileW, DELETE, FILE_ATTRIBUTE_REPARSE_POINT,
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE,
        FILE_SHARE_READ, FILE_SHARE_WRITE, GetFileInformationByHandle, OPEN_EXISTING,
    };
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let flags = FILE_FLAG_OPEN_REPARSE_POINT
        | if is_dir {
            FILE_FLAG_BACKUP_SEMANTICS
        } else {
            0
        };
    let handle = unsafe {
        CreateFileW(
            wide.as_ptr(),
            DELETE | GENERIC_READ,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            flags,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetFileInformationByHandle(handle, &mut info) };
    let file = unsafe { File::from_raw_handle(handle as _) };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    if info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "reparse point refused",
        ));
    }
    Ok((
        file,
        ObjectId {
            volume: info.dwVolumeSerialNumber,
            index_high: info.nFileIndexHigh,
            index_low: info.nFileIndexLow,
        },
    ))
}

#[cfg(windows)]
fn set_delete_on_close(file: &File, delete: bool) -> io::Result<()> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_DISPOSITION_INFO, FileDispositionInfo, SetFileInformationByHandle,
    };
    let disp = FILE_DISPOSITION_INFO { DeleteFile: delete };
    let ok = unsafe {
        SetFileInformationByHandle(
            file.as_raw_handle() as _,
            FileDispositionInfo,
            (&disp as *const FILE_DISPOSITION_INFO).cast(),
            std::mem::size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Verifies `bundle.json` (`meta_sha256` -> `<= 64 KiB` -> `brief_sha256`/`transcript_sha256`),
/// allowlist of exactly 3 files, non-symlink/reparse ancestry, protected-path safety, and OS
/// object identity, then deletes `BRIEF.md` and `TRANSCRIPT.md` first and `bundle.json` last,
/// followed by non-recursive `remove_dir` on `bundle_dir`, `root_dir`, and `.sessiontower`.
pub fn remove_verified_bundle(
    entry: &HandoffRegistryEntry,
    protected: &[PathBuf],
) -> DeleteOutcome {
    let Some(bundle_id) = entry
        .bundle_dir
        .file_name()
        .and_then(|s| s.to_str())
        .map(str::to_string)
    else {
        return DeleteOutcome::SkippedUnverified;
    };
    if !is_valid_bundle_id(&bundle_id) {
        return DeleteOutcome::SkippedUnverified;
    }
    if entry.bundle_dir != entry.root_dir.join(&bundle_id) {
        return DeleteOutcome::SkippedUnverified;
    }
    let Some(expected_staging) = expected_staging_for_root(&entry.root_dir) else {
        return DeleteOutcome::SkippedUnverified;
    };

    // Check existence before target guard (missing dirs prune cleanly).
    match fs::symlink_metadata(&entry.bundle_dir) {
        Ok(m) => {
            if is_symlink_or_reparse(&m) || !m.is_dir() {
                return DeleteOutcome::SkippedUnverified;
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return DeleteOutcome::PrunedMissing;
        }
        Err(_) => return DeleteOutcome::SkippedUnverified,
    }

    if ensure_safe_write_target(&entry.bundle_dir, protected).is_err()
        || ensure_safe_write_target(&entry.root_dir, protected).is_err()
    {
        return DeleteOutcome::SkippedUnverified;
    }

    // Verify workspace `.sessiontower` parent is non-symlink/reparse when applicable.
    let sessiontower_parent = if expected_staging == "workspace" {
        let Some(p) = entry.root_dir.parent() else {
            return DeleteOutcome::SkippedUnverified;
        };
        let Ok(pm) = fs::symlink_metadata(p) else {
            return DeleteOutcome::SkippedUnverified;
        };
        if is_symlink_or_reparse(&pm) || !pm.is_dir() {
            return DeleteOutcome::SkippedUnverified;
        }
        Some(p.to_path_buf())
    } else {
        None
    };

    // Check directory listing contains strictly the 3 allowlisted files.
    let Ok(rd) = fs::read_dir(&entry.bundle_dir) else {
        return DeleteOutcome::SkippedUnverified;
    };
    let mut found = HashSet::new();
    for item in rd {
        let Ok(dent) = item else {
            return DeleteOutcome::SkippedUnverified;
        };
        let name = dent.file_name().to_string_lossy().into_owned();
        if !matches!(
            name.as_str(),
            BRIEF_FILE | TRANSCRIPT_FILE | BUNDLE_META_FILE
        ) {
            return DeleteOutcome::SkippedUnverified;
        }
        found.insert(name);
    }
    if found.len() != 3 {
        return DeleteOutcome::SkippedUnverified;
    }

    let brief_path = entry.bundle_dir.join(BRIEF_FILE);
    let transcript_path = entry.bundle_dir.join(TRANSCRIPT_FILE);
    let meta_path = entry.bundle_dir.join(BUNDLE_META_FILE);

    // Open handles & verify OS object identities + SHA-256 chain.
    #[cfg(windows)]
    {
        let Ok((root_handle, root_id)) = open_for_verified_delete(&entry.root_dir, true) else {
            return DeleteOutcome::SkippedUnverified;
        };
        let Ok((bundle_handle, bundle_id_obj)) = open_for_verified_delete(&entry.bundle_dir, true)
        else {
            return DeleteOutcome::SkippedUnverified;
        };
        let Ok((brief_file, brief_obj)) = open_for_verified_delete(&brief_path, false) else {
            return DeleteOutcome::SkippedUnverified;
        };
        let Ok((transcript_file, transcript_obj)) =
            open_for_verified_delete(&transcript_path, false)
        else {
            return DeleteOutcome::SkippedUnverified;
        };
        let Ok((meta_file, meta_obj)) = open_for_verified_delete(&meta_path, false) else {
            return DeleteOutcome::SkippedUnverified;
        };
        let _ = (
            root_handle,
            root_id,
            bundle_id_obj,
            brief_obj,
            transcript_obj,
            meta_obj,
        );

        if !verify_open_handles(
            &brief_file,
            &transcript_file,
            &meta_file,
            entry,
            &bundle_id,
            expected_staging,
        ) {
            return DeleteOutcome::SkippedUnverified;
        }
        if ensure_safe_write_target(&entry.bundle_dir, protected).is_err() {
            return DeleteOutcome::SkippedUnverified;
        }
        // Delete BRIEF.md and TRANSCRIPT.md first; keep bundle.json on partial failure.
        if set_delete_on_close(&brief_file, true).is_err() {
            return DeleteOutcome::SkippedUnverified;
        }
        if set_delete_on_close(&transcript_file, true).is_err() {
            let _ = set_delete_on_close(&brief_file, false);
            return DeleteOutcome::SkippedUnverified;
        }
        drop(brief_file);
        drop(transcript_file);
        if set_delete_on_close(&meta_file, true).is_err() {
            return DeleteOutcome::SkippedUnverified;
        }
        drop(meta_file);
        if set_delete_on_close(&bundle_handle, true).is_err() {
            return DeleteOutcome::SkippedUnverified;
        }
        drop(bundle_handle);
        let _ = fs::remove_dir(&entry.root_dir);
        if let Some(p) = sessiontower_parent {
            let _ = fs::remove_dir(p);
        }
        DeleteOutcome::Removed
    }

    #[cfg(unix)]
    {
        let Ok(root_id) = object_id_of_path(&entry.root_dir) else {
            return DeleteOutcome::SkippedUnverified;
        };
        let Ok(bundle_obj) = object_id_of_path(&entry.bundle_dir) else {
            return DeleteOutcome::SkippedUnverified;
        };
        let Ok(brief_file) = open_regular_nofollow(&brief_path) else {
            return DeleteOutcome::SkippedUnverified;
        };
        let Ok(transcript_file) = open_regular_nofollow(&transcript_path) else {
            return DeleteOutcome::SkippedUnverified;
        };
        let Ok(meta_file) = open_regular_nofollow(&meta_path) else {
            return DeleteOutcome::SkippedUnverified;
        };
        let Ok(brief_obj) = object_id_from_file(&brief_file) else {
            return DeleteOutcome::SkippedUnverified;
        };
        let Ok(transcript_obj) = object_id_from_file(&transcript_file) else {
            return DeleteOutcome::SkippedUnverified;
        };
        let Ok(meta_obj) = object_id_from_file(&meta_file) else {
            return DeleteOutcome::SkippedUnverified;
        };

        if !verify_open_handles(
            &brief_file,
            &transcript_file,
            &meta_file,
            entry,
            &bundle_id,
            expected_staging,
        ) {
            return DeleteOutcome::SkippedUnverified;
        }
        // Re-check protected paths and object identity right before unlink.
        if ensure_safe_write_target(&entry.bundle_dir, protected).is_err()
            || object_id_of_path(&entry.root_dir).ok() != Some(root_id)
            || object_id_of_path(&entry.bundle_dir).ok() != Some(bundle_obj)
            || object_id_of_path(&brief_path).ok() != Some(brief_obj)
            || object_id_of_path(&transcript_path).ok() != Some(transcript_obj)
            || object_id_of_path(&meta_path).ok() != Some(meta_obj)
        {
            return DeleteOutcome::SkippedUnverified;
        }
        // Delete BRIEF.md and TRANSCRIPT.md first; keep bundle.json on partial failure.
        if fs::remove_file(&brief_path).is_err() || fs::remove_file(&transcript_path).is_err() {
            return DeleteOutcome::SkippedUnverified;
        }
        if fs::remove_file(&meta_path).is_err() {
            return DeleteOutcome::SkippedUnverified;
        }
        if fs::remove_dir(&entry.bundle_dir).is_err() {
            return DeleteOutcome::SkippedUnverified;
        }
        let _ = fs::remove_dir(&entry.root_dir);
        if let Some(p) = sessiontower_parent {
            let _ = fs::remove_dir(p);
        }
        DeleteOutcome::Removed
    }
}

fn verify_open_handles(
    mut brief_file: &File,
    mut transcript_file: &File,
    meta_file: &File,
    entry: &HandoffRegistryEntry,
    bundle_id: &str,
    expected_staging: &str,
) -> bool {
    let Ok(meta_stat) = meta_file.metadata() else {
        return false;
    };
    if !meta_stat.is_file() || meta_stat.len() > META_MAX_BYTES {
        return false;
    }
    let mut meta_bytes = Vec::with_capacity(meta_stat.len() as usize);
    if meta_file
        .take(META_MAX_BYTES + 1)
        .read_to_end(&mut meta_bytes)
        .is_err()
        || meta_bytes.len() as u64 > META_MAX_BYTES
    {
        return false;
    }
    if sha256_hex(&meta_bytes) != entry.meta_sha256 {
        return false;
    }
    let Ok(meta_val) = serde_json::from_slice::<serde_json::Value>(&meta_bytes) else {
        return false;
    };
    if meta_val.get("version").and_then(|v| v.as_u64()) != Some(1)
        || meta_val.get("bundle_id").and_then(|v| v.as_str()) != Some(bundle_id)
        || meta_val.get("created_at_ms").and_then(|v| v.as_i64()) != Some(entry.created_at_ms)
        || meta_val.get("staging").and_then(|v| v.as_str()) != Some(expected_staging)
    {
        return false;
    }
    let (Some(brief_sha), Some(transcript_sha)) = (
        meta_val.get("brief_sha256").and_then(|v| v.as_str()),
        meta_val.get("transcript_sha256").and_then(|v| v.as_str()),
    ) else {
        return false;
    };
    let mut brief_bytes = Vec::new();
    let mut transcript_bytes = Vec::new();
    if brief_file.read_to_end(&mut brief_bytes).is_err()
        || transcript_file.read_to_end(&mut transcript_bytes).is_err()
    {
        return false;
    }
    sha256_hex(&brief_bytes) == brief_sha && sha256_hex(&transcript_bytes) == transcript_sha
}

// ---------------------------------------------------------------- US1: brief, transcript, footprints (T013) ---

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FootprintKind {
    Command,
    File,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FootprintEntry {
    pub kind: FootprintKind,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StagingMode {
    Workspace,
    UserTemp,
    CommandFallback,
}

impl StagingMode {
    pub fn as_str(self) -> &'static str {
        match self {
            StagingMode::Workspace => "workspace",
            StagingMode::UserTemp => "user_temp",
            StagingMode::CommandFallback => "command_fallback",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandoffBrief {
    pub text: String,
    pub chars: usize,
    pub included_turns: Option<RangeInclusive<usize>>,
    pub omitted_older_turns: usize,
    pub truncated_turns: Vec<usize>,
    pub footprint_count: usize,
    pub omitted_footprint_count: usize,
    pub masked_secrets: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandoffBundleMeta {
    pub version: u32,
    pub bundle_id: String,
    pub session_ref: String,
    pub agent: String,
    pub created_at_ms: i64,
    pub staging: String,
    pub slice: serde_json::Value,
    pub total_turns: usize,
    pub brief_chars: usize,
    pub omitted_older_turns: usize,
    pub truncated_turns: Vec<usize>,
    pub masked_secrets: u32,
    pub brief_sha256: String,
    pub transcript_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandoffBundle {
    pub bundle_id: String,
    pub staging: StagingMode,
    pub root_dir: Option<PathBuf>,
    pub bundle_dir: Option<PathBuf>,
    pub brief_path: Option<PathBuf>,
    pub transcript_path: Option<PathBuf>,
    pub git_exclude_updated: bool,
    pub git_exclude_warning: Option<String>,
    pub fallback_reason: Option<String>,
    pub masked_secrets: u32,
    pub created_at_ms: i64,
    pub meta_sha256: Option<String>,
    pub brief: HandoffBrief,
    pub transcript_masked: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitExcludeOutcome {
    pub updated: bool,
    pub exclude_path: Option<PathBuf>,
    pub warning: Option<String>,
}

const COMMAND_TOOLS: &[&str] = &[
    "bash",
    "shell",
    "exec",
    "exec_command",
    "run_command",
    "terminal",
    "powershell",
    "pwsh",
    "cmd",
];

const FILE_TOOLS: &[&str] = &[
    "read",
    "write",
    "edit",
    "patch",
    "apply_patch",
    "multi_edit",
    "replace",
    "view_file",
    "grep",
    "glob",
    "ls",
    "list_dir",
];

fn clean_control(text: &str) -> String {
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

fn mask_and_clean(text: &str, masker: &Masker) -> (String, u32) {
    let (masked, count) = masker.mask(text);
    (clean_control(&masked), count)
}

fn mask_one_line(text: &str, masker: &Masker) -> (String, u32) {
    let (masked, count) = masker.mask(text);
    (one_line(&clean_control(&masked)), count)
}

/// Classifies a single masked `<tool>: <target>` record strictly by allowlist.
pub fn classify_footprint(masked_tool_line: &str) -> Option<FootprintEntry> {
    let (tool, target) = masked_tool_line.split_once(':')?;
    let tool_trim = tool.trim();
    let target_trim = target.trim();
    if tool_trim.is_empty() || target_trim.is_empty() {
        return None;
    }
    let lower = tool_trim.to_ascii_lowercase();
    let kind = if COMMAND_TOOLS.contains(&lower.as_str()) {
        FootprintKind::Command
    } else if FILE_TOOLS.contains(&lower.as_str()) {
        FootprintKind::File
    } else {
        return None;
    };
    let label = cut(&format!("{tool_trim}: {target_trim}"), FOOTPRINT_LABEL_MAX);
    Some(FootprintEntry { kind, label })
}

/// Extracts up to `FOOTPRINT_MAX_ITEMS` unique allowlisted footprint entries preserving
/// most-recent order, secret-masked before cutting to `FOOTPRINT_LABEL_MAX`.
pub fn collect_footprints(raw_turns: &[Turn], masker: &Masker) -> (Vec<FootprintEntry>, usize) {
    let mut seen = HashSet::new();
    let mut all = Vec::new();
    for turn in raw_turns.iter().rev() {
        if turn.role != Role::Tool {
            continue;
        }
        let (masked, _) = mask_one_line(&turn.text, masker);
        let Some(entry) = classify_footprint(&masked) else {
            continue;
        };
        if seen.insert(entry.label.clone()) {
            all.push(entry);
        }
    }
    if all.len() > FOOTPRINT_MAX_ITEMS {
        let omitted = all.len() - FOOTPRINT_MAX_ITEMS;
        all.truncate(FOOTPRINT_MAX_ITEMS);
        (all, omitted)
    } else {
        (all, 0)
    }
}

struct ConvTurn {
    num: usize,
    role: Role,
    at: Option<i64>,
    text: String,
    tools: Vec<String>,
    secret_count: u32,
}

fn collect_conversational(raw_turns: &[Turn], masker: &Masker) -> (Vec<String>, Vec<ConvTurn>) {
    let mut preamble_tools = Vec::new();
    let mut conv: Vec<ConvTurn> = Vec::new();
    for t in raw_turns {
        match t.role {
            Role::Tool => {
                let (masked, count) = mask_one_line(&t.text, masker);
                let line = cut(&masked, TOOL_BULLET_MAX);
                if let Some(last) = conv.last_mut() {
                    last.tools.push(line);
                    last.secret_count += count;
                } else {
                    preamble_tools.push(line);
                }
            }
            role => {
                let (masked, count) = mask_and_clean(&t.text, masker);
                let num = conv.len() + 1;
                conv.push(ConvTurn {
                    num,
                    role,
                    at: t.at,
                    text: masked,
                    tools: Vec::new(),
                    secret_count: count,
                });
            }
        }
    }
    (preamble_tools, conv)
}

fn format_turn_block(t: &ConvTurn) -> String {
    let role_str = if t.role == Role::User {
        "user"
    } else {
        "assistant"
    };
    let heading = match timestamp(t.at) {
        Some(at) => format!("### Turn #{} - {role_str} ({at})", t.num),
        None => format!("### Turn #{} - {role_str}", t.num),
    };
    let mut out = format!("{heading}\n{}\n", t.text.trim_end_matches('\n'));
    for tool in &t.tools {
        out.push_str(&format!("- {tool}\n"));
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn render_metadata_with_ladder(
    doc_header: &str,
    session: &Session,
    raw_title: &str,
    folder_opt: Option<&str>,
    total_conv: usize,
    user_count: usize,
    assistant_count: usize,
    tool_count: usize,
    slice_line: &str,
    omitted_older: usize,
    masked_secrets: u32,
    footer_block: &str,
) -> String {
    let time = |at| timestamp(at).unwrap_or_else(|| "-".into());
    let session_ref = session.reference();
    let title_steps = [80usize, 32];
    let folder_steps: Vec<Option<String>> = match folder_opt {
        Some(f) => vec![
            Some(cut_middle(f, 96)),
            Some(cut_middle(f, 40)),
            Some("-".into()),
        ],
        None => vec![None],
    };
    let session_steps = [session_ref.clone(), cut_middle(&session_ref, 64)];

    let mut last_header = String::new();
    for s_val in &session_steps {
        for f_val in &folder_steps {
            for &t_max in &title_steps {
                let t_val = cut(raw_title, t_max);
                let f_str = f_val.as_deref().unwrap_or("-");
                let header = format!(
                    "{doc_header}\n\
                     agent: {} ({})\n\
                     session: {s_val}\n\
                     title: {t_val}\n\
                     folder: {f_str}\n\
                     time: {} -> {}\n\
                     total turns: {total_conv} ({user_count} user, {assistant_count} assistant, {tool_count} tool calls)\n\
                     slice: {slice_line}\n\
                     omitted earlier turns: {omitted_older}\n\
                     masked secrets: {masked_secrets}\n",
                    session.agent,
                    session.agent.display_name(),
                    time(session.first_at),
                    time(session.last_at),
                );
                if header.chars().count() + footer_block.chars().count() <= META_BUDGET_MAX {
                    return header;
                }
                last_header = header;
            }
        }
    }
    last_header
}

fn slice_to_json(slice: HandoffSlice, brief_turns: usize) -> serde_json::Value {
    match slice {
        HandoffSlice::Smart => serde_json::json!({ "kind": "smart", "turns": brief_turns }),
        HandoffSlice::Last(n) => serde_json::json!({ "kind": "last", "turns": n }),
        HandoffSlice::FromTurn(n) => serde_json::json!({ "kind": "from_turn", "from_turn": n }),
        HandoffSlice::Full => serde_json::json!({ "kind": "full" }),
    }
}

/// Shared proportional section builder for both `BRIEF.md` (`cap = 24_000`) and
/// `HandoffExport` clipboard copy (`cap = clipboard_max_chars`).
#[allow(clippy::too_many_arguments)]
pub fn build_proportional_markdown(
    doc_header: &str,
    footer_block: &str,
    trunc_marker_fn: impl Fn(usize) -> String,
    session: &Session,
    raw_turns: &[Turn],
    masker: &Masker,
    opts: &HandoffOptions,
    brief_turns: usize,
    cap: usize,
) -> (HandoffBrief, u32) {
    let (_, conv) = collect_conversational(raw_turns, masker);
    let total_conv = conv.len();
    let user_count = conv.iter().filter(|t| t.role == Role::User).count();
    let assistant_count = total_conv - user_count;
    let tool_count = raw_turns.iter().filter(|t| t.role == Role::Tool).count();

    let resolved_title = resolve_masked_title(session, Some(raw_turns), masker, None);
    let title_secrets = if session.title == UNTITLED {
        0
    } else {
        masker.mask(&resolved_title).1
    };
    let (masked_folder, folder_secrets) = match session.cwd.as_deref() {
        Some(cwd) => {
            let (m, c) = mask_one_line(&cwd.to_string_lossy(), masker);
            (Some(m), c)
        }
        None => (None, 0),
    };
    // Avoid double-counting: resolve_masked_title already masked; count raw title occurrences.
    let raw_title_secrets = if session.title == UNTITLED {
        0
    } else {
        let mut t_count = masker.mask(&session.title).1;
        if let Some(first_user) = raw_turns.iter().find(|t| t.role == Role::User) {
            let raw_line = one_line(&first_user.text);
            if raw_line.chars().count() > 200 {
                let prefix: String = raw_line.chars().take(200).collect();
                if prefix.trim() == session.title {
                    t_count = masker.mask(&raw_line).1;
                }
            }
        }
        t_count.max(title_secrets)
    };

    // Steering instruction (masked BEFORE cutting).
    let (note_section, note_secrets) = match opts.note.as_deref() {
        Some(raw) => {
            let (masked, count) = mask_and_clean(raw, masker);
            let trimmed = masked.trim();
            if trimmed.is_empty() {
                (String::new(), 0)
            } else {
                let budget = NOTE_MAX_CHARS.min(cap / 5);
                let body = cut(trimmed, budget.saturating_sub(28).max(16));
                (format!("\n## Steering instruction\n{body}\n"), count)
            }
        }
        None => (String::new(), 0),
    };

    // First user turn for ## Opening goal.
    let first_user_turn = conv.iter().find(|t| t.role == Role::User);
    let opening_goal_section = first_user_turn.map(|u| {
        let budget = OPENING_GOAL_MAX.min(cap / 5);
        let at_str = timestamp(u.at)
            .map(|ts| format!(", {ts}"))
            .unwrap_or_default();
        let heading = format!("\n## Opening goal\nTurn #{} (user{at_str}):\n", u.num);
        let room = budget.saturating_sub(heading.chars().count() + 1).max(16);
        let body = cut(u.text.trim_end_matches('\n'), room);
        (u.num, format!("{heading}{body}\n"), u.secret_count)
    });

    // Footprint trail (<= 30 unique allowlisted items).
    let (footprints, omitted_fp) = collect_footprints(raw_turns, masker);
    let footprint_count = footprints.len();
    let footprint_section = if footprints.is_empty() {
        String::new()
    } else {
        let budget = 3_200usize.min(cap / 4);
        let mut s = String::from("\n## Touched files and commands\n");
        let mut shown = 0usize;
        let more_line =
            |rem: usize| format!("- ... and {rem} more tool entries in TRANSCRIPT.md\n");
        for (i, fp) in footprints.iter().enumerate() {
            let line = format!("- {}\n", fp.label);
            let remaining_after = footprints.len().saturating_sub(i + 1) + omitted_fp;
            let reserve = if remaining_after > 0 {
                more_line(remaining_after).chars().count()
            } else {
                0
            };
            if s.chars().count() + line.chars().count() + reserve > budget {
                break;
            }
            s.push_str(&line);
            shown += 1;
        }
        let rem = footprints.len().saturating_sub(shown) + omitted_fp;
        if rem > 0 {
            let m = more_line(rem);
            if s.chars().count() + m.chars().count() <= budget {
                s.push_str(&m);
            }
        }
        s
    };

    // Determine requested slice range (1-based).
    let (req_start, req_end, slice_label_base, conv_heading) = if total_conv == 0 {
        (
            1,
            0,
            "empty (0 turns)".to_string(),
            "## Selected conversation",
        )
    } else {
        match opts.slice {
            HandoffSlice::Smart => {
                let take = brief_turns.max(1).min(total_conv);
                let s = total_conv - take + 1;
                (
                    s,
                    total_conv,
                    format!("smart (latest {brief_turns} turns"),
                    "## Recent conversation",
                )
            }
            HandoffSlice::Last(n) => {
                let take = n.max(1).min(total_conv);
                let s = total_conv - take + 1;
                (
                    s,
                    total_conv,
                    format!("last {n}"),
                    "## Selected conversation",
                )
            }
            HandoffSlice::FromTurn(n) => {
                if n > total_conv {
                    (
                        total_conv,
                        total_conv,
                        format!("from_turn {n} (clamped to Turn #{total_conv} of {total_conv})"),
                        "## Selected conversation",
                    )
                } else {
                    let s = n.max(1);
                    (
                        s,
                        total_conv,
                        format!("from_turn {s}"),
                        "## Selected conversation",
                    )
                }
            }
            HandoffSlice::Full => (
                1,
                total_conv,
                "full".to_string(),
                "## Selected conversation",
            ),
        }
    };

    let selected: Vec<&ConvTurn> = if total_conv == 0 {
        Vec::new()
    } else {
        conv[(req_start - 1)..req_end].iter().collect()
    };

    // Fit turns newest-to-oldest, reinstating ## Opening goal if Turn #<U1> is dropped or truncated.
    let mut include_goal = first_user_turn.is_some_and(|u| u.num < req_start);
    let mut chosen_blocks: Vec<(usize, String, u32)> = Vec::new();
    let mut truncated_turns: Vec<usize> = Vec::new();
    let mut omitted_older = req_start.saturating_sub(1);

    for _pass in 0..2 {
        chosen_blocks.clear();
        truncated_turns.clear();
        let goal_str = if include_goal {
            opening_goal_section
                .as_ref()
                .map(|(_, s, _)| s.as_str())
                .unwrap_or("")
        } else {
            ""
        };
        let fixed_len = META_BUDGET_MAX
            + note_section.chars().count()
            + goal_str.chars().count()
            + footprint_section.chars().count()
            + if selected.is_empty() {
                0
            } else {
                format!("\n{conv_heading}\n").chars().count()
            };
        let mut remaining = cap.saturating_sub(fixed_len);
        let mut dropped_in_fit = 0usize;

        for (rev_idx, turn) in selected.iter().rev().enumerate() {
            let block = format_turn_block(turn);
            let blen = block.chars().count() + usize::from(!chosen_blocks.is_empty());
            if blen <= remaining {
                remaining -= blen;
                chosen_blocks.push((turn.num, block, turn.secret_count));
            } else if rev_idx == 0 && remaining > 40 {
                let marker = trunc_marker_fn(turn.num);
                let role_str = if turn.role == Role::User {
                    "user"
                } else {
                    "assistant"
                };
                let heading = match timestamp(turn.at) {
                    Some(at) => format!("### Turn #{} - {role_str} ({at})\n", turn.num),
                    None => format!("### Turn #{} - {role_str}\n", turn.num),
                };
                let body_room =
                    remaining.saturating_sub(heading.chars().count() + marker.chars().count() + 2);
                let cut_body = cut(turn.text.trim_end_matches('\n'), body_room);
                let truncated_block = format!("{heading}{cut_body}\n{marker}\n");
                remaining = remaining.saturating_sub(truncated_block.chars().count());
                truncated_turns.push(turn.num);
                chosen_blocks.push((turn.num, truncated_block, turn.secret_count));
            } else {
                dropped_in_fit = selected.len() - rev_idx;
                break;
            }
        }
        chosen_blocks.reverse();
        omitted_older = req_start.saturating_sub(1) + dropped_in_fit;

        // Check if Turn #<U1> is still present untruncated; if not, reinstate ## Opening goal.
        let u1_present_untruncated = first_user_turn.is_none_or(|u| {
            chosen_blocks.iter().any(|(n, _, _)| *n == u.num) && !truncated_turns.contains(&u.num)
        });
        if !include_goal && !u1_present_untruncated {
            include_goal = true;
            continue;
        }
        break;
    }

    let included_turns = match (chosen_blocks.first(), chosen_blocks.last()) {
        (Some((first, _, _)), Some((last, _, _))) => Some(*first..=*last),
        _ => None,
    };

    let slice_line = if matches!(opts.slice, HandoffSlice::FromTurn(n) if total_conv > 0 && n > total_conv)
    {
        slice_label_base
    } else if let Some(ref range) = included_turns {
        if matches!(opts.slice, HandoffSlice::Smart) {
            format!(
                "{slice_label_base}; Turn #{}..Turn #{})",
                range.start(),
                range.end()
            )
        } else {
            format!(
                "{slice_label_base} (Turn #{}..Turn #{})",
                range.start(),
                range.end()
            )
        }
    } else {
        slice_label_base
    };

    let goal_str = if include_goal {
        opening_goal_section
            .as_ref()
            .map(|(_, s, _)| s.as_str())
            .unwrap_or("")
    } else {
        ""
    };
    let goal_secrets = if include_goal {
        opening_goal_section.as_ref().map_or(0, |(_, _, c)| *c)
    } else {
        0
    };
    let turn_secrets: u32 = chosen_blocks.iter().map(|(_, _, c)| *c).sum();
    let total_masked =
        raw_title_secrets + folder_secrets + note_secrets + goal_secrets + turn_secrets;

    let metadata = render_metadata_with_ladder(
        doc_header,
        session,
        &resolved_title,
        masked_folder.as_deref(),
        total_conv,
        user_count,
        assistant_count,
        tool_count,
        &slice_line,
        omitted_older,
        total_masked,
        footer_block,
    );

    let mut text = metadata;
    text.push_str(&note_section);
    text.push_str(goal_str);
    text.push_str(&footprint_section);
    if !chosen_blocks.is_empty() {
        text.push_str(&format!("\n{conv_heading}\n"));
        for (i, (_, block, _)) in chosen_blocks.iter().enumerate() {
            if i > 0 {
                text.push('\n');
            }
            text.push_str(block);
        }
    }
    text.push_str(footer_block);

    // Final hard invariant safety trim (should already fit by construction).
    if text.chars().count() > cap {
        let keep = cap.saturating_sub(footer_block.chars().count());
        let mut head = cut(&text, keep);
        head.push_str(footer_block);
        text = head;
    }

    let chars = text.chars().count();
    (
        HandoffBrief {
            text,
            chars,
            included_turns,
            omitted_older_turns: omitted_older,
            truncated_turns,
            footprint_count,
            omitted_footprint_count: omitted_fp,
            masked_secrets: total_masked,
        },
        note_secrets,
    )
}

/// Builds Tier-1 `BRIEF.md` (`cap = BRIEF_CAP = 24_000`).
pub fn build_handoff_brief(
    session: &Session,
    raw_turns: &[Turn],
    masker: &Masker,
    opts: &HandoffOptions,
    brief_turns: usize,
) -> HandoffBrief {
    let footer = "\n## How to continue\n\
                  - Read this file once to recover context; do not read external agent home folders.\n\
                  - Only if you need earlier context or full text of a truncated turn, search or read `TRANSCRIPT.md` in this same folder by `Turn #N`.\n";
    let (brief, _) = build_proportional_markdown(
        "# sessiontower handoff brief v1",
        footer,
        |n| format!("[truncated; read full text in TRANSCRIPT.md under Turn #{n}]"),
        session,
        raw_turns,
        masker,
        opts,
        brief_turns,
        BRIEF_CAP,
    );
    brief
}

/// Renders Tier-2 `TRANSCRIPT.md` (full cleaned unpaged history).
/// Its `masked secrets:` count excludes `BRIEF.md`-only steering notes.
pub fn render_handoff_transcript(
    session: &Session,
    raw_turns: &[Turn],
    masker: &Masker,
) -> (String, u32) {
    let (preamble_tools, conv) = collect_conversational(raw_turns, masker);
    let total_conv = conv.len();
    let user_count = conv.iter().filter(|t| t.role == Role::User).count();
    let assistant_count = total_conv - user_count;
    let tool_count = raw_turns.iter().filter(|t| t.role == Role::Tool).count();

    let resolved_title = resolve_masked_title(session, Some(raw_turns), masker, None);
    let title_secrets = if session.title == UNTITLED {
        0
    } else {
        let mut t_count = masker.mask(&session.title).1;
        if let Some(first_user) = raw_turns.iter().find(|t| t.role == Role::User) {
            let raw_line = one_line(&first_user.text);
            if raw_line.chars().count() > 200 {
                let prefix: String = raw_line.chars().take(200).collect();
                if prefix.trim() == session.title {
                    t_count = masker.mask(&raw_line).1;
                }
            }
        }
        t_count
    };
    let (masked_folder, folder_secrets) = match session.cwd.as_deref() {
        Some(cwd) => {
            let (m, c) = mask_one_line(&cwd.to_string_lossy(), masker);
            (Some(m), c)
        }
        None => (None, 0),
    };
    let preamble_secrets: u32 = raw_turns
        .iter()
        .take_while(|t| t.role == Role::Tool)
        .map(|t| masker.mask(&t.text).1)
        .sum();
    let turn_secrets: u32 = conv.iter().map(|t| t.secret_count).sum();
    let total_masked = title_secrets + folder_secrets + preamble_secrets + turn_secrets;

    let time = |at| timestamp(at).unwrap_or_else(|| "-".into());
    let mut out = format!(
        "# sessiontower handoff transcript v1\n\
         agent: {} ({})\n\
         session: {}\n\
         title: {resolved_title}\n\
         folder: {}\n\
         time: {} -> {}\n\
         total turns: {total_conv} ({user_count} user, {assistant_count} assistant, {tool_count} tool calls)\n\
         masked secrets: {total_masked}\n",
        session.agent,
        session.agent.display_name(),
        session.reference(),
        masked_folder.as_deref().unwrap_or("-"),
        time(session.first_at),
        time(session.last_at),
    );
    if !preamble_tools.is_empty() {
        out.push_str("\n### Preamble - tools\n");
        for tool in preamble_tools {
            out.push_str(&format!("- {tool}\n"));
        }
    }
    for t in &conv {
        out.push('\n');
        out.push_str(&format_turn_block(t));
    }
    (out, total_masked)
}

// ---------------------------------------------------------------- US1: Git info/exclude (T014) ---

fn check_git_dir_valid(dir: &Path) -> bool {
    dir.join("HEAD").is_file() && dir.join("config").is_file()
}

fn resolve_commondir(git_dir: &Path) -> Result<PathBuf, String> {
    let cd_path = git_dir.join("commondir");
    if !cd_path.is_file() {
        return Ok(git_dir.to_path_buf());
    }
    let meta = fs::symlink_metadata(&cd_path).map_err(|e| e.to_string())?;
    if is_symlink_or_reparse(&meta) {
        return Err("commondir is a symlink or reparse point".into());
    }
    let raw = fs::read_to_string(&cd_path).map_err(|e| e.to_string())?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("empty commondir".into());
    }
    let target = if Path::new(trimmed).is_absolute() {
        PathBuf::from(trimmed)
    } else {
        git_dir.join(trimmed)
    };
    let canon = strip_verbatim(&fs::canonicalize(&target).map_err(|e| e.to_string())?);
    if !check_git_dir_valid(&canon) {
        return Err("commondir does not point to a valid git dir".into());
    }
    Ok(canon)
}

fn read_core_worktree(config_path: &Path) -> Option<String> {
    let text = fs::read_to_string(config_path).ok()?;
    let mut in_core = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_core = trimmed[1..trimmed.len() - 1]
                .trim()
                .eq_ignore_ascii_case("core");
            continue;
        }
        if in_core
            && let Some((k, v)) = trimmed.split_once('=')
            && k.trim().eq_ignore_ascii_case("worktree")
        {
            return Some(v.trim().trim_matches('"').to_string());
        }
    }
    None
}

fn paths_equal_canon(a: &Path, b: &Path) -> bool {
    let (Ok(ca), Ok(cb)) = (fs::canonicalize(a), fs::canonicalize(b)) else {
        return false;
    };
    let (sa, sb) = (strip_verbatim(&ca), strip_verbatim(&cb));
    if cfg!(windows) {
        sa.to_string_lossy()
            .eq_ignore_ascii_case(&sb.to_string_lossy())
    } else {
        sa == sb
    }
}

fn find_first_dot_git(start: &Path) -> Option<(PathBuf, PathBuf)> {
    let mut cur = Some(start);
    while let Some(dir) = cur {
        let dot_git = dir.join(".git");
        if fs::symlink_metadata(&dot_git).is_ok() {
            return Some((dir.to_path_buf(), dot_git));
        }
        cur = dir.parent();
    }
    None
}

/// Resolves `<git_dir>/info/exclude` (or `commondir/info/exclude`) without spawning `git`.
/// Stops at the first `.git` ancestor and verifies 4-case ownership.
/// Returns `Ok(None)` when `target_cwd` is not inside any Git repository.
pub fn resolve_git_exclude_path(target_cwd: &Path) -> Result<Option<PathBuf>, String> {
    let Some((worktree_root, dot_git)) = find_first_dot_git(target_cwd) else {
        return Ok(None);
    };
    let meta = fs::symlink_metadata(&dot_git).map_err(|e| e.to_string())?;
    if is_symlink_or_reparse(&meta) {
        return Err(".git is a symlink or reparse point".into());
    }

    let common_dir = if meta.is_dir() {
        // Case 1 / Case 4: standard .git/ or external commondir on .git/
        if !dot_git.join("HEAD").is_file() {
            return Err(".git directory missing HEAD".into());
        }
        let common = resolve_commondir(&dot_git)?;
        if !check_git_dir_valid(&common) {
            return Err(".git directory missing config or valid commondir".into());
        }
        common
    } else if meta.is_file() {
        // Case 2 (linked worktree) or Case 3 (submodule)
        let content = fs::read_to_string(&dot_git).map_err(|e| e.to_string())?;
        let Some(raw_target) = content
            .lines()
            .next()
            .and_then(|l| l.strip_prefix("gitdir:"))
        else {
            return Err("invalid .git gitdir file".into());
        };
        let target = raw_target.trim();
        if target.is_empty() {
            return Err("empty gitdir pointer".into());
        }
        let git_dir_raw = if Path::new(target).is_absolute() {
            PathBuf::from(target)
        } else {
            worktree_root.join(target)
        };
        let git_dir_meta = fs::symlink_metadata(&git_dir_raw).map_err(|e| e.to_string())?;
        if is_symlink_or_reparse(&git_dir_meta) || !git_dir_meta.is_dir() {
            return Err("gitdir target missing or reparse point".into());
        }
        let git_dir = strip_verbatim(&fs::canonicalize(&git_dir_raw).map_err(|e| e.to_string())?);
        if !git_dir.join("HEAD").is_file() {
            return Err("gitdir missing HEAD".into());
        }

        // Verify ownership via back-link (<wt_gitdir>/gitdir), submodule (.git/modules/), or core.worktree.
        let back_link = git_dir.join("gitdir");
        let worktree_verified = if back_link.is_file() {
            let back = fs::read_to_string(&back_link).map_err(|e| e.to_string())?;
            let back_path = PathBuf::from(back.trim());
            let back_abs = if back_path.is_absolute() {
                back_path
            } else {
                git_dir.join(back_path)
            };
            paths_equal_canon(&back_abs, &dot_git)
        } else if git_dir.components().any(|c| c.as_os_str() == "modules") {
            if let Some(wt) = read_core_worktree(&git_dir.join("config")) {
                let wt_path = if Path::new(&wt).is_absolute() {
                    PathBuf::from(wt)
                } else {
                    git_dir.join(wt)
                };
                paths_equal_canon(&wt_path, &worktree_root)
            } else {
                false
            }
        } else if let Some(wt) = read_core_worktree(&git_dir.join("config")) {
            let wt_path = if Path::new(&wt).is_absolute() {
                PathBuf::from(wt)
            } else {
                git_dir.join(wt)
            };
            paths_equal_canon(&wt_path, &worktree_root)
        } else {
            false
        };
        if !worktree_verified {
            return Err("gitdir ownership verification failed".into());
        }
        resolve_commondir(&git_dir)?
    } else {
        return Err("unsupported .git entry type".into());
    };

    Ok(Some(common_dir.join("info").join("exclude")))
}

fn has_gitignore_negation(worktree_root: &Path, target_cwd: &Path) -> bool {
    let mut dirs = Vec::new();
    let mut cur = target_cwd.to_path_buf();
    loop {
        dirs.push(cur.clone());
        if paths_equal_canon(&cur, worktree_root) {
            break;
        }
        let Some(parent) = cur.parent() else {
            break;
        };
        cur = parent.to_path_buf();
    }
    for dir in dirs {
        let gi = dir.join(".gitignore");
        let Ok(text) = fs::read_to_string(&gi) else {
            continue;
        };
        for line in text.lines() {
            let t = line.trim();
            if let Some(pat) = t.strip_prefix('!') {
                let p = pat.trim();
                if p == "*" || p == ".*" || p == "*.md" || p.contains("sessiontower") || p == "/*" {
                    return true;
                }
            }
        }
    }
    false
}

fn is_hardlinked(meta: &fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        meta.nlink() > 1
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        false
    }
}

#[cfg(windows)]
fn file_has_multiple_links(path: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::FromRawHandle;
    use windows_sys::Win32::Foundation::{GENERIC_READ, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, CreateFileW, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE,
        FILE_SHARE_READ, FILE_SHARE_WRITE, GetFileInformationByHandle, OPEN_EXISTING,
    };
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let handle = unsafe {
        CreateFileW(
            wide.as_ptr(),
            GENERIC_READ,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_OPEN_REPARSE_POINT,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return false;
    }
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetFileInformationByHandle(handle, &mut info) };
    let _file = unsafe { File::from_raw_handle(handle as _) };
    ok != 0 && info.nNumberOfLinks > 1
}

/// Ensures `.sessiontower/` is listed in the local Git `info/exclude` file (idempotently).
/// Never edits tracked `.gitignore`. Refuses symlinks, reparse points, hardlinks, and
/// repositories with broad `.gitignore` negation rules (`!*`, `!.*`, `!.sessiontower*`).
pub fn ensure_git_exclude(target_cwd: &Path, protected: &[PathBuf]) -> GitExcludeOutcome {
    let Some((worktree_root, _)) = find_first_dot_git(target_cwd) else {
        return GitExcludeOutcome {
            updated: false,
            exclude_path: None,
            warning: None,
        };
    };
    if has_gitignore_negation(&worktree_root, target_cwd) {
        return GitExcludeOutcome {
            updated: false,
            exclude_path: None,
            warning: Some("gitignore negation rule conflicts with .sessiontower/".into()),
        };
    }
    let exclude_path = match resolve_git_exclude_path(target_cwd) {
        Ok(Some(p)) => p,
        Ok(None) => {
            return GitExcludeOutcome {
                updated: false,
                exclude_path: None,
                warning: None,
            };
        }
        Err(reason) => {
            return GitExcludeOutcome {
                updated: false,
                exclude_path: None,
                warning: Some(reason),
            };
        }
    };
    // Ensure we are not inside a protected agent store or cache dir (info/exclude is inside .git
    // intentionally, so check only protected paths directly).
    if let Ok(resolved) = fs::canonicalize(target_cwd).map(|p| strip_verbatim(&p)) {
        for root in protected {
            let pr = canonicalize_existing_prefix(root);
            if path_starts_with(&resolved, &pr) {
                return GitExcludeOutcome {
                    updated: false,
                    exclude_path: None,
                    warning: Some("target folder is inside protected path".into()),
                };
            }
        }
    }

    let info_dir = exclude_path.parent().expect("info/exclude has parent");
    if let Ok(m) = fs::symlink_metadata(info_dir) {
        if is_symlink_or_reparse(&m) || !m.is_dir() {
            return GitExcludeOutcome {
                updated: false,
                exclude_path: Some(exclude_path),
                warning: Some("git info directory is a symlink or not a directory".into()),
            };
        }
    } else if let Err(e) = fs::create_dir_all(info_dir) {
        return GitExcludeOutcome {
            updated: false,
            exclude_path: Some(exclude_path),
            warning: Some(e.to_string()),
        };
    }

    if let Ok(m) = fs::symlink_metadata(&exclude_path) {
        if is_symlink_or_reparse(&m) || !m.is_file() {
            return GitExcludeOutcome {
                updated: false,
                exclude_path: Some(exclude_path),
                warning: Some("git info/exclude is a symlink or not a file".into()),
            };
        }
        #[cfg(unix)]
        let hardlinked = is_hardlinked(&m);
        #[cfg(windows)]
        let hardlinked = is_hardlinked(&m) || file_has_multiple_links(&exclude_path);
        if hardlinked {
            return GitExcludeOutcome {
                updated: false,
                exclude_path: Some(exclude_path),
                warning: Some("git info/exclude has multiple hard links".into()),
            };
        }
    }

    let mut file = match OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&exclude_path)
    {
        Ok(f) => f,
        Err(e) => {
            return GitExcludeOutcome {
                updated: false,
                exclude_path: Some(exclude_path),
                warning: Some(e.to_string()),
            };
        }
    };
    if let Err(e) = file.lock() {
        return GitExcludeOutcome {
            updated: false,
            exclude_path: Some(exclude_path),
            warning: Some(e.to_string()),
        };
    }
    let mut existing = String::new();
    if let Err(e) = file.read_to_string(&mut existing) {
        return GitExcludeOutcome {
            updated: false,
            exclude_path: Some(exclude_path),
            warning: Some(e.to_string()),
        };
    }
    // Never treat `/.sessiontower/` as equivalent in nested subdirectories.
    if existing.lines().any(|l| l.trim() == ".sessiontower/") {
        return GitExcludeOutcome {
            updated: false,
            exclude_path: Some(exclude_path),
            warning: None,
        };
    }
    let prefix = if existing.is_empty() || existing.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    if let Err(e) = file.write_all(format!("{prefix}.sessiontower/\n").as_bytes()) {
        return GitExcludeOutcome {
            updated: false,
            exclude_path: Some(exclude_path),
            warning: Some(e.to_string()),
        };
    }
    GitExcludeOutcome {
        updated: true,
        exclude_path: Some(exclude_path),
        warning: None,
    }
}

// ---------------------------------------------------------------- US1: bundle staging & ACLs (T014) ---

fn format_utc_stamp(ms: i64) -> String {
    let dt = time::OffsetDateTime::from_unix_timestamp(ms.div_euclid(1000))
        .unwrap_or(time::OffsetDateTime::UNIX_EPOCH);
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        dt.year(),
        dt.month() as u8,
        dt.day(),
        dt.hour(),
        dt.minute(),
        dt.second()
    )
}

#[cfg(unix)]
fn ensure_private_dir(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    match fs::symlink_metadata(path) {
        Ok(m) => {
            if is_symlink_or_reparse(&m) || !m.is_dir() {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "directory is symlink or not a directory",
                ));
            }
            let euid = unsafe { libc::geteuid() };
            if m.uid() != euid || (m.permissions().mode() & 0o077 != 0) {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "existing directory is not owner-only 0700",
                ));
            }
            Ok(())
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let mut b = fs::DirBuilder::new();
            b.mode(0o700);
            b.create(path)
        }
        Err(e) => Err(e),
    }
}

#[cfg(unix)]
fn create_private_file_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)?;
    f.write_all(bytes)?;
    f.sync_all()
}

#[cfg(windows)]
fn current_owner_sid() -> io::Result<Vec<u8>> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    let mut token = std::ptr::null_mut();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut needed = 0u32;
    unsafe { GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut needed) };
    let mut buf = vec![0u8; needed.max(64) as usize];
    let ok = unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            buf.as_mut_ptr().cast(),
            buf.len() as u32,
            &mut needed,
        )
    };
    unsafe { CloseHandle(token) };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    let _tu = unsafe { &*(buf.as_ptr().cast::<TOKEN_USER>()) };
    Ok(buf)
}

#[cfg(windows)]
fn owner_sid_ptr(buf: &[u8]) -> windows_sys::Win32::Security::PSID {
    use windows_sys::Win32::Security::TOKEN_USER;
    unsafe { (*(buf.as_ptr().cast::<TOKEN_USER>())).User.Sid }
}

#[cfg(windows)]
fn sid_to_string(sid: windows_sys::Win32::Security::PSID) -> io::Result<String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
    let mut ptr: windows_sys::core::PWSTR = std::ptr::null_mut();
    if unsafe { ConvertSidToStringSidW(sid, &mut ptr) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut len = 0usize;
    unsafe {
        while *ptr.add(len) != 0 {
            len += 1;
        }
    }
    let s = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(ptr, len) });
    unsafe { LocalFree(ptr as _) };
    Ok(s)
}

#[cfg(windows)]
struct ScopedSd(windows_sys::Win32::Security::PSECURITY_DESCRIPTOR);

#[cfg(windows)]
impl Drop for ScopedSd {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                windows_sys::Win32::Foundation::LocalFree(self.0 as _);
            }
        }
    }
}

#[cfg(windows)]
fn domain_prefix_of_sid(sid_str: &str) -> Option<&str> {
    if !sid_str.starts_with("S-1-5-21-") || sid_str.split('-').count() != 8 {
        return None;
    }
    sid_str.rsplit_once('-').map(|(prefix, _)| prefix)
}

#[cfg(windows)]
enum SidLookup {
    Name(String),
    Unmapped,
    Other,
}

#[cfg(windows)]
fn lookup_account_name_for_sid(sid: windows_sys::Win32::Security::PSID) -> SidLookup {
    use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_NONE_MAPPED};
    use windows_sys::Win32::Security::LookupAccountSidW;
    let mut name_len = 0u32;
    let mut domain_len = 0u32;
    let mut sid_use = 0i32;
    let ok = unsafe {
        LookupAccountSidW(
            std::ptr::null(),
            sid,
            std::ptr::null_mut(),
            &mut name_len,
            std::ptr::null_mut(),
            &mut domain_len,
            &mut sid_use,
        )
    };
    if ok != 0 {
        return SidLookup::Other;
    }
    let err = io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
    if err == ERROR_NONE_MAPPED {
        return SidLookup::Unmapped;
    }
    if err != ERROR_INSUFFICIENT_BUFFER || name_len == 0 {
        return SidLookup::Other;
    }
    let mut name_buf = vec![0u16; name_len as usize];
    let mut domain_buf = vec![0u16; domain_len.max(1) as usize];
    let ok2 = unsafe {
        LookupAccountSidW(
            std::ptr::null(),
            sid,
            name_buf.as_mut_ptr(),
            &mut name_len,
            domain_buf.as_mut_ptr(),
            &mut domain_len,
            &mut sid_use,
        )
    };
    if ok2 == 0 {
        let err2 = io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
        return if err2 == ERROR_NONE_MAPPED {
            SidLookup::Unmapped
        } else {
            SidLookup::Other
        };
    }
    let name_slice = &name_buf[..name_len.min(name_buf.len() as u32) as usize];
    let name = String::from_utf16_lossy(name_slice)
        .trim_end_matches('\0')
        .to_string();
    SidLookup::Name(name)
}

#[cfg(windows)]
fn lookup_sid_string_by_name(name: &str) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
    use windows_sys::Win32::Security::LookupAccountNameW;
    let wide: Vec<u16> = std::ffi::OsStr::new(name)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut sid_len = 0u32;
    let mut domain_len = 0u32;
    let mut sid_use = 0i32;
    unsafe {
        LookupAccountNameW(
            std::ptr::null(),
            wide.as_ptr(),
            std::ptr::null_mut(),
            &mut sid_len,
            std::ptr::null_mut(),
            &mut domain_len,
            &mut sid_use,
        );
    }
    let err = io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
    if err != ERROR_INSUFFICIENT_BUFFER || sid_len == 0 {
        return None;
    }
    let mut sid_buf = vec![0u8; sid_len as usize];
    let mut domain_buf = vec![0u16; domain_len.max(1) as usize];
    let ok = unsafe {
        LookupAccountNameW(
            std::ptr::null(),
            wide.as_ptr(),
            sid_buf.as_mut_ptr().cast(),
            &mut sid_len,
            domain_buf.as_mut_ptr(),
            &mut domain_len,
            &mut sid_use,
        )
    };
    if ok == 0 {
        return None;
    }
    sid_to_string(sid_buf.as_mut_ptr().cast()).ok()
}

/// Builds a strict protected `D:P` DACL granting full control to the current user, `SYSTEM`,
/// and `BUILTIN\Administrators`, plus read/execute to `CodexSandboxUsers` if present on this
/// machine. Used only when creating `state_dir/handoff-temp` on a non-private parent or when
/// exporting an explicit file into a shared directory.
#[cfg(windows)]
fn make_strict_dp_sd(is_dir: bool) -> io::Result<ScopedSd> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Security::Authorization::{
        ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
    };
    let sid_buf = current_owner_sid()?;
    let sid_str = sid_to_string(owner_sid_ptr(&sid_buf))?;
    let codex_sid = lookup_sid_string_by_name("CodexSandboxUsers");
    let sddl = if is_dir {
        let mut s = format!("D:P(A;OICI;FA;;;{sid_str})(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)");
        if let Some(cs) = codex_sid {
            s.push_str(&format!("(A;OICI;GRGX;;;{cs})"));
        }
        s
    } else {
        let mut s = format!("D:P(A;;FA;;;{sid_str})(A;;FA;;;SY)(A;;FA;;;BA)");
        if let Some(cs) = codex_sid {
            s.push_str(&format!("(A;;GRGX;;;{cs})"));
        }
        s
    };
    let wide: Vec<u16> = std::ffi::OsStr::new(&sddl)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut sd = std::ptr::null_mut();
    let ok = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            wide.as_ptr(),
            SDDL_REVISION_1,
            &mut sd,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(ScopedSd(sd))
}

#[cfg(windows)]
fn is_allowed_windows_sid(
    is_self: bool,
    ace_sid_str: &str,
    my_domain_prefix: Option<&str>,
    lookup: SidLookup,
) -> bool {
    if is_self
        || matches!(ace_sid_str, "S-1-5-18" | "S-1-5-32-544" | "S-1-3-0")
        || ace_sid_str.starts_with("S-1-15-")
    {
        return true;
    }
    match lookup {
        SidLookup::Name(name) => name.to_ascii_lowercase().starts_with("codexsandbox"),
        SidLookup::Unmapped => {
            ace_sid_str.starts_with("S-1-5-21-")
                && ace_sid_str.split('-').count() == 8
                && my_domain_prefix.is_some_and(|dom| !ace_sid_str.starts_with(&format!("{dom}-")))
        }
        SidLookup::Other => false,
    }
}

/// Verifies a Windows directory or file has a private DACL compatible with Windows sandboxes
/// (allowing the current user, `SYSTEM`, `Administrators`, `CREATOR OWNER`, `S-1-15-*`
/// AppContainer/capability SIDs, mapped `CodexSandbox*` accounts, and unmapped non-machine-domain
/// Restricted-Token capability SIDs; rejecting `Everyone`, `Authenticated Users`, `BUILTIN\Users`,
/// other local accounts, and any mapped domain user/group).
#[cfg(windows)]
fn verify_windows_private_acl(path: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Security::Authorization::{GetNamedSecurityInfoW, SE_FILE_OBJECT};
    use windows_sys::Win32::Security::{
        ACCESS_ALLOWED_ACE, ACE_HEADER, ACL_SIZE_INFORMATION, AclSizeInformation,
        DACL_SECURITY_INFORMATION, EqualSid, GetAce, GetAclInformation, GetSecurityDescriptorDacl,
        OWNER_SECURITY_INFORMATION,
    };
    const ACCESS_ALLOWED_ACE_TYPE: u8 = 0;
    const ACCESS_DENIED_ACE_TYPE: u8 = 1;

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut owner_sid = std::ptr::null_mut();
    let mut dacl = std::ptr::null_mut();
    let mut sd = std::ptr::null_mut();
    let err = unsafe {
        GetNamedSecurityInfoW(
            wide.as_ptr(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &mut owner_sid,
            std::ptr::null_mut(),
            &mut dacl,
            std::ptr::null_mut(),
            &mut sd,
        )
    };
    if err != 0 {
        return Err(io::Error::from_raw_os_error(err as i32));
    }
    let _guard = ScopedSd(sd);
    let sid_buf = current_owner_sid()?;
    let my_sid = owner_sid_ptr(&sid_buf);
    let my_sid_str = sid_to_string(my_sid)?;
    let my_domain_prefix = domain_prefix_of_sid(&my_sid_str);

    if owner_sid.is_null() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "missing owner SID",
        ));
    }
    let owner_sid_str = sid_to_string(owner_sid)?;
    let owner_ok = unsafe { EqualSid(owner_sid, my_sid) } != 0
        || matches!(owner_sid_str.as_str(), "S-1-5-32-544" | "S-1-5-18");
    if !owner_ok {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "existing owner mismatch",
        ));
    }

    let mut present = 0;
    let mut defaulted = 0;
    let mut dacl_ptr = dacl;
    if unsafe { GetSecurityDescriptorDacl(sd, &mut present, &mut dacl_ptr, &mut defaulted) } == 0
        || present == 0
        || dacl_ptr.is_null()
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "missing DACL",
        ));
    }
    let mut acl_info = ACL_SIZE_INFORMATION {
        AceCount: 0,
        AclBytesInUse: 0,
        AclBytesFree: 0,
    };
    if unsafe {
        GetAclInformation(
            dacl_ptr,
            (&mut acl_info as *mut ACL_SIZE_INFORMATION).cast(),
            std::mem::size_of::<ACL_SIZE_INFORMATION>() as u32,
            AclSizeInformation,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    if acl_info.AceCount == 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "empty DACL",
        ));
    }

    let mut saw_owner_or_admin = false;
    for i in 0..acl_info.AceCount {
        let mut ace_ptr = std::ptr::null_mut();
        if unsafe { GetAce(dacl_ptr, i, &mut ace_ptr) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let header = unsafe { &*(ace_ptr.cast::<ACE_HEADER>()) };
        match header.AceType {
            ACCESS_DENIED_ACE_TYPE => continue,
            ACCESS_ALLOWED_ACE_TYPE => {
                let ace = unsafe { &*(ace_ptr.cast::<ACCESS_ALLOWED_ACE>()) };
                let ace_sid = (&ace.SidStart as *const u32).cast_mut().cast();
                let ace_sid_str = sid_to_string(ace_sid)?;
                let is_self = unsafe { EqualSid(ace_sid, my_sid) } != 0;
                if is_self || ace_sid_str == "S-1-5-32-544" {
                    saw_owner_or_admin = true;
                }
                let allowed = is_allowed_windows_sid(
                    is_self,
                    &ace_sid_str,
                    my_domain_prefix,
                    lookup_account_name_for_sid(ace_sid),
                );
                if !allowed {
                    return Err(io::Error::new(
                        io::ErrorKind::PermissionDenied,
                        format!("existing ACL grants access to disallowed SID {ace_sid_str}"),
                    ));
                }
            }
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "unsupported ACE type",
                ));
            }
        }
    }
    if !saw_owner_or_admin {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "DACL does not grant owner or administrators access",
        ));
    }
    Ok(())
}

#[cfg(windows)]
fn ensure_private_dir(path: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::ERROR_ALREADY_EXISTS;
    use windows_sys::Win32::Storage::FileSystem::CreateDirectoryW;
    match fs::symlink_metadata(path) {
        Ok(m) => {
            if is_symlink_or_reparse(&m) || !m.is_dir() {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "directory is reparse point or not a directory",
                ));
            }
            verify_windows_private_acl(path)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let parent = path.parent().ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "directory has no parent")
            })?;
            verify_windows_private_acl(parent)?;
            let wide: Vec<u16> = path
                .as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            if unsafe { CreateDirectoryW(wide.as_ptr(), std::ptr::null()) } == 0 {
                let err = io::Error::last_os_error();
                if err.raw_os_error() == Some(ERROR_ALREADY_EXISTS as i32) {
                    return verify_windows_private_acl(path);
                }
                return Err(err);
            }
            if let Err(e) = verify_windows_private_acl(path) {
                let _ = fs::remove_dir(path);
                return Err(e);
            }
            Ok(())
        }
        Err(e) => Err(e),
    }
}

#[cfg(windows)]
fn ensure_private_dir_strict_dp(path: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::ERROR_ALREADY_EXISTS;
    use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
    use windows_sys::Win32::Storage::FileSystem::CreateDirectoryW;
    match fs::symlink_metadata(path) {
        Ok(m) => {
            if is_symlink_or_reparse(&m) || !m.is_dir() {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "directory is reparse point or not a directory",
                ));
            }
            verify_windows_private_acl(path)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let inherit = path
                .parent()
                .is_some_and(|p| verify_windows_private_acl(p).is_ok());
            let sd = if inherit {
                None
            } else {
                Some(make_strict_dp_sd(true)?)
            };
            let sa = sd.as_ref().map(|s| SECURITY_ATTRIBUTES {
                nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: s.0,
                bInheritHandle: 0,
            });
            let sa_ptr = sa
                .as_ref()
                .map_or(std::ptr::null(), |s| s as *const SECURITY_ATTRIBUTES);
            let wide: Vec<u16> = path
                .as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            if unsafe { CreateDirectoryW(wide.as_ptr(), sa_ptr) } == 0 {
                let err = io::Error::last_os_error();
                if err.raw_os_error() == Some(ERROR_ALREADY_EXISTS as i32) {
                    return verify_windows_private_acl(path);
                }
                return Err(err);
            }
            if let Err(e) = verify_windows_private_acl(path) {
                let _ = fs::remove_dir(path);
                return Err(e);
            }
            Ok(())
        }
        Err(e) => Err(e),
    }
}

#[cfg(unix)]
fn ensure_private_dir_strict_dp(path: &Path) -> io::Result<()> {
    ensure_private_dir(path)
}

#[cfg(windows)]
fn create_private_file_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::FromRawHandle;
    use windows_sys::Win32::Foundation::{GENERIC_WRITE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
    use windows_sys::Win32::Storage::FileSystem::{
        CREATE_NEW, CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ,
    };
    let inherit = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .pipe_private_parent();
    let sd = if inherit {
        None
    } else {
        Some(make_strict_dp_sd(false)?)
    };
    let sa = sd.as_ref().map(|s| SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: s.0,
        bInheritHandle: 0,
    });
    let sa_ptr = sa
        .as_ref()
        .map_or(std::ptr::null(), |s| s as *const SECURITY_ATTRIBUTES);
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let handle = unsafe {
        CreateFileW(
            wide.as_ptr(),
            GENERIC_WRITE,
            FILE_SHARE_READ,
            sa_ptr,
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    let mut f = unsafe { File::from_raw_handle(handle as _) };
    let write_res = f.write_all(bytes).and_then(|()| f.sync_all());
    drop(f);
    if let Err(e) = write_res {
        let _ = fs::remove_file(path);
        return Err(e);
    }
    if let Err(e) = verify_windows_private_acl(path) {
        let _ = fs::remove_file(path);
        return Err(e);
    }
    Ok(())
}

#[cfg(windows)]
trait PrivateParentExt {
    fn pipe_private_parent(&self) -> bool;
}

#[cfg(windows)]
impl PrivateParentExt for Path {
    fn pipe_private_parent(&self) -> bool {
        verify_windows_private_acl(self).is_ok()
    }
}

fn candidate_temp_root(env: &Env, state_dir: &Path) -> PathBuf {
    #[cfg(unix)]
    {
        let _ = (env, state_dir);
        let euid = unsafe { libc::geteuid() };
        std::env::temp_dir().join(format!("sessiontower-handoff-{euid}"))
    }
    #[cfg(windows)]
    {
        let sys_temp = std::env::temp_dir();
        let sys_canon = fs::canonicalize(&sys_temp)
            .map(|p| strip_verbatim(&p))
            .unwrap_or_else(|_| sys_temp.clone());
        let in_home = fs::canonicalize(&env.home)
            .map(|p| path_starts_with(&sys_canon, &strip_verbatim(&p)))
            .unwrap_or(false);
        let in_local = env
            .var("LOCALAPPDATA")
            .and_then(|v| fs::canonicalize(v).ok())
            .is_some_and(|p| path_starts_with(&sys_canon, &strip_verbatim(&p)));
        if (in_home || in_local)
            && fs::symlink_metadata(&sys_temp).is_ok_and(|m| !is_symlink_or_reparse(&m))
        {
            sys_temp.join("sessiontower-handoff")
        } else {
            state_dir.join("handoff-temp")
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn write_bundle_into_root(
    root_dir: &Path,
    staging: StagingMode,
    session: &Session,
    opts: &HandoffOptions,
    brief_turns: usize,
    total_conv: usize,
    brief: &HandoffBrief,
    transcript_text: &str,
    bundle_masked: u32,
    now_ms: i64,
    protected: &[PathBuf],
) -> io::Result<(String, PathBuf, String)> {
    ensure_safe_write_target(root_dir, protected)?;
    if staging == StagingMode::Workspace {
        let st_dir = root_dir.parent().expect("workspace root has .sessiontower");
        ensure_private_dir(st_dir)?;
    } else if staging == StagingMode::UserTemp
        && root_dir.file_name().is_some_and(|n| n == "handoff-temp")
        && let Some(parent) = root_dir.parent()
    {
        fs::create_dir_all(parent)?;
        ensure_private_dir_strict_dp(root_dir)?;
    }
    if !(staging == StagingMode::UserTemp
        && root_dir.file_name().is_some_and(|n| n == "handoff-temp"))
    {
        ensure_private_dir(root_dir)?;
    }

    let stamp = format_utc_stamp(now_ms);
    let slug = safe_id_slug(&session.id);
    let brief_bytes = brief.text.as_bytes();
    let transcript_bytes = transcript_text.as_bytes();
    let brief_sha = sha256_hex(brief_bytes);
    let transcript_sha = sha256_hex(transcript_bytes);

    let mut last_err = None;
    for attempt in 0..8u16 {
        let seq = ((now_ms as u64).wrapping_add(u64::from(attempt) * 2654435761) & 0xffff) as u16;
        let bundle_id = format!("{stamp}-{}-{slug}-{seq:04x}", session.agent.as_str());
        let bundle_dir = root_dir.join(&bundle_id);
        match ensure_private_dir(&bundle_dir) {
            Ok(()) => {
                let meta = HandoffBundleMeta {
                    version: 1,
                    bundle_id: bundle_id.clone(),
                    session_ref: session.reference(),
                    agent: session.agent.as_str().to_string(),
                    created_at_ms: now_ms,
                    staging: staging.as_str().to_string(),
                    slice: slice_to_json(opts.slice, brief_turns),
                    total_turns: total_conv,
                    brief_chars: brief.chars,
                    omitted_older_turns: brief.omitted_older_turns,
                    truncated_turns: brief.truncated_turns.clone(),
                    masked_secrets: bundle_masked,
                    brief_sha256: brief_sha.clone(),
                    transcript_sha256: transcript_sha.clone(),
                };
                let meta_bytes = serde_json::to_vec_pretty(&meta).map_err(io::Error::other)?;
                let meta_sha = sha256_hex(&meta_bytes);
                let write_res = create_private_file_new(&bundle_dir.join(BRIEF_FILE), brief_bytes)
                    .and_then(|()| {
                        create_private_file_new(&bundle_dir.join(TRANSCRIPT_FILE), transcript_bytes)
                    })
                    .and_then(|()| {
                        create_private_file_new(&bundle_dir.join(BUNDLE_META_FILE), &meta_bytes)
                    });
                if let Err(e) = write_res {
                    let _ = fs::remove_file(bundle_dir.join(BRIEF_FILE));
                    let _ = fs::remove_file(bundle_dir.join(TRANSCRIPT_FILE));
                    let _ = fs::remove_file(bundle_dir.join(BUNDLE_META_FILE));
                    let _ = fs::remove_dir(&bundle_dir);
                    return Err(e);
                }
                return Ok((bundle_id, bundle_dir, meta_sha));
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                last_err = Some(e);
                continue;
            }
            Err(e) => return Err(e),
        }
    }
    Err(last_err
        .unwrap_or_else(|| io::Error::new(io::ErrorKind::AlreadyExists, "bundle id collision")))
}

/// Stages a two-tier handoff bundle (`Workspace -> UserTemp -> CommandFallback`).
/// `launch_cwd_is_home_fallback` decouples staging from `launch_cwd`: when `session.cwd` is
/// missing and `launch_cwd` falls back to `$HOME`, staging skips `Workspace` and uses `UserTemp`.
#[allow(clippy::too_many_arguments)]
pub fn stage_bundle(
    session: &Session,
    raw_turns: &[Turn],
    masker: &Masker,
    opts: &HandoffOptions,
    brief_turns: usize,
    launch_cwd: &Path,
    launch_cwd_is_home_fallback: bool,
    env: &Env,
    state_dir: &Path,
    protected: &[PathBuf],
    now_ms: i64,
) -> HandoffBundle {
    let footer = "\n## How to continue\n\
                  - Read this file once to recover context; do not read external agent home folders.\n\
                  - Only if you need earlier context or full text of a truncated turn, search or read `TRANSCRIPT.md` in this same folder by `Turn #N`.\n";
    let (brief, note_secrets) = build_proportional_markdown(
        "# sessiontower handoff brief v1",
        footer,
        |n| format!("[truncated; read full text in TRANSCRIPT.md under Turn #{n}]"),
        session,
        raw_turns,
        masker,
        opts,
        brief_turns,
        BRIEF_CAP,
    );
    let (transcript_text, transcript_masked) =
        render_handoff_transcript(session, raw_turns, masker);
    let total_conv = raw_turns.iter().filter(|t| t.role != Role::Tool).count();
    let bundle_masked = transcript_masked + note_secrets;

    let fallback_reason;
    let mut git_exclude_updated = false;
    let mut git_exclude_warning = None;

    if !opts.stage_bundle {
        return HandoffBundle {
            bundle_id: String::new(),
            staging: StagingMode::CommandFallback,
            root_dir: None,
            bundle_dir: None,
            brief_path: None,
            transcript_path: None,
            git_exclude_updated: false,
            git_exclude_warning: None,
            fallback_reason: Some("disabled".into()),
            masked_secrets: bundle_masked,
            created_at_ms: now_ms,
            meta_sha256: None,
            brief,
            transcript_masked,
        };
    }

    // 1. Try Workspace staging unless launch_cwd is a $HOME fallback.
    if !launch_cwd_is_home_fallback {
        let ws_root = launch_cwd.join(".sessiontower").join("handoff");
        let is_git_repo = find_first_dot_git(launch_cwd).is_some();
        let git_ok = if is_git_repo {
            let outcome = ensure_git_exclude(launch_cwd, protected);
            git_exclude_updated = outcome.updated;
            git_exclude_warning = outcome.warning.clone();
            outcome.warning.is_none()
        } else {
            true
        };
        if git_ok {
            match write_bundle_into_root(
                &ws_root,
                StagingMode::Workspace,
                session,
                opts,
                brief_turns,
                total_conv,
                &brief,
                &transcript_text,
                bundle_masked,
                now_ms,
                protected,
            ) {
                Ok((bundle_id, bundle_dir, meta_sha)) => {
                    return HandoffBundle {
                        bundle_id,
                        staging: StagingMode::Workspace,
                        root_dir: Some(ws_root),
                        brief_path: Some(bundle_dir.join(BRIEF_FILE)),
                        transcript_path: Some(bundle_dir.join(TRANSCRIPT_FILE)),
                        bundle_dir: Some(bundle_dir),
                        git_exclude_updated,
                        git_exclude_warning,
                        fallback_reason: None,
                        masked_secrets: bundle_masked,
                        created_at_ms: now_ms,
                        meta_sha256: Some(meta_sha),
                        brief,
                        transcript_masked,
                    };
                }
                Err(e) => {
                    fallback_reason = Some(format!("workspace staging failed: {e}"));
                }
            }
        } else {
            fallback_reason = git_exclude_warning.clone();
        }
    } else {
        fallback_reason = Some("session folder missing; avoiding $HOME/.sessiontower/".into());
    }

    // 2. Try UserTemp staging (with Windows state_dir/handoff-temp strict D:P fallback).
    let temp_root = candidate_temp_root(env, state_dir);
    #[cfg(windows)]
    let temp_candidates = {
        let state_temp = state_dir.join("handoff-temp");
        if temp_root != state_temp {
            vec![temp_root, state_temp]
        } else {
            vec![temp_root]
        }
    };
    #[cfg(not(windows))]
    let temp_candidates = vec![temp_root];
    let mut last_temp_err = None;
    for root in temp_candidates {
        match write_bundle_into_root(
            &root,
            StagingMode::UserTemp,
            session,
            opts,
            brief_turns,
            total_conv,
            &brief,
            &transcript_text,
            bundle_masked,
            now_ms,
            protected,
        ) {
            Ok((bundle_id, bundle_dir, meta_sha)) => {
                return HandoffBundle {
                    bundle_id,
                    staging: StagingMode::UserTemp,
                    root_dir: Some(root),
                    brief_path: Some(bundle_dir.join(BRIEF_FILE)),
                    transcript_path: Some(bundle_dir.join(TRANSCRIPT_FILE)),
                    bundle_dir: Some(bundle_dir),
                    git_exclude_updated: false,
                    git_exclude_warning,
                    fallback_reason,
                    masked_secrets: bundle_masked,
                    created_at_ms: now_ms,
                    meta_sha256: Some(meta_sha),
                    brief,
                    transcript_masked,
                };
            }
            Err(e) => last_temp_err = Some(e),
        }
    }
    let e = last_temp_err.expect("at least one temp candidate");
    HandoffBundle {
        bundle_id: String::new(),
        staging: StagingMode::CommandFallback,
        root_dir: None,
        bundle_dir: None,
        brief_path: None,
        transcript_path: None,
        git_exclude_updated: false,
        git_exclude_warning,
        fallback_reason: Some(format!(
            "{}; temp staging failed: {e}",
            fallback_reason.unwrap_or_default()
        )),
        masked_secrets: bundle_masked,
        created_at_ms: now_ms,
        meta_sha256: None,
        brief,
        transcript_masked,
    }
}

/// Converts a staged bundle into its `HandoffRegistryEntry` (None for `CommandFallback`).
pub fn bundle_registry_entry(bundle: &HandoffBundle) -> Option<HandoffRegistryEntry> {
    Some(HandoffRegistryEntry {
        bundle_dir: bundle.bundle_dir.clone()?,
        root_dir: bundle.root_dir.clone()?,
        created_at_ms: bundle.created_at_ms,
        meta_sha256: bundle.meta_sha256.clone()?,
    })
}

/// Returns the deterministic temp handoff root for this user/OS (for sweeps and `doctor`).
pub fn temp_handoff_root(env: &Env, state_dir: &Path) -> PathBuf {
    candidate_temp_root(env, state_dir)
}

/// Computes planned workspace bundle dir/paths without writing anything (`--print`).
pub fn plan_bundle_paths(
    session: &Session,
    launch_cwd: &Path,
    launch_cwd_is_home_fallback: bool,
    env: &Env,
    state_dir: &Path,
    protected: &[PathBuf],
    now_ms: i64,
) -> (
    StagingMode,
    Option<PathBuf>,
    Option<PathBuf>,
    Option<PathBuf>,
) {
    let stamp = format_utc_stamp(now_ms);
    let slug = safe_id_slug(&session.id);
    let seq = (now_ms as u64 & 0xffff) as u16;
    let bundle_id = format!("{stamp}-{}-{slug}-{seq:04x}", session.agent.as_str());
    let ws_root = launch_cwd.join(".sessiontower").join("handoff");
    #[cfg(windows)]
    let ws_acl_ok = !launch_cwd.exists() || verify_windows_private_acl(launch_cwd).is_ok();
    #[cfg(not(windows))]
    let ws_acl_ok = true;
    let use_ws = !launch_cwd_is_home_fallback
        && ws_acl_ok
        && ensure_safe_write_target(&ws_root, protected).is_ok()
        && !find_first_dot_git(launch_cwd)
            .is_some_and(|(wt, _)| has_gitignore_negation(&wt, launch_cwd));
    let (staging, root) = if use_ws {
        (StagingMode::Workspace, ws_root)
    } else {
        (StagingMode::UserTemp, candidate_temp_root(env, state_dir))
    };
    let dir = root.join(bundle_id);
    let brief = dir.join(BRIEF_FILE);
    let transcript = dir.join(TRANSCRIPT_FILE);
    (staging, Some(dir), Some(brief), Some(transcript))
}

// ---------------------------------------------------------------- US3: HandoffExport (T024) ---

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportTarget {
    Clipboard,
    File(PathBuf),
}

#[derive(Debug)]
pub enum ExportError {
    UnsafeWriteTarget(String),
    AlreadyExists(PathBuf),
    Io(io::Error),
}

impl std::fmt::Display for ExportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExportError::UnsafeWriteTarget(msg) => write!(f, "unsafe write target: {msg}"),
            ExportError::AlreadyExists(p) => write!(f, "file already exists: {}", p.display()),
            ExportError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ExportError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandoffExport {
    pub target: ExportTarget,
    pub text: String,
    pub chars: usize,
    pub omitted_older_turns: usize,
    pub masked_secrets: u32,
    pub written_path: Option<PathBuf>,
}

/// Builds a standalone secret-masked Markdown export document (`# sessiontower handoff export v1`).
/// `Clipboard` caps at `clipboard_max_chars` using the shared proportional section budget;
/// `File` renders the entire selected slice losslessly.
pub fn build_handoff_export(
    session: &Session,
    raw_turns: &[Turn],
    masker: &Masker,
    opts: &HandoffOptions,
    brief_turns: usize,
    target: ExportTarget,
    clipboard_max_chars: usize,
) -> HandoffExport {
    if matches!(target, ExportTarget::Clipboard) {
        let cap = clipboard_max_chars.clamp(4_000, 200_000);
        let (brief, _) = build_proportional_markdown(
            "# sessiontower handoff export v1",
            "",
            |_| "[truncated]".to_string(),
            session,
            raw_turns,
            masker,
            opts,
            brief_turns,
            cap,
        );
        return HandoffExport {
            target,
            chars: brief.chars,
            text: brief.text,
            omitted_older_turns: brief.omitted_older_turns,
            masked_secrets: brief.masked_secrets,
            written_path: None,
        };
    }

    // Lossless file export of the full selected slice.
    let (_, conv) = collect_conversational(raw_turns, masker);
    let total_conv = conv.len();
    let user_count = conv.iter().filter(|t| t.role == Role::User).count();
    let assistant_count = total_conv - user_count;
    let tool_count = raw_turns.iter().filter(|t| t.role == Role::Tool).count();

    let resolved_title = resolve_masked_title(session, Some(raw_turns), masker, None);
    let title_secrets = if session.title == UNTITLED {
        0
    } else {
        let mut t_count = masker.mask(&session.title).1;
        if let Some(first_user) = raw_turns.iter().find(|t| t.role == Role::User) {
            let raw_line = one_line(&first_user.text);
            if raw_line.chars().count() > 200 {
                let prefix: String = raw_line.chars().take(200).collect();
                if prefix.trim() == session.title {
                    t_count = masker.mask(&raw_line).1;
                }
            }
        }
        t_count
    };
    let (masked_folder, folder_secrets) = match session.cwd.as_deref() {
        Some(cwd) => {
            let (m, c) = mask_one_line(&cwd.to_string_lossy(), masker);
            (Some(m), c)
        }
        None => (None, 0),
    };
    let (note_section, note_secrets) = match opts.note.as_deref() {
        Some(raw) => {
            let (masked, count) = mask_and_clean(raw, masker);
            let trimmed = masked.trim();
            if trimmed.is_empty() {
                (String::new(), 0)
            } else {
                (
                    format!(
                        "\n## Steering instruction\n{}\n",
                        cut(trimmed, NOTE_MAX_CHARS)
                    ),
                    count,
                )
            }
        }
        None => (String::new(), 0),
    };

    let (req_start, req_end, slice_line) = if total_conv == 0 {
        (1, 0, "empty (0 turns)".to_string())
    } else {
        match opts.slice {
            HandoffSlice::Smart => {
                let take = brief_turns.max(1).min(total_conv);
                let s = total_conv - take + 1;
                (
                    s,
                    total_conv,
                    format!("smart (latest {brief_turns} turns; Turn #{s}..Turn #{total_conv})"),
                )
            }
            HandoffSlice::Last(n) => {
                let take = n.max(1).min(total_conv);
                let s = total_conv - take + 1;
                (
                    s,
                    total_conv,
                    format!("last {n} (Turn #{s}..Turn #{total_conv})"),
                )
            }
            HandoffSlice::FromTurn(n) => {
                if n > total_conv {
                    (
                        total_conv,
                        total_conv,
                        format!("from_turn {n} (clamped to Turn #{total_conv} of {total_conv})"),
                    )
                } else {
                    let s = n.max(1);
                    (
                        s,
                        total_conv,
                        format!("from_turn {s} (Turn #{s}..Turn #{total_conv})"),
                    )
                }
            }
            HandoffSlice::Full => (1, total_conv, format!("full (Turn #1..Turn #{total_conv})")),
        }
    };
    let omitted_older = req_start.saturating_sub(1);
    let selected = if total_conv == 0 {
        &[][..]
    } else {
        &conv[(req_start - 1)..req_end]
    };

    let first_user = conv.iter().find(|t| t.role == Role::User);
    let (goal_section, goal_secrets) = match first_user {
        Some(u) if u.num < req_start => {
            let at_str = timestamp(u.at)
                .map(|ts| format!(", {ts}"))
                .unwrap_or_default();
            let heading = format!("\n## Opening goal\nTurn #{} (user{at_str}):\n", u.num);
            let body = cut(u.text.trim_end_matches('\n'), OPENING_GOAL_MAX);
            (format!("{heading}{body}\n"), u.secret_count)
        }
        _ => (String::new(), 0),
    };

    let (footprints, omitted_fp) = collect_footprints(raw_turns, masker);
    let fp_section = if footprints.is_empty() {
        String::new()
    } else {
        let mut s = String::from("\n## Touched files and commands\n");
        for fp in &footprints {
            s.push_str(&format!("- {}\n", fp.label));
        }
        if omitted_fp > 0 {
            s.push_str(&format!("- ... and {omitted_fp} more tool entries\n"));
        }
        s
    };

    let turn_secrets: u32 = selected.iter().map(|t| t.secret_count).sum();
    let total_masked = title_secrets + folder_secrets + note_secrets + goal_secrets + turn_secrets;
    let time = |at| timestamp(at).unwrap_or_else(|| "-".into());
    let mut text = format!(
        "# sessiontower handoff export v1\n\
         agent: {} ({})\n\
         session: {}\n\
         title: {resolved_title}\n\
         folder: {}\n\
         time: {} -> {}\n\
         total turns: {total_conv} ({user_count} user, {assistant_count} assistant, {tool_count} tool calls)\n\
         slice: {slice_line}\n\
         omitted earlier turns: {omitted_older}\n\
         masked secrets: {total_masked}\n",
        session.agent,
        session.agent.display_name(),
        session.reference(),
        masked_folder.as_deref().unwrap_or("-"),
        time(session.first_at),
        time(session.last_at),
    );
    text.push_str(&note_section);
    text.push_str(&goal_section);
    text.push_str(&fp_section);
    if !selected.is_empty() {
        text.push_str("\n## Selected conversation\n");
        for (i, t) in selected.iter().enumerate() {
            if i > 0 {
                text.push('\n');
            }
            text.push_str(&format_turn_block(t));
        }
    }
    let chars = text.chars().count();
    HandoffExport {
        target,
        text,
        chars,
        omitted_older_turns: omitted_older,
        masked_secrets: total_masked,
        written_path: None,
    }
}

/// Writes `text` to `path` via an owner-only sibling temp file and non-overwriting publish.
/// Refuses `.git/`, `Config::protected_paths()`, symlinks/reparse points, and existing files.
pub fn write_export_file(
    path: &Path,
    text: &str,
    protected: &[PathBuf],
) -> Result<(), ExportError> {
    ensure_safe_write_target(path, protected)
        .map_err(|e| ExportError::UnsafeWriteTarget(e.to_string()))?;
    if path.exists() {
        return Err(ExportError::AlreadyExists(path.to_path_buf()));
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    ensure_safe_write_target(parent, protected)
        .map_err(|e| ExportError::UnsafeWriteTarget(e.to_string()))?;
    fs::create_dir_all(parent).map_err(ExportError::Io)?;

    let pid = std::process::id();
    let mut tmp_path = None;
    for seq in 0..32u32 {
        let candidate = parent.join(format!(".sessiontower-export-{pid}-{seq}.tmp"));
        match create_private_file_new(&candidate, text.as_bytes()) {
            Ok(()) => {
                tmp_path = Some(candidate);
                break;
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(ExportError::Io(e)),
        }
    }
    let Some(tmp) = tmp_path else {
        return Err(ExportError::Io(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not create unique temporary export file",
        )));
    };

    let res = publish_no_overwrite(&tmp, path);
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    res
}

#[cfg(windows)]
fn publish_no_overwrite(tmp: &Path, dest: &Path) -> Result<(), ExportError> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS};
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
    let src_w: Vec<u16> = tmp
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let dst_w: Vec<u16> = dest
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // dwFlags = 0 intentionally omits MOVEFILE_REPLACE_EXISTING for strict non-clobbering.
    if unsafe { MoveFileExW(src_w.as_ptr(), dst_w.as_ptr(), 0) } == 0 {
        let err = io::Error::last_os_error();
        if matches!(
            err.raw_os_error().map(|c| c as u32),
            Some(ERROR_ALREADY_EXISTS | ERROR_FILE_EXISTS)
        ) {
            return Err(ExportError::AlreadyExists(dest.to_path_buf()));
        }
        return Err(ExportError::Io(err));
    }
    Ok(())
}

#[cfg(unix)]
fn publish_no_overwrite(tmp: &Path, dest: &Path) -> Result<(), ExportError> {
    match fs::hard_link(tmp, dest) {
        Ok(()) => {
            let _ = fs::remove_file(tmp);
            Ok(())
        }
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            Err(ExportError::AlreadyExists(dest.to_path_buf()))
        }
        Err(e)
            if matches!(
                e.raw_os_error(),
                Some(libc::EXDEV | libc::EOPNOTSUPP | libc::EPERM)
            ) =>
        {
            let bytes = fs::read(tmp).map_err(ExportError::Io)?;
            create_private_file_new(dest, &bytes).map_err(|err| {
                if err.kind() == io::ErrorKind::AlreadyExists {
                    ExportError::AlreadyExists(dest.to_path_buf())
                } else {
                    ExportError::Io(err)
                }
            })?;
            let _ = fs::remove_file(tmp);
            Ok(())
        }
        Err(e) => Err(ExportError::Io(e)),
    }
}

/// Returns `target_cwd` if safe and an existing directory, otherwise falls back to `home`.
pub fn default_export_dir(target_cwd: &Path, home: &Path, protected: &[PathBuf]) -> PathBuf {
    if target_cwd.is_dir() && ensure_safe_write_target(target_cwd, protected).is_ok() {
        target_cwd.to_path_buf()
    } else {
        home.to_path_buf()
    }
}

/// Writes to a non-overwriting `sessiontower-handoff-<agent>-<safe_id_slug>[-N].md` in `dir`,
/// falling back to `home` if `dir` is read-only or refused.
pub fn write_export_auto(
    dir: &Path,
    home: &Path,
    session: &Session,
    text: &str,
    protected: &[PathBuf],
) -> Result<PathBuf, ExportError> {
    let base = format!(
        "sessiontower-handoff-{}-{}",
        session.agent.as_str(),
        safe_id_slug(&session.id)
    );
    let primary = default_export_dir(dir, home, protected);
    let dirs = if primary == home {
        vec![primary]
    } else {
        vec![primary, home.to_path_buf()]
    };
    let mut last_err = None;
    for target_dir in dirs {
        for n in 1..=999u32 {
            let name = if n == 1 {
                format!("{base}.md")
            } else {
                format!("{base}-{n}.md")
            };
            let dest = target_dir.join(name);
            match write_export_file(&dest, text, protected) {
                Ok(()) => return Ok(dest),
                Err(ExportError::AlreadyExists(_)) => continue,
                Err(e) => {
                    last_err = Some(e);
                    break;
                }
            }
        }
    }
    Err(last_err.unwrap_or_else(|| {
        ExportError::Io(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not allocate unique export filename",
        ))
    }))
}

#[cfg(all(test, windows))]
mod windows_acl_tests {
    use super::{SidLookup, domain_prefix_of_sid, is_allowed_windows_sid};

    #[test]
    fn windows_sid_policy_allows_sandbox_and_rejects_shared_principals() {
        let my_dom = domain_prefix_of_sid("S-1-5-21-4058026791-3980514454-305813317-1001");
        assert_eq!(my_dom, Some("S-1-5-21-4058026791-3980514454-305813317"));

        // Allowed principals
        assert!(is_allowed_windows_sid(
            true,
            "S-1-5-21-4058026791-3980514454-305813317-1001",
            my_dom,
            SidLookup::Name("cnckd".into())
        ));
        for wk in ["S-1-5-18", "S-1-5-32-544", "S-1-3-0", "S-1-15-2-1"] {
            assert!(is_allowed_windows_sid(false, wk, my_dom, SidLookup::Other));
        }
        assert!(is_allowed_windows_sid(
            false,
            "S-1-5-21-4058026791-3980514454-305813317-1003",
            my_dom,
            SidLookup::Name("CodexSandboxUsers".into())
        ));
        assert!(is_allowed_windows_sid(
            false,
            "S-1-5-21-1738072628-2425131502-3554860424-3962456714",
            my_dom,
            SidLookup::Unmapped
        ));

        // Disallowed shared / local / domain principals
        for bad in [
            ("S-1-1-0", SidLookup::Name("Everyone".into())),
            ("S-1-5-11", SidLookup::Name("Authenticated Users".into())),
            ("S-1-5-32-545", SidLookup::Name("Users".into())),
            ("S-1-5-32-546", SidLookup::Name("Guests".into())),
            ("S-1-5-7", SidLookup::Name("ANONYMOUS LOGON".into())),
            // Deleted local account sharing the machine domain prefix MUST be rejected.
            (
                "S-1-5-21-4058026791-3980514454-305813317-1099",
                SidLookup::Unmapped,
            ),
            // Mapped other local/domain user MUST be rejected.
            (
                "S-1-5-21-999999999-888888888-777777777-1002",
                SidLookup::Name("otheruser".into()),
            ),
        ] {
            assert!(
                !is_allowed_windows_sid(false, bad.0, my_dom, bad.1),
                "expected {} to be rejected",
                bad.0
            );
        }
    }
}
