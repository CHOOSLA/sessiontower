use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    text::Line,
    widgets::{Block, Borders, Paragraph, Wrap},
};
use sessiontower_core::{
    brief::{BriefCache, BriefKey, DEFAULT_TURNS, Tail, header, read_tail, turn_heading},
    config::PreviewPos,
    i18n::I18n,
    model::{AgentId, Session, Turn},
    state::LaunchStats,
    text::terminal_line,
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

enum Body {
    Waiting(Instant),
    Ready(Vec<Turn>),
    Failed,
}

struct View {
    agent: AgentId,
    path: PathBuf,
    title: String,
    key: Option<BriefKey>,
    header: String,
    body: Body,
    older: usize,
}

enum Timing {
    Cached(Instant),
    First(Instant, u64),
}

type Job = Receiver<(BriefKey, io::Result<Tail>)>;

pub(super) struct Preview {
    position: PreviewPos,
    shown: bool,
    cache: Arc<BriefCache>,
    recent: VecDeque<(BriefKey, Vec<Turn>)>,
    current: Option<View>,
    job: Option<Job>,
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
            timing: None,
        }
    }

    pub fn toggle(&mut self) {
        self.shown = !self.shown;
        if !self.shown {
            self.clear();
        }
    }

    fn clear(&mut self) {
        self.current = None;
        self.timing = None;
    }

    pub fn areas(&self, area: Rect) -> (Rect, Option<Rect>) {
        if !self.shown || area.width < 20 || area.height < 9 {
            return (area, None);
        }
        let layout = if self.position != PreviewPos::Bottom && area.width >= 100 {
            Layout::horizontal([Constraint::Percentage(60), Constraint::Percentage(40)])
        } else {
            Layout::vertical([Constraint::Percentage(56), Constraint::Percentage(44)])
        };
        let [list, pane] = layout.areas(area);
        (list, Some(pane))
    }

    pub fn select(&mut self, session: Option<&Session>, lang: &I18n, now: Instant) {
        let Some(session) = session else {
            self.clear();
            return;
        };
        let key = self.cache.key(session).ok();
        let header = header(session, lang, None);
        if let Some(current) = self.current.as_mut()
            && current.agent == session.agent
            && current.path == session.transcript
            && current.key == key
        {
            current.header = header;
            return;
        }
        self.timing = None;
        let body = if let Some(key) = key {
            if let Some(tail) = self.cached(key) {
                self.timing = Some(Timing::Cached(now));
                Body::Ready(tail)
            } else {
                Body::Waiting(now)
            }
        } else {
            Body::Failed
        };
        self.current = Some(View {
            agent: session.agent,
            path: session.transcript.clone(),
            title: session.title.clone(),
            key,
            header,
            body,
            older: 0,
        });
    }

    fn cached(&mut self, key: BriefKey) -> Option<Vec<Turn>> {
        if let Some(index) = self.recent.iter().position(|(entry, _)| *entry == key) {
            let entry = self.recent.remove(index).expect("known cache index");
            let tail = entry.1.clone();
            self.recent.push_front(entry);
            return Some(tail);
        }
        self.cache.get(&key)
    }

    pub fn poll(&mut self) -> bool {
        let mut redraw = false;
        if let Some(job) = &self.job {
            match job.try_recv() {
                Ok((key, result)) => {
                    self.job = None;
                    if let Some(view) = self.current.as_mut()
                        && view.key == Some(key)
                        && let Body::Waiting(started) = view.body
                    {
                        view.body = match result {
                            Ok(tail) => {
                                self.recent.push_front((key, tail.turns.clone()));
                                self.recent.truncate(RECENT_COUNT);
                                self.timing = Some(Timing::First(started, tail.transcript_bytes));
                                Body::Ready(tail.turns)
                            }
                            Err(_) => Body::Failed,
                        };
                        redraw = true;
                    }
                }
                Err(TryRecvError::Empty) => return false,
                Err(TryRecvError::Disconnected) => {
                    self.job = None;
                    if let Some(view) = self.current.as_mut()
                        && matches!(view.body, Body::Waiting(_))
                    {
                        view.body = Body::Failed;
                        redraw = true;
                    }
                }
            }
        }
        if let Some(view) = &self.current
            && let (Some(key), Body::Waiting(started)) = (view.key, &view.body)
            && started.elapsed() >= DEBOUNCE
        {
            let (send, receive) = mpsc::channel();
            let cache = Arc::clone(&self.cache);
            let path = view.path.clone();
            let title = view.title.clone();
            let agent = view.agent;
            std::thread::spawn(move || {
                let result = read_tail(agent, &path, DEFAULT_TURNS, None).and_then(|tail| {
                    if BriefCache::key_for(agent, &path, &title)? != key {
                        return Err(io::ErrorKind::Interrupted.into());
                    }
                    Ok(tail)
                });
                let cache_tail = result.as_ref().ok().map(|tail| tail.turns.clone());
                let _ = send.send((key, result));
                if let Some(turns) = cache_tail {
                    let _ = cache.store(&key, &turns);
                }
            });
            self.job = Some(receive);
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

    pub fn scroll(&mut self, older: bool) -> bool {
        let Some(view) = self.current.as_mut() else {
            return false;
        };
        let Body::Ready(turns) = &view.body else {
            return false;
        };
        let next = if older {
            (view.older + 1).min(turns.len().saturating_sub(1))
        } else {
            view.older.saturating_sub(1)
        };
        let changed = next != view.older;
        view.older = next;
        changed
    }

    pub fn render(&self, frame: &mut Frame, area: Rect, lang: &I18n) {
        let Some(view) = &self.current else {
            return;
        };
        let title = if matches!(&view.body, Body::Ready(turns) if turns.len() > 1) {
            "brief-scroll-title"
        } else {
            "brief-title"
        };
        let block = Block::default().borders(Borders::ALL).title(lang.t(title));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        if inner.is_empty() {
            return;
        }
        let header_height = 3.min(inner.height.saturating_sub(2));
        let [header, details] =
            Layout::vertical([Constraint::Length(header_height), Constraint::Min(0)]).areas(inner);
        frame.render_widget(Paragraph::new(view.header.as_str()), header);
        let status = match &view.body {
            Body::Waiting(_) => "brief-loading",
            Body::Ready(turns) if turns.is_empty() => "brief-empty",
            Body::Ready(turns) => {
                render_turns(
                    frame,
                    details,
                    &turns[..turns.len().saturating_sub(view.older)],
                    lang,
                );
                return;
            }
            Body::Failed => "brief-unavailable",
        };
        frame.render_widget(Paragraph::new(lang.t(status)), details);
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

fn render_turns(frame: &mut Frame, area: Rect, turns: &[Turn], lang: &I18n) {
    let mut remaining = area.height;
    let mut visible = Vec::new();
    for (index, turn) in turns.iter().enumerate().rev() {
        if remaining < 2 {
            break;
        }
        let lines: Vec<_> = turn
            .text
            .lines()
            .map(|line| Line::raw(terminal_line(line)))
            .collect();
        let body = Paragraph::new(lines).wrap(Wrap { trim: false });
        let total = body.line_count(area.width);
        let reserve = if index > 0 && remaining >= 4 { 2 } else { 0 };
        let height = total.min(usize::from(remaining - 1 - reserve)) as u16;
        let scroll = u16::try_from(total.saturating_sub(height.into())).unwrap_or(u16::MAX);
        visible.push((turn, body.scroll((scroll, 0)), height));
        remaining -= height + 1;
    }
    let mut y = area.y;
    for (turn, body, height) in visible.into_iter().rev() {
        frame.render_widget(
            Paragraph::new(turn_heading(turn, lang)),
            Rect::new(area.x, y, area.width, 1),
        );
        y += 1;
        frame.render_widget(body, Rect::new(area.x, y, area.width, height));
        y += height;
    }
}
