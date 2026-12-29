//! Colours (research R17, FR-021, SC-009): two palettes of accents, each colour checked against
//! the background; with the background unknown, or `NO_COLOR` set, no colour at all. Body text
//! always keeps the terminal's own colours.

use ratatui::style::{Color, Modifier, Style};
use sessiontower_core::{
    config::{Env, Theme as ThemeSetting},
    model::{AgentId, Rgb},
    state::{Background, TerminalKey, TerminalTheme, now_ms},
};
use std::path::Path;

/// WCAG AA for normal text.
pub const MIN_CONTRAST: f64 = 4.5;
const WHITE: Rgb = Rgb(255, 255, 255);
const BLACK: Rgb = Rgb(0, 0, 0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Palette {
    Light,
    Dark,
}

struct Colors {
    claude: Rgb,
    codex: Rgb,
    agy: Rgb,
    /// Disabled cards and other secondary marks.
    muted: Rgb,
    folder: Rgb,
    user: Rgb,
    accent: Rgb,
    code: Rgb,
    warning: Rgb,
}

/// Each colour ≥ 4.5:1 against white (light) or black (dark), checked by the unit tests.
const LIGHT: Colors = Colors {
    claude: Rgb(0xb3, 0x5c, 0x00),
    codex: Rgb(0x1a, 0x7f, 0x37),
    agy: Rgb(0x1f, 0x5f, 0xd1),
    muted: Rgb(0x6b, 0x6b, 0x6b),
    folder: Rgb(0x0b, 0x63, 0x68),
    user: Rgb(0x11, 0x68, 0x32),
    accent: Rgb(0x8f, 0x4b, 0x00),
    code: Rgb(0x6c, 0x2d, 0xa8),
    warning: Rgb(0xb4, 0x23, 0x2d),
};
const DARK: Colors = Colors {
    claude: Rgb(0xf0, 0xa3, 0x5e),
    codex: Rgb(0x56, 0xd3, 0x64),
    agy: Rgb(0x79, 0xa8, 0xff),
    muted: Rgb(0xa0, 0xa0, 0xa0),
    folder: Rgb(0x8b, 0xd5, 0xca),
    user: Rgb(0xa6, 0xda, 0x95),
    accent: Rgb(0xee, 0xd4, 0x9f),
    code: Rgb(0xc6, 0xa0, 0xf6),
    warning: Rgb(0xed, 0x87, 0x96),
};

/// What the colours are checked against.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    /// None: no colours (background unknown or `NO_COLOR`).
    palette: Option<(Palette, Rgb)>,
}

impl Theme {
    pub const NONE: Theme = Theme { palette: None };

    /// A theme for a known background: declared or remembered light/dark, or an exact colour.
    pub fn for_background(background: Option<Background>) -> Theme {
        let palette = match background {
            None => None,
            Some(Background::Light) => Some((Palette::Light, WHITE)),
            Some(Background::Dark) => Some((Palette::Dark, BLACK)),
            Some(Background::Rgb([r, g, b])) => {
                let bg = Rgb(r, g, b);
                // The palette whose reference background is closer in contrast terms.
                let palette = if contrast(bg, BLACK) > contrast(bg, WHITE) {
                    Palette::Light
                } else {
                    Palette::Dark
                };
                Some((palette, bg))
            }
        };
        Theme { palette }
    }

    #[cfg(test)]
    pub fn palette(&self) -> Option<Palette> {
        self.palette.map(|(p, _)| p)
    }

    /// The background colours are checked against, if any.
    pub fn background(&self) -> Option<Rgb> {
        self.palette.map(|(_, bg)| bg)
    }

    fn colors(&self) -> Option<(&'static Colors, Rgb)> {
        self.palette.map(|(p, bg)| {
            (
                match p {
                    Palette::Light => &LIGHT,
                    Palette::Dark => &DARK,
                },
                bg,
            )
        })
    }

    /// `color` if it reads against the background; otherwise the terminal's default (None).
    pub fn checked(&self, color: Rgb) -> Option<Rgb> {
        let bg = self.background()?;
        self.checked_on(color, bg)
    }

