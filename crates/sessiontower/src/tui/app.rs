use super::{
    list, memory, osc,
    picker::{self, Picked, Picker},
    preview::Preview,
    theme::{self, Theme},
};
use crate::cmd::{Context, refresh_index};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::{Terminal, backend::Backend};
use sessiontower_core::{
    config::{Action, KeySpec, agent_installed},
    index::{Refresh, Warm},
    launch::{program_available, program_of},
    model::{AgentId, AgentSpec, ListScope, Session},
    search::{Query, search},
    state::{LaunchStats, now_ms},
};
use std::{
    io,
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};

pub(super) const TICK: Duration = Duration::from_millis(25);

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Quit,
    Resume(String),
    Relay { reference: String, to: AgentId },
    New { agent: AgentId, cwd: PathBuf },
    NoAgents,
}

/// Which agents can start a relay (`start`) and a new session (`new`), found in the
/// background after the first frame so opening the picker never waits for a login shell.
type Availability = Vec<(AgentId, bool, bool)>;

/// Whether an agent can be chosen: its relay command (`relay`) or its new-session command.
fn installed(found: Availability, relay: bool) -> impl Fn(&AgentSpec) -> bool {
    move |agent| {
        found
            .iter()
            .find(|(id, _, _)| *id == agent.id)
            .is_some_and(|(_, start, new)| if relay { *start } else { *new })
    }
}

/// How long the terminal has to say its background colour (research R17). The first frame is
/// already drawn; keys typed meanwhile are kept and handled after it.
const THEME_WAIT: Duration = Duration::from_millis(500);

/// Picker art animates at about 30 frames per second.
const ANIMATION_FRAME: Duration = Duration::from_millis(33);

pub(super) struct Row {
    pub index: usize,
    pub via_message: Option<String>,
}

/// What the background refresh sends.
enum Update {
    /// The cached rows again, now with the user's message texts, decoded before the rescan:
    /// a rescan of every store, after an upgrade, can take a minute (research R3).
    Texts(Vec<Session>),
    Done(Refresh, f64, bool),
}

pub(super) struct App<'a> {
    pub ctx: &'a Context,
    pub scope: ListScope,
    pub filter: String,
    pub query: Query,
    pub sessions: Vec<Session>,
    pub rows: Vec<Row>,
    pub selected: usize,
    pub scroll: usize,
    pub page: usize,
    pub has_warnings: bool,
    preview: Preview,
    current_dir: PathBuf,
    anchor: Option<(AgentId, String)>,
    pending: Option<Receiver<Update>>,
    /// The cache read for the first frame; the refresh decodes its index off the UI thread.
    warm: Option<Warm>,
    started: Instant,
    last_input: Instant,
    sampled_idle: bool,
    stats: LaunchStats,
    pub picker: Option<Picker>,
    /// Colours for this launch (research R17).
    pub theme: Theme,
    /// Ask the terminal for its background after the first frame (`interact` only).
    query_theme: bool,
    late_reply: osc::LateReply,
    availability: Option<Availability>,
    pending_availability: Option<Receiver<Availability>>,
    last_frame: Instant,
}

impl<'a> App<'a> {
    pub fn new(ctx: &'a Context, started: Instant) -> Self {
        let warm = Warm::load(&ctx.paths.cache);
        let sessions = warm.sessions_for(&ctx.agents);
        let current_dir = std::env::current_dir().unwrap_or_else(|_| ctx.env.home.clone());
        let mut app = Self {
            ctx,
            scope: ListScope::All,
            filter: String::new(),
            query: Query::default(),
            sessions,
            rows: Vec::new(),
            selected: 0,
            scroll: 0,
            page: 1,
            has_warnings: false,
            preview: Preview::new(ctx.config.ui.preview, &ctx.paths.cache),
            current_dir,
            anchor: None,
            pending: None,
            warm: Some(warm),
            started,
            last_input: Instant::now(),
            sampled_idle: false,
            stats: LaunchStats::default(),
            picker: None,
            theme: Theme::NONE,
            query_theme: false,
            late_reply: osc::LateReply::default(),
            availability: None,
            pending_availability: None,
            last_frame: Instant::now(),
        };
        app.has_warnings = app.sessions.iter().any(|session| session.warnings > 0);
        app.filter_rows();
        app
    }

