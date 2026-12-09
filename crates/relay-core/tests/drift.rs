mod common;

use relay_core::{
    adapters::{ScanState, adapter, scan_file},
    model::AgentId,
};
use std::fs;

#[test]
fn drift_fails_the_fixture_gate_and_leaves_sessions_readable() {
    let tmp = tempfile::tempdir().unwrap();
    for agent in AgentId::ALL {
        let reader = adapter(agent);
        let home = common::fixtures().join(agent.as_str()).join("v1");
        let file = reader
            .discover(&home)
            .into_iter()
            .find(|f| {
                let bytes = fs::read(&f.path).unwrap();
                bytes.ends_with(b"\n")
                    && common::strict_scan(reader, &f.path).is_ok_and(|s| s.user_turns > 0)
            })
            .expect("fixture with a prompt and no partial record");
        let expected = common::strict_scan(reader, &file.path).unwrap();
        let path = tmp.path().join("drift.jsonl");
        let mut bytes = fs::read(&file.path).unwrap();
        bytes.extend_from_slice(b"{\"type\":\"CORRUPTED_RECORD\"}\n");
        fs::write(&path, bytes).unwrap();

        let error = common::strict_scan(reader, &path).unwrap_err();
        assert!(error.contains(agent.as_str()) && error.contains("CORRUPTED_RECORD"));
        let mut state = ScanState::default();
        scan_file(reader, &path, 0, &mut state).unwrap();
        assert_eq!(state.warnings, 1);
        assert_eq!(state.user_texts, expected.user_texts);
        assert_eq!(state.last_at, expected.last_at);
    }
}
