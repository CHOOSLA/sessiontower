//! Phase 5 US3 tests (T022): standalone HandoffExport proportional budgets, Turn #<U1>
//! reinstatement, non-clobbering sibling-temp + publish writes, protected-path refusal,
//! secret masking, and release-mode < 250 ms latency on an ~8 MiB synthetic transcript.

use sessiontower_core::adapters::adapter;
use sessiontower_core::config::{Config, Env, Os, paths};
use sessiontower_core::handoff::{
    ExportError, ExportTarget, HandoffOptions, HandoffSlice, build_handoff_export,
    write_export_auto, write_export_file,
};
use sessiontower_core::mask::Masker;
use sessiontower_core::model::{AgentId, Role, Session, Turn};
use std::fs;
use std::path::Path;
use std::time::Instant;

fn make_session(id: &str, title: &str, cwd: &Path) -> Session {
    let mut s = Session::new(AgentId::Claude, id, "unused.jsonl").unwrap();
    s.set_title(title).unwrap();
    s.cwd = Some(cwd.to_path_buf());
    s.first_at = Some(1_798_600_000_000);
    s.last_at = Some(1_798_603_600_000);
    s
}

#[test]
fn clipboard_export_respects_cap_reinstates_opening_goal_and_masks_secrets() {
    let tmp = tempfile::tempdir().unwrap();
    let key = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";
    let masker = Masker::new(&[]).unwrap();
    let session = make_session(
        "1f3a9c2b-0000-0000-0000-000000000000",
        "Export cap",
        tmp.path(),
    );

    let mut turns = vec![Turn {
        role: Role::User,
        at: Some(1_798_600_000_000),
        text: "OPENING GOAL for clipboard export".into(),
    }];
    for i in 0..30 {
        turns.push(Turn {
            role: Role::Assistant,
            at: Some(1_798_600_001_000 + i * 1000),
            text: format!("Turn {i} secret={key} {}", "x".repeat(1500)),
        });
    }

    let opts = HandoffOptions {
        slice: HandoffSlice::Full,
        note: Some(format!("Note with {key}")),
        ..Default::default()
    };

    for cap in [4_000usize, 32_000] {
        let exp = build_handoff_export(
            &session,
            &turns,
            &masker,
            &opts,
            8,
            ExportTarget::Clipboard,
            cap,
        );
        assert!(exp.chars <= cap, "cap={cap} got={}", exp.chars);
        assert!(exp.text.starts_with("# sessiontower handoff export v1\n"));
        assert!(!exp.text.contains("TRANSCRIPT.md"));
        assert!(!exp.text.contains(key));
        assert!(exp.masked_secrets > 0);
        if cap == 4_000 {
            assert!(exp.omitted_older_turns > 0);
            assert!(exp.text.contains("## Opening goal\nTurn #1 (user"));
            assert!(exp.text.contains("OPENING GOAL for clipboard export"));
        }
    }
}

