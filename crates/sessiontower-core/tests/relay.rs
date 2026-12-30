//! T056: relay opening message, `<bin>` and command rendering (contracts/cli.md Rules).

use sessiontower_core::{
    config::Os,
    i18n::{I18n, shipped},
    mask::Masker,
    model::{AgentId, Session},
    relay::{
        Bin, FOLDER_MAX, OPENING_LIMIT, RelayError, TITLE_MAX, Vars, cut, cut_middle, load_command,
        opening_message, quote, render, render_args, session_name,
    },
};
use std::path::{Path, PathBuf};

const KO: &str = r#"
untitled = (제목 없음)
relay-opening =
    { "[" }sessiontower] 내 { $agent } 대화 { $identity }를 이어서 해 줘.
    먼저 이 명령으로 불러와: { $load }
    대화가 여러 페이지로 나오니 모든 페이지를 읽어 줘 (각 페이지 끝에 다음 페이지 명령이 있어).
    그다음 무엇이 정해졌고 다음에 할 일이 무엇인지 몇 줄로 말하고 이어서 진행해 줘.
    명령을 실행할 수 없으면 추측하지 말고 그렇다고 말해 줘.
relay-identity = "{ $title }" ({ $id }, 폴더: { $folder })
relay-identity-no-folder = "{ $title }" ({ $id })
relay-identity-id-only = { $id }
relay-opening-pwsh = PowerShell에서는 따옴표로 감싼 경로 앞에 &를 붙여.
relay-session-name = relay: { $title }
"#;

fn langs() -> Vec<I18n> {
    let en = shipped().iter().find(|(l, _)| *l == "en").unwrap().1;
    vec![
        I18n::new("en"),
        I18n::from_sources("ko", &[("en", en), ("ko", KO)]),
    ]
}

fn masker() -> Masker {
    Masker::new(&[]).unwrap()
}

fn session(title: &str, cwd: Option<&str>) -> Session {
    let mut s = Session::new(
        AgentId::Claude,
        "f7052d35-1234-4000-8000-000000000000",
        "x.jsonl",
    )
    .unwrap();
    s.set_title(title).unwrap();
    s.cwd = cwd.map(PathBuf::from);
    s
}

