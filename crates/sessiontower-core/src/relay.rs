//! Relay opening message and command rendering (data-model `Relay`, contracts/cli.md
//! "Relay opening message").

use crate::{
    config::{Os, command_args},
    handoff::HandoffSlice,
    i18n::I18n,
    mask::Masker,
    model::{Role, Session, Turn, UNTITLED},
    text::{one_line, terminal_line},
};
use std::path::Path;
use unicode_segmentation::UnicodeSegmentation;

/// Longest opening message, in characters (research R6).
pub const OPENING_LIMIT: usize = 1200;
/// Maximum inline steering note length in opening messages.
pub const NOTE_INLINE_MAX: usize = 300;
/// Maximum complete rendered Windows command line length in UTF-16 code units.
pub const WINDOWS_CMD_UTF16_LIMIT: usize = 7_500;
/// Title and folder cuts inside the opening message.
pub const TITLE_MAX: usize = 100;
pub const FOLDER_MAX: usize = 200;
/// Longest `{name}` title part (data-model `AgentSpec.start_cmd`).
pub const NAME_MAX: usize = 100;
/// Characters that double quotes do not protect in every shell (contracts/cli.md), plus the
/// typographic double quotes PowerShell also ends a double-quoted string at.
pub const UNSAFE_PATH_CHARS: [char; 9] = [
    '"', '$', '`', '%', '!', '\u{201C}', '\u{201D}', '\u{201E}', '\u{201F}',
];
/// The tool's own name, used when it is on the agent's PATH.
pub const BIN_NAME: &str = "sessiontower";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelayError {
    /// The load command alone does not fit in the opening message (exit 10).
    TooLong,
    /// The binary's path has a character quotes cannot protect (exit 10).
    UnsafePath(String),
}

/// How the target agent calls this tool (contracts/cli.md `<bin>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bin {
    pub text: String,
    /// Wrapped in double quotes: PowerShell needs `&` before it.
    pub quoted: bool,
}

impl Bin {
    pub fn bare() -> Bin {
        Bin {
            text: BIN_NAME.into(),
            quoted: false,
        }
    }

    /// `exe` is this binary; `resolved` is what `sessiontower` resolves to in the shell the agent
    /// starts from (None when it is not found there).
    pub fn decide(exe: &Path, resolved: Option<&Path>) -> Result<Bin, RelayError> {
        if resolved.is_some_and(|r| same_file(r, exe)) {
            return Ok(Bin::bare());
        }
        Bin::path(exe)
    }

    /// The absolute path form, forward slashes, quoted when needed.
    pub fn path(exe: &Path) -> Result<Bin, RelayError> {
        let exe = std::path::absolute(exe).unwrap_or_else(|_| exe.to_path_buf());
        let raw = exe.to_string_lossy();
        // A backslash is a separator only on Windows; elsewhere it is part of a name, and
        // turning it into `/` would name a different file.
        let mut text = if cfg!(windows) {
            raw.replace('\\', "/")
        } else {
            raw.into_owned()
        };
        // Verbatim prefixes from canonicalized paths: a network share keeps its two slashes.
        if let Some(rest) = text.strip_prefix("//?/UNC/") {
            text = format!("//{rest}");
        } else if let Some(rest) = text.strip_prefix("//?/") {
            text = rest.to_string();
        }
        if text.contains(UNSAFE_PATH_CHARS) || (!cfg!(windows) && text.contains('\\')) {
            return Err(RelayError::UnsafePath(text));
        }
        let quoted = text.chars().any(needs_quotes);
        if quoted {
            text = format!("\"{text}\"");
        }
        Ok(Bin { text, quoted })
    }
}

