use super::{markdown, theme::Theme};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Margin, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
};
use sessiontower_core::{
    adapters::stat,
    brief::{BriefCache, BriefKey, DEFAULT_TURNS, TURN_LIMIT, Tail, read_tail},
    config::{Action, KeyMap, PreviewPos},
    handoff::{HandoffSlice, sha256_hex},
    i18n::I18n,
    model::{AgentId, AgentSpec, Rgb, Role, Session, Turn, UNTITLED},
    state::LaunchStats,
    text::{local_time, terminal_line, truncate, width},
    window::{Window, WindowLimits, read_window},
};
use std::{
    collections::VecDeque,
    io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{self, Receiver, TryRecvError},
    },
    time::{Duration, Instant},
};

const DEBOUNCE: Duration = Duration::from_millis(30);
const RECENT_COUNT: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
struct ContentKey {
    agent: AgentId,
    path: PathBuf,
    stamp: (u64, i128),
}

impl ContentKey {
    fn from_session(session: &Session) -> Option<Self> {
        Some(Self {
            agent: session.agent,
            path: session.transcript.clone(),
            stamp: stat(&session.transcript)?,
        })
    }

    fn current(&self) -> bool {
        stat(&self.path) == Some(self.stamp)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PreviewAnchor {
    pub agent: AgentId,
    pub path: PathBuf,
    pub stamp: (u64, i128),
    pub anchor_turn_at: Option<i64>,
    pub anchor_turn_role: Role,
    pub anchor_prefix_hash: String,
    pub conv_turns_from_end: usize,
}

fn prefix_hash_64(text: &str) -> String {
    let prefix: String = text.chars().take(64).collect();
    sha256_hex(prefix.as_bytes())
}

impl PreviewAnchor {
    /// Resolves this preview top-turn anchor against the full turn list loaded at relay time.
    /// Returns `Err(())` when the transcript changed and the anchor has 0 or >= 2 matches.
    pub fn resolve(&self, full_turns: &[Turn]) -> Result<HandoffSlice, ()> {
        let conv: Vec<&Turn> = full_turns.iter().filter(|t| t.role != Role::Tool).collect();
        let m = conv.len();
        if m == 0 {
            return Err(());
        }
        if stat(&self.path) == Some(self.stamp) {
            let start = m
                .saturating_sub(self.conv_turns_from_end)
                .saturating_add(1)
                .clamp(1, m);
            return Ok(HandoffSlice::FromTurn(start));
        }
        let matches: Vec<usize> = conv
            .iter()
            .enumerate()
            .filter_map(|(idx, t)| {
                (t.at == self.anchor_turn_at
                    && t.role == self.anchor_turn_role
                    && prefix_hash_64(&t.text) == self.anchor_prefix_hash)
                    .then_some(idx + 1)
            })
            .collect();
        if matches.len() == 1 {
            Ok(HandoffSlice::FromTurn(matches[0]))
        } else {
            Err(())
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LineKind {
    Banner,
    Spacer,
    Tool(usize),
    Heading(usize),
    Body(usize),
}

enum Body {
    Waiting(Instant),
    Ready(Vec<Turn>),
    Failed,
}

struct RenderedCache {
    width: u16,
    query: Vec<String>,
    lang: String,
    background: Option<Rgb>,
    turn_count: usize,
    truncated_older: bool,
    window_loaded: bool,
    lines: Vec<Line<'static>>,
    line_kind: Vec<LineKind>,
}

#[derive(Clone, Copy, Debug)]
struct LineAnchor {
    turns_from_end: usize,
    /// Anchor from turn start when targeting the latest turn (so Stage 1 `L038` stays at `L035`),
    /// or from turn end for older turns (so expanding an older clipped turn never jumps 150 lines).
    line_in_turn: usize,
    lines_from_turn_end: usize,
    /// Preserves the exact row when the bottom visible line lands on a spacer below a turn.
    spacer_below: usize,
    extra_up: usize,
}

fn stage1_is_complete(turns: &[Turn], truncated_older: bool) -> bool {
    !truncated_older
        && turns
            .iter()
            .all(|t| t.role == Role::Tool || t.text.chars().count() < TURN_LIMIT)
}

fn capture_bottom_anchor(
    cache: &RenderedCache,
    old_turns_len: usize,
    scroll_from_bottom: usize,
    last_max_scroll: usize,
) -> Option<LineAnchor> {
    if scroll_from_bottom == 0
        || scroll_from_bottom >= usize::MAX / 4
        || cache.lines.is_empty()
        || old_turns_len == 0
    {
        return None;
    }
    let old_shown = scroll_from_bottom.min(last_max_scroll);
    let extra_up = scroll_from_bottom.saturating_sub(last_max_scroll);
    let bottom_idx = cache
        .lines
        .len()
        .saturating_sub(old_shown)
        .saturating_sub(1);
    let (anchor_idx, turn_idx) = match cache.line_kind[bottom_idx] {
        LineKind::Heading(t) | LineKind::Body(t) | LineKind::Tool(t) => (bottom_idx, t),
        LineKind::Banner | LineKind::Spacer => cache.line_kind[..bottom_idx]
            .iter()
            .enumerate()
            .rev()
            .find_map(|(idx, kind)| match *kind {
                LineKind::Heading(t) | LineKind::Body(t) | LineKind::Tool(t) => Some((idx, t)),
                LineKind::Banner | LineKind::Spacer => None,
            })
            .unwrap_or((bottom_idx, 0)),
    };
    let first_line = cache
        .line_kind
        .iter()
        .position(|kind| {
            matches!(
                *kind,
                LineKind::Heading(t) | LineKind::Body(t) | LineKind::Tool(t) if t == turn_idx
            )
        })
        .unwrap_or(anchor_idx);
    let last_line = cache
        .line_kind
        .iter()
        .rposition(|kind| {
            matches!(
                *kind,
                LineKind::Heading(t) | LineKind::Body(t) | LineKind::Tool(t) if t == turn_idx
            )
        })
        .unwrap_or(anchor_idx);
    Some(LineAnchor {
        turns_from_end: old_turns_len.saturating_sub(turn_idx).max(1),
        line_in_turn: anchor_idx.saturating_sub(first_line),
        lines_from_turn_end: last_line.saturating_sub(anchor_idx),
        spacer_below: bottom_idx.saturating_sub(anchor_idx),
        extra_up,
    })
}

struct View {
    agent: AgentId,
    id: String,
    title: String,
    cwd: Option<PathBuf>,
    first_at: Option<i64>,
    last_at: Option<i64>,
    user_turns: u32,
    diverged: bool,
    key: Option<BriefKey>,
    content_key: Option<ContentKey>,
    body: Body,
    truncated_older: bool,
    window_loaded: bool,
    loading_window: bool,
    want_window: bool,
    /// Lines scrolled upward from the very bottom (0 = anchored to the latest message).
    scroll_from_bottom: usize,
    last_max_scroll: usize,
    last_viewport_height: usize,
    /// Bottom-line anchor recorded when Stage 2 replaces a scrolled Stage 1 view.
    pending_tail_anchor: Option<LineAnchor>,
    rendered: Option<RenderedCache>,
}

enum Timing {
    Cached(Instant),
    First(Instant, u64),
}

type Job = Receiver<(ContentKey, BriefKey, io::Result<Tail>)>;
type WindowJob = Receiver<(ContentKey, io::Result<Window>)>;

pub(super) struct Preview {
    position: PreviewPos,
    shown: bool,
    cache: Arc<BriefCache>,
    recent: VecDeque<(BriefKey, Vec<Turn>, bool)>,
    current: Option<View>,
    job: Option<(ContentKey, Job)>,
    window_job: Option<(ContentKey, WindowJob)>,
    timing: Option<Timing>,
}

impl Preview {
    pub fn new(position: PreviewPos, cache: &Path) -> Self {
        Self {
            position,
            shown: position != PreviewPos::Hidden,
            cache: Arc::new(BriefCache::new(cache)),
            recent: VecDeque::new(),
            current: None,
            job: None,
            window_job: None,
            timing: None,
        }
    }

    pub fn shown(&self) -> bool {
        self.shown
    }

    /// Snapshots the top visible conversational turn in Preview as a `PreviewAnchor`.
    /// Maps `Role::Tool` rows to their owning conversational turn and clamps the
    /// `scroll_to_top()` sentinel (`usize::MAX / 2`).
    pub fn top_turns_from_end(&self) -> Option<PreviewAnchor> {
        if !self.shown {
            return None;
        }
        let view = self.current.as_ref()?;
        let ck = view.content_key.as_ref()?;
        let Body::Ready(turns) = &view.body else {
            return None;
        };
        let cache = view.rendered.as_ref()?;
        if cache.lines.is_empty() || turns.is_empty() {
            return None;
        }
        let conv_indices: Vec<usize> = turns
            .iter()
            .enumerate()
            .filter_map(|(idx, t)| (t.role != Role::Tool).then_some(idx))
            .collect();
        if conv_indices.is_empty() {
            return None;
        }
        let total = cache.lines.len();
        let vh = view.last_viewport_height.max(1);
        let max_scroll = total.saturating_sub(vh);
        let shown_scroll = if view.scroll_from_bottom >= usize::MAX / 4 {
            max_scroll
        } else {
            view.scroll_from_bottom.min(max_scroll)
        };
        let top_row = total.saturating_sub(vh).saturating_sub(shown_scroll);
        let find_turn = |iter: &mut dyn Iterator<Item = &LineKind>| -> Option<usize> {
            for k in iter {
                match *k {
                    LineKind::Heading(t) | LineKind::Body(t) | LineKind::Tool(t) => {
                        return Some(t);
                    }
                    LineKind::Banner | LineKind::Spacer => {}
                }
            }
            None
        };
        let raw_idx = find_turn(&mut cache.line_kind[top_row..].iter())
            .or_else(|| find_turn(&mut cache.line_kind[..top_row].iter().rev()))?;
        let owning_raw = if turns.get(raw_idx)?.role == Role::Tool {
            conv_indices
                .iter()
                .rev()
                .copied()
                .find(|&ci| ci < raw_idx)
                .or_else(|| conv_indices.first().copied())?
        } else {
            raw_idx
        };
        let pos = conv_indices.iter().position(|&ci| ci == owning_raw)?;
        let conv_turns_from_end = conv_indices.len().saturating_sub(pos).max(1);
        let turn = &turns[owning_raw];
        Some(PreviewAnchor {
            agent: ck.agent,
            path: ck.path.clone(),
            stamp: ck.stamp,
            anchor_turn_at: turn.at,
            anchor_turn_role: turn.role,
            anchor_prefix_hash: prefix_hash_64(&turn.text),
            conv_turns_from_end,
        })
    }

    pub fn toggle(&mut self) {
        self.shown = !self.shown;
        if !self.shown {
            self.clear();
        }
    }

    fn clear(&mut self) {
        self.current = None;
        self.job = None;
        self.window_job = None;
        self.timing = None;
    }

    pub fn areas(&self, area: Rect) -> (Rect, Option<Rect>) {
        if !self.shown || area.width < 20 || area.height < 8 {
            return (area, None);
        }
        let layout = if self.position != PreviewPos::Bottom && area.width >= 100 {
            Layout::horizontal([Constraint::Percentage(52), Constraint::Percentage(48)])
        } else {
            Layout::vertical([Constraint::Percentage(52), Constraint::Percentage(48)])
        };
        let [list, pane] = layout.areas(area);
        (list, Some(pane))
    }

    pub fn select(&mut self, session: Option<&Session>, _lang: &I18n, now: Instant) {
        let Some(session) = session else {
            self.clear();
            return;
        };
        let content_key = ContentKey::from_session(session);
        let key = self.cache.key(session).ok();
        if let Some(current) = self.current.as_mut()
            && content_key.is_some()
            && current.content_key == content_key
        {
            current.title = session.title.clone();
            current.cwd = session.cwd.clone();
            current.first_at = session.first_at;
            current.last_at = session.last_at;
            current.user_turns = session.user_turns;
            current.diverged = session.diverged;
            current.key = key;
            return;
        }
        self.job = None;
        self.window_job = None;
        self.timing = None;
        let (body, truncated_older, window_loaded) = if let Some(key) = key {
            if let Some((tail, truncated)) = self.cached(key, session.user_turns) {
                let complete = stage1_is_complete(&tail, truncated);
                self.timing = Some(Timing::Cached(now));
                (Body::Ready(tail), truncated, complete)
            } else {
                (Body::Waiting(now), false, false)
            }
        } else {
            (Body::Failed, false, false)
        };
        self.current = Some(View {
            agent: session.agent,
            id: session.id.clone(),
            title: session.title.clone(),
            cwd: session.cwd.clone(),
            first_at: session.first_at,
            last_at: session.last_at,
            user_turns: session.user_turns,
            diverged: session.diverged,
            key,
            content_key,
            body,
            truncated_older,
            window_loaded,
            loading_window: false,
            want_window: false,
            scroll_from_bottom: 0,
            last_max_scroll: 0,
            last_viewport_height: 0,
            pending_tail_anchor: None,
            rendered: None,
        });
    }

    fn cached(&mut self, key: BriefKey, user_turns: u32) -> Option<(Vec<Turn>, bool)> {
        if let Some(index) = self.recent.iter().position(|(entry, _, _)| *entry == key) {
            let entry = self.recent.remove(index).expect("known cache index");
            let result = (entry.1.clone(), entry.2);
            self.recent.push_front(entry);
            return Some(result);
        }
        let tail = self.cache.get(&key)?;
        // Disk brief cache does not store `truncated_older`; only flag older history conservatively
        // when the 8-turn cache is full or clearly missing user turns.
        let truncated = tail.len() >= DEFAULT_TURNS
            || (tail.iter().filter(|t| t.role == Role::User).count() as u32) < user_turns;
        Some((tail, truncated))
    }

    /// Triggers background loading of the bounded Stage 2 preview window.
    pub fn on_focus(&mut self) -> bool {
        self.request_window()
    }

    fn request_window(&mut self) -> bool {
        let Some(view) = self.current.as_mut() else {
            return false;
        };
        if view.window_loaded || view.loading_window || self.window_job.is_some() {
            return false;
        }
        let Some(content_key) = view.content_key.clone() else {
            return false;
        };
        if matches!(view.body, Body::Waiting(_)) {
            view.want_window = true;
            return false;
        }
        if !matches!(view.body, Body::Ready(_)) {
            return false;
        }
        view.want_window = false;
        view.loading_window = true;
        let ck_thread = content_key.clone();
        let (send, receive) = mpsc::channel();
        std::thread::spawn(move || {
            let result = read_window(
                ck_thread.agent,
                &ck_thread.path,
                WindowLimits::default(),
                None,
            )
            .and_then(|window| {
                if !ck_thread.current() {
                    return Err(io::ErrorKind::Interrupted.into());
                }
                Ok(window)
            });
            let _ = send.send((ck_thread, result));
        });
        self.window_job = Some((content_key, receive));
        true
    }

    pub fn poll(&mut self) -> bool {
        let mut redraw = false;
        let mut launch_pending_window = false;
        if let Some((job_ck, job)) = self.job.as_ref() {
            match job.try_recv() {
                Ok((ck, key, result)) => {
                    self.job = None;
                    if let Some(view) = self.current.as_mut()
                        && view.content_key.as_ref() == Some(&ck)
                        && let Body::Waiting(started) = view.body
                    {
                        view.body = match result {
                            Ok(tail) => {
                                let complete =
                                    stage1_is_complete(&tail.turns, tail.truncated_older);
                                view.truncated_older = tail.truncated_older;
                                view.window_loaded = complete;
                                self.recent.push_front((
                                    key,
                                    tail.turns.clone(),
                                    tail.truncated_older,
                                ));
                                self.recent.truncate(RECENT_COUNT);
                                self.timing = Some(Timing::First(started, tail.transcript_bytes));
                                if complete {
                                    view.want_window = false;
                                } else if view.want_window {
                                    launch_pending_window = true;
                                }
                                Body::Ready(tail.turns)
                            }
                            Err(_) => {
                                view.want_window = false;
                                Body::Failed
                            }
                        };
                        view.rendered = None;
                        redraw = true;
                    }
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    let disconnected_ck = job_ck.clone();
                    self.job = None;
                    if let Some(view) = self.current.as_mut()
                        && view.content_key.as_ref() == Some(&disconnected_ck)
                        && matches!(view.body, Body::Waiting(_))
                    {
                        view.body = Body::Failed;
                        view.want_window = false;
                        view.rendered = None;
                        redraw = true;
                    }
                }
            }
        }
        if let Some((job_ck, window_job)) = self.window_job.as_ref() {
            match window_job.try_recv() {
                Ok((ck, result)) => {
                    self.window_job = None;
                    if let Some(view) = self.current.as_mut()
                        && view.content_key.as_ref() == Some(&ck)
                    {
                        view.loading_window = false;
                        if let Ok(window) = result {
                            view.pending_tail_anchor = view.rendered.as_ref().and_then(|cache| {
                                if let Body::Ready(old_turns) = &view.body {
                                    capture_bottom_anchor(
                                        cache,
                                        old_turns.len(),
                                        view.scroll_from_bottom,
                                        view.last_max_scroll,
                                    )
                                } else {
                                    None
                                }
                            });
                            view.body = Body::Ready(window.turns);
                            view.truncated_older = window.truncated_older;
                            view.window_loaded = true;
                            view.rendered = None;
                        }
                        redraw = true;
                    }
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    let disconnected_ck = job_ck.clone();
                    self.window_job = None;
                    if let Some(view) = self.current.as_mut()
                        && view.content_key.as_ref() == Some(&disconnected_ck)
                    {
                        view.loading_window = false;
                        redraw = true;
                    }
                }
            }
        }
        if launch_pending_window {
            redraw |= self.request_window();
        }
        if self.job.is_none()
            && let Some(view) = &self.current
            && let (Some(content_key), Some(key), Body::Waiting(started)) =
                (view.content_key.clone(), view.key, &view.body)
            && started.elapsed() >= DEBOUNCE
        {
            let (send, receive) = mpsc::channel();
            let cache = Arc::clone(&self.cache);
            let title = view.title.clone();
            let ck_thread = content_key.clone();
            std::thread::spawn(move || {
                let result = read_tail(ck_thread.agent, &ck_thread.path, DEFAULT_TURNS, None)
                    .and_then(|tail| {
                        if !ck_thread.current() {
                            return Err(io::ErrorKind::Interrupted.into());
                        }
                        Ok(tail)
                    });
                let cache_tail = result.as_ref().ok().and_then(|tail| {
                    BriefCache::key_for(ck_thread.agent, &ck_thread.path, &title)
                        .ok()
                        .filter(|actual| *actual == key)
                        .map(|_| tail.turns.clone())
                });
                let _ = send.send((ck_thread, key, result));
                if let Some(turns) = cache_tail {
                    let _ = cache.store(&key, &turns);
                }
            });
            self.job = Some((content_key, receive));
        }
        redraw
    }

    pub fn ready(&self) -> bool {
        self.current
            .as_ref()
            .is_some_and(|view| matches!(view.body, Body::Ready(_)))
    }

    pub fn waiting(&self) -> bool {
        self.current
            .as_ref()
            .is_some_and(|view| matches!(view.body, Body::Waiting(_)))
    }

    pub fn loading_window(&self) -> bool {
        self.current
            .as_ref()
            .is_some_and(|view| view.loading_window)
    }

    pub fn busy(&self) -> bool {
        self.waiting() || self.loading_window()
    }

    #[cfg(test)]
    pub fn window_loaded(&self) -> bool {
        self.current.as_ref().is_some_and(|view| view.window_loaded)
    }

    #[cfg(test)]
    pub fn scroll_offset(&self) -> usize {
        self.current
            .as_ref()
            .map_or(0, |view| view.scroll_from_bottom)
    }

    pub fn page_step(&self) -> isize {
        self.current.as_ref().map_or(10usize, |view| {
            view.last_viewport_height.saturating_sub(1).max(1)
        }) as isize
    }

    /// Scrolls chat lines relative to the bottom anchor (`delta_up > 0` moves to older lines).
    pub fn scroll_lines(&mut self, delta_up: isize) -> bool {
        let mut changed = false;
        let requested_up = delta_up > 0;
        if let Some(view) = self.current.as_mut() {
            if matches!(view.body, Body::Waiting(_)) {
                if requested_up {
                    view.want_window = true;
                }
                return false;
            }
            if !matches!(view.body, Body::Ready(_)) {
                return false;
            }
            let before = view.scroll_from_bottom;
            let next = if delta_up >= 0 {
                let target = before.saturating_add(delta_up as usize);
                if view.window_loaded {
                    target.min(view.last_max_scroll)
                } else {
                    target.min(view.last_max_scroll.saturating_add(15))
                }
            } else {
                before.saturating_sub(delta_up.unsigned_abs())
            };
            view.scroll_from_bottom = next;
            changed = next != before;
        }
        if requested_up {
            changed |= self.request_window();
        }
        changed
    }

    pub fn scroll_to_top(&mut self) -> bool {
        let mut changed = false;
        if let Some(view) = self.current.as_mut() {
            if matches!(view.body, Body::Waiting(_)) {
                view.want_window = true;
                return false;
            }
            if matches!(view.body, Body::Ready(_)) {
                view.scroll_from_bottom = usize::MAX / 2;
                changed = true;
            }
        }
        changed |= self.request_window();
        changed
    }

    pub fn scroll_to_bottom(&mut self) -> bool {
        let Some(view) = self.current.as_mut() else {
            return false;
        };
        let changed = view.scroll_from_bottom != 0;
        view.scroll_from_bottom = 0;
        view.pending_tail_anchor = None;
        changed
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        frame: &mut Frame,
        area: Rect,
        lang: &I18n,
        theme: &Theme,
        agents: &[AgentSpec],
        home: &Path,
        query_terms: &[String],
        keys: &KeyMap,
        focused: bool,
        loading: bool,
    ) {
        let Some(view) = self.current.as_mut() else {
            let block = Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(theme.border_style())
                .title(Span::styled(
                    format!(" {} ", lang.t("brief-title")),
                    Style::new().fg(Color::Reset).add_modifier(Modifier::BOLD),
                ));
            let inner = block.inner(area);
            frame.render_widget(block, area);
            if !inner.is_empty() {
                let body = if inner.width >= 20 {
                    inner.inner(Margin {
                        horizontal: 1,
                        vertical: 1.min(inner.height / 2),
                    })
                } else {
                    inner
                };
                let empty_key = if loading {
                    "tui-loading-sessions"
                } else {
                    "search-no-match"
                };
                frame.render_widget(
                    Paragraph::new(Span::styled(
                        truncate(&lang.t(empty_key), usize::from(body.width)),
                        theme.muted_style().add_modifier(Modifier::ITALIC),
                    )),
                    body,
                );
            }
            return;
        };
        let title_key = if focused {
            "tui-preview-focused"
        } else {
            "brief-title"
        };
        let title = format!(" {} ", lang.t(title_key));
        let border_style = if focused {
            theme.accent_style().add_modifier(Modifier::BOLD)
        } else {
            theme.border_style()
        };
        let title_style = if focused {
            theme.accent_style().add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(Color::Reset).add_modifier(Modifier::BOLD)
        };
        let mut block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(border_style)
            .title(Span::styled(title, title_style));

        if matches!(&view.body, Body::Ready(turns) if !turns.is_empty()) {
            let (right_hint, hint_style) = if view.loading_window {
                (
                    format!(" ↻ {} ", lang.t("tui-preview-loading-full")),
                    theme.accent_style(),
                )
            } else if view.scroll_from_bottom == 0 {
                let tag = if focused {
                    format!(
                        " {} | {} / ↑↓ ",
                        lang.t("tui-preview-latest"),
                        lang.t("tui-preview-wheel")
                    )
                } else {
                    format!(
                        " {} | {} / Alt+↑↓ ",
                        lang.t("tui-preview-latest"),
                        lang.t("tui-preview-wheel")
                    )
                };
                (tag, theme.muted_style())
            } else {
                (
                    format!(" ↑{} | End ", view.scroll_from_bottom),
                    theme.accent_style(),
                )
            };
            block = block.title_top(
                Line::from(Span::styled(right_hint, hint_style)).alignment(Alignment::Right),
            );
        }

        let outer_inner = block.inner(area);
        frame.render_widget(block, area);
        if outer_inner.is_empty() {
            return;
        }
        let inner = if outer_inner.width >= 20 {
            outer_inner.inner(Margin {
                horizontal: 1,
                vertical: 0,
            })
        } else {
            outer_inner
        };
        if inner.is_empty() {
            return;
        }

        let agent = agents.iter().find(|a| a.id == view.agent);
        let agent_color = theme.agent(view.agent, agent.and_then(|a| a.color));
        let header_height = if inner.height >= 12 {
            4
        } else if inner.height >= 10 {
            3
        } else {
            2.min(inner.height.saturating_sub(1))
        };
        let [header_area, details] =
            Layout::vertical([Constraint::Length(header_height), Constraint::Min(0)]).areas(inner);

        render_header(
            frame,
            header_area,
            view,
            agent_color,
            lang,
            theme,
            home,
            query_terms,
            keys,
        );

        let status = match &view.body {
            Body::Waiting(_) => "brief-loading",
            Body::Ready(turns) if turns.is_empty() => "brief-empty",
            Body::Ready(turns) => {
                if details.is_empty() {
                    return;
                }
                let cache_valid = view.rendered.as_ref().is_some_and(|c| {
                    c.width == details.width
                        && c.query == query_terms
                        && c.lang == lang.lang()
                        && c.background == theme.background()
                        && c.turn_count == turns.len()
                        && c.truncated_older == view.truncated_older
                        && c.window_loaded == view.window_loaded
                });
                if !cache_valid {
                    let full_ref = format!("{}:{}", view.agent, view.id);
                    let built = build_rendered_lines(
                        turns,
                        details.width,
                        agent_color,
                        view.agent,
                        &full_ref,
                        lang,
                        theme,
                        query_terms,
                        view.truncated_older,
                        view.window_loaded,
                    );
                    if view.window_loaded
                        && let Some(anchor) = view.pending_tail_anchor.take()
                        && !turns.is_empty()
                        && !built.lines.is_empty()
                    {
                        let target_turn = turns.len().saturating_sub(anchor.turns_from_end);
                        let mut range: Option<(usize, usize)> = None;
                        for (idx, kind) in built.line_kind.iter().enumerate() {
                            if matches!(
                                *kind,
                                LineKind::Heading(t) | LineKind::Body(t) | LineKind::Tool(t)
                                    if t == target_turn
                            ) {
                                range = Some(match range {
                                    Some((first, _)) => (first, idx),
                                    None => (idx, idx),
                                });
                            }
                        }
                        if let Some((new_first, new_last)) = range {
                            let base_bottom = if anchor.turns_from_end == 1 {
                                (new_first + anchor.line_in_turn)
                                    .min(new_last)
                                    .min(built.lines.len() - 1)
                            } else {
                                new_last
                                    .saturating_sub(anchor.lines_from_turn_end)
                                    .max(new_first)
                            };
                            let new_bottom = base_bottom
                                .saturating_add(anchor.spacer_below)
                                .min(built.lines.len() - 1);
                            let new_end = (new_bottom + 1).saturating_sub(anchor.extra_up);
                            view.scroll_from_bottom = built.lines.len().saturating_sub(new_end);
                        }
                    }
                    view.rendered = Some(built);
                }
                let cache = view.rendered.as_ref().expect("rendered cache built");
                let total = cache.lines.len();
                let vh = usize::from(details.height);
                view.last_viewport_height = vh;
                let max_scroll = total.saturating_sub(vh);
                view.last_max_scroll = max_scroll;
                if view.window_loaded || !view.loading_window {
                    view.scroll_from_bottom = view.scroll_from_bottom.min(max_scroll);
                }
                let shown_scroll = view.scroll_from_bottom.min(max_scroll);

                // Bottom-first viewport slicing: 0 anchors directly to the latest line.
                let end = total.saturating_sub(shown_scroll);
                let start = end.saturating_sub(vh);

                // Sticky speaker header only when the top visible line is mid-turn body text.
                let sticky_turn = if start > 0 && vh >= 3 {
                    match cache.line_kind[start] {
                        LineKind::Body(turn_idx) => Some(turn_idx),
                        LineKind::Banner
                        | LineKind::Spacer
                        | LineKind::Tool(_)
                        | LineKind::Heading(_) => None,
                    }
                } else {
                    None
                };
                let body_y = if let Some(turn_idx) = sticky_turn {
                    let turn = &turns[turn_idx];
                    let sticky_line = turn_heading_line(
                        turn,
                        agent_color,
                        view.agent,
                        lang,
                        theme,
                        true,
                        details.width,
                    );
                    frame.render_widget(
                        Paragraph::new(sticky_line),
                        Rect::new(details.x, details.y, details.width, 1),
                    );
                    details.y + 1
                } else {
                    details.y
                };

                let slice_start = if sticky_turn.is_some() {
                    start + 1
                } else {
                    start
                };
                let visible_lines = cache.lines[slice_start..end].to_vec();
                let body_h = details.bottom().saturating_sub(body_y);
                frame.render_widget(
                    Paragraph::new(visible_lines),
                    Rect::new(details.x, body_y, details.width, body_h),
                );

                if details.height > 0 {
                    let track =
                        Rect::new(area.right().saturating_sub(1), details.y, 1, details.height);
                    let thumb_style = if focused {
                        theme.accent_style().add_modifier(Modifier::BOLD)
                    } else {
                        theme.muted_style()
                    };
                    if !view.window_loaded && view.truncated_older {
                        let effective_total = total
                            .max((view.user_turns as usize).saturating_mul(8))
                            .max(total.saturating_add(vh));
                        let effective_max = effective_total.saturating_sub(vh);
                        let effective_start = effective_max.saturating_sub(shown_scroll);
                        if effective_max > 0 {
                            super::list::draw_border_scrollbar(
                                frame,
                                track,
                                effective_total,
                                vh,
                                effective_start,
                                thumb_style,
                                theme.border_style(),
                            );
                        }
                    } else if max_scroll > 0 {
                        super::list::draw_border_scrollbar(
                            frame,
                            track,
                            total,
                            vh,
                            start,
                            thumb_style,
                            theme.border_style(),
                        );
                    }
                }
                return;
            }
            Body::Failed => "brief-unavailable",
        };
        frame.render_widget(
            Paragraph::new(Span::styled(
                lang.t(status),
                theme.muted_style().add_modifier(Modifier::ITALIC),
            )),
            details,
        );
    }

    pub fn record_draw(&mut self, stats: &mut LaunchStats) {
        let Some(timing) = self.timing.take() else {
            return;
        };
        match timing {
            Timing::Cached(started) => {
                let elapsed = started.elapsed().as_secs_f64() * 1000.0;
                stats.preview_cached_max_ms =
                    Some(stats.preview_cached_max_ms.unwrap_or(0.0).max(elapsed));
            }
            Timing::First(started, bytes) => {
                let elapsed = started.elapsed().as_secs_f64() * 1000.0;
                if stats
                    .preview_first_max_ms
                    .is_none_or(|previous| elapsed >= previous)
                {
                    stats.preview_first_max_ms = Some(elapsed);
                    stats.preview_first_bytes = Some(bytes);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn build_rendered_lines(
    turns: &[Turn],
    wrap_width: u16,
    agent_color: Option<Rgb>,
    agent_id: AgentId,
    full_ref: &str,
    lang: &I18n,
    theme: &Theme,
    query_terms: &[String],
    truncated_older: bool,
    window_loaded: bool,
) -> RenderedCache {
    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut line_kind: Vec<LineKind> = Vec::new();

    let push = |lines: &mut Vec<Line<'static>>,
                line_kind: &mut Vec<LineKind>,
                line: Line<'static>,
                kind: LineKind| {
        lines.push(line);
        line_kind.push(kind);
    };

    if truncated_older {
        let banner_text = if window_loaded {
            lang.t_args("tui-preview-capped", &[("ref", full_ref.into())])
        } else {
            lang.t("tui-preview-clipped")
        };
        let banner_style = theme.muted_style().add_modifier(Modifier::ITALIC);
        for banner_line in markdown::wrap_line(
            Vec::new(),
            vec![Span::raw("  ".to_string())],
            vec![Span::styled(banner_text, banner_style)],
            wrap_width,
            true,
        ) {
            push(&mut lines, &mut line_kind, banner_line, LineKind::Banner);
        }
    }

    for (turn_idx, turn) in turns.iter().enumerate() {
        if turn.role == Role::Tool {
            let tool_text = terminal_line(turn.text.lines().next().unwrap_or_default());
            let prefix = format!("  ⚙ {} ", lang.t("brief-tool"));
            let budget = usize::from(wrap_width).saturating_sub(width(&prefix));
            let line = Line::from(vec![
                Span::styled(prefix, theme.muted_style()),
                Span::styled(
                    truncate(&tool_text, budget),
                    theme.muted_style().add_modifier(Modifier::ITALIC),
                ),
            ]);
            push(&mut lines, &mut line_kind, line, LineKind::Tool(turn_idx));
            continue;
        }
        if !lines.is_empty() {
            push(&mut lines, &mut line_kind, Line::raw(""), LineKind::Spacer);
        }
        let heading =
            turn_heading_line(turn, agent_color, agent_id, lang, theme, false, wrap_width);
        push(
            &mut lines,
            &mut line_kind,
            heading,
            LineKind::Heading(turn_idx),
        );
        for body_line in markdown::render_turn_lines(turn, theme, query_terms, wrap_width) {
            push(
                &mut lines,
                &mut line_kind,
                body_line,
                LineKind::Body(turn_idx),
            );
        }
    }

    RenderedCache {
        width: wrap_width,
        query: query_terms.to_vec(),
        lang: lang.lang().to_string(),
        background: theme.background(),
        turn_count: turns.len(),
        truncated_older,
        window_loaded,
        lines,
        line_kind,
    }
}

#[allow(clippy::too_many_arguments)]
fn render_header(
    frame: &mut Frame,
    area: Rect,
    view: &View,
    agent_color: Option<Rgb>,
    lang: &I18n,
    theme: &Theme,
    home: &Path,
    query_terms: &[String],
    keys: &KeyMap,
) {
    if area.is_empty() {
        return;
    }
    let w = usize::from(area.width);
    let agent_style = rgb_fg(agent_color).add_modifier(Modifier::BOLD);
    let title = if view.title == UNTITLED {
        lang.t("untitled")
    } else {
        terminal_line(&view.title).into_owned()
    };
    let hit_style = theme.accent_style().add_modifier(Modifier::BOLD);
    let short_id: String = view.id.chars().take(8).collect();
    let cwd = view
        .cwd
        .as_deref()
        .map(|p| pretty_cwd(p, home))
        .unwrap_or_else(|| lang.t("brief-unknown"));
    let first = local_time(view.first_at).unwrap_or_else(|| lang.t("brief-unknown"));
    let last = local_time(view.last_at).unwrap_or_else(|| lang.t("brief-unknown"));

    if area.height <= 2 {
        let agent_part = format!("● {}  ", view.agent.display_name());
        let rem = w.saturating_sub(width(&agent_part));
        let mut line1 = vec![Span::styled(agent_part, agent_style)];
        line1.extend(super::list::highlight_terms(
            &truncate(&title, rem),
            query_terms,
            Style::new().add_modifier(Modifier::BOLD),
            hit_style,
        ));
        frame.render_widget(
            Paragraph::new(Line::from(line1)),
            Rect::new(area.x, area.y, area.width, 1),
        );
        if area.height >= 2 {
            let time_part = format!("  {last}");
            let cwd_budget = w.saturating_sub(width(&time_part));
            let cwd_fit = truncate(&cwd, cwd_budget);
            let line2 = Line::from(vec![
                Span::styled(cwd_fit.clone(), rgb_fg(theme.folder())),
                Span::styled(
                    truncate(&time_part, w.saturating_sub(width(&cwd_fit))),
                    theme.muted_style(),
                ),
            ]);
            frame.render_widget(
                Paragraph::new(line2),
                Rect::new(area.x, area.y + 1, area.width, 1),
            );
        }
        return;
    }

    let turns_text = lang.t_args("tui-preview-turns", &[("count", view.user_turns.into())]);
    let left1 = format!("● {}", view.agent.display_name());
    let id_text = format!("  #{short_id}");
    let left_w = width(&left1) + width(&id_text);
    let turns_w = width(&turns_text);
    let mut line1 = vec![
        Span::styled(left1, agent_style),
        Span::styled(id_text, theme.muted_style()),
    ];
    if left_w + 2 + turns_w <= w {
        line1.push(Span::raw(" ".repeat(w - left_w - turns_w)));
        line1.push(Span::styled(turns_text, theme.muted_style()));
    }
    frame.render_widget(
        Paragraph::new(Line::from(line1)),
        Rect::new(area.x, area.y, area.width, 1),
    );

    let line2 = Line::from(super::list::highlight_terms(
        &truncate(&title, w),
        query_terms,
        Style::new().add_modifier(Modifier::BOLD),
        hit_style,
    ));
    frame.render_widget(
        Paragraph::new(line2),
        Rect::new(area.x, area.y + 1, area.width, 1),
    );

    let range = format!("{first} → {last}");
    let sep = if w >= width(&range) + 6 { "  " } else { "" };
    let cwd_budget = if sep.is_empty() {
        w
    } else {
        w.saturating_sub(width(&range) + 2)
    };
    let cwd_fit = truncate(&cwd, cwd_budget);
    let mut line3 = vec![Span::styled(cwd_fit, rgb_fg(theme.folder()))];
    if !sep.is_empty() {
        line3.push(Span::raw(sep));
        line3.push(Span::styled(range, theme.muted_style()));
    }
    frame.render_widget(
        Paragraph::new(Line::from(line3)),
        Rect::new(area.x, area.y + 2, area.width, 1),
    );

    if area.height >= 4 {
        let resume_key = super::list::display_key(keys.get(Action::Resume));
        let relay_key = super::list::display_key(keys.get(Action::Relay));
        let rule = if view.diverged {
            Line::from(Span::styled(
                truncate(
                    &lang.t_args("tui-preview-diverged", &[("relay", relay_key.into())]),
                    w,
                ),
                rgb_fg(theme.warning()).add_modifier(Modifier::BOLD),
            ))
        } else {
            let label = format!(
                " {} ",
                lang.t_args(
                    "tui-preview-actions",
                    &[
                        ("resume", resume_key.into()),
                        ("relay", relay_key.into()),
                        ("agent", view.agent.display_name().into()),
                    ],
                )
            );
            let lw = width(&label);
            if lw + 4 <= w {
                let left_dashes = 2;
                let right_dashes = w.saturating_sub(left_dashes + lw);
                Line::from(vec![
                    Span::styled("─".repeat(left_dashes), theme.border_style()),
                    Span::styled(label, theme.muted_style()),
                    Span::styled("─".repeat(right_dashes), theme.border_style()),
                ])
            } else {
                Line::from(Span::styled("─".repeat(w), theme.border_style()))
            }
        };
        frame.render_widget(
            Paragraph::new(rule),
            Rect::new(area.x, area.y + 3, area.width, 1),
        );
    }
}

fn turn_heading_line(
    turn: &Turn,
    agent_color: Option<Rgb>,
    agent_id: AgentId,
    lang: &I18n,
    theme: &Theme,
    clipped: bool,
    max_width: u16,
) -> Line<'static> {
    let time = local_time(turn.at)
        .map(|t| format!("  {t}"))
        .unwrap_or_default();
    let (bar_style, label, label_style) = match turn.role {
        Role::User => {
            let s = rgb_fg(theme.user()).add_modifier(Modifier::BOLD);
            (s, lang.t("brief-user"), s)
        }
        Role::Assistant => {
            let s = rgb_fg(agent_color).add_modifier(Modifier::BOLD);
            let role_word = lang.t("brief-assistant");
            let text = if max_width >= 56 {
                format!("{} ({role_word})", agent_id.display_name())
            } else {
                role_word
            };
            (s, text, s)
        }
        Role::Tool => (
            theme.muted_style(),
            lang.t("brief-tool"),
            theme.muted_style(),
        ),
    };
    let mut spans = vec![
        Span::styled("▍".to_string(), bar_style),
        Span::styled(label, label_style),
    ];
    if !time.is_empty() {
        spans.push(Span::styled(time, theme.muted_style()));
    }
    if clipped {
        let cur_w: usize = spans.iter().map(|s| width(s.content.as_ref())).sum();
        if cur_w + 3 <= usize::from(max_width) {
            spans.push(Span::styled("  ⋯".to_string(), theme.muted_style()));
        }
    }
    Line::from(spans)
}

fn pretty_cwd(path: &Path, home: &Path) -> String {
    if path == home {
        return "~".to_string();
    }
    if let Ok(rel) = path.strip_prefix(home) {
        return format!(
            "~/{}",
            terminal_line(&rel.to_string_lossy().replace('\\', "/"))
        );
    }
    terminal_line(&path.to_string_lossy()).into_owned()
}

fn rgb_fg(color: Option<Rgb>) -> Style {
    color.map_or_else(Style::new, |Rgb(r, g, b)| {
        Style::new().fg(Color::Rgb(r, g, b))
    })
}
