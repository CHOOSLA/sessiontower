//! `cargo xtask <task>`: repository chores that are not part of the shipped binary.

mod anonymize;
mod budget;
mod corpus;
mod demo;
mod ftl;
mod preflight;

use std::process::ExitCode;

const USAGE: &str = "usage: cargo xtask <anonymize|corpus|demo|budget [--live] [--target T]|ftl-check [--notes]|preflight [--install]> [options]";

fn main() -> ExitCode {
    if let Ok(exe) = std::env::current_exe()
        && let Some(stem) = exe.file_stem().and_then(|s| s.to_str())
    {
        if stem.starts_with("xtask-cc-gcc") {
            preflight::run_cc_stub();
            return ExitCode::SUCCESS;
        }
        if stem.starts_with("xtask-ar") {
            preflight::run_ar_stub();
            return ExitCode::SUCCESS;
        }
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(task) = args.first() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let rest = &args[1..];
    let result = match task.as_str() {
        "anonymize" => anonymize::run(rest),
        "corpus" => corpus::run(rest).map_err(|e| e.to_string()),
        "demo" => demo::run(rest).map_err(|e| e.to_string()),
        "budget" => {
            let strs: Vec<&str> = rest.iter().map(String::as_str).collect();
            match strs.as_slice() {
                [] => budget::run(None, false),
                ["--live"] => budget::run(None, true),
                ["--target", target] => budget::run(Some(target), false),
                ["--live", "--target", target] | ["--target", target, "--live"] => {
                    budget::run(Some(target), true)
                }
                _ => Err("budget takes only --live and/or --target <triple>".into()),
            }
        }
        .map_err(|e| e.to_string()),
        "ftl-check" if rest.is_empty() || rest == ["--notes"] => ftl::run(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .expect("xtask lives in the workspace"),
            !rest.is_empty(),
        ),
        "ftl-check" => Err("ftl-check takes only --notes".into()),
        "preflight" if rest.is_empty() || rest == ["--install"] => preflight::run(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .expect("xtask lives in the workspace"),
            !rest.is_empty(),
        ),
        "preflight" => Err("preflight takes only --install".into()),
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
