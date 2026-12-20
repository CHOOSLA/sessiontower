//! Codex CLI store adapter (research R5): `<home>/sessions/**/rollout-*.jsonl` and
//! `<home>/archived_sessions/`. Titles from `<home>/session_index.jsonl` thread names.
//!
//! Current files wrap each record as `{"timestamp", "type", "payload"}`; older files hold the
//! response items directly. Both are read.

use super::{
    Adapter, BadRecord, Found, ScanState, Side, TurnRecord, block_text, found_entry,
    full_tool_line, parse_iso_ms, push_turn,
};
use crate::model::{AgentId, Role, Turn};
use serde_json::Value;
use std::path::Path;

pub struct Codex;

/// Tags whose blocks carry what the user pasted or ran; never stripped.
const USER_TAGS: &[&str] = &[
    "pasted_content",
    "command-message",
    "command-name",
    "command-args",
];

/// Codex writes context into the user's place: tagged blocks (`<environment_context>`,
/// `<turn_aborted>`, `<skill>`, `<in-app-browser-context>` and more; the set grows between
/// versions), sometimes followed by the user's text in the same block, and the AGENTS.md
/// heading. Leading closed blocks and lone tags are removed; what remains is the user's. Text
/// starting with an unclosed tag (`<div> is not shown`) is the user's own.
fn strip_injected(text: &str) -> &str {
    let mut t = text.trim();
    loop {
        if t.starts_with("# AGENTS.md instructions") {
            return "";
        }
        let Some(rest) = t.strip_prefix('<') else {
            return t;
        };
        let Some(end) = rest.find('>') else {
            return t;
        };
        let open = &rest[..end];
        if open.starts_with('/') && !open.contains('\n') && rest[end + 1..].trim().is_empty() {
            return ""; // a lone closing tag, such as the `</image>` after an image
        }
        if !open.starts_with(|c: char| c.is_ascii_alphabetic()) || open.contains('\n') {
            return t;
        }
        let name = open.split([' ', '\t', '/']).next().unwrap_or(open);
        if USER_TAGS.contains(&name) {
            return t;
        }
        let after = &rest[end + 1..];
        if open.ends_with('/') {
            t = after.trim_start();
            continue;
        }
        let closes = [format!("</{name}>"), format!("</{open}>")];
        if let Some((i, len)) = closes
            .iter()
            .filter_map(|c| after.find(c.as_str()).map(|i| (i, c.len())))
            .min()
        {
            t = after[i + len..].trim_start();
            continue;
        }
        // A lone tag, such as `<no retained transcript delta entries>`.
        return if after.trim().is_empty() { "" } else { t };
    }
}

/// One block of a user-role message without what Codex wrote, or `None` if nothing is left.
pub fn clean_prompt(text: &str) -> Option<String> {
    let t = strip_injected(text);
    if t.is_empty() {
        return None;
    }
    // With attached files the actual request follows this heading.
    let t = t.split_once("## My request:").map_or(t, |(_, r)| r.trim());
    Some(t.to_string())
}

/// The user's own text of a user-role message. Blocks are judged one by one, so a request sent
/// in the same message as injected context is kept.
pub fn user_prompt(content: &Value) -> Option<String> {
    let kept: Vec<String> = match content {
        Value::String(s) => clean_prompt(s).into_iter().collect(),
        Value::Array(blocks) => blocks
            .iter()
            .filter_map(|b| match b {
                Value::String(s) => Some(s.as_str()),
                Value::Object(o)
                    if matches!(
                        o.get("type").and_then(Value::as_str),
                        Some("input_text" | "text")
                    ) =>
                {
                    o.get("text").and_then(Value::as_str)
                }
                _ => None,
            })
            .filter_map(clean_prompt)
            .collect(),
        _ => Vec::new(),
    };
    (!kept.is_empty()).then(|| kept.join("\n"))
}

/// The response item of a line in either format, and the line's time.
fn item(v: &Value) -> (Option<&Value>, Option<i64>) {
    let at = v
        .get("timestamp")
        .and_then(Value::as_str)
        .and_then(parse_iso_ms);
    match v.get("type").and_then(Value::as_str) {
        Some("response_item") => (v.get("payload"), at),
        Some(_) if v.get("payload").is_some() => (None, at),
        // Old format: the line is the item itself.
        _ => (Some(v), at),
    }
}

fn session_id(stem: &str) -> Option<String> {
    let id = stem.get(stem.len().checked_sub(36)?..)?;
    (id.len() == 36 && id.chars().filter(|c| *c == '-').count() == 4).then(|| id.to_string())
}

