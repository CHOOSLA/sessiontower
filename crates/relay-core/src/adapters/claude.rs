//! Claude Code store adapter (research R5): `<home>/projects/<slug>/<uuid>.jsonl`.
//! Files under `<id>/subagents/` are sub-agent transcripts and are not sessions; a top-level
//! `agent-*.jsonl` is a sub-agent too.

use super::{
    Adapter, BadRecord, Found, ScanState, Side, Turns, block_text, complete_lines, default_finish,
    found_entry, parse_iso_ms, push_turn, tool_line,
};
use crate::model::{AgentId, Role, Session, Turn};
use regex::Regex;
use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;
use std::sync::OnceLock;

pub struct Claude;

/// Prefixes of text Claude Code puts in the user's place that the user did not type.
const INJECTED: &[&str] = &[
    "<local-command-",
    "<system-reminder>",
    "<task-notification>",
    "<bash-input>",
    "<bash-stdout>",
    "<bash-stderr>",
    "Caveat:",
    "[Request interrupted",
];

fn command_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r"(?s)<command-name>(.*?)</command-name>(?:\s*<command-message>.*?</command-message>)?(?:\s*<command-args>(.*?)</command-args>)?")
            .expect("valid regex")
    })
}

/// What a user record holds once Claude's wrappers are removed.
#[derive(Debug, PartialEq, Eq)]
pub enum UserText {
    /// Typed by the user.
    Prompt(String),
    /// A slash command such as `/clear` (not counted as a prompt).
    Command(String),
    /// Nothing the user typed.
    None,
}

pub fn clean_prompt(text: &str) -> UserText {
    let t = text.trim();
    if t.is_empty() {
        return UserText::None;
    }
    if t.starts_with("<command-")
        && let Some(c) = command_re().captures(t)
    {
        let name = c.get(1).map_or("", |m| m.as_str()).trim();
        let args = c.get(2).map_or("", |m| m.as_str()).trim();
        return UserText::Command(format!("{name} {args}").trim().to_string());
    }
    if INJECTED.iter().any(|p| t.starts_with(p)) {
        return UserText::None;
    }
    UserText::Prompt(t.to_string())
}

fn is_tool_result(content: &Value) -> bool {
    content.as_array().is_some_and(|a| {
        a.iter()
            .any(|b| b.get("type").and_then(Value::as_str) == Some("tool_result"))
    })
}

fn time(v: &Value) -> Option<i64> {
    v.get("timestamp")
        .and_then(Value::as_str)
        .and_then(parse_iso_ms)
}

/// A user record that is a person's message (not meta, side chain, compaction summary or tool
/// output). `None` when the record is not of that kind.
fn user_message(v: &Value) -> Option<&Value> {
    let flag = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(false);
    if flag("isMeta") || flag("isSidechain") || flag("isCompactSummary") {
        return None;
    }
    let content = v.get("message")?.get("content")?;
    (!is_tool_result(content)).then_some(content)
}

impl Adapter for Claude {
    fn id(&self) -> AgentId {
        AgentId::Claude
    }

    fn discover(&self, home: &Path) -> Vec<Found> {
        let mut out = Vec::new();
        let Ok(projects) = std::fs::read_dir(home.join("projects")) else {
            return out;
        };
        for dir in projects.flatten() {
            if !dir.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let Ok(files) = std::fs::read_dir(dir.path()) else {
                continue;
            };
            for f in files.flatten() {
                let p = f.path();
                if f.file_type().is_ok_and(|t| t.is_dir()) {
                    if let Ok(children) = std::fs::read_dir(p.join("subagents")) {
                        out.extend(children.flatten().filter_map(|child| claude_file(&child)));
                    }
                } else {
                    out.extend(claude_file(&f));
                }
            }
        }
        out
    }