    pub fn open<B: Backend>(&mut self, terminal: &mut Terminal<B>) -> io::Result<()> {
        self.draw(terminal)?;
        self.stats.first_frame_ms = Some(ms(self.started.elapsed()));
        self.last_input = Instant::now();
        let Some(warm) = self.warm.take() else {
            return Ok(());
        };
        let (tx, rx) = mpsc::channel();
        let agents = self.ctx.agents.clone();
        let env = self.ctx.env.clone();
        let cache = self.ctx.paths.cache.clone();
        std::thread::spawn(move || {
            let started = Instant::now();
            let mut index = warm.into_index();
            let cached = index.sessions_for(&agents);
            // An index that did not decode has no rows to replace the shown ones with.
            if !cached.is_empty() {
                let _ = tx.send(Update::Texts(cached));
            }
            let refresh = refresh_index(&mut index, &agents, &cache);
            drop(index);
            let has_agents = !refresh.sessions.is_empty()
                || agents.iter().any(|agent| agent_installed(agent, &env));
            let _ = tx.send(Update::Done(refresh, ms(started.elapsed()), has_agents));
        });
        self.pending = Some(rx);
        let (tx, rx) = mpsc::channel();
        let agents = self.ctx.agents.clone();
        let env = self.ctx.env.clone();
        let cwd = self.current_dir.clone();
        let use_shell = self.ctx.config.launch.use_shell;
        std::thread::spawn(move || {
            // Each program is looked up once, though start and new commands usually share it.
            let mut known: Vec<(String, bool)> = Vec::new();
            let mut available = |template: &str| {
                let Some(program) = program_of(template, env.os) else {
                    return false;
                };
                if let Some((_, found)) = known.iter().find(|(p, _)| *p == program) {
                    return *found;
                }
                let found = program_available(&program, &env, &cwd, use_shell);
                known.push((program, found));
                found
            };
            let found = agents
                .iter()
                .map(|agent| {
                    let start = available(&agent.start_cmd);
                    let new = available(&agent.new_cmd);
                    (agent.id, start, new)
                })
                .collect();
            let _ = tx.send(found);
        });
        self.pending_availability = Some(rx);
        Ok(())
    }

    /// Takes the background agent check's answer if it has arrived; never waits for it.
    fn poll_availability(&mut self) -> bool {
        if self.availability.is_some() {
            return false;
        }
        let Some(rx) = &self.pending_availability else {
            return false;
        };
        match rx.try_recv() {
            Ok(found) => self.availability = Some(found),
            Err(TryRecvError::Empty) => return false,
            // The check failed: every card stays disabled rather than guessing.
            Err(TryRecvError::Disconnected) => self.availability = Some(Vec::new()),
        }
        self.pending_availability = None;
        true
    }

    fn open_picker(&mut self, relay: bool, now: Instant) -> bool {
        let mode = if relay {
            let Some(session) = self.selection() else {
                return false;
            };
            picker::Mode::Relay {
                reference: session.reference(),
                source: session.agent,
                title: if session.title == sessiontower_core::model::UNTITLED {
                    self.ctx.lang.t("untitled")
                } else {
                    session.title.clone()
                },
            }
        } else {
            picker::Mode::New {
                cwd: self.current_dir.clone(),
            }
        };
        self.poll_availability();
        let ctx = self.ctx;
        let art = |id| ctx.config.art(id, &ctx.env);
        let availability = self.availability.clone();
        let installed = availability.map(|found| installed(found, relay));
        self.picker = Some(Picker::new(
            &ctx.agents,
            &art,
            mode,
            installed.as_ref().map(|f| f as &dyn Fn(&AgentSpec) -> bool),
            &ctx.lang,
            now,
        ));
        true
    }

