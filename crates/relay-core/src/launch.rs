//! Shell templates and the process that replaces the list when a session resumes.

use crate::config::{AfterExit, Env, LaunchConfig, Os, command_args};
use crate::i18n::Text;
use crate::model::{AgentId, AgentSpec};
use crate::relay::{Vars, quote, render, render_args};
use std::{
    io,
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Stdio},
};

pub fn resume_folder<'a>(cwd: Option<&'a Path>, home: &'a Path) -> (&'a Path, bool) {
    match cwd {
        Some(cwd) if cwd.is_dir() => (cwd, false),
        _ => (home, true),
    }
}

pub fn resume_command(template: &str, id: &str, os: Os) -> io::Result<String> {
    // The ID comes from a filename. The agent ID alphabet is safe both inside
    // a quoted template argument and when substituted as an unquoted argument.
    if id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(Text::new("error-session-id").io(io::ErrorKind::InvalidInput));
    }
    let text = template.replace("{id}", id);
    if os == Os::Windows && text.trim_start().starts_with(['\'', '"']) {
        Ok(format!("& {text}"))
    } else {
        Ok(text)
    }
}

/// Only a home set in the config is passed on. A default or inherited home is left alone:
/// Claude Code reads `.claude.json` from inside `CLAUDE_CONFIG_DIR` when that is set, and from
/// beside `~/.claude` when it is not, so setting it to the default changes its global config.
fn apply_agent_home(cmd: &mut Command, agent: &AgentSpec) -> io::Result<()> {
    if !agent.home_from_config {
        return Ok(());
    }
    let home_variable = match agent.id {
        AgentId::Claude => "CLAUDE_CONFIG_DIR",
        AgentId::Codex => "CODEX_HOME",
        AgentId::Agy => return Ok(()),
    };
    cmd.env(home_variable, std::path::absolute(&agent.home)?);
    Ok(())
}

fn shell(env: &Env) -> PathBuf {
    if env.os == Os::Windows {
        env.which("pwsh")
            .or_else(|| env.which("powershell"))
            .or_else(|| {
                env.var("SystemRoot").map(|root| {
                    Path::new(root).join("System32/WindowsPowerShell/v1.0/powershell.exe")
                })
            })
            .unwrap_or_else(|| "powershell.exe".into())
    } else {
        // Agent commands are quoted for the sh family and fish (`relay::quote`); any other
        // shell (nushell, elvish, xonsh…) could read those quotes differently, so it is not used.
        let shell = env.var("SHELL").unwrap_or("/bin/sh");
        let name = Path::new(shell)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if KNOWN_SHELLS.contains(&name) {
            shell.into()
        } else {
            "/bin/sh".into()
        }
    }
}

const KNOWN_SHELLS: [&str; 7] = ["sh", "bash", "zsh", "fish", "dash", "ksh", "mksh"];

