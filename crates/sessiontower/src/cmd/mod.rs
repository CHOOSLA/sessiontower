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
use sessiontower_core::{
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
        if global.screen_reader {
            config.ui.screen_reader = true;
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
            let display = mask.map_or(std::borrow::Cow::Borrowed(reference), |mask| {
                mask.mask(reference).0
            });
            let message = self
                .lang
                .t_args(key, &[("reference", terminal_line(&display).into())]);
            self.error(status, code, &message, json)
        };
        match lookup(sessions, reference) {
            Ok(session) => Ok(session),
            Err(Lookup::NotFound) => Err(report(3, "ref_not_found", "resume-not-found")),
            Err(Lookup::Ambiguous) => Err(report(4, "ambiguous_ref", "resume-ambiguous")),
        }
    }

    /// Resolves `reference` after rescanning only the store of the agent it names, so an agent
    /// paging through a transcript does not wait for every store on each page; a bare prefix
    /// may match any agent and rescans them all.
    pub fn resolve_fresh(
        &self,
        reference: &str,
        mask: Option<&Masker>,
        json: bool,
    ) -> Result<Session, ExitCode> {
        let only = reference
            .split_once(':')
            .and_then(|(name, _)| name.parse::<AgentId>().ok());
        let mut index = Index::load(&self.paths.cache);
        let refresh = index.refresh_only(&self.agents, only, &self.paths.cache);
        let _ = index.save(&self.paths.cache);
        self.resolve(&refresh.sessions, reference, mask, json)
            .cloned()
    }
}

pub(crate) enum Lookup {
    NotFound,
    Ambiguous,
}

/// `<agent>:<id-or-unique-prefix>` or a bare prefix unique across agents (contracts/cli.md).
pub(crate) fn lookup<'a>(sessions: &'a [Session], reference: &str) -> Result<&'a Session, Lookup> {
    let (agent, id) = match reference.split_once(':') {
        Some((name, id)) => (
            Some(name.parse::<AgentId>().map_err(|_| Lookup::NotFound)?),
            id,
        ),
        None => (None, reference),
    };
    let matching = sessions.iter().filter(|session| {
        !id.is_empty()
            && agent.is_none_or(|agent| session.agent == agent)
            && session.id.starts_with(id)
    });
    let has_exact = matching.clone().any(|session| session.id == id);
    let mut matches = matching.filter(|session| !has_exact || session.id == id);
    let session = matches.next().ok_or(Lookup::NotFound)?;
    if matches.next().is_some() {
        return Err(Lookup::Ambiguous);
    }
    Ok(session)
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

pub fn run(cli: Cli, started: Instant) -> ExitCode {
    let mut context = Context::new(&cli.global);
    if cli.bench.is_some() && cli.command.is_some() {
        return context.error(2, "usage", &context.lang.t("bench-with-command"), false);
    }
    match cli.command {
        None => crate::tui::run(&mut context, cli.bench.as_deref(), started),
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
        }) => show::brief(
            &context,
            &reference,
            last.map(std::num::NonZeroUsize::get),
            json,
        ),
        Some(Command::Show {
            reference,
            transcript: true,
            last,
            from_turn,
            page,
            ..
        }) => show::transcript(
            &context,
            &reference,
            last.map(std::num::NonZeroUsize::get),
            from_turn.map(std::num::NonZeroUsize::get),
            page,
        ),
        Some(Command::Show {
            reference,
            json: true,
            ..
        }) => show::json(&context, &reference),
        Some(Command::Show { .. }) => {
            context.error(2, "usage", &context.lang.t("show-usage"), false)
        }
        Some(Command::Resume { reference, print }) => resume::run(&context, &reference, print),
        Some(Command::Relay {
            reference,
            to,
            copy,
            output,
            note,
            last,
            from_turn,
            full,
            cwd,
            no_bundle,
            print,
            clean,
            json,
        }) => relay::run(
            &context,
            relay::RelayArgs {
                reference: reference.as_deref(),
                to,
                copy,
                output,
                note,
                last: last.map(std::num::NonZeroUsize::get),
                from_turn: from_turn.map(std::num::NonZeroUsize::get),
                full,
                cwd: cwd.as_deref(),
                no_bundle,
                print,
                clean,
                json,
            },
        ),
        Some(Command::New { agent, cwd, print }) => new::run(&context, agent, cwd, print),
        Some(Command::Integrate { target }) => integrate::run(target),
        Some(Command::Skill {
            action: crate::SkillAction::Install { agents, dry_run },
        }) => skill::install(&context, &agents, dry_run),
        Some(Command::Doctor { json }) => doctor::run(&context, json),
    }
}
