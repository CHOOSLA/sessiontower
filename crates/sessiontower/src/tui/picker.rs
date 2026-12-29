//! Card picker for relay (Tab) and new session (Ctrl+O) (contracts/keys.md "Picker").

use super::{art::Art, theme::Theme};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph},
};
use sessiontower_core::{
    config::{Action, KeyMap, KeySpec},
    i18n::I18n,
    model::{AgentId, AgentSpec, Rgb},
    text::{terminal_line, truncate, truncate_middle},
};
use std::{
    path::{Path, PathBuf},
    time::Instant,
};

/// The card picker needs this much room; below it the compact picker is shown.
pub(super) const MIN_COLS: u16 = 80;
pub(super) const MIN_ROWS: u16 = 24;
/// Largest art drawn in one card (Constitution IV: ≤ 5 ms a frame).
const ART_MAX_COLS: u16 = 40;
const ART_MAX_ROWS: u16 = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Mode {
    /// Relay the session `reference` (title shown in the header).
    Relay {
        reference: String,
        source: AgentId,
        title: String,
    },
    /// New session in `cwd`.
    New { cwd: PathBuf },
}

pub(super) struct Card {
    pub agent: AgentId,
    pub name: String,
    pub enabled: bool,
    /// "new session" for the source agent, or why the card is disabled.
    pub note: Option<String>,
    /// The configured colour; the palette gives the rest (`theme`).
    color: Option<Rgb>,
    art: Art,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Picked {
    Stay(bool),
    Back,
    Choose(AgentId),
    Quit,
}

pub(super) struct Picker {
    pub mode: Mode,
    pub cards: Vec<Card>,
    pub highlighted: usize,
    /// The background check of installed agents has not answered yet.
    checking: bool,
    opened: Instant,
    /// Slowest art frame drawn so far (data-model `LaunchStats.animation_frame_max_ms`).
    pub frame_max_ms: Option<f64>,
    /// Last rendered modal bounds (for outside-click dismissal).
    pub modal_rect: Option<Rect>,
    /// Last rendered card rectangles mapped to card index (for click selection).
    pub card_rects: Vec<(Rect, usize)>,
}

impl Picker {
    /// `installed` says whether an agent's command for this mode is available; `None` while the
    /// background check is still running (every card waits, disabled).
    pub fn new(
        agents: &[AgentSpec],
        art: &dyn Fn(AgentId) -> Option<PathBuf>,
        mode: Mode,
        installed: Option<&dyn Fn(&AgentSpec) -> bool>,
        lang: &I18n,
        now: Instant,
    ) -> Picker {
        let order: Vec<AgentId> = match &mode {
            Mode::Relay { source, .. } => AgentId::ALL
                .into_iter()
                .filter(|a| a != source)
                .chain([*source])
                .collect(),
            Mode::New { .. } => AgentId::ALL.to_vec(),
        };
        let cards: Vec<Card> = order
            .into_iter()
            .filter_map(|id| agents.iter().find(|a| a.id == id))
            .map(|agent| Card {
                agent: agent.id,
                name: agent.display_name.clone(),
                enabled: false,
                note: None,
                color: agent.color,
                art: Art::new(card_label(agent), art(agent.id).as_deref()),
            })
            .collect();
        let mut picker = Picker {
            mode,
            cards,
            highlighted: 0,
            checking: true,
            opened: now,
            frame_max_ms: None,
            modal_rect: None,
            card_rects: Vec::new(),
        };
        match installed {
            Some(installed) => picker.set_installed(agents, installed, lang),
            None => {
                for card in &mut picker.cards {
                    card.note = Some(lang.t("picker-checking-card"));
                }
            }
        }
        picker
    }

