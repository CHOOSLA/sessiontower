//! sessiontower: command-line entry point. Commands follow
//! specs/001-session-relay/contracts/cli.md; exit code 2 is left to clap for usage errors.
//! Help text lives in the locales as `cli-*` (help.rs), not in doc comments here.

mod clipboard;
mod cmd;
mod help;
mod plain;
mod tui;

use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser, Debug)]
#[command(name = "sessiontower", version)]
pub struct Cli {
    #[command(flatten)]
    pub global: GlobalOpts,

    #[command(subcommand)]
    pub command: Option<Command>,

    #[arg(long, hide = true, value_name = "SCRIPT")]
    pub bench: Option<PathBuf>,
}

#[derive(Args, Debug, Clone)]
pub struct GlobalOpts {
    #[arg(long, global = true)]
    pub screen_reader: bool,

    #[arg(long, global = true, value_name = "TAG")]
    pub lang: Option<String>,

    #[arg(long, global = true, value_enum)]
    pub after_exit: Option<AfterExit>,
}

#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterExit {
    Shell,
    Close,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    List {
        #[arg(long = "agent", value_name = "A")]
        agents: Vec<sessiontower_core::model::AgentId>,
        #[arg(long, value_name = "N")]
        limit: Option<usize>,
        #[arg(long, value_name = "PATH")]
        cwd: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    Search {
        query: String,
        #[arg(long = "agent", value_name = "A")]
        agents: Vec<sessiontower_core::model::AgentId>,
        #[arg(long, value_name = "N")]
        limit: Option<usize>,
        #[arg(long)]
        json: bool,
    },
    Show {
        #[arg(value_name = "REF")]
        reference: String,
        #[arg(long, conflicts_with = "transcript")]
        brief: bool,
        #[arg(long, value_name = "N", conflicts_with = "from_turn")]
        last: Option<std::num::NonZeroUsize>,
        #[arg(long)]
        transcript: bool,
        #[arg(
            long,
            value_name = "N",
            requires = "transcript",
            conflicts_with = "last"
        )]
        from_turn: Option<std::num::NonZeroUsize>,
        #[arg(long, value_name = "N", requires = "transcript")]
        page: Option<usize>,
        #[arg(long, conflicts_with = "transcript")]
        json: bool,
    },
    Resume {
        #[arg(value_name = "REF")]
        reference: String,
        #[arg(long)]
        print: bool,
    },
    Relay {
        #[arg(
            value_name = "REF",
            required_unless_present = "clean",
            conflicts_with = "clean"
        )]
        reference: Option<String>,
        #[arg(
            long,
            value_name = "AGENT",
            required_unless_present_any = ["clean", "copy", "output"],
            conflicts_with_all = ["clean", "copy", "output"]
        )]
        to: Option<sessiontower_core::model::AgentId>,
        #[arg(long, conflicts_with_all = ["clean", "to", "output"])]
        copy: bool,
        #[arg(
            long,
            value_name = "PATH",
            num_args = 0..=1,
            conflicts_with_all = ["clean", "to", "copy"]
        )]
        output: Option<Option<PathBuf>>,
        #[arg(long, value_name = "TEXT", conflicts_with = "clean")]
        note: Option<String>,
        #[arg(
            long,
            value_name = "N",
            conflicts_with_all = ["clean", "from_turn", "full"]
        )]
        last: Option<std::num::NonZeroUsize>,
        #[arg(
            long,
            value_name = "N",
            conflicts_with_all = ["clean", "last", "full"]
        )]
        from_turn: Option<std::num::NonZeroUsize>,
        #[arg(long, conflicts_with_all = ["clean", "last", "from_turn"])]
        full: bool,
        #[arg(long, value_name = "MODE", conflicts_with = "clean")]
        cwd: Option<String>,
        #[arg(long, requires = "to", conflicts_with_all = ["clean", "copy", "output"])]
        no_bundle: bool,
        #[arg(long, requires = "to", conflicts_with_all = ["clean", "copy", "output"])]
        print: bool,
        #[arg(long)]
        clean: bool,
        #[arg(long)]
        json: bool,
    },
    New {
        agent: sessiontower_core::model::AgentId,
        #[arg(long, value_name = "PATH")]
        cwd: Option<PathBuf>,
        #[arg(long)]
        print: bool,
    },
    Integrate {
        #[arg(value_enum)]
        target: IntegrateTarget,
    },
    Skill {
        #[command(subcommand)]
        action: SkillAction,
    },
    Doctor {
        #[arg(long)]
        json: bool,
    },
}

#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntegrateTarget {
    Wezterm,
    Ghostty,
    Kitty,
    Alacritty,
    Rio,
    Foot,
    #[value(alias = "windows-terminal")]
    Wt,
    Tmux,
    Zellij,
    Zsh,
    Bash,
    Fish,
    #[value(alias = "powershell")]
    Pwsh,
    #[value(alias = "nu")]
    Nushell,
    Elvish,
    Xonsh,
    #[value(alias = "cmd")]
    Clink,
}

#[derive(Subcommand, Debug)]
pub enum SkillAction {
    Install {
        #[arg(long = "agent", value_name = "A")]
        agents: Vec<sessiontower_core::model::AgentId>,
        #[arg(long)]
        dry_run: bool,
    },
}

fn main() -> ExitCode {
    let started = std::time::Instant::now();
    // Help, the version and usage errors are printed by a second, translated parse.
    let cli = Cli::try_parse().unwrap_or_else(|_| help::parse());
    cmd::run(cli, started)
}
