use super::{
    list, memory, osc,
    picker::{self, Picked, Picker},
    preview::{Preview, PreviewAnchor},
    theme::{self, Theme},
};
use crate::cmd::{Context, refresh_index};
use crossterm::event::{
    self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent,
    MouseEventKind,
};
use ratatui::{Terminal, backend::Backend, layout::Rect};
use sessiontower_core::{
    config::{Action, KeySpec, agent_installed},
    handoff::HandoffOptions,
    i18n::I18n,
    index::{Refresh, Warm},
    launch::{program_available, program_of},
    model::{AgentId, AgentSpec, ListScope, Session},
    search::{Query, in_scope, search},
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
    Relay {
        reference: String,
        to: AgentId,
        options: HandoffOptions,
        preview_anchor: Option<PreviewAnchor>,
    },
    New {
        agent: AgentId,
        cwd: PathBuf,
    },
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Focus {
    List,
    Preview,
}

#[derive(Debug, Default)]
pub(super) struct LayoutRects {
    pub search_box: Option<Rect>,
    pub list_panel: Option<Rect>,
    pub list_rows: Rect,
    pub row_hits: Vec<(u16, usize)>,
    pub preview: Option<Rect>,
    pub agent_tabs: Vec<(Rect, Option<AgentId>)>,
    pub scope_pill: Option<Rect>,
    pub lang_pill: Option<Rect>,
}

impl LayoutRects {
    pub fn clear(&mut self) {
        self.search_box = None;
        self.list_panel = None;
        self.list_rows = Rect::default();
        self.row_hits.clear();
        self.preview = None;
        self.agent_tabs.clear();
        self.scope_pill = None;
        self.lang_pill = None;
    }
}

fn contains(rect: Rect, col: u16, row: u16) -> bool {
    col >= rect.x
        && col < rect.x.saturating_add(rect.width)
        && row >= rect.y
        && row < rect.y.saturating_add(rect.height)
}

pub(super) struct App<'a> {
    pub ctx: &'a Context,
    pub lang: I18n,
    pub focus: Focus,
    pub layout_rects: LayoutRects,
    pub scope: ListScope,
    pub agent_filter: Option<AgentId>,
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
    pending_modal_action: Option<Receiver<ModalActionDone>>,
    last_frame: Instant,
}

struct ModalActionDone {
    status: String,
    osc52_seq: Option<Vec<u8>>,
}

impl<'a> App<'a> {
    pub fn new(ctx: &'a Context, started: Instant) -> Self {
        let warm = Warm::load(&ctx.paths.cache);
        let sessions = warm.sessions_for(&ctx.agents);
        let current_dir = std::env::current_dir().unwrap_or_else(|_| ctx.env.home.clone());
        let mut app = Self {
            ctx,
            lang: I18n::new(ctx.lang.lang()),
            focus: Focus::List,
            layout_rects: LayoutRects::default(),
            scope: ListScope::All,
            agent_filter: None,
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
            pending_modal_action: None,
            last_frame: Instant::now(),
        };
        app.has_warnings = app.sessions.iter().any(|session| session.warnings > 0);
        app.filter_rows();
        app
    }