    /// Enables the cards whose agent is installed; the highlight moves to the first enabled card
    /// unless the highlighted one is enabled.
    pub fn set_installed(
        &mut self,
        agents: &[AgentSpec],
        installed: &dyn Fn(&AgentSpec) -> bool,
        lang: &I18n,
    ) {
        self.checking = false;
        let source = match &self.mode {
            Mode::Relay { source, .. } => Some(*source),
            Mode::New { .. } => None,
        };
        for card in &mut self.cards {
            card.enabled = agents
                .iter()
                .find(|a| a.id == card.agent)
                .is_some_and(installed);
            card.note = if !card.enabled {
                Some(lang.t("picker-not-installed"))
            } else if source == Some(card.agent) {
                Some(lang.t("picker-same-agent"))
            } else {
                None
            };
        }
        if !self.cards.get(self.highlighted).is_some_and(|c| c.enabled) {
            self.highlighted = self.cards.iter().position(|c| c.enabled).unwrap_or(0);
        }
    }

    pub fn refresh_language(&mut self, lang: &I18n) {
        if self.checking {
            for card in &mut self.cards {
                card.note = Some(lang.t("picker-checking-card"));
            }
            return;
        }
        let source = match &self.mode {
            Mode::Relay { source, .. } => Some(*source),
            Mode::New { .. } => None,
        };
        for card in &mut self.cards {
            card.note = if !card.enabled {
                Some(lang.t("picker-not-installed"))
            } else if source == Some(card.agent) {
                Some(lang.t("picker-same-agent"))
            } else {
                None
            };
        }
    }

    pub fn key(&mut self, key: KeyEvent, keys: &KeyMap, spec: Option<&KeySpec>) -> Picked {
        let (code, mods) = (key.code, key.modifiers);
        if code == KeyCode::Char('c') && mods == KeyModifiers::CONTROL {
            return Picked::Quit;
        }
        if code == KeyCode::Esc {
            return Picked::Back;
        }
        if let KeyCode::Char(c @ '1'..='9') = code
            && (mods - KeyModifiers::SHIFT).is_empty()
        {
            let i = c as usize - '1' as usize;
            return match self.cards.get(i) {
                Some(card) if card.enabled => Picked::Choose(card.agent),
                _ => Picked::Stay(false),
            };
        }
        let resume = spec.is_some_and(|s| keys.action_for(s) == Some(Action::Resume));
        if code == KeyCode::Enter || resume {
            return match self.cards.get(self.highlighted) {
                Some(card) if card.enabled => Picked::Choose(card.agent),
                _ => Picked::Stay(false),
            };
        }
        let n = self.cards.len().max(1);
        match (code, mods) {
            (KeyCode::Right | KeyCode::Tab | KeyCode::Down, m) if m.is_empty() => {
                self.highlighted = (self.highlighted + 1) % n;
            }
            (KeyCode::Left | KeyCode::Up, m) if m.is_empty() => {
                self.highlighted = (self.highlighted + n - 1) % n;
            }
            (KeyCode::BackTab, m) if (m - KeyModifiers::SHIFT).is_empty() => {
                self.highlighted = (self.highlighted + n - 1) % n;
            }
            (KeyCode::Tab, m) if m == KeyModifiers::SHIFT => {
                self.highlighted = (self.highlighted + n - 1) % n;
            }
            _ => return Picked::Stay(false),
        }
        Picked::Stay(true)
    }

    fn title(&self, lang: &I18n) -> String {
        match &self.mode {
            Mode::Relay { title, .. } => {
                let shown = if title == sessiontower_core::model::UNTITLED {
                    lang.t("untitled")
                } else {
                    terminal_line(title).into_owned()
                };
                lang.t_args("picker-relay-title", &[("title", shown.into())])
            }
            Mode::New { cwd } => lang.t_args("picker-new-title", &[("folder", folder(cwd).into())]),
        }
    }

    /// The footer line shown before a choice (FR-018).
    fn notice(&self, lang: &I18n) -> String {
        if self.checking {
            return lang.t("picker-checking");
        }
        let Some(card) = self.cards.get(self.highlighted) else {
            return lang.t("picker-none");
        };
        if !card.enabled {
            return lang.t_args("picker-disabled", &[("agent", card.name.as_str().into())]);
        }
        match &self.mode {
            Mode::Relay { .. } => lang.t_args(
                "picker-relay-notice",
                &[("target", card.name.as_str().into())],
            ),
            Mode::New { cwd } => lang.t_args(
                "picker-new-notice",
                &[
                    ("agent", card.name.as_str().into()),
                    ("folder", folder(cwd).into()),
                ],
            ),
        }
    }