    /// `color` if it reaches the WCAG AA contrast ratio against `bg`.
    pub fn checked_on(&self, color: Rgb, bg: Rgb) -> Option<Rgb> {
        (contrast(color, bg) >= MIN_CONTRAST).then_some(color)
    }

    /// True when the background supports readable accent colours (false for `NONE` and mid-grey).
    pub fn has_color(&self) -> bool {
        self.muted().is_some()
    }

    /// The agent's accent: its configured colour, else the palette's, checked.
    pub fn agent(&self, id: AgentId, configured: Option<Rgb>) -> Option<Rgb> {
        let (colors, _) = self.colors()?;
        let color = configured.unwrap_or(match id {
            AgentId::Claude => colors.claude,
            AgentId::Codex => colors.codex,
            AgentId::Agy => colors.agy,
        });
        self.checked(color)
    }

    /// The agent's accent verified against an explicit surface colour such as `selected_bg`.
    pub fn agent_on(&self, id: AgentId, configured: Option<Rgb>, bg: Rgb) -> Option<Rgb> {
        let (colors, _) = self.colors()?;
        let color = configured.unwrap_or(match id {
            AgentId::Claude => colors.claude,
            AgentId::Codex => colors.codex,
            AgentId::Agy => colors.agy,
        });
        self.checked_on(color, bg)
    }

    pub fn muted(&self) -> Option<Rgb> {
        self.checked(self.colors()?.0.muted)
    }

    pub fn folder(&self) -> Option<Rgb> {
        self.checked(self.colors()?.0.folder)
    }

    pub fn user(&self) -> Option<Rgb> {
        self.checked(self.colors()?.0.user)
    }

    pub fn accent(&self) -> Option<Rgb> {
        self.checked(self.colors()?.0.accent)
    }

    pub fn code(&self) -> Option<Rgb> {
        self.checked(self.colors()?.0.code)
    }

    pub fn warning(&self) -> Option<Rgb> {
        self.checked(self.colors()?.0.warning)
    }

    /// Elevated row background for the active session, derived from the detected terminal background.
    pub fn selected_bg(&self) -> Option<Rgb> {
        if !self.has_color() {
            return None;
        }
        let (palette, Rgb(r, g, b)) = self.palette?;
        Some(match palette {
            Palette::Dark => {
                // Lift dark surfaces noticeably toward a cool slate tint.
                let lift = |c: u8, bonus: u8| {
                    let pct = ((255 - u16::from(c)) * 10 / 100) as u8;
                    c.saturating_add(pct.max(20).saturating_add(bonus))
                };
                if r < 12 && g < 12 && b < 12 {
                    Rgb(lift(r, 6), lift(g, 9), lift(b, 18))
                } else {
                    Rgb(lift(r, 0), lift(g, 0), lift(b, 0))
                }
            }
            Palette::Light => {
                let shade = |c: u8| {
                    let drop = (u16::from(c) * 8 / 100) as u8;
                    c.saturating_sub(drop.max(16))
                };
                Rgb(shade(r), shade(g), shade(b).saturating_add(5))
            }
        })
    }

    /// Subtle background tint for active filter tabs and secondary keycaps.
    pub fn pill_bg(&self) -> Option<Rgb> {
        if !self.has_color() {
            return None;
        }
        let (palette, Rgb(r, g, b)) = self.palette?;
        Some(match palette {
            Palette::Dark => {
                let lift = |c: u8| {
                    let pct = ((255 - u16::from(c)) * 7 / 100) as u8;
                    c.saturating_add(pct.max(14))
                };
                Rgb(lift(r), lift(g), lift(b))
            }
            Palette::Light => {
                let shade = |c: u8| {
                    let drop = (u16::from(c) * 6 / 100) as u8;
                    c.saturating_sub(drop.max(12))
                };
                Rgb(shade(r), shade(g), shade(b))
            }
        })
    }

