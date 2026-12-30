//! Phase 2 foundational tests (T006): safe IDs, write-target guards, locked registry,
//! SHA-256 chain verification, object-identity deletion, corrupt backups, and rollback.

use serde_json::json;
use sessiontower_core::config::{Config, Env, Os, paths};
use sessiontower_core::handoff::{
    BRIEF_FILE, BUNDLE_META_FILE, DeleteOutcome, GRACE_MS, HandoffRegistry, HandoffRegistryEntry,
    REGISTRY_FILE, TRANSCRIPT_FILE, ensure_safe_write_target, is_valid_bundle_id,
    remove_verified_bundle, safe_id_slug, sha256_hex,
};
use std::fs;
use std::path::{Path, PathBuf};

fn test_env(root: &Path) -> Env {
    let home = root.join("home");
    let local = root.join("local");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&local).unwrap();
    if cfg!(windows) {
        Env::new(&home, Os::Windows)
            .with_var("LOCALAPPDATA", &local.to_string_lossy())
            .with_var("APPDATA", &root.join("roaming").to_string_lossy())
    } else {
        Env::new(&home, Os::Linux)
            .with_var("XDG_CACHE_HOME", &local.join("cache").to_string_lossy())
            .with_var("XDG_STATE_HOME", &local.join("state").to_string_lossy())
    }
}

fn write_fake_bundle(
    root_dir: &Path,
    bundle_id: &str,
    staging: &str,
    created_at_ms: i64,
) -> (PathBuf, HandoffRegistryEntry) {
    let bundle_dir = root_dir.join(bundle_id);
    fs::create_dir_all(&bundle_dir).unwrap();
    let brief = b"# sessiontower handoff brief v1\nhello brief\n";
    let transcript = b"# sessiontower handoff transcript v1\nhello transcript\n";
    fs::write(bundle_dir.join(BRIEF_FILE), brief).unwrap();
    fs::write(bundle_dir.join(TRANSCRIPT_FILE), transcript).unwrap();
    let meta = json!({
        "version": 1,
        "bundle_id": bundle_id,
        "session_ref": "claude:abc12345",
        "agent": "claude",
        "created_at_ms": created_at_ms,
        "staging": staging,
        "slice": { "kind": "smart", "turns": 8 },
        "total_turns": 2,
        "brief_chars": brief.len(),
        "omitted_older_turns": 0,
        "truncated_turns": [],
        "masked_secrets": 0,
        "brief_sha256": sha256_hex(brief),
        "transcript_sha256": sha256_hex(transcript),
    });
    let meta_bytes = serde_json::to_vec_pretty(&meta).unwrap();
    fs::write(bundle_dir.join(BUNDLE_META_FILE), &meta_bytes).unwrap();
    let entry = HandoffRegistryEntry {
        bundle_dir: bundle_dir.clone(),
        root_dir: root_dir.to_path_buf(),
        created_at_ms,
        meta_sha256: sha256_hex(&meta_bytes),
    };
    (bundle_dir, entry)
}

#[test]
fn safe_id_slug_and_bundle_id_regex() {
    assert_eq!(safe_id_slug("1F3A-9C2B-extra"), "1f3a-9c2");
    assert_eq!(safe_id_slug("../../../etc"), "etc");
    assert_eq!(safe_id_slug("!!!"), "session");
    assert!(is_valid_bundle_id("20261230-041201-claude-1f3a9c2b-a7f1"));
    assert!(is_valid_bundle_id("20261230-041201-codex-a-00ff"));
    assert!(is_valid_bundle_id("20261230-041201-agy-019b2c4e-9abc"));
    assert!(!is_valid_bundle_id("20261230-041201-gemini-abc-0001"));
    assert!(!is_valid_bundle_id("../20261230-041201-claude-abc-0001"));
    assert!(!is_valid_bundle_id("20261230-041201-claude-ABC-0001"));
    assert!(!is_valid_bundle_id("20261230-041201-claude-toolongid-0001"));
}

#[test]
fn write_target_guard_blocks_disabled_agents_cache_and_git_but_allows_state_dir() {
    let tmp = tempfile::tempdir().unwrap();
    let env = test_env(tmp.path());
    let cfg = Config::parse("[agents.claude]\nenabled = false\n[agents.agy]\nenabled = false\n");
    let p = paths(&env);
    let protected = cfg.protected_paths(&env);

    // Disabled agent home & skill dir refused.
    let disabled_claude = env.home.join(".claude").join("handoff");
    assert!(ensure_safe_write_target(&disabled_claude, &protected).is_err());
    let disabled_agy_skill = env.home.join(".gemini/config/skills/export.md");
    assert!(ensure_safe_write_target(&disabled_agy_skill, &protected).is_err());
    // Cache dir refused.
    assert!(ensure_safe_write_target(&p.cache.join("export.md"), &protected).is_err());
    // Inside .git refused.
    let repo_git = tmp.path().join("repo/.git/export.md");
    assert!(ensure_safe_write_target(&repo_git, &protected).is_err());
    // state_dir allowed for registry/lock files.
    assert!(ensure_safe_write_target(&p.state.join(REGISTRY_FILE), &protected).is_ok());
    // Normal workspace allowed.
    assert!(
        ensure_safe_write_target(
            &tmp.path().join("workspace/.sessiontower/handoff"),
            &protected
        )
        .is_ok()
    );
}

