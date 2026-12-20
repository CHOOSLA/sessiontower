//! T027: the Antigravity summary snapshot (data-model "Antigravity summary snapshot",
//! research R5 "Read-only access").

use rusqlite::Connection;
use sessiontower_core::adapters::Adapter;
use sessiontower_core::adapters::agy::{Agy, refresh_snapshot, refresh_snapshot_with};
use std::cell::Cell;
use std::io::{Seek, SeekFrom, Write};
use std::{collections::BTreeMap, fs, path::Path, time::SystemTime};

const DB: &str = "conversation_summaries.db";

fn source_files(dir: &Path) -> BTreeMap<String, (Vec<u8>, SystemTime)> {
    fs::read_dir(dir)
        .unwrap()
        .map(|item| {
            let item = item.unwrap();
            (
                item.file_name().into_string().unwrap(),
                (
                    fs::read(item.path()).unwrap(),
                    item.metadata().unwrap().modified().unwrap(),
                ),
            )
        })
        .collect()
}

fn generations(cache: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(cache.join("agy-summaries"))
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().into_string().unwrap())
                .filter(|n| n != "source.json")
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

fn manifest(cache: &Path) -> Vec<u8> {
    fs::read(cache.join("agy-summaries/source.json")).unwrap()
}

/// A summary DB without WAL holding one row titled `title`.
fn plain_db(home: &Path, title: &str) {
    let con = Connection::open(home.join(DB)).unwrap();
    con.execute_batch(
        "CREATE TABLE IF NOT EXISTS conversation_summaries
             (conversation_id TEXT PRIMARY KEY, title TEXT);",
    )
    .unwrap();
    con.execute(
        "INSERT OR REPLACE INTO conversation_summaries VALUES ('row', ?1)",
        [title],
    )
    .unwrap();
}

/// Refreshes with a copy function that counts its calls.
fn counted(home: &Path, cache: &Path) -> (Option<String>, bool, u32) {
    let calls = Cell::new(0);
    let (rows, warned) = refresh_snapshot_with(home, cache, |from, to| {
        calls.set(calls.get() + 1);
        fs::copy(from, to)
    });
    let title = rows.and_then(|r| r.titles.get("row").cloned());
    (title, warned, calls.get())
}

#[test]
fn snapshot_reads_wal_and_leaves_the_source_untouched() {
    let home = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    let con = Connection::open(home.path().join(DB)).unwrap();
    let mode: String = con
        .query_row("PRAGMA journal_mode=WAL", [], |row| row.get(0))
        .unwrap();
    assert_eq!(mode, "wal");
    con.execute_batch(
        "PRAGMA wal_autocheckpoint=0;
        CREATE TABLE conversation_summaries (conversation_id TEXT PRIMARY KEY, title TEXT);
        INSERT INTO conversation_summaries VALUES ('test', 'From WAL');",
    )
    .unwrap();
    let before = source_files(home.path());
    assert!(before.contains_key(&format!("{DB}-wal")) && before.contains_key(&format!("{DB}-shm")));

    let (rows, warning) = refresh_snapshot(home.path(), cache.path());
    assert!(!warning);
    assert_eq!(rows.unwrap().titles["test"], "From WAL");
    // Same files, same bytes, same mtimes, nothing new beside them.
    assert_eq!(source_files(home.path()), before);
    drop(con);
}

#[test]
fn unchanged_source_is_not_copied_again() {
    let home = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    plain_db(home.path(), "first");
    assert_eq!(
        counted(home.path(), cache.path()),
        (Some("first".into()), false, 1)
    );
    let published = manifest(cache.path());
    assert_eq!(
        counted(home.path(), cache.path()),
        (Some("first".into()), false, 0)
    );
    assert_eq!(manifest(cache.path()), published);
    assert_eq!(generations(cache.path()).len(), 1);

    // A real change is picked up and the old generation retired.
    plain_db(home.path(), "second");
    assert_eq!(
        counted(home.path(), cache.path()),
        (Some("second".into()), false, 1)
    );
    assert_eq!(generations(cache.path()).len(), 1);
}

