use relay_core::{
    config::{Config, Env, Os},
    index::{INDEX_FILE, Index},
    model::AgentId,
};
use std::{fs, io::Write, path::Path};

const ID: &str = "00000000-0000-4000-8000-000000000001";

fn row(text: &str, day: u8) -> String {
    let value = serde_json::json!({
        "type": "user", "message": {"content": text},
        "timestamp": format!("2026-12-{day:02}T01:00:00Z")
    });
    format!("{value}\n")
}

fn claude(root: &Path) -> relay_core::model::AgentSpec {
    Config::parse("")
        .agents(&Env::new(root, Os::Linux))
        .into_iter()
        .find(|agent| agent.id == AgentId::Claude)
        .unwrap()
}

fn project(home: &Path, slug: &str, text: &str) -> std::path::PathBuf {
    let path = home.join("projects").join(slug).join(format!("{ID}.jsonl"));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, text).unwrap();
    path
}

#[test]
fn warm_index_resumes_at_last_complete_record_and_picks_up_replacements() {
    let tmp = tempfile::tempdir().unwrap();
    let agent = claude(tmp.path());
    let cache = tmp.path().join("cache");
    let pending = row("second", 2);
    let split = pending.len() / 2;
    let transcript = project(
        &agent.home,
        "original",
        &(row("first", 1) + &pending[..split]),
    );

    let mut index = Index::load(&cache);
    assert_eq!(
        index.refresh(std::slice::from_ref(&agent), &cache).sessions[0].user_texts,
        ["first"]
    );
    index.save(&cache).unwrap();
    let mut index = Index::load(&cache);
    assert_eq!(index.sessions()[0].user_texts, ["first"]);

    fs::OpenOptions::new()
        .append(true)
        .open(&transcript)
        .unwrap()
        .write_all(&pending.as_bytes()[split..])
        .unwrap();
    assert_eq!(
        index.refresh(std::slice::from_ref(&agent), &cache).sessions[0].user_texts,
        ["first", "second"]
    );

    let replacement = "new content ".repeat(30).trim_end().to_owned();
    fs::write(&transcript, row(&replacement, 3)).unwrap();
    assert_eq!(
        index.refresh(std::slice::from_ref(&agent), &cache).sessions[0].user_texts,
        [replacement]
    );
    fs::remove_file(transcript).unwrap();
    assert!(index.refresh(&[agent], &cache).sessions.is_empty());
}

#[test]
fn duplicates_choose_the_longest_prefix_or_the_last_spoken_to() {
    let tmp = tempfile::tempdir().unwrap();
    let agent = claude(tmp.path());
    let cache = tmp.path().join("cache");
    let first = row("first", 1);
    let short = project(&agent.home, "short", &first);
    let long = project(&agent.home, "long", &(first + &row("more", 2)));
    let mut index = Index::load(&cache);
    let report = index.refresh(std::slice::from_ref(&agent), &cache);
    assert_eq!(report.sessions.len(), 1);
    assert_eq!(report.sessions[0].transcript, long);
    assert!(!report.sessions[0].diverged);

    fs::write(&short, row("branch", 3)).unwrap();
    let report = index.refresh(&[agent], &cache);
    assert_eq!(report.sessions.len(), 1);
    assert_eq!(report.sessions[0].transcript, short);
    assert!(report.sessions[0].diverged);
    assert!(index.sessions_for(&[]).is_empty());
}

/// Comparing copies reads the whole shorter one, so the result is kept while neither changes.
#[test]
fn copies_are_compared_again_only_when_one_changes() {
    let tmp = tempfile::tempdir().unwrap();
    let agent = claude(tmp.path());
    let cache = tmp.path().join("cache");
    let first = row("aaaa", 1);
    let short = project(&agent.home, "short", &first);
    project(&agent.home, "long", &(first + &row("more", 2)));
    let mut index = Index::load(&cache);
    let diverged = |index: &mut Index| {
        index.refresh(std::slice::from_ref(&agent), &cache).sessions[0].diverged
    };
    assert!(!diverged(&mut index));
    index.save(&cache).unwrap();
    let mut index = Index::load(&cache);

    // Other bytes with the same size and time: the kept result stands, as the scan's does.
    let before = fs::metadata(&short).unwrap().modified().unwrap();
    fs::write(&short, row("bbbb", 1)).unwrap();
    let set_time = |time| {
        let file = fs::OpenOptions::new().write(true).open(&short).unwrap();
        file.set_modified(time).unwrap();
    };
    set_time(before);
    assert!(!diverged(&mut index));
    set_time(before + std::time::Duration::from_secs(1));
    assert!(diverged(&mut index));
}

