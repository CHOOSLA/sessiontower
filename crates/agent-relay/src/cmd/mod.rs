//! One file per command of contracts/cli.md.

pub mod doctor;
pub mod integrate;
pub mod list;
pub mod new;
pub mod relay;
pub mod resume;
pub mod search;
pub mod show;
pub mod skill;

use crate::{Cli, Command};
use std::process::ExitCode;

/// Placeholder used until a command is implemented.
pub(crate) fn not_implemented(name: &str) -> ExitCode {
    eprintln!("agent-relay: `{name}` is not implemented yet");
    ExitCode::from(1)
}

pub fn run(cli: Cli) -> ExitCode {
    match cli.command {
        None => not_implemented("tui"),
        Some(Command::List { .. }) => list::run(),
        Some(Command::Search { .. }) => search::run(),
        Some(Command::Show { .. }) => show::run(),
        Some(Command::Resume { .. }) => resume::run(),
        Some(Command::Relay { .. }) => relay::run(),
        Some(Command::New { .. }) => new::run(),
        Some(Command::Integrate { .. }) => integrate::run(),
        Some(Command::Skill { .. }) => skill::run(),
        Some(Command::Doctor { .. }) => doctor::run(),
    }
}
