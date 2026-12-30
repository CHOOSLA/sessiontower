//! `cargo xtask preflight [--install]`: local mirror of CI gates including cross-OS Clippy
//! (`#[cfg(unix)]`, `#[cfg(target_os = "macos")]`, `#[cfg(windows)]`) using built-in `cc`/`ar`
//! stubs so C dependencies like `libsqlite3-sys` pass metadata checks without a cross-linker.

use regex::Regex;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn cross_targets() -> &'static [&'static str] {
    if cfg!(windows) {
        &["x86_64-unknown-linux-gnu", "aarch64-apple-darwin"]
    } else if cfg!(target_os = "macos") {
        &["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"]
    } else {
        &["x86_64-pc-windows-msvc", "aarch64-apple-darwin"]
    }
}

pub fn run(root: &Path, install: bool) -> Result<(), String> {
    if install {
        return run_install(root);
    }

    step("1/7 cargo fmt --all -- --check", || {
        run_status(
            Command::new(cargo_bin())
                .current_dir(root)
                .args(["fmt", "--all", "--", "--check"]),
        )
    })?;

    step(
        "2/7 cargo clippy --workspace --all-targets --locked -- -D warnings",
        || {
            run_status(Command::new(cargo_bin()).current_dir(root).args([
                "clippy",
                "--workspace",
                "--all-targets",
                "--locked",
                "--",
                "-D",
                "warnings",
            ]))
        },
    )?;

    step("3/7 cross-OS cargo clippy", || run_cross_clippy(root))?;

    step("4/7 build.rs closure checks (parser, brief)", || {
        for closure in ["parser", "brief"] {
            run_status(
                Command::new(cargo_bin())
                    .current_dir(root)
                    .env("SESSIONTOWER_CORE_CLOSURE", closure)
                    .args(["check", "-p", "sessiontower-core", "--lib", "--locked"]),
            )?;
        }
        Ok(())
    })?;

    step("5/7 Constitution VII art folder check", || {
        check_art_dir(root)
    })?;

    step("6/7 ftl-check", || crate::ftl::run(root, false))?;

    step("7/7 cargo test --workspace --locked", || {
        run_status(Command::new(cargo_bin()).current_dir(root).args([
            "test",
            "--workspace",
            "--locked",
        ]))
    })?;

    eprintln!("[preflight] all 7 checks passed");
    Ok(())
}

fn run_install(root: &Path) -> Result<(), String> {
    let targets = cross_targets();
    eprintln!(
        "[preflight] installing rustup targets: {}",
        targets.join(", ")
    );
    let mut cmd = Command::new("rustup");
    cmd.args(["target", "add"]);
    cmd.args(targets);
    run_status(&mut cmd)?;

    eprintln!("[preflight] configuring git core.hooksPath = .githooks");
    run_status(Command::new("git").current_dir(root).args([
        "config",
        "core.hooksPath",
        ".githooks",
    ]))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let hook = root.join(".githooks").join("pre-push");
        if hook.is_file() {
            let mut perms = fs::metadata(&hook)
                .map_err(|e| format!("{}: {e}", hook.display()))?
                .permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&hook, perms).map_err(|e| format!("{}: {e}", hook.display()))?;
        }
    }

    eprintln!("[preflight] installed targets and .githooks/pre-push");
    Ok(())
}

fn run_cross_clippy(root: &Path) -> Result<(), String> {
    let installed = installed_targets()?;
    let required = cross_targets();
    let missing: Vec<&str> = required
        .iter()
        .copied()
        .filter(|t| !installed.contains(*t))
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "missing rustup target(s): {}; run `cargo xtask preflight --install`",
            missing.join(", ")
        ));
    }

    let (cc_stub, ar_stub) = prepare_stubs(root)?;
    let target_dir = root.join("target").join("preflight-clippy");
    for target in required {
        eprintln!("[preflight]   clippy --target {target}");
        let env_suffix = target.replace('-', "_");
        let mut cmd = Command::new(cargo_bin());
        cmd.current_dir(root)
            .env(format!("CC_{env_suffix}"), &cc_stub)
            .env(format!("AR_{env_suffix}"), &ar_stub)
            .args([
                "clippy",
                "--workspace",
                "--all-targets",
                "--locked",
                "--target",
                target,
                "--target-dir",
            ])
            .arg(&target_dir)
            .args(["--", "-D", "warnings"]);
        run_status(&mut cmd)?;
    }
    Ok(())
}