    /// Fills in the cards once the background check answers.
    fn update_picker(&mut self) -> bool {
        if !self.poll_availability() {
            return false;
        }
        let Some(relay) = self
            .picker
            .as_ref()
            .map(|p| matches!(p.mode, picker::Mode::Relay { .. }))
        else {
            return false;
        };
        let ctx = self.ctx;
        let installed = installed(self.availability.clone().unwrap_or_default(), relay);
        if let Some(picker) = self.picker.as_mut() {
            picker.set_installed(&ctx.agents, &installed, &ctx.lang);
        }
        true
    }

    /// Reduce motion: the setting, or the screen-reader mode, which implies it.
    fn still(&self) -> bool {
        self.ctx.config.ui.reduce_motion || self.ctx.config.ui.screen_reader
    }

    pub fn draw<B: Backend>(&mut self, terminal: &mut Terminal<B>) -> io::Result<()> {
        let started = Instant::now();
        let mut drew_preview = false;
        if let Some(picker) = self.picker.as_mut() {
            let still = self.ctx.config.ui.reduce_motion || self.ctx.config.ui.screen_reader;
            let lang = &self.ctx.lang;
            let theme = self.theme;
            terminal
                .draw(|frame| picker.render(frame, frame.area(), lang, &theme, still, started))
                .map_err(|error| io::Error::other(error.to_string()))?;
            if let Some(ms) = picker.frame_max_ms {
                self.stats.animation_frame_max_ms =
                    Some(self.stats.animation_frame_max_ms.map_or(ms, |m| m.max(ms)));
            }
            self.last_frame = Instant::now();
            return Ok(());
        }
        terminal
            .draw(|frame| {
                let (list_area, preview_area) = self.preview.areas(frame.area());
                let session = preview_area
                    .and(self.rows.get(self.selected))
                    .map(|row| &self.sessions[row.index]);
                self.preview.select(session, &self.ctx.lang, started);
                list::render(frame, self, list_area);
                if let Some(area) = preview_area {
                    self.preview.render(frame, area, &self.ctx.lang);
                    drew_preview = true;
                }
            })
            .map_err(|error| io::Error::other(error.to_string()))?;
        if drew_preview {
            self.preview.record_draw(&mut self.stats);
        }
        Ok(())
    }