fn needs_quotes(c: char) -> bool {
    c.is_whitespace() || "'()&;|<>*?[]{}#=,^~@+".contains(c)
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Validates and formats a CLI session reference consistently across `relay` and
/// `show --transcript` pagination footers. Control characters and shell-unsafe characters
/// fail with `RelayError::UnsafePath`.
pub fn format_cli_ref(reference: &str) -> Result<String, RelayError> {
    format_cli_ref_for_os(reference, Os::current())
}

/// OS-parameterized variant of [`format_cli_ref`] for cross-platform tests.
pub fn format_cli_ref_for_os(reference: &str, os: Os) -> Result<String, RelayError> {
    if reference.is_empty()
        || reference.chars().any(char::is_control)
        || reference.contains(UNSAFE_PATH_CHARS)
        || (os != Os::Windows && reference.contains('\\'))
    {
        return Err(RelayError::UnsafePath(reference.to_string()));
    }
    if reference
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || b"-_./:".contains(&c))
    {
        return Ok(reference.to_string());
    }
    Ok(quote(reference, os))
}

/// `<bin> show <agent>:<id> --transcript`.
pub fn load_command(bin: &Bin, session: &Session) -> String {
    format!("{} show {} --transcript", bin.text, session.reference())
}

/// `<bin> show <ref> --transcript [--last <N> | --from-turn <N>]` validated via `format_cli_ref`.
pub fn load_command_with_slice(
    bin: &Bin,
    session: &Session,
    slice: Option<HandoffSlice>,
) -> Result<String, RelayError> {
    let reference = format_cli_ref(&session.reference())?;
    let mut cmd = format!("{} show {reference} --transcript", bin.text);
    match slice {
        Some(HandoffSlice::Last(n)) => {
            cmd.push_str(&format!(" --last {n}"));
        }
        Some(HandoffSlice::FromTurn(n)) => {
            cmd.push_str(&format!(" --from-turn {n}"));
        }
        None | Some(HandoffSlice::Smart | HandoffSlice::Full) => {}
    }
    Ok(cmd)
}

/// Checks that the complete rendered Windows launch command stays within `WINDOWS_CMD_UTF16_LIMIT`
/// UTF-16 code units across both `use_shell = true` and direct `render_args`.
pub fn check_windows_cmd_len(
    template: &str,
    vars: &Vars<'_>,
    use_shell: bool,
) -> Result<(), RelayError> {
    let units = if use_shell {
        render(template, vars, Os::Windows).encode_utf16().count()
    } else {
        let Some(args) = render_args(template, vars, Os::Windows) else {
            return Err(RelayError::TooLong);
        };
        args.iter()
            .map(|a| a.encode_utf16().count() + 3)
            .sum::<usize>()
    };
    if units > WINDOWS_CMD_UTF16_LIMIT {
        return Err(RelayError::TooLong);
    }
    Ok(())
}

/// Sanitizes and masks a steering note before cutting to `NOTE_INLINE_MAX` characters.
/// Returns `(masked_text, was_truncated)`.
pub fn truncate_inline_note(note: &str, masker: &Masker) -> (String, bool) {
    let masked = clean(note, masker);
    if masked.chars().count() > NOTE_INLINE_MAX {
        (cut(&masked, NOTE_INLINE_MAX), true)
    } else {
        (masked, false)
    }
}

/// Shared title resolution helper across briefs, opening messages, and transcripts.
/// Preserves custom 200-char user titles that do not match the clipped first user prompt;
/// recovers the unclipped first user prompt when it was clipped to 200 chars; falls back
/// to `<short-id>` when the transcript is unreadable and the title looks clipped (`>= 190`).
pub fn resolve_masked_title(
    session: &Session,
    turns: Option<&[Turn]>,
    masker: &Masker,
    lang: Option<&I18n>,
) -> String {
    if session.title == UNTITLED {
        return lang.map_or_else(|| UNTITLED.to_string(), |l| l.t("untitled"));
    }
    let resolved = match turns {
        Some(turns) => {
            if let Some(first_user) = turns.iter().find(|t| t.role == Role::User) {
                let raw_line = one_line(&first_user.text);
                if raw_line.chars().count() > 200 {
                    let prefix: String = raw_line.chars().take(200).collect();
                    if prefix.trim() == session.title {
                        raw_line
                    } else {
                        session.title.clone()
                    }
                } else {
                    session.title.clone()
                }
            } else {
                session.title.clone()
            }
        }
        None => {
            if session.title.chars().count() >= 190 {
                return short_id(&session.id);
            }
            session.title.clone()
        }
    };
    clean(&resolved, masker)
}