#[test]
fn registry_preserves_unknown_modified_and_replaced_bundles_as_skipped_unverified() {
    let tmp = tempfile::tempdir().unwrap();
    let env = test_env(tmp.path());
    let cfg = Config::parse("");
    let protected = cfg.protected_paths(&env);
    let state_dir = paths(&env).state;
    let ws_root = tmp.path().join("ws/.sessiontower/handoff");
    let now = 1_800_000_000_000i64;
    let old = now - 30 * 3600 * 1000;

    // 1. Verified old bundle (should be deleted).
    let (ok_dir, ok_entry) = write_fake_bundle(
        &ws_root,
        "20261229-000001-claude-ok000001-0001",
        "workspace",
        old,
    );
    // 2. Extra unknown file (skipped_unverified).
    let (extra_dir, extra_entry) = write_fake_bundle(
        &ws_root,
        "20261229-000002-claude-ex000002-0002",
        "workspace",
        old,
    );
    fs::write(extra_dir.join("user-note.txt"), "keep me").unwrap();
    // 3. Modified BRIEF.md (brief_sha256 mismatch -> skipped_unverified).
    let (mod_dir, mod_entry) = write_fake_bundle(
        &ws_root,
        "20261229-000003-claude-md000003-0003",
        "workspace",
        old,
    );
    fs::write(mod_dir.join(BRIEF_FILE), "user edited").unwrap();
    // 4. Replaced bundle.json + BRIEF.md together (meta_sha256 mismatch -> skipped_unverified).
    let (rep_dir, rep_entry) = write_fake_bundle(
        &ws_root,
        "20261229-000004-claude-rp000004-0004",
        "workspace",
        old,
    );
    let _ = write_fake_bundle(
        &ws_root,
        "20261229-000004-claude-rp000004-0004",
        "workspace",
        old + 1,
    );

    let mut reg = HandoffRegistry {
        version: 1,
        bundles: vec![ok_entry, extra_entry, mod_entry, rep_entry],
    };
    let report = reg.sweep(&protected, now, 24, 20, false);
    assert_eq!(report.removed_bundles, 1);
    assert_eq!(report.skipped_unverified, 3);
    assert!(!ok_dir.exists());
    assert!(extra_dir.join("user-note.txt").exists());
    assert!(mod_dir.join(BRIEF_FILE).exists());
    assert!(rep_dir.join(BUNDLE_META_FILE).exists());
    let _ = state_dir;
}

#[test]
fn registry_honors_60s_grace_ttl_cap_and_immediate_clean() {
    let tmp = tempfile::tempdir().unwrap();
    let env = test_env(tmp.path());
    let cfg = Config::parse("");
    let protected = cfg.protected_paths(&env);
    let ws_root = tmp.path().join("ws/.sessiontower/handoff");
    let now = 1_800_000_000_000i64;

    let (fresh_dir, fresh_entry) = write_fake_bundle(
        &ws_root,
        "20261230-000001-codex-fr000001-0001",
        "workspace",
        now - GRACE_MS + 10_000,
    );
    let (mid_dir, mid_entry) = write_fake_bundle(
        &ws_root,
        "20261230-000002-codex-md000002-0002",
        "workspace",
        now - 120_000,
    );
    let (old_dir, old_entry) = write_fake_bundle(
        &ws_root,
        "20261229-000003-codex-ol000003-0003",
        "workspace",
        now - 180_000,
    );
    let mut reg = HandoffRegistry {
        version: 1,
        bundles: vec![fresh_entry, mid_entry, old_entry],
    };
    // Cap = 1 keeps newest (fresh), deletes oldest (old), leaves fresh untouched by grace.
    let report = reg.sweep(&protected, now, 24, 1, false);
    assert_eq!(report.removed_bundles, 2);
    assert!(fresh_dir.exists());
    assert!(!mid_dir.exists());
    assert!(!old_dir.exists());

    // Manual clean removes fresh verified bundle too (remaining_bundles == 0).
    let report = reg.sweep(&protected, now, 24, 1, true);
    assert_eq!(report.removed_bundles, 1);
    assert_eq!(report.remaining_bundles, 0);
    assert!(!fresh_dir.exists());
    assert!(!ws_root.exists());
}

