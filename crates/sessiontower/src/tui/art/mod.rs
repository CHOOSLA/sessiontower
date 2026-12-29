//! Card art (FR-014, research R10, Constitution VII): generated from each agent's glyph, or
//! the user's own frames file or `.svg` outline. This folder holds only the renderer and
//! generated art; CI checks that (tasks T065).

pub mod font;
pub mod render;
pub mod svg;

use super::theme::Theme;
use ratatui::{buffer::Buffer, layout::Rect, style::Color};
use sessiontower_core::model::Rgb;
use std::path::Path;

/// Frames of a user frames file play at this rate.
const FRAMES_PER_SECOND: f32 = 8.0;
/// One swing of the turning glyph, in seconds.
const SWING: f32 = 5.0;

enum Source {
    /// A pixel outline, extruded and turned.
    Outline(Vec<Vec<bool>>),
    /// Text frames from a user file, separated by lines holding only `---`.
    Frames(Vec<Vec<String>>),
    /// A glyph the font does not have: shown as it is.
    Text(String),
}

pub struct Art {
    source: Source,
    model: Option<((u16, u16), render::Model)>,
}

impl Art {
    /// The agent's art: the configured file when it can be read, else its glyph.
    pub fn new(glyph: &str, file: Option<&Path>) -> Art {
        let source = file
            .and_then(load_file)
            .or_else(|| font::bitmap(glyph).map(Source::Outline))
            .unwrap_or_else(|| Source::Text(glyph.to_string()));
        Art {
            source,
            model: None,
        }
    }

    /// Draws one frame at time `t` (seconds) into `area`. `still` draws the static monogram.
    /// `color` None draws in the terminal's default colour; shaded dots that would fall below
    /// the contrast ratio on `theme`'s background are drawn in `color` itself.
    pub fn draw(
        &mut self,
        buf: &mut Buffer,
        area: Rect,
        t: f32,
        still: bool,
        color: Option<Rgb>,
        theme: &Theme,
    ) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let fg = color.map_or(Color::Reset, |c| Color::Rgb(c.0, c.1, c.2));
        match &self.source {
            Source::Text(text) => centered(buf, area, &[text.as_str()], fg),
            Source::Frames(frames) => {
                let i = if still {
                    0
                } else {
                    (t * FRAMES_PER_SECOND) as usize % frames.len()
                };
                let lines: Vec<&str> = frames[i].iter().map(String::as_str).collect();
                centered(buf, area, &lines, fg);
            }
            Source::Outline(mask) if still => monogram(buf, area, mask, fg),
            Source::Outline(mask) => {
                let mw = mask.iter().map(Vec::len).max().unwrap_or(0);
                let mh = mask.len();
                let size = (area.width, area.height);
                if self.model.as_ref().is_none_or(|(s, _)| *s != size) {
                    let k = render::samples_per_pixel(mw, mh, area.width, area.height);
                    self.model = Some((size, render::Model::from_mask(mask, k)));
                }
                let (_, model) = self.model.as_ref().expect("model was just built");
                let phase = std::f32::consts::TAU * t / SWING;
                let (yaw_amp, pitch_base, pitch_amp) = if mw > mh.saturating_mul(2) {
                    (0.44, 0.14, 0.05)
                } else {
                    (0.8, 0.18, 0.06)
                };
                let yaw = yaw_amp * phase.sin();
                let pitch = pitch_base + pitch_amp * (phase * 0.5).cos();
                let base = color.unwrap_or(Rgb(255, 255, 255));
                let cells = render::render(model, yaw, pitch, area.width, area.height, base);
                for (i, cell) in cells.into_iter().enumerate() {
                    let Some((ch, shade)) = cell else { continue };
                    let x = area.x + (i % usize::from(area.width)) as u16;
                    let y = area.y + (i / usize::from(area.width)) as u16;
                    if let Some(c) = buf.cell_mut((x, y)) {
                        c.set_char(ch);
                        if let Some(base) = color {
                            let Rgb(r, g, b) = theme.checked(shade).unwrap_or(base);
                            c.set_fg(Color::Rgb(r, g, b));
                        }
                    }
                }
            }
        }
    }
}

fn load_file(path: &Path) -> Option<Source> {
    let text = std::fs::read_to_string(path).ok()?;
    let is_svg = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("svg"));
    if is_svg {
        let polys = svg::parse(svg::first_path(&text)?)?;
        return Some(Source::Outline(svg::rasterize(&polys)));
    }
    let mut frames = vec![Vec::new()];
    for line in text.lines() {
        if line.trim() == "---" {
            frames.push(Vec::new());
        } else {
            frames.last_mut().expect("one frame").push(line.to_string());
        }
    }
    frames.retain(|frame: &Vec<String>| frame.iter().any(|l| !l.trim().is_empty()));
    (!frames.is_empty()).then_some(Source::Frames(frames))
}