    fn scan_line(&self, line: &[u8], st: &mut ScanState) -> Result<(), BadRecord> {
        let v: Value = serde_json::from_slice(line).map_err(|e| BadRecord(e.to_string()))?;
        match v.get("type").and_then(Value::as_str) {
            Some("custom-title") => {
                if let Some(t) = v.get("customTitle").and_then(Value::as_str) {
                    st.title = Some(t.to_string());
                }
            }
            Some("ai-title") => {
                if let Some(t) = v.get("aiTitle").and_then(Value::as_str) {
                    st.title_fallback = Some(t.to_string());
                }
            }
            Some("summary") => {
                if let Some(title) = v
                    .get("summary")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                {
                    st.title_fallback.get_or_insert_with(|| title.to_owned());
                }
            }
            Some("user") => {
                let msg = v
                    .get("message")
                    .ok_or(BadRecord("user without message".into()))?;
                if !msg.is_object() {
                    return Err(BadRecord("user message is not an object".into()));
                }
                if st.cwd.is_none() {
                    st.cwd = v.get("cwd").and_then(Value::as_str).map(Into::into);
                }
                let Some(content) = user_message(&v) else {
                    return Ok(());
                };
                match clean_prompt(&block_text(content, &["text"])) {
                    UserText::Prompt(p) => {
                        if v.get("uuid")
                            .and_then(Value::as_str)
                            .is_none_or(|id| st.seen_prompt_ids.insert(id.to_owned()))
                        {
                            st.prompt(time(&v), &p);
                        }
                    }
                    UserText::Command(_) | UserText::None => {}
                }
            }
            Some("assistant") => {
                let msg = v
                    .get("message")
                    .ok_or(BadRecord("assistant without message".into()))?;
                let content = msg
                    .get("content")
                    .ok_or(BadRecord("assistant without content".into()))?;
                if !block_text(content, &["text"]).trim().is_empty() {
                    st.spoke(time(&v));
                }
            }
            Some(
                "attachment"
                | "queue-operation"
                | "system"
                | "last-prompt"
                | "file-history-snapshot"
                | "mode"
                | "permission-mode"
                | "atis-latch"
                | "progress"
                | "tag"
                | "pr-link"
                | "session-title"
                | "agent-name"
                | "agent-color",
            ) => {}
            Some(kind) => return Err(BadRecord(format!("unknown record type {kind}"))),
            None => return Err(BadRecord("record without type".into())),
        }
        Ok(())
    }

    fn finish(&self, f: &Found, st: &ScanState, side: &Side) -> Session {
        let mut s = default_finish(AgentId::Claude, f, st, side);
        s.is_subagent |= f.id.starts_with("agent-")
            || f.path
                .parent()
                .and_then(Path::file_name)
                .is_some_and(|p| p == "subagents");
        s
    }

    fn turns(&self, path: &Path) -> std::io::Result<Turns> {
        let mut out = Turns::default();
        let mut seen: HashSet<String> = HashSet::new();
        for line in complete_lines(path)? {
            let Ok(v) = serde_json::from_slice::<Value>(&line) else {
                out.warnings += 1;
                continue;
            };
            // Resumed sessions repeat earlier records with the same uuid.
            if let Some(u) = v.get("uuid").and_then(Value::as_str)
                && !seen.insert(u.to_string())
            {
                continue;
            }
            let at = time(&v);
            match v.get("type").and_then(Value::as_str) {
                Some("user") => {
                    if let Some(content) = user_message(&v)
                        && let UserText::Prompt(p) = clean_prompt(&block_text(content, &["text"]))
                    {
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
                    let Some(blocks) = v.pointer("/message/content").and_then(Value::as_array)
                    else {
                        continue;
                    };
                    for b in blocks {
                        match b.get("type").and_then(Value::as_str) {
                            Some("text") => {
                                let text = b.get("text").and_then(Value::as_str).unwrap_or("");
                                push_turn(
                                    &mut out.turns,
                                    Turn {
                                        role: Role::Assistant,
                                        at,
                                        text: text.trim().to_string(),
                                    },
                                );
                            }
                            Some("tool_use") => {
                                let name = b.get("name").and_then(Value::as_str).unwrap_or("tool");
                                let input = b.get("input").cloned().unwrap_or(Value::Null);
                                push_turn(
                                    &mut out.turns,
                                    Turn {
                                        role: Role::Tool,
                                        at,
                                        text: tool_line(name, &input),
                                    },
                                );
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(out)
    }
}

fn claude_file(entry: &std::fs::DirEntry) -> Option<Found> {
    let path = entry.path();
    if path.extension()?.to_str()? != "jsonl" {
        return None;
    }
    let id = path.file_stem()?.to_str()?;
    found_entry(id, entry)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompts_commands_and_injections() {
        assert_eq!(clean_prompt(" fix it "), UserText::Prompt("fix it".into()));
        assert_eq!(
            clean_prompt("<command-name>/model</command-name>\n<command-args>opus</command-args>"),
            UserText::Command("/model opus".into())
        );
        assert_eq!(
            clean_prompt("<system-reminder>x</system-reminder>"),
            UserText::None
        );
        assert_eq!(
            clean_prompt("<local-command-stdout>ok</local-command-stdout>"),
            UserText::None
        );
    }
}