    /// Subtle frame border colour tuned to recede behind primary content.
    pub fn border(&self) -> Option<Rgb> {
        if !self.has_color() {
            return None;
        }
        let (palette, Rgb(r, g, b)) = self.palette?;
        Some(match palette {
            Palette::Dark => {
                let blend = |c: u8, t: u8| {
                    (u16::from(c) + (u16::from(t.saturating_sub(c)) * 28 / 100)) as u8
                };
                Rgb(blend(r, 0xd4), blend(g, 0xda), blend(b, 0xec))
            }
            Palette::Light => {
                let blend = |c: u8, t: u8| {
                    c.saturating_sub(((u16::from(c.saturating_sub(t))) * 32 / 100) as u8)
                };
                Rgb(blend(r, 0x45), blend(g, 0x4f), blend(b, 0x61))
            }
        })
    }

    pub fn border_style(&self) -> Style {
        match self.border() {
            Some(Rgb(r, g, b)) => Style::new().fg(Color::Rgb(r, g, b)),
            None => Style::new().add_modifier(Modifier::DIM),
        }
    }

    pub fn muted_style(&self) -> Style {
        match self.muted() {
            Some(Rgb(r, g, b)) => Style::new().fg(Color::Rgb(r, g, b)),
            None => Style::new().add_modifier(Modifier::DIM),
        }
    }

    /// Foreground colour guaranteed to reach WCAG AA (>= 4.5:1) against `bg`.
    pub fn contrast_fg(bg: Rgb) -> Color {
        let dark = Rgb(0x16, 0x18, 0x22);
        if contrast(dark, bg) >= MIN_CONTRAST {
            Color::Rgb(dark.0, dark.1, dark.2)
        } else {
            Color::Rgb(0xff, 0xff, 0xff)
        }
    }

    /// Style for foreground text drawn on top of `pill_bg()` when available.
    pub fn style_on_pill(&self, color: Option<Rgb>) -> Style {
        if let Some(bg) = self.pill_bg() {
            let fg = color
                .and_then(|c| self.checked_on(c, bg))
                .map_or_else(|| Self::contrast_fg(bg), |c| Color::Rgb(c.0, c.1, c.2));
            return Style::new().fg(fg).bg(Color::Rgb(bg.0, bg.1, bg.2));
        }
        match color {
            Some(Rgb(r, g, b)) => Style::new().fg(Color::Rgb(r, g, b)),
            None => Style::new(),
        }
    }

    pub fn dim_body_style(&self) -> Style {
        match self.muted() {
            Some(Rgb(r, g, b)) => Style::new().fg(Color::Rgb(r, g, b)),
            None => Style::new().add_modifier(Modifier::DIM),
        }
    }

    pub fn accent_style(&self) -> Style {
        match self.accent() {
            Some(Rgb(r, g, b)) => Style::new().fg(Color::Rgb(r, g, b)),
            None => Style::new().add_modifier(Modifier::BOLD),
        }
    }

    pub fn keycap_style(&self, primary: bool) -> Style {
        if primary {
            if let Some(bg) = self.accent() {
                let fg = Self::contrast_fg(bg);
                return Style::new()
                    .fg(fg)
                    .bg(Color::Rgb(bg.0, bg.1, bg.2))
                    .add_modifier(Modifier::BOLD);
            }
            return Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD);
        }
        if let Some(bg) = self.pill_bg() {
            return Style::new()
                .fg(Self::contrast_fg(bg))
                .bg(Color::Rgb(bg.0, bg.1, bg.2))
                .add_modifier(Modifier::BOLD);
        }
        Style::new().add_modifier(Modifier::BOLD)
    }
}