fn format_bundle_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let text = if cfg!(windows) {
        raw.replace('\\', "/")
    } else {
        raw.into_owned()
    };
    let text = if let Some(rest) = text.strip_prefix("//?/UNC/") {
        format!("//{rest}")
    } else if let Some(rest) = text.strip_prefix("//?/") {
        rest.to_string()
    } else {
        text
    };
    if text.chars().any(char::is_whitespace) {
        format!("\"{text}\"")
    } else {
        text
    }
}

/// Opening message v2 for bundle mode (`Workspace` or `UserTemp`).
/// Never appends `relay-opening-pwsh`. Enforces `<= OPENING_LIMIT` via the reduction ladder.
pub fn opening_message_bundle(
    lang: &I18n,
    session: &Session,
    turns: Option<&[Turn]>,
    masker: &Masker,
    brief_path: &Path,
    transcript_path: &Path,
    note: Option<&str>,
) -> Result<String, RelayError> {
    let brief = format_bundle_path(brief_path);
    let transcript = format_bundle_path(transcript_path);
    let id = short_id(&session.id);
    let full_title = resolve_masked_title(session, turns, masker, Some(lang));
    let title_100 = cut(&full_title, TITLE_MAX);
    let title_40 = cut(&full_title, 40);
    let identities = [
        lang.t_args(
            "relay-identity-no-folder",
            &[
                ("title", title_100.as_str().into()),
                ("id", id.as_str().into()),
            ],
        ),
        lang.t_args(
            "relay-identity-no-folder",
            &[
                ("title", title_40.as_str().into()),
                ("id", id.as_str().into()),
            ],
        ),
        lang.t_args("relay-identity-id-only", &[("id", id.as_str().into())]),
    ];

    let note_variants: Vec<Option<String>> = match note {
        None => vec![None],
        Some(raw) => {
            let masked = clean(raw, masker);
            if masked.is_empty() {
                vec![None]
            } else if masked.chars().count() <= NOTE_INLINE_MAX {
                vec![
                    Some(lang.t_args("relay-opening-bundle-note", &[("note", masked.into())])),
                    Some(lang.t("relay-opening-bundle-note-pointer")),
                ]
            } else {
                vec![Some(lang.t("relay-opening-bundle-note-pointer"))]
            }
        }
    };
    let closing = lang.t("relay-opening-bundle-closing");

    for identity in &identities {
        for note_line in &note_variants {
            let body = lang.t_args(
                "relay-opening-bundle",
                &[
                    ("agent", session.agent.display_name().into()),
                    ("identity", identity.as_str().into()),
                    ("brief", brief.as_str().into()),
                    ("transcript", transcript.as_str().into()),
                ],
            );
            let message = match note_line {
                Some(line) => format!("{body}\n{line}\n{closing}"),
                None => format!("{body}\n{closing}"),
            };
            if message.chars().count() <= OPENING_LIMIT {
                return Ok(message);
            }
        }
    }
    Err(RelayError::TooLong)
}