#[test]
fn source_changing_during_every_copy_keeps_the_previous_snapshot() {
    let home = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    plain_db(home.path(), "previous");
    assert!(!refresh_snapshot(home.path(), cache.path()).1);
    let published = manifest(cache.path());
    let kept = generations(cache.path());

    // If any of these copies were published, the title would read "next".
    plain_db(home.path(), "next");
    let source = home.path().join(DB);
    let mut writer = fs::OpenOptions::new().append(true).open(&source).unwrap();
    let mut calls = 0;
    let (rows, warned) = refresh_snapshot_with(home.path(), cache.path(), |from, to| {
        let copied = fs::copy(from, to)?;
        writer.write_all(b"1")?;
        calls += 1;
        Ok(copied)
    });
    assert_eq!(calls, 3, "three tries");
    assert!(warned);
    assert_eq!(rows.unwrap().titles["row"], "previous");
    assert_eq!(manifest(cache.path()), published);
    assert_eq!(
        generations(cache.path()),
        kept,
        "no staging folder left behind"
    );
}

#[test]
fn copy_failing_quick_check_keeps_the_previous_snapshot_with_a_warning() {
    let home = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    let con = Connection::open(home.path().join(DB)).unwrap();
    con.execute_batch(
        "PRAGMA page_size=4096;
        CREATE TABLE conversation_summaries (conversation_id TEXT PRIMARY KEY, title TEXT);",
    )
    .unwrap();
    for i in 0..400 {
        con.execute(
            "INSERT INTO conversation_summaries VALUES (?1, ?2)",
            (format!("id-{i}"), "x".repeat(200)),
        )
        .unwrap();
    }
    con.execute(
        "INSERT INTO conversation_summaries VALUES ('row', 'previous')",
        [],
    )
    .unwrap();
    drop(con);
    assert!(Agy.side(home.path(), cache.path()).warnings == 0);
    let published = manifest(cache.path());
    let kept = generations(cache.path());

    // Keep the header valid and break a b-tree page in the middle of the file.
    let source = home.path().join(DB);
    let mut file = fs::OpenOptions::new().write(true).open(&source).unwrap();
    let page: u64 = 4096;
    file.seek(SeekFrom::Start(page * 3)).unwrap();
    file.write_all(&[0xA5; 4096]).unwrap();
    drop(file);
    let probe = tempfile::tempdir().unwrap();
    fs::copy(&source, probe.path().join(DB)).unwrap();
    let check: Result<String, _> =
        Connection::open(probe.path().join(DB))
            .unwrap()
            .query_row("PRAGMA quick_check", [], |r| r.get(0));
    assert!(
        !matches!(check.as_deref(), Ok("ok")),
        "page must be corrupt"
    );

    let side = Agy.side(home.path(), cache.path());
    assert_eq!(side.warnings, 1);
    assert_eq!(side.titles_fallback["row"], "previous");
    assert_eq!(manifest(cache.path()), published);
    assert_eq!(generations(cache.path()), kept);
}

#[test]
fn leftover_generations_and_staging_folders_are_removed() {
    let home = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    plain_db(home.path(), "kept");
    assert!(!refresh_snapshot(home.path(), cache.path()).1);
    let kept = generations(cache.path());
    let dir = cache.path().join("agy-summaries");
    fs::create_dir_all(dir.join("staging-crashed/x")).unwrap();
    fs::create_dir_all(dir.join("snapshot-orphan")).unwrap();
    fs::write(dir.join("snapshot-orphan").join(DB), b"old").unwrap();
    // A damaged lock file does not matter: the lock is the OS file lock, not its content.
    fs::write(cache.path().join("agy-summaries.lock"), b"garbage").unwrap();

    let (rows, warned) = refresh_snapshot(home.path(), cache.path());
    assert!(!warned);
    assert_eq!(rows.unwrap().titles["row"], "kept");
    assert_eq!(generations(cache.path()), kept);
}

#[test]
fn concurrent_launchers_publish_one_generation() {
    let home = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    plain_db(home.path(), "shared");
    let results: Vec<_> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..4)
            .map(|_| s.spawn(|| refresh_snapshot(home.path(), cache.path())))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for (rows, warned) in results {
        assert!(!warned);
        assert_eq!(rows.unwrap().titles["row"], "shared");
    }
    assert_eq!(generations(cache.path()).len(), 1);
}

#[test]
fn snapshot_is_deleted_when_the_source_is_gone_or_the_home_changes() {
    let home = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    plain_db(home.path(), "gone");
    assert!(!refresh_snapshot(home.path(), cache.path()).1);

    // Configured home moved to a folder without a summary DB.
    let other = tempfile::tempdir().unwrap();
    assert_eq!(refresh_snapshot(other.path(), cache.path()), (None, false));
    assert!(!cache.path().join("agy-summaries").exists());

    assert!(!refresh_snapshot(home.path(), cache.path()).1);
    fs::remove_file(home.path().join(DB)).unwrap();
    assert_eq!(refresh_snapshot(home.path(), cache.path()), (None, false));
    assert!(!cache.path().join("agy-summaries").exists());
}