/// WCAG 2 contrast ratio.
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn luminance(Rgb(r, g, b): Rgb) -> f64 {
    let channel = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

/// `COLORFGBG` = "fg;bg" (sometimes "fg;default;bg"): the last field is a palette index.
pub fn colorfgbg(value: &str) -> Option<Background> {
    let bg: u8 = value.rsplit(';').next()?.trim().parse().ok()?;
    // Indexes 0–6 and 8 are the dark ones (as Vim reads it).
    Some(if matches!(bg, 0..=6 | 8) {
        Background::Dark
    } else {
        Background::Light
    })
}

/// How the background is found this launch (research R17).
#[derive(Debug, Clone, PartialEq)]
pub struct Detection {
    /// Used for the first frame.
    pub initial: Theme,
    /// Ask the terminal after the first frame (`ui.theme = auto` without `NO_COLOR`).
    pub query: bool,
}

pub fn no_color(env: &Env) -> bool {
    env.var("NO_COLOR").is_some_and(|v| !v.is_empty())
}

pub fn start(env: &Env, setting: ThemeSetting, state_dir: &Path) -> Detection {
    if no_color(env) {
        return Detection {
            initial: Theme::NONE,
            query: false,
        };
    }
    match setting {
        ThemeSetting::Light => Detection {
            initial: Theme::for_background(Some(Background::Light)),
            query: false,
        },
        ThemeSetting::Dark => Detection {
            initial: Theme::for_background(Some(Background::Dark)),
            query: false,
        },
        ThemeSetting::Auto => {
            let key = TerminalKey::from_env(env);
            let remembered = TerminalTheme::read(state_dir)
                .get(&key)
                .map(|r| r.background);
            Detection {
                initial: Theme::for_background(remembered),
                query: true,
            }
        }
    }
}

/// After the terminal answered (or not): the theme to use now, with the record updated —
/// stored when known, removed when neither the query nor `COLORFGBG` tells.
pub fn finish(env: &Env, answer: Option<Rgb>, state_dir: &Path) -> Theme {
    let background = answer
        .map(|Rgb(r, g, b)| Background::Rgb([r, g, b]))
        .or_else(|| env.var("COLORFGBG").and_then(colorfgbg));
    let key = TerminalKey::from_env(env);
    let mut record = TerminalTheme::read(state_dir);
    let changed = match background {
        Some(background) => record.set(&key, background, now_ms()),
        None => record.remove(&key),
    };
    if changed {
        let _ = record.write(state_dir);
    }
    Theme::for_background(background)
}

/// The terminal answered nothing, not even Device Attributes, within the wait (a slow link or
/// a busy terminal): the remembered theme stays and is not removed; with none, `COLORFGBG`.
pub fn silent(env: &Env, current: Theme) -> Theme {
    if current != Theme::NONE {
        return current;
    }
    Theme::for_background(env.var("COLORFGBG").and_then(colorfgbg))
}

/// A configured agent colour that misses the ratio (`doctor`, contracts/config.md).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ColorWarning {
    pub agent: AgentId,
    pub color: String,
    pub background: String,
    pub ratio: f64,
}

