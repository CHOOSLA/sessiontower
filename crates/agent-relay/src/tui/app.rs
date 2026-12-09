use super::{list, memory, preview::Preview};
use crate::cmd::{Context, refresh_index};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::{Terminal, backend::Backend};
use relay_core::{
    config::{Action, KeySpec, agent_installed},
    index::{Index, Refresh},
    model::{AgentId, ListScope, Session},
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
pub(super) enum Outcome {
    Quit,
    Resume(String),
    NoAgents,
}

pub(super) struct Row {
    pub index: usize,
    pub via_message: Option<String>,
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
    pending: Option<Receiver<(Refresh, f64, bool)>>,
    index: Option<Index>,
    started: Instant,
    last_input: Instant,
    sampled_idle: bool,
    stats: LaunchStats,
}

impl<'a> App<'a> {
    pub fn new(ctx: &'a Context, started: Instant) -> Self {
        let index = Index::load(&ctx.paths.cache);
        let sessions = index.sessions_for(&ctx.agents);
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
            index: Some(index),
            started,
            last_input: Instant::now(),
            sampled_idle: false,
            stats: LaunchStats::default(),
        };
        app.has_warnings = app.sessions.iter().any(|session| session.warnings > 0);
        app.filter_rows();
        app
    }

    pub fn open<B: Backend>(&mut self, terminal: &mut Terminal<B>) -> io::Result<()> {
        self.draw(terminal)?;
        self.stats.first_frame_ms = Some(ms(self.started.elapsed()));
        self.last_input = Instant::now();
        let Some(mut index) = self.index.take() else {
            return Ok(());
        };
        let (tx, rx) = mpsc::channel();
        let agents = self.ctx.agents.clone();
        let env = self.ctx.env.clone();
        let cache = self.ctx.paths.cache.clone();
        std::thread::spawn(move || {
            let started = Instant::now();
            let refresh = refresh_index(&mut index, &agents, &cache);
            drop(index);
            let has_agents = !refresh.sessions.is_empty()
                || agents.iter().any(|agent| agent_installed(agent, &env));
            let _ = tx.send((refresh, ms(started.elapsed()), has_agents));
        });
        self.pending = Some(rx);
        Ok(())
    }

    pub fn draw<B: Backend>(&mut self, terminal: &mut Terminal<B>) -> io::Result<()> {
        let started = Instant::now();
        let mut drew_preview = false;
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
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok((refresh, refresh_ms, has_agents)) => {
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
                Err(TryRecvError::Empty) => {}
            }
        }
        if !self.sampled_idle
            && self.pending.is_none()
            && self.last_input.elapsed() >= Duration::from_secs(5)
        {
            self.stats.rss_idle_mb = memory::rss_mb();
            self.sampled_idle = true;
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
        self.open(terminal)?;
        loop {
            if let Some(outcome) = self.tick(terminal)? {
                return Ok(outcome);
            }
            if !event::poll(TICK)? {
                continue;
            }
            match event::read()? {
                Event::Key(key) if key.kind != KeyEventKind::Release => {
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
            self.capture_selection();
            self.filter.push(ch);
            self.filter_rows();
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
                self.capture_selection();
                self.filter.clear();
                self.filter_rows();
                return (None, true);
            }
            Some(Action::PreviewToggle) => {
                self.preview.toggle();
                return (None, true);
            }
            Some(_) => return (None, false),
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
                self.capture_selection();
                self.filter.pop();
                self.filter_rows();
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
    use relay_core::{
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
}