/// 3-B bundle-less command-mode opening message (`--no-bundle` or `CommandFallback`).
/// Preserves `--last`/`--from-turn`, `format_cli_ref`, and inline masked `--note` (`<= 300` chars).
/// Returns `(message, note_was_truncated)`.
pub fn opening_message_command_mode(
    lang: &I18n,
    session: &Session,
    masker: &Masker,
    bin: &Bin,
    slice: Option<HandoffSlice>,
    note: Option<&str>,
) -> Result<(String, bool), RelayError> {
    let load = load_command_with_slice(bin, session, slice)?;
    let (note_line, truncated) = match note {
        Some(raw) => {
            let (masked, cut_flag) = truncate_inline_note(raw, masker);
            if masked.is_empty() {
                (String::new(), false)
            } else {
                (
                    format!(
                        "\n{}",
                        lang.t_args("relay-opening-bundle-note", &[("note", masked.into())])
                    ),
                    cut_flag,
                )
            }
        }
        None => (String::new(), false),
    };
    let base = opening_message_with_load(lang, session, masker, bin, &load)?;
    let candidate = format!("{base}{note_line}");
    if candidate.chars().count() <= OPENING_LIMIT {
        return Ok((candidate, truncated));
    }
    // Fall back to ID-only identity to try to retain the note line.
    let id = short_id(&session.id);
    let identity = lang.t_args("relay-identity-id-only", &[("id", id.as_str().into())]);
    let pwsh = if bin.quoted {
        format!("\n{}", lang.t("relay-opening-pwsh"))
    } else {
        String::new()
    };
    let slim = lang.t_args(
        "relay-opening",
        &[
            ("agent", session.agent.display_name().into()),
            ("identity", identity.into()),
            ("load", load.as_str().into()),
        ],
    ) + &pwsh
        + &note_line;
    if slim.chars().count() <= OPENING_LIMIT {
        return Ok((slim, truncated));
    }
    Err(RelayError::TooLong)
}

/// First eight characters of the id.
pub fn short_id(id: &str) -> String {
    id.chars().take(8).collect()
}

/// Cuts `s` to at most `max` characters on grapheme boundaries, ending with `…` when cut.
pub fn cut(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out = String::new();
    let mut used = 0;
    for g in s.graphemes(true) {
        let n = g.chars().count();
        if used + n + 1 > max {
            break;
        }
        out.push_str(g);
        used += n;
    }
    out.push('…');
    out
}

/// Keeps the start and end of `s` within `max` characters, joined by `…`.
pub fn cut_middle(s: &str, max: usize) -> String {
    if s.chars().count() <= max || max < 3 {
        return cut(s, max);
    }
    let graphemes: Vec<&str> = s.graphemes(true).collect();
    let budget = max - 1;
    let tail_budget = budget / 2 + budget % 2;
    let head_budget = budget - tail_budget;
    fn take<'a>(iter: impl Iterator<Item = &'a &'a str>, budget: usize) -> Vec<&'a str> {
        let mut out = Vec::new();
        let mut used = 0;
        for g in iter {
            let n = g.chars().count();
            if used + n > budget {
                break;
            }
            out.push(*g);
            used += n;
        }
        out
    }
    let head = take(graphemes.iter(), head_budget).concat();
    let mut tail = take(graphemes.iter().rev(), tail_budget);
    tail.reverse();
    format!("{head}…{}", tail.concat())
}

fn clean(value: &str, masker: &Masker) -> String {
    terminal_line(&one_line(&masker.mask_str(value))).into_owned()
}

/// The masked title shown to the target agent, or the localised "(untitled)".
pub fn masked_title(session: &Session, masker: &Masker, lang: &I18n) -> String {
    if session.title == UNTITLED {
        lang.t("untitled")
    } else {
        clean(&session.title, masker)
    }
}

/// data-model `Relay.opening_message`, following every length rule of contracts/cli.md.
pub fn opening_message(
    lang: &I18n,
    session: &Session,
    masker: &Masker,
    bin: &Bin,
) -> Result<String, RelayError> {
    let load = load_command(bin, session);
    opening_message_with_load(lang, session, masker, bin, &load)
}

