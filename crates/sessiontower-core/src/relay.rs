//! Relay opening message and command rendering (data-model `Relay`, contracts/cli.md
//! "Relay opening message").

use crate::{
    config::{Os, command_args},
    i18n::I18n,
    mask::Masker,
    model::{Session, UNTITLED},
    text::{one_line, terminal_line},
};
use std::path::Path;
use unicode_segmentation::UnicodeSegmentation;

/// Longest opening message, in characters (research R6).
pub const OPENING_LIMIT: usize = 1200;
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

/// `<bin> show <agent>:<id> --transcript`.
pub fn load_command(bin: &Bin, session: &Session) -> String {
    format!("{} show {} --transcript", bin.text, session.reference())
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
                ("load", load.as_str().into()),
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
