//! `cargo xtask anonymize`: turns real agent-store files into fixtures that keep every record
//! type, field and file layout but none of the owner's text, paths, names, ids or secrets
//! (research R12, Constitution III). Fixtures from real stores reach the repository only
//! through this tool; it refuses to finish if the output still contains the home path or the
//! user name.
//!
//! Usage:
//!   cargo xtask anonymize --agent <claude|codex|agy> --in <agent home> --out <dir>
//!       [--index <rel path>]... <rel path>...
//!
//! Each `<rel path>` (file or folder, relative to the home) is copied with every JSON string
//! value classified and replaced. `--index` files (e.g. `session_index.jsonl`,
//! `history.jsonl`) keep only lines that mention an id found in the copied paths. For
//! Antigravity the tool also writes a synthetic `conversation_summaries.db` (WAL kept) holding
//! only the anonymised ids, placeholder titles, mapped folders and sub-agent links.

use regex::Regex;
use serde_json::Value;
use sessiontower_core::mask::Masker;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const WORDS: &[&str] = &[
    "alpha", "bravo", "cedar", "delta", "ember", "fjord", "gamma", "harbor", "iris", "juniper",
    "kelp", "lumen", "maple", "nectar", "orbit", "pebble", "quartz", "river", "sable", "tundra",
    "umber", "violet", "willow", "xenon", "yarrow", "zephyr",
];

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn re(cell: &'static OnceLock<Regex>, pat: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pat).expect("valid regex"))
}

fn uuid_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(
        &R,
        r"(?i)[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}",
    )
}

fn tag_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"</?[A-Za-z][A-Za-z0-9_-]*(?:\s[^<>]*)?/?>")
}

/// Fields whose short identifier values are record structure (type tags, roles, enum values),
/// not user data. Any other field's values are replaced, so installed skills, tool lists,
/// branch names and the like never reach a fixture.
const STRUCT_KEYS: &[&str] = &[
    "type",
    "subtype",
    "role",
    "model",
    "stop_reason",
    "status",
    "source",
    "level",
    "operation",
    "mode",
    "permissionMode",
    "userType",
    "entrypoint",
    "kind",
    "media_type",
    "step_type",
    "originator",
    "phase",
    "effort",
    "summary_mode",
    "approval_policy",
    "sandbox_policy",
    "uuid",
    "id",
    "parentUuid",
    "sessionId",
    "conversationId",
    "conversation_id",
    "message",
    "payload",
    "timestamp",
    "created_at",
    "updated_at",
    "cwd",
    "workspace",
    "content",
    "text",
    "thread_name",
    "aiTitle",
    "customTitle",
    "summary",
    "leafUuid",
    "isSidechain",
    "isMeta",
    "isCompactSummary",
    "subagent",
    "agent_id",
    "parent_thread_id",
    "agent_role",
    "agent_nickname",
    "tool_calls",
    "name",
    "input",
    "arguments",
    "action",
    "command",
    "cmd",
    "file_path",
    "path",
    "filePath",
    "pattern",
    "url",
    "query",
    "description",
    "CommandLine",
    "AbsolutePath",
    "TargetFile",
    "Path",
    "SearchPath",
    "Url",
    "Query",
    "Message",
    "args",
    "call_id",
    "tool_use_id",
    "step_index",
    "replacement_history",
    "exit_code",
    "output",
    "attachment",
    "isSnapshotUpdate",
];

