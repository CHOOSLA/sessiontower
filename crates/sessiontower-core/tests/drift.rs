mod common;

use sessiontower_core::{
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

/// Claude Code 2.1 (2.1.347) metadata records, shapes trimmed from a real session: none is a
/// turn and none is a skipped record. The `ai-title` still names the session.
#[test]
fn claude_2_1_metadata_records_are_known() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("s.jsonl");
    let records = [
        r#"{"type":"mode","mode":"normal","sessionId":"s"}"#,
        r#"{"type":"session-owner","accountUuid":"a","organizationUuid":"o","via":"login","sessionId":"s"}"#,
        r#"{"type":"bridge-session","sessionId":"s","bridgeSessionId":"b","lastSequenceNum":0}"#,
        r#"{"type":"api-request-route","provider":"anthropic","credential":"login","sessionId":"s"}"#,
        r#"{"type":"data-flow-records","v":1,"sessionId":"s","records":[],"snapshot":true}"#,
        r#"{"type":"api-request-shape","sessionId":"s","shapeHash":"h","timestamp":"2026-12-18T14:34:31.904Z","version":"2.1.347","shape":{}}"#,
        r#"{"type":"api-request-blob","sessionId":"s","hash":"h","message":{"role":"user","content":[{"type":"text","text":"reminder"}]}}"#,
        r#"{"type":"api-request","sessionId":"s","id":"i","timestamp":"2026-12-18T14:34:31.904Z","version":"2.1.347"}"#,
        r#"{"type":"user","uuid":"u1","cwd":"/w","timestamp":"2026-12-18T14:34:31.615Z","message":{"role":"user","content":"hello"}}"#,
        r#"{"type":"ai-title","aiTitle":"Shortcut release","sessionId":"s"}"#,
        r#"{"type":"tools-used","tools":["Skill"],"sessionId":"s"}"#,
        r#"{"type":"call-started","sessionId":"s","timestamp":"2026-12-18T19:19:36.002Z","toolUseId":"t","name":"Bash","input":{"command":"ls"}}"#,
        r#"{"type":"file-history-delta","messageId":"m","snapshotMessageId":"n","trackingPath":"a.rs","backup":{}}"#,
        r#"{"type":"derived-from","v":1,"sessionId":"s","sessions":[{"type":"claude_code_session","id":"s","via":"compact"}]}"#,
        r#"{"type":"cost-state","sessionId":"s","totalCostUSD":2.6,"totalAPIDuration":303791}"#,
        r#"{"type":"frame-link","sessionId":"s","path":"/tmp/x.html"}"#,
        r#"{"type":"artifact-comment-monitor","v":1,"sessionId":"s","artifacts":{}}"#,
        r#"{"type":"artifact-autoreact-ledger","v":1,"sessionId":"s","artifacts":{}}"#,
        r#"{"type":"relocated","relocatedCwd":"/w","sessionId":"s"}"#,
        r#"{"type":"continued-in","timestamp":"2026-11-08T18:30:54.544Z","sessionId":"s","continuedInSessionId":"t"}"#,
        r#"{"type":"data-flow-incomplete","v":1,"sessionId":"s","codes":[17]}"#,
        r#"{"type":"fork-context-ref","agentId":"a","parentSessionId":"p","parentLastUuid":"u","contextLength":64}"#,
    ];
    std::fs::write(&path, records.join("\n") + "\n").unwrap();
    let reader = adapter(AgentId::Claude);
    let state = common::strict_scan(reader, &path).expect("every record is known");
    assert_eq!(state.user_turns, 1);
    assert_eq!(state.title_fallback.as_deref(), Some("Shortcut release"));
}

