use sessiontower_core::model::{AgentId, ListScope, Session};
use sessiontower_core::search::{Query, search};

fn row(id: &str, title: &str, last_at: i64, messages: &[&str]) -> Session {
    let mut session = Session::new(AgentId::Claude, id, "transcript").unwrap();
    session.set_title(title).unwrap();
    session.last_at = Some(last_at);
    session.cwd = Some("/work/Relay".into());
    session.user_texts = messages.iter().map(|text| text.to_string()).collect();
    session
}

#[test]
fn all_words_are_required_but_can_hit_different_messages() {
    let sessions = [
        row("match", "Notes", 1, &["Only ZEBRA", "and Xylophone"]),
        row("miss", "Notes", 2, &["Only zebra"]),
        row("unrelated", "Notes", 3, &["Nothing"]),
    ];
    let hits = search(
        &sessions,
        &Query::parse("dir:relay zebra xylophone"),
        &ListScope::All,
    );
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].session.id, "match");
    assert_eq!(hits[0].via_message, Some("Only ZEBRA"));
    assert!(
        search(
            &sessions,
            &Query::parse("dir:unrelated zebra"),
            &ListScope::All
        )
        .is_empty()
    );
    assert!(
        search(
            &sessions,
            &Query::parse(""),
            &ListScope::CurrentFolder("/work".into()),
        )
        .is_empty()
    );
}

#[test]
fn field_hits_come_first_then_recency_breaks_ties() {
    let sessions = [
        row("older-field", "zebra xylophone", 1, &[]),
        row("older-message", "Notes", 2, &["zebra xylophone"]),
        row("newer-field", "zebra xylophone", 3, &[]),
        row("newer-message", "Notes", 4, &["zebra xylophone"]),
    ];
    let hits = search(&sessions, &Query::parse("zebra xylophone"), &ListScope::All);
    let ids: Vec<_> = hits.iter().map(|hit| hit.session.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "newer-field",
            "older-field",
            "newer-message",
            "older-message"
        ]
    );
    assert_eq!(hits[0].via_message, None);
    assert_eq!(hits[2].via_message, Some("zebra xylophone"));
}

#[test]
fn preview_uses_the_line_matching_the_most_message_words() {
    let sessions = [row(
        "multi-line",
        "checkpoint",
        1,
        &["zebra\nxylophone", "intro\nXYLOPHONE and zebra\noutro"],
    )];
    let hits = search(
        &sessions,
        &Query::parse("chkpnt zebra xylophone"),
        &ListScope::All,
    );
    assert_eq!(hits[0].via_message, Some("XYLOPHONE and zebra"));
}

#[test]
fn agent_prefix_filters_by_id_or_display_name_and_is_excluded_from_terms() {
    let mut claude = row("c1", "login flow", 3, &[]);
    claude.agent = AgentId::Claude;
    let mut codex = row("x1", "login flow", 2, &[]);
    codex.agent = AgentId::Codex;
    let mut agy = row("a1", "login flow", 1, &[]);
    agy.agent = AgentId::Agy;
    let sessions = [claude, codex, agy];

    let q = Query::parse("agent:co login");
    assert_eq!(q.terms(), ["login"]);
    let hits = search(&sessions, &q, &ListScope::All);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].session.id, "x1");

    let q_display = Query::parse("AGENT:antigravity DIR:relay");
    assert!(q_display.terms().is_empty());
    let hits = search(&sessions, &q_display, &ListScope::All);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].session.id, "a1");
}
