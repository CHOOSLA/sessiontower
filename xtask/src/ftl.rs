//! `cargo xtask ftl-check` (SC-008, research R16): every message of `locales/en.ftl` must exist
//! in each language the binary embeds, with no variable English does not provide; other
//! `.ftl` files only have their gaps listed.

use fluent_syntax::ast::{Entry, Expression, InlineExpression, Pattern, PatternElement};
use fluent_syntax::parser;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// Languages embedded in the binary (`crates/relay-core/src/i18n.rs`).
const SHIPPED: [&str; 2] = ["en", "ko"];
/// The relay opening message must stay short in every language (contracts/cli.md).
const OPENING_MAX: usize = 500;

type Messages = BTreeMap<String, (BTreeSet<String>, String)>;

/// One `.ftl` file compared with English.
struct File {
    lang: String,
    messages: usize,
    shipped: bool,
    gaps: Vec<String>,
}

/// `notes`: print the result as the Translations section of the release notes
/// (.github/release-notes-template.md) instead of the plain report.
pub fn run(root: &Path, notes: bool) -> Result<(), String> {
    let files = check(root)?;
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
        .filter(|f| f.shipped && !f.gaps.is_empty())
        .map(|f| f.lang.as_str())
        .collect();
    if failures.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "shipped languages with gaps: {}",
            failures.join(", ")
        ))
    }
}

fn check(root: &Path) -> Result<Vec<File>, String> {
    let locales = root.join("locales");
    let i18n = fs::read_to_string(root.join("crates/relay-core/src/i18n.rs"))
        .map_err(|e| format!("i18n.rs: {e}"))?;
    for lang in SHIPPED {
        if !i18n.contains(&format!("locales/{lang}.ftl")) {
            return Err(format!(
                "{lang}.ftl is listed as shipped but not embedded in i18n.rs"
            ));
        }
    }
    let english = messages(&locales.join("en.ftl"))?;
    let mut paths: Vec<_> = fs::read_dir(&locales)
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
        let mut gaps = Vec::new();
        for (key, (vars, _)) in &english {
            match found.get(key) {
                None => gaps.push(format!("missing {key}")),
                Some((theirs, _)) => {
                    for extra in theirs.difference(vars) {
                        gaps.push(format!("{key} uses ${extra}, which English does not give"));
                    }
                }
            }
        }
        for key in found.keys().filter(|k| !english.contains_key(*k)) {
            gaps.push(format!("{key} is not in en.ftl"));
        }
        if let Some((_, text)) = found.get("relay-opening")
            && text.chars().count() > OPENING_MAX
        {
            gaps.push(format!(
                "relay-opening is {} characters (at most {OPENING_MAX})",
                text.chars().count()
            ));
        }
        let shipped = SHIPPED.contains(&lang.as_str());
        files.push(File {
            lang,
            messages: found.len(),
            shipped,
            gaps,
        });
    }
    Ok(files)
}

fn plain(files: &[File]) -> String {
    let mut out = String::new();
    for file in files {
        if file.gaps.is_empty() {
            out += &format!("{}.ftl: {} messages, complete\n", file.lang, file.messages);
        } else {
            out += &format!(
                "{}.ftl: {} gaps{}\n",
                file.lang,
                file.gaps.len(),
                if file.shipped { "" } else { " (not shipped)" }
            );
            for gap in &file.gaps {
                out += &format!("  {gap}\n");
            }
        }
    }
    out
}

fn markdown(files: &[File]) -> String {
    let mut out = String::from("### Translations\n\n");
    for file in files {
        let lang = &file.lang;
        if file.gaps.is_empty() {
            out += &format!("- `{lang}`: complete\n");
        } else if file.shipped {
            out += &format!("- `{lang}`: {} gaps:\n", file.gaps.len());
        } else {
            out += &format!(
                "- `{lang}`: not in the binary yet, {} gaps:\n",
                file.gaps.len()
            );
        }
        for gap in &file.gaps {
            out += &format!("  - {gap}\n");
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

    fn file(lang: &str, shipped: bool, gaps: &[&str]) -> File {
        File {
            lang: lang.into(),
            messages: 3,
            shipped,
            gaps: gaps.iter().map(|g| g.to_string()).collect(),
        }
    }

    #[test]
    fn notes_list_every_gap() {
        let files = [
            file("en", true, &[]),
            file(
                "fr",
                false,
                &["missing relay-opening", "missing doctor-title"],
            ),
        ];
        assert_eq!(
            markdown(&files),
            "### Translations\n\n\
             - `en`: complete\n\
             - `fr`: not in the binary yet, 2 gaps:\n\
             \x20 - missing relay-opening\n\
             \x20 - missing doctor-title\n"
        );
    }

    #[test]
    fn plain_marks_unshipped_files() {
        let files = [file("ko", true, &[]), file("fr", false, &["missing a"])];
        assert_eq!(
            plain(&files),
            "ko.ftl: 3 messages, complete\nfr.ftl: 1 gaps (not shipped)\n  missing a\n"
        );
    }

    #[test]
    fn repository_locales_are_complete() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        for file in check(root).unwrap() {
            if file.shipped {
                assert!(file.gaps.is_empty(), "{}: {:?}", file.lang, file.gaps);
            }
        }
    }
}
