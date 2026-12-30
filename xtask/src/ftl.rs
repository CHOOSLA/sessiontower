//! `cargo xtask ftl-check` (SC-008, research R16). The binary embeds every
//! `crates/sessiontower-core/locales/<lang>.ftl`. Each must use only the variables English
//! provides, define no message English lacks and keep `relay-opening` short. English and Korean,
//! which v1 promises (FR-019), must also have every message; other languages show a missing message
//! in English, and those messages are listed for the release notes.

use fluent_syntax::ast::{Entry, Expression, InlineExpression, Pattern, PatternElement};
use fluent_syntax::parser;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// Languages that must be complete (FR-019).
const COMPLETE: [&str; 5] = ["en", "ko", "ja", "zh", "es"];
/// The relay opening message must stay short in every language (contracts/cli.md).
const OPENING_MAX: usize = 500;

type Messages = BTreeMap<String, (BTreeSet<String>, String)>;

/// One `.ftl` file compared with English.
struct File {
    lang: String,
    messages: usize,
    /// Messages English has and this file lacks; they are shown in English.
    missing: Vec<String>,
    /// Mistakes that change what the binary shows.
    errors: Vec<String>,
}

impl File {
    fn fails(&self) -> bool {
        !self.errors.is_empty()
            || (COMPLETE.contains(&self.lang.as_str()) && !self.missing.is_empty())
    }
}

/// `notes`: print the result as the Translations section of the release notes
/// (.github/release-notes-template.md) instead of the plain report.
pub fn run(root: &Path, notes: bool) -> Result<(), String> {
    let files = check(&root.join("crates/sessiontower-core/locales"))?;
    print!(
        "{}",
        if notes {
            markdown(&files)
        } else {
            plain(&files)
        }
    );
    let failures: Vec<&str> = files
        .iter()
        .filter(|f| f.fails())
        .map(|f| f.lang.as_str())
        .collect();
    if failures.is_empty() {
        Ok(())
    } else {
        Err(format!("languages that fail: {}", failures.join(", ")))
    }
}

fn check(locales: &Path) -> Result<Vec<File>, String> {
    let english = messages(&locales.join("en.ftl"))?;
    let mut paths: Vec<_> = fs::read_dir(locales)
        .map_err(|e| format!("{}: {e}", locales.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "ftl"))
        .collect();
    paths.sort();
    let mut files = Vec::new();
    for path in paths {
        let lang = path.file_stem().unwrap().to_string_lossy().into_owned();
        let found = messages(&path)?;
        let mut missing = Vec::new();
        let mut errors = Vec::new();
        for (key, (vars, _)) in &english {
            match found.get(key) {
                None => missing.push(key.clone()),
                Some((theirs, _)) => {
                    for extra in theirs.difference(vars) {
                        errors.push(format!("{key} uses ${extra}, which English does not give"));
                    }
                }
            }
        }
        for key in found.keys().filter(|k| !english.contains_key(*k)) {
            errors.push(format!("{key} is not in en.ftl"));
        }
        for (key, (_, text)) in &found {
            if (key == "relay-opening" || key.starts_with("relay-opening-"))
                && text.chars().count() > OPENING_MAX
            {
                errors.push(format!(
                    "{key} is {} characters (at most {OPENING_MAX})",
                    text.chars().count()
                ));
            }
        }
        files.push(File {
            lang,
            messages: found.len(),
            missing,
            errors,
        });
    }
    Ok(files)
}

fn plain(files: &[File]) -> String {
    let mut out = String::new();
    for file in files {
        if file.missing.is_empty() && file.errors.is_empty() {
            out += &format!("{}.ftl: {} messages, complete\n", file.lang, file.messages);
            continue;
        }
        out += &format!(
            "{}.ftl: {} missing, {} errors{}\n",
            file.lang,
            file.missing.len(),
            file.errors.len(),
            if file.fails() {
                ""
            } else {
                " (missing ones are shown in English)"
            }
        );
        for key in &file.missing {
            out += &format!("  missing {key}\n");
        }
        for error in &file.errors {
            out += &format!("  {error}\n");
        }
    }
    out
}

fn markdown(files: &[File]) -> String {
    let mut out = String::from("### Translations\n\n");
    for file in files {
        let lang = &file.lang;
        if file.missing.is_empty() && file.errors.is_empty() {
            out += &format!("- `{lang}`: complete\n");
            continue;
        }
        if !file.missing.is_empty() {
            out += &format!(
                "- `{lang}`: {} messages are shown in English:\n",
                file.missing.len()
            );
            for key in &file.missing {
                out += &format!("  - `{key}`\n");
            }
        }
        if !file.errors.is_empty() {
            out += &format!("- `{lang}`: {} errors:\n", file.errors.len());
            for error in &file.errors {
                out += &format!("  - {error}\n");
            }
        }
    }
    out
}