/// `<dir>/<folder>/sessiontower[.exe]`, from the folder's long path: on Windows runners TEMP is
/// an 8.3 short name such as `RUNNER~1`, and a `~` makes the path quoted.
fn exe_in(dir: &Path, folder: &str) -> PathBuf {
    let long = std::fs::canonicalize(dir).unwrap();
    let long = long
        .to_str()
        .and_then(|text| {
            text.strip_prefix(r"\\?\UNC\")
                .map(|share| format!(r"\\{share}"))
                .or_else(|| text.strip_prefix(r"\\?\").map(str::to_string))
        })
        .map(PathBuf::from)
        .unwrap_or(long);
    let name = if cfg!(windows) {
        "sessiontower.exe"
    } else {
        "sessiontower"
    };
    long.join(folder).join(name)
}

#[test]
fn opening_message_names_source_and_load_command_without_transcript() {
    for lang in langs() {
        let s = session("Fix login redirect", Some("/home/u/app"));
        let msg = opening_message(&lang, &s, &masker(), &Bin::bare()).unwrap();
        assert!(msg.starts_with("[sessiontower] "), "{msg}");
        assert!(msg.contains("Claude Code"));
        assert!(msg.contains("\"Fix login redirect\" (f7052d35, "));
        assert!(msg.contains("/home/u/app"));
        assert!(msg.contains(
            "sessiontower show claude:f7052d35-1234-4000-8000-000000000000 --transcript"
        ));
        assert!(msg.chars().count() <= OPENING_LIMIT);
        assert!(!msg.contains("PowerShell"));
        if lang.lang() == "en" {
            assert_eq!(
                msg,
                "[sessiontower] Continue my Claude Code conversation \"Fix login redirect\" (f7052d35, folder: /home/u/app).\n\
                 Load it first by running: sessiontower show claude:f7052d35-1234-4000-8000-000000000000 --transcript\n\
                 It prints the conversation in pages; read every page (each page ends with the command for the next).\n\
                 Then tell me in a few lines what was decided and what is next, and continue from there.\n\
                 If you cannot run the command, say so instead of guessing."
            );
        }
    }
}

#[test]
fn long_titles_and_folders_are_cut_and_the_message_stays_within_the_limit() {
    let title = "제목".repeat(300);
    let folder = format!("/{}", "폴더/".repeat(400));
    for lang in langs() {
        let s = session(&title, Some(&folder));
        let msg = opening_message(&lang, &s, &masker(), &Bin::bare()).unwrap();
        assert!(
            msg.chars().count() <= OPENING_LIMIT,
            "{}",
            msg.chars().count()
        );
        let cut_title = cut(&title, TITLE_MAX);
        assert_eq!(cut_title.chars().count(), TITLE_MAX);
        assert!(cut_title.ends_with('…'));
        assert!(msg.contains(&format!("\"{cut_title}\"")));
        let cut_folder = cut_middle(&folder, FOLDER_MAX);
        assert_eq!(cut_folder.chars().count(), FOLDER_MAX);
        assert!(msg.contains(&cut_folder), "{msg}");
    }
    // Grapheme boundaries: a family emoji is never split.
    let family = "👨‍👩‍👧".repeat(50);
    let c = cut(&family, TITLE_MAX);
    assert!(c.chars().count() <= TITLE_MAX);
    assert!(c.trim_end_matches('…').chars().count().is_multiple_of(5));
}

/// A binary path whose `<bin>` text is exactly `len` characters.
fn bin_of_len(dir: &Path, len: usize) -> Bin {
    let base = Bin::path(&exe_in(dir, "")).unwrap().text.chars().count();
    let bin = Bin::path(&exe_in(dir, &"b".repeat(len - base - 1))).unwrap();
    assert_eq!(bin.text.chars().count(), len);
    bin
}

#[test]
fn folder_then_title_are_dropped_and_an_oversized_load_command_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let s = session(&"t".repeat(90), Some(&format!("/{}", "f".repeat(190))));
    let mut no_folder = session(&"t".repeat(90), None);
    no_folder.id = s.id.clone();
    let mut id_only = no_folder.clone();
    id_only.title = sessiontower_core::model::UNTITLED.into();
    for lang in langs() {
        let len = |s: &Session| {
            opening_message(&lang, s, &masker(), &Bin::bare())
                .unwrap()
                .chars()
                .count()
        };
        let bare = Bin::bare().text.chars().count();
        let full = len(&s);
        let without_folder = len(&no_folder);
        let untitled = lang.t("untitled").chars().count() + 2; // quotes
        let id = len(&id_only) - untitled - " (f7052d35)".chars().count() + "f7052d35".len();
        assert!(full > without_folder);
        // Too long with the folder, fits without it.
        let bin = bin_of_len(dir.path(), bare + OPENING_LIMIT - without_folder);
        let msg = opening_message(&lang, &s, &masker(), &bin).unwrap();
        assert_eq!(msg.chars().count(), OPENING_LIMIT);
        assert!(!msg.contains("ffff"), "folder should be left out");
        assert!(msg.contains("tttt"));
        // Too long with the title, fits with the short id only.
        let bin = bin_of_len(dir.path(), bare + OPENING_LIMIT - without_folder + 1);
        let msg = opening_message(&lang, &s, &masker(), &bin).unwrap();
        assert!(msg.chars().count() <= OPENING_LIMIT);
        assert!(!msg.contains("tttt"), "title should be left out");
        assert!(msg.contains("f7052d35"));
        assert!(
            msg.contains(&load_command(&bin, &s)),
            "load command is never cut"
        );
        // The load command alone cannot fit.
        let bin = bin_of_len(dir.path(), bare + OPENING_LIMIT - id + 1);
        assert_eq!(
            opening_message(&lang, &s, &masker(), &bin),
            Err(RelayError::TooLong)
        );
        let bin = bin_of_len(dir.path(), bare + OPENING_LIMIT - id);
        assert!(opening_message(&lang, &s, &masker(), &bin).is_ok());
    }
}

#[test]
fn bin_is_bare_when_the_name_resolves_to_this_binary_else_an_absolute_path() {
    let dir = tempfile::tempdir().unwrap();
    let exe = exe_in(dir.path(), "bin");
    std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
    std::fs::write(&exe, b"").unwrap();
    assert_eq!(Bin::decide(&exe, Some(&exe)).unwrap(), Bin::bare());
    let other = exe_in(dir.path(), "other");
    let bin = Bin::decide(&exe, Some(&other)).unwrap();
    assert!(!bin.quoted);
    assert!(!bin.text.contains('\\'));
    assert!(bin.text.ends_with("/bin/sessiontower") || bin.text.ends_with("/bin/sessiontower.exe"));
    assert!(Path::new(&bin.text).is_absolute() || bin.text.starts_with('/'));
    assert_eq!(Bin::decide(&exe, None).unwrap(), bin);

    // A space: double-quoted, and the message tells PowerShell users to add `&`.
    let spaced = Bin::path(&exe_in(dir.path(), "Jane Doe/apps")).unwrap();
    assert!(spaced.quoted);
    assert!(spaced.text.starts_with('"') && spaced.text.ends_with('"'));
    assert!(spaced.text.contains("Jane Doe/apps/sessiontower"));
    for lang in langs() {
        let s = session("t", None);
        let msg = opening_message(&lang, &s, &masker(), &spaced).unwrap();
        assert!(msg.contains(&format!("{} show claude:", spaced.text)));
        assert!(msg.lines().last().unwrap().contains('&'), "{msg}");
    }
}

#[cfg(windows)]
#[test]
fn verbatim_prefixes_are_dropped_and_a_share_keeps_its_slashes() {
    let share = Bin::path(Path::new(r"\\?\UNC\srv\share\bin\sessiontower.exe")).unwrap();
    assert_eq!(share.text, "//srv/share/bin/sessiontower.exe");
    let drive = Bin::path(Path::new(r"\\?\C:\apps\sessiontower.exe")).unwrap();
    assert_eq!(drive.text, "C:/apps/sessiontower.exe");
}

#[test]
fn paths_with_characters_quotes_cannot_protect_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    for c in ['"', '$', '`', '%', '!'] {
        let exe = exe_in(dir.path(), &format!("a{c}b"));
        assert!(
            matches!(Bin::path(&exe), Err(RelayError::UnsafePath(_))),
            "{c}"
        );
    }
}

#[test]
fn title_is_masked_in_the_message_and_in_the_session_name() {
    let key = "sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789";
    let s = session(&format!("Rotate {key} {}", "n".repeat(200)), None);
    for lang in langs() {
        let msg = opening_message(&lang, &s, &masker(), &Bin::bare()).unwrap();
        assert!(!msg.contains("sk-ant-"));
        assert!(msg.contains("Rotate [secret masked]"));
        let name = session_name(&s, &masker(), &lang);
        assert!(name.starts_with("relay: Rotate [secret masked] nnn"));
        assert!(!name.contains("sk-ant"));
        let title_part = name.strip_prefix("relay: ").unwrap();
        assert_eq!(title_part.chars().count(), 100);
        assert!(title_part.ends_with('…'));
    }
    // Untitled sessions use the localised placeholder.
    let mut s = session("x", None);
    s.title = sessiontower_core::model::UNTITLED.into();
    let msg = opening_message(&langs()[1], &s, &masker(), &Bin::bare()).unwrap();
    assert!(msg.contains("\"(제목 없음)\""));
}

#[test]
fn commands_are_rendered_with_shell_quoted_values() {
    let prompt = "it's \"quoted\"\nsecond line $HOME";
    let vars = Vars {
        prompt: Some(prompt),
        name: Some("relay: a b"),
    };
    assert_eq!(
        render("claude -n {name} {prompt}", &vars, Os::Linux),
        "claude -n 'relay: a b' 'it'\\''s \"quoted\"\nsecond line $HOME'"
    );
    assert_eq!(
        render("claude -n {name} {prompt}", &vars, Os::Windows),
        "claude -n 'relay: a b' 'it''s \"quoted\"\nsecond line $HOME'"
    );
    assert_eq!(render("codex", &vars, Os::Linux), "codex");
    assert_eq!(
        render(
            "'C:/My Tools/codex.exe' {prompt}",
            &Vars::default(),
            Os::Windows
        ),
        "& 'C:/My Tools/codex.exe' {prompt}"
    );
    assert_eq!(quote("plain-word_1.2/x:y", Os::Linux), "plain-word_1.2/x:y");
    assert_eq!(quote("", Os::Windows), "''");
    assert_eq!(quote("a\u{2019}b", Os::Windows), "'a\u{2019}\u{2019}b'");
    assert_eq!(
        quote("x\u{201A}y\u{201B}z", Os::Windows),
        "'x\u{201A}\u{201A}y\u{201B}\u{201B}z'"
    );
    // Backslashes go outside the quotes, where sh and fish both read `\\` as one.
    assert_eq!(quote("a\\'b", Os::Linux), "'a'\\\\''\\''b'");
    // Without a shell every value is one argument, unquoted.
    assert_eq!(
        render_args("agy -i {prompt}", &vars, Os::Linux).unwrap(),
        vec!["agy".to_string(), "-i".into(), prompt.into()]
    );
    // A prompt that contains `{name}` is not substituted twice.
    let tricky = Vars {
        prompt: Some("say {name}"),
        name: Some("n"),
    };
    assert_eq!(
        render("x -n {name} {prompt}", &tricky, Os::Linux),
        "x -n n 'say {name}'"
    );
}

/// Titles that try to end the quotes, run through the real shells that will read them.
const HOSTILE: [&str; 6] = [
    "fix ‚; echo INJECTED; ‚",
    "fix ‛; echo INJECTED; ‛",
    "it's ’; echo INJECTED; ‘",
    "x\\'; echo INJECTED #",
    "a\\\\'b $(echo INJECTED) `echo INJECTED` $HOME",
    "two\nlines \"quoted\" %PATH% !x",
];

fn round_trip(shell: &str, args: &[&str], os: Os) -> bool {
    let mut ran = false;
    for value in HOSTILE {
        let script = match os {
            Os::Windows => format!("[Console]::Out.Write({})", quote(value, os)),
            _ => format!("printf '%s' {}", quote(value, os)),
        };
        let Ok(out) = std::process::Command::new(shell)
            .args(args)
            .arg(&script)
            .output()
        else {
            return false;
        };
        let printed = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
        assert_eq!(printed, value, "{shell} read {script:?} differently");
        ran = true;
    }
    ran
}

#[test]
fn hostile_values_survive_the_real_shells() {
    if cfg!(windows) {
        let mut ran = false;
        for shell in ["pwsh", "powershell"] {
            ran |= round_trip(
                shell,
                &["-NoProfile", "-NonInteractive", "-Command"],
                Os::Windows,
            );
        }
        assert!(ran, "no PowerShell to test with");
    } else {
        assert!(round_trip("sh", &["-c"], Os::Linux));
        for shell in ["bash", "zsh", "fish", "dash"] {
            round_trip(shell, &["-c"], Os::Linux);
        }
    }
}

// ---------------------------------------------------------------- US1 (T010) ---

#[test]
fn opening_message_bundle_and_reduction_ladder_omit_pwsh_hint() {
    use sessiontower_core::relay::opening_message_bundle;

    let en = I18n::new("en");
    let s = session("Fix login redirect", Some("/repo"));
    let brief = Path::new("/my repo/.sessiontower/handoff/b1/BRIEF.md");
    let transcript = Path::new("/my repo/.sessiontower/handoff/b1/TRANSCRIPT.md");
    let msg = opening_message_bundle(
        &en,
        &s,
        None,
        &masker(),
        brief,
        transcript,
        Some("Keep public API intact"),
    )
    .unwrap();
    assert!(msg.starts_with("[sessiontower] "));
    assert!(msg.contains("Fix login redirect"));
    assert!(msg.contains("Keep public API intact"));
    assert!(msg.contains("\"/my repo/.sessiontower/handoff/b1/BRIEF.md\""));
    assert!(!msg.contains("PowerShell"));
    assert!(msg.chars().count() <= OPENING_LIMIT);

    // Long note (> 300 chars) switches to Steering instruction pointer.
    let long_note = format!(
        "secret ghp_abcdefghijklmnopqrstuvwxyz0123456789 {}",
        "n".repeat(400)
    );
    let msg_long = opening_message_bundle(
        &en,
        &s,
        None,
        &masker(),
        brief,
        transcript,
        Some(&long_note),
    )
    .unwrap();
    assert!(!msg_long.contains("ghp_"));
    assert!(!msg_long.contains(&"n".repeat(50)));
    assert!(msg_long.contains("Steering instruction"));
    assert!(msg_long.chars().count() <= OPENING_LIMIT);
}

#[test]
fn format_cli_ref_and_windows_utf16_limit_and_3b_command_mode() {
    use sessiontower_core::handoff::HandoffSlice;
    use sessiontower_core::model::{Role, Turn};
    use sessiontower_core::relay::{
        check_windows_cmd_len, format_cli_ref_for_os, opening_message_command_mode,
        resolve_masked_title,
    };

    assert_eq!(
        format_cli_ref_for_os("claude:abc123", Os::Linux).unwrap(),
        "claude:abc123"
    );
    assert_eq!(
        format_cli_ref_for_os("claude:my id", Os::Linux).unwrap(),
        "'claude:my id'"
    );
    assert!(matches!(
        format_cli_ref_for_os("claude:bad\nid", Os::Linux),
        Err(RelayError::UnsafePath(_))
    ));
    assert!(matches!(
        format_cli_ref_for_os("claude:a$b", Os::Linux),
        Err(RelayError::UnsafePath(_))
    ));

    // resolve_masked_title preserves custom 200-char user title vs clipped first user prompt.
    let custom_200 = "C".repeat(200);
    let s_custom = session(&custom_200, None);
    let first_user = vec![Turn {
        role: Role::User,
        at: None,
        text: "U".repeat(240),
    }];
    assert_eq!(
        resolve_masked_title(&s_custom, Some(&first_user), &masker(), None),
        custom_200
    );
    let clipped_title = "U".repeat(200);
    let s_clipped = session(&clipped_title, None);
    assert_eq!(
        resolve_masked_title(&s_clipped, Some(&first_user), &masker(), None)
            .chars()
            .count(),
        240
    );
    assert_eq!(
        resolve_masked_title(&s_clipped, None, &masker(), None),
        "f7052d35"
    );

    // Windows UTF-16 limit check across use_shell=true and false.
    let ok_vars = Vars {
        prompt: Some("short"),
        name: None,
    };
    assert!(check_windows_cmd_len("codex {prompt}", &ok_vars, true).is_ok());
    assert!(check_windows_cmd_len("codex {prompt}", &ok_vars, false).is_ok());
    let huge = "a".repeat(8000);
    let bad_vars = Vars {
        prompt: Some(&huge),
        name: None,
    };
    assert_eq!(
        check_windows_cmd_len("codex {prompt}", &bad_vars, true),
        Err(RelayError::TooLong)
    );
    assert_eq!(
        check_windows_cmd_len("codex {prompt}", &bad_vars, false),
        Err(RelayError::TooLong)
    );

    // 3-B bundle-less command mode preserves --last and cuts >300-char note.
    let en = I18n::new("en");
    let s = session("Cmd mode", Some("/repo"));
    let (cmd_msg, truncated) = opening_message_command_mode(
        &en,
        &s,
        &masker(),
        &Bin::bare(),
        Some(HandoffSlice::Last(5)),
        Some(&"z".repeat(350)),
    )
    .unwrap();
    assert!(truncated);
    assert!(cmd_msg.contains("--transcript --last 5"));
    assert!(cmd_msg.contains('…'));
    assert!(cmd_msg.chars().count() <= OPENING_LIMIT);
}
