//! `integrate <target>` (contracts/integrations.md): prints the snippet for one terminal or
//! shell. Snippets for terminals started from the desktop get this binary's absolute path,
//! quoted for their format, because those terminals may not see the shell's PATH.

use crate::IntegrateTarget;
use relay_core::{config::Os, relay::quote};
use std::{
    path::{Path, PathBuf},
    process::ExitCode,
};

const PLACEHOLDER: &str = "{{AGENT_RELAY}}";

/// The snippet as shipped in `integrations/`.
pub fn template(target: IntegrateTarget) -> &'static str {
    match target {
        IntegrateTarget::Wezterm => include_str!("../../../../integrations/wezterm.lua"),
        IntegrateTarget::Tmux => include_str!("../../../../integrations/tmux.conf"),
        IntegrateTarget::Zellij => include_str!("../../../../integrations/zellij.kdl"),
        IntegrateTarget::Kitty => include_str!("../../../../integrations/kitty.conf"),
        IntegrateTarget::Wt => include_str!("../../../../integrations/wt.json"),
        IntegrateTarget::Zsh => include_str!("../../../../integrations/zsh.zsh"),
        IntegrateTarget::Bash => include_str!("../../../../integrations/bash.sh"),
        IntegrateTarget::Fish => include_str!("../../../../integrations/fish.fish"),
        IntegrateTarget::Pwsh => include_str!("../../../../integrations/pwsh.ps1"),
    }
}

/// The snippet with `exe` filled in where the target needs a full path.
pub fn snippet(target: IntegrateTarget, exe: &Path) -> String {
    let template = template(target);
    if !template.contains(PLACEHOLDER) {
        return template.to_string();
    }
    let path = std::path::absolute(exe).unwrap_or_else(|_| exe.to_path_buf());
    let path = if cfg!(windows) {
        path.to_string_lossy().replace('\\', "/")
    } else {
        path.to_string_lossy().into_owned()
    };
    let filled = match target {
        IntegrateTarget::Wezterm => lua_string(&path),
        // kitty splits `launch` arguments like a POSIX shell.
        IntegrateTarget::Kitty => quote(&path, Os::Linux),
        IntegrateTarget::Wt => {
            // Windows Terminal reads `commandline` like a command line: quote a path with spaces.
            let line = if path.contains(' ') {
                format!("\"{path}\"")
            } else {
                path
            };
            serde_json::to_string(&line).expect("a string serialises")
        }
        _ => path,
    };
    template.replace(PLACEHOLDER, &filled)
}

fn lua_string(value: &str) -> String {
    let mut out = String::from("'");
    for c in value.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('\'');
    out
}

pub fn run(target: IntegrateTarget) -> ExitCode {
    let exe = std::env::current_exe().unwrap_or_else(|_| "agent-relay".into());
    let exe = stable_path(
        &exe,
        relay_core::config::Env::from_process().which("agent-relay"),
    );
    print!("{}", snippet(target, &exe));
    ExitCode::SUCCESS
}

/// The `agent-relay` found on PATH when it is this same binary. On Linux `current_exe` resolves
/// symlinks, so a package manager's link (Homebrew's `bin/agent-relay`) would otherwise become
/// a versioned folder that an upgrade removes.
fn stable_path(exe: &Path, on_path: Option<PathBuf>) -> PathBuf {
    let same = |p: &Path| {
        let (Ok(a), Ok(b)) = (std::fs::canonicalize(p), std::fs::canonicalize(exe)) else {
            return false;
        };
        a == b
    };
    match on_path {
        Some(p) if p.is_absolute() && same(&p) => p,
        _ => exe.to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_entry_is_kept_when_it_is_the_same_binary() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real");
        std::fs::write(&real, b"x").unwrap();
        let other = dir.path().join("other");
        std::fs::write(&other, b"y").unwrap();
        // The same file under another spelling (a link on Unix) stays as PATH spells it.
        let spelled = dir.path().join(".").join("real");
        assert_eq!(stable_path(&real, Some(spelled.clone())), spelled);
        assert_eq!(stable_path(&real, Some(other)), real);
        assert_eq!(stable_path(&real, None), real);
        #[cfg(unix)]
        {
            let link = dir.path().join("link");
            std::os::unix::fs::symlink(&real, &link).unwrap();
            assert_eq!(stable_path(&real, Some(link.clone())), link);
        }
    }
}