    pub fn tick<B: Backend>(&mut self, terminal: &mut Terminal<B>) -> io::Result<Option<Outcome>> {
        while let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(Update::Texts(sessions)) => {
                    self.capture_selection();
                    self.sessions = sessions;
                    self.filter_rows();
                    self.draw(terminal)?;
                }
                Ok(Update::Done(refresh, refresh_ms, has_agents)) => {
                    if !has_agents {
                        return Ok(Some(Outcome::NoAgents));
                    }
                    self.capture_selection();
                    self.has_warnings = refresh.store_warnings.values().any(|&n| n > 0)
                        || refresh.sessions.iter().any(|session| session.warnings > 0);
                    self.sessions = refresh.sessions;
                    self.stats.refresh_ms = Some(refresh_ms);
                    self.pending = None;
                    self.filter_rows();
                    self.draw(terminal)?;
                }
                Err(TryRecvError::Disconnected) => {
                    self.pending = None;
                    return Err(io::Error::other(self.ctx.lang.t("tui-refresh-failed")));
                }
                Err(TryRecvError::Empty) => break,
            }
        }
        if !self.sampled_idle
            && self.pending.is_none()
            && self.last_input.elapsed() >= Duration::from_secs(5)
        {
            self.stats.rss_idle_mb = memory::rss_mb();
            self.sampled_idle = true;
        }
        if self.picker.is_some() {
            let checked = self.update_picker();
            if checked || (!self.still() && self.last_frame.elapsed() >= ANIMATION_FRAME) {
                self.draw(terminal)?;
            }
            return Ok(None);
        }
        if self.preview.poll() {
            self.draw(terminal)?;
        }
        Ok(None)
    }

    pub fn refreshing(&self) -> bool {
        self.pending.is_some()
    }

    pub fn interact<B: Backend>(&mut self, terminal: &mut Terminal<B>) -> io::Result<Outcome> {
        let detection = theme::start(
            &self.ctx.env,
            self.ctx.config.ui.theme,
            &self.ctx.paths.state,
        );
        self.theme = detection.initial;
        self.query_theme = detection.query;
        self.open(terminal)?;
        if self.query_theme {
            // Before the loop reads input, so the answer never reaches the list as keys.
            if let Some(reply) = osc::query(THEME_WAIT) {
                if reply.answered {
                    self.theme =
                        theme::finish(&self.ctx.env, reply.background, &self.ctx.paths.state);
                } else {
                    // No answer in time: keep the remembered theme and drop a late one.
                    self.theme = theme::silent(&self.ctx.env, self.theme);
                    self.late_reply.arm();
                }
                let now = Instant::now();
                for c in reply.typed.chars() {
                    let key = KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
                    if let (Some(outcome), _) = self.key(key, now) {
                        return Ok(outcome);
                    }
                }
                self.draw(terminal)?;
            }
        }
        loop {
            if let Some(outcome) = self.tick(terminal)? {
                return Ok(outcome);
            }
            if !event::poll(TICK)? {
                continue;
            }
            match event::read()? {
                Event::Key(key) if key.kind != KeyEventKind::Release => {
                    if self.late_reply.swallow(&key) {
                        continue;
                    }
                    let (outcome, redraw) = self.key(key, Instant::now());
                    if let Some(outcome) = outcome {
                        return Ok(outcome);
                    }
                    if redraw {
                        self.draw(terminal)?;
                    }
                }
                Event::Resize(_, _) => self.draw(terminal)?,
                _ => {}
            }
        }
    }

    pub fn key(&mut self, key: KeyEvent, now: Instant) -> (Option<Outcome>, bool) {
        self.last_input = now;
        self.sampled_idle = false;
        if let Some(picker) = self.picker.as_mut() {
            let spec = key_spec(key);
            return match picker.key(key, &self.ctx.config.keys, spec.as_ref()) {
                Picked::Stay(redraw) => (None, redraw),
                Picked::Back => {
                    self.picker = None;
                    (None, true)
                }
                Picked::Quit => (Some(Outcome::Quit), false),
                Picked::Choose(to) => {
                    let picker = self.picker.take().expect("picker is open");
                    let outcome = match picker.mode {
                        picker::Mode::Relay { reference, .. } => Outcome::Relay { reference, to },
                        picker::Mode::New { cwd } => Outcome::New { agent: to, cwd },
                    };
                    (Some(outcome), false)
                }
            };
        }
        let code = key.code;
        let mods = key.modifiers;
        if code == KeyCode::Char('c') && mods == KeyModifiers::CONTROL {
            return (Some(Outcome::Quit), false);
        }
        if code == KeyCode::Esc && mods.is_empty() {
            let elapsed = now.saturating_duration_since(self.started);
            return (
                (elapsed >= Duration::from_millis(self.ctx.config.launch.ignore_esc_ms))
                    .then_some(Outcome::Quit),
                false,
            );
        }
        if let KeyCode::Char(ch) = code
            && !ch.is_control()
            && (mods - KeyModifiers::SHIFT).is_empty()
        {
            self.filter.push(ch);
            self.refilter();
            return (None, true);
        }
        let action = key_spec(key).and_then(|spec| self.ctx.config.keys.action_for(&spec));
        match action {
            Some(Action::Resume) => {
                return (
                    self.selection()
                        .map(|session| Outcome::Resume(session.reference())),
                    false,
                );
            }
            Some(Action::FolderToggle) => {
                self.capture_selection();
                self.scope = self.scope.toggled(&self.current_dir);
                self.filter_rows();
                return (None, true);
            }
            Some(Action::ClearFilter) => {
                // Clearing an empty filter changes nothing, so the selection stays.
                if !self.filter.is_empty() {
                    self.filter.clear();
                    self.refilter();
                }
                return (None, true);
            }
            Some(Action::PreviewToggle) => {
                self.preview.toggle();
                return (None, true);
            }
            Some(Action::Relay) => return (None, self.open_picker(true, now)),
            Some(Action::NewSession) => return (None, self.open_picker(false, now)),
            None => {}
        }
        if mods == KeyModifiers::ALT && matches!(code, KeyCode::Up | KeyCode::Down) {
            return (None, self.preview.scroll(code == KeyCode::Up));
        }
        if !mods.is_empty() {
            return (None, false);
        }
        match code {
            KeyCode::Up => self.select(self.selected.saturating_sub(1)),
            KeyCode::Down => self.select(self.selected + 1),
            KeyCode::PageUp => self.select(self.selected.saturating_sub(self.page)),
            KeyCode::PageDown => self.select(self.selected + self.page),
            KeyCode::Home => self.select(0),
            KeyCode::End => self.select(self.rows.len().saturating_sub(1)),
            KeyCode::Backspace => {
                if self.filter.pop().is_some() {
                    self.refilter();
                }
            }
            _ => return (None, false),
        }
        (None, true)
    }

    fn selection(&self) -> Option<&Session> {
        self.rows
            .get(self.selected)
            .map(|row| &self.sessions[row.index])
    }

    fn capture_selection(&mut self) {
        if self.anchor.is_none() {
            self.anchor = self
                .selection()
                .map(|session| (session.agent, session.id.clone()));
        }
    }

    /// The filter text changed: the best match is selected (US1/AC2). Refreshes, the folder
    /// toggle and the picker keep the selected session instead (`capture_selection`).
    fn refilter(&mut self) {
        self.anchor = None;
        self.filter_rows();
        self.select(0);
    }

    fn select(&mut self, index: usize) {
        self.selected = index.min(self.rows.len().saturating_sub(1));
        self.anchor = self
            .selection()
            .map(|session| (session.agent, session.id.clone()));
    }

    pub fn select_reference(&mut self, reference: &str) -> bool {
        let Some(index) = self
            .rows
            .iter()
            .position(|row| self.sessions[row.index].reference() == reference)
        else {
            return false;
        };
        self.select(index);
        self.last_input = Instant::now();
        self.sampled_idle = false;
        true
    }

    pub fn preview_waiting(&self) -> bool {
        self.preview.waiting()
    }

    pub fn preview_ready(&self) -> bool {
        self.preview.ready()
    }

    fn filter_rows(&mut self) {
        self.query = Query::parse(&self.filter);
        self.rows = search(&self.sessions, &self.query, &self.scope)
            .into_iter()
            .map(|matched| Row {
                index: matched.index,
                via_message: matched.via_message.map(str::to_owned),
            })
            .collect();
        self.selected = self
            .anchor
            .as_ref()
            .and_then(|(agent, id)| {
                self.rows.iter().position(|row| {
                    let session = &self.sessions[row.index];
                    session.agent == *agent && session.id == *id
                })
            })
            .unwrap_or(0);
        self.scroll = self.scroll.min(self.selected);
    }

    pub fn save_stats(&mut self) {
        self.stats.at = now_ms();
        let _ = self.stats.write(&self.ctx.paths.state);
    }
}

