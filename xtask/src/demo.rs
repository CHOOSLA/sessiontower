//! Builds an isolated synthetic demo store for `vhs docs/demo/demo.tape` so README
//! recordings never expose real local session data.

use crate::anonymize::{SummaryRow, write_summaries};
use serde_json::json;
use sessiontower_core::text::timestamp;
use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub fn run(args: &[String]) -> Result<(), Box<dyn Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives in workspace root");
    let mut out = root.join("target").join("vhs-demo");
    let mut bin_override: Option<PathBuf> = None;
    let mut iter = args.iter();
    while let Some(flag) = iter.next() {
        let value = iter.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--out" => out = PathBuf::from(value),
            "--bin" => bin_override = Some(PathBuf::from(value)),
            _ => return Err(format!("unknown option {flag}").into()),
        }
    }
    if out.exists() {
        fs::remove_dir_all(&out)?;
    }
    let bin_dir = out.join("bin");
    let claude_dir = out.join("claude").join("projects").join("slot");
    let codex_dir = out
        .join("codex")
        .join("sessions")
        .join("2026")
        .join("12")
        .join("30");
    let agy_dir = out.join("agy");
    fs::create_dir_all(&bin_dir)?;
    fs::create_dir_all(&claude_dir)?;
    fs::create_dir_all(&codex_dir)?;
    fs::create_dir_all(&agy_dir)?;

    let exe_name = if cfg!(windows) {
        "sessiontower.exe"
    } else {
        "sessiontower"
    };
    let binary = match bin_override {
        Some(p) => p,
        None => {
            let release = root.join("target").join("release").join(exe_name);
            let debug = root.join("target").join("debug").join(exe_name);
            if release.is_file() {
                release
            } else if debug.is_file() {
                debug
            } else {
                return Err(
                    "sessiontower binary not found; run `cargo build --release --locked -p sessiontower` first"
                        .into(),
                );
            }
        }
    };

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_millis() as i64;
    let iso = |delta_min: i64| timestamp(Some(now - delta_min * 60_000)).expect("iso");

    // 1. Claude Code: rich Markdown + checklist + table + Rust code block (~45 lines for smooth Ctrl+R scrolling)
    let rich_reply = "\
## Rate Limiter Summary

Moved auth checks behind a shared middleware layer and added a token-bucket limiter per route.

- [x] Per-route burst capacity and steady refill rate
- [x] Graceful fallback when Redis is unreachable
- [x] Zero-allocation hot path for allowed requests

| Route | Burst | Refill / sec | Result |
| --- | ---: | ---: | --- |
| /v1/auth/token | 10 | 2 | ok |
| /v1/search | 40 | 15 | ok |
| /v1/relay | 8 | 1 | ok |

```rust
pub fn allow_request(bucket: &mut Bucket, now_ms: u64) -> bool {
    bucket.refill(now_ms);
    if bucket.tokens >= 1.0 {
        bucket.tokens -= 1.0;
        true
    } else {
        false
    }
}
```