/// A login shell asked a question while the list owns the terminal: on Unix it gets its own
/// session, so an interactive shell cannot take the terminal's foreground from the list.
fn lookup_command(env: &Env) -> Command {
    #[cfg_attr(not(unix), expect(unused_mut))]
    let mut cmd = login_command(env, &shell(env));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: setsid is async-signal-safe and touches no memory of the parent.
        unsafe {
            cmd.pre_exec(|| {
                if libc::setsid() == -1 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
    }
    cmd
}

fn login_command(env: &Env, shell: &Path) -> Command {
    let mut cmd = Command::new(shell);
    if env.os != Os::Windows {
        cmd.args(["-l", "-i"]);
    }
    cmd
}

/// A GUI can start with a smaller PATH than the user's login shell.
pub fn resume_available(template: &str, env: &Env, cwd: &Path, use_shell: bool) -> bool {
    program_of(template, env.os)
        .is_some_and(|program| program_available(&program, env, cwd, use_shell))
}

/// The program a command template starts.
pub fn program_of(template: &str, os: Os) -> Option<String> {
    command_args(template, os).map(|mut args| args.swap_remove(0))
}

/// Whether `program` is on PATH or, with `use_shell`, found by the login shell.
pub fn program_available(program: &str, env: &Env, cwd: &Path, use_shell: bool) -> bool {
    if env.which(program).is_some() {
        return true;
    }
    if !use_shell {
        return false;
    }
    let mut cmd = lookup_command(env);
    let program = quote(program, env.os);
    if env.os == Os::Windows {
        cmd.args(["-Command", &format!("if (Get-Command -Name {program} -ErrorAction SilentlyContinue) {{ exit 0 }}; exit 1")]);
    } else {
        cmd.args(["-c", &format!("command -v {program}")]);
    }
    cmd.current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

pub fn resume(
    agent: &AgentSpec,
    id: &str,
    env: &Env,
    config: &LaunchConfig,
    cwd: &Path,
) -> io::Result<ExitStatus> {
    if config.use_shell {
        let text = resume_command(&agent.resume_cmd, id, env.os)?;
        run_shell(agent, text, env, config, cwd)
    } else {
        let args = command_args(&agent.resume_cmd, env.os).ok_or_else(|| {
            Text::new("error-command")
                .arg("command", agent.resume_cmd.as_str())
                .io(io::ErrorKind::InvalidInput)
        })?;
        let args = args.iter().map(|arg| arg.replace("{id}", id)).collect();
        run_args(agent, args, env, config, cwd)
    }
}

/// Starts a relay or new session from `template` (data-model `Relay.command`,
/// `AgentSpec.new_cmd`).
pub fn start_template(
    agent: &AgentSpec,
    template: &str,
    vars: &Vars<'_>,
    env: &Env,
    config: &LaunchConfig,
    cwd: &Path,
) -> io::Result<ExitStatus> {
    if config.use_shell {
        run_shell(agent, render(template, vars, env.os), env, config, cwd)
    } else {
        let args = render_args(template, vars, env.os).ok_or_else(|| {
            Text::new("error-command")
                .arg("command", template)
                .io(io::ErrorKind::InvalidInput)
        })?;
        run_args(agent, args, env, config, cwd)
    }
}

/// Runs one command line through the user's login shell (research R7).
fn run_shell(
    agent: &AgentSpec,
    mut text: String,
    env: &Env,
    config: &LaunchConfig,
    cwd: &Path,
) -> io::Result<ExitStatus> {
    let shell = shell(env);
    let mut cmd = login_command(env, &shell);
    apply_agent_home(&mut cmd, agent)?;
    if env.os == Os::Windows {
        if config.after_exit == AfterExit::Shell {
            cmd.arg("-NoExit");
        } else {
            text.push_str("\n$relaySucceeded = $?\nif ($null -ne $LASTEXITCODE) { exit $LASTEXITCODE }\nif ($relaySucceeded) { exit 0 }; exit 1");
        }
        cmd.args(["-Command", &text]);
    } else {
        if config.after_exit == AfterExit::Shell {
            text.push_str(&format!(
                "\nexec {} -l -i",
                quote(&shell.to_string_lossy(), env.os)
            ));
        }
        cmd.args(["-c", &text]);
    }
    start(cmd, cwd)
}

/// Runs the program directly (`use_shell = false`).
fn run_args(
    agent: &AgentSpec,
    args: Vec<String>,
    env: &Env,
    config: &LaunchConfig,
    cwd: &Path,
) -> io::Result<ExitStatus> {
    let program = env.which(&args[0]).ok_or_else(|| {
        Text::new("error-program-missing")
            .arg("program", args[0].as_str())
            .io(io::ErrorKind::NotFound)
    })?;
    if env.os == Os::Windows && is_batch(&program) && args[1..].iter().any(|a| !batch_safe(a)) {
        return Err(Text::new("error-batch-file")
            .arg("program", program.display().to_string())
            .io(io::ErrorKind::InvalidInput));
    }
    let mut cmd = Command::new(program);
    cmd.args(&args[1..]);
    apply_agent_home(&mut cmd, agent)?;
    if config.after_exit == AfterExit::Close {
        return start(cmd, cwd);
    }
    cmd.current_dir(cwd).status()?;
    start(login_command(env, &shell(env)), cwd)
}

/// A `.cmd`/`.bat` program (npm installs agents this way on Windows). cmd.exe cannot receive a
/// line break, a double quote or `%` in an argument intact, so a relay message cannot be passed
/// to one directly; through PowerShell (`use_shell = true`) the agent's `.ps1` or `.exe` is used.
fn is_batch(program: &Path) -> bool {
    program
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"))
}

fn batch_safe(arg: &str) -> bool {
    !arg.contains(['\n', '\r', '"', '%'])
}

/// What `program` resolves to in the user's login shell (it may rebuild PATH), or `None`.
pub fn resolve_in_shell(program: &str, env: &Env, cwd: &Path) -> Option<PathBuf> {
    let mut cmd = lookup_command(env);
    let quoted = quote(program, env.os);
    if env.os == Os::Windows {
        cmd.args([
            "-Command",
            &format!("(Get-Command -Name {quoted} -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1).Source"),
        ]);
    } else {
        cmd.args(["-c", &format!("command -v {quoted}")]);
    }
    let output = cmd
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    // Profiles may print banners; the answer is the last non-empty line.
    let line = text.lines().rev().map(str::trim).find(|l| !l.is_empty())?;
    let path = PathBuf::from(line);
    (output.status.success() && path.is_absolute()).then_some(path)
}

fn start(mut cmd: Command, cwd: &Path) -> io::Result<ExitStatus> {
    cmd.current_dir(cwd);
    run(cmd)
}

#[cfg(unix)]
fn run(mut cmd: Command) -> io::Result<ExitStatus> {
    use std::os::unix::process::CommandExt;
    Err(cmd.exec())
}

#[cfg(not(unix))]
fn run(mut cmd: Command) -> io::Result<ExitStatus> {
    cmd.status()
}