/// Message id → (variables used, source text of its value).
fn messages(path: &Path) -> Result<Messages, String> {
    let source = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let resource = parser::parse(source.as_str()).map_err(|(_, errors)| {
        format!(
            "{}: {} syntax errors, first: {:?}",
            path.display(),
            errors.len(),
            errors[0]
        )
    })?;
    let mut out = Messages::new();
    for entry in resource.body {
        if let Entry::Message(message) = entry {
            let mut vars = BTreeSet::new();
            let mut text = String::new();
            if let Some(value) = &message.value {
                collect(value, &mut vars, &mut text);
            }
            for attribute in &message.attributes {
                collect(&attribute.value, &mut vars, &mut String::new());
            }
            out.insert(message.id.name.to_string(), (vars, text));
        }
    }
    Ok(out)
}

fn collect(pattern: &Pattern<&str>, vars: &mut BTreeSet<String>, text: &mut String) {
    for element in &pattern.elements {
        match element {
            PatternElement::TextElement { value } => text.push_str(value),
            PatternElement::Placeable { expression } => expression_vars(expression, vars, text),
        }
    }
}

fn expression_vars(expression: &Expression<&str>, vars: &mut BTreeSet<String>, text: &mut String) {
    match expression {
        Expression::Inline(inline) => inline_vars(inline, vars, text),
        Expression::Select { selector, variants } => {
            inline_vars(selector, vars, &mut String::new());
            for variant in variants {
                let mut branch = String::new();
                collect(&variant.value, vars, &mut branch);
                if variant.default {
                    text.push_str(&branch);
                }
            }
        }
    }
}

fn inline_vars(inline: &InlineExpression<&str>, vars: &mut BTreeSet<String>, text: &mut String) {
    match inline {
        InlineExpression::VariableReference { id } => {
            vars.insert(id.name.to_string());
            text.push_str(id.name);
        }
        InlineExpression::StringLiteral { value } => text.push_str(value),
        InlineExpression::Placeable { expression } => expression_vars(expression, vars, text),
        InlineExpression::FunctionReference { arguments, .. } => {
            for arg in &arguments.positional {
                inline_vars(arg, vars, text);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(lang: &str, missing: &[&str], errors: &[&str]) -> File {
        File {
            lang: lang.into(),
            messages: 3,
            missing: missing.iter().map(|g| g.to_string()).collect(),
            errors: errors.iter().map(|g| g.to_string()).collect(),
        }
    }

    #[test]
    fn notes_list_every_message_shown_in_english() {
        let files = [
            file("en", &[], &[]),
            file("fr", &["relay-opening", "doctor-title"], &[]),
        ];
        assert_eq!(
            markdown(&files),
            "### Translations\n\n\
             - `en`: complete\n\
             - `fr`: 2 messages are shown in English:\n\
             \x20 - `relay-opening`\n\
             \x20 - `doctor-title`\n"
        );
    }

    #[test]
    fn only_promised_languages_must_be_complete() {
        assert!(!file("fr", &["a"], &[]).fails());
        assert!(file("ko", &["a"], &[]).fails());
        assert!(file("fr", &[], &["a uses $x, which English does not give"]).fails());
        assert_eq!(
            plain(&[file("fr", &["a"], &[])]),
            "fr.ftl: 1 missing, 0 errors (missing ones are shown in English)\n  missing a\n"
        );
    }

    #[test]
    fn oversized_relay_opening_variant_fails() {
        let dir = std::env::temp_dir().join(format!("st-ftl-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let long = "x".repeat(OPENING_MAX + 1);
        fs::write(
            dir.join("en.ftl"),
            format!("relay-opening-bundle = {long}\n"),
        )
        .unwrap();
        let files = check(&dir).unwrap();
        let _ = fs::remove_dir_all(&dir);
        assert!(files[0].fails());
        assert!(
            files[0]
                .errors
                .iter()
                .any(|e| e.contains("relay-opening-bundle"))
        );
    }

    #[test]
    fn repository_locales_pass() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let files = check(&root.join("crates/sessiontower-core/locales")).unwrap();
        for lang in COMPLETE {
            assert!(
                files.iter().any(|f| f.lang == lang),
                "{lang}.ftl is missing"
            );
        }
        for file in files {
            assert!(
                !file.fails(),
                "{}: {:?} {:?}",
                file.lang,
                file.missing,
                file.errors
            );
        }
    }
}