fn walk(dir: &Path, out: &mut Vec<Found>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            walk(&e.path(), out);
            continue;
        }
        let name = e.file_name().to_string_lossy().to_string();
        if !(name.starts_with("rollout-") && name.ends_with(".jsonl")) {
            continue;
        }
        if let Some(id) = session_id(name.trim_end_matches(".jsonl")) {
            out.extend(found_entry(id, &e));
        }
    }
}

impl Adapter for Codex {
    fn id(&self) -> AgentId {
        AgentId::Codex
    }

    fn discover(&self, home: &Path) -> Vec<Found> {
        let mut out = Vec::new();
        walk(&home.join("sessions"), &mut out);
        walk(&home.join("archived_sessions"), &mut out);
        out
    }

    fn scan_line(&self, line: &[u8], st: &mut ScanState) -> Result<(), BadRecord> {
        let v: Value = serde_json::from_slice(line).map_err(|e| BadRecord(e.to_string()))?;
        if !v.is_object() {
            return Err(BadRecord("record is not an object".into()));
        }
        match v.get("type").and_then(Value::as_str) {
            Some("session_meta") => {
                let p = v
                    .get("payload")
                    .ok_or(BadRecord("session_meta without payload".into()))?;
                if st.cwd.is_none() {
                    st.cwd = p.get("cwd").and_then(Value::as_str).map(Into::into);
                }
                if p.get("source").and_then(|s| s.get("subagent")).is_some() {
                    st.is_subagent = true;
                }
                return Ok(());
            }
            Some("turn_context") => {
                if st.cwd.is_none() {
                    st.cwd = v
                        .pointer("/payload/cwd")
                        .and_then(Value::as_str)
                        .map(Into::into);
                }
                return Ok(());
            }
            Some(
                "event_msg"
                | "world_state"
                | "token_usage_record"
                | "compacted"
                | "inter_agent_communication_metadata"
                // Codex 2026-12: voice-session items, not turns of the transcript.
                | "realtime_item",
            ) => return Ok(()),
            Some(
                "response_item"
                | "message"
                | "function_call"
                | "function_call_output"
                | "custom_tool_call"
                | "custom_tool_call_output"
                | "reasoning"
                | "local_shell_call"
                | "web_search_call"
                | "agent_message"
                | "image_generation_call"
                | "compaction",
            ) => {}
            Some(kind) => return Err(BadRecord(format!("unknown record type {kind}"))),
            // The 2025 rollout format: an untyped header (`id`, `instructions`, `git`) and
            // `{"record_type":"state"}` markers between items. Its items carry no time, so the
            // header's time dates the session.
            None if is_2025_header(&v) => {
                st.spoke(item(&v).1);
                return Ok(());
            }
            None if v.get("record_type") == Some(&Value::from("state")) => return Ok(()),
            None => return Err(BadRecord("record without type".into())),
        }
        let (Some(it), at) = item(&v) else {
            return Err(BadRecord("response_item without payload".into()));
        };
        match it.get("type").and_then(Value::as_str) {
            Some("message") => {}
            Some(
                "function_call"
                | "function_call_output"
                | "custom_tool_call"
                | "custom_tool_call_output"
                | "reasoning"
                | "local_shell_call"
                | "web_search_call"
                | "agent_message"
                | "image_generation_call"
                | "compaction"
                // Codex 2026-10: tool lists and settings sent to the model, not turns.
                | "additional_tools"
                | "configuration_update",
            ) => return Ok(()),
            Some(kind) => return Err(BadRecord(format!("unknown response item type {kind}"))),
            None => return Err(BadRecord("response item without type".into())),
        }
        let content = it
            .get("content")
            .ok_or(BadRecord("message without content".into()))?;
        match it.get("role").and_then(Value::as_str) {
            Some("user") => {
                if let Some(p) = user_prompt(content) {
                    st.prompt(at, &p);
                }
            }
            Some("assistant")
                if !block_text(content, &["output_text", "text"])
                    .trim()
                    .is_empty() =>
            {
                st.spoke(at)
            }
            _ => {}
        }
        Ok(())
    }