    pub fn compact(area: Rect) -> bool {
        area.width < MIN_COLS || area.height < MIN_ROWS
    }

    pub fn modal(area: Rect) -> bool {
        area.width >= 92 && area.height >= 27
    }

    pub fn render(
        &mut self,
        frame: &mut Frame,
        area: Rect,
        lang: &I18n,
        theme: &Theme,
        still: bool,
        now: Instant,
    ) {
        self.modal_rect = None;
        self.card_rects.clear();
        if area.is_empty() {
            return;
        }
        if Self::compact(area) {
            self.modal_rect = Some(area);
            frame.render_widget(Clear, area);
            let width = usize::from(area.width);
            let line = |text: &str| Line::raw(truncate(text, width));
            let bottom = area.y + area.height - 1;
            frame.render_widget(
                Paragraph::new(line(&self.title(lang)).bold()),
                Rect::new(area.x, area.y, area.width, 1),
            );
            let help = lang.t_args("picker-help", &[("last", self.cards.len().max(1).into())]);
            if area.height >= 3 {
                frame.render_widget(
                    Paragraph::new(line(&self.notice(lang))),
                    Rect::new(area.x, bottom - 1, area.width, 1),
                );
            }
            if area.height >= 2 {
                frame.render_widget(
                    Paragraph::new(line(&help).dim()),
                    Rect::new(area.x, bottom, area.width, 1),
                );
            }
            self.render_compact(frame, area, theme);
            return;
        }

        let help = lang.t_args("picker-help", &[("last", self.cards.len().max(1).into())]);
        let modal_mode = Self::modal(area);
        let inner = if modal_mode {
            let modal_w = area.width.min(102);
            let modal_h = area.height.min(26);
            let modal_rect = Rect::new(
                area.x + (area.width - modal_w) / 2,
                area.y + (area.height - modal_h) / 2,
                modal_w,
                modal_h,
            );
            self.modal_rect = Some(modal_rect);
            // Clear any background wide glyph straddling the modal's left/right border so
            // its continuation cell cannot corrupt the rounded frame in terminals or ratatui.
            let buf = frame.buffer_mut();
            for y in modal_rect.y..modal_rect.bottom() {
                if modal_rect.x > 0
                    && sessiontower_core::text::width(buf[(modal_rect.x - 1, y)].symbol()) == 2
                {
                    buf[(modal_rect.x - 1, y)].set_symbol(" ");
                }
                let right_edge = modal_rect.right().saturating_sub(1);
                if sessiontower_core::text::width(buf[(right_edge, y)].symbol()) == 2 {
                    buf[(right_edge, y)].set_symbol(" ");
                }
            }
            frame.render_widget(Clear, modal_rect);
            let outer_border = if theme.has_color() {
                theme.accent_style()
            } else {
                Style::new().add_modifier(Modifier::BOLD)
            };
            let title_text = truncate(&self.title(lang), usize::from(modal_w.saturating_sub(4)));
            let help_text = truncate(&help, usize::from(modal_w.saturating_sub(4)));
            let dialog = Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(outer_border)
                .title_top(Line::raw(format!(" {title_text} ")).fg(Color::Reset).bold())
                .title_bottom(
                    Line::from(Span::styled(format!(" {help_text} "), theme.muted_style()))
                        .centered(),
                );
            let inside = dialog.inner(modal_rect);
            frame.render_widget(dialog, modal_rect);
            inside
        } else {
            self.modal_rect = Some(area);
            frame.render_widget(Clear, area);
            let w = usize::from(area.width);
            let bottom = area.y + area.height - 1;
            frame.render_widget(
                Paragraph::new(Line::raw(truncate(&self.title(lang), w)).bold()),
                Rect::new(area.x, area.y, area.width, 1),
            );
            if area.height >= 2 {
                frame.render_widget(
                    Paragraph::new(Line::from(Span::styled(
                        truncate(&help, w),
                        theme.muted_style(),
                    ))),
                    Rect::new(area.x, bottom, area.width, 1),
                );
            }
            area
        };

        if inner.is_empty() {
            return;
        }
        let notice_y = if modal_mode {
            inner.y + inner.height.saturating_sub(1)
        } else {
            inner.y + inner.height.saturating_sub(2)
        };
        if inner.height >= 3 {
            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(
                    truncate(&self.notice(lang), usize::from(inner.width)),
                    theme.muted_style(),
                ))),
                Rect::new(inner.x, notice_y, inner.width, 1),
            );
        }
        let cards_top = if modal_mode { inner.y + 1 } else { inner.y + 2 };
        let cards_bottom =
            notice_y.saturating_sub(usize::from(modal_mode && inner.height >= 12) as u16);
        let cards_h = cards_bottom.saturating_sub(cards_top);
        let cards_area = Rect::new(inner.x, cards_top, inner.width, cards_h);
        self.render_cards(frame, cards_area, lang, theme, still, now);
    }

    fn render_compact(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let rows = area.height.saturating_sub(3);
        for (i, card) in self.cards.iter().enumerate().take(usize::from(rows)) {
            let marker = if i == self.highlighted { "›" } else { " " };
            let mut spans = vec![
                Span::raw(format!("{marker} {} ", i + 1)),
                Span::styled(
                    card.name.clone(),
                    card_style(card, theme).add_modifier(Modifier::BOLD),
                ),
            ];
            if let Some(note) = &card.note {
                spans.push(Span::raw(format!(" · {note}")));
            }
            let mut line = Line::from(spans);
            if !card.enabled {
                line = line.style(muted(theme));
            }
            if i == self.highlighted {
                line = line.add_modifier(Modifier::REVERSED);
            }
            let rect = Rect::new(area.x, area.y + 1 + i as u16, area.width, 1);
            self.card_rects.push((rect, i));
            frame.render_widget(Paragraph::new(line), rect);
        }
    }

    fn render_cards(
        &mut self,
        frame: &mut Frame,
        area: Rect,
        lang: &I18n,
        theme: &Theme,
        still: bool,
        now: Instant,
    ) {
        let n = self.cards.len() as u16;
        if n == 0 || area.is_empty() {
            return;
        }
        let gap = 2;
        let top = area.y;
        let height = area.height;
        let card_w = (area.width.saturating_sub(gap * (n - 1))) / n;
        let default_action = match &self.mode {
            Mode::Relay { .. } => lang.t("picker-card-relay"),
            Mode::New { .. } => lang.t("picker-card-new"),
        };
        let t = now.saturating_duration_since(self.opened).as_secs_f32();
        let started = Instant::now();
        for (i, card) in self.cards.iter_mut().enumerate() {
            let x = area.x + i as u16 * (card_w + gap);
            let rect = Rect::new(x, top, card_w, height);
            self.card_rects.push((rect, i));
            let highlighted = i == self.highlighted;
            let border = if highlighted {
                card_style(card, theme).add_modifier(Modifier::BOLD)
            } else {
                muted(theme)
            };
            let number = format!(" {} ", i + 1);
            let name_style = if highlighted && theme.pill_bg().is_some() {
                let accent = if card.enabled {
                    theme.agent(card.agent, card.color)
                } else {
                    theme.muted()
                };
                theme.style_on_pill(accent).add_modifier(Modifier::BOLD)
            } else {
                card_style(card, theme).add_modifier(Modifier::BOLD)
            };
            let title = Line::from(vec![
                Span::styled(number, theme.keycap_style(highlighted && card.enabled)),
                Span::styled(format!(" {} ", card.name), name_style),
            ]);
            let mut block = Block::bordered()
                .border_type(if highlighted {
                    BorderType::Thick
                } else {
                    BorderType::Rounded
                })
                .border_style(border)
                .title(title);
            let bottom_label = card
                .note
                .as_deref()
                .or_else(|| card.enabled.then_some(default_action.as_str()));
            if let Some(note) = bottom_label {
                let note_style = if card.enabled && highlighted {
                    card_style(card, theme).add_modifier(Modifier::BOLD)
                } else {
                    muted(theme)
                };
                block = block.title_bottom(
                    Line::from(Span::styled(
                        format!(
                            " {} ",
                            truncate(note, usize::from(card_w.saturating_sub(4)))
                        ),
                        note_style,
                    ))
                    .centered(),
                );
            }
            let inner = block.inner(rect);
            frame.render_widget(block, rect);
            let color = if card.enabled {
                theme.agent(card.agent, card.color)
            } else {
                theme.muted()
            };
            // The art keeps one size on large terminals, so a frame stays within its budget.
            let (w, h) = (
                inner.width.saturating_sub(2).min(ART_MAX_COLS),
                inner.height.min(ART_MAX_ROWS),
            );
            let art_area = Rect::new(
                inner.x + (inner.width - w) / 2,
                inner.y + (inner.height - h) / 2,
                w,
                h,
            );
            // Disabled cards stay still: they cannot be chosen.
            card.art.draw(
                frame.buffer_mut(),
                art_area,
                t + i as f32 * 0.35,
                still || !card.enabled,
                color,
                theme,
            );
        }
        if !still {
            let ms = started.elapsed().as_secs_f64() * 1000.0;
            self.frame_max_ms = Some(self.frame_max_ms.map_or(ms, |m| m.max(ms)));
        }
    }
}

