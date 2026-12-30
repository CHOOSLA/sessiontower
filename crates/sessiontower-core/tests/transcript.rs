//! T055: cleaned, paged transcript (data-model `Transcript`, quickstart 7).

mod common;

use serde_json::{Value, json};
use sessiontower_core::{
    adapters::{TOOL_LINE_MAX, adapter},
    mask::{MASK, Masker},
    model::{AgentId, Role, Session, Turn},
    transcript::{PAGE_LIMIT, Transcript, footer},
};
use std::{fs, io::Write, path::Path};

const BIN: &str = "sessiontower";

fn masker() -> Masker {
    Masker::new(&[]).unwrap()
}

fn sessions(agent: AgentId) -> Vec<Session> {
    let reader = adapter(agent);
    let home = common::fixtures().join(agent.as_str()).join("v1");
    let cache = tempfile::tempdir().unwrap();
    let side = reader.side(&home, cache.path());
    let mut out: Vec<_> = reader
        .discover(&home)
        .into_iter()
        .map(|file| {
            let state = common::strict_scan(reader, &file.path).unwrap();
            reader.finish(&file, &state, &side)
        })
        .collect();
    out.sort_by(|a, b| a.transcript.cmp(&b.transcript));
    out
}

/// Text of the records a transcript must leave out: compaction summaries.
fn compaction_summaries(path: &Path) -> Vec<String> {
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|v| v["isCompactSummary"] == true)
        .map(|v| {
            v["message"]["content"]
                .as_str()
                .unwrap_or_default()
                .to_string()
        })
        .collect()
}

/// Checks the page contract and returns the pages without their footers.
fn check_pages(t: &Transcript, pages: &[String]) -> Vec<String> {
    let n = pages.len();
    let reference = t.session.reference();
    pages
        .iter()
        .enumerate()
        .map(|(i, page)| {
            assert!(
                page.chars().count() <= PAGE_LIMIT,
                "page {} has {} characters",
                i + 1,
                page.chars().count()
            );
            let footer = footer(BIN, &reference, i + 1, n);
            assert!(page.ends_with(&footer), "page {} footer: {page:?}", i + 1);
            if i + 1 < n {
                assert!(footer.starts_with(&format!(
                    "— page {}/{n} — next: {BIN} show {reference} --transcript --page {}",
                    i + 1,
                    i + 2
                )));
            } else {
                assert_eq!(footer, format!("— page {n}/{n} — end —\n"));
            }
            page[..page.len() - footer.len()].to_string()
        })
        .collect()
}

/// The turns rendered the way pages render them, for comparing concatenated pages.
fn expected_body(t: &Transcript) -> String {
    let mut body = String::new();
    for turn in &t.turns {
        match turn.role {
            Role::Tool => body.push_str(&format!("· {}\n", turn.text)),
            role => {
                let role = if role == Role::User {
                    "user"
                } else {
                    "assistant"
                };
                let at = sessiontower_core::text::timestamp(turn.at)
                    .map(|at| format!(" · {at}"))
                    .unwrap_or_default();
                body.push_str(&format!(
                    "\n### {role}{at}\n{}\n",
                    turn.text.trim_end_matches('\n')
                ));
            }
        }
    }
    body
}

/// Concatenated page bodies without the page-1 header; a headed turn that starts a page gets
/// back the blank line it has elsewhere.
fn joined(bodies: &[String]) -> String {
    let mut all = String::new();
    for (i, body) in bodies.iter().enumerate() {
        if i > 0 && body.starts_with("### ") {
            all.push('\n');
        }
        all.push_str(body);
    }
    let i = all.find("masked secrets: ").unwrap();
    let end = i + all[i..].find('\n').unwrap() + 1;
    all[end..].to_string()
}

