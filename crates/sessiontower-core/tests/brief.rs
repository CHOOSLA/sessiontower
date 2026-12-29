mod common;

use sessiontower_core::{
    adapters::adapter,
    brief::{Brief, BriefCache, TURN_LIMIT, read_tail},
    i18n::I18n,
    model::{AgentId, Session},
};
use std::{fs, io::Write};

#[test]
fn brief_agrees_with_cleaned_fixture_turns_for_every_adapter() {
    let lang = I18n::new("en");
    let cache = tempfile::tempdir().unwrap();
    for agent in AgentId::ALL {
        let adapter = adapter(agent);
        let home = common::fixtures().join(agent.as_str()).join("v1");
        let side = adapter.side(&home, cache.path());
        for file in adapter.discover(&home) {
            let state = common::strict_scan(adapter, &file.path).unwrap();
            let session = adapter.finish(&file, &state, &side);
            if session.is_subagent {
                continue;
            }
            let full = adapter.turns(&file.path).unwrap().turns;
            for limit in [0, 1, 8] {
                let mut expected = full[full.len().saturating_sub(limit)..].to_vec();
                for turn in &mut expected {
                    turn.text = turn.text.chars().take(TURN_LIMIT).collect();
                }
                let tail = read_tail(agent, &file.path, limit, None).unwrap();
                let brief = Brief::new(&session, tail.turns, &lang);
                assert_eq!(brief.tail, expected, "{agent} {} ({limit})", file.id);
                assert!(brief.header.contains(&session.title));
                assert!(brief.header.contains(agent.display_name()));
            }
        }
    }
}

#[test]
fn large_brief_seeks_from_end_and_ignores_partial_final_record() {
    let mut file = tempfile::NamedTempFile::new().unwrap();
    let payload = "x".repeat(4096);
    for i in 0..6100 {
        writeln!(file, "{{\"type\":\"assistant\",\"message\":{{\"content\":[{{\"type\":\"text\",\"text\":\"{i} {payload}\"}}]}}}}").unwrap();
    }
    let text = "한글".repeat(750);
    writeln!(
        file,
        "{{\"type\":\"user\",\"message\":{{\"content\":\"{text}\"}}}}"
    )
    .unwrap();
    write!(
        file,
        "{{\"type\":\"user\",\"message\":{{\"content\":\"Ignore incomplete record\"}}}}"
    )
    .unwrap();
    let tail = read_tail(AgentId::Claude, file.path(), 8, None).unwrap();
    assert_eq!(tail.turns.len(), 8);
    assert!(tail.transcript_bytes >= 25_000_000);
    assert!(
        tail.bytes_read < 256 * 1024,
        "read {} bytes",
        tail.bytes_read
    );
    assert_eq!(tail.turns[7].text, "한글".repeat(600));
    assert!(tail.turns[0].text.starts_with("6093 "));
}

#[test]
fn persisted_cache_is_invalidated_by_changed_file_or_title() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.jsonl");
    fs::write(
        &path,
        b"{\"type\":\"user\",\"message\":{\"content\":\"hello\"}}\n",
    )
    .unwrap();
    let mut session = Session::new(AgentId::Claude, "id", &path).unwrap();
    let cache = BriefCache::new(dir.path());
    let key = cache.key(&session).unwrap();
    let tail = read_tail(session.agent, &path, 8, None).unwrap().turns;
    assert!(cache.get(&key).is_none());
    cache.store(&key, &tail).unwrap();
    assert_eq!(BriefCache::new(dir.path()).get(&key).unwrap(), tail);
    session.set_title("Updated title").unwrap();
    assert!(cache.get(&cache.key(&session).unwrap()).is_none());
    fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .unwrap()
        .write_all(b"\n")
        .unwrap();
    assert!(cache.get(&cache.key(&session).unwrap()).is_none());
}

#[test]
fn earlier_claude_uuid_wins_even_beyond_the_reverse_window() {
    let mut file = tempfile::NamedTempFile::new().unwrap();
    writeln!(
        file,
        r#"{{"uuid":"same-record","type":"user","message":{{"content":"original"}}}}"#
    )
    .unwrap();
    for i in 0..100 {
        writeln!(
            file,
            r#"{{"type":"system","content":"{i} {}"}}"#,
            "x".repeat(1024)
        )
        .unwrap();
    }
    writeln!(
        file,
        r#"{{"type":"user","message":{{"content":"latest exchange"}}}}"#
    )
    .unwrap();
    writeln!(
        file,
        r#"{{"uuid":"same\u002drecord","type":"user","message":{{"content":"replay"}}}}"#
    )
    .unwrap();
    let tail = read_tail(AgentId::Claude, file.path(), 1, None).unwrap();
    assert_eq!(tail.turns[0].text, "latest exchange");
}

