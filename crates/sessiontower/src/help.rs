//! Help, version and usage errors in the interface language (T098). The derive still parses;
//! this command is built only when clap has something to print, so a normal run pays nothing.
//! clap's own error sentences stay English.

use crate::Cli;
use clap::{Command, CommandFactory, FromArgMatches};
use sessiontower_core::{
    config::{Config, Env},
    i18n::I18n,
};
use std::ffi::OsString;

/// Parses again with translated text: prints help or the error and exits, as clap does.
pub fn parse() -> Cli {
    let args: Vec<OsString> = std::env::args_os().collect();
    let matches = command(&language(&args)).get_matches_from(&args);
    Cli::from_arg_matches(&matches).unwrap_or_else(|error| error.exit())
}

/// `--lang` is read before clap, which stops at `--help`.
fn language(args: &[OsString]) -> I18n {
    let config = Config::load(&Env::from_process());
    I18n::detect(lang_tag(args), &config.ui.language)
}

fn lang_tag(args: &[OsString]) -> Option<&str> {
    let mut tag = None;
    let mut args = args.iter().skip(1).filter_map(|arg| arg.to_str());
    while let Some(arg) = args.next() {
        if arg == "--" {
            break;
        } else if arg == "--lang" {
            // `--lang --help` gives clap no value; the next flag is not a language.
            tag = args.next().filter(|value| !value.starts_with('-'));
        } else if let Some(value) = arg.strip_prefix("--lang=") {
            tag = Some(value);
        }
    }
    tag
}

pub fn command(lang: &I18n) -> Command {
    let mut cmd = Cli::command();
    // Built first, so clap's own help flag and help command exist to be translated.
    cmd.build();
    localize(cmd, "", lang)
}

/// The commands of a path such as `skill-help-install`, joined with `-`. A help command has one
/// key whatever its parent, and the copies listed under it (`skill help install`, `help help`)
/// use the keys of the commands they copy.
fn key_path(path: &str) -> String {
    if path == "help" || path.ends_with("-help") {
        return "help".into();
    }
    path.split('-')
        .filter(|name| *name != "help")
        .collect::<Vec<_>>()
        .join("-")
}

fn about_key(path: &str) -> String {
    match key_path(path).as_str() {
        "" => "cli-about".into(),
        path => format!("cli-{path}"),
    }
}

/// `cli-<command>-<arg>` when one command needs its own text, else the shared `cli-arg-<arg>`.
fn arg_key(lang: &I18n, path: &str, id: &str) -> Option<String> {
    let id = id.replace('_', "-");
    let path = key_path(path);
    let own = (!path.is_empty()).then(|| format!("cli-{path}-{id}"));
    own.into_iter()
        .chain([format!("cli-arg-{id}")])
        .find(|key| lang.has(key))
}

fn child_path(path: &str, name: &str) -> String {
    if path.is_empty() {
        name.into()
    } else {
        format!("{path}-{name}")
    }
}

/// Text without a key is left as clap wrote it, so a missing key never shows as its name.
fn localize(cmd: Command, path: &str, lang: &I18n) -> Command {
    let usage = *cmd.get_styles().get_usage();
    let template = format!(
        "{{before-help}}{{about-with-newline}}\n{usage}{}{usage:#} {{usage}}\n\n{{all-args}}{{after-help}}",
        lang.t("cli-usage")
    );
    let about = about_key(path);
    let cmd = if lang.has(&about) {
        cmd.about(lang.t(&about))
    } else {
        cmd
    };
    let (arguments, options) = (lang.t("cli-arguments"), lang.t("cli-options"));
    cmd.help_template(template)
        .subcommand_help_heading(lang.t("cli-commands"))
        .mut_args(|arg| {
            let heading = if arg.is_positional() {
                &arguments
            } else {
                &options
            };
            let mut arg = arg.help_heading(heading.clone());
            // A command's own options first, then the ones every command takes.
            if arg.is_global_set() || matches!(arg.get_id().as_str(), "help" | "version") {
                let order = arg.get_display_order();
                arg = arg.display_order(order.saturating_add(1000));
            }
            match arg_key(lang, path, arg.get_id().as_str()) {
                // Possible values are written into the text, where they can be translated.
                Some(key) => arg.help(lang.t(&key)).hide_possible_values(true),
                None => arg,
            }
        })
        .mut_subcommands(|sub| {
            let sub_path = child_path(path, sub.get_name());
            localize(sub, &sub_path, lang)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every command and visible option of ours has English text.
    fn missing(cmd: &Command, path: &str, lang: &I18n, out: &mut Vec<String>) {
        if !lang.has(&about_key(path)) {
            out.push(about_key(path));
        }
        for arg in cmd.get_arguments().filter(|arg| !arg.is_hide_set()) {
            if arg_key(lang, path, arg.get_id().as_str()).is_none() {
                out.push(format!("{path} {}", arg.get_id()));
            }
        }
        for sub in cmd.get_subcommands() {
            missing(sub, &child_path(path, sub.get_name()), lang, out);
        }
    }

    #[test]
    fn every_command_and_option_has_help_text() {
        let lang = I18n::new("en");
        let mut cmd = Cli::command();
        cmd.build();
        let mut out = Vec::new();
        missing(&cmd, "", &lang, &mut out);
        assert!(out.is_empty(), "no help text: {out:?}");
    }

    #[test]
    fn a_command_specific_key_wins_over_the_shared_one() {
        let lang = I18n::new("en");
        assert_eq!(arg_key(&lang, "new", "cwd").as_deref(), Some("cli-new-cwd"));
        assert_eq!(
            arg_key(&lang, "list", "cwd").as_deref(),
            Some("cli-arg-cwd")
        );
        assert_eq!(arg_key(&lang, "", "lang").as_deref(), Some("cli-arg-lang"));
        assert_eq!(arg_key(&lang, "list", "nonsense"), None);
        assert_eq!(
            arg_key(&lang, "skill-help", "subcommand").as_deref(),
            Some("cli-help-subcommand")
        );
        assert_eq!(about_key("skill-help-install"), "cli-skill-install");
        assert_eq!(about_key("help-help"), "cli-help");
    }

    #[test]
    fn lang_is_read_before_clap() {
        let tag = |list: &[&str]| {
            let args: Vec<OsString> = list.iter().map(OsString::from).collect();
            lang_tag(&args).map(str::to_string)
        };
        assert_eq!(
            tag(&["sessiontower", "--lang", "ko", "--help"]).as_deref(),
            Some("ko")
        );
        assert_eq!(
            tag(&["sessiontower", "list", "--lang=ko", "-h"]).as_deref(),
            Some("ko")
        );
        assert_eq!(
            tag(&["sessiontower", "search", "--lang", "en", "--", "--lang"]).as_deref(),
            Some("en")
        );
        assert_eq!(tag(&["sessiontower", "--help"]), None);
    }
}