#[test]
fn fixture_transcripts_leave_out_excluded_records_and_keep_every_turn() {
    let masker = masker();
    let mut compactions = 0;
    let mut tools = 0;
    for agent in AgentId::ALL {
        let all = sessions(agent);
        let subagent_texts: Vec<String> = all
            .iter()
            .filter(|s| s.is_subagent)
            .flat_map(|s| adapter(agent).turns(&s.transcript).unwrap().turns)
            .filter(|t| t.role == Role::Assistant && t.text.len() > 40)
            .map(|t| t.text)
            .collect();
        for session in all.iter().filter(|s| !s.is_subagent) {
            let t = Transcript::load(session, &masker).unwrap();
            // Same turns as the adapter's cleaned list (duplicates removed), masked.
            let cleaned = adapter(agent).turns(&session.transcript).unwrap().turns;
            assert_eq!(t.turns.len(), cleaned.len(), "{}", session.reference());
            for turn in &t.turns {
                if turn.role == Role::Tool {
                    tools += 1;
                    assert!(!turn.text.contains('\n'));
                    assert!(turn.text.chars().count() <= TOOL_LINE_MAX);
                }
            }
            let pages = t.pages(BIN);
            assert_eq!(pages, t.pages(BIN), "same input, same pages");
            let bodies = check_pages(&t, &pages);
            assert!(bodies[0].starts_with("# sessiontower transcript v1\n"));
            assert!(bodies[0].contains(&format!("session: {}\n", session.reference())));
            assert!(bodies[0].contains("masked secrets: "));
            assert_eq!(
                joined(&bodies),
                expected_body(&t),
                "{}",
                session.reference()
            );
            let text = pages.concat();
            for summary in compaction_summaries(&session.transcript) {
                compactions += 1;
                assert!(!text.contains(&summary), "compaction summary kept");
            }
            for sub in &subagent_texts {
                assert!(
                    !text.contains(sub.as_str()),
                    "sub-agent text in {}",
                    session.reference()
                );
            }
        }
    }
    assert!(compactions > 0, "fixtures must hold a compaction summary");
    assert!(tools > 0, "fixtures must hold tool calls");
}

fn claude_session(dir: &Path, records: &[Value]) -> Session {
    let path = dir.join("abc.jsonl");
    let mut file = fs::File::create(&path).unwrap();
    for r in records {
        writeln!(file, "{r}").unwrap();
    }
    let mut s = Session::new(AgentId::Claude, "abc", &path).unwrap();
    s.set_title("Paging test").unwrap();
    s.cwd = Some("/work/app".into());
    s
}

fn user(text: &str, at: &str) -> Value {
    json!({"type":"user","timestamp":at,"message":{"content":text}})
}

fn assistant(blocks: Value, at: &str) -> Value {
    json!({"type":"assistant","timestamp":at,"message":{"content":blocks}})
}

#[test]
fn long_transcripts_split_at_turn_boundaries_and_inside_overlong_turns() {
    let dir = tempfile::tempdir().unwrap();
    let mut records = Vec::new();
    for i in 0..60 {
        records.push(user(
            &format!("question {i} {}", "q".repeat(900)),
            "2026-12-08T01:00:00Z",
        ));
        records.push(assistant(
            json!([{"type":"tool_use","name":"Read","input":{"file_path":format!("src/{i}.rs")}},
                   {"type":"text","text":format!("answer {i} {}", "a".repeat(900))}]),
            "2026-12-08T01:00:01Z",
        ));
    }
    let huge: String = (0..1500)
        .map(|i| format!("line {i} 한글 텍스트\n"))
        .collect();
    records.push(user(&huge, "2026-12-08T02:00:00Z"));
    records.push(assistant(
        json!([{"type":"text","text":"done"}]),
        "2026-12-08T02:00:01Z",
    ));
    let session = claude_session(dir.path(), &records);
    let t = Transcript::load(&session, &masker()).unwrap();
    let pages = t.pages(BIN);
    assert!(pages.len() >= 4, "{} pages", pages.len());
    let bodies = check_pages(&t, &pages);
    assert_eq!(joined(&bodies), expected_body(&t));
    // Pages that do not continue an overlong turn start at a turn.
    let mut continued = 0;
    for body in &bodies[1..] {
        if !(body.starts_with("### ") || body.starts_with("· ")) {
            continued += 1;
            assert!(body.starts_with("line "), "{:?}", &body[..40]);
        }
    }
    assert!(continued > 0, "the overlong turn was not split inside");
    let pages2 = t.pages("\"C:/Program Files/session tower/sessiontower.exe\"");
    for page in &pages2 {
        assert!(page.chars().count() <= PAGE_LIMIT);
    }
    assert!(pages2[0].contains("next: \"C:/Program Files/session tower/sessiontower.exe\" show claude:abc --transcript --page 2\n"));
}