    fn side(&self, home: &Path, _cache: &Path) -> Side {
        let mut side = Side::default();
        let Ok(text) = std::fs::read_to_string(home.join("session_index.jsonl")) else {
            return side;
        };
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            match serde_json::from_str::<Value>(line) {
                Ok(v) => {
                    if let (Some(id), Some(name)) = (
                        v.get("id").and_then(Value::as_str),
                        v.get("thread_name").and_then(Value::as_str),
                    ) && !name.trim().is_empty()
                    {
                        side.titles.insert(id.to_string(), name.to_string());
                    }
                }
                Err(_) => side.warnings += 1,
            }
        }
        side
    }

    fn turn_record(&self, line: &[u8]) -> Result<TurnRecord, BadRecord> {
        let v: Value = serde_json::from_slice(line).map_err(|e| BadRecord(e.to_string()))?;
        let mut out = TurnRecord::default();
        // Compaction summaries and event copies of messages are not part of the transcript.
        let (Some(it), at) = item(&v) else {
            return Ok(out);
        };
        match it.get("type").and_then(Value::as_str) {
            Some("message") => {
                let content = it.get("content").cloned().unwrap_or(Value::Null);
                match it.get("role").and_then(Value::as_str) {
                    Some("user") => {
                        if let Some(p) = user_prompt(&content) {
                            push_turn(
                                &mut out.turns,
                                Turn {
                                    role: Role::User,
                                    at,
                                    text: p,
                                },
                            );
                        }
                    }
                    Some("assistant") => {
                        let t = block_text(&content, &["output_text", "text"]);
                        push_turn(
                            &mut out.turns,
                            Turn {
                                role: Role::Assistant,
                                at,
                                text: t.trim().to_string(),
                            },
                        );
                    }
                    _ => {}
                }
            }
            Some("function_call") | Some("custom_tool_call") | Some("local_shell_call") => {
                let name = it.get("name").and_then(Value::as_str).unwrap_or("shell");
                let input = it
                    .get("arguments")
                    .or_else(|| it.get("input"))
                    .or_else(|| it.get("action"))
                    .cloned()
                    .unwrap_or(Value::Null);
                push_turn(
                    &mut out.turns,
                    Turn {
                        role: Role::Tool,
                        at,
                        text: full_tool_line(name, &input),
                    },
                );
            }
            _ => {}
        }
        Ok(out)
    }
}

/// The 2025 header: only `id`, `timestamp`, `instructions` and `git`, with `id` present.
fn is_2025_header(v: &Value) -> bool {
    let Some(map) = v.as_object() else {
        return false;
    };
    map.contains_key("id")
        && map
            .keys()
            .all(|k| matches!(k.as_str(), "id" | "timestamp" | "instructions" | "git"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_from_file_names() {
        assert_eq!(
            session_id("rollout-2026-10-14T10-19-57-01a137fe-a574-7bc1-8c40-23be25f8be46")
                .as_deref(),
            Some("01a137fe-a574-7bc1-8c40-23be25f8be46")
        );
        assert_eq!(session_id("rollout-short"), None);
    }

    #[test]
    fn injected_user_messages_are_dropped() {
        assert_eq!(
            clean_prompt("<environment_context>x</environment_context>"),
            None
        );
        assert_eq!(clean_prompt("<turn_aborted>\nx\n</turn_aborted>"), None);
        assert_eq!(
            clean_prompt("# AGENTS.md instructions for C:\\w\n..."),
            None
        );
        assert_eq!(clean_prompt("< not a tag").as_deref(), Some("< not a tag"));
        assert_eq!(
            clean_prompt("<div> is not shown").as_deref(),
            Some("<div> is not shown")
        );
        assert_eq!(
            clean_prompt("<permissions instructions>\nx\n</permissions instructions>"),
            None
        );
        assert_eq!(clean_prompt("<no retained transcript delta entries>"), None);
        assert_eq!(clean_prompt("</image>"), None);
        assert_eq!(
            clean_prompt("<in-app-browser-context source=\"ui\">\npage\n</in-app-browser-context>\nwhy is it red?")
                .as_deref(),
            Some("why is it red?")
        );
        assert_eq!(
            clean_prompt("<pasted_content id=\"1\">code</pasted_content> fix this").as_deref(),
            Some("<pasted_content id=\"1\">code</pasted_content> fix this")
        );
        assert_eq!(
            clean_prompt("files...\n## My request: do it").as_deref(),
            Some("do it")
        );
    }

    #[test]
    fn request_beside_injected_block_is_kept() {
        let content = serde_json::json!([
            {"type": "input_text", "text": "<skill>\n<name>x</name>\n</skill>"},
            {"type": "input_text", "text": "fix the build"}
        ]);
        assert_eq!(user_prompt(&content).as_deref(), Some("fix the build"));
        let only = serde_json::json!([{"type": "input_text", "text": "<heartbeat/>"}]);
        assert_eq!(user_prompt(&only), None);
    }
}
