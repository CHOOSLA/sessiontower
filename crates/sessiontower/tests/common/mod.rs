// Each test binary uses only part of these helpers.
#![allow(dead_code)]

use assert_cmd::Command;
use std::{
    fs,
    path::{Path, PathBuf},
};

pub struct TestHome {
    pub temp: tempfile::TempDir,
}

impl TestHome {
    pub fn new() -> Self {
        let home = Self {
            temp: tempfile::tempdir().unwrap(),
        };
        home.config("");
        home
    }

    pub fn command(&self) -> Command {
        self.command_for(assert_cmd::cargo::cargo_bin!())
    }

    /// The test environment around another copy of the binary.
    pub fn command_for(&self, program: &Path) -> Command {
        let path = self.temp.path();
        let mut cmd = std::process::Command::new(program);
        cmd.current_dir(path)
            .env("HOME", path)
            .env("USERPROFILE", path)
            .env("APPDATA", path.join("roaming"))
            .env("LOCALAPPDATA", path.join("local"))
            .env("XDG_CACHE_HOME", path.join("cache"))
            .env("XDG_STATE_HOME", path.join("state"))
            .env("SESSIONTOWER_CONFIG", path.join("config.toml"))
            .env("CLAUDE_CONFIG_DIR", path.join("claude"))
            .env("CODEX_HOME", path.join("codex"))
            // Local times in the brief, as UTC on every machine.
            .env("TZ", "UTC0")
            .env("PATH", path);
        Command::from_std(cmd)
    }

    /// Writes `config.toml` around `contents`: no login shell, Antigravity off unless set, and
    /// English unless set, so results do not depend on the machine's language.
    pub fn config(&self, contents: &str) {
        let mut contents = if contents.contains("[ui]") {
            if contents.contains("language") {
                contents.to_string()
            } else {
                contents.replacen("[ui]\n", "[ui]\nlanguage = \"en\"\n", 1)
            }
        } else {
            format!("[ui]\nlanguage = \"en\"\n{contents}")
        };
        contents = format!("[launch]\nuse_shell = false\n{contents}");
        if !contents.contains("[agents.agy]") {
            contents.push_str("\n[agents.agy]\nenabled = false\n");
        }
        fs::write(self.temp.path().join("config.toml"), contents).unwrap();
    }
}

/// Writes a file that a test then runs. On Unix a `sh` child writes it, so this process never
/// holds it open: a child forked by another test thread meanwhile would inherit the open file,
/// and running it would fail with "Text file busy".
pub fn write_executable(path: &Path, contents: &str) {
    #[cfg(unix)]
    {
        use std::io::Write;
        let mut child = std::process::Command::new("sh")
            .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
            .arg(path)
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(contents.as_bytes())
            .unwrap();
        assert!(
            child.wait().unwrap().success(),
            "writing {}",
            path.display()
        );
    }
    #[cfg(not(unix))]
    fs::write(path, contents).unwrap();
}

/// Copies a binary that a test then runs; see [`write_executable`].
pub fn copy_executable(from: &Path, to: &Path) {
    #[cfg(unix)]
    assert!(
        std::process::Command::new("cp")
            .arg(from)
            .arg(to)
            .status()
            .unwrap()
            .success(),
        "copying {}",
        from.display()
    );
    #[cfg(not(unix))]
    fs::copy(from, to).unwrap();
}

pub fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}
