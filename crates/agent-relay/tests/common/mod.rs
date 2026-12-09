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
        let path = self.temp.path();
        let mut cmd = assert_cmd::cargo::cargo_bin_cmd!();
        cmd.current_dir(path)
            .env("HOME", path)
            .env("USERPROFILE", path)
            .env("APPDATA", path.join("roaming"))
            .env("LOCALAPPDATA", path.join("local"))
            .env("XDG_CACHE_HOME", path.join("cache"))
            .env("XDG_STATE_HOME", path.join("state"))
            .env("AGENT_RELAY_CONFIG", path.join("config.toml"))
            .env("CLAUDE_CONFIG_DIR", path.join("claude"))
            .env("CODEX_HOME", path.join("codex"))
            .env("PATH", path);
        cmd
    }

    pub fn config(&self, contents: &str) {
        let mut contents = format!("[launch]\nuse_shell = false\n{contents}");
        if !contents.contains("[agents.agy]") {
            contents.push_str("\n[agents.agy]\nenabled = false\n");
        }
        fs::write(self.temp.path().join("config.toml"), contents).unwrap();
    }
}

pub fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}