#[test]
fn file_export_is_non_clobbering_auto_numbers_and_refuses_protected_paths() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let local = tmp.path().join("local");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&local).unwrap();
    let env = if cfg!(windows) {
        Env::new(&home, Os::Windows)
            .with_var("LOCALAPPDATA", &local.to_string_lossy())
            .with_var("APPDATA", &tmp.path().join("roaming").to_string_lossy())
    } else {
        Env::new(&home, Os::Linux)
            .with_var("XDG_CACHE_HOME", &local.join("cache").to_string_lossy())
            .with_var("XDG_STATE_HOME", &local.join("state").to_string_lossy())
    };
    let cfg = Config::parse("[agents.claude]\nenabled = false\n[agents.agy]\nenabled = false\n");
    let protected = cfg.protected_paths(&env);
    let p = paths(&env);

    let out_dir = tmp.path().join("exports");
    fs::create_dir_all(&out_dir).unwrap();
    let session = make_session("1F3A-9C2B-extra", "File export", &out_dir);
    let masker = Masker::new(&[]).unwrap();
    let turns = vec![
        Turn {
            role: Role::User,
            at: None,
            text: "Full lossless text".into(),
        },
        Turn {
            role: Role::Assistant,
            at: None,
            text: "a".repeat(40_000),
        },
    ];
    let opts = HandoffOptions {
        slice: HandoffSlice::Full,
        ..Default::default()
    };
    let exp = build_handoff_export(
        &session,
        &turns,
        &masker,
        &opts,
        8,
        ExportTarget::File(out_dir.join("explicit.md")),
        32_000,
    );
    assert!(exp.chars > 40_000, "file export must be lossless");
    assert_eq!(exp.omitted_older_turns, 0);

    // Auto-numbering never overwrites.
    let first = write_export_auto(&out_dir, &home, &session, &exp.text, &protected).unwrap();
    let second = write_export_auto(&out_dir, &home, &session, &exp.text, &protected).unwrap();
    let third = write_export_auto(&out_dir, &home, &session, &exp.text, &protected).unwrap();
    assert!(first.ends_with("sessiontower-handoff-claude-1f3a-9c2.md"));
    assert!(second.ends_with("sessiontower-handoff-claude-1f3a-9c2-2.md"));
    assert!(third.ends_with("sessiontower-handoff-claude-1f3a-9c2-3.md"));

    // Explicit existing path fails with AlreadyExists.
    let explicit = out_dir.join("explicit.md");
    write_export_file(&explicit, "one", &protected).unwrap();
    assert!(matches!(
        write_export_file(&explicit, "two", &protected),
        Err(ExportError::AlreadyExists(_))
    ));
    assert_eq!(fs::read_to_string(&explicit).unwrap(), "one");

    // Protected paths (.git, disabled agent home/skills, cache_dir) refused.
    assert!(matches!(
        write_export_file(&out_dir.join(".git/export.md"), "x", &protected),
        Err(ExportError::UnsafeWriteTarget(_))
    ));
    assert!(matches!(
        write_export_file(&home.join(".claude/export.md"), "x", &protected),
        Err(ExportError::UnsafeWriteTarget(_))
    ));
    assert!(matches!(
        write_export_file(&p.cache.join("export.md"), "x", &protected),
        Err(ExportError::UnsafeWriteTarget(_))
    ));
}

#[test]
fn large_8mib_file_export_completes_within_budget_in_release() {
    let tmp = tempfile::tempdir().unwrap();
    let transcript_path = tmp.path().join("big.jsonl");
    let mut file_body = String::with_capacity(8 * 1024 * 1024 + 4096);
    let pad = "b".repeat(1900);
    for i in 0..2_200 {
        file_body.push_str(&format!(
            "{{\"type\":\"user\",\"timestamp\":\"2026-12-30T00:00:00Z\",\"message\":{{\"content\":\"u {i} {pad}\"}}}}\n"
        ));
        file_body.push_str(&format!(
            "{{\"type\":\"assistant\",\"timestamp\":\"2026-12-30T00:00:01Z\",\"message\":{{\"content\":[{{\"type\":\"text\",\"text\":\"a {i} {pad}\"}}]}}}} \n"
        ));
    }
    assert!(file_body.len() >= 8 * 1024 * 1024);
    fs::write(&transcript_path, file_body).unwrap();

    let mut session = Session::new(AgentId::Claude, "big8mib", &transcript_path).unwrap();
    session.set_title("8 MiB benchmark").unwrap();
    session.cwd = Some(tmp.path().to_path_buf());
    let masker = Masker::new(&[]).unwrap();
    let opts = HandoffOptions {
        slice: HandoffSlice::Full,
        ..Default::default()
    };

    let mut samples_ms = Vec::new();
    for i in 0..5 {
        let dest = tmp.path().join(format!("out-{i}.md"));
        let t0 = Instant::now();
        let turns = adapter(session.agent)
            .turns(&session.transcript)
            .unwrap()
            .turns;
        let exp = build_handoff_export(
            &session,
            &turns,
            &masker,
            &opts,
            8,
            ExportTarget::File(dest.clone()),
            32_000,
        );
        write_export_file(&dest, &exp.text, &[]).unwrap();
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        samples_ms.push(elapsed_ms);
        assert!(dest.is_file());
    }
    samples_ms.sort_by(f64::total_cmp);
    let median_ms = samples_ms[2];
    eprintln!("~8 MiB file export median-of-5: {median_ms:.2} ms (samples={samples_ms:?})");
    if cfg!(not(debug_assertions)) {
        assert!(
            median_ms < 250.0,
            "release ~8 MiB export median {median_ms:.2} ms exceeded 250 ms"
        );
    }
}
