//! `cargo xtask <task>`: repository chores that are not part of the shipped binary.

mod anonymize;
mod budget;
mod corpus;
mod ftl;

use std::process::ExitCode;

const USAGE: &str =
    "usage: cargo xtask <anonymize|corpus|budget [--target T]|ftl-check [--notes]> [options]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(task) = args.first() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let rest = &args[1..];
    let result = match task.as_str() {
        "anonymize" => anonymize::run(rest),
        "corpus" => corpus::run(rest).map_err(|e| e.to_string()),
        "budget" => match rest {
            [] => budget::run(None),
            [flag, target] if flag == "--target" => budget::run(Some(target)),
            _ => Err("budget takes only --target <triple>".into()),
        }
        .map_err(|e| e.to_string()),
        "ftl-check" if rest.is_empty() || rest == ["--notes"] => ftl::run(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .expect("xtask lives in the workspace"),
            !rest.is_empty(),
        ),
        "ftl-check" => Err("ftl-check takes only --notes".into()),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("xtask {task}: {e}");
            ExitCode::from(1)
        }
    }
}