fn structural_value(key: &str, value: &str) -> bool {
    match key {
        "type" | "subtype" | "kind" => matches!(
            value,
            "user"
                | "assistant"
                | "text"
                | "summary"
                | "user_message"
                | "agent_message"
                | "tool_use"
                | "tool_result"
                | "attachment"
                | "queue-operation"
                | "system"
                | "last-prompt"
                | "file-history-snapshot"
                | "mode"
                | "permission-mode"
                | "atis-latch"
                | "progress"
                | "ai-title"
                | "custom-title"
                | "tag"
                | "pr-link"
                | "session-title"
                | "agent-name"
                | "agent-color"
                | "event_msg"
                | "session_meta"
                | "turn_context"
                | "world_state"
                | "compacted"
                | "token_usage_record"
                | "inter_agent_communication_metadata"
                | "response_item"
                | "message"
                | "input_text"
                | "output_text"
                | "input_image"
                | "thinking"
                | "redacted_thinking"
                | "function_call"
                | "function_call_output"
                | "custom_tool_call"
                | "custom_tool_call_output"
                | "reasoning"
                | "local_shell_call"
                | "web_search_call"
                | "image_generation_call"
                | "compaction"
                | "item_completed"
                | "thread_settings_applied"
                | "task_started"
                | "task_complete"
                | "token_count"
                | "turn_aborted"
                | "compact_boundary"
                | "USER_INPUT"
                | "PLANNER_RESPONSE"
                | "GENERIC"
                | "SYSTEM_MESSAGE"
                | "EPHEMERAL_MESSAGE"
                | "CHECKPOINT"
                | "ERROR_MESSAGE"
        ),
        "role" => matches!(
            value,
            "user" | "assistant" | "system" | "developer" | "tool"
        ),
        "source" => matches!(
            value,
            "USER" | "SYSTEM" | "PLANNER" | "AGENT" | "cli" | "vscode" | "exec"
        ),
        "status" => matches!(
            value,
            "DONE" | "SUCCEEDED" | "FAILED" | "RUNNING" | "PENDING" | "completed" | "idle"
        ),
        "name" => matches!(
            value,
            "Bash"
                | "Read"
                | "Write"
                | "Edit"
                | "Grep"
                | "Glob"
                | "PowerShell"
                | "Agent"
                | "shell"
                | "exec_command"
                | "apply_patch"
                | "write_stdin"
        ),
        "model" => matches!(value, "claude-opus-4"),
        _ => false,
    }
}

/// Short identifier shape.
fn is_structural(s: &str) -> bool {
    static ID: OnceLock<Regex> = OnceLock::new();
    static DIGITS: OnceLock<Regex> = OnceLock::new();
    re(&ID, r"^[A-Za-z][A-Za-z0-9_.:-]{0,39}$").is_match(s)
        && !re(&DIGITS, r"[0-9]{4,}").is_match(s)
}

fn is_timestamp(s: &str) -> bool {
    static ISO: OnceLock<Regex> = OnceLock::new();
    re(
        &ISO,
        r"^\d{4}-\d{2}-\d{2}([T ]\d{2}:\d{2}(:\d{2}(\.\d+)?)?(Z|[+-]\d{2}:?\d{2})?)?$",
    )
    .is_match(s)
}

fn looks_like_path(s: &str) -> bool {
    static P: OnceLock<Regex> = OnceLock::new();
    re(&P, r"^(?:[A-Za-z]:[\\/]|\\\\|/|~[\\/]|file://)").is_match(s)
}

pub struct Anonymizer {
    user: String,
    home: String,
    masker: Masker,
    ids: HashMap<String, String>,
    folders: BTreeMap<String, String>,
    /// Ids seen in copied session paths (for `--index` filtering).
    pub seen_ids: BTreeSet<String>,
    /// Cut replaced free text to this many characters (keeps fixtures small).
    pub max_text: Option<usize>,
}

impl Anonymizer {
    pub fn new(user_home: &Path) -> Anonymizer {
        let user = user_home
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        Anonymizer {
            user,
            home: user_home.to_string_lossy().replace('\\', "/"),
            masker: Masker::new(&[]).expect("built-in patterns compile"),
            ids: HashMap::new(),
            folders: BTreeMap::new(),
            seen_ids: BTreeSet::new(),
            max_text: None,
        }
    }

    /// Stable fake UUID for a real one.
    pub fn id(&mut self, real: &str) -> String {
        let key = real.to_ascii_lowercase();
        let n = self.ids.len();
        self.ids
            .entry(key)
            .or_insert_with(|| {
                let h = fnv(real);
                format!(
                    "{:08x}-0000-4000-8000-{:012x}",
                    0xf1c7_0000u32 + n as u32,
                    h & 0xffff_ffff_ffff
                )
            })
            .clone()
    }

    fn map_ids(&mut self, s: &str) -> String {
        let found: Vec<String> = uuid_re()
            .find_iter(s)
            .map(|m| m.as_str().to_string())
            .collect();
        let mut out = s.to_string();
        for f in found {
            let fake = self.id(&f);
            out = out.replace(&f, &fake);
        }
        out
    }

    /// A placeholder folder per distinct real folder, in the same path style.
    pub fn folder(&mut self, real: &str) -> String {
        // Same folder whether written as a path or a file:// URI (Antigravity uses both).
        let mut norm = real.trim_end_matches(['/', '\\']).replace('\\', "/");
        if let Some(rest) = norm.strip_prefix("file://") {
            let rest = percent_decode(rest);
            let drive = rest.trim_start_matches('/');
            norm = if drive.chars().nth(1) == Some(':') {
                drive.to_string()
            } else {
                rest
            };
        }
        let n = self.folders.len();
        let fake = self
            .folders
            .entry(norm.to_ascii_lowercase())
            .or_insert_with(|| format!("work/project-{}", n + 1))
            .clone();
        if real.starts_with("file://") {
            let drive = norm.chars().nth(1) == Some(':');
            return if drive {
                format!("file:///C:/{fake}")
            } else {
                format!("file:///{fake}")
            };
        }
        let windows = real.chars().nth(1) == Some(':') || real.starts_with("\\\\");
        if windows {
            format!("C:\\{}", fake.replace('/', "\\"))
        } else {
            format!("/{fake}")
        }
    }