#[test]
fn truncated_and_same_size_rewrites_are_parsed_again() {
    let tmp = tempfile::tempdir().unwrap();
    let agent = claude(tmp.path());
    let cache = tmp.path().join("cache");
    let transcript = project(&agent.home, "p", &(row("aaaa", 1) + &row("more", 2)));
    let mut index = Index::load(&cache);
    let texts = |index: &mut Index| {
        index.refresh(std::slice::from_ref(&agent), &cache).sessions[0]
            .user_texts
            .clone()
    };
    assert_eq!(texts(&mut index), ["aaaa", "more"]);

    fs::write(&transcript, row("aaaa", 1)).unwrap();
    assert_eq!(texts(&mut index), ["aaaa"]);

    // Same size, different bytes: only the modification time tells them apart.
    let file = fs::OpenOptions::new()
        .write(true)
        .open(&transcript)
        .unwrap();
    let before = file.metadata().unwrap().modified().unwrap();
    drop(file);
    fs::write(&transcript, row("bbbb", 1)).unwrap();
    let file = fs::OpenOptions::new()
        .write(true)
        .open(&transcript)
        .unwrap();
    file.set_modified(before + std::time::Duration::from_secs(1))
        .unwrap();
    drop(file);
    assert_eq!(texts(&mut index), ["bbbb"]);
}

#[test]
fn transcript_growing_during_the_first_scan_stays_listed() {
    let tmp = tempfile::tempdir().unwrap();
    let agent = claude(tmp.path());
    let cache = tmp.path().join("cache");
    let line = row(&"x".repeat(2000), 1);
    let transcript = project(&agent.home, "busy", &line.repeat(1000));
    let stop = std::sync::atomic::AtomicBool::new(false);
    let mut index = Index::load(&cache);
    let appended = std::thread::scope(|s| {
        let writer = s.spawn(|| {
            let mut file = fs::OpenOptions::new()
                .append(true)
                .open(&transcript)
                .unwrap();
            let mut n = 0;
            while n < 2000 && !stop.load(std::sync::atomic::Ordering::Relaxed) {
                file.write_all(line.as_bytes()).unwrap();
                n += 1;
            }
            n
        });
        let report = index.refresh(std::slice::from_ref(&agent), &cache);
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(report.sessions.len(), 1, "active transcript dropped");
        assert_eq!(report.store_warnings[&AgentId::Claude], 0);
        writer.join().unwrap()
    });
    // The next refresh continues from the stored offset and reads every appended record.
    let report = index.refresh(std::slice::from_ref(&agent), &cache);
    assert_eq!(report.sessions[0].user_texts.len(), 1000 + appended);
}

#[test]
fn long_messages_are_cut_and_bad_or_old_caches_load_empty() {
    let tmp = tempfile::tempdir().unwrap();
    let agent = claude(tmp.path());
    let cache = tmp.path().join("cache");
    project(&agent.home, "p", &row(&"y".repeat(2500), 1));
    let mut index = Index::load(&cache);
    let sessions = index.refresh(std::slice::from_ref(&agent), &cache).sessions;
    assert_eq!(sessions[0].user_texts[0].chars().count(), 2000);
    index.save(&cache).unwrap();
    assert_eq!(Index::load(&cache).sessions().len(), 1);

    let current = cache.join(INDEX_FILE);
    let saved = fs::read(&current).unwrap();
    fs::write(&current, b"not an index").unwrap();
    assert!(Index::load(&cache).sessions().is_empty());

    // A file of an older version is ignored and removed by the next save.
    fs::remove_file(&current).unwrap();
    fs::write(cache.join("index-v2.bin"), &saved).unwrap();
    assert!(Index::load(&cache).sessions().is_empty());
    index.save(&cache).unwrap();
    assert!(!cache.join("index-v2.bin").exists());
}