fn opening_message_with_load(
    lang: &I18n,
    session: &Session,
    masker: &Masker,
    bin: &Bin,
    load: &str,
) -> Result<String, RelayError> {
    let id = short_id(&session.id);
    let title = cut(&masked_title(session, masker, lang), TITLE_MAX);
    let folder = session
        .cwd
        .as_deref()
        .map(|cwd| cut_middle(&clean(&cwd.to_string_lossy(), masker), FOLDER_MAX));
    let mut identities = Vec::new();
    if let Some(folder) = &folder {
        identities.push(lang.t_args(
            "relay-identity",
            &[
                ("title", title.as_str().into()),
                ("id", id.as_str().into()),
                ("folder", folder.as_str().into()),
            ],
        ));
    }
    identities.push(lang.t_args(
        "relay-identity-no-folder",
        &[("title", title.as_str().into()), ("id", id.as_str().into())],
    ));
    identities.push(lang.t_args("relay-identity-id-only", &[("id", id.as_str().into())]));
    let pwsh = if bin.quoted {
        format!("\n{}", lang.t("relay-opening-pwsh"))
    } else {
        String::new()
    };
    for identity in identities {
        let message = lang.t_args(
            "relay-opening",
            &[
                ("agent", session.agent.display_name().into()),
                ("identity", identity.into()),
                ("load", load.into()),
            ],
        ) + &pwsh;
        if message.chars().count() <= OPENING_LIMIT {
            return Ok(message);
        }
    }
    Err(RelayError::TooLong)
}

/// `{name}`: "relay: <title>" with the title masked and cut to 100 characters.
pub fn session_name(session: &Session, masker: &Masker, lang: &I18n) -> String {
    let title = cut(&masked_title(session, masker, lang), NAME_MAX);
    lang.t_args("relay-session-name", &[("title", title.into())])
}

/// Values substituted into a command template.
#[derive(Debug, Clone, Default)]
pub struct Vars<'a> {
    pub prompt: Option<&'a str>,
    pub name: Option<&'a str>,
}

impl Vars<'_> {
    /// One pass over the template, so a value that contains `{name}` or `{prompt}` is never
    /// substituted again.
    fn substitute(&self, text: &str, quote: impl Fn(&str) -> String) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(i) = rest.find('{') {
            out.push_str(&rest[..i]);
            let tail = &rest[i..];
            let hit = [("{name}", self.name), ("{prompt}", self.prompt)]
                .into_iter()
                .find_map(|(token, value)| match value {
                    Some(value) if tail.starts_with(token) => Some((token, value)),
                    _ => None,
                });
            match hit {
                Some((token, value)) => {
                    out.push_str(&quote(value));
                    rest = &tail[token.len()..];
                }
                None => {
                    out.push('{');
                    rest = &tail[1..];
                }
            }
        }
        out.push_str(rest);
        out
    }
}

/// data-model `Relay.command`: the template as one shell command line, values shell-quoted.
pub fn render(template: &str, vars: &Vars<'_>, os: Os) -> String {
    let text = vars.substitute(template, |v| quote(v, os));
    if os == Os::Windows && text.trim_start().starts_with(['\'', '"']) {
        format!("& {text}")
    } else {
        text
    }
}

/// The template as program and arguments, for `use_shell = false` (no quoting needed).
pub fn render_args(template: &str, vars: &Vars<'_>, os: Os) -> Option<Vec<String>> {
    Some(
        command_args(template, os)?
            .into_iter()
            .map(|arg| vars.substitute(&arg, str::to_string))
            .collect(),
    )
}

/// Quotes one value for the shell that runs agent commands: PowerShell on Windows; elsewhere
/// `sh`, bash, zsh and fish, which all read this form the same way (see `launch::shell`).
pub fn quote(value: &str, os: Os) -> String {
    if !value.is_empty()
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_./:".contains(&c))
    {
        return value.into();
    }
    let mut quoted = String::with_capacity(value.len() + 2);
    quoted.push('\'');
    for c in value.chars() {
        match c {
            // PowerShell ends a single-quoted string at any of its five single quotes; doubling
            // one keeps it literal.
            '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}' if os == Os::Windows => {
                quoted.push(c);
                quoted.push(c);
            }
            // POSIX shells: close the quotes, add an escaped character, reopen. Backslashes are
            // escaped outside the quotes too, because fish reads `\\` and `\'` inside them.
            '\'' | '\\' if os != Os::Windows => {
                quoted.push_str("'\\");
                quoted.push(c);
                quoted.push('\'');
            }
            _ => quoted.push(c),
        }
    }
    quoted.push('\'');
    quoted
}
