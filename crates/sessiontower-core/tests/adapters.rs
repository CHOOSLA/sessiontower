mod common;

use serde_json::json;
use sessiontower_core::{
    adapters::{ScanState, adapter, scan_file},
    model::{AgentId, Role},
};
use std::path::Path;

fn portable(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn snapshot(agent: AgentId) {
    let reader = adapter(agent);
    let home = common::fixtures().join(agent.as_str()).join("v1");
    let cache = tempfile::tempdir().unwrap();
    let side = reader.side(&home, cache.path());
    assert_eq!(side.warnings, 0);
    let mut files = reader.discover(&home);
    files.sort_by(|a, b| a.path.cmp(&b.path));
    assert!(!files.is_empty());
    let mut snapshots = Vec::new();
    let mut subagents = 0;
    let mut partial = 0;
    for file in files {
        let state = common::strict_scan(reader, &file.path).unwrap();
        // The production scanner reads the same records and stops before a partial last line.
        let mut production = ScanState::default();
        let offset = scan_file(reader, &file.path, 0, &mut production).unwrap();
        assert_eq!(production, state, "{}", file.path.display());
        let bytes = std::fs::read(&file.path).unwrap();
        let complete = bytes.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        assert_eq!(offset, complete as u64, "{}", file.path.display());
        partial += usize::from(complete < bytes.len());
        let session = reader.finish(&file, &state, &side);
        subagents += usize::from(session.is_subagent);
        if agent == AgentId::Claude {
            let path = portable(&file.path);
            let name = file.path.file_name().unwrap().to_string_lossy();
            let expected = path.contains("/subagents/") || name.starts_with("agent-");
            assert_eq!(session.is_subagent, expected, "{path}");
        }
        let transcript = reader.turns(&file.path).unwrap();
        assert_eq!(transcript.warnings, 0);
        if agent == AgentId::Agy {
            assert!(transcript.turns.iter().all(|turn| turn.at.is_some()));
            let conversation_times = transcript
                .turns
                .iter()
                .filter(|turn| turn.role != Role::Tool)
                .filter_map(|turn| turn.at);
            assert_eq!(session.first_at, conversation_times.clone().min());
            assert_eq!(session.last_at, conversation_times.max());
        }
        let mut summary = serde_json::to_value(&session).unwrap();
        summary["transcript"] = json!(portable(file.path.strip_prefix(&home).unwrap()));
        summary["cwd"] = json!(session.cwd.as_deref().map(portable));
        snapshots.push(json!({"session": summary, "turns": transcript.turns}));
    }
    assert!(subagents > 0, "{agent:?} fixture is missing a subagent");
    if agent == AgentId::Claude {
        assert!(partial > 0, "Claude fixture is missing a partial last line");
    }
    if agent == AgentId::Agy {
        assert_eq!(snapshots.len(), 3);
    }
    insta::assert_yaml_snapshot!(agent.as_str(), snapshots);
}

#[test]
fn claude() {
    snapshot(AgentId::Claude);
}
#[test]
fn codex() {
    snapshot(AgentId::Codex);
}
#[test]
fn agy() {
    snapshot(AgentId::Agy);
}