### Verification Notes
- Unit tests cover burst drain, clock skew clamp, and Redis timeout fallback.
- Load replay at 1,200 req/s kept p95 middleware overhead under 0.4 ms.
- Rejected requests return HTTP 429 with `Retry-After` derived from remaining tokens.
- Next step: wire structured metrics into the gateway health endpoint.
- Rollout plan: shadow mode for 24h, then enforce on auth and relay routes first.
- All integration suites passed locally with deterministic time mocking.
- Memory footprint stayed flat across 10k distinct client keys with LRU eviction.
- Added integration test verifying IPv6 prefix bucketing matches IPv4 rules.
- Confirmed `X-Forwarded-For` parsing honors only configured trusted proxies.
- Verified clean shutdown flushes pending metric counters before exit.
";
    let c1 = [
        json!({"type": "custom-title", "customTitle": "Refactor auth middleware and token-bucket rate limiter"}).to_string(),
        json!({"type": "user", "cwd": "/work/api-gateway", "timestamp": iso(38), "message": {"content": "Move auth validation into shared middleware and add a token-bucket rate limiter."}}).to_string(),
        json!({"type": "assistant", "timestamp": iso(34), "message": {"content": [{"type": "text", "text": "Inspecting current route handlers and Redis client pooling before extracting the middleware."}]}}).to_string(),
        json!({"type": "user", "cwd": "/work/api-gateway", "timestamp": iso(22), "message": {"content": "Make sure Redis outages degrade safely instead of blocking traffic."}}).to_string(),
        json!({"type": "assistant", "timestamp": iso(12), "message": {"content": [{"type": "text", "text": rich_reply}]}}).to_string(),
    ];
    fs::write(
        claude_dir.join("11111111-1111-4111-8111-111111111111.jsonl"),
        format!("{}\n", c1.join("\n")),
    )?;

    // 2. Codex: WebSocket reconnect backoff jitter
    let cx1_id = "22222222-2222-4222-8222-222222222222";
    let cx2_id = "55555555-5555-4555-8555-555555555555";
    fs::write(
        out.join("codex").join("session_index.jsonl"),
        format!(
            "{}\n{}\n",
            json!({"id": cx1_id, "thread_name": "Fix WebSocket reconnect backoff jitter"}),
            json!({"id": cx2_id, "thread_name": "Validate OAuth PKCE callback state nonce"}),
        ),
    )?;
    let cx1 = [
        json!({"timestamp": iso(60), "type": "session_meta", "payload": {"id": cx1_id, "cwd": "/work/realtime-sync"}}).to_string(),
        json!({"timestamp": iso(55), "type": "response_item", "payload": {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "Clients reconnect simultaneously after a gateway restart. Add full jitter."}]}}).to_string(),
        json!({"timestamp": iso(38), "type": "response_item", "payload": {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "## Backoff Fix\n\nReplaced fixed exponential delay with capped full jitter:\n\n```ts\nconst delay = Math.random() * Math.min(capMs, baseMs * 2 ** attempt);\n```\n\nVerified 500 simulated clients spread evenly over a 12-second window."}]}}).to_string(),
    ];
    fs::write(
        codex_dir.join(format!("rollout-2026-12-30T00-00-00-{cx1_id}.jsonl")),
        format!("{}\n", cx1.join("\n")),
    )?;

    // 3. Antigravity: Korean FSD architecture note
    let ag1_id = "33333333-3333-4333-8333-333333333333";
    let ag1_path = agy_dir
        .join("brain")
        .join(ag1_id)
        .join(".system_generated")
        .join("logs");
    fs::create_dir_all(&ag1_path)?;
    let ag1 = [
        json!({"step_index": 0, "source": "USER_EXPLICIT", "type": "USER_INPUT", "status": "DONE", "created_at": iso(85), "content": "FSD 레이어 분리와 OpenAPI 타입 자동 생성 파이프라인을 정리해줘."}).to_string(),
        json!({"step_index": 1, "source": "PLANNER", "type": "PLANNER_RESPONSE", "status": "DONE", "created_at": iso(60), "content": "## 구조 정리 결과\n\n- [x] features/entities 단방향 의존성 경계 설정\n- [x] OpenAPI 스키마 변경 시 타입 파일 자동 갱신\n- [x] 미사용 번들 청크 분리로 초기 로드 경량화\n\n빌드와 타입 검사가 모두 통과했습니다."}).to_string(),
    ];
    fs::write(
        ag1_path.join("transcript.jsonl"),
        format!("{}\n", ag1.join("\n")),
    )?;

    // 4. Claude Code: SQLite WAL cold-start index benchmark
    let c2 = [
        json!({"type": "custom-title", "customTitle": "SQLite WAL cold-start index benchmark"}).to_string(),
        json!({"type": "user", "cwd": "/work/storage-engine", "timestamp": iso(200), "message": {"content": "Measure warm vs cold index open times across 1,000 sessions."}}).to_string(),
        json!({"type": "assistant", "timestamp": iso(180), "message": {"content": [{"type": "text", "text": "Warm first frame stayed at 11.7 ms with 18.3 MB idle RSS."}]}}).to_string(),
    ];
    fs::write(
        claude_dir.join("44444444-4444-4444-8444-444444444444.jsonl"),
        format!("{}\n", c2.join("\n")),
    )?;

    // 5. Codex: Validate OAuth PKCE callback state nonce
    let cx2 = [
        json!({"timestamp": iso(380), "type": "session_meta", "payload": {"id": cx2_id, "cwd": "/work/auth-service"}}).to_string(),
        json!({"timestamp": iso(370), "type": "response_item", "payload": {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "Ensure OAuth callback rejects replayed state nonces."}]}}).to_string(),
        json!({"timestamp": iso(360), "type": "response_item", "payload": {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "Added single-use nonce consumption with constant-time comparison and 5-minute TTL."}]}}).to_string(),
    ];
    fs::write(
        codex_dir.join(format!("rollout-2026-12-30T00-00-00-{cx2_id}.jsonl")),
        format!("{}\n", cx2.join("\n")),
    )?;

    // 6. Antigravity: OSC 11 background theme contrast audit
    let ag2_id = "66666666-6666-4666-8666-666666666666";
    let ag2_path = agy_dir
        .join("brain")
        .join(ag2_id)
        .join(".system_generated")
        .join("logs");
    fs::create_dir_all(&ag2_path)?;
    let ag2 = [
        json!({"step_index": 0, "source": "USER_EXPLICIT", "type": "USER_INPUT", "status": "DONE", "created_at": iso(1460), "content": "Audit all theme palettes for WCAG 4.5:1 contrast."}).to_string(),
        json!({"step_index": 1, "source": "PLANNER", "type": "PLANNER_RESPONSE", "status": "DONE", "created_at": iso(1440), "content": "Verified explicit Color::Reset on panel titles so unfocused labels keep full contrast."}).to_string(),
    ];
    fs::write(
        ag2_path.join("transcript.jsonl"),
        format!("{}\n", ag2.join("\n")),
    )?;

    fs::create_dir_all(agy_dir.join("annotations"))?;
    write_summaries(
        &agy_dir,
        &[
            SummaryRow {
                id: ag1_id.into(),
                title: "FSD 레이어 분리 및 OpenAPI 타입 파이프라인".into(),
                uris: vec!["file:///work/web-console".into()],
                parent: None,
                depth: 0,
            },
            SummaryRow {
                id: ag2_id.into(),
                title: "OSC 11 background theme contrast audit".into(),
                uris: vec!["file:///work/cli-ux".into()],
                parent: None,
                depth: 0,
            },
        ],
    )?;

    // Fake agent executables so all 3 relay cards are enabled with animated 3D art in the demo.
    let mut cfg = String::from(
        "[launch]\nuse_shell = false\nafter_exit = \"close\"\n[ui]\nlanguage = \"en\"\ntheme = \"dark\"\n",
    );
    for (agent, folder) in [
        ("claude", out.join("claude")),
        ("codex", out.join("codex")),
        ("agy", out.join("agy")),
    ] {
        let shim = write_fake_agent(&bin_dir, agent)?;
        cfg.push_str(&format!(
            "\n[agents.{agent}]\nroot = {}\nstart = {}\nnew = {}\n",
            serde_json::to_string(&folder)?,
            serde_json::to_string(&format!("{} {{prompt}}", shim.display()))?,
            serde_json::to_string(&shim)?,
        ));
    }
    let config_path = out.join("config.toml");
    fs::write(&config_path, cfg)?;

    write_wrapper(&bin_dir, &out, &binary, &config_path)?;
    eprintln!("wrote synthetic VHS demo store to {}", out.display());
    Ok(())
}