#[test]
fn corrupt_registry_creates_mandatory_backup_and_salvages_from_roots() {
    let tmp = tempfile::tempdir().unwrap();
    let env = test_env(tmp.path());
    let cfg = Config::parse("");
    let protected = cfg.protected_paths(&env);
    let state_dir = paths(&env).state;
    fs::create_dir_all(&state_dir).unwrap();
    let ws_root = tmp.path().join("ws/.sessiontower/handoff");
    let (_, entry) = write_fake_bundle(
        &ws_root,
        "20261230-010101-claude-sv000001-00aa",
        "workspace",
        1_800_000_000_000,
    );
    fs::write(state_dir.join(REGISTRY_FILE), "{ not valid json").unwrap();

    let (reg, backups, warned) = HandoffRegistry::load_and_recover(
        &state_dir,
        std::slice::from_ref(&ws_root),
        &protected,
        1_800_000_000_123,
    )
    .unwrap();
    assert_eq!(backups, 1);
    assert!(warned);
    assert_eq!(reg.bundles.len(), 1);
    assert_eq!(reg.bundles[0].bundle_dir, entry.bundle_dir);
    let has_backup = fs::read_dir(&state_dir)
        .unwrap()
        .filter_map(Result::ok)
        .any(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("handoff-registry.corrupt-")
        });
    assert!(has_backup);
}

#[test]
fn registry_rejects_tampered_root_mismatch() {
    let tmp = tempfile::tempdir().unwrap();
    let env = test_env(tmp.path());
    let cfg = Config::parse("");
    let protected = cfg.protected_paths(&env);
    let ws_root = tmp.path().join("ws/.sessiontower/handoff");
    let (bundle_dir, mut entry) = write_fake_bundle(
        &ws_root,
        "20261229-000005-claude-tm000005-0005",
        "workspace",
        1_700_000_000_000,
    );
    entry.root_dir = tmp.path().join("other/.sessiontower/handoff");
    let mut reg = HandoffRegistry {
        version: 1,
        bundles: vec![entry],
    };
    let report = reg.sweep(&protected, 1_800_000_000_000, 24, 20, true);
    assert_eq!(report.removed_bundles, 0);
    assert_eq!(report.skipped_unverified, 1);
    assert!(bundle_dir.exists());
}