    /// Replaces a path: the longest known folder prefix becomes its placeholder; the rest of
    /// the path keeps its shape with words replaced.
    fn path(&mut self, s: &str) -> String {
        let s = self.map_ids(s);
        let sep = if s.contains('\\') && !s.starts_with("file://") {
            '\\'
        } else {
            '/'
        };
        let parts: Vec<&str> = s.split(['/', '\\']).collect();
        // Folder = everything up to the last part when it has an extension, else the whole.
        let has_file = parts.last().is_some_and(|p| p.contains('.'));
        let keep = if has_file {
            parts.len() - 1
        } else {
            parts.len()
        };
        let folder = parts[..keep].join(&sep.to_string());
        let mut out = self.folder(&folder);
        if has_file {
            let last = parts[parts.len() - 1];
            let (stem, ext) = last.rsplit_once('.').unwrap_or((last, ""));
            let stem = if uuid_re().is_match(stem) {
                stem.to_string()
            } else {
                self.word(stem)
            };
            out.push(sep);
            out.push_str(&stem);
            if !ext.is_empty() {
                out.push('.');
                out.push_str(
                    if matches!(ext, "json" | "jsonl" | "txt" | "md" | "rs" | "toml") {
                        ext
                    } else {
                        "fixture"
                    },
                );
            }
        }
        out
    }

    /// A token holding an id: the id is mapped and every other run of letters or digits around
    /// it is replaced too (`"D:\Private\<id>.md` or `slug-<id>` would otherwise keep the rest).
    fn id_token(&mut self, t: &str) -> String {
        static RUN: OnceLock<Regex> = OnceLock::new();
        let run = re(&RUN, r"[\p{L}\p{N}_]+");
        let mut out = String::with_capacity(t.len());
        let mut last = 0;
        for m in uuid_re().find_iter(t) {
            out.push_str(
                &run.replace_all(&t[last..m.start()], |c: &regex::Captures| self.word(&c[0])),
            );
            out.push_str(&self.id(m.as_str()));
            last = m.end();
        }
        out.push_str(&run.replace_all(&t[last..], |c: &regex::Captures| self.word(&c[0])));
        out
    }

    fn word(&self, w: &str) -> String {
        WORDS[(fnv(w) % WORDS.len() as u64) as usize].to_string()
    }

    /// Free text: markup tags and `[Bracket]` markers kept, `key=value` keeps the key, every
    /// other word replaced, whitespace and line breaks preserved.
    fn text(&mut self, s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        let mut last = 0;
        let tags: Vec<(usize, usize, String)> = tag_re()
            .find_iter(s)
            .map(|m| {
                let t = m.as_str();
                let name: String = t
                    .trim_start_matches('<')
                    .trim_start_matches('/')
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                    .collect();
                let close = t.starts_with("</");
                let selfc = t.ends_with("/>");
                let name = if matches!(
                    name.as_str(),
                    "command-name"
                        | "command-message"
                        | "command-args"
                        | "local-command-stdout"
                        | "local-command-stderr"
                        | "system-reminder"
                        | "task-notification"
                        | "bash-input"
                        | "bash-stdout"
                        | "bash-stderr"
                        | "environment_context"
                        | "user_instructions"
                        | "permissions"
                        | "guardian_tool_descriptions"
                        | "external_codex_apps_open_page"
                        | "send_user_message_question_reply"
                        | "turn_aborted"
                        | "heartbeat"
                        | "skill"
                        | "USER_REQUEST"
                ) {
                    name.as_str()
                } else {
                    "fixture"
                };
                let kept = format!(
                    "<{}{name}{}>",
                    if close { "/" } else { "" },
                    if selfc { "/" } else { "" }
                );
                (m.start(), m.end(), kept)
            })
            .collect();
        // Fixed headings agents write into the user's place stay readable, so adapters that
        // filter them can be tested on fixtures.
        let mut tags = tags;
        for phrase in KEPT_PHRASES {
            for (start, _) in s.match_indices(phrase) {
                tags.push((start, start + phrase.len(), phrase.to_string()));
            }
        }
        tags.sort_by_key(|t| t.0);
        let mut cursor = 0;
        tags.retain(|t| {
            let keep = t.0 >= cursor;
            if keep {
                cursor = t.1;
            }
            keep
        });
        // `max_text` caps the replaced words only; tags and headings are always kept, so a
        // shortened block still ends with its closing tag.
        let mut budget = self.max_text.unwrap_or(usize::MAX);
        let mut push_words = |this: &mut Self, out: &mut String, seg: &str| {
            let w = this.words(seg);
            let n = w.chars().count().min(budget);
            out.extend(w.chars().take(n));
            budget -= n;
        };
        for (start, end, kept) in tags {
            push_words(self, &mut out, &s[last..start]);
            out.push_str(&kept);
            last = end;
        }
        push_words(self, &mut out, &s[last..]);
        out
    }

