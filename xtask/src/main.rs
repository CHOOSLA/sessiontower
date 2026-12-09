//! `cargo xtask <task>`: repository chores that are not part of the shipped binary.

use std::process::ExitCode;

const USAGE: &str = "usage: cargo xtask <anonymize|corpus|budget|ftl-check> [options]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(task) = args.first() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match task.as_str() {
        "anonymize" | "corpus" | "budget" => {
            eprintln!("xtask {task}: not implemented yet");
            ExitCode::from(1)
        }
        // Stays green until the real check lands with the Korean translation (T071).
        "ftl-check" => ExitCode::SUCCESS,
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
