//! Secret masking for every machine-readable output and the relay opening message
//! (FR-018, research R15). Best effort: only known formats are recognised.

use regex::{Captures, Regex};
use std::borrow::Cow;

/// Replacement text for a masked secret.
pub const MASK: &str = "[secret masked]";

/// Whole-match patterns: the full match is a secret.
const WHOLE: &[&str] = &[
    // PEM private key blocks, any key type.
    // Indexed user messages may end before the closing marker.
    r"(?s)-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----.*?(?:-----END [A-Z0-9 ]*PRIVATE KEY-----|\z)",
    r"\bsk-ant-[A-Za-z0-9_-]{20,}",
    r"\bsk-(?:proj-)?[A-Za-z0-9_-]{20,}",
    r"\bgh[pousr]_[A-Za-z0-9]{36,}",
    r"\bgithub_pat_[A-Za-z0-9_]{22,}",
    r"\bxox[baprs]-[A-Za-z0-9-]{10,}",
    r"\bAKIA[0-9A-Z]{16}\b",
    r"\bAIza[0-9A-Za-z_-]{35,}",
    // JWT: three base64url parts, the first two being JSON objects.
    r"\beyJ[A-Za-z0-9_-]{5,}\.eyJ[A-Za-z0-9_-]{5,}\.[A-Za-z0-9_-]{5,}",
];

/// `Authorization: Bearer <value>`: group 1 is kept, group 2 is the secret.
const BEARER: &str = r"(?i)(authorization\s*:\s*bearer\s+)([A-Za-z0-9._~+/=-]{8,})";

/// `name = value`, `name: value` and `"name": "value"` where the name mentions a credential:
/// Preserve the assignment and surrounding quotes while masking the complete value.
const ASSIGNMENT: &str = r#"(?i)(\b[A-Za-z0-9_.-]*(?:password|passwd|secret|token|api_key|apikey)[A-Za-z0-9_.-]*["']?\s*[:=]\s*)(?:"((?:\\.|[^"\\])*)"|'((?:\\.|[^'\\])*)'|([^\s"',;]{4,}))"#;

/// Values next to a credential-like name that are not secrets.
fn is_plain_value(v: &str) -> bool {
    v.chars().all(|c| c.is_ascii_digit())
        || matches!(
            v.to_ascii_lowercase().as_str(),
            "true" | "false" | "null" | "none" | "nil" | "undefined"
        )
        || v.starts_with('$') // a variable reference, not a value
        || v.starts_with('[') // already masked, or a placeholder
        || v.starts_with('<')
}

#[derive(Debug, Clone)]
pub struct Masker {
    whole: Vec<Regex>,
    bearer: Regex,
    assignment: Regex,
}

impl Masker {
    /// Built-in patterns plus the user's `relay.extra_secret_patterns` (whole-match).
    pub fn new(extra: &[String]) -> Result<Self, regex::Error> {
        let mut whole = WHOLE
            .iter()
            .map(|p| Regex::new(p))
            .collect::<Result<Vec<_>, _>>()?;
        for p in extra {
            whole.push(Regex::new(p)?);
        }
        Ok(Masker {
            whole,
            bearer: Regex::new(BEARER)?,
            assignment: Regex::new(ASSIGNMENT)?,
        })
    }

    /// Returns the masked text and how many secrets were replaced.
    pub fn mask<'a>(&self, text: &'a str) -> (Cow<'a, str>, u32) {
        let mut out: Cow<'a, str> = Cow::Borrowed(text);
        let mut count = 0u32;

        for re in &self.whole {
            if !re.is_match(&out) {
                continue;
            }
            let replaced = re.replace_all(&out, |_: &Captures| {
                count += 1;
                MASK
            });
            out = Cow::Owned(replaced.into_owned());
        }

        if self.bearer.is_match(&out) {
            let replaced = self.bearer.replace_all(&out, |c: &Captures| {
                count += 1;
                format!("{}{MASK}", &c[1])
            });
            out = Cow::Owned(replaced.into_owned());
        }

        if self.assignment.is_match(&out) {
            let replaced = self.assignment.replace_all(&out, |c: &Captures| {
                let (quote, value) = if let Some(value) = c.get(2) {
                    ("\"", value.as_str())
                } else if let Some(value) = c.get(3) {
                    ("'", value.as_str())
                } else {
                    ("", &c[4])
                };
                if is_plain_value(value) {
                    c[0].to_string()
                } else {
                    count += 1;
                    format!("{}{quote}{MASK}{quote}", &c[1])
                }
            });
            out = Cow::Owned(replaced.into_owned());
        }

        (out, count)
    }

    /// Convenience for callers that only need the text.
    pub fn mask_str(&self, text: &str) -> String {
        self.mask(text).0.into_owned()
    }
}