fn write_fake_agent(bin_dir: &Path, name: &str) -> Result<PathBuf, Box<dyn Error>> {
    #[cfg(windows)]
    {
        let p = bin_dir.join(format!("{name}.cmd"));
        fs::write(&p, "@exit /b 0\r\n")?;
        Ok(p)
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let p = bin_dir.join(name);
        fs::write(&p, "#!/bin/sh\nexit 0\n")?;
        let mut perms = fs::metadata(&p)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&p, perms)?;
        Ok(p)
    }
}

fn write_wrapper(
    bin_dir: &Path,
    out: &Path,
    binary: &Path,
    config_path: &Path,
) -> Result<(), Box<dyn Error>> {
    #[cfg(windows)]
    {
        let p = bin_dir.join("sessiontower.cmd");
        let body = format!(
            "@echo off\r\nset \"SESSIONTOWER_CONFIG={}\"\r\nset \"LOCALAPPDATA={}\"\r\nset \"APPDATA={}\"\r\nset \"XDG_CACHE_HOME={}\"\r\nset \"XDG_STATE_HOME={}\"\r\n\"{}\" %*\r\n",
            config_path.display(),
            out.join("local").display(),
            out.join("roaming").display(),
            out.join("cache").display(),
            out.join("state").display(),
            binary.display(),
        );
        fs::write(p, body)?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let p = bin_dir.join("sessiontower");
        let body = format!(
            "#!/bin/sh\nSESSIONTOWER_CONFIG=\"{}\" LOCALAPPDATA=\"{}\" APPDATA=\"{}\" XDG_CACHE_HOME=\"{}\" XDG_STATE_HOME=\"{}\" exec \"{}\" \"$@\"\n",
            config_path.display(),
            out.join("local").display(),
            out.join("roaming").display(),
            out.join("cache").display(),
            out.join("state").display(),
            binary.display(),
        );
        fs::write(&p, body)?;
        let mut perms = fs::metadata(&p)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&p, perms)?;
    }
    Ok(())
}