fn ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn key_spec(key: KeyEvent) -> Option<KeySpec> {
    let code = match key.code {
        KeyCode::Char(' ') => "space".into(),
        KeyCode::Char(character) => character.to_lowercase().to_string(),
        KeyCode::Enter => "enter".into(),
        KeyCode::Tab => "tab".into(),
        KeyCode::BackTab => "backtab".into(),
        KeyCode::Backspace => "backspace".into(),
        KeyCode::Delete => "delete".into(),
        KeyCode::Insert => "insert".into(),
        KeyCode::Home => "home".into(),
        KeyCode::End => "end".into(),
        KeyCode::PageUp => "pageup".into(),
        KeyCode::PageDown => "pagedown".into(),
        KeyCode::Up => "up".into(),
        KeyCode::Down => "down".into(),
        KeyCode::Left => "left".into(),
        KeyCode::Right => "right".into(),
        KeyCode::Esc => "esc".into(),
        KeyCode::F(n) => format!("f{n}"),
        _ => return None,
    };
    Some(KeySpec {
        code,
        ctrl: key.modifiers.contains(KeyModifiers::CONTROL),
        alt: key.modifiers.contains(KeyModifiers::ALT),
        shift: key.modifiers.contains(KeyModifiers::SHIFT),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sessiontower_core::{
        config::{Config, Env, Os, paths},
        i18n::I18n,
    };

    #[test]
    fn startup_escape_and_folder_scope_preserve_the_selection() {
        let dir = tempfile::tempdir().unwrap();
        let env = Env::new(dir.path(), Os::current());
        let config = Config::default();
        let ctx = Context {
            paths: paths(&env),
            env,
            config,
            agents: Vec::new(),
            lang: I18n::new("en"),
        };
        let start = Instant::now();
        let mut app = App::new(&ctx, start);
        app.current_dir = dir.path().to_path_buf();
        let mut here = Session::new(AgentId::Codex, "here", "here.jsonl").unwrap();
        here.cwd = Some(app.current_dir.clone());
        let mut away = Session::new(AgentId::Claude, "away", "away.jsonl").unwrap();
        away.cwd = Some(dir.path().join("nested"));
        app.sessions = vec![here, away];
        app.filter_rows();

        let esc = KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE);
        assert_eq!(app.key(esc, start + Duration::from_millis(10)).0, None);
        app.key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE), start);
        assert_eq!(app.selection().unwrap().id, "away");
        let toggle = KeyEvent::new(KeyCode::Char('d'), KeyModifiers::CONTROL);
        app.key(toggle, start);
        assert_eq!(app.rows.len(), 1);
        assert_eq!(app.selection().unwrap().id, "here");
        app.sessions.reverse();
        app.filter_rows();
        app.key(toggle, start);
        assert_eq!(app.selection().unwrap().id, "away");
        assert_eq!(
            app.key(esc, start + Duration::from_millis(400)).0,
            Some(Outcome::Quit)
        );
    }

    #[test]
    fn typing_selects_the_best_match_and_a_refresh_keeps_it() {
        let dir = tempfile::tempdir().unwrap();
        let env = Env::new(dir.path(), Os::current());
        let ctx = Context {
            paths: paths(&env),
            env,
            config: Config::default(),
            agents: Vec::new(),
            lang: I18n::new("en"),
        };
        let start = Instant::now();
        let mut app = App::new(&ctx, start);
        let mut newest = Session::new(AgentId::Codex, "newest", "newest.jsonl").unwrap();
        newest.title = "misc chores".into();
        newest.user_texts = vec!["the login page again".into()];
        newest.last_at = Some(2);
        let mut titled = Session::new(AgentId::Claude, "titled", "titled.jsonl").unwrap();
        titled.title = "login redirect".into();
        titled.last_at = Some(1);
        app.sessions = vec![newest, titled];
        app.filter_rows();
        assert_eq!(app.selection().unwrap().id, "newest");
        for c in "login".chars() {
            app.key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE), start);
        }
        // The newest session still matches through a message, but the title match ranks first.
        assert_eq!(app.rows.len(), 2);
        assert_eq!(app.selection().unwrap().id, "titled");
        // A refresh keeps a session the user moved to, though it ranks lower.
        app.key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE), start);
        assert_eq!(app.selection().unwrap().id, "newest");
        app.capture_selection();
        app.sessions.reverse();
        app.filter_rows();
        assert_eq!(app.rows.len(), 2);
        assert_eq!(app.selection().unwrap().id, "newest");
        // Deleting a character selects the best match again.
        app.key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE), start);
        assert_eq!(app.selection().unwrap().id, "titled");
        // Backspace and clear on an empty filter leave the selection where it is.
        app.filter.clear();
        app.filter_rows();
        app.key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE), start);
        let before = app.selection().unwrap().id.clone();
        app.key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE), start);
        assert_eq!(app.selection().unwrap().id, before);
    }

    /// The first rows have no message texts; the cached ones arrive before the rescan ends,
    /// which after an upgrade parses every store again.
    #[test]
    fn message_matches_appear_before_the_rescan_ends() {
        use ratatui::backend::TestBackend;
        let dir = tempfile::tempdir().unwrap();
        let env = Env::new(dir.path(), Os::current());
        let ctx = Context {
            paths: paths(&env),
            env,
            config: Config::default(),
            agents: Vec::new(),
            lang: I18n::new("en"),
        };
        let start = Instant::now();
        let mut app = App::new(&ctx, start);
        let mut row = Session::new(AgentId::Claude, "row", "row.jsonl").unwrap();
        row.title = "misc chores".into();
        let mut other = Session::new(AgentId::Codex, "other", "other.jsonl").unwrap();
        other.title = "login redirect".into();
        app.sessions = vec![row.clone(), other.clone()];
        app.filter_rows();
        for c in "page".chars() {
            app.key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE), start);
        }
        assert!(app.rows.is_empty());

        let (tx, rx) = mpsc::channel();
        app.pending = Some(rx);
        row.user_texts = vec!["the login page again".into()];
        tx.send(Update::Texts(vec![row, other])).unwrap();
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        assert!(app.tick(&mut terminal).unwrap().is_none());
        assert_eq!(app.rows.len(), 1);
        assert_eq!(app.selection().unwrap().id, "row");
        assert!(app.refreshing());
        drop(tx);
        assert!(app.tick(&mut terminal).is_err());
    }

    #[test]
    fn preview_renders_on_narrow_terminals_and_toggle_keeps_the_selection() {
        use ratatui::backend::TestBackend;
        let home = tempfile::tempdir().unwrap();
        let env = Env::new(home.path(), Os::current());
        let config = Config::default();
        let ctx = Context {
            paths: paths(&env),
            env,
            config,
            agents: Vec::new(),
            lang: I18n::new("en"),
        };
        let path = home.path().join("session.jsonl");
        let user = serde_json::json!({"type":"user","message":{"content":"distinct preview text"}});
        let reply = serde_json::json!({
            "type":"assistant", "message":{"content":[{
                "type":"text", "text": format!("{} reply end", "many words ".repeat(100)),
            }]}
        });
        std::fs::write(&path, format!("{user}\n{reply}\n")).unwrap();
        let mut app = App::new(&ctx, Instant::now());
        app.sessions
            .push(Session::new(AgentId::Claude, "preview-id", path).unwrap());
        app.filter_rows();
        let mut terminal = Terminal::new(TestBackend::new(70, 24)).unwrap();
        app.draw(&mut terminal).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while app.preview_waiting() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
            app.tick(&mut terminal).unwrap();
        }
        let buffer = |terminal: &Terminal<TestBackend>| {
            terminal
                .backend()
                .buffer()
                .content()
                .iter()
                .map(|cell| cell.symbol())
                .collect::<String>()
        };
        assert!(buffer(&terminal).contains("distinct preview text"));
        assert!(buffer(&terminal).contains("Assistant"));
        assert!(buffer(&terminal).contains("reply end"));
        app.key(
            KeyEvent::new(KeyCode::Up, KeyModifiers::ALT),
            Instant::now(),
        );
        app.draw(&mut terminal).unwrap();
        assert!(buffer(&terminal).contains("distinct preview text"));
        assert!(!buffer(&terminal).contains("reply end"));
        app.key(
            KeyEvent::new(KeyCode::Down, KeyModifiers::ALT),
            Instant::now(),
        );
        let toggle = KeyEvent::new(KeyCode::Char('t'), KeyModifiers::CONTROL);
        app.key(toggle, Instant::now());
        app.draw(&mut terminal).unwrap();
        assert!(!buffer(&terminal).contains("distinct preview text"));
        app.key(toggle, Instant::now());
        app.draw(&mut terminal).unwrap();
        assert!(buffer(&terminal).contains("distinct preview text"));
        assert_eq!(app.selection().unwrap().id, "preview-id");
        assert!(app.stats.preview_cached_max_ms.is_some());
    }

    #[test]
    fn tab_opens_the_relay_picker_and_esc_returns_with_filter_and_selection() {
        use ratatui::backend::TestBackend;
        let dir = tempfile::tempdir().unwrap();
        let env = Env::new(dir.path(), Os::current());
        let config = Config::default();
        let agents = config.configured_agents(&env);
        let ctx = Context {
            paths: paths(&env),
            env,
            config,
            agents,
            lang: I18n::new("en"),
        };
        let start = Instant::now();
        let mut app = App::new(&ctx, start);
        let mut a = Session::new(AgentId::Codex, "aaa", "a.jsonl").unwrap();
        a.set_title("first login").unwrap();
        let mut b = Session::new(AgentId::Claude, "bbb", "b.jsonl").unwrap();
        b.set_title("second login").unwrap();
        app.sessions = vec![a, b];
        app.filter_rows();
        // Every agent installed for this test.
        app.availability = Some(AgentId::ALL.iter().map(|&id| (id, true, true)).collect());
        let later = start + Duration::from_secs(1);
        for ch in "login".chars() {
            app.key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE), later);
        }
        app.key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE), later);
        assert_eq!(app.selection().unwrap().id, "bbb");
        let tab = KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE);
        assert_eq!(app.key(tab, later), (None, true));
        assert!(app.picker.is_some());
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        app.draw(&mut terminal).unwrap();
        assert!(app.stats.animation_frame_max_ms.is_some());
        // Typed characters do not reach the filter while the picker is open.
        app.key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE), later);
        let esc = KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE);
        assert_eq!(app.key(esc, later), (None, true));
        assert!(app.picker.is_none());
        assert_eq!(app.filter, "login");
        assert_eq!(app.selection().unwrap().id, "bbb");
        // Tab + number = 2 keys (SC-003): card 1 is Codex, the first agent that is not Claude.
        app.key(tab, later);
        let (outcome, _) = app.key(KeyEvent::new(KeyCode::Char('1'), KeyModifiers::NONE), later);
        assert_eq!(
            outcome,
            Some(Outcome::Relay {
                reference: "claude:bbb".into(),
                to: AgentId::Codex
            })
        );
        // Tab + Enter chooses the highlighted first card.
        app.key(tab, later);
        let (outcome, _) = app.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE), later);
        assert!(matches!(
            outcome,
            Some(Outcome::Relay {
                to: AgentId::Codex,
                ..
            })
        ));
        // Ctrl+O starts a new session in the current folder.
        let ctrl_o = KeyEvent::new(KeyCode::Char('o'), KeyModifiers::CONTROL);
        app.key(ctrl_o, later);
        let (outcome, _) = app.key(KeyEvent::new(KeyCode::Char('3'), KeyModifiers::NONE), later);
        assert_eq!(
            outcome,
            Some(Outcome::New {
                agent: AgentId::Agy,
                cwd: app.current_dir.clone()
            })
        );
    }
}