#[test]
fn registry_lock_serializes_concurrent_updates() {
    let tmp = tempfile::tempdir().unwrap();
    let env = test_env(tmp.path());
    let cfg = Config::parse("");
    let protected = cfg.protected_paths(&env);
    let state_dir = paths(&env).state;
    let ws_root = tmp.path().join("ws/.sessiontower/handoff");
    let mut handles = Vec::new();
    for i in 0..4u16 {
        let state_dir = state_dir.clone();
        let ws_root = ws_root.clone();
        let protected = protected.clone();
        handles.push(std::thread::spawn(move || {
            let id = format!("20261230-020202-codex-cc{i:06}-{i:04x}");
            let (_, entry) =
                write_fake_bundle(&ws_root, &id, "workspace", 1_800_000_000_000 + i64::from(i));
            HandoffRegistry::record(&state_dir, entry, &protected).unwrap();
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
    let reg = HandoffRegistry::read_only(&state_dir).unwrap();
    assert_eq!(reg.bundles.len(), 4);
}

#[test]
fn write_target_guard_rejects_missing_parent_traversal_and_symlinks() {
    let tmp = tempfile::tempdir().unwrap();
    let env = test_env(tmp.path());
    let cfg = Config::parse("");
    let protected = cfg.protected_paths(&env);
    let ws = tmp.path().join("workspace");
    fs::create_dir_all(&ws).unwrap();

    // Traverse out of a missing subdir into the protected .claude directory.
    let traversal = env
        .home
        .join("missing_sub")
        .join("..")
        .join(".claude")
        .join("export.md");
    assert!(ensure_safe_write_target(&traversal, &protected).is_err());

    // Symlink check when the OS allows creating symlinks without elevation.
    let target_dir = tmp.path().join("real_target");
    fs::create_dir_all(&target_dir).unwrap();
    let link_dir = ws.join("sym_dir");
    #[cfg(unix)]
    let made_link = std::os::unix::fs::symlink(&target_dir, &link_dir).is_ok();
    #[cfg(windows)]
    let made_link = std::os::windows::fs::symlink_dir(&target_dir, &link_dir).is_ok();
    if made_link {
        let through_missing_then_link = ws
            .join("missing")
            .join("..")
            .join("sym_dir")
            .join("export.md");
        assert!(ensure_safe_write_target(&through_missing_then_link, &protected).is_err());

        // Regression test for macOS /var -> /private/var and Windows 8.3 RUNNER~1 -> runneradmin
        // when protected subpaths (such as .claude) do not yet exist on disk.
        let alias_protected = vec![link_dir.join(".claude")];
        assert!(
            ensure_safe_write_target(&target_dir.join(".claude/export.md"), &alias_protected)
                .is_err()
        );
    }
}

#[test]
fn transient_io_error_does_not_create_corrupt_backup_while_bad_version_does() {
    let tmp = tempfile::tempdir().unwrap();
    let env = test_env(tmp.path());
    let cfg = Config::parse("");
    let protected = cfg.protected_paths(&env);

    // Directory at registry path simulates a transient I/O read failure.
    let state_io = tmp.path().join("state_io");
    fs::create_dir_all(state_io.join(REGISTRY_FILE)).unwrap();
    assert!(
        HandoffRegistry::load_and_recover(&state_io, &[], &protected, 1_800_000_000_000).is_err()
    );
    let io_backups = fs::read_dir(&state_io)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("handoff-registry.corrupt-")
        })
        .count();
    assert_eq!(io_backups, 0);

    // Unsupported schema version IS corruption and must produce a backup.
    let state_ver = tmp.path().join("state_ver");
    fs::create_dir_all(&state_ver).unwrap();
    fs::write(
        state_ver.join(REGISTRY_FILE),
        r#"{"version":2,"bundles":[]}"#,
    )
    .unwrap();
    let (reg, backups, warned) =
        HandoffRegistry::load_and_recover(&state_ver, &[], &protected, 1_800_000_000_001).unwrap();
    assert_eq!(backups, 1);
    assert!(warned);
    assert_eq!(reg.version, 1);
    assert!(reg.bundles.is_empty());
}

#[test]
fn rollback_removes_verified_bundle_and_keeps_modified_bundle() {
    let tmp = tempfile::tempdir().unwrap();
    let env = test_env(tmp.path());
    let cfg = Config::parse("");
    let protected = cfg.protected_paths(&env);
    let ws_root = tmp.path().join("ws/.sessiontower/handoff");

    let (clean_dir, clean_entry) = write_fake_bundle(
        &ws_root,
        "20261230-030303-claude-rb000001-0001",
        "workspace",
        1_800_000_000_000,
    );
    assert_eq!(
        remove_verified_bundle(&clean_entry, &protected),
        DeleteOutcome::Removed
    );
    assert!(!clean_dir.exists());

    let (dirty_dir, dirty_entry) = write_fake_bundle(
        &ws_root,
        "20261230-030304-claude-rb000002-0002",
        "workspace",
        1_800_000_000_000,
    );
    fs::write(dirty_dir.join(TRANSCRIPT_FILE), "tampered").unwrap();
    assert_eq!(
        remove_verified_bundle(&dirty_entry, &protected),
        DeleteOutcome::SkippedUnverified
    );
    assert!(dirty_dir.join(BUNDLE_META_FILE).exists());
}

// ---------------------------------------------------------------- US1 (T009) ---

fn make_session_with_cwd(
    agent: sessiontower_core::model::AgentId,
    id: &str,
    title: &str,
    cwd: Option<&Path>,
) -> sessiontower_core::model::Session {
    let mut s = sessiontower_core::model::Session::new(agent, id, "unused.jsonl").unwrap();
    s.set_title(title).unwrap();
    s.cwd = cwd.map(Path::to_path_buf);
    s.first_at = Some(1_798_600_000_000);
    s.last_at = Some(1_798_603_600_000);
    s
}

#[test]
fn us1_bundle_brief_budget_opening_goal_and_metadata_ladder() {
    use sessiontower_core::handoff::{
        BRIEF_CAP, HandoffOptions, HandoffSlice, build_handoff_brief,
    };
    use sessiontower_core::mask::Masker;
    use sessiontower_core::model::{AgentId, Role, Turn};

    let masker = Masker::new(&[]).unwrap();
    let long_title = format!("{} {}", "T".repeat(120), "end");
    let long_folder = format!("/{}", "segment/".repeat(40));
    let session = make_session_with_cwd(
        AgentId::Codex,
        "019b2c4e-1234-5678-9abc-def012345678",
        &long_title,
        Some(Path::new(&long_folder)),
    );

    // Assistant-first session so Turn #U1 == Turn #2.
    let mut turns = vec![Turn {
        role: Role::Assistant,
        at: Some(1_798_600_000_000),
        text: "Welcome".into(),
    }];
    turns.push(Turn {
        role: Role::User,
        at: Some(1_798_600_001_000),
        text: "ORIGINAL OPENING GOAL for auth redirect".into(),
    });
    for i in 0..20 {
        turns.push(Turn {
            role: Role::Assistant,
            at: Some(1_798_600_002_000 + i * 1000),
            text: format!("Reply {i} {}", "x".repeat(1500)),
        });
    }

    // Smart brief drops Turn #2, so ## Opening goal MUST appear with Turn #2.
    let smart = build_handoff_brief(&session, &turns, &masker, &HandoffOptions::default(), 8);
    assert!(smart.chars <= BRIEF_CAP, "{}", smart.chars);
    assert_eq!(smart.text.chars().count(), smart.chars);
    assert!(smart.text.starts_with("# sessiontower handoff brief v1\n"));
    assert!(smart.text.contains("## Opening goal\nTurn #2 (user"));
    assert!(
        smart
            .text
            .contains("ORIGINAL OPENING GOAL for auth redirect")
    );
    assert!(smart.text.contains("## How to continue\n"));

    // Full slice clipped by 24,000 chars drops Turn #2, so ## Opening goal MUST be reinstated.
    let full_opts = HandoffOptions {
        slice: HandoffSlice::Full,
        ..Default::default()
    };
    let full = build_handoff_brief(&session, &turns, &masker, &full_opts, 8);
    assert!(full.chars <= BRIEF_CAP);
    assert!(full.text.contains("## Opening goal\nTurn #2 (user"));
    assert!(full.omitted_older_turns > 0);

    // Clamped FromTurn (N > M) emits exact header line.
    let clamped_opts = HandoffOptions {
        slice: HandoffSlice::FromTurn(999),
        ..Default::default()
    };
    let clamped = build_handoff_brief(&session, &turns, &masker, &clamped_opts, 8);
    assert!(
        clamped
            .text
            .contains("slice: from_turn 999 (clamped to Turn #22 of 22)\n"),
        "{}",
        clamped.text
    );

    // Short session where Turn #U1 stays present untruncated omits ## Opening goal.
    let short_turns = vec![
        Turn {
            role: Role::User,
            at: None,
            text: "Short goal".into(),
        },
        Turn {
            role: Role::Assistant,
            at: None,
            text: "Short reply".into(),
        },
    ];
    let short = build_handoff_brief(
        &session,
        &short_turns,
        &masker,
        &HandoffOptions::default(),
        8,
    );
    assert!(!short.text.contains("## Opening goal\n"));
}

#[test]
fn us1_footprint_allowlist_and_per_artifact_secret_counting() {
    use sessiontower_core::handoff::{
        FootprintKind, HandoffOptions, build_handoff_brief, collect_footprints,
        render_handoff_transcript,
    };
    use sessiontower_core::mask::Masker;
    use sessiontower_core::model::{AgentId, Role, Turn};

    let key = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";
    let custom_tok = "MockTok123456";
    let masker = Masker::new(&[r"MockTok[0-9]+".into()]).unwrap();
    let session = make_session_with_cwd(
        AgentId::Claude,
        "1f3a9c2b-0000-0000-0000-000000000000",
        "Tool audit",
        Some(Path::new("/repo")),
    );
    let turns = vec![
        Turn {
            role: Role::User,
            at: None,
            text: format!("Use {custom_tok}"),
        },
        Turn {
            role: Role::Tool,
            at: None,
            text: format!("Bash: curl -H 'Authorization: Bearer {key}'"),
        },
        Turn {
            role: Role::Tool,
            at: None,
            text: "grep: AuthGuard".into(),
        },
        Turn {
            role: Role::Tool,
            at: None,
            text: "glob: src/**/*.rs".into(),
        },
        Turn {
            role: Role::Tool,
            at: None,
            text: "ls: src/".into(),
        },
        Turn {
            role: Role::Tool,
            at: None,
            text: "ask_question: which option?".into(),
        },
        Turn {
            role: Role::Tool,
            at: None,
            text: "Read".into(),
        },
        Turn {
            role: Role::Tool,
            at: None,
            text: "custom_unknown_tool: foo".into(),
        },
        Turn {
            role: Role::Assistant,
            at: None,
            text: "Done".into(),
        },
    ];
    let (fps, omitted) = collect_footprints(&turns, &masker);
    assert_eq!(omitted, 0);
    assert_eq!(fps.len(), 4);
    assert!(
        fps.iter()
            .any(|f| f.kind == FootprintKind::Command && !f.label.contains("ghp_"))
    );
    assert!(
        fps.iter()
            .any(|f| f.kind == FootprintKind::File && f.label.starts_with("grep:"))
    );
    assert!(
        fps.iter()
            .any(|f| f.kind == FootprintKind::File && f.label.starts_with("glob:"))
    );
    assert!(
        fps.iter()
            .any(|f| f.kind == FootprintKind::File && f.label.starts_with("ls:"))
    );
    assert!(!fps.iter().any(|f| f.label.contains("ask_question")));
    assert!(!fps.iter().any(|f| f.label.contains("custom_unknown_tool")));

    // Steering note secret lives ONLY in BRIEF.md, never in TRANSCRIPT.md count.
    let opts = HandoffOptions {
        note: Some(format!("Rotate {key}")),
        ..Default::default()
    };
    let brief = build_handoff_brief(&session, &turns, &masker, &opts, 8);
    let (transcript, t_masked) = render_handoff_transcript(&session, &turns, &masker);
    assert!(!brief.text.contains(key));
    assert!(!brief.text.contains(custom_tok));
    assert!(!transcript.contains(key));
    assert!(!transcript.contains(custom_tok));
    assert!(transcript.contains("- ask_question: which option?"));
    assert!(transcript.contains("- custom_unknown_tool: foo"));
    assert_eq!(t_masked, 2, "transcript counts only transcript secrets");
    assert!(
        brief.masked_secrets > t_masked,
        "brief also includes note secret"
    );
}

#[test]
fn us1_git_exclude_standard_nested_worktree_submodule_negation_and_symlink_stop() {
    use sessiontower_core::handoff::{ensure_git_exclude, resolve_git_exclude_path};

    let tmp = tempfile::tempdir().unwrap();
    let protected = Vec::new();

    // 1. Standard repo + nested packages/web/
    let repo = tmp.path().join("repo");
    let nested = repo.join("packages/web");
    fs::create_dir_all(&nested).unwrap();
    let status = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(&repo)
        .status()
        .unwrap();
    assert!(status.success());

    let resolved = resolve_git_exclude_path(&nested).unwrap().unwrap();
    let git_reported = std::process::Command::new("git")
        .args([
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            "info/exclude",
        ])
        .current_dir(&nested)
        .output()
        .unwrap();
    assert!(git_reported.status.success());
    let git_path = PathBuf::from(String::from_utf8_lossy(&git_reported.stdout).trim());
    assert_eq!(
        fs::canonicalize(&resolved).unwrap(),
        fs::canonicalize(&git_path).unwrap()
    );

    let out = ensure_git_exclude(&nested, &protected);
    assert!(out.updated, "{out:?}");
    let check = std::process::Command::new("git")
        .args(["check-ignore", "-q", ".sessiontower/"])
        .current_dir(&nested)
        .status()
        .unwrap();
    assert!(check.success());
    // Idempotent second call.
    let out2 = ensure_git_exclude(&nested, &protected);
    assert!(!out2.updated, "already excluded");

    // 2. Broad parent .gitignore negation fallback (`!*`)
    let neg_repo = tmp.path().join("neg_repo");
    fs::create_dir_all(neg_repo.join(".git/info")).unwrap();
    fs::write(neg_repo.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    fs::write(neg_repo.join(".git/config"), "[core]\n").unwrap();
    fs::write(neg_repo.join(".gitignore"), "!*\n").unwrap();
    let neg_out = ensure_git_exclude(&neg_repo, &protected);
    assert!(!neg_out.updated);
    assert!(neg_out.warning.is_some());

    // 3. Linked worktree (<wt_gitdir>/gitdir back-link + commondir)
    let wt_dir = tmp.path().join("linked_wt");
    fs::create_dir_all(&wt_dir).unwrap();
    let wt_git = repo.join(".git/worktrees/wt1");
    fs::create_dir_all(&wt_git).unwrap();
    fs::write(wt_git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    fs::write(wt_git.join("commondir"), "../..\n").unwrap();
    fs::write(
        wt_git.join("gitdir"),
        format!("{}\n", wt_dir.join(".git").display()),
    )
    .unwrap();
    fs::write(
        wt_dir.join(".git"),
        format!("gitdir: {}\n", wt_git.display()),
    )
    .unwrap();
    let wt_exc = resolve_git_exclude_path(&wt_dir).unwrap().unwrap();
    assert_eq!(
        fs::canonicalize(&wt_exc).unwrap(),
        fs::canonicalize(repo.join(".git/info/exclude")).unwrap()
    );

    // 4. External unrelated gitdir refused.
    let bad_wt = tmp.path().join("bad_wt");
    fs::create_dir_all(&bad_wt).unwrap();
    let fake_git = tmp.path().join("fake_git");
    fs::create_dir_all(fake_git.join("info")).unwrap();
    fs::write(fake_git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    fs::write(fake_git.join("config"), "[core]\n").unwrap();
    fs::write(
        bad_wt.join(".git"),
        format!("gitdir: {}\n", fake_git.display()),
    )
    .unwrap();
    assert!(resolve_git_exclude_path(&bad_wt).is_err());

    // 5. Broken .git inside superproject MUST stop and never climb to parent .git.
    let broken_sub = repo.join("broken_sub");
    fs::create_dir_all(&broken_sub).unwrap();
    fs::write(broken_sub.join(".git"), "gitdir: /nonexistent/dir\n").unwrap();
    assert!(resolve_git_exclude_path(&broken_sub).is_err());

    // 6. Hardlink info/exclude refused.
    let hl_repo = tmp.path().join("hl_repo");
    fs::create_dir_all(hl_repo.join(".git/info")).unwrap();
    fs::write(hl_repo.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    fs::write(hl_repo.join(".git/config"), "[core]\n").unwrap();
    let exc_file = hl_repo.join(".git/info/exclude");
    fs::write(&exc_file, "").unwrap();
    let other_link = tmp.path().join("other_link");
    if fs::hard_link(&exc_file, &other_link).is_ok() {
        let hl_out = ensure_git_exclude(&hl_repo, &protected);
        assert!(!hl_out.updated);
        assert!(hl_out.warning.is_some());
    }
}

#[test]
fn us1_stage_bundle_220_turns_and_missing_cwd_decouples_to_user_temp() {
    use sessiontower_core::handoff::{
        HandoffOptions, StagingMode, bundle_registry_entry, stage_bundle,
    };
    use sessiontower_core::mask::Masker;
    use sessiontower_core::model::{AgentId, Role, Turn};

    let tmp = tempfile::tempdir().unwrap();
    let env = test_env(tmp.path());
    let cfg = Config::parse("");
    let protected = cfg.protected_paths(&env);
    let state_dir = paths(&env).state;
    let masker = Masker::new(&[]).unwrap();

    // Workspace repo with 220 turns.
    let repo = tmp.path().join("repo");
    fs::create_dir_all(&repo).unwrap();
    std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(&repo)
        .status()
        .unwrap();
    let session = make_session_with_cwd(
        AgentId::Claude,
        "1f3a9c2b-1111-2222-3333-444455556666",
        "Large session",
        Some(&repo),
    );
    let mut turns = Vec::new();
    for i in 0..110 {
        turns.push(Turn {
            role: Role::User,
            at: Some(1_798_600_000_000 + i * 2000),
            text: format!("User turn {i} {}", "u".repeat(500)),
        });
        turns.push(Turn {
            role: Role::Assistant,
            at: Some(1_798_600_001_000 + i * 2000),
            text: format!("Assistant turn {i} {}", "a".repeat(500)),
        });
    }
    let opts = HandoffOptions {
        note: Some("Continue cleanly".into()),
        ..Default::default()
    };
    let bundle = stage_bundle(
        &session,
        &turns,
        &masker,
        &opts,
        8,
        &repo,
        false,
        &env,
        &state_dir,
        &protected,
        1_798_603_921_000,
    );
    assert_eq!(bundle.staging, StagingMode::Workspace);
    assert!(bundle.git_exclude_updated);
    let bdir = bundle.bundle_dir.as_ref().unwrap();
    assert!(bdir.join(BRIEF_FILE).is_file());
    assert!(bdir.join(TRANSCRIPT_FILE).is_file());
    assert!(bdir.join(BUNDLE_META_FILE).is_file());
    assert!(bundle_registry_entry(&bundle).is_some());
    assert!(bundle.brief.chars <= 24_000);
    let status = std::process::Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(&repo)
        .output()
        .unwrap();
    assert!(
        status.stdout.is_empty(),
        "dirty git status: {}",
        String::from_utf8_lossy(&status.stdout)
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(bdir).unwrap().permissions().mode() & 0o077, 0);
        assert_eq!(
            fs::metadata(bdir.join(BRIEF_FILE))
                .unwrap()
                .permissions()
                .mode()
                & 0o077,
            0
        );
    }

    // Missing session.cwd falls back to UserTemp, never creating $HOME/.sessiontower/.
    let home = env.home.clone();
    let missing_session = make_session_with_cwd(
        AgentId::Codex,
        "2a3b4c5d-0000-0000-0000-000000000000",
        "Missing cwd",
        None,
    );
    let fb = stage_bundle(
        &missing_session,
        &turns[..4],
        &masker,
        &HandoffOptions::default(),
        8,
        &home,
        true,
        &env,
        &state_dir,
        &protected,
        1_798_603_922_000,
    );
    assert_eq!(fb.staging, StagingMode::UserTemp);
    assert!(!home.join(".sessiontower").exists());
    // Clean up test temp bundle.
    if let Some(entry) = bundle_registry_entry(&fb) {
        let _ = remove_verified_bundle(&entry, &protected);
    }
}

#[cfg(windows)]
#[test]
fn windows_acl_allows_sandbox_inheritance_and_rejects_shared_dirs() {
    use sessiontower_core::handoff::{
        HandoffOptions, StagingMode, bundle_registry_entry, stage_bundle, write_export_file,
    };
    use sessiontower_core::mask::Masker;
    use sessiontower_core::model::{AgentId, Role, Turn};

    let tmp = tempfile::tempdir().unwrap();
    let env = test_env(tmp.path());
    let cfg = Config::parse("");
    let protected = cfg.protected_paths(&env);
    let state_dir = paths(&env).state;
    let masker = Masker::new(&[]).unwrap();

    // 1. Normal private workspace keeps inherited ACL (not D:P protected) so Windows sandbox
    // capability SIDs stamped onto the workspace propagate into BRIEF.md.
    let repo = tmp.path().join("private_repo");
    fs::create_dir_all(&repo).unwrap();
    let grant_cap = std::process::Command::new("icacls")
        .arg(&repo)
        .args(["/grant", "*S-1-15-2-1:(OI)(CI)(RX)"])
        .output()
        .unwrap();
    assert!(
        grant_cap.status.success(),
        "icacls /grant S-1-15-2-1 failed: {}",
        String::from_utf8_lossy(&grant_cap.stderr)
    );
    let session = make_session_with_cwd(
        AgentId::Claude,
        "aaaa1111-2222-4333-8444-555555555555",
        "Win ACL",
        Some(&repo),
    );
    let turns = vec![
        Turn {
            role: Role::User,
            at: None,
            text: "Test ACL".into(),
        },
        Turn {
            role: Role::Assistant,
            at: None,
            text: "Done".into(),
        },
    ];
    let bundle = stage_bundle(
        &session,
        &turns,
        &masker,
        &HandoffOptions::default(),
        8,
        &repo,
        false,
        &env,
        &state_dir,
        &protected,
        1_798_604_000_000,
    );
    assert_eq!(bundle.staging, StagingMode::Workspace, "{bundle:?}");
    let brief_path = bundle.brief_path.as_ref().unwrap();
    let brief_acl = std::process::Command::new("icacls")
        .arg(brief_path)
        .output()
        .unwrap();
    assert!(brief_acl.status.success());
    let brief_acl_text = String::from_utf8_lossy(&brief_acl.stdout);
    assert!(
        brief_acl_text.contains("(I)"),
        "BRIEF.md must inherit workspace ACLs (not SE_DACL_PROTECTED): {brief_acl_text}"
    );
    if let Some(entry) = bundle_registry_entry(&bundle) {
        let _ = remove_verified_bundle(&entry, &protected);
    }

    // 2. Shared directory granting Everyone (S-1-1-0) read/execute MUST refuse Workspace staging
    // and fall back to UserTemp, while explicit write_export_file protects out.md with D:P.
    let shared_repo = tmp.path().join("shared_repo");
    fs::create_dir_all(&shared_repo).unwrap();
    let grant = std::process::Command::new("icacls")
        .arg(&shared_repo)
        .args(["/grant", "*S-1-1-0:(OI)(CI)(RX)"])
        .output()
        .unwrap();
    assert!(
        grant.status.success(),
        "icacls /grant failed: {}",
        String::from_utf8_lossy(&grant.stderr)
    );
    let shared_acl = std::process::Command::new("icacls")
        .arg(&shared_repo)
        .output()
        .unwrap();
    let shared_acl_lower = String::from_utf8_lossy(&shared_acl.stdout).to_ascii_lowercase();
    let grant_applied =
        shared_acl_lower.contains("everyone") || shared_acl_lower.contains("s-1-1-0");
    if grant_applied {
        let fb = stage_bundle(
            &session,
            &turns,
            &masker,
            &HandoffOptions::default(),
            8,
            &shared_repo,
            false,
            &env,
            &state_dir,
            &protected,
            1_798_604_001_000,
        );
        assert_eq!(fb.staging, StagingMode::UserTemp, "{fb:?}");
        assert!(
            !shared_repo.join(".sessiontower").exists(),
            "shared workspace must not get .sessiontower/"
        );
        if let Some(entry) = bundle_registry_entry(&fb) {
            let _ = remove_verified_bundle(&entry, &protected);
        }

        let out_file = shared_repo.join("out.md");
        write_export_file(&out_file, "# export\n", &protected).unwrap();
        let out_acl = std::process::Command::new("icacls")
            .arg(&out_file)
            .output()
            .unwrap();
        assert!(out_acl.status.success());
        let out_acl_text = String::from_utf8_lossy(&out_acl.stdout);
        let lower = out_acl_text.to_ascii_lowercase();
        assert!(
            !lower.contains("everyone") && !lower.contains("s-1-1-0"),
            "explicit export in shared dir must strip Everyone via D:P: {out_acl_text}"
        );
    } else {
        eprintln!(
            "note: host sandbox dropped icacls Everyone grant; SID policy unit test covers rejection"
        );
    }
}