fn installed_targets() -> Result<BTreeSet<String>, String> {
    let out = Command::new("rustup")
        .args(["target", "list", "--installed"])
        .output()
        .map_err(|e| format!("failed to run rustup: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "rustup target list --installed failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect())
}

fn prepare_stubs(root: &Path) -> Result<(PathBuf, PathBuf), String> {
    let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    let stub_dir = root.join("target").join("preflight-stubs");
    fs::create_dir_all(&stub_dir).map_err(|e| format!("{}: {e}", stub_dir.display()))?;
    let ext = if cfg!(windows) { ".exe" } else { "" };
    let cc_stub = stub_dir.join(format!("xtask-cc-gcc{ext}"));
    let ar_stub = stub_dir.join(format!("xtask-ar{ext}"));
    sync_stub_copy(&exe, &cc_stub)?;
    sync_stub_copy(&exe, &ar_stub)?;
    Ok((cc_stub, ar_stub))
}

fn sync_stub_copy(src: &Path, dst: &Path) -> Result<(), String> {
    let src_meta = fs::metadata(src).map_err(|e| format!("{}: {e}", src.display()))?;
    let up_to_date = fs::metadata(dst).is_ok_and(|dst_meta| {
        dst_meta.len() == src_meta.len()
            && dst_meta
                .modified()
                .ok()
                .zip(src_meta.modified().ok())
                .is_some_and(|(d, s)| d >= s)
    });
    if !up_to_date {
        fs::copy(src, dst)
            .map_err(|e| format!("copy {} -> {}: {e}", src.display(), dst.display()))?;
    }
    Ok(())
}

fn check_art_dir(root: &Path) -> Result<(), String> {
    let dir = root.join("crates/sessiontower/src/tui/art");
    let mut files = Vec::new();
    collect_files(&dir, &dir, &mut files)?;
    files.sort();
    let allowed = ["font.rs", "mod.rs", "render.rs", "svg.rs"];
    let found: Vec<&str> = files.iter().map(String::as_str).collect();
    if found != allowed {
        return Err(format!(
            "{} must hold only: {} (found: {})",
            dir.display(),
            allowed.join(" "),
            found.join(" ")
        ));
    }
    let pattern = Regex::new(r"include_bytes!|include_str!|base64|[-0-9.,A-Za-z ]{120,}")
        .map_err(|e| e.to_string())?;
    for rel in &files {
        let path = dir.join(rel);
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        for (idx, line) in text.lines().enumerate() {
            if pattern.is_match(line) {
                return Err(format!(
                    "{}:{} must not embed outlines or assets; art comes from glyphs or user files",
                    path.display(),
                    idx + 1
                ));
            }
        }
    }
    Ok(())
}

fn collect_files(base: &Path, cur: &Path, out: &mut Vec<String>) -> Result<(), String> {
    for entry in fs::read_dir(cur).map_err(|e| format!("{}: {e}", cur.display()))? {
        let entry = entry.map_err(|e| format!("{}: {e}", cur.display()))?;
        let path = entry.path();
        if path.is_dir() {
            collect_files(base, &path, out)?;
        } else if path.is_file() {
            let rel = path
                .strip_prefix(base)
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            out.push(rel);
        }
    }
    Ok(())
}

fn step(name: &str, f: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    eprintln!("[preflight] {name}");
    f()
}

fn cargo_bin() -> std::ffi::OsString {
    std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into())
}

fn run_status(cmd: &mut Command) -> Result<(), String> {
    cmd.stdin(Stdio::null());
    let status = cmd
        .status()
        .map_err(|e| format!("failed to spawn command: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("command failed with {status}"))
    }
}

fn expand_args() -> Vec<String> {
    let mut out = Vec::new();
    for arg in std::env::args().skip(1) {
        if let Some(resp) = arg.strip_prefix('@')
            && let Ok(text) = fs::read_to_string(resp)
        {
            for line in text.lines() {
                let trimmed = line.trim();
                if !trimmed.is_empty() {
                    let unquoted = trimmed
                        .strip_prefix('"')
                        .and_then(|s| s.strip_suffix('"'))
                        .unwrap_or(trimmed);
                    out.push(unquoted.to_owned());
                }
            }
            continue;
        }
        out.push(arg);
    }
    out
}

fn write_stub_file(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, bytes);
}

/// Minimal compiler stub used solely during cross-OS `cargo clippy` metadata checks.
pub fn run_cc_stub() {
    let args = expand_args();
    if args.iter().any(|a| a == "-dumpmachine") {
        println!("x86_64-unknown-linux-gnu");
        return;
    }
    let has_compile = args.iter().any(|a| a == "-c" || a == "/c");
    if !has_compile && args.iter().any(|a| a == "-v" || a == "--version") {
        println!("gcc (xtask-stub) 13.0.0");
        return;
    }
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "-o" || a == "-Fo" {
            if let Some(out) = args.get(i + 1) {
                write_stub_file(Path::new(out), b"\0");
            }
            return;
        }
        if let Some(out) = a.strip_prefix("-o").filter(|s| !s.is_empty()) {
            write_stub_file(Path::new(out), b"\0");
            return;
        }
        if let Some(out) = a
            .strip_prefix("-Fo")
            .or_else(|| a.strip_prefix("/Fo"))
            .filter(|s| !s.is_empty())
        {
            write_stub_file(Path::new(out), b"\0");
            return;
        }
        i += 1;
    }
}

/// Minimal archiver stub used solely during cross-OS `cargo clippy` metadata checks.
pub fn run_ar_stub() {
    let args = expand_args();
    let archive = args.iter().find_map(|a| {
        if let Some(out) = a
            .strip_prefix("/OUT:")
            .or_else(|| a.strip_prefix("/out:"))
            .or_else(|| a.strip_prefix("-out:"))
        {
            return Some(out.to_owned());
        }
        if a.ends_with(".a") || a.ends_with(".lib") {
            return Some(a.clone());
        }
        None
    });
    if let Some(path) = archive {
        let p = Path::new(&path);
        if !p.exists() {
            write_stub_file(p, b"!<arch>\n");
        }
    }
}
