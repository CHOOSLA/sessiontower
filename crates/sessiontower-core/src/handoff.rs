//! Two-tier sandbox-safe handoff bundles, local Git exclusion, locked cleanup registry, and
//! standalone Markdown export (specs/002-relay-handoff). Zero terminal code lives here.
//! Kept outside `parser` and `brief` fingerprint closures in `build.rs`.

use crate::state;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

pub const BRIEF_FILE: &str = "BRIEF.md";
pub const TRANSCRIPT_FILE: &str = "TRANSCRIPT.md";
pub const BUNDLE_META_FILE: &str = "bundle.json";
pub const REGISTRY_FILE: &str = "handoff-registry.json";
pub const REGISTRY_LOCK_FILE: &str = "handoff-registry.lock";
pub const GRACE_MS: i64 = 60_000;
pub const META_MAX_BYTES: u64 = 64 * 1024;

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
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    false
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
        let prot_resolved = fs::canonicalize(root)
            .map(|p| strip_verbatim(&p))
            .unwrap_or_else(|_| normalize_lexical(root));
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
        state::write_atomic(&path, &json)?;
        Ok((recovered, 1, true))
    }

    /// Opens and acquires an exclusive advisory lock on `state_dir/handoff-registry.lock`.
    pub fn lock(state_dir: &Path, protected: &[PathBuf]) -> io::Result<File> {
        let lock_path = Self::lock_path(state_dir);
        ensure_safe_write_target(&lock_path, protected)?;
        fs::create_dir_all(state_dir)?;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&lock_path)?;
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
        state::write_atomic(&reg_path, &json)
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
            state::write_atomic(&reg_path, &json)?;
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
