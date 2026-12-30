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