fn fg(color: Option<Rgb>) -> Style {
    color.map_or_else(Style::new, |Rgb(r, g, b)| {
        Style::new().fg(Color::Rgb(r, g, b))
    })
}

/// Disabled and secondary marks: the muted colour, or dim without colours (the card's note
/// says why, so colour is never the only cue).
fn muted(theme: &Theme) -> Style {
    match theme.muted() {
        Some(color) => fg(Some(color)),
        None => Style::new().add_modifier(Modifier::DIM),
    }
}

fn card_style(card: &Card, theme: &Theme) -> Style {
    if card.enabled {
        fg(theme.agent(card.agent, card.color))
    } else {
        muted(theme)
    }
}

fn card_label(agent: &AgentSpec) -> &str {
    let default_glyph = match agent.id {
        AgentId::Claude => "C",
        AgentId::Codex => "X",
        AgentId::Agy => "A",
    };
    if agent.glyph != default_glyph {
        return &agent.glyph;
    }
    match agent.id {
        AgentId::Claude => "CLAUDE",
        AgentId::Codex => "CODEX",
        AgentId::Agy => "AGY",
    }
}

fn folder(path: &Path) -> String {
    truncate_middle(&terminal_line(&path.to_string_lossy()), 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};
    use sessiontower_core::config::{Config, Env, Os};

    fn agents() -> Vec<AgentSpec> {
        let env = Env::new("/home/u", Os::Linux);
        Config::default().configured_agents(&env)
    }

    fn relay_picker(installed: &[AgentId]) -> Picker {
        let installed = installed.to_vec();
        Picker::new(
            &agents(),
            &|_| None,
            Mode::Relay {
                reference: "codex:1".into(),
                source: AgentId::Codex,
                title: "Fix login".into(),
            },
            Some(&move |a: &AgentSpec| installed.contains(&a.id)),
            &I18n::new("en"),
            Instant::now(),
        )
    }

    fn press(p: &mut Picker, code: KeyCode) -> Picked {
        p.key(
            KeyEvent::new(code, KeyModifiers::NONE),
            &KeyMap::default(),
            None,
        )
    }

    #[test]
    fn relay_cards_put_the_source_agent_last_and_disable_missing_agents() {
        let mut p = relay_picker(&[AgentId::Codex, AgentId::Agy]);
        let order: Vec<_> = p.cards.iter().map(|c| c.agent).collect();
        assert_eq!(order, [AgentId::Claude, AgentId::Agy, AgentId::Codex]);
        assert!(!p.cards[0].enabled);
        assert_eq!(p.highlighted, 1, "first enabled card");
        assert_eq!(p.cards[2].note.as_deref(), Some("new session"));
        assert_eq!(press(&mut p, KeyCode::Char('1')), Picked::Stay(false));
        assert_eq!(
            press(&mut p, KeyCode::Char('3')),
            Picked::Choose(AgentId::Codex)
        );
        assert_eq!(press(&mut p, KeyCode::Enter), Picked::Choose(AgentId::Agy));
        assert_eq!(press(&mut p, KeyCode::Right), Picked::Stay(true));
        assert_eq!(
            press(&mut p, KeyCode::Enter),
            Picked::Choose(AgentId::Codex)
        );
        assert_eq!(press(&mut p, KeyCode::BackTab), Picked::Stay(true));
        assert_eq!(press(&mut p, KeyCode::Esc), Picked::Back);
    }

    fn screen(p: &mut Picker, w: u16, h: u16, still: bool) -> String {
        let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
        terminal
            .draw(|f| {
                p.render(
                    f,
                    f.area(),
                    &I18n::new("en"),
                    &Theme::NONE,
                    still,
                    Instant::now(),
                )
            })
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        (0..h)
            .map(|y| {
                (0..w)
                    .map(|x| buf[(x, y)].symbol().to_string())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn cards_wait_for_the_agent_check_then_enable() {
        let agents = agents();
        let lang = I18n::new("en");
        let mut p = Picker::new(
            &agents,
            &|_| None,
            Mode::New { cwd: "/w".into() },
            None,
            &lang,
            Instant::now(),
        );
        assert!(p.cards.iter().all(|c| !c.enabled));
        assert_eq!(press(&mut p, KeyCode::Enter), Picked::Stay(false));
        let waiting = screen(&mut p, 100, 30, true);
        assert!(
            waiting.contains("Checking which agents are installed…"),
            "{waiting}"
        );
        assert!(waiting.contains("checking…"));
        p.set_installed(&agents, &|a: &AgentSpec| a.id == AgentId::Agy, &lang);
        assert_eq!(p.highlighted, 2);
        assert_eq!(press(&mut p, KeyCode::Enter), Picked::Choose(AgentId::Agy));
        let ready = screen(&mut p, 100, 30, true);
        assert!(
            ready.contains("Antigravity starts a new session in /w"),
            "{ready}"
        );
    }

    #[test]
    fn art_on_a_large_terminal_keeps_its_size() {
        let mut p = relay_picker(&[AgentId::Claude, AgentId::Codex, AgentId::Agy]);
        let small = screen(&mut p, 140, 40, false);
        let large = screen(&mut p, 320, 90, false);
        let dots = |s: &str| {
            s.chars()
                .filter(|c| ('\u{2801}'..='\u{28ff}').contains(c))
                .count()
        };
        assert!(
            dots(&large) <= dots(&small) * 11 / 10 + 10,
            "{} vs {}",
            dots(&large),
            dots(&small)
        );
    }

    #[test]
    fn cards_show_numbers_notice_and_art_and_shrink_to_a_compact_list() {
        let mut p = relay_picker(&[AgentId::Claude, AgentId::Codex, AgentId::Agy]);
        let full = screen(&mut p, 100, 30, false);
        assert!(full.contains(" 1  Claude Code"), "{full}");
        assert!(full.contains(" 3  Codex"));
        assert!(full.contains(
            "Claude Code will read this conversation (secrets in known formats are masked)"
        ));
        assert!(full.chars().any(|c| ('\u{2801}'..='\u{28ff}').contains(&c)));
        assert!(p.frame_max_ms.is_some());
        let still = screen(&mut p, 100, 30, true);
        assert!(
            !still
                .chars()
                .any(|c| ('\u{2801}'..='\u{28ff}').contains(&c))
        );
        let compact = screen(&mut p, 70, 20, false);
        assert!(compact.contains("› 1 Claude Code"), "{compact}");
        assert!(compact.contains("  3 Codex · new session"));
    }
}
