//! Shell templates and the process that replaces the list when a session resumes.

use crate::config::{AfterExit, Env, LaunchConfig, Os, command_args};
use crate::model::{AgentId, AgentSpec};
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

fn quote(value: &str, os: Os) -> String {
    if !value.is_empty()
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_./:".contains(&c))
    {
        return value.into();
    }
    let value = if os == Os::Windows {
        value.replace('\'', "''")
    } else {
        value.replace('\'', "'\\''")
    };
    format!("'{value}'")
}

pub fn resume_command(template: &str, id: &str, os: Os) -> io::Result<String> {
    // The ID comes from a filename. The agent ID alphabet is safe both inside
    // a quoted template argument and when substituted as an unquoted argument.
    if id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid agent session ID",
        ));
    }
    let text = template.replace("{id}", id);
    if os == Os::Windows && text.trim_start().starts_with(['\'', '"']) {
        Ok(format!("& {text}"))
    } else {
        Ok(text)
    }
}

fn apply_agent_home(cmd: &mut Command, agent: &AgentSpec) -> io::Result<()> {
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
        env.var("SHELL").unwrap_or("/bin/sh").into()
    }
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
    let Some(args) = command_args(template, env.os) else {
        return false;
    };
    let program = &args[0];
    if env.which(program).is_some() {
        return true;
    }
    if !use_shell {
        return false;
    }
    let mut cmd = login_command(env, &shell(env));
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
        let shell = shell(env);
        let mut cmd = login_command(env, &shell);
        let mut text = resume_command(&agent.resume_cmd, id, env.os)?;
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
    } else {
        let args = command_args(&agent.resume_cmd, env.os)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid resume command"))?;
        let program = env.which(&args[0]).ok_or(io::ErrorKind::NotFound)?;
        let mut cmd = Command::new(program);
        cmd.args(args[1..].iter().map(|arg| arg.replace("{id}", id)));
        apply_agent_home(&mut cmd, agent)?;
        if config.after_exit == AfterExit::Close {
            return start(cmd, cwd);
        }
        cmd.current_dir(cwd).status()?;
        start(login_command(env, &shell(env)), cwd)
    }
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
