use serde_json::Value;
use sessiontower_core::{config, model::AgentId, state::LaunchStats};
use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

/// `target`: the target triple to build and measure, such as the static musl build that
/// Linux users install; the host's by default.
/// `live`: render the warm benchmark interactively in the current terminal while measuring frames.
pub fn run(target: Option<&str>, live: bool) -> Result<(), Box<dyn Error>> {
    let binary = build_release(target)?;
    let dir = tempfile::tempdir()?;
    let path = dir.path();
    let corpus = path.join("corpus");
    crate::corpus::run(&["--out".into(), corpus.to_string_lossy().into_owned()])?;
    let config_path = path.join("config.toml");
    // No login shell: the picker's agent check must not depend on the runner's profiles.
    let mut contents = String::from("[launch]\nuse_shell = false\n");
    for agent in AgentId::ALL {
        let root = serde_json::to_string(&corpus.join(agent.as_str()))?;
        contents.push_str(&format!("[agents.{agent}]\nroot = {root}\n"));
    }
    fs::write(&config_path, contents)?;
    let cold = path.join("cold.txt");
    let warm = path.join("warm.txt");
    let report_path = path.join("bench-frames.json");
    let actions = "filter corpus\nmove down\nwait 5500\nquit\n";
    let large = "claude:c0470000-0000-4000-8000-000000000001";
    let alternate = "codex:c0470000-0000-4000-8000-000000000002";
    fs::write(&cold, format!("open\nkey ctrl-t\nwait refresh\n{actions}"))?;
    fs::write(
        &warm,
        format!(
            "open\nexpect-cached 1000\nkey ctrl-t\nwait refresh\nfilter corpus\nmove down\nkey ctrl-u\nburst list-down 40\nburst list-up 40\nselect {alternate}\nkey tab\nkey s\nkey d\npicker-note Keep API stable\nkey e\nwait 1500\nkey esc\nselect {large}\nkey ctrl-t\nwait preview\nselect {alternate}\nselect {large}\nwait preview\nkey ctrl-r\nwait preview-window\nburst wheel-up 40\nburst wheel-down 40\nkey esc\nkey ctrl-o\nwait 500\nkey esc\nkey alt-home\nwait preview-window\nwait 5500\nquit\n"
        ),
    )?;
    let state = config::paths(
        &config::Env::from_process()
            .with_var("XDG_STATE_HOME", &path.join("state").to_string_lossy())
            .with_var("LOCALAPPDATA", &path.join("local").to_string_lossy()),
    )
    .state;
    for (label, script) in [("cold", cold), ("warm", warm)] {
        let mut cmd = command(&binary, path, &config_path);
        cmd.arg("--bench").arg(script);
        if label == "warm" {
            cmd.env("SESSIONTOWER_BENCH_REPORT", &report_path);
            if live {
                cmd.env("SESSIONTOWER_BENCH_LIVE", "1");
            }
        }
        let status = cmd.status()?;
        if !status.success() {
            return Err(format!("{label} benchmark exited with {status}").into());
        }
    }
    let stats = LaunchStats::read(&state).ok_or("benchmark did not write launch stats")?;
    let first = stats
        .first_frame_ms
        .ok_or("benchmark did not record the first frame")?;
    let rss = stats
        .rss_idle_mb
        .ok_or("benchmark did not record idle RSS")?;
    let preview_first = stats
        .preview_first_max_ms
        .ok_or("benchmark did not record a first preview")?;
    let preview_bytes = stats
        .preview_first_bytes
        .ok_or("benchmark did not record the first preview transcript size")?;
    let preview_cached = stats
        .preview_cached_max_ms
        .ok_or("benchmark did not draw a cached preview")?;
    let frame = stats
        .animation_frame_max_ms
        .ok_or("benchmark did not draw the picker art")?;
    let report_raw = fs::read_to_string(&report_path)?;
    let report: Value = serde_json::from_str(&report_raw)?;
    let count = report["count"].as_u64().unwrap_or(0);
    let p50 = report["p50_ms"].as_f64().unwrap_or(0.0);
    let p95 = report["p95_ms"].as_f64().unwrap_or(0.0);
    let max = report["max_ms"].as_f64().unwrap_or(0.0);
    let over = report["over_16_67_ms"].as_u64().unwrap_or(0);

    println!("Warm first frame: {first:.2} ms. Idle RSS: {rss:.2} MB.");
    println!("Slowest picker art frame: {frame:.2} ms.");
    println!(
        "First preview ({preview_bytes} bytes): {preview_first:.2} ms. Cached preview: {preview_cached:.2} ms."
    );
    println!(
        "Scroll & list frames ({count}): p50 {p50:.2} ms, p95 {p95:.2} ms, max {max:.2} ms ({over} > 16.67 ms)."
    );
    if !(25_000_000..=26_214_400).contains(&preview_bytes) {
        return Err("first preview did not measure the 25 MiB corpus transcript".into());
    }
    if first > 50.0 || rss >= 30.0 {
        return Err(
            "warm first frame must be at most 50 ms and idle RSS must be below 30 MB".into(),
        );
    }
    if frame > 5.0 {
        return Err("a picker art frame must take at most 5 ms".into());
    }
    if preview_first > 300.0 || preview_cached > 30.0 {
        return Err("first preview must be at most 300 ms and cached preview at most 30 ms".into());
    }
    if count < 100 {
        return Err("warm benchmark recorded too few scroll/list frames".into());
    }
    if (!live && over > 0) || (live && p95 > 16.67) {
        return Err("scroll/list frame budget exceeded 16.67 ms (60fps target)".into());
    }
    Ok(())
}

fn build_release(target: Option<&str>) -> Result<PathBuf, Box<dyn Error>> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut build = Command::new(cargo);
    build.args([
        "build",
        "--release",
        "--locked",
        "-p",
        "sessiontower",
        "--message-format=json",
    ]);
    if let Some(target) = target {
        build.args(["--target", target]);
    }
    let output = build.stderr(std::process::Stdio::inherit()).output()?;
    if !output.status.success() {
        return Err("release benchmark build failed".into());
    }
    String::from_utf8(output.stdout)?
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find_map(|event| {
            (event["reason"] == "compiler-artifact" && event["target"]["name"] == "sessiontower")
                .then(|| event["executable"].as_str().map(PathBuf::from))
                .flatten()
        })
        .ok_or_else(|| "Cargo did not report the sessiontower executable".into())
}

fn command(binary: &Path, scratch: &Path, config: &Path) -> Command {
    let mut command = Command::new(binary);
    command
        .current_dir(scratch)
        .env("SESSIONTOWER_CONFIG", config)
        .env("XDG_CACHE_HOME", scratch.join("cache"))
        .env("XDG_STATE_HOME", scratch.join("state"))
        .env("LOCALAPPDATA", scratch.join("local"));
    command
}