/// Codex 2026 items and Antigravity tool-result steps seen in real stores are known records.
#[test]
fn codex_and_antigravity_2026_records_are_known() {
    let tmp = tempfile::tempdir().unwrap();
    let cases: [(AgentId, &[&str]); 2] = [
        (
            AgentId::Codex,
            &[
                r#"{"id":"4a08f9f2","timestamp":"2025-09-02T01:39:03.857Z","instructions":null,"git":{"branch":"main"}}"#,
                r#"{"record_type":"state"}"#,
                r#"{"timestamp":"2026-10-20T07:39:20.448Z","type":"response_item","payload":{"type":"configuration_update","reasoning":{"effort":"medium"}}}"#,
                r#"{"timestamp":"2026-10-20T14:48:54.116Z","type":"response_item","payload":{"type":"additional_tools","id":"at_1","role":"developer","tools":[]}}"#,
                r#"{"timestamp":"2026-12-10T12:14:47.627Z","type":"realtime_item","payload":{"id":"r","realtime_session_id":"s","type":"x"}}"#,
                r#"{"timestamp":"2026-12-10T12:14:48Z","type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"hello"}]}}"#,
            ],
        ),
        (
            AgentId::Agy,
            &[
                r#"{"step_index":0,"source":"USER_EXPLICIT","type":"USER_INPUT","status":"CLEARED","created_at":"2026-05-27T11:52:25Z"}"#,
                r#"{"step_index":1,"source":"SYSTEM","type":"CONVERSATION_HISTORY","status":"DONE","created_at":"2026-05-24T05:03:36Z"}"#,
                r#"{"step_index":2,"source":"USER_EXPLICIT","type":"USER_INPUT","status":"DONE","created_at":"2026-05-24T05:03:37Z","content":"hello"}"#,
                r#"{"step_index":3,"source":"MODEL","type":"RUN_COMMAND","status":"DONE","created_at":"2026-07-14T22:31:05Z","content":"ran"}"#,
                r#"{"step_index":4,"source":"MODEL","type":"VIEW_FILE","status":"DONE","created_at":"2026-07-14T22:27:52Z","content":"File Path: a"}"#,
                r#"{"step_index":5,"source":"MODEL","type":"CODE_ACTION","status":"DONE","created_at":"2026-07-14T22:32:25Z","content":"changed"}"#,
                r#"{"step_index":6,"source":"MODEL","type":"MCP_TOOL","status":"DONE","created_at":"2026-07-13T01:13:17Z","content":"{}"}"#,
                r#"{"step_index":7,"source":"MODEL","type":"LIST_RESOURCES","status":"ERROR","created_at":"2026-06-13T12:02:28Z","content":"error"}"#,
            ],
        ),
    ];
    for (agent, records) in cases {
        let path = tmp.path().join(format!("{}.jsonl", agent.as_str()));
        std::fs::write(&path, records.join("\n") + "\n").unwrap();
        let state =
            common::strict_scan(adapter(agent), &path).unwrap_or_else(|e| panic!("{agent:?}: {e}"));
        assert_eq!(state.user_turns, 1, "{agent:?}");
    }
}

/// A 2025 Codex rollout has a time only in its header, which then dates the session.
#[test]
fn a_2025_codex_rollout_is_dated_by_its_header() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("rollout.jsonl");
    let records = [
        r#"{"id":"4a08f9f2","timestamp":"2025-09-02T01:39:03.857Z","instructions":null,"git":{}}"#,
        r#"{"record_type":"state"}"#,
        r#"{"type":"message","id":null,"role":"user","content":[{"type":"input_text","text":"hello"}]}"#,
    ];
    std::fs::write(&path, records.join("\n") + "\n").unwrap();
    let state = common::strict_scan(adapter(AgentId::Codex), &path).unwrap();
    assert_eq!(state.user_turns, 1);
    assert_eq!(state.first_at, Some(1_756_777_143_857));
    assert_eq!(state.last_at, state.first_at);
}

/// Untyped Codex records other than the 2025 header and state marker are still drift.
#[test]
fn unknown_untyped_codex_records_are_still_reported() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("s.jsonl");
    for line in [
        r#"{"record_type":"checkpoint"}"#,
        r#"{"id":"x","git":{},"payload":{"text":"new"}}"#,
    ] {
        std::fs::write(&path, format!("{line}\n")).unwrap();
        assert!(
            common::strict_scan(adapter(AgentId::Codex), &path).is_err(),
            "{line}"
        );
    }
}
