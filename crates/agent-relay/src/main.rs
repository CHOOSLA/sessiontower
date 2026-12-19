//! agent-relay: command-line entry point. Commands follow
//! specs/001-session-relay/contracts/cli.md; exit code 2 is left to clap for usage errors.

mod cmd;
mod plain;
mod tui;

use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser, Debug)]
#[command(
    name = "agent-relay",
    version,
    about = "Find, resume and relay coding-agent sessions"
)]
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
    /// Plain line-by-line front-end instead of the full-screen list.
    #[arg(long, global = true)]
    pub screen_reader: bool,

    /// Interface language for this run (overrides `ui.language`).
    #[arg(long, global = true, value_name = "TAG")]
    pub lang: Option<String>,

    /// What stays open after the agent exits (overrides `launch.after_exit`).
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
    /// Sessions newest first.
    List {
        #[arg(long = "agent", value_name = "A")]
        agents: Vec<relay_core::model::AgentId>,
        #[arg(long, value_name = "N")]
        limit: Option<usize>,
        #[arg(long, value_name = "PATH")]
        cwd: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Same matching as the list filter.
    Search {
        query: String,
        #[arg(long = "agent", value_name = "A")]
        agents: Vec<relay_core::model::AgentId>,
        #[arg(long, value_name = "N")]
        limit: Option<usize>,
        #[arg(long)]
        json: bool,
    },
    /// Show a session: preview brief, paged transcript, or whole transcript as JSON.
    Show {
        #[arg(value_name = "REF")]
        reference: String,
        #[arg(long, conflicts_with = "transcript")]
        brief: bool,
        #[arg(long, value_name = "N", requires = "brief")]
        last: Option<usize>,
        #[arg(long)]
        transcript: bool,
        #[arg(long, value_name = "N", requires = "transcript")]
        page: Option<usize>,
        #[arg(long, conflicts_with = "transcript")]
        json: bool,
    },
    /// Resume a session in its own agent and folder.
    Resume {
        #[arg(value_name = "REF")]
        reference: String,
        #[arg(long)]
        print: bool,
    },
    /// Start another agent (or a new session of the same one) on this session.
    Relay {
        #[arg(value_name = "REF")]
        reference: String,
        #[arg(long, value_name = "AGENT")]
        to: relay_core::model::AgentId,
        #[arg(long)]
        print: bool,
    },
    /// Start a new session of an agent.
    New {
        agent: relay_core::model::AgentId,
        #[arg(long, value_name = "PATH")]
        cwd: Option<PathBuf>,
        #[arg(long)]
        print: bool,
    },
    /// Print the key-binding snippet for a terminal or shell.
    Integrate {
        #[arg(value_enum)]
        target: IntegrateTarget,
    },
    /// Optional companion skill.
    Skill {
        #[command(subcommand)]
        action: SkillAction,
    },
    /// Agents found, locations, counts and last-launch timings.
    Doctor {
        #[arg(long)]
        json: bool,
    },
}

#[derive(ValueEnum, Debug, Clone, Copy)]
pub enum IntegrateTarget {
    Wezterm,
    Tmux,
    Zellij,
    Kitty,
    Wt,
    Zsh,
    Bash,
    Fish,
    Pwsh,
}

#[derive(Subcommand, Debug)]
pub enum SkillAction {
    /// Create `agent-relay/` in agents' skill folders.
    Install {
        #[arg(long = "agent", value_name = "A")]
        agents: Vec<relay_core::model::AgentId>,
        #[arg(long)]
        dry_run: bool,
    },
}

fn main() -> ExitCode {
    let started = std::time::Instant::now();
    let cli = Cli::parse();
    cmd::run(cli, started)
}