#[test]
fn short_transcript_is_one_page_with_end_marker() {
    let dir = tempfile::tempdir().unwrap();
    let session = claude_session(
        dir.path(),
        &[
            user("hello", "2026-12-08T01:00:00Z"),
            assistant(json!([{"type":"text","text":"hi"}]), "2026-12-08T01:00:01Z"),
        ],
    );
    let t = Transcript::load(&session, &masker()).unwrap();
    let pages = t.pages(BIN);
    assert_eq!(pages.len(), 1);
    assert_eq!(
        pages[0],
        "# sessiontower transcript v1\n\
         agent: claude (Claude Code)\n\
         session: claude:abc\n\
         title: Paging test\n\
         folder: /work/app\n\
         time: - → -\n\
         turns: 2 (1 user, 0 tool calls)\n\
         masked secrets: 0\n\
         \n### user · 2026-12-08T01:00:00Z\nhello\n\
         \n### assistant · 2026-12-08T01:00:01Z\nhi\n\
         — page 1/1 — end —\n"
    );
}

#[test]
fn secrets_are_masked_and_counted_in_the_header() {
    let dir = tempfile::tempdir().unwrap();
    let key = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";
    let tool_cmd = format!("{} {key}", "x".repeat(195));
    let mut session = claude_session(
        dir.path(),
        &[
            user(&format!("use {key}"), "2026-12-08T01:00:00Z"),
            assistant(
                json!([{"type":"tool_use","name":"Bash","input":{"command":tool_cmd}},
                       {"type":"text","text":"password = \"two secret words\""}]),
                "2026-12-08T01:00:01Z",
            ),
        ],
    );
    session.set_title(format!("Rotate {key}")).unwrap();
    let t = Transcript::load(&session, &masker()).unwrap();
    // Title, user turn, tool line (masked before the 200-character cut), assistant turn.
    assert_eq!(t.masked, 4);
    let text = t.pages(BIN).concat();
    assert!(!text.contains("ghp_"));
    assert!(!text.contains("two secret words"));
    assert!(text.contains("title: Rotate [secret masked]\n"));
    assert!(text.contains("masked secrets: 4\n"));
    assert_eq!(
        t.turns[1].text,
        format!(
            "Bash: {}",
            format!("{} {MASK}", "x".repeat(195))
                .chars()
                .take(TOOL_LINE_MAX - 6)
                .collect::<String>()
        )
    );
}

#[test]
fn samples_from_the_secret_set_are_masked_in_pages() {
    let fixtures = common::fixtures().join("secrets/claude/projects");
    let masker = masker();
    let mut total = 0;
    for dir in fs::read_dir(fixtures).unwrap() {
        for file in fs::read_dir(dir.unwrap().path()).unwrap() {
            let path = file.unwrap().path();
            let id = path.file_stem().unwrap().to_string_lossy().to_string();
            let session = Session::new(AgentId::Claude, id, &path).unwrap();
            let t = Transcript::load(&session, &masker).unwrap();
            total += t.masked;
            let text = t.pages(BIN).concat();
            assert!(text.contains(&format!("masked secrets: {}\n", t.masked)));
            for sample in fs::read_dir(common::fixtures().join("secrets/samples")).unwrap() {
                let sample = sample.unwrap().path();
                let name = sample.file_name().unwrap().to_string_lossy().to_string();
                if name.ends_with(".expected.txt") || name == "clean.txt" {
                    continue;
                }
                let raw = fs::read_to_string(&sample).unwrap();
                for line in raw.lines().filter(|l| l.len() > 24) {
                    let (masked, n) = masker.mask(line);
                    if n > 0 {
                        assert!(!text.contains(line), "{name} leaked: {line}");
                        let _ = masked;
                    }
                }
            }
        }
    }
    assert!(total > 0);
}