#[test]
fn cache_prunes_the_oldest_owned_entry_and_leaves_other_files() {
    use std::time::{Duration, SystemTime};
    let dir = tempfile::tempdir().unwrap();
    let entries = dir.path().join("brief");
    fs::create_dir(&entries).unwrap();
    let oldest = entries.join("0000000000000001.txt");
    let newer = entries.join("0000000000000002.txt");
    for (path, age) in [(&oldest, 1), (&newer, 60)] {
        let file = fs::File::create(path).unwrap();
        file.set_len(26_000_000).unwrap();
        file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(age))
            .unwrap();
    }
    let note = entries.join("note.txt");
    fs::write(&note, b"not a preview entry").unwrap();
    let path = dir.path().join("session.jsonl");
    fs::write(&path, b"").unwrap();
    let session = Session::new(AgentId::Claude, "test", path).unwrap();
    let cache = BriefCache::new(dir.path());
    let key = cache.key(&session).unwrap();
    cache.store(&key, &[]).unwrap();
    assert!(!oldest.exists());
    assert!(newer.is_file());
    assert_eq!(fs::read(note).unwrap(), b"not a preview entry");
    assert_eq!(cache.get(&key).unwrap(), []);
}

#[test]
fn window_keeps_eight_long_korean_turns_within_byte_budget() {
    use sessiontower_core::window::{WindowLimits, read_window};
    let mut file = tempfile::NamedTempFile::new().unwrap();
    let long_ko = "가".repeat(9_000);
    for i in 0..10 {
        writeln!(
            file,
            r#"{{"type":"user","message":{{"content":"{i} {long_ko}"}}}}"#
        )
        .unwrap();
    }
    let window = read_window(AgentId::Claude, file.path(), WindowLimits::default(), None).unwrap();
    assert!(window.turns.len() >= 8, "got {} turns", window.turns.len());
    assert!(window.truncated_older);
    let total_bytes: usize = window.turns.iter().map(|t| t.text.len()).sum();
    assert!(total_bytes <= WindowLimits::default().total_bytes);
    for turn in &window.turns {
        assert!(turn.text.len() <= WindowLimits::default().turn_bytes);
        assert!(turn.text.chars().count() <= WindowLimits::default().turn_chars);
    }
    assert!(window.turns.last().unwrap().text.starts_with("9 "));
}

#[test]
fn window_handles_escaped_uuid_replay_and_25mb_distinct_uuids() {
    use sessiontower_core::window::{WindowLimits, read_window};
    // Escaped replay beyond reverse window
    let mut replay_file = tempfile::NamedTempFile::new().unwrap();
    writeln!(
        replay_file,
        r#"{{"uuid":"same-record","type":"user","message":{{"content":"original"}}}}"#
    )
    .unwrap();
    for i in 0..100 {
        writeln!(
            replay_file,
            r#"{{"type":"system","content":"{i} {}"}}"#,
            "x".repeat(1024)
        )
        .unwrap();
    }
    writeln!(
        replay_file,
        r#"{{"type":"user","message":{{"content":"latest exchange"}}}}"#
    )
    .unwrap();
    writeln!(
        replay_file,
        r#"{{"uuid":"same\u002drecord","type":"user","message":{{"content":"replay"}}}}"#
    )
    .unwrap();
    let window = read_window(
        AgentId::Claude,
        replay_file.path(),
        WindowLimits {
            turns: 1,
            ..WindowLimits::default()
        },
        None,
    )
    .unwrap();
    assert_eq!(window.turns.len(), 1);
    assert_eq!(window.turns[0].text, "latest exchange");
    assert!(window.truncated_older);

    // 25 MB file with distinct UUIDs stays bounded and does not trigger replay
    let mut large = tempfile::NamedTempFile::new().unwrap();
    let payload = "y".repeat(4096);
    for i in 0..6100 {
        writeln!(
            large,
            r#"{{"uuid":"u-{i}","type":"assistant","message":{{"content":[{{"type":"text","text":"{i} {payload}"}}]}}}}"#
        )
        .unwrap();
    }
    let window = read_window(AgentId::Claude, large.path(), WindowLimits::default(), None).unwrap();
    assert!(window.truncated_older);
    assert!(window.transcript_bytes >= 25_000_000);
    let total_bytes: usize = window.turns.iter().map(|t| t.text.len()).sum();
    assert!(total_bytes <= WindowLimits::default().total_bytes);
    assert!(window.turns.last().unwrap().text.starts_with("6099 "));
}

#[test]
fn read_tail_sets_truncated_older_accurately() {
    let mut exact = tempfile::NamedTempFile::new().unwrap();
    for i in 0..8 {
        writeln!(
            exact,
            r#"{{"type":"user","message":{{"content":"turn {i}"}}}}"#
        )
        .unwrap();
    }
    let tail = read_tail(AgentId::Claude, exact.path(), 8, None).unwrap();
    assert_eq!(tail.turns.len(), 8);
    assert!(!tail.truncated_older);

    writeln!(
        exact,
        r#"{{"type":"user","message":{{"content":"turn 8"}}}}"#
    )
    .unwrap();
    let tail = read_tail(AgentId::Claude, exact.path(), 8, None).unwrap();
    assert_eq!(tail.turns.len(), 8);
    assert!(tail.truncated_older);
}