    pub fn open<B: Backend>(&mut self, terminal: &mut Terminal<B>) -> io::Result<()> {
        let had_warm = if let Some(warm) = self.warm.take() {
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
            true
        } else {
            false
        };
        self.draw(terminal)?;
        self.stats.first_frame_ms = Some(ms(self.started.elapsed()));
        self.last_input = Instant::now();
        if !had_warm {
            return Ok(());
        }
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
                title: session.title.clone(),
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
        let anchor = if relay {
            self.preview.top_turns_from_end()
        } else {
            None
        };
        let picker = Picker::new(
            &ctx.agents,
            &art,
            mode,
            installed.as_ref().map(|f| f as &dyn Fn(&AgentSpec) -> bool),
            &self.lang,
            now,
        )
        .with_preview_anchor(anchor);
        self.picker = Some(picker);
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
            picker.set_installed(&ctx.agents, &installed, &self.lang);
        }
        true
    }

    /// Cycles the active TUI language across all shipped Fluent bundles.
    pub fn cycle_language(&mut self) {
        self.lang = self.lang.next_language();
        if let Some(picker) = self.picker.as_mut() {
            picker.refresh_language(&self.lang);
        }
    }

    /// Reduce motion: the setting, or the screen-reader mode, which implies it.
    fn still(&self) -> bool {
        self.ctx.config.ui.reduce_motion || self.ctx.config.ui.screen_reader
    }

    pub fn draw<B: Backend>(&mut self, terminal: &mut Terminal<B>) -> io::Result<()> {
        let started = Instant::now();
        let mut drew_preview = false;
        let still = self.ctx.config.ui.reduce_motion || self.ctx.config.ui.screen_reader;
        let modal_open = self.picker.is_some();
        terminal
            .draw(|frame| {
                let area = frame.area();
                if modal_open && !picker::Picker::modal(area) {
                    if let Some(picker) = self.picker.as_mut() {
                        picker.render(frame, area, &self.lang, &self.theme, still, started);
                    }
                    return;
                }
                let preview_area = list::render_screen(frame, self, area);
                if preview_area.is_none() {
                    self.focus = Focus::List;
                }
                if let Some(pane) = preview_area {
                    let initial_loading = self.sessions.is_empty() && self.refreshing();
                    let session = self
                        .rows
                        .get(self.selected)
                        .map(|row| &self.sessions[row.index]);
                    self.preview.select(session, &self.lang, started);
                    self.preview.render(
                        frame,
                        pane,
                        &self.lang,
                        &self.theme,
                        &self.ctx.agents,
                        &self.ctx.env.home,
                        self.query.terms(),
                        &self.ctx.config.keys,
                        self.focus == Focus::Preview && !modal_open,
                        initial_loading,
                    );
                    drew_preview = true;
                }
                if let Some(picker) = self.picker.as_mut() {
                    picker.render(frame, area, &self.lang, &self.theme, still, started);
                }
            })
            .map_err(|error| io::Error::other(error.to_string()))?;
        if let Some(ms) = self.picker.as_ref().and_then(|p| p.frame_max_ms) {
            self.stats.animation_frame_max_ms =
                Some(self.stats.animation_frame_max_ms.map_or(ms, |m| m.max(ms)));
        }
        if modal_open {
            self.last_frame = Instant::now();
        }
        if drew_preview && !modal_open {
            self.preview.record_draw(&mut self.stats);
        }
        Ok(())
    }

    fn spawn_modal_action(&mut self, is_copy: bool) {
        let Some(picker) = self.picker.as_ref() else {
            return;
        };
        let picker::Mode::Relay { reference, .. } = &picker.mode else {
            return;
        };
        let Some(session) = self
            .sessions
            .iter()
            .find(|s| s.reference() == *reference)
            .cloned()
        else {
            return;
        };
        let (opts, anchor) = picker.handoff_options(self.ctx.config.relay.stage_bundle);
        let extra = self.ctx.config.relay.extra_secret_patterns.clone();
        let brief_turns = self.ctx.config.relay.brief_turns;
        let clip_max = self.ctx.config.relay.clipboard_max_chars;
        let protected = self.ctx.config.protected_paths(&self.ctx.env);
        let home = self.ctx.env.home.clone();
        let cur_dir = self.current_dir.clone();
        let lang_code = self.lang.lang().to_string();
        let is_tty = std::io::IsTerminal::is_terminal(&std::io::stdout());
        let is_ssh = std::env::var_os("SSH_TTY").is_some_and(|v| !v.is_empty())
            || std::env::var_os("SSH_CONNECTION").is_some_and(|v| !v.is_empty());
        let in_tmux = std::env::var_os("TMUX").is_some_and(|v| !v.is_empty());
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let lang = I18n::new(&lang_code);
            let Ok(masker) = sessiontower_core::mask::Masker::new(&extra) else {
                let _ = tx.send(ModalActionDone {
                    status: lang.t("masking-failed"),
                    osc52_seq: None,
                });
                return;
            };
            let raw_turns = sessiontower_core::adapters::adapter(session.agent)
                .turns(&session.transcript)
                .map(|t| t.turns)
                .unwrap_or_default();
            let mut resolved_opts = opts;
            if let Some(a) = anchor
                && let Ok(s) = a.resolve(&raw_turns)
            {
                resolved_opts.slice = s;
            }
            let target_dir = match &resolved_opts.folder_mode {
                sessiontower_core::handoff::TargetFolderMode::Session => {
                    session.cwd.as_deref().unwrap_or(home.as_path())
                }
                sessiontower_core::handoff::TargetFolderMode::Current => cur_dir.as_path(),
                sessiontower_core::handoff::TargetFolderMode::Path(p) => p.as_path(),
            };
            let target = if is_copy {
                sessiontower_core::handoff::ExportTarget::Clipboard
            } else {
                sessiontower_core::handoff::ExportTarget::File(target_dir.to_path_buf())
            };
            let exp = sessiontower_core::handoff::build_handoff_export(
                &session,
                &raw_turns,
                &masker,
                &resolved_opts,
                brief_turns,
                target,
                clip_max,
            );
            drop(raw_turns);
            let done = if is_copy {
                if !is_ssh && crate::clipboard::try_native_clipboard(&exp.text) {
                    ModalActionDone {
                        status: lang.t_args(
                            "picker-copy-confirmed",
                            &[
                                ("chars", (exp.chars as u64).into()),
                                ("masked", (exp.masked_secrets as u64).into()),
                            ],
                        ),
                        osc52_seq: None,
                    }
                } else if is_tty
                    && let Some(seq) = crate::clipboard::format_osc52(&exp.text, in_tmux)
                {
                    ModalActionDone {
                        status: lang.t_args(
                            "picker-copy-osc52",
                            &[
                                ("chars", (exp.chars as u64).into()),
                                ("masked", (exp.masked_secrets as u64).into()),
                            ],
                        ),
                        osc52_seq: Some(seq),
                    }
                } else {
                    match sessiontower_core::handoff::write_export_auto(
                        target_dir, &home, &session, &exp.text, &protected,
                    ) {
                        Ok(path) => ModalActionDone {
                            status: lang.t_args(
                                "picker-copy-fallback",
                                &[("path", path.to_string_lossy().into_owned().into())],
                            ),
                            osc52_seq: None,
                        },
                        Err(e) => ModalActionDone {
                            status: lang
                                .t_args("picker-export-error", &[("detail", e.to_string().into())]),
                            osc52_seq: None,
                        },
                    }
                }
            } else {
                match sessiontower_core::handoff::write_export_auto(
                    target_dir, &home, &session, &exp.text, &protected,
                ) {
                    Ok(path) => ModalActionDone {
                        status: lang.t_args(
                            "picker-export-saved",
                            &[
                                ("path", path.to_string_lossy().into_owned().into()),
                                ("chars", (exp.chars as u64).into()),
                                ("masked", (exp.masked_secrets as u64).into()),
                            ],
                        ),
                        osc52_seq: None,
                    },
                    Err(e) => ModalActionDone {
                        status: lang
                            .t_args("picker-export-error", &[("detail", e.to_string().into())]),
                        osc52_seq: None,
                    },
                }
            };
            drop(exp);
            super::memory::release_unused_heap();
            let _ = tx.send(done);
        });
        self.pending_modal_action = Some(rx);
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
                    return Err(io::Error::other(self.lang.t("tui-refresh-failed")));
                }
                Err(TryRecvError::Empty) => break,
            }
        }
        if !self.sampled_idle
            && self.pending.is_none()
            && !self.preview.busy()
            && self.last_input.elapsed() >= Duration::from_secs(5)
        {
            self.stats.rss_idle_mb = memory::rss_mb();
            self.sampled_idle = true;
        }
        if self.picker.is_some() {
            let mut redraw = self.update_picker();
            if let Some(rx) = &self.pending_modal_action {
                match rx.try_recv() {
                    Ok(done) => {
                        self.pending_modal_action = None;
                        if let Some(seq) = done.osc52_seq {
                            use std::io::Write;
                            let mut out = io::stdout().lock();
                            let _ = out.write_all(&seq);
                            let _ = out.flush();
                        }
                        if let Some(picker) = self.picker.as_mut() {
                            picker.status_notice = Some(done.status);
                        }
                        redraw = true;
                    }
                    Err(TryRecvError::Disconnected) => {
                        self.pending_modal_action = None;
                    }
                    Err(TryRecvError::Empty) => {}
                }
            }
            if redraw || (!self.still() && self.last_frame.elapsed() >= ANIMATION_FRAME) {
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

    pub fn interact<B: Backend>(
        &mut self,
        terminal: &mut Terminal<B>,
        after_theme: impl FnOnce() -> io::Result<()>,
    ) -> io::Result<Outcome> {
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
        // Enable mouse capture after OSC 11 probing so motion bytes and VT input toggling
        // do not interfere with theme detection on Unix or Windows ConPTY.
        after_theme()?;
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
                Event::Mouse(mouse) => {
                    let (outcome, redraw) = self.mouse(mouse, Instant::now());
                    if let Some(outcome) = outcome {
                        return Ok(outcome);
                    }
                    if redraw {
                        self.draw(terminal)?;
                    }
                }
                Event::Paste(text) => {
                    if let Some(picker) = self.picker.as_mut() {
                        if picker.editing_note.is_some() {
                            picker.paste(&text);
                            self.draw(terminal)?;
                        }
                    } else if self.focus == Focus::List {
                        let cleaned = sessiontower_core::text::one_line(&text);
                        if !cleaned.is_empty() {
                            self.filter.push_str(&cleaned);
                            self.refilter();
                            self.draw(terminal)?;
                        }
                    }
                }
                Event::Resize(_, _) => self.draw(terminal)?,
                _ => {}
            }
        }
    }

    pub fn mouse(&mut self, mouse: MouseEvent, now: Instant) -> (Option<Outcome>, bool) {
        // Passive mouse motion/release/drag events under ?1003h must not starve the 5 s idle RSS timer.
        if !matches!(
            mouse.kind,
            MouseEventKind::ScrollUp
                | MouseEventKind::ScrollDown
                | MouseEventKind::Down(MouseButton::Left)
        ) {
            return (None, false);
        }
        self.last_input = now;
        self.sampled_idle = false;
        let (col, row) = (mouse.column, mouse.row);
        if let Some(picker) = self.picker.as_mut() {
            match mouse.kind {
                MouseEventKind::ScrollUp => {
                    let n = picker.cards.len().max(1);
                    picker.highlighted = (picker.highlighted + n - 1) % n;
                    return (None, true);
                }
                MouseEventKind::ScrollDown => {
                    let n = picker.cards.len().max(1);
                    picker.highlighted = (picker.highlighted + 1) % n;
                    return (None, true);
                }
                MouseEventKind::Down(MouseButton::Left) => {
                    if let Some((_, action)) = picker
                        .pill_rects
                        .iter()
                        .find(|(rect, _)| contains(*rect, col, row))
                        .copied()
                    {
                        match picker.activate_pill(action) {
                            Some(Picked::Copy) => self.spawn_modal_action(true),
                            Some(Picked::Export) => self.spawn_modal_action(false),
                            _ => {}
                        }
                        return (None, true);
                    }
                    if let Some((_, idx)) = picker
                        .card_rects
                        .iter()
                        .find(|(rect, _)| contains(*rect, col, row))
                        .copied()
                    {
                        if let Some(card) = picker.cards.get(idx)
                            && card.enabled
                        {
                            let to = card.agent;
                            let picker = self.picker.take().expect("picker is open");
                            let (options, preview_anchor) =
                                picker.handoff_options(self.ctx.config.relay.stage_bundle);
                            let outcome = match picker.mode {
                                picker::Mode::Relay { reference, .. } => Outcome::Relay {
                                    reference,
                                    to,
                                    options,
                                    preview_anchor,
                                },
                                picker::Mode::New { cwd } => Outcome::New { agent: to, cwd },
                            };
                            return (Some(outcome), false);
                        }
                        picker.highlighted = idx;
                        return (None, true);
                    }
                    if picker
                        .modal_rect
                        .is_some_and(|rect| !contains(rect, col, row))
                    {
                        self.picker = None;
                        return (None, true);
                    }
                    return (None, false);
                }
                _ => return (None, false),
            }
        }

        match mouse.kind {
            MouseEventKind::ScrollUp => {
                if self
                    .layout_rects
                    .preview
                    .is_some_and(|rect| contains(rect, col, row))
                {
                    return (None, self.preview.scroll_lines(3));
                }
                self.select(self.selected.saturating_sub(1));
                (None, true)
            }
            MouseEventKind::ScrollDown => {
                if self
                    .layout_rects
                    .preview
                    .is_some_and(|rect| contains(rect, col, row))
                {
                    return (None, self.preview.scroll_lines(-3));
                }
                self.select(self.selected + 1);
                (None, true)
            }
            MouseEventKind::Down(MouseButton::Left) => {
                if self
                    .layout_rects
                    .lang_pill
                    .is_some_and(|rect| contains(rect, col, row))
                {
                    self.cycle_language();
                    return (None, true);
                }
                if self
                    .layout_rects
                    .scope_pill
                    .is_some_and(|rect| contains(rect, col, row))
                {
                    self.capture_selection();
                    self.scope = self.scope.toggled(&self.current_dir);
                    self.filter_rows();
                    return (None, true);
                }
                if let Some((_, id)) = self
                    .layout_rects
                    .agent_tabs
                    .iter()
                    .find(|(rect, _)| contains(*rect, col, row))
                    .copied()
                {
                    self.capture_selection();
                    self.agent_filter = if id.is_some() && self.agent_filter == id {
                        None
                    } else {
                        id
                    };
                    self.filter_rows();
                    return (None, true);
                }
                if self
                    .layout_rects
                    .preview
                    .is_some_and(|rect| contains(rect, col, row))
                {
                    self.focus = Focus::Preview;
                    self.preview.on_focus();
                    return (None, true);
                }
                if contains(self.layout_rects.list_rows, col, row) {
                    self.focus = Focus::List;
                    if let Some((_, idx)) = self
                        .layout_rects
                        .row_hits
                        .iter()
                        .find(|(y, _)| *y == row)
                        .copied()
                    {
                        self.select(idx);
                    }
                    return (None, true);
                }
                if self
                    .layout_rects
                    .search_box
                    .is_some_and(|rect| contains(rect, col, row))
                    || self
                        .layout_rects
                        .list_panel
                        .is_some_and(|rect| contains(rect, col, row))
                {
                    if self.focus != Focus::List {
                        self.focus = Focus::List;
                        return (None, true);
                    }
                    return (None, false);
                }
                (None, false)
            }
            _ => (None, false),
        }
    }

    fn run_bound_action(&mut self, action: Action, now: Instant) -> (Option<Outcome>, bool) {
        match action {
            Action::Resume => (
                self.selection()
                    .map(|session| Outcome::Resume(session.reference())),
                false,
            ),
            Action::FolderToggle => {
                self.capture_selection();
                self.scope = self.scope.toggled(&self.current_dir);
                self.filter_rows();
                (None, true)
            }
            Action::ClearFilter => {
                // Clearing an empty filter changes nothing, so the selection stays.
                if !self.filter.is_empty() {
                    self.filter.clear();
                    self.refilter();
                }
                (None, true)
            }
            Action::PreviewToggle => {
                self.preview.toggle();
                if !self.preview.shown() {
                    self.focus = Focus::List;
                }
                (None, true)
            }
            Action::Relay => (None, self.open_picker(true, now)),
            Action::NewSession => (None, self.open_picker(false, now)),
        }
    }

    pub fn key(&mut self, key: KeyEvent, now: Instant) -> (Option<Outcome>, bool) {
        self.last_input = now;
        self.sampled_idle = false;
        let code = key.code;
        let mods = key.modifiers;
        if let Some(picker) = self.picker.as_mut() {
            let spec = key_spec(key);
            if code == KeyCode::Char('l')
                && mods == KeyModifiers::CONTROL
                && spec
                    .as_ref()
                    .and_then(|s| self.ctx.config.keys.action_for(s))
                    != Some(Action::Resume)
            {
                self.cycle_language();
                return (None, true);
            }
            return match picker.key(key, &self.ctx.config.keys, spec.as_ref()) {
                Picked::Stay(redraw) => (None, redraw),
                Picked::Copy => {
                    self.spawn_modal_action(true);
                    (None, true)
                }
                Picked::Export => {
                    self.spawn_modal_action(false);
                    (None, true)
                }
                Picked::Back => {
                    self.picker = None;
                    self.pending_modal_action = None;
                    (None, true)
                }
                Picked::Quit => (Some(Outcome::Quit), false),
                Picked::Choose(to) => {
                    let picker = self.picker.take().expect("picker is open");
                    let (options, preview_anchor) =
                        picker.handoff_options(self.ctx.config.relay.stage_bundle);
                    let outcome = match picker.mode {
                        picker::Mode::Relay { reference, .. } => Outcome::Relay {
                            reference,
                            to,
                            options,
                            preview_anchor,
                        },
                        picker::Mode::New { cwd } => Outcome::New { agent: to, cwd },
                    };
                    (Some(outcome), false)
                }
            };
        }
        if code == KeyCode::Char('c') && mods == KeyModifiers::CONTROL {
            return (Some(Outcome::Quit), false);
        }

        let preview_page = self.preview.page_step();

        if self.focus == Focus::Preview {
            if code == KeyCode::Esc && mods.is_empty() {
                self.focus = Focus::List;
                return (None, true);
            }
            // User-configured [keys] always take precedence over secondary shortcuts.
            if let Some(action) =
                key_spec(key).and_then(|spec| self.ctx.config.keys.action_for(&spec))
            {
                return self.run_bound_action(action, now);
            }
            match (code, mods) {
                (KeyCode::Char('l'), KeyModifiers::CONTROL) => {
                    self.cycle_language();
                    return (None, true);
                }
                (KeyCode::Char('a'), KeyModifiers::CONTROL) => {
                    self.cycle_agent_filter();
                    return (None, true);
                }
                (KeyCode::Char('r'), KeyModifiers::CONTROL)
                | (KeyCode::Right | KeyCode::Left, KeyModifiers::ALT)
                | (KeyCode::Left | KeyCode::Char('q' | '/'), KeyModifiers::NONE) => {
                    self.focus = Focus::List;
                    return (None, true);
                }
                (KeyCode::Char('/' | '_' | '\x1f'), KeyModifiers::CONTROL) => {
                    self.preview.toggle();
                    if !self.preview.shown() {
                        self.focus = Focus::List;
                    }
                    return (None, true);
                }
                (KeyCode::Up | KeyCode::Char('k'), KeyModifiers::NONE)
                | (KeyCode::Char('p'), KeyModifiers::CONTROL) => {
                    return (None, self.preview.scroll_lines(1));
                }
                (KeyCode::Down | KeyCode::Char('j'), KeyModifiers::NONE)
                | (KeyCode::Char('n'), KeyModifiers::CONTROL) => {
                    return (None, self.preview.scroll_lines(-1));
                }
                (KeyCode::Up, KeyModifiers::ALT) => {
                    return (None, self.preview.scroll_lines(3));
                }
                (KeyCode::Down, KeyModifiers::ALT) => {
                    return (None, self.preview.scroll_lines(-3));
                }
                (KeyCode::PageUp, KeyModifiers::NONE | KeyModifiers::ALT)
                | (KeyCode::Char('b'), KeyModifiers::CONTROL) => {
                    return (None, self.preview.scroll_lines(preview_page));
                }
                (KeyCode::PageDown, KeyModifiers::NONE | KeyModifiers::ALT)
                | (KeyCode::Char(' '), KeyModifiers::NONE)
                | (KeyCode::Char('f'), KeyModifiers::CONTROL) => {
                    return (None, self.preview.scroll_lines(-preview_page));
                }
                (KeyCode::Home | KeyCode::Char('g'), KeyModifiers::NONE)
                | (KeyCode::Home, KeyModifiers::ALT) => {
                    return (None, self.preview.scroll_to_top());
                }
                (KeyCode::End, KeyModifiers::NONE | KeyModifiers::ALT)
                | (KeyCode::Char('G'), KeyModifiers::SHIFT | KeyModifiers::NONE) => {
                    return (None, self.preview.scroll_to_bottom());
                }
                _ => return (None, false),
            }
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
        // User-configured [keys] always take precedence over secondary shortcuts.
        if let Some(action) = key_spec(key).and_then(|spec| self.ctx.config.keys.action_for(&spec))
        {
            return self.run_bound_action(action, now);
        }
        if code == KeyCode::Char('l') && mods == KeyModifiers::CONTROL {
            self.cycle_language();
            return (None, true);
        }
        if (code == KeyCode::Char('r') && mods == KeyModifiers::CONTROL)
            || (code == KeyCode::Right && mods == KeyModifiers::ALT)
        {
            if self.preview.shown() {
                self.focus = Focus::Preview;
                self.preview.on_focus();
                return (None, true);
            }
            return (None, false);
        }
        if mods == KeyModifiers::ALT {
            match code {
                KeyCode::Up => return (None, self.preview.scroll_lines(3)),
                KeyCode::Down => return (None, self.preview.scroll_lines(-3)),
                KeyCode::PageUp => return (None, self.preview.scroll_lines(preview_page)),
                KeyCode::PageDown => return (None, self.preview.scroll_lines(-preview_page)),
                KeyCode::Home => return (None, self.preview.scroll_to_top()),
                KeyCode::End => return (None, self.preview.scroll_to_bottom()),
                _ => {}
            }
        }
        if mods == KeyModifiers::CONTROL {
            match code {
                KeyCode::Char('a') => {
                    self.cycle_agent_filter();
                    return (None, true);
                }
                KeyCode::Char('n') | KeyCode::Char('j') => {
                    self.select(self.selected + 1);
                    return (None, true);
                }
                KeyCode::Char('p') | KeyCode::Char('k') => {
                    self.select(self.selected.saturating_sub(1));
                    return (None, true);
                }
                KeyCode::Char('w') => {
                    if self.delete_prev_word() {
                        self.refilter();
                    }
                    return (None, true);
                }
                KeyCode::Char('/') | KeyCode::Char('_') | KeyCode::Char('\x1f') => {
                    self.preview.toggle();
                    return (None, true);
                }
                _ => {}
            }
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

    pub fn preview_loading_window(&self) -> bool {
        self.preview.loading_window()
    }

    pub fn preview_ready(&self) -> bool {
        self.preview.ready()
    }

    #[cfg(test)]
    pub(super) fn probe_filter_rows(&mut self) {
        self.filter_rows();
    }

    #[cfg(test)]
    pub(super) fn probe_preview_scroll_offset(&self) -> usize {
        self.preview.scroll_offset()
    }

    #[cfg(test)]
    pub(super) fn probe_preview_window_loaded(&self) -> bool {
        self.preview.window_loaded()
    }

    #[cfg(test)]
    pub(super) fn probe_set_all_available(&mut self) {
        self.availability = Some(AgentId::ALL.iter().map(|&id| (id, true, true)).collect());
    }

    /// Counts sessions matching the current folder scope across all agents and per agent.
    pub(super) fn agent_counts(&self) -> (usize, Vec<(AgentId, usize)>) {
        let mut counts: Vec<(AgentId, usize)> = if self.ctx.agents.is_empty() {
            AgentId::ALL.into_iter().map(|id| (id, 0)).collect()
        } else {
            self.ctx.agents.iter().map(|agent| (agent.id, 0)).collect()
        };
        let mut total = 0;
        for session in &self.sessions {
            if !in_scope(session, &self.scope) {
                continue;
            }
            total += 1;
            if let Some((_, count)) = counts.iter_mut().find(|(id, _)| *id == session.agent) {
                *count += 1;
            }
        }
        (total, counts)
    }

    pub(super) fn preview_areas(
        &self,
        area: ratatui::layout::Rect,
    ) -> (ratatui::layout::Rect, Option<ratatui::layout::Rect>) {
        self.preview.areas(area)
    }

    fn cycle_agent_filter(&mut self) {
        let mut choices: Vec<Option<AgentId>> = vec![None];
        if self.ctx.agents.is_empty() {
            choices.extend(AgentId::ALL.into_iter().map(Some));
        } else {
            choices.extend(self.ctx.agents.iter().map(|agent| Some(agent.id)));
        }
        let next = choices
            .iter()
            .position(|choice| *choice == self.agent_filter)
            .map_or(0, |idx| (idx + 1) % choices.len());
        self.capture_selection();
        self.agent_filter = choices[next];
        self.filter_rows();
    }

    fn delete_prev_word(&mut self) -> bool {
        let before = self.filter.len();
        while self.filter.ends_with(char::is_whitespace) {
            self.filter.pop();
        }
        while let Some(ch) = self.filter.chars().next_back() {
            if ch.is_whitespace() {
                break;
            }
            self.filter.pop();
        }
        self.filter.len() != before
    }

    fn filter_rows(&mut self) {
        self.query = Query::parse(&self.filter);
        self.rows = search(&self.sessions, &self.query, &self.scope)
            .into_iter()
            .filter(|matched| {
                self.agent_filter
                    .is_none_or(|id| matched.session.agent == id)
            })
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
        shift: code != "backtab" && key.modifiers.contains(KeyModifiers::SHIFT),
        code: if code == "tab" && key.modifiers.contains(KeyModifiers::SHIFT) {
            "backtab".into()
        } else {
            code
        },
        ctrl: key.modifiers.contains(KeyModifiers::CONTROL),
        alt: key.modifiers.contains(KeyModifiers::ALT),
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
        assert!(buffer(&terminal).contains("Assistant"));
        assert!(buffer(&terminal).contains("reply end"));
        app.key(
            KeyEvent::new(KeyCode::Home, KeyModifiers::ALT),
            Instant::now(),
        );
        app.draw(&mut terminal).unwrap();
        assert!(buffer(&terminal).contains("distinct preview text"));
        assert!(!buffer(&terminal).contains("reply end"));
        app.key(
            KeyEvent::new(KeyCode::End, KeyModifiers::ALT),
            Instant::now(),
        );
        app.draw(&mut terminal).unwrap();
        assert!(buffer(&terminal).contains("reply end"));
        let toggle = KeyEvent::new(KeyCode::Char('t'), KeyModifiers::CONTROL);
        app.key(toggle, Instant::now());
        app.draw(&mut terminal).unwrap();
        assert!(!buffer(&terminal).contains("reply end"));
        app.key(toggle, Instant::now());
        app.draw(&mut terminal).unwrap();
        assert!(buffer(&terminal).contains("reply end"));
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
                to: AgentId::Codex,
                options: HandoffOptions::default(),
                preview_anchor: None,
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

    #[test]
    fn agent_filter_cycle_and_fzf_shortcuts_work() {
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
        let mut c = Session::new(AgentId::Claude, "c1", "c.jsonl").unwrap();
        c.last_at = Some(3);
        let mut x = Session::new(AgentId::Codex, "x1", "x.jsonl").unwrap();
        x.last_at = Some(2);
        let mut a = Session::new(AgentId::Agy, "a1", "a.jsonl").unwrap();
        a.last_at = Some(1);
        app.sessions = vec![c, x, a];
        app.filter_rows();
        assert_eq!(app.rows.len(), 3);

        let ctrl_a = KeyEvent::new(KeyCode::Char('a'), KeyModifiers::CONTROL);
        app.key(ctrl_a, start);
        assert_eq!(app.agent_filter, Some(AgentId::Claude));
        assert_eq!(app.rows.len(), 1);
        app.key(ctrl_a, start);
        assert_eq!(app.agent_filter, Some(AgentId::Codex));
        assert_eq!(app.rows.len(), 1);
        app.key(ctrl_a, start);
        assert_eq!(app.agent_filter, Some(AgentId::Agy));
        assert_eq!(app.rows.len(), 1);
        app.key(ctrl_a, start);
        assert_eq!(app.agent_filter, None);
        assert_eq!(app.rows.len(), 3);

        let ctrl_n = KeyEvent::new(KeyCode::Char('n'), KeyModifiers::CONTROL);
        let ctrl_p = KeyEvent::new(KeyCode::Char('p'), KeyModifiers::CONTROL);
        app.key(ctrl_n, start);
        assert_eq!(app.selected, 1);
        app.key(ctrl_p, start);
        assert_eq!(app.selected, 0);

        app.filter = "alpha beta".into();
        let ctrl_w = KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL);
        app.key(ctrl_w, start);
        assert_eq!(app.filter, "alpha ");
        app.key(ctrl_w, start);
        assert_eq!(app.filter, "");
    }

    #[test]
    fn wide_layout_renders_search_tabs_preview_and_modal_overlay() {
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
            lang: I18n::new("ko"),
        };
        let mut app = App::new(&ctx, Instant::now());
        app.theme = Theme::for_background(Some(sessiontower_core::state::Background::Rgb([
            36, 39, 58,
        ])));
        let path = dir.path().join("wide.jsonl");
        let user = serde_json::json!({"type":"user","message":{"content":"로그인 오류 고치기"}});
        let reply = serde_json::json!({
            "type":"assistant","message":{"content":[{"type":"text","text":"확인했습니다\n```rust\nfn fix() {}\n```"}]}
        });
        std::fs::write(&path, format!("{user}\n{reply}\n")).unwrap();
        let mut s = Session::new(AgentId::Claude, "wide-id", path).unwrap();
        s.set_title("로그인 리다이렉트 수정").unwrap();
        s.cwd = Some(dir.path().join("projects").join("myapp"));
        s.user_turns = 3;
        s.last_at = Some(now_ms());
        app.sessions = vec![s];
        app.availability = Some(AgentId::ALL.iter().map(|&id| (id, true, true)).collect());
        app.filter_rows();

        let mut terminal = Terminal::new(TestBackend::new(120, 36)).unwrap();
        app.draw(&mut terminal).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while app.preview_waiting() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
            app.tick(&mut terminal).unwrap();
        }
        let text = |t: &Terminal<TestBackend>| -> String {
            let mut out = String::new();
            let mut skip_wide = false;
            for cell in t.backend().buffer().content() {
                if skip_wide {
                    skip_wide = false;
                    continue;
                }
                let sym = cell.symbol();
                out.push_str(sym);
                if sessiontower_core::text::width(sym) == 2 {
                    skip_wide = true;
                }
            }
            out
        };
        let screen = text(&terminal);
        assert!(screen.contains("검색"), "missing search box");
        assert!(screen.contains("세션 목록 (1)"), "missing list title");
        assert!(screen.contains("미리보기"), "missing preview title");
        assert!(screen.contains("전체 1"), "missing All tab count");
        assert!(screen.contains("myapp"), "missing basename folder");
        assert!(screen.contains("fn fix()"), "missing code block line");

        app.key(
            KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE),
            Instant::now() + Duration::from_secs(1),
        );
        app.draw(&mut terminal).unwrap();
        let modal = text(&terminal);
        assert!(modal.contains("넘기기"), "missing modal title");
        assert!(modal.contains("이 AI로 넘기기"), "missing relay card tag");
        assert!(
            modal.contains("검색"),
            "modal should keep background screen visible"
        );
    }

    #[test]
    fn preview_focus_full_chat_scroll_markdown_mouse_and_lang_toggle() {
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
            lang: I18n::new("ko"),
        };
        let mut app = App::new(&ctx, Instant::now());
        let path = dir.path().join("full.jsonl");
        let mut lines = Vec::new();
        for i in 0..12 {
            let u = serde_json::json!({"type":"user","message":{"content": format!("질문_{i}")}});
            let a = serde_json::json!({"type":"assistant","message":{"content":[{"type":"text","text": format!("응답_{i} **중요** `code_{i}`\n```rust\nlet x = {i};\n```")}]}});
            lines.push(u.to_string());
            lines.push(a.to_string());
        }
        std::fs::write(&path, format!("{}\n", lines.join("\n"))).unwrap();
        let mut s = Session::new(AgentId::Claude, "full-id", path).unwrap();
        s.set_title("긴 대화 테스트").unwrap();
        s.last_at = Some(now_ms());
        app.sessions = vec![s];
        app.filter_rows();

        let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
        app.draw(&mut terminal).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while app.preview_waiting() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
            app.tick(&mut terminal).unwrap();
        }
        let text = |t: &Terminal<TestBackend>| -> String {
            let mut out = String::new();
            let mut skip_wide = false;
            for cell in t.backend().buffer().content() {
                if skip_wide {
                    skip_wide = false;
                    continue;
                }
                let sym = cell.symbol();
                out.push_str(sym);
                if sessiontower_core::text::width(sym) == 2 {
                    skip_wide = true;
                }
            }
            out
        };
        // Bottom-first: latest message (11) is visible immediately with Markdown stripped.
        let initial = text(&terminal);
        assert!(
            initial.contains("응답_11"),
            "latest turn should appear first"
        );
        assert!(
            !initial.contains("**중요**"),
            "markdown bold markers should be stripped"
        );
        assert!(
            !initial.contains("`code_11`"),
            "markdown inline code ticks should be stripped"
        );
        assert!(
            !initial.contains("질문_0"),
            "earliest turn should be scrolled above"
        );

        // Enter Preview Focus with Ctrl+R -> triggers Stage 2 full transcript load.
        app.key(
            KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL),
            Instant::now(),
        );
        assert_eq!(app.focus, Focus::Preview);
        let deadline = Instant::now() + Duration::from_secs(2);
        while app.preview.loading_window() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
            app.tick(&mut terminal).unwrap();
        }
        assert!(app.preview.window_loaded());

        // Home jumps all the way to turn 0 (beyond the 8-turn brief).
        app.key(
            KeyEvent::new(KeyCode::Home, KeyModifiers::NONE),
            Instant::now(),
        );
        app.draw(&mut terminal).unwrap();
        let top = text(&terminal);
        assert!(
            top.contains("질문_0"),
            "should scroll back to very first turn"
        );

        // End jumps back to latest message.
        app.key(
            KeyEvent::new(KeyCode::End, KeyModifiers::NONE),
            Instant::now(),
        );
        app.draw(&mut terminal).unwrap();
        let bottom = text(&terminal);
        assert!(
            bottom.contains("응답_11"),
            "End should return to latest message"
        );

        // Mouse wheel over preview scrolls upward without changing list focus.
        let pr = app.layout_rects.preview.expect("preview rect");
        app.mouse(
            MouseEvent {
                kind: MouseEventKind::ScrollUp,
                column: pr.x + 2,
                row: pr.y + 2,
                modifiers: KeyModifiers::NONE,
            },
            Instant::now(),
        );
        assert!(app.preview.scroll_offset() > 0);

        // Esc in Preview Focus returns to List instead of quitting.
        let (out, _) = app.key(
            KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
            Instant::now(),
        );
        assert_eq!(out, None);
        assert_eq!(app.focus, Focus::List);

        // Clicking language pill and Ctrl+L both cycle across all shipped languages.
        let lr = app.layout_rects.lang_pill.expect("lang pill rect");
        app.mouse(
            MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: lr.x,
                row: lr.y,
                modifiers: KeyModifiers::NONE,
            },
            Instant::now(),
        );
        assert_eq!(app.lang.lang(), "ja");
        for expected in ["zh", "es", "en"] {
            app.key(
                KeyEvent::new(KeyCode::Char('l'), KeyModifiers::CONTROL),
                Instant::now(),
            );
            assert_eq!(app.lang.lang(), expected);
        }
        app.draw(&mut terminal).unwrap();
        assert!(text(&terminal).contains("Search"));
        app.key(
            KeyEvent::new(KeyCode::Char('l'), KeyModifiers::CONTROL),
            Instant::now(),
        );
        assert_eq!(app.lang.lang(), "ko");
    }

    #[test]
    fn hover_wheel_over_preview_scrolls_chat_without_clicking_even_from_short_brief() {
        use ratatui::backend::TestBackend;
        let home = tempfile::tempdir().unwrap();
        let env = Env::new(home.path(), Os::current());
        let ctx = Context {
            paths: paths(&env),
            env,
            config: Config::default(),
            agents: Vec::new(),
            lang: I18n::new("ko"),
        };
        let path_main = home.path().join("short-tail.jsonl");
        let path_other = home.path().join("other.jsonl");
        let mut lines = Vec::new();
        // 12 older multi-line turns so full chat overflows the preview viewport.
        for i in 0..12 {
            let role_line = if i % 2 == 0 {
                serde_json::json!({
                    "type": "user",
                    "message": { "content": format!("older_{i}_line1\nolder_{i}_line2\nolder_{i}_line3\nolder_{i}_line4") }
                })
            } else {
                serde_json::json!({
                    "type": "assistant",
                    "message": { "content": [{ "type": "text", "text": format!("older_{i}_line1\nolder_{i}_line2\nolder_{i}_line3\nolder_{i}_line4") }] }
                })
            };
            lines.push(role_line.to_string());
        }
        // Last 8 turns fit completely on one screen (`max_scroll == 0` for the initial brief).
        for i in 0..8 {
            let role_line = if i % 2 == 0 {
                serde_json::json!({ "type": "user", "message": { "content": format!("short_{i}") } })
            } else {
                serde_json::json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": format!("short_{i}") }] } })
            };
            lines.push(role_line.to_string());
        }
        std::fs::write(&path_main, format!("{}\n", lines.join("\n"))).unwrap();
        std::fs::write(
            &path_other,
            format!(
                "{}\n",
                serde_json::json!({ "type": "user", "message": { "content": "other" } })
            ),
        )
        .unwrap();

        let mut s_main = Session::new(AgentId::Claude, "short-tail", path_main).unwrap();
        s_main.set_title("short tail session").unwrap();
        s_main.last_at = Some(now_ms());
        let mut s_other = Session::new(AgentId::Codex, "other", path_other).unwrap();
        s_other.set_title("other session").unwrap();
        s_other.last_at = Some(now_ms().saturating_sub(60_000));

        let mut app = App::new(&ctx, Instant::now());
        app.sessions = vec![s_main, s_other];
        app.filter_rows();

        let mut terminal = Terminal::new(TestBackend::new(110, 28)).unwrap();
        app.draw(&mut terminal).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while app.preview_waiting() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
            app.tick(&mut terminal).unwrap();
        }
        assert!(app.preview_ready());
        assert_eq!(app.focus, Focus::List);
        assert_eq!(app.selected, 0);

        // Hover over the right preview pane and roll wheel up without clicking or pressing Ctrl+R.
        let pr = app.layout_rects.preview.expect("preview rect");
        let (_, redraw) = app.mouse(
            MouseEvent {
                kind: MouseEventKind::ScrollUp,
                column: pr.x + 4,
                row: pr.y + 4,
                modifiers: KeyModifiers::NONE,
            },
            Instant::now(),
        );
        assert!(redraw);
        // Simulate interact's synchronous redraw while full_job is still loading.
        app.draw(&mut terminal).unwrap();

        let deadline = Instant::now() + Duration::from_secs(2);
        while app.preview.loading_window() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
            app.tick(&mut terminal).unwrap();
        }
        assert!(app.preview.window_loaded());
        assert_eq!(app.focus, Focus::List);
        assert_eq!(
            app.preview.scroll_offset(),
            3,
            "intermediate draw during full load must not wipe queued hover wheel-up scroll"
        );

        // Scrolling over the left session list moves the selected row instead of the chat.
        app.mouse(
            MouseEvent {
                kind: MouseEventKind::ScrollDown,
                column: 4,
                row: 6,
                modifiers: KeyModifiers::NONE,
            },
            Instant::now(),
        );
        assert_eq!(app.selected, 1);
    }

    #[test]
    fn contract_rebindings_idle_mouse_motion_korean_columns_and_empty_preview_hold() {
        use ratatui::backend::TestBackend;
        let home = tempfile::tempdir().unwrap();
        let env = Env::new(home.path(), Os::current());
        let config = Config::parse("[keys]\nrelay = \"ctrl-r\"\nclear_filter = \"ctrl-l\"\n");
        let agents = config.configured_agents(&env);
        let ctx = Context {
            paths: paths(&env),
            env,
            config,
            agents,
            lang: I18n::new("ko"),
        };
        let path = home.path().join("clipped.jsonl");
        let mut lines = Vec::new();
        for i in 0..10 {
            lines.push(
                serde_json::json!({"type":"user","message":{"content": format!("질문 {i}")}})
                    .to_string(),
            );
            lines.push(
                serde_json::json!({"type":"assistant","message":{"content":[{"type":"text","text": format!("응답 {i}")}]}})
                    .to_string(),
            );
        }
        std::fs::write(&path, format!("{}\n", lines.join("\n"))).unwrap();
        let mut s = Session::new(AgentId::Claude, "clipped-id", path).unwrap();
        s.set_title("한국어 칼럼 확인").unwrap();
        s.cwd = Some(home.path().join("proj"));
        s.user_turns = 12;
        s.last_at = Some(now_ms() - 23 * 3_600_000);

        let mut app = App::new(&ctx, Instant::now());
        app.sessions = vec![s];
        app.availability = Some(AgentId::ALL.iter().map(|&id| (id, true, true)).collect());
        app.filter_rows();

        let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
        app.draw(&mut terminal).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while app.preview_waiting() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
            app.tick(&mut terminal).unwrap();
        }
        let text = |t: &Terminal<TestBackend>| -> String {
            let mut out = String::new();
            let mut skip_wide = false;
            for cell in t.backend().buffer().content() {
                if skip_wide {
                    skip_wide = false;
                    continue;
                }
                let sym = cell.symbol();
                out.push_str(sym);
                if sessiontower_core::text::width(sym) == 2 {
                    skip_wide = true;
                }
            }
            out
        };

        // Korean age column (9 cells), localized badge, and clipped notice before full load.
        let screen = text(&terminal);
        assert!(
            screen.contains("23시간 전"),
            "23시간 전 truncated:\n{screen}"
        );
        assert!(screen.contains("한글"), "missing Korean badge:\n{screen}");
        assert!(
            !screen.contains(" KO "),
            "English badge leaked into Korean UI"
        );
        assert!(
            screen.contains("위 내용 생략"),
            "clipped banner missing when user_turns > shown turns:\n{screen}"
        );

        // Passive mouse motion must not reset last_input (idle RSS sampling).
        let earlier = Instant::now() - Duration::from_secs(10);
        app.last_input = earlier;
        app.sampled_idle = true;
        app.mouse(
            MouseEvent {
                kind: MouseEventKind::Moved,
                column: 10,
                row: 10,
                modifiers: KeyModifiers::NONE,
            },
            Instant::now(),
        );
        assert_eq!(app.last_input, earlier);
        assert!(app.sampled_idle);

        // Clicking preview enters Preview focus; clicking search box returns to List focus.
        let pr = app.layout_rects.preview.expect("preview rect");
        let sr = app.layout_rects.search_box.expect("search box rect");
        app.mouse(
            MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: pr.x + 2,
                row: pr.y + 2,
                modifiers: KeyModifiers::NONE,
            },
            Instant::now(),
        );
        assert_eq!(app.focus, Focus::Preview);

        // Rebound clear_filter (Ctrl+L) works even inside Preview focus and does not cycle lang.
        app.filter = "한국어".into();
        app.key(
            KeyEvent::new(KeyCode::Char('l'), KeyModifiers::CONTROL),
            Instant::now(),
        );
        assert_eq!(app.filter, "");
        assert_eq!(app.lang.lang(), "ko");

        // Rebound relay (Ctrl+R) opens picker even inside Preview focus.
        app.key(
            KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL),
            Instant::now(),
        );
        assert!(app.picker.is_some());
        app.key(
            KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
            Instant::now(),
        );
        assert!(app.picker.is_none());

        app.mouse(
            MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: sr.x + 2,
                row: sr.y + 1,
                modifiers: KeyModifiers::NONE,
            },
            Instant::now(),
        );
        assert_eq!(app.focus, Focus::List);

        // Clicking Claude tab selects it; clicking it again toggles back to All.
        let claude_tab = app
            .layout_rects
            .agent_tabs
            .iter()
            .find(|(_, id)| *id == Some(AgentId::Claude))
            .map(|(r, _)| *r)
            .expect("claude tab rect");
        app.mouse(
            MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: claude_tab.x,
                row: claude_tab.y,
                modifiers: KeyModifiers::NONE,
            },
            Instant::now(),
        );
        assert_eq!(app.agent_filter, Some(AgentId::Claude));
        app.mouse(
            MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: claude_tab.x,
                row: claude_tab.y,
                modifiers: KeyModifiers::NONE,
            },
            Instant::now(),
        );
        assert_eq!(app.agent_filter, None);

        // Rebound Ctrl+R and Ctrl+L also win in List focus.
        app.filter = "keep".into();
        app.key(
            KeyEvent::new(KeyCode::Char('l'), KeyModifiers::CONTROL),
            Instant::now(),
        );
        assert_eq!(app.filter, "");
        assert_eq!(app.lang.lang(), "ko");
        app.key(
            KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL),
            Instant::now(),
        );
        assert!(app.picker.is_some());
        app.key(
            KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
            Instant::now(),
        );

        // Filtering to 0 matches still renders the bordered Preview panel.
        app.filter = "zzzz_no_match".into();
        app.filter_rows();
        app.draw(&mut terminal).unwrap();
        let empty = text(&terminal);
        assert!(
            empty.contains("미리보기"),
            "empty preview title missing:\n{empty}"
        );
        assert!(
            empty.contains("맞는 세션이 없습니다"),
            "empty preview message missing:\n{empty}"
        );
    }

    #[test]
    fn wheel_scroll_stays_smooth_when_older_turns_expand_and_scrollbar_never_bloats() {
        use ratatui::backend::TestBackend;
        let home = tempfile::tempdir().unwrap();
        let env = Env::new(home.path(), Os::current());
        let ctx = Context {
            paths: paths(&env),
            env,
            config: Config::default(),
            agents: Vec::new(),
            lang: I18n::new("ko"),
        };

        // Case 1: older Stage 1 turns (12..18) exceed TURN_LIMIT (1,200 chars), while latest turn
        // (19) is short. Hover wheel up once must keep scroll_offset == 3 with no upward jump.
        let path_older_long = home.path().join("older-long.jsonl");
        let mut lines = Vec::new();
        for i in 0..19 {
            let body = if i >= 12 {
                format!("TURN_{i}_START\n{}", "long line content\n".repeat(250))
            } else {
                format!("older turn {i}")
            };
            let entry = if i % 2 == 0 {
                serde_json::json!({"type":"user","message":{"content": body}})
            } else {
                serde_json::json!({"type":"assistant","message":{"content":[{"type":"text","text": body}]}})
            };
            lines.push(entry.to_string());
        }
        let short_last = serde_json::json!({
            "type":"assistant",
            "message":{"content":[{"type":"text","text": "final line A\nfinal line B\nfinal line C\nfinal line D\nfinal line E"}]}
        });
        lines.push(short_last.to_string());
        std::fs::write(&path_older_long, format!("{}\n", lines.join("\n"))).unwrap();

        let mut s1 = Session::new(AgentId::Claude, "older-long", path_older_long).unwrap();
        s1.set_title("older long turns").unwrap();
        s1.user_turns = 10;
        s1.last_at = Some(now_ms());
        let mut app = App::new(&ctx, Instant::now());
        app.sessions = vec![s1];
        app.filter_rows();

        let mut terminal = Terminal::new(TestBackend::new(120, 32)).unwrap();
        app.draw(&mut terminal).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while app.preview_waiting() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
            app.tick(&mut terminal).unwrap();
        }
        assert!(app.preview_ready());
        let pr = app.layout_rects.preview.expect("preview rect");
        app.mouse(
            MouseEvent {
                kind: MouseEventKind::ScrollUp,
                column: pr.x + 4,
                row: pr.y + 4,
                modifiers: KeyModifiers::NONE,
            },
            Instant::now(),
        );
        app.draw(&mut terminal).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while app.preview.loading_window() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
            app.tick(&mut terminal).unwrap();
        }
        assert!(app.preview.window_loaded());
        app.draw(&mut terminal).unwrap();
        assert_eq!(
            app.preview.scroll_offset(),
            3,
            "expanding older clipped turns above the viewport must not jump scroll offset"
        );

        // Case 2: latest turn itself exceeds TURN_LIMIT (1,200 chars). Hover wheel up once must
        // move the bottom visible line up by 3 lines, staying inside the latest turn.
        let path_last_long = home.path().join("last-long.jsonl");
        let mut lines2 = Vec::new();
        for i in 0..19 {
            let entry = if i % 2 == 0 {
                serde_json::json!({"type":"user","message":{"content": format!("u{i}")}})
            } else {
                serde_json::json!({"type":"assistant","message":{"content":[{"type":"text","text": format!("a{i}")}]}})
            };
            lines2.push(entry.to_string());
        }
        let numbered: String = (0..180)
            .map(|n| format!("L{n:03} padding text for wrapping check"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(numbered.chars().count() > 4_000);
        lines2.push(
            serde_json::json!({"type":"assistant","message":{"content":[{"type":"text","text": numbered}]}})
                .to_string(),
        );
        std::fs::write(&path_last_long, format!("{}\n", lines2.join("\n"))).unwrap();

        let mut s2 = Session::new(AgentId::Claude, "last-long", path_last_long).unwrap();
        s2.set_title("last long turn").unwrap();
        s2.user_turns = 10;
        s2.last_at = Some(now_ms());
        let mut app2 = App::new(&ctx, Instant::now());
        app2.sessions = vec![s2];
        app2.filter_rows();
        app2.draw(&mut terminal).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while app2.preview_waiting() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
            app2.tick(&mut terminal).unwrap();
        }
        assert!(app2.preview_ready());
        let pr2 = app2.layout_rects.preview.expect("preview rect");
        let bottom_row_text = |t: &Terminal<TestBackend>, r: Rect| -> String {
            let y = r.bottom().saturating_sub(2);
            (r.x..r.right())
                .map(|x| t.backend().buffer()[(x, y)].symbol().to_string())
                .collect::<String>()
        };
        let stage1_bottom = bottom_row_text(&terminal, pr2);
        let stage1_num: usize = stage1_bottom
            .split_whitespace()
            .find_map(|tok| tok.strip_prefix('L')?.parse().ok())
            .expect("expected Lnnn on Stage 1 bottom visible line");

        app2.mouse(
            MouseEvent {
                kind: MouseEventKind::ScrollUp,
                column: pr2.x + 4,
                row: pr2.y + 4,
                modifiers: KeyModifiers::NONE,
            },
            Instant::now(),
        );
        app2.draw(&mut terminal).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while app2.preview.loading_window() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
            app2.tick(&mut terminal).unwrap();
        }
        assert!(app2.preview.window_loaded());
        app2.draw(&mut terminal).unwrap();
        let stage2_bottom = bottom_row_text(&terminal, pr2);
        let stage2_num: usize = stage2_bottom
            .split_whitespace()
            .find_map(|tok| tok.strip_prefix('L')?.parse().ok())
            .expect("expected Lnnn on Stage 2 bottom visible line");
        assert_eq!(
            stage1_num.saturating_sub(stage2_num),
            3,
            "bottom line should move up by 3 lines (stage1={stage1_bottom:?}, stage2={stage2_bottom:?})"
        );

        // Case 3: focusing preview keeps rounded border and capped `▐` scrollbar thumb.
        app2.key(
            KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL),
            Instant::now(),
        );
        app2.draw(&mut terminal).unwrap();
        let buf = terminal.backend().buffer();
        let right_x = pr2.right().saturating_sub(1);
        let thumb_cells = (pr2.y..pr2.bottom())
            .filter(|&y| buf[(right_x, y)].symbol() == "▐")
            .count();
        assert!(
            (1..=12).contains(&thumb_cells),
            "expected capped thumb in 1..=12, got {thumb_cells}"
        );
        let thick_cells = (pr2.y..pr2.bottom())
            .filter(|&y| buf[(right_x, y)].symbol() == "┃")
            .count();
        assert_eq!(thick_cells, 0, "focused preview border must not turn thick");
    }

    #[test]
    fn cold_cache_first_frame_shows_loading_until_refresh_finishes() {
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
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();

        let screen_text = |t: &Terminal<TestBackend>| -> String {
            let buf = t.backend().buffer();
            let area = *buf.area();
            (area.y..area.bottom())
                .map(|y| {
                    (area.x..area.right())
                        .map(|x| buf[(x, y)].symbol())
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join("\n")
        };

        // 1) Cold cache open(): background worker starts before the first draw(), so the first
        // frame immediately shows the refreshing badge and loading copy (never empty-state copy).
        let mut app = App::new(&ctx, Instant::now());
        assert!(app.sessions.is_empty());
        app.open(&mut terminal).unwrap();
        let first_frame = screen_text(&terminal);
        assert!(
            first_frame.contains(&ctx.lang.t("tui-refreshing")),
            "missing refreshing badge on cold first frame:\n{first_frame}"
        );
        assert!(
            first_frame.contains(&ctx.lang.t("tui-loading-sessions")),
            "missing loading copy on cold first frame:\n{first_frame}"
        );
        assert!(
            !first_frame.contains(&ctx.lang.t("tui-no-sessions")),
            "cold first frame must not show no-sessions:\n{first_frame}"
        );
        assert!(
            !first_frame.contains(&ctx.lang.t("search-no-match")),
            "cold first frame must not show search-no-match:\n{first_frame}"
        );

        // 2) After background refresh completes with 0 sessions on disk, switch to empty-state copy.
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.refreshing() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
            if matches!(app.tick(&mut terminal).unwrap(), Some(Outcome::NoAgents)) {
                app.pending = None;
                break;
            }
        }
        assert!(!app.refreshing());
        app.draw(&mut terminal).unwrap();
        let after_refresh = screen_text(&terminal);
        assert!(
            after_refresh.contains(&ctx.lang.t("tui-no-sessions")),
            "expected no-sessions after empty refresh:\n{after_refresh}"
        );
        assert!(
            after_refresh.contains(&ctx.lang.t("search-no-match")),
            "expected search-no-match in preview after empty refresh:\n{after_refresh}"
        );
        assert!(
            !after_refresh.contains(&ctx.lang.t("tui-loading-sessions")),
            "loading copy must clear after refresh:\n{after_refresh}"
        );

        // 3) When sessions exist and a search query matches nothing, keep empty-state copy.
        let path = dir.path().join("one.jsonl");
        std::fs::write(&path, "").unwrap();
        let mut s = Session::new(AgentId::Claude, "only-one", path).unwrap();
        s.set_title("alpha session").unwrap();
        app.sessions = vec![s];
        for ch in "zzzz".chars() {
            app.key(
                KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE),
                Instant::now(),
            );
        }
        app.draw(&mut terminal).unwrap();
        let filtered = screen_text(&terminal);
        assert!(filtered.contains(&ctx.lang.t("tui-no-sessions")));
        assert!(filtered.contains(&ctx.lang.t("search-no-match")));
        assert!(!filtered.contains(&ctx.lang.t("tui-loading-sessions")));
    }
}