#[test]
fn turns_built_by_hand_page_the_same_way() {
    let session = Session::new(AgentId::Codex, "019b", "unused").unwrap();
    let turns = vec![
        Turn {
            role: Role::User,
            at: None,
            text: "a".into(),
        },
        Turn {
            role: Role::Tool,
            at: None,
            text: "shell: ls".into(),
        },
        Turn {
            role: Role::Tool,
            at: None,
            text: "shell: pwd".into(),
        },
        Turn {
            role: Role::Assistant,
            at: None,
            text: "b".into(),
        },
    ];
    let t = Transcript::from_turns(&session, turns, 0, &masker());
    let page = &t.pages(BIN)[0];
    assert!(
        page.ends_with(
            "\n### user\na\n· shell: ls\n· shell: pwd\n\n### assistant\nb\n— page 1/1 — end —\n"
        ),
        "{page}"
    );
    assert!(page.contains("title: (untitled)\nfolder: -\n"));
}

#[test]
fn sliced_transcript_preserves_flag_and_ref_in_every_pagination_footer() {
    use sessiontower_core::handoff::HandoffSlice;

    let dir = tempfile::tempdir().unwrap();
    let mut records = Vec::new();
    for i in 0..10 {
        records.push(user(
            &format!("question {i} {}", "q".repeat(5000)),
            "2026-12-08T01:00:00Z",
        ));
        records.push(assistant(
            json!([{"type":"tool_use","name":"Read","input":{"file_path":format!("src/{i}.rs")}},
                   {"type":"text","text":format!("answer {i} {}", "a".repeat(5000))}]),
            "2026-12-08T01:00:01Z",
        ));
    }
    let session = claude_session(dir.path(), &records);
    let t = Transcript::load(&session, &masker()).unwrap();

    let last_pages = t
        .pages_with_slice(BIN, Some(HandoffSlice::Last(5)))
        .unwrap();
    assert!(
        last_pages.len() >= 2,
        "expected >= 2 pages, got {}",
        last_pages.len()
    );
    for (i, page) in last_pages.iter().enumerate() {
        assert!(page.chars().count() <= PAGE_LIMIT);
        if i + 1 < last_pages.len() {
            assert!(
                page.contains(&format!(
                    "next: {BIN} show claude:abc --transcript --last 5 --page {}\n",
                    i + 2
                )),
                "page {} footer missing --last 5: {}",
                i + 1,
                page.lines().last().unwrap()
            );
        }
    }

    let from_pages = t
        .pages_with_slice(BIN, Some(HandoffSlice::FromTurn(16)))
        .unwrap();
    assert!(from_pages.len() >= 2);
    assert!(from_pages[0].contains(&format!(
        "next: {BIN} show claude:abc --transcript --from-turn 16 --page 2\n"
    )));

    // Clamped FromTurn > M emits clamped notice and returns the final turn.
    let clamped = t
        .pages_with_slice(BIN, Some(HandoffSlice::FromTurn(999)))
        .unwrap();
    assert!(clamped[0].contains("clamped to Turn #20 of 20"));

    // Unsliced pages match v0.1.0 byte-for-byte.
    assert_eq!(t.pages_with_slice(BIN, None).unwrap(), t.pages(BIN));
}