fn centered(buf: &mut Buffer, area: Rect, lines: &[&str], fg: Color) {
    let height = lines.len().min(usize::from(area.height));
    let top = area.y + (area.height - height as u16) / 2;
    for (i, line) in lines.iter().take(height).enumerate() {
        let text = sessiontower_core::text::truncate(line, usize::from(area.width));
        let width = sessiontower_core::text::width(&text) as u16;
        let x = area.x + (area.width - width) / 2;
        buf.set_string(x, top + i as u16, text, ratatui::style::Style::new().fg(fg));
    }
}

/// Quadrant block glyphs indexed by bitmask: TL(1), TR(2), BL(4), BR(8).
const QUADRANTS: [char; 16] = [
    ' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛', '▗', '▚', '▐', '▜', '▄', '▙', '▟', '█',
];

/// The outline as 2x2 quadrant-block pixels, fit inside `area`: the reduce-motion still.
fn monogram(buf: &mut Buffer, area: Rect, mask: &[Vec<bool>], fg: Color) {
    let mh = mask.len();
    let mw = mask.iter().map(Vec::len).max().unwrap_or(0);
    if mw == 0 || mh == 0 {
        return;
    }
    let avail_w = usize::from(area.width) * 2;
    let avail_h = usize::from(area.height) * 2;
    let (pw, ph) = if mw <= avail_w && mh <= avail_h {
        let scale = (avail_w / mw).min(avail_h / mh).max(1);
        (mw * scale, mh * scale)
    } else {
        let fit_w = if avail_w.saturating_mul(mh) <= avail_h.saturating_mul(mw) {
            avail_w
        } else {
            (avail_h * mw / mh).max(1)
        };
        let fit_h = (fit_w * mh / mw).clamp(1, avail_h);
        (fit_w.clamp(1, avail_w), fit_h)
    };
    let sample = |x: usize, y: usize| {
        if x >= pw || y >= ph {
            return false;
        }
        let sx = (x * mw) / pw;
        let sy = (y * mh) / ph;
        mask.get(sy)
            .and_then(|row| row.get(sx))
            .copied()
            .unwrap_or(false)
    };
    let cols = pw.div_ceil(2).min(usize::from(area.width));
    let rows = ph.div_ceil(2).min(usize::from(area.height));
    let left = area.x + area.width.saturating_sub(cols as u16) / 2;
    let top = area.y + area.height.saturating_sub(rows as u16) / 2;
    for row in 0..rows {
        for col in 0..cols {
            let (sx, sy) = (col * 2, row * 2);
            let mut bits = 0usize;
            if sample(sx, sy) {
                bits |= 1;
            }
            if sample(sx + 1, sy) {
                bits |= 2;
            }
            if sample(sx, sy + 1) {
                bits |= 4;
            }
            if sample(sx + 1, sy + 1) {
                bits |= 8;
            }
            if bits == 0 {
                continue;
            }
            if let Some(c) = buf.cell_mut((left + col as u16, top + row as u16)) {
                c.set_char(QUADRANTS[bits]).set_fg(fg);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(buf: &Buffer) -> String {
        buf.content().iter().map(|c| c.symbol()).collect()
    }

    #[test]
    fn glyph_art_turns_and_the_still_does_not_change() {
        let area = Rect::new(0, 0, 24, 10);
        let mut art = Art::new("X", None);
        let mut a = Buffer::empty(area);
        let mut b = Buffer::empty(area);
        art.draw(
            &mut a,
            area,
            0.3,
            false,
            Some(Rgb(200, 100, 0)),
            &Theme::NONE,
        );
        art.draw(
            &mut b,
            area,
            1.4,
            false,
            Some(Rgb(200, 100, 0)),
            &Theme::NONE,
        );
        assert!(
            text(&a)
                .chars()
                .any(|c| ('\u{2801}'..='\u{28ff}').contains(&c))
        );
        assert_ne!(text(&a), text(&b), "the art moves");
        let mut s1 = Buffer::empty(area);
        let mut s2 = Buffer::empty(area);
        art.draw(
            &mut s1,
            area,
            0.3,
            true,
            Some(Rgb(200, 100, 0)),
            &Theme::NONE,
        );
        art.draw(
            &mut s2,
            area,
            2.0,
            true,
            Some(Rgb(200, 100, 0)),
            &Theme::NONE,
        );
        assert_eq!(text(&s1), text(&s2));
        assert!(text(&s1).contains('█'));
    }

    #[test]
    fn user_frames_and_unknown_glyphs() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("me.frames");
        std::fs::write(&file, "(o_o)\n---\n(-_-)\n").unwrap();
        let area = Rect::new(0, 0, 20, 5);
        let mut art = Art::new("A", Some(&file));
        let mut buf = Buffer::empty(area);
        art.draw(&mut buf, area, 0.0, false, None, &Theme::NONE);
        assert!(text(&buf).contains("(o_o)"));
        let mut buf = Buffer::empty(area);
        art.draw(
            &mut buf,
            area,
            1.0 / FRAMES_PER_SECOND,
            false,
            None,
            &Theme::NONE,
        );
        assert!(text(&buf).contains("(-_-)"));
        let mut art = Art::new("한", Some(&dir.path().join("missing.frames")));
        let mut buf = Buffer::empty(area);
        art.draw(&mut buf, area, 0.0, false, None, &Theme::NONE);
        assert!(text(&buf).contains('한'));
    }
}