    fn words(&mut self, s: &str) -> String {
        static KV: OnceLock<Regex> = OnceLock::new();
        let kv = re(&KV, r"^([a-z_]{1,20})=(.+)$");
        let mut out = String::with_capacity(s.len());
        let mut token = String::new();
        let flush = |this: &mut Self, token: &mut String, out: &mut String| {
            if token.is_empty() {
                return;
            }
            let t = std::mem::take(token);
            if t == "[Message]" || !t.chars().any(char::is_alphanumeric) {
                out.push_str(&t);
            } else if let Some(c) = kv.captures(&t) {
                let key = &c[1];
                out.push_str(if matches!(key, "timestamp" | "sender") {
                    key
                } else {
                    "field"
                });
                out.push_str("=fixture");
            } else if matches!(t.as_str(), "/clear" | "/model" | "/compact" | "/help") {
                out.push_str(&t);
            } else if looks_like_path(&t) {
                out.push_str(&this.path(&t));
            } else if uuid_re().is_match(&t) {
                out.push_str(&this.id_token(&t));
            } else {
                out.push_str(&this.word(&t));
            }
        };
        for ch in s.chars() {
            if ch.is_whitespace() {
                flush(self, &mut token, &mut out);
                out.push(ch);
            } else {
                token.push(ch);
            }
        }
        flush(self, &mut token, &mut out);
        out
    }

    /// One JSON string value under `key` (the nearest object key).
    pub fn string_in(&mut self, key: &str, s: &str) -> String {
        let keep = structural_value(key, s);
        let personal = !self.user.is_empty()
            && s.to_ascii_lowercase()
                .contains(&self.user.to_ascii_lowercase());
        if keep && !personal && self.masker.mask(s).1 == 0 {
            return s.to_string();
        }
        if is_structural(s) && !is_timestamp(s) && !uuid_re().is_match(s) {
            // An identifier outside a structural field: replaced by a word.
            return self.word(s);
        }
        self.string(s)
    }

    /// One JSON string value with no structural meaning assumed.
    pub fn string(&mut self, s: &str) -> String {
        if s.is_empty() || is_timestamp(s) {
            return s.to_string();
        }
        if uuid_re().is_match(s)
            && uuid_re()
                .find(s)
                .is_some_and(|m| m.as_str().len() == s.len())
        {
            return self.map_ids(s);
        }
        if is_structural(s) {
            return self.word(s);
        }
        if looks_like_path(s) && !s.contains(char::is_whitespace) {
            return self.path(s);
        }
        if s.contains(char::is_whitespace) || tag_re().is_match(s) {
            return self.text(s);
        }
        // Opaque token: hash, signature, encoded blob, message id.
        format!("opaque-{:08x}", fnv(s) as u32)
    }

    pub fn value(&mut self, v: &Value) -> Value {
        self.value_in("", v)
    }

    fn value_in(&mut self, key: &str, v: &Value) -> Value {
        match v {
            Value::String(s) => Value::String(self.string_in(key, s)),
            Value::Array(a) => Value::Array(a.iter().map(|x| self.value_in(key, x)).collect()),
            Value::Object(o) => Value::Object(
                o.iter()
                    .map(|(k, x)| {
                        let personal = !self.user.is_empty()
                            && k.to_ascii_lowercase()
                                .contains(&self.user.to_ascii_lowercase());
                        let out_key = if STRUCT_KEYS.contains(&k.as_str()) && !personal {
                            k.clone()
                        } else {
                            format!("field-{:016x}", fnv(k))
                        };
                        (out_key, self.value_in(k, x))
                    })
                    .collect(),
            ),
            other => other.clone(),
        }
    }