/// Configured colours checked against the declared background, else the one remembered for
/// this terminal; nothing is checked when neither is known (no colours are used then).
pub fn color_warnings(
    env: &Env,
    setting: ThemeSetting,
    state_dir: &Path,
    agents: &[sessiontower_core::model::AgentSpec],
) -> Vec<ColorWarning> {
    // No colours are shown, so none can be unreadable.
    if no_color(env) {
        return Vec::new();
    }
    let background = match setting {
        ThemeSetting::Light => Some(Background::Light),
        ThemeSetting::Dark => Some(Background::Dark),
        ThemeSetting::Auto => TerminalTheme::read(state_dir)
            .get(&TerminalKey::from_env(env))
            .map(|r| r.background),
    };
    let theme = Theme::for_background(background);
    let Some(bg) = theme.background() else {
        return Vec::new();
    };
    let hex = |Rgb(r, g, b): Rgb| format!("#{r:02x}{g:02x}{b:02x}");
    agents
        .iter()
        .filter_map(|agent| {
            let color = agent.color?;
            theme.checked(color).is_none().then(|| ColorWarning {
                agent: agent.id,
                color: hex(color),
                background: hex(bg),
                ratio: (contrast(color, bg) * 100.0).round() / 100.0,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(colors: &Colors) -> [Rgb; 9] {
        [
            colors.claude,
            colors.codex,
            colors.agy,
            colors.muted,
            colors.folder,
            colors.user,
            colors.accent,
            colors.code,
            colors.warning,
        ]
    }

    #[test]
    fn every_palette_colour_meets_the_ratio_against_its_background() {
        for c in all(&LIGHT) {
            assert!(contrast(c, WHITE) >= MIN_CONTRAST, "{c:?} on white");
        }
        for c in all(&DARK) {
            assert!(contrast(c, BLACK) >= MIN_CONTRAST, "{c:?} on black");
        }
        let macchiato = Theme::for_background(Some(Background::Rgb([36, 39, 58])));
        assert!(macchiato.has_color());
        let sel = macchiato.selected_bg().expect("dark selected_bg");
        assert!(
            macchiato.agent_on(AgentId::Claude, None, sel).is_some(),
            "claude readable on selected_bg {sel:?}"
        );
        assert!(
            macchiato.agent_on(AgentId::Codex, None, sel).is_some(),
            "codex readable on selected_bg {sel:?}"
        );
        assert!(
            macchiato.agent_on(AgentId::Agy, None, sel).is_some(),
            "agy readable on selected_bg {sel:?}"
        );
        let dark_black = Theme::for_background(Some(Background::Dark));
        let black_sel = dark_black.selected_bg().expect("black selected_bg");
        for c in all(&DARK) {
            assert!(
                contrast(c, black_sel) >= MIN_CONTRAST,
                "{c:?} on black selected_bg {black_sel:?}"
            );
        }
        let light_white = Theme::for_background(Some(Background::Light));
        let white_sel = light_white.selected_bg().expect("white selected_bg");
        for c in [
            LIGHT.folder,
            LIGHT.user,
            LIGHT.accent,
            LIGHT.code,
            LIGHT.warning,
        ] {
            assert!(
                contrast(c, white_sel) >= MIN_CONTRAST,
                "{c:?} on white selected_bg {white_sel:?}"
            );
        }
        // Existing light agent/muted constants are checked on selected_bg via checked_on.
        for c in [LIGHT.claude, LIGHT.codex, LIGHT.agy, LIGHT.muted] {
            if contrast(c, white_sel) < MIN_CONTRAST {
                assert_eq!(light_white.checked_on(c, white_sel), None);
            } else {
                assert_eq!(light_white.checked_on(c, white_sel), Some(c));
            }
        }
        assert!((contrast(WHITE, BLACK) - 21.0).abs() < 1e-9);
    }

    #[test]
    fn tinted_backgrounds_replace_colours_that_fall_short() {
        // Solarized light: Claude's orange is 4.38:1 there, so the default colour is used.
        let light = Theme::for_background(Some(Background::Rgb([0xfd, 0xf6, 0xe3])));
        assert_eq!(light.palette(), Some(Palette::Light));
        assert_eq!(light.agent(AgentId::Claude, None), None);
        assert_eq!(light.agent(AgentId::Codex, None), Some(LIGHT.codex));
        // Solarized dark keeps every dark colour.
        let dark = Theme::for_background(Some(Background::Rgb([0x00, 0x2b, 0x36])));
        assert_eq!(dark.palette(), Some(Palette::Dark));
        assert!(all(&DARK).into_iter().all(|c| dark.checked(c).is_some()));
        // Mid grey: nothing reaches 4.5:1, so no accents at all.
        let grey = Theme::for_background(Some(Background::Rgb([0x80, 0x80, 0x80])));
        assert_eq!(grey.agent(AgentId::Agy, None), None);
        assert_eq!(grey.muted(), None);
        assert!(!grey.has_color());
        assert_eq!(grey.selected_bg(), None);
        assert_eq!(grey.pill_bg(), None);
        assert_eq!(grey.border(), None);

        // Keycaps and pill surfaces keep >= 4.5:1 on white, black, Solarized, and Catppuccin.
        let to_rgb = |c: Color| match c {
            Color::Rgb(r, g, b) => Some(Rgb(r, g, b)),
            _ => None,
        };
        for bg in [
            Background::Light,
            Background::Dark,
            Background::Rgb([0xfd, 0xf6, 0xe3]),
            Background::Rgb([0x00, 0x2b, 0x36]),
            Background::Rgb([36, 39, 58]),
        ] {
            let t = Theme::for_background(Some(bg));
            for primary in [true, false] {
                let st = t.keycap_style(primary);
                if let (Some(fg), Some(sbg)) = (st.fg.and_then(to_rgb), st.bg.and_then(to_rgb)) {
                    assert!(
                        contrast(fg, sbg) >= MIN_CONTRAST,
                        "keycap({primary}) on {bg:?}: {fg:?} on {sbg:?}"
                    );
                }
            }
            for accent in [
                t.code(),
                t.accent(),
                t.agent(AgentId::Claude, None),
                t.agent(AgentId::Codex, None),
            ] {
                let st = t.style_on_pill(accent);
                if let (Some(fg), Some(sbg)) = (st.fg.and_then(to_rgb), st.bg.and_then(to_rgb)) {
                    assert!(
                        contrast(fg, sbg) >= MIN_CONTRAST,
                        "style_on_pill({accent:?}) on {bg:?}: {fg:?} on {sbg:?}"
                    );
                }
            }
            assert!(
                !t.dim_body_style().add_modifier.contains(Modifier::DIM),
                "dim_body_style must not stack DIM over explicit RGB on {bg:?}"
            );
        }
    }

    #[test]
    fn a_configured_colour_below_the_ratio_is_replaced() {
        let dark = Theme::for_background(Some(Background::Dark));
        assert_eq!(
            dark.agent(AgentId::Claude, Some(Rgb(0x30, 0x30, 0x30))),
            None
        );
        assert_eq!(
            dark.agent(AgentId::Claude, Some(Rgb(0xff, 0xff, 0x00))),
            Some(Rgb(0xff, 0xff, 0x00))
        );
        assert_eq!(Theme::NONE.agent(AgentId::Claude, Some(WHITE)), None);
    }

    #[test]
    fn colorfgbg_and_no_color() {
        assert_eq!(colorfgbg("15;0"), Some(Background::Dark));
        assert_eq!(colorfgbg("0;15"), Some(Background::Light));
        assert_eq!(colorfgbg("0;default;7"), Some(Background::Light));
        assert_eq!(colorfgbg("12;8"), Some(Background::Dark));
        assert_eq!(colorfgbg("x"), None);
        let dir = tempfile::tempdir().unwrap();
        let env = Env::new("/h", sessiontower_core::config::Os::Linux).with_var("NO_COLOR", "1");
        let d = start(&env, ThemeSetting::Dark, dir.path());
        assert_eq!(d.initial, Theme::NONE);
        assert!(!d.query);
    }

    #[test]
    fn the_answer_is_remembered_and_removed_when_missing() {
        let dir = tempfile::tempdir().unwrap();
        let env = Env::new("/h", sessiontower_core::config::Os::Linux)
            .with_var("TERM_PROGRAM", "Test")
            .with_var("COLORFGBG", "");
        let first = start(&env, ThemeSetting::Auto, dir.path());
        assert_eq!(first.initial, Theme::NONE, "nothing remembered yet");
        assert!(first.query);
        let theme = finish(&env, Some(Rgb(0x28, 0x2c, 0x34)), dir.path());
        assert_eq!(theme.palette(), Some(Palette::Dark));
        assert_eq!(start(&env, ThemeSetting::Auto, dir.path()).initial, theme);
        // No answer and no COLORFGBG: unknown, and the record is gone.
        assert_eq!(finish(&env, None, dir.path()), Theme::NONE);
        assert_eq!(
            start(&env, ThemeSetting::Auto, dir.path()).initial,
            Theme::NONE
        );
        // COLORFGBG alone gives light/dark.
        let env = env.with_var("COLORFGBG", "0;15");
        assert_eq!(
            finish(&env, None, dir.path()).palette(),
            Some(Palette::Light)
        );
    }
}
