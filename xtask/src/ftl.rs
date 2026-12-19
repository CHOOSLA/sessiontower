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

pub fn run(root: &Path) -> Result<(), String> {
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
    let mut failures = Vec::new();
    let mut files: Vec<_> = fs::read_dir(&locales)
        .map_err(|e| format!("{}: {e}", locales.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "ftl"))
        .collect();
    files.sort();
    for file in files {
        let lang = file.file_stem().unwrap().to_string_lossy().into_owned();
        let found = messages(&file)?;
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
        if gaps.is_empty() {
            println!("{lang}.ftl: {} messages, complete", found.len());
        } else {
            println!(
                "{lang}.ftl: {} gaps{}",
                gaps.len(),
                if shipped { "" } else { " (not shipped)" }
            );
            for gap in &gaps {
                println!("  {gap}");
            }
            if shipped {
                failures.push(lang);
            }
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "shipped languages with gaps: {}",
            failures.join(", ")
        ))
    }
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
