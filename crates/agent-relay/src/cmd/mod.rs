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

use crate::{AfterExit, Cli, Command, GlobalOpts};
use relay_core::{
    config::{self, Config, Env},
    i18n::I18n,
    index::{Index, Refresh},
    mask::Masker,
    model::{AgentId, AgentSpec, Session},
    text::terminal_line,
};
use std::process::ExitCode;
use std::time::Instant;

pub(crate) struct Context {
    pub env: Env,
    pub config: Config,
    pub paths: config::Paths,
    pub agents: Vec<AgentSpec>,
    pub lang: I18n,
}

impl Context {
    fn new(global: &GlobalOpts) -> Self {
        let env = Env::from_process();
        let paths = config::paths(&env);
        let mut config = Config::load(&env);
        if let Some(after_exit) = global.after_exit {
            config.launch.after_exit = match after_exit {
                AfterExit::Shell => config::AfterExit::Shell,
                AfterExit::Close => config::AfterExit::Close,
            };
        }
        let agents = config.configured_agents(&env);
        let lang = I18n::detect(global.lang.as_deref(), &config.ui.language);
        Context {
            env,
            config,
            paths,
            agents,
            lang,
        }
    }

    pub fn refresh(&self) -> Refresh {
        let mut index = Index::load(&self.paths.cache);
        refresh_index(&mut index, &self.agents, &self.paths.cache)
    }

    pub fn error(&self, status: u8, code: &str, message: &str, json: bool) -> ExitCode {
        if json {
            eprintln!(
                "{}",
                serde_json::json!({"error": {"code":code, "message":message}})
            );
        } else {
            eprintln!("{message}");
        }
        ExitCode::from(status)
    }

    fn resolve<'a>(
        &self,
        sessions: &'a [Session],
        reference: &str,
        mask: Option<&Masker>,
        json: bool,
    ) -> Result<&'a Session, ExitCode> {
        let report = |status, code, key| {
            let display = mask.map_or_else(
                || std::borrow::Cow::Borrowed(reference),
                |mask| mask.mask(reference).0,
            );
            let message = self
                .lang
                .t_args(key, &[("reference", terminal_line(&display).into())]);
            self.error(status, code, &message, json)
        };
        let (agent, id) = match reference.split_once(':') {
            Some((name, id)) => {
                let agent = name
                    .parse::<AgentId>()
                    .map_err(|_| report(3, "ref_not_found", "resume-not-found"))?;
                (Some(agent), id)
            }
            None => (None, reference),
        };
        let matching = sessions.iter().filter(|session| {
            !id.is_empty()
                && agent.is_none_or(|agent| session.agent == agent)
                && session.id.starts_with(id)
        });
        let has_exact = matching.clone().any(|session| session.id == id);
        let mut matches = matching.filter(|session| !has_exact || session.id == id);
        let session = matches
            .next()
            .ok_or_else(|| report(3, "ref_not_found", "resume-not-found"))?;
        if matches.next().is_some() {
            return Err(report(4, "ambiguous_ref", "resume-ambiguous"));
        }
        Ok(session)
    }
}

pub(crate) fn refresh_index(
    index: &mut Index,
    agents: &[AgentSpec],
    cache: &std::path::Path,
) -> Refresh {
    let result = index.refresh(agents, cache);
    let _ = index.save(cache);
    result
}

/// Placeholder used until a command is implemented.
pub(crate) fn not_implemented(name: &str) -> ExitCode {
    eprintln!("agent-relay: `{name}` is not implemented yet");
    ExitCode::from(1)
}

pub fn run(cli: Cli, started: Instant) -> ExitCode {
    let context = Context::new(&cli.global);
    if cli.bench.is_some() && cli.command.is_some() {
        return context.error(2, "usage", &context.lang.t("bench-with-command"), false);
    }
    match cli.command {
        None => crate::tui::run(&context, cli.bench.as_deref(), started),
        Some(Command::List {
            agents,
            limit,
            cwd,
            json,
        }) => list::run(&context, &agents, limit, cwd, json),
        Some(Command::Search {
            query,
            agents,
            limit,
            json,
        }) => search::run(&context, &query, &agents, limit, json),
        Some(Command::Show {
            reference,
            brief: true,
            last,
            json,
            ..
        }) => show::brief(&context, &reference, last, json),
        Some(Command::Show { .. }) => not_implemented("show"),
        Some(Command::Resume { reference, print }) => resume::run(&context, &reference, print),
        Some(Command::Relay { .. }) => relay::run(),
        Some(Command::New { .. }) => new::run(),
        Some(Command::Integrate { .. }) => integrate::run(),
        Some(Command::Skill { .. }) => skill::run(),
        Some(Command::Doctor { json }) => doctor::run(&context, json),
    }
}