    /// One JSONL file; lines that are not JSON become placeholder text.
    pub fn jsonl(&mut self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for line in text.split_inclusive('\n') {
            let (body, nl) = match line.strip_suffix('\n') {
                Some(b) => (b.strip_suffix('\r').unwrap_or(b), "\n"),
                None => (line, ""),
            };
            match serde_json::from_str::<Value>(body) {
                Ok(v) => out.push_str(&serde_json::to_string(&self.value(&v)).expect("serialise")),
                Err(_) => out.push_str(&self.text(body)),
            }
            out.push_str(nl);
        }
        out
    }

    /// Antigravity `annotations/<id>.pbtxt`: title replaced by an octal-escaped UTF-8
    /// placeholder so the decoder is exercised.
    pub fn pbtxt(&mut self, id: &str) -> String {
        let title = format!("Fixture {} 대화", self.word(id));
        let mut esc = String::new();
        for b in title.bytes() {
            if b.is_ascii_alphanumeric() || b == b' ' {
                esc.push(b as char);
            } else {
                esc.push_str(&format!("\\{:03o}", b));
            }
        }
        format!("title: \"{esc}\"\n")
    }

    /// Fails when the output still holds the home path or the user name.
    pub fn check(&self, root: &Path) -> Result<(), String> {
        let mut needles = vec![
            self.home.to_ascii_lowercase(),
            self.home.replace('/', "\\\\").to_ascii_lowercase(),
        ];
        if self.user.len() >= 3 {
            needles.push(self.user.to_ascii_lowercase());
        }
        for path in walk(root) {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .to_ascii_lowercase();
            let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let text = String::from_utf8_lossy(&bytes).to_ascii_lowercase();
            for n in &needles {
                if text.contains(n.as_str()) || rel.contains(n.as_str()) {
                    return Err(format!("{} still contains `{n}`", path.display()));
                }
            }
        }
        Ok(())
    }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        if b[i] == b'%'
            && i + 2 < b.len()
            && let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2]))
        {
            out.push((h * 16 + l) as u8);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Headings Codex writes into user messages; kept verbatim (no personal content).
const KEPT_PHRASES: &[&str] = &[
    "# AGENTS.md instructions for",
    "## My request:",
    "# Files mentioned by the user:",
    "# Applications mentioned",
];

pub fn walk(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(p) = stack.pop() {
        let Ok(meta) = fs::symlink_metadata(&p) else {
            continue;
        };
        if meta.is_dir() {
            if let Ok(rd) = fs::read_dir(&p) {
                for e in rd.flatten() {
                    stack.push(e.path());
                }
            }
        } else if meta.is_file() {
            out.push(p);
        }
    }
    out.sort();
    out
}

/// Maps each path component: UUIDs to fake ids, Claude project slugs to placeholder slugs.
fn rel_out(a: &mut Anonymizer, rel: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    let comps: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().to_string())
        .collect();
    for (i, c) in comps.iter().enumerate() {
        let mapped = if uuid_re().is_match(c) {
            for m in uuid_re().find_iter(c) {
                a.seen_ids.insert(m.as_str().to_ascii_lowercase());
            }
            a.map_ids(c)
        } else if i > 0 && comps[i - 1] == "projects" {
            // Claude slug of the session folder: same rule as Claude (non-alphanumerics → '-').
            format!("C--work-project-{}", (fnv(c) % 1000) + 1)
        } else if let Some(agent) = c.strip_prefix("agent-") {
            let suffix = agent.find('.').map_or("", |i| &agent[i..]);
            let id = agent.split('.').next().unwrap_or(agent);
            format!("agent-{:016x}{suffix}", fnv(id))
        } else if matches!(
            c.as_str(),
            "projects"
                | "subagents"
                | "sessions"
                | "archived_sessions"
                | "session_index.jsonl"
                | "brain"
                | ".system_generated"
                | "logs"
                | "transcript.jsonl"
                | "history.jsonl"
                | "annotations"
        ) || c.bytes().all(|b| b.is_ascii_digit())
        {
            c.clone()
        } else {
            placeholder_filename(a, c)
        };
        out.push(mapped);
    }
    out
}

fn placeholder_filename(a: &Anonymizer, name: &str) -> String {
    let (stem, suffix) = name.rsplit_once('.').unwrap_or((name, ""));
    let stem = a.word(stem);
    match suffix {
        "jsonl" | "json" | "txt" | "md" | "pbtxt" => format!("{stem}.{suffix}"),
        _ => stem,
    }
}

