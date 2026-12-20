//! Records kept in the state dir (data-model `TerminalTheme`, `LaunchStats`). They are not
//! agent data and hold no transcript text (Constitution V).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Writes `bytes` to `path` through a temporary file and a rename, so readers never see a
/// half-written file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(bytes)?;
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(())
}

// ------------------------------------------------------------------ LaunchStats ---

/// data-model `LaunchStats`: timings of the last TUI launch, overwritten at each exit.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LaunchStats {
    pub first_frame_ms: Option<f64>,
    pub refresh_ms: Option<f64>,
    pub preview_cached_max_ms: Option<f64>,
    pub preview_first_max_ms: Option<f64>,
    pub preview_first_bytes: Option<u64>,
    pub animation_frame_max_ms: Option<f64>,
    pub rss_idle_mb: Option<f64>,
    /// Unix milliseconds.
    pub at: i64,
}

impl LaunchStats {
    pub fn path(state_dir: &Path) -> PathBuf {
        state_dir.join("last-launch.json")
    }

    pub fn read(state_dir: &Path) -> Option<LaunchStats> {
        let text = std::fs::read_to_string(Self::path(state_dir)).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub fn write(&self, state_dir: &Path) -> io::Result<()> {
        let json = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        write_atomic(&Self::path(state_dir), &json)
    }
}

// ------------------------------------------------------------------ TerminalTheme ---

/// What is known about a terminal's background.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Background {
    Light,
    Dark,
    #[serde(untagged)]
    Rgb([u8; 3]),
}

/// The terminal a theme record belongs to: `(TERM_PROGRAM, TERM, COLORFGBG)`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TerminalKey {
    pub term_program: String,
    pub term: String,
    pub colorfgbg: String,
}

impl TerminalKey {
    pub fn from_env(env: &crate::config::Env) -> TerminalKey {
        let get = |k: &str| env.var(k).unwrap_or("").to_string();
        TerminalKey {
            term_program: get("TERM_PROGRAM"),
            term: get("TERM"),
            colorfgbg: get("COLORFGBG"),
        }
    }

    fn as_string(&self) -> String {
        format!("{}|{}|{}", self.term_program, self.term, self.colorfgbg)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeRecord {
    pub background: Background,
    /// Unix milliseconds.
    pub detected_at: i64,
}

/// data-model `TerminalTheme`: remembered backgrounds per terminal.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalTheme {
    #[serde(default)]
    terminals: BTreeMap<String, ThemeRecord>,
}

impl TerminalTheme {
    pub fn path(state_dir: &Path) -> PathBuf {
        state_dir.join("terminal-theme.toml")
    }

    /// A missing or unreadable file is an empty record set (the first frame then uses no
    /// palette colours).
    pub fn read(state_dir: &Path) -> TerminalTheme {
        std::fs::read_to_string(Self::path(state_dir))
            .ok()
            .and_then(|t| toml::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn get(&self, key: &TerminalKey) -> Option<ThemeRecord> {
        self.terminals.get(&key.as_string()).copied()
    }

    /// Records the background; returns true when it differs from what was stored.
    pub fn set(&mut self, key: &TerminalKey, background: Background, now: i64) -> bool {
        let changed = self.get(key).map(|r| r.background) != Some(background);
        self.terminals.insert(
            key.as_string(),
            ThemeRecord {
                background,
                detected_at: now,
            },
        );
        changed
    }

    pub fn remove(&mut self, key: &TerminalKey) -> bool {
        self.terminals.remove(&key.as_string()).is_some()
    }

    pub fn write(&self, state_dir: &Path) -> io::Result<()> {
        let text = toml::to_string(self).map_err(io::Error::other)?;
        write_atomic(&Self::path(state_dir), text.as_bytes())
    }
}

/// Current time in Unix milliseconds.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(p: &str) -> TerminalKey {
        TerminalKey {
            term_program: p.into(),
            term: "xterm-256color".into(),
            colorfgbg: String::new(),
        }
    }

    #[test]
    fn launch_stats_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        assert!(LaunchStats::read(dir.path()).is_none());
        let s = LaunchStats {
            first_frame_ms: Some(12.5),
            rss_idle_mb: Some(9.0),
            at: 1,
            ..Default::default()
        };
        s.write(dir.path()).unwrap();
        assert_eq!(LaunchStats::read(dir.path()), Some(s));
    }

    #[test]
    fn theme_records_are_kept_per_terminal() {
        let dir = tempfile::tempdir().unwrap();
        let mut t = TerminalTheme::read(dir.path());
        assert!(t.set(&key("WezTerm"), Background::Rgb([30, 30, 30]), 5));
        assert!(t.set(&key("vscode"), Background::Light, 6));
        assert!(!t.set(&key("vscode"), Background::Light, 7));
        t.write(dir.path()).unwrap();

        let mut back = TerminalTheme::read(dir.path());
        assert_eq!(
            back.get(&key("WezTerm")).unwrap().background,
            Background::Rgb([30, 30, 30])
        );
        assert_eq!(back.get(&key("vscode")).unwrap().detected_at, 7);
        assert!(back.remove(&key("WezTerm")));
        assert!(back.get(&key("WezTerm")).is_none());
    }

    #[test]
    fn unreadable_theme_file_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(TerminalTheme::path(dir.path()), "not = [toml").unwrap();
        assert_eq!(TerminalTheme::read(dir.path()), TerminalTheme::default());
    }
}
