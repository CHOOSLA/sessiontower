//! `skill install` (contracts/cli.md, contracts/skill.md, research R9). Writes the companion
//! skill only into an absent folder, or upgrades a folder whose marker lists every file with
//! its unchanged hash; anything else is left alone and reported with exit 6.

use super::Context;
use serde::{Deserialize, Serialize};
use sessiontower_core::{
    model::{AgentId, AgentSpec},
    text::terminal_line,
};
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::{Component, Path, PathBuf},
    process::ExitCode,
};

/// Follows the JSON schema MAJOR of the commands the skill calls (contracts/skill.md).
pub const SCHEMA_VERSION: u32 = 1;
const FOLDER: &str = "sessiontower";
const MARKER: &str = ".sessiontower-skill";
/// The files of `crates/sessiontower/skills/sessiontower/`, by their path inside the installed
/// folder.
const FILES: &[(&str, &str)] = &[(
    "SKILL.md",
    include_str!("../../skills/sessiontower/SKILL.md"),
)];

/// data-model.md `SkillMarker`.
#[derive(Serialize, Deserialize, Debug)]
struct Marker {
    schema_version: u32,
    /// The sessiontower version that wrote the folder.
    #[serde(default)]
    version: String,
    files: Vec<MarkerFile>,
}

#[derive(Serialize, Deserialize, Debug)]
struct MarkerFile {
    path: String,
    sha256: String,
}

/// What `install` would do with one agent's folder.
#[derive(Debug, PartialEq)]
pub enum State {
    Absent,
    /// Written by this tool, unchanged, and the same as this binary's files.
    Current,
    /// Written by this tool and unchanged, by an older sessiontower.
    Outdated,
    /// Written by a newer sessiontower (another machine syncing the same folder): left alone.
    Newer,
    /// No readable marker, a marker naming a path outside the folder, or a linked folder: the
    /// user's own folder, or another tool's.
    Foreign,
    /// This file was changed, removed or replaced by a link since this tool wrote it, or it is
    /// a file this version would add that the user already has.
    Edited(String),
}

/// The installed folder of `agent`.
pub fn folder(agent: &AgentSpec) -> PathBuf {
    agent.skill_dir.join(FOLDER)
}

fn bundled(path: &str) -> Option<String> {
    FILES
        .iter()
        .find(|(p, _)| *p == path)
        .map(|(_, text)| hash(text.as_bytes()))
}

/// A regular file's hash; None for a missing file or a link.
fn file_hash(path: &Path) -> Option<String> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.file_type().is_file() {
        return None;
    }
    fs::read(path).ok().map(|b| hash(&b))
}

fn read_marker(folder: &Path) -> Option<Marker> {
    fs::read(folder.join(MARKER))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
}

pub fn state(folder: &Path) -> State {
    let Ok(meta) = fs::symlink_metadata(folder) else {
        return State::Absent;
    };
    if !meta.is_dir() {
        return State::Foreign;
    }
    let Some(marker) = read_marker(folder) else {
        return State::Foreign;
    };
    for file in &marker.files {
        let Some(path) = inside(folder, &file.path) else {
            return State::Foreign;
        };
        let now = file_hash(&path);
        // Also unchanged: this binary's own content, left by an upgrade that stopped before it
        // rewrote the marker.
        let unchanged =
            now.as_ref() == Some(&file.sha256) || (now.is_some() && now == bundled(&file.path));
        if !unchanged {
            return State::Edited(file.path.clone());
        }
    }
    // A file this version adds must not already be there under the user's hand.
    for (path, _) in FILES {
        if !marker.files.iter().any(|f| f.path == *path)
            && fs::symlink_metadata(folder.join(path)).is_ok()
        {
            return State::Edited((*path).to_string());
        }
    }
    let ours = (SCHEMA_VERSION, version(env!("CARGO_PKG_VERSION")));
    let theirs = (marker.schema_version, version(&marker.version));
    if theirs > ours {
        return State::Newer;
    }
    let same = theirs == ours
        && marker.files.len() == FILES.len()
        && marker
            .files
            .iter()
            .all(|f| bundled(&f.path).as_ref() == Some(&f.sha256));
    if same {
        State::Current
    } else {
        State::Outdated
    }
}