fn copy_file(a: &mut Anonymizer, src: &Path, dst: &Path, agent: &str) -> Result<(), String> {
    fs::create_dir_all(dst.parent().unwrap()).map_err(|e| e.to_string())?;
    let name = src
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let data = fs::read(src).map_err(|e| format!("{}: {e}", src.display()))?;
    let text = String::from_utf8_lossy(&data);
    let out = if name.ends_with(".jsonl") || name.ends_with(".json") {
        if name.ends_with(".json") {
            match serde_json::from_str::<Value>(&text) {
                Ok(v) => serde_json::to_string_pretty(&a.value(&v)).unwrap(),
                Err(_) => a.text(&text),
            }
        } else {
            a.jsonl(&text)
        }
    } else if agent == "agy" && name.ends_with(".pbtxt") {
        let id = name.trim_end_matches(".pbtxt");
        a.pbtxt(id)
    } else if name.ends_with(".txt") || name.ends_with(".md") {
        a.text(&text)
    } else {
        return Err(format!(
            "{}: unsupported file type; refusing to copy it",
            src.display()
        ));
    };
    fs::write(dst, out).map_err(|e| e.to_string())
}

pub struct Args {
    pub agent: String,
    pub home: PathBuf,
    pub out: PathBuf,
    pub paths: Vec<PathBuf>,
    pub index: Vec<PathBuf>,
    pub max_text: Option<usize>,
}

pub fn parse_args(args: &[String]) -> Result<Args, String> {
    let mut it = args.iter();
    let (mut agent, mut home, mut out) = (None, None, None);
    let (mut paths, mut index) = (Vec::new(), Vec::new());
    let mut max_text = None;
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--agent" => agent = Some(val()?),
            "--in" | "--home" => home = Some(PathBuf::from(val()?)),
            "--out" => out = Some(PathBuf::from(val()?)),
            "--index" => index.push(PathBuf::from(val()?)),
            "--max-text" => {
                max_text = Some(val()?.parse().map_err(|_| "--max-text needs a number")?)
            }
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            s => paths.push(PathBuf::from(s)),
        }
    }
    let agent = agent.ok_or("--agent is required")?;
    if !["claude", "codex", "agy"].contains(&agent.as_str()) {
        return Err(format!("unknown agent {agent}"));
    }
    Ok(Args {
        agent,
        home: home.ok_or("--in is required")?,
        out: out.ok_or("--out is required")?,
        paths,
        index,
        max_text,
    })
}

pub fn run(args: &[String]) -> Result<(), String> {
    let mut args = parse_args(args)?;
    if args.paths.is_empty() {
        return Err("give at least one path relative to --in".into());
    }
    let user_home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .ok_or("cannot find the user's home folder")?;
    let mut a = Anonymizer::new(&user_home);
    a.max_text = args.max_text;
    args.home = fs::canonicalize(&args.home).map_err(|e| e.to_string())?;
    let requested = args.out;
    let parent = requested
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let stag = tempfile::Builder::new()
        .prefix(".anonymize-")
        .tempdir_in(parent)
        .map_err(|e| e.to_string())?;
    args.out = stag.path().to_path_buf();
    if requested.exists()
        && fs::read_dir(&requested)
            .map_err(|e| e.to_string())?
            .next()
            .is_some()
    {
        return Err(format!("{} is not empty", requested.display()));
    }

    for rel in &args.paths {
        let src = input_path(&args.home, rel)?;
        let files = if src.is_dir() {
            walk(&src)
        } else {
            vec![src.clone()]
        };
        for f in files {
            let r = f
                .strip_prefix(&args.home)
                .map_err(|e| e.to_string())?
                .to_path_buf();
            let dst = args.out.join(rel_out(&mut a, &r));
            copy_file(&mut a, &f, &dst, &args.agent)?;
        }
    }

    for rel in &args.index {
        let src = input_path(&args.home, rel)?;
        let text = fs::read_to_string(&src).map_err(|e| format!("{}: {e}", src.display()))?;
        let kept: String = text
            .split_inclusive('\n')
            .filter(|l| {
                uuid_re()
                    .find_iter(l)
                    .any(|m| a.seen_ids.contains(&m.as_str().to_ascii_lowercase()))
            })
            .collect();
        let dst = args.out.join(rel_out(&mut a, rel));
        fs::create_dir_all(dst.parent().unwrap()).map_err(|e| e.to_string())?;
        fs::write(&dst, a.jsonl(&kept)).map_err(|e| e.to_string())?;
    }

    if args.agent == "agy" {
        agy_summaries(&mut a, &args.home, &args.out)?;
    }

    a.check(&args.out)?;
    if requested.exists() {
        fs::remove_dir(&requested).map_err(|e| e.to_string())?;
    }
    fs::rename(stag.path(), &requested).map_err(|e| e.to_string())?;
    eprintln!(
        "anonymised {} ids and {} folders into {}",
        a.seen_ids.len(),
        a.folders.len(),
        requested.display()
    );
    Ok(())
}

