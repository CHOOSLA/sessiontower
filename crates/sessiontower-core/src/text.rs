//! Display-width helpers (FR-020, research R16). Every cell computation goes through here so
//! wide characters (Korean, CJK, emoji) never break the layout.

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

const ELLIPSIS: &str = "…";

/// Terminal cells taken by `s`.
pub fn width(s: &str) -> usize {
    UnicodeWidthStr::width(s)
}

/// Iterates over extended grapheme clusters in `s`.
pub fn graphemes(s: &str) -> impl DoubleEndedIterator<Item = &str> {
    s.graphemes(true)
}

/// Iterates over `(byte_index, grapheme)` pairs in `s`.
pub fn grapheme_indices(s: &str) -> impl DoubleEndedIterator<Item = (usize, &str)> {
    s.grapheme_indices(true)
}

/// Cuts `s` to at most `max` cells on grapheme boundaries, ending with `…` when something was
/// cut and the ellipsis still fits.
pub fn truncate(s: &str, max: usize) -> String {
    if width(s) <= max {
        return s.to_string();
    }
    let ell = width(ELLIPSIS);
    let budget = if max >= ell { max - ell } else { max };
    let mut out = String::new();
    let mut used = 0;
    for g in s.graphemes(true) {
        let w = width(g);
        if used + w > budget {
            break;
        }
        out.push_str(g);
        used += w;
    }
    if max >= ell {
        out.push_str(ELLIPSIS);
    }
    out
}

/// Keeps the start and the end of `s` (useful for paths), joined by `…`, within `max` cells.
pub fn truncate_middle(s: &str, max: usize) -> String {
    if width(s) <= max {
        return s.to_string();
    }
    let ell = width(ELLIPSIS);
    if max <= ell {
        return truncate(s, max);
    }
    let budget = max - ell;
    let tail_budget = budget / 2 + budget % 2;
    let head_budget = budget - tail_budget;
    let graphemes: Vec<&str> = s.graphemes(true).collect();

    let mut head = String::new();
    let mut used = 0;
    for g in &graphemes {
        let w = width(g);
        if used + w > head_budget {
            break;
        }
        head.push_str(g);
        used += w;
    }
    let mut tail: Vec<&str> = Vec::new();
    let mut used = 0;
    for g in graphemes.iter().rev() {
        let w = width(g);
        if used + w > tail_budget {
            break;
        }
        tail.push(g);
        used += w;
    }
    tail.reverse();
    format!("{head}{ELLIPSIS}{}", tail.concat())
}

/// Pads `s` with spaces to exactly `cells` cells, truncating first when needed.
pub fn fit(s: &str, cells: usize) -> String {
    let t = truncate(s, cells);
    let pad = cells.saturating_sub(width(&t));
    format!("{t}{}", " ".repeat(pad))
}

/// Collapses all whitespace runs (incl. newlines) into single spaces.
pub fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Leaves transcript text safe to render as one line in a terminal.
pub fn terminal_line(s: &str) -> std::borrow::Cow<'_, str> {
    if s.chars().any(char::is_control) {
        s.chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect::<String>()
            .into()
    } else {
        s.into()
    }
}

pub fn timestamp(at: Option<i64>) -> Option<String> {
    let at = time::OffsetDateTime::from_unix_timestamp_nanos(i128::from(at?) * 1_000_000).ok()?;
    let (year, month, day) = at.to_calendar_date();
    let (hour, minute, second, millis) = at.to_hms_milli();
    let month = u8::from(month);
    let fraction = if millis == 0 {
        String::new()
    } else {
        format!(".{millis:03}")
    };
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}{fraction}Z"
    ))
}

/// `YYYY-MM-DD HH:MM` in the local time zone, for times people read (research R16); machine
/// output keeps [`timestamp`]. The C library picks the zone, so `TZ` works where it does.
pub fn local_time(at: Option<i64>) -> Option<String> {
    let at = at?;
    let seconds = libc::time_t::try_from(at.div_euclid(1000)).ok()?;
    // SAFETY: `tm` is plain data that the call fills in; both pointers live for the call.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    #[cfg(unix)]
    let ok = unsafe { !libc::localtime_r(&seconds, &mut tm).is_null() };
    #[cfg(windows)]
    let ok = unsafe { libc::localtime_s(&mut tm, &seconds) == 0 };
    if !ok {
        // Without a zone the time is still right, and says it is UTC.
        let utc = timestamp(Some(at))?;
        return Some(format!("{} {} UTC", &utc[..10], &utc[11..16]));
    }
    Some(format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths_count_wide_characters_as_two() {
        assert_eq!(width("abc"), 3);
        assert_eq!(width("한글"), 4);
    }

    #[test]
    fn truncate_never_splits_a_wide_character() {
        assert_eq!(truncate("한글입니다", 5), "한글…");
        assert_eq!(width(&truncate("한글입니다", 6)), 5);
        assert_eq!(truncate("short", 10), "short");
        assert_eq!(truncate("abcdef", 0), "");
    }

    #[test]
    fn truncate_keeps_grapheme_clusters_whole() {
        let family = "👨‍👩‍👧";
        let s = format!("{family}{family}{family}");
        let t = truncate(&s, 5);
        assert!(t.ends_with('…'));
        assert!(t.trim_end_matches('…').graphemes(true).all(|g| g == family));
    }

    #[test]
    fn middle_truncation_keeps_both_ends() {
        let t = truncate_middle("/home/user/projects/sessiontower", 16);
        assert!(t.starts_with("/home/"));
        assert!(t.ends_with("tower"));
        assert!(width(&t) <= 16);
    }

    #[test]
    fn fit_pads_to_exact_cells() {
        assert_eq!(width(&fit("한글", 7)), 7);
        assert_eq!(width(&fit("한글입니다요", 7)), 7);
    }

    #[test]
    fn one_line_flattens() {
        assert_eq!(one_line(" a\n b\t c "), "a b c");
    }
}