/// `MAJOR.MINOR.PATCH` as numbers; a missing or unreadable part counts as 0.
fn version(text: &str) -> (u64, u64, u64) {
    let mut parts = text
        .split(['.', '-', '+'])
        .map(|p| p.parse::<u64>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

/// A marker path as a file of `folder`; None for anything that would leave it.
fn inside(folder: &Path, relative: &str) -> Option<PathBuf> {
    let path = Path::new(relative);
    let normal =
        !relative.is_empty() && path.components().all(|c| matches!(c, Component::Normal(_)));
    normal.then(|| folder.join(path))
}

fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn marker_bytes() -> io::Result<Vec<u8>> {
    let marker = Marker {
        schema_version: SCHEMA_VERSION,
        version: env!("CARGO_PKG_VERSION").to_string(),
        files: FILES
            .iter()
            .map(|(path, text)| MarkerFile {
                path: (*path).to_string(),
                sha256: hash(text.as_bytes()),
            })
            .collect(),
    };
    serde_json::to_vec_pretty(&marker).map_err(io::Error::other)
}

/// A fresh install: everything is written into a staging folder beside the target, which is
/// then renamed into place, so an interrupted install never leaves a half-written folder that
/// later runs would refuse.
fn create(folder: &Path) -> io::Result<()> {
    let parent = folder.parent().unwrap_or(folder);
    fs::create_dir_all(parent)?;
    let staging = parent.join(format!(".{FOLDER}-install-{}", std::process::id()));
    fs::create_dir(&staging)?;
    let result = (|| {
        for (path, text) in FILES {
            let target = staging.join(path);
            if let Some(dir) = target.parent() {
                fs::create_dir_all(dir)?;
            }
            fs::write(target, text)?;
        }
        fs::write(staging.join(MARKER), marker_bytes()?)?;
        // The folder may have appeared since `state` looked; never rename over it.
        if fs::symlink_metadata(folder).is_ok() {
            return Err(io::Error::from(io::ErrorKind::AlreadyExists));
        }
        fs::rename(&staging, folder)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result
}

/// An upgrade of a folder `state` found unchanged. Each file is replaced only if it still holds
/// what the marker recorded (or this binary's content), checked again just before; then the
/// marker. Files the old marker listed that this version no longer has are removed under the
/// same check.
fn upgrade(folder: &Path) -> io::Result<()> {
    let old = read_marker(folder).map(|m| m.files).unwrap_or_default();
    let recorded = |path: &str| {
        old.iter()
            .find(|f| f.path == path)
            .map(|f| f.sha256.clone())
    };
    for (path, text) in FILES {
        let target = folder.join(path);
        let ours = match file_hash(&target) {
            Some(now) => Some(&now) == recorded(path).as_ref() || Some(now) == bundled(path),
            None => fs::symlink_metadata(&target).is_err() && recorded(path).is_none(),
        };
        if !ours {
            return Err(io::Error::other(format!(
                "{path} changed during the upgrade"
            )));
        }
        replace(&target, text.as_bytes())?;
    }
    for file in &old {
        if bundled(&file.path).is_none()
            && let Some(target) = inside(folder, &file.path)
            && file_hash(&target).as_ref() == Some(&file.sha256)
        {
            let _ = fs::remove_file(target);
        }
    }
    replace(&folder.join(MARKER), &marker_bytes()?)
}

/// Writes a new temporary file beside the target and renames it over the target, so a reader
/// never sees half a file and no other file is truncated.
fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let name = path
        .file_name()
        .map_or_else(Default::default, |n| n.to_string_lossy());
    let tmp = dir.join(format!(".{name}.sessiontower-{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    let result = written.and_then(|()| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

pub fn install(ctx: &Context, only: &[AgentId], dry_run: bool) -> ExitCode {
    let agents = ctx.config.agents(&ctx.env);
    let mut failed = false;
    // Asked for by name but turned off in the config: say so instead of skipping it.
    for id in only {
        if !agents.iter().any(|a| a.id == *id) {
            failed = true;
            eprintln!(
                "{}",
                ctx.lang.t_args(
                    "skill-disabled",
                    &[
                        ("agent", id.display_name().into()),
                        ("id", id.as_str().into())
                    ]
                )
            );
        }
    }
    let chosen: Vec<&AgentSpec> = agents
        .iter()
        .filter(|a| {
            if only.is_empty() {
                // Agents in use here: installed, or with a home folder already.
                a.installed || a.home.is_dir()
            } else {
                only.contains(&a.id)
            }
        })
        .collect();
    if chosen.is_empty() {
        if only.is_empty() {
            eprintln!("{}", ctx.lang.t("skill-none"));
        }
        return ExitCode::from(1);
    }
    if dry_run {
        println!("{}", ctx.lang.t("skill-dry-run"));
    }
    let mut refused = false;
    for agent in chosen {
        let folder = folder(agent);
        let shown = terminal_line(&folder.to_string_lossy()).into_owned();
        let name = agent.id.display_name();
        let state = state(&folder);
        let (key, file) = match &state {
            State::Absent if dry_run => ("skill-would-write", None),
            State::Outdated if dry_run => ("skill-would-upgrade", None),
            State::Absent => ("skill-written", None),
            State::Outdated => ("skill-upgraded", None),
            State::Current => ("skill-current", None),
            State::Newer => ("skill-newer", None),
            State::Foreign => ("skill-foreign", None),
            State::Edited(file) => ("skill-edited", Some(file.clone())),
        };
        if matches!(state, State::Foreign | State::Edited(_)) {
            refused = true;
        }
        let result = match state {
            _ if dry_run => Ok(()),
            State::Absent => create(&folder),
            State::Outdated => upgrade(&folder),
            _ => Ok(()),
        };
        if let Err(e) = result {
            failed = true;
            eprintln!(
                "{}",
                ctx.lang.t_args(
                    "skill-io",
                    &[
                        ("agent", name.into()),
                        ("folder", shown.as_str().into()),
                        ("detail", ctx.lang.error(&e).into()),
                    ]
                )
            );
            continue;
        }
        let mut args = vec![("agent", name.into()), ("folder", shown.as_str().into())];
        if let Some(file) = &file {
            args.push(("file", terminal_line(file).into_owned().into()));
        }
        println!("{}", ctx.lang.t_args(key, &args));
    }
    if refused {
        ExitCode::from(6)
    } else if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set_marker(folder: &Path, f: impl FnOnce(&mut Marker)) {
        let mut marker = read_marker(folder).unwrap();
        f(&mut marker);
        fs::write(
            folder.join(MARKER),
            serde_json::to_vec_pretty(&marker).unwrap(),
        )
        .unwrap();
    }

    fn older(folder: &Path) {
        set_marker(folder, |m| {
            m.version = "0.0.9".into();
            m.files[0].sha256 = hash(b"old skill");
        });
    }

    #[test]
    fn marker_paths_cannot_leave_the_folder() {
        let dir = Path::new("skills/sessiontower");
        assert!(inside(dir, "SKILL.md").is_some());
        assert!(inside(dir, "docs/a.md").is_some());
        for bad in ["../x", "/etc/passwd", "a/../../x", "./x", ""] {
            assert!(inside(dir, bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn states_follow_the_marker_and_the_versions() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("skills").join(FOLDER);
        assert_eq!(state(&folder), State::Absent);
        create(&folder).unwrap();
        assert_eq!(state(&folder), State::Current);
        assert!(
            fs::read_dir(folder.parent().unwrap())
                .unwrap()
                .all(|e| e.unwrap().file_name() == FOLDER),
            "no staging folder left"
        );

        // Older: an earlier version wrote different content, unchanged since.
        fs::write(folder.join("SKILL.md"), "old skill").unwrap();
        older(&folder);
        assert_eq!(state(&folder), State::Outdated);
        upgrade(&folder).unwrap();
        assert_eq!(state(&folder), State::Current);

        // Newer: another machine's sessiontower wrote it; left alone, never downgraded.
        set_marker(&folder, |m| m.version = "99.0.0".into());
        assert_eq!(state(&folder), State::Newer);
        set_marker(&folder, |m| {
            m.version = env!("CARGO_PKG_VERSION").into();
            m.schema_version = SCHEMA_VERSION + 1;
        });
        assert_eq!(state(&folder), State::Newer);
        set_marker(&folder, |m| m.schema_version = SCHEMA_VERSION);

        // An upgrade that stopped after the file but before the marker: still ours.
        older(&folder);
        assert_eq!(state(&folder), State::Outdated);

        // Edited, removed, or a marker pointing outside the folder.
        fs::write(folder.join("SKILL.md"), "mine").unwrap();
        assert_eq!(state(&folder), State::Edited("SKILL.md".into()));
        fs::remove_file(folder.join("SKILL.md")).unwrap();
        assert_eq!(state(&folder), State::Edited("SKILL.md".into()));
        set_marker(&folder, |m| m.files[0].path = "../SKILL.md".into());
        assert_eq!(state(&folder), State::Foreign);
        fs::remove_file(folder.join(MARKER)).unwrap();
        assert_eq!(state(&folder), State::Foreign);
    }

    #[test]
    fn a_file_this_version_adds_is_not_taken_from_the_user() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join(FOLDER);
        create(&folder).unwrap();
        // As if an older version had written no SKILL.md and the user had made one since.
        set_marker(&folder, |m| {
            m.version = "0.0.9".into();
            m.files.clear();
        });
        assert_eq!(state(&folder), State::Edited("SKILL.md".into()));
    }

    #[cfg(unix)]
    #[test]
    fn links_are_the_users() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join(FOLDER);
        create(&folder).unwrap();
        let dotfiles = tmp.path().join("dotfiles.md");
        fs::copy(folder.join("SKILL.md"), &dotfiles).unwrap();
        fs::remove_file(folder.join("SKILL.md")).unwrap();
        std::os::unix::fs::symlink(&dotfiles, folder.join("SKILL.md")).unwrap();
        assert_eq!(state(&folder), State::Edited("SKILL.md".into()));
        let linked = tmp.path().join("linked");
        std::os::unix::fs::symlink(&folder, &linked).unwrap();
        assert_eq!(state(&linked), State::Foreign);
    }

    #[test]
    fn replace_never_truncates_a_file_with_the_temporary_name() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("SKILL.md");
        let taken = tmp
            .path()
            .join(format!(".SKILL.md.sessiontower-{}.tmp", std::process::id()));
        fs::write(&taken, "user file").unwrap();
        assert!(replace(&target, b"x").is_err());
        assert_eq!(fs::read_to_string(&taken).unwrap(), "user file");
        assert!(!target.exists());
    }
}