fn input_path(home: &Path, rel: &Path) -> Result<PathBuf, String> {
    if rel
        .components()
        .any(|component| !matches!(component, std::path::Component::Normal(_)))
    {
        return Err(format!(
            "expected a path relative to the agent store: {}",
            rel.display()
        ));
    }
    let path = fs::canonicalize(home.join(rel)).map_err(|e| e.to_string())?;
    if !path.starts_with(home) {
        return Err("input resolves outside the agent store".into());
    }
    Ok(path)
}

/// Synthetic Antigravity summary DB: only the copied ids, with mapped folders and the real
/// parent links between copied ids; no titles or text from the input.
fn agy_summaries(a: &mut Anonymizer, home: &Path, out: &Path) -> Result<(), String> {
    let real = home.join("conversation_summaries.db");
    let mut rows: Vec<(String, Option<String>, Option<String>, i64)> = Vec::new();
    if real.exists() {
        // Read a private copy; the original is never opened with SQLite (Constitution II).
        let tmp = tempfile::tempdir_in(out).map_err(|e| e.to_string())?;
        for ext in ["", "-wal"] {
            let s = home.join(format!("conversation_summaries.db{ext}"));
            if s.exists() {
                fs::copy(&s, tmp.path().join(format!("s.db{ext}"))).map_err(|e| e.to_string())?;
            }
        }
        let con = rusqlite::Connection::open_with_flags(
            tmp.path().join("s.db"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .map_err(|e| e.to_string())?;
        let mut st = con
            .prepare("SELECT conversation_id, workspace_uris, parent_conversation_id, COALESCE(nesting_depth,0) FROM conversation_summaries")
            .map_err(|e| e.to_string())?;
        let found = st
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        for row in found.flatten() {
            if a.seen_ids.contains(&row.0.to_ascii_lowercase()) {
                rows.push(row);
            }
        }
        drop(st);
        drop(con);
    }
    let mut output = Vec::new();
    for (id, uris, parent, depth) in rows {
        let fid = a.id(&id);
        let uris_out = uris
            .as_deref()
            .and_then(|u| serde_json::from_str::<Vec<String>>(u).ok())
            .map(|v| v.iter().map(|u| a.folder(u)).collect::<Vec<_>>())
            .unwrap_or_default();
        let parent_out = parent.filter(|p| !p.is_empty()).map(|p| a.id(&p));
        output.push(SummaryRow {
            id: fid,
            title: format!("Summary {}", a.word(&id)),
            uris: uris_out,
            parent: parent_out,
            depth,
        });
    }
    write_summaries(out, &output).map_err(|e| e.to_string())
}

pub(crate) struct SummaryRow {
    pub id: String,
    pub title: String,
    pub uris: Vec<String>,
    pub parent: Option<String>,
    pub depth: i64,
}

pub(crate) fn write_summaries(
    out: &Path,
    rows: &[SummaryRow],
) -> Result<(), Box<dyn std::error::Error>> {
    let scratch = tempfile::tempdir_in(out)?;
    let db = scratch.path().join("conversation_summaries.db");
    let mut con = rusqlite::Connection::open(&db)?;
    // `journal_mode` returns the mode actually enabled, including failed switches.
    let mode: String = con.query_row("PRAGMA journal_mode=WAL", [], |row| row.get(0))?;
    if mode != "wal" {
        return Err(format!("summary fixture requires WAL, got {mode}").into());
    }
    con.pragma_update(None, "wal_autocheckpoint", 0)?;
    let tx = con.transaction()?;
    tx.execute_batch(
        "CREATE TABLE conversation_summaries (conversation_id TEXT PRIMARY KEY, title TEXT, preview TEXT, step_count INTEGER, last_modified_time INTEGER, workspace_uris TEXT, status TEXT, source TEXT, project_id TEXT, agent_name TEXT, parent_conversation_id TEXT, nesting_depth INTEGER);
         CREATE TABLE conversation_parents (conversation_id TEXT PRIMARY KEY, parent_conversation_id TEXT);",
    )?;
    for row in rows {
        tx.execute(
            "INSERT INTO conversation_summaries (conversation_id, title, preview, step_count, last_modified_time, workspace_uris, status, source, agent_name, parent_conversation_id, nesting_depth) VALUES (?1, ?2, '', 4, 0, ?3, 'idle', '', NULL, ?4, ?5)",
            rusqlite::params![row.id, row.title, serde_json::to_string(&row.uris)?, row.parent, row.depth],
        )?;
        if let Some(parent) = &row.parent {
            tx.execute(
                "INSERT INTO conversation_parents (conversation_id, parent_conversation_id) VALUES (?1, ?2)",
                rusqlite::params![row.id, parent],
            )?;
        }
    }
    tx.commit()?;
    // Copy before closing the connection so SQLite does not checkpoint the fixture.
    for ext in ["", "-wal"] {
        let name = format!("conversation_summaries.db{ext}");
        fs::copy(scratch.path().join(&name), out.join(&name))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anon() -> Anonymizer {
        Anonymizer::new(Path::new("C:/Users/someone"))
    }

    #[test]
    fn structure_is_kept_and_text_is_replaced() {
        let mut a = anon();
        let line = r#"{"type":"user","cwd":"C:\\Users\\someone\\Dev\\app","message":{"role":"user","content":"please fix the login bug in src/app.rs"},"sessionId":"0c7f2d4e-9a1b-4c3d-8e5f-6a7b8c9d0e1f","timestamp":"2026-12-01T10:00:00.000Z"}"#;
        let out = a.jsonl(line);
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["type"], "user");
        assert_eq!(v["message"]["role"], "user");
        assert_eq!(v["timestamp"], "2026-12-01T10:00:00.000Z");
        assert!(!out.contains("login"));
        assert!(!out.to_lowercase().contains("someone"));
        assert_ne!(v["sessionId"], "0c7f2d4e-9a1b-4c3d-8e5f-6a7b8c9d0e1f");
        assert!(v["cwd"].as_str().unwrap().starts_with("C:\\work\\project-"));
        // Same id maps to the same fake id everywhere.
        let again = a.string("0C7F2D4E-9A1B-4C3D-8E5F-6A7B8C9D0E1F");
        assert_eq!(v["sessionId"], again.to_lowercase().as_str());
    }

    #[test]
    fn markers_and_tags_survive() {
        let mut a = anon();
        let t = a.string("<command-name>/clear</command-name> [Message] timestamp=2026 sender=parent hello there");
        assert!(t.starts_with(
            "<command-name>/clear</command-name> [Message] timestamp=fixture sender=fixture "
        ));
        assert!(!t.contains("hello"));
    }

    #[test]
    fn secrets_and_opaque_tokens_are_replaced() {
        let mut a = anon();
        assert!(
            a.string("sk-ant-api03-FAKEfakeFAKEfake0123456789")
                .starts_with("opaque-")
        );
        assert!(a.string("msg_01ABCDEF2345678").starts_with("opaque-"));
        assert_eq!(a.string_in("model", "claude-opus-4"), "claude-opus-4");
        assert_ne!(
            a.string_in("skills", "my-private-skill"),
            "my-private-skill"
        );
        assert_eq!(a.string_in("name", "Bash"), "Bash");
        assert_ne!(a.string_in("gitBranch", "feature-login"), "feature-login");
        assert_eq!(a.string("someone"), a.string("someone"));
        assert_ne!(a.string("someone"), "someone");
    }

    #[test]
    fn uri_and_path_of_one_folder_map_together() {
        let mut a = anon();
        let p = a.folder("C:\\Users\\someone\\Dev\\app");
        let u = a.folder("file:///C:/Users/someone/Dev/app");
        assert_eq!(p, "C:\\work\\project-1");
        assert_eq!(u, "file:///C:/work/project-1");
        assert_eq!(
            a.folder("file:///c%3A/Users/someone/Dev/app"),
            "file:///C:/work/project-1"
        );
    }

    #[test]
    fn max_text_keeps_closing_tags() {
        let mut a = anon();
        a.max_text = Some(5);
        let out = a.string("<skill>\nlong words here and more words\n</skill>");
        assert!(
            out.starts_with("<skill>") && out.ends_with("</skill>"),
            "{out}"
        );
        assert!(out.len() <= "<skill></skill>".len() + 5);
    }

    #[test]
    fn text_around_an_id_in_one_token_is_replaced() {
        let mut a = anon();
        let id = "0b5e0000-1111-4222-8333-444455556666";
        let out = a.words(&format!("\"D:\\Private\\Resume\\{id}.md\" my-slug-{id}"));
        assert!(!out.contains("Private") && !out.contains("Resume") && !out.contains("slug"));
        assert!(!out.contains(id));
        assert_eq!(out.matches("f1c7").count(), 2);
    }

    #[test]
    fn pbtxt_titles_are_octal_escaped() {
        let mut a = anon();
        let p = a.pbtxt("0c7f2d4e-9a1b-4c3d-8e5f-6a7b8c9d0e1f");
        assert!(p.starts_with("title: \"Fixture "));
        assert!(p.contains("\\3"));
    }
}
