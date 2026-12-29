//! Zero-dependency, single-pass Markdown and code block renderer with cell-exact wrapping.
//! Designed for terminal chat previews with negligible overhead.

use super::theme::Theme;
use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span},
};
use sessiontower_core::{
    model::{Rgb, Role, Turn},
    text::{grapheme_indices, graphemes, truncate, width},
};
use std::borrow::Cow;

/// Renders one chat turn's body lines wrapped to `max_width` cells.
pub(super) fn render_turn_lines(
    turn: &Turn,
    theme: &Theme,
    query_terms: &[String],
    max_width: u16,
) -> Vec<Line<'static>> {
    let w = max_width.max(4);
    let hit_style = theme.accent_style().add_modifier(Modifier::BOLD);
    let mut out: Vec<Line<'static>> = Vec::new();

    if turn.role == Role::User {
        let bar = rgb_fg(theme.user());
        let prefix = vec![Span::styled("▍ ".to_string(), bar)];
        for raw in turn.text.lines() {
            let clean = clean_line(raw);
            let trim_ws = !has_box_drawing(&clean);
            let spans = highlight_spans(
                vec![Span::styled(clean.into_owned(), Style::new())],
                query_terms,
                hit_style,
            );
            out.extend(wrap_line(prefix.clone(), prefix.clone(), spans, w, trim_ws));
        }
        if out.is_empty() {
            out.push(Line::from(prefix));
        }
        return out;
    }

    let raw_lines: Vec<&str> = turn.text.lines().collect();
    let mut line_idx = 0usize;
    let mut fence: Option<(char, usize, String)> = None;
    while line_idx < raw_lines.len() {
        let clean = clean_line(raw_lines[line_idx]);
        let trimmed = clean.trim_start();
        if let Some((fc, flen, ref lang)) = fence {
            if is_closing_fence(trimmed, fc, flen) {
                out.push(render_code_bottom(w, theme));
                fence = None;
            } else {
                let code = highlight_spans(code_spans(&clean, lang, theme), query_terms, hit_style);
                out.extend(render_code_body(code, w, theme));
            }
            line_idx += 1;
            continue;
        }
        if let Some((fc, flen, lang)) = parse_opening_fence(trimmed) {
            out.push(render_code_top(&lang, w, theme));
            fence = Some((fc, flen, lang));
            line_idx += 1;
            continue;
        }

        if clean.trim().is_empty() {
            out.push(Line::raw(""));
            line_idx += 1;
            continue;
        }

        // Horizontal rule: ---, ***, ___
        if is_hr(trimmed) {
            let rule_len = usize::from(w).saturating_sub(2).max(2);
            out.push(Line::from(vec![
                Span::raw("  ".to_string()),
                Span::styled("─".repeat(rule_len), theme.border_style()),
            ]));
            line_idx += 1;
            continue;
        }

        // ATX heading: # .. ######
        if let Some((level, heading)) = parse_heading(trimmed) {
            let (marker, base) = match level {
                1 => (
                    "▍ ".to_string(),
                    theme
                        .accent_style()
                        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
                ),
                2 => (
                    "▸ ".to_string(),
                    rgb_fg(theme.folder()).add_modifier(Modifier::BOLD),
                ),
                _ => ("  ".to_string(), Style::new().add_modifier(Modifier::BOLD)),
            };
            let first = vec![Span::styled(marker, base)];
            let cont = vec![Span::raw("  ".to_string())];
            let spans = highlight_spans(inline_spans(heading, base, theme), query_terms, hit_style);
            out.extend(wrap_line(first, cont, spans, w, true));
            line_idx += 1;
            continue;
        }

        // Blockquotes: > or >>
        if let Some((depth, body)) = parse_blockquote(trimmed) {
            let bar_style = rgb_fg(theme.folder());
            let mut prefix = vec![Span::raw("  ".to_string())];
            for _ in 0..depth.min(4) {
                prefix.push(Span::styled("▏ ".to_string(), bar_style));
            }
            let base = Style::new().add_modifier(Modifier::ITALIC);
            let spans = highlight_spans(inline_spans(body, base, theme), query_terms, hit_style);
            out.extend(wrap_line(prefix.clone(), prefix, spans, w, true));
            line_idx += 1;
            continue;
        }

        // Contiguous Markdown table block: | a | b | and |---|---|
        if is_table_line(trimmed) {
            let mut end = line_idx + 1;
            while end < raw_lines.len() {
                let next_clean = clean_line(raw_lines[end]);
                let next_trimmed = next_clean.trim_start();
                if next_clean.trim().is_empty()
                    || parse_opening_fence(next_trimmed).is_some()
                    || !is_table_line(next_trimmed)
                {
                    break;
                }
                end += 1;
            }
            if end - line_idx >= 2 {
                let block_owned: Vec<String> = raw_lines[line_idx..end]
                    .iter()
                    .map(|l| clean_line(l).trim_start().to_string())
                    .collect();
                let has_separator = block_owned.iter().any(|l| is_table_separator(l));
                let all_pipe_bounded = block_owned.iter().all(|l| {
                    let t = l.trim_end();
                    t.starts_with('|') && t.ends_with('|')
                });
                if has_separator || all_pipe_bounded {
                    out.extend(render_table_block(
                        &block_owned,
                        w,
                        theme,
                        query_terms,
                        hit_style,
                    ));
                    line_idx = end;
                    continue;
                }
            }
        }

        // Lists and task checkboxes
        if let Some((indent, marker, marker_style, body)) = parse_list_item(&clean, theme) {
            let pad = " ".repeat(indent.min(8));
            let first = vec![
                Span::raw(format!("  {pad}")),
                Span::styled(marker.clone(), marker_style),
            ];
            let cont_pad = " ".repeat(2 + indent.min(8) + width(&marker));
            let cont = vec![Span::raw(cont_pad)];
            let spans = highlight_spans(
                inline_spans(body, Style::new(), theme),
                query_terms,
                hit_style,
            );
            out.extend(wrap_line(first, cont, spans, w, true));
            line_idx += 1;
            continue;
        }

        // Normal paragraph line (preserve unfenced Unicode box diagrams verbatim)
        let prefix = vec![Span::raw("  ".to_string())];
        if has_box_drawing(&clean) {
            let spans = highlight_spans(
                vec![Span::styled(clean.into_owned(), Style::new())],
                query_terms,
                hit_style,
            );
            out.extend(wrap_line(prefix.clone(), prefix, spans, w, false));
        } else {
            let spans = highlight_spans(
                inline_spans(&clean, Style::new(), theme),
                query_terms,
                hit_style,
            );
            out.extend(wrap_line(prefix.clone(), prefix, spans, w, true));
        }
        line_idx += 1;
    }

    if fence.is_some() {
        out.push(render_code_bottom(w, theme));
    }
    out
}

/// Strips control characters while expanding tabs to 4-cell tab stops.
fn clean_line(raw: &str) -> Cow<'_, str> {
    if !raw.chars().any(char::is_control) {
        return Cow::Borrowed(raw);
    }
    let mut out = String::with_capacity(raw.len());
    let mut col = 0usize;
    for ch in raw.chars() {
        if ch == '\t' {
            let spaces = 4 - (col % 4);
            for _ in 0..spaces {
                out.push(' ');
            }
            col += spaces;
        } else if ch == '\r' {
            continue;
        } else if ch.is_control() {
            out.push(' ');
            col += 1;
        } else {
            let mut buf = [0u8; 4];
            let s = ch.encode_utf8(&mut buf);
            col += width(s);
            out.push(ch);
        }
    }
    Cow::Owned(out)
}

fn has_box_drawing(s: &str) -> bool {
    s.chars().any(|c| ('\u{2500}'..='\u{257f}').contains(&c))
}

fn clamp_spans_to_width(spans: &[Span<'static>], max_cells: usize) -> (Vec<Span<'static>>, usize) {
    let mut out: Vec<Span<'static>> = Vec::new();
    let mut used = 0usize;
    'outer: for span in spans {
        for g in graphemes(span.content.as_ref()) {
            let gw = width(g);
            if used + gw > max_cells {
                break 'outer;
            }
            push_span(&mut out, g.to_string(), span.style);
            used += gw;
        }
    }
    (out, used)
}

fn render_code_top(lang: &str, w: u16, theme: &Theme) -> Line<'static> {
    let box_w = usize::from(w).saturating_sub(2);
    let border = theme.border_style();
    if box_w < 10 {
        let rule_len = box_w.saturating_sub(1).max(1);
        return Line::from(vec![
            Span::raw("  ".to_string()),
            Span::styled(format!("╭{}", "─".repeat(rule_len)), border),
        ]);
    }
    if lang.is_empty() || box_w < 12 {
        return Line::from(vec![
            Span::raw("  ".to_string()),
            Span::styled(format!("╭{}╮", "─".repeat(box_w - 2)), border),
        ]);
    }
    let max_lang = box_w.saturating_sub(7);
    let shown = truncate(lang, max_lang);
    let lw = width(&shown);
    let dashes = box_w.saturating_sub(5 + lw);
    Line::from(vec![
        Span::raw("  ".to_string()),
        Span::styled("╭─ ".to_string(), border),
        Span::styled(shown, theme.muted_style().add_modifier(Modifier::ITALIC)),
        Span::styled(format!(" {}╮", "─".repeat(dashes)), border),
    ])
}

fn render_code_body(code: Vec<Span<'static>>, w: u16, theme: &Theme) -> Vec<Line<'static>> {
    let box_w = usize::from(w).saturating_sub(2);
    let border = theme.border_style();
    if box_w < 10 {
        let gutter = vec![
            Span::raw("  ".to_string()),
            Span::styled("│ ".to_string(), border),
        ];
        return wrap_line(gutter.clone(), gutter, code, w, false);
    }
    let inner_w = box_w - 4;
    if code.is_empty() {
        return vec![Line::from(vec![
            Span::raw("  ".to_string()),
            Span::styled("│ ".to_string(), border),
            Span::raw(" ".repeat(inner_w)),
            Span::styled(" │".to_string(), border),
        ])];
    }
    let wrapped = wrap_line(Vec::new(), Vec::new(), code, inner_w as u16, false);
    let mut lines = Vec::with_capacity(wrapped.len());
    for sub in wrapped {
        let (clamped, used) = clamp_spans_to_width(&sub.spans, inner_w);
        let pad = inner_w.saturating_sub(used);
        let mut row = Vec::with_capacity(clamped.len() + 4);
        row.push(Span::raw("  ".to_string()));
        row.push(Span::styled("│ ".to_string(), border));
        row.extend(clamped);
        if pad > 0 {
            row.push(Span::raw(" ".repeat(pad)));
        }
        row.push(Span::styled(" │".to_string(), border));
        lines.push(Line::from(row));
    }
    lines
}

fn render_code_bottom(w: u16, theme: &Theme) -> Line<'static> {
    let box_w = usize::from(w).saturating_sub(2);
    let border = theme.border_style();
    if box_w < 10 {
        let rule_len = box_w.saturating_sub(1).max(1);
        return Line::from(vec![
            Span::raw("  ".to_string()),
            Span::styled(format!("╰{}", "─".repeat(rule_len)), border),
        ]);
    }
    Line::from(vec![
        Span::raw("  ".to_string()),
        Span::styled(format!("╰{}╯", "─".repeat(box_w - 2)), border),
    ])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CellAlign {
    Left,
    Center,
    Right,
}

enum TableRow {
    Separator(Vec<CellAlign>),
    Cells(Vec<String>),
}

fn split_table_cells(trimmed: &str) -> Vec<String> {
    let mut s = trimmed.trim_end();
    if let Some(after) = s.strip_prefix('|') {
        s = after;
    }
    if s.ends_with('|') {
        let bs_count = s[..s.len() - 1]
            .bytes()
            .rev()
            .take_while(|&b| b == b'\\')
            .count();
        if bs_count % 2 == 0 {
            s = &s[..s.len() - 1];
        }
    }

    let mut cells: Vec<String> = Vec::new();
    let mut cur = String::new();
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut in_ticks: Option<usize> = None;

    while i < bytes.len() {
        let rest = &s[i..];
        if rest.starts_with('`') {
            let run = rest.bytes().take_while(|&b| b == b'`').count();
            match in_ticks {
                None => in_ticks = Some(run),
                Some(open) if run == open => in_ticks = None,
                Some(_) => {}
            }
            cur.push_str(&rest[..run]);
            i += run;
            continue;
        }
        if in_ticks.is_none() && rest.starts_with("\\|") {
            cur.push('|');
            i += 2;
            continue;
        }
        if in_ticks.is_none() && rest.starts_with('|') {
            cells.push(cur.trim().to_string());
            cur.clear();
            i += 1;
            continue;
        }
        let ch = rest.chars().next().expect("non-empty rest");
        cur.push(ch);
        i += ch.len_utf8();
    }
    cells.push(cur.trim().to_string());
    cells
}

fn parse_separator_row(cells: &[String]) -> Option<Vec<CellAlign>> {
    if cells.is_empty() {
        return None;
    }
    let mut aligns = Vec::with_capacity(cells.len());
    for cell in cells {
        let t = cell.trim();
        if t.is_empty() || !t.contains('-') || !t.chars().all(|c| matches!(c, '-' | ':')) {
            return None;
        }
        let left = t.starts_with(':');
        let right = t.ends_with(':');
        let align = match (left, right) {
            (true, true) => CellAlign::Center,
            (false, true) => CellAlign::Right,
            _ => CellAlign::Left,
        };
        aligns.push(align);
    }
    Some(aligns)
}

fn table_border_line(
    left: &str,
    mid: &str,
    right: &str,
    col_widths: &[usize],
    pad: usize,
    border: Style,
) -> Line<'static> {
    let mut text = String::from(left);
    for (idx, &cw) in col_widths.iter().enumerate() {
        if idx > 0 {
            text.push_str(mid);
        }
        for _ in 0..(cw + 2 * pad) {
            text.push('─');
        }
    }
    text.push_str(right);
    Line::from(vec![
        Span::raw("  ".to_string()),
        Span::styled(text, border),
    ])
}

fn allocate_table_widths(natural_w: &[usize], budget: usize) -> Vec<usize> {
    let k = natural_w.len();
    let total_natural: usize = natural_w.iter().sum();
    if total_natural <= budget {
        return natural_w.to_vec();
    }

    let mut widths = vec![0usize; k];
    let mut locked = vec![false; k];
    let mut rem_budget = budget;
    let mut rem_cols = k;

    loop {
        if rem_cols == 0 {
            break;
        }
        let fair = rem_budget / rem_cols;
        let mut locked_any = false;
        for c in 0..k {
            if !locked[c] && natural_w[c] <= fair {
                let cw = natural_w[c].max(2);
                widths[c] = cw;
                locked[c] = true;
                rem_budget = rem_budget.saturating_sub(cw);
                rem_cols -= 1;
                locked_any = true;
            }
        }
        if !locked_any {
            break;
        }
    }

    if rem_cols > 0 {
        let open_indices: Vec<usize> = (0..k).filter(|&c| !locked[c]).collect();
        let min_needed = rem_cols * 2;
        if rem_budget <= min_needed {
            for c in open_indices {
                widths[c] = 2;
            }
        } else {
            let weights: Vec<f64> = open_indices
                .iter()
                .map(|&c| (natural_w[c].max(2) as f64).powf(0.7))
                .collect();
            let weight_sum: f64 = weights.iter().sum();
            let mut used = 0usize;
            for (&c, &wt) in open_indices.iter().zip(weights.iter()) {
                let share = ((rem_budget as f64) * wt / weight_sum).floor() as usize;
                let cw = share.clamp(2, natural_w[c].max(2));
                widths[c] = cw;
                used += cw;
            }
            let mut diff = rem_budget as isize - used as isize;
            if diff > 0 {
                let mut order = open_indices.clone();
                order.sort_by_key(|&c| std::cmp::Reverse(natural_w[c].saturating_sub(widths[c])));
                for c in order {
                    if diff <= 0 {
                        break;
                    }
                    let room = natural_w[c].max(2).saturating_sub(widths[c]);
                    if room > 0 {
                        let add = room.min(diff as usize);
                        widths[c] += add;
                        diff -= add as isize;
                    }
                }
            } else if diff < 0 {
                let mut order = open_indices;
                order.sort_by_key(|&c| std::cmp::Reverse(widths[c]));
                for c in order {
                    if diff >= 0 {
                        break;
                    }
                    let shrinkable = widths[c].saturating_sub(2);
                    if shrinkable > 0 {
                        let sub = shrinkable.min((-diff) as usize);
                        widths[c] -= sub;
                        diff += sub as isize;
                    }
                }
            }
        }
    }

    // Final hard guarantee that sum(widths) <= budget.
    let mut sum: usize = widths.iter().sum();
    if sum > budget {
        for c in (0..k).rev() {
            if sum <= budget {
                break;
            }
            let shrink = widths[c].saturating_sub(1).min(sum - budget);
            widths[c] -= shrink;
            sum -= shrink;
        }
    }
    widths
}

fn render_table_block(
    block_lines: &[String],
    w: u16,
    theme: &Theme,
    query_terms: &[String],
    hit_style: Style,
) -> Vec<Line<'static>> {
    let mut rows: Vec<TableRow> = Vec::with_capacity(block_lines.len());
    let mut num_cols = 0usize;
    let mut first_sep_idx: Option<usize> = None;

    for raw in block_lines {
        let cells = split_table_cells(raw);
        num_cols = num_cols.max(cells.len());
        if let Some(aligns) = parse_separator_row(&cells) {
            if first_sep_idx.is_none() {
                first_sep_idx = Some(rows.len());
            }
            rows.push(TableRow::Separator(aligns));
        } else {
            rows.push(TableRow::Cells(cells));
        }
    }

    if num_cols == 0 {
        return Vec::new();
    }

    let mut aligns = vec![CellAlign::Left; num_cols];
    for row in &rows {
        if let TableRow::Separator(row_aligns) = row {
            for (c, &a) in row_aligns.iter().enumerate() {
                aligns[c] = a;
            }
            break;
        }
    }

    let header_end = first_sep_idx.unwrap_or(0);
    let mut rendered_rows: Vec<Option<Vec<Vec<Span<'static>>>>> = Vec::with_capacity(rows.len());
    let mut natural_w = vec![1usize; num_cols];

    for (r_idx, row) in rows.iter().enumerate() {
        match row {
            TableRow::Separator(_) => rendered_rows.push(None),
            TableRow::Cells(cells) => {
                let base_style = if r_idx < header_end {
                    Style::new().add_modifier(Modifier::BOLD)
                } else {
                    Style::new()
                };
                let mut row_spans = Vec::with_capacity(num_cols);
                for (c, nat) in natural_w.iter_mut().enumerate().take(num_cols) {
                    let text = cells.get(c).map(String::as_str).unwrap_or("");
                    let spans = highlight_spans(
                        inline_spans(text, base_style, theme),
                        query_terms,
                        hit_style,
                    );
                    *nat = (*nat).max(spans_width(&spans));
                    row_spans.push(spans);
                }
                rendered_rows.push(Some(row_spans));
            }
        }
    }

    let w_usize = usize::from(w);
    let padded_overhead = 3 * num_cols + 3;
    let compact_overhead = num_cols + 3;
    let pad = if w_usize >= padded_overhead + 2 * num_cols {
        Some(1usize)
    } else if w_usize >= compact_overhead + 2 * num_cols {
        Some(0usize)
    } else {
        None
    };

    let Some(pad) = pad else {
        // Ultra-narrow pane fallback: join cells cleanly and wrap to fit.
        let mut out = Vec::new();
        for (r_idx, row) in rows.iter().enumerate() {
            if let TableRow::Separator(_) = row {
                let rule_len = w_usize.saturating_sub(2).max(2);
                out.push(Line::from(vec![
                    Span::raw("  ".to_string()),
                    Span::styled("─".repeat(rule_len), theme.border_style()),
                ]));
            } else if let Some(Some(row_spans)) = rendered_rows.get(r_idx) {
                let mut joined = Vec::new();
                let mut first = true;
                for cell in row_spans {
                    if cell.is_empty() {
                        continue;
                    }
                    if !first {
                        joined.push(Span::styled(" | ".to_string(), theme.border_style()));
                    }
                    joined.extend(cell.clone());
                    first = false;
                }
                out.extend(wrap_line(
                    vec![Span::raw("  ".to_string())],
                    vec![Span::raw("  ".to_string())],
                    joined,
                    w,
                    true,
                ));
            }
        }
        return out;
    };

    let overhead = if pad == 1 {
        padded_overhead
    } else {
        compact_overhead
    };
    let budget = w_usize.saturating_sub(overhead);
    let col_widths = allocate_table_widths(&natural_w, budget);
    let border = theme.border_style();

    let mut out: Vec<Line<'static>> = Vec::new();
    out.push(table_border_line("╭", "┬", "╮", &col_widths, pad, border));

    let mut last_was_sep = true;
    let total_rows = rendered_rows.len();
    for (r_idx, entry) in rendered_rows.into_iter().enumerate() {
        let Some(row_spans) = entry else {
            // Skip leading, trailing, or duplicate consecutive separator rows.
            if !last_was_sep && r_idx + 1 < total_rows {
                out.push(table_border_line("├", "┼", "┤", &col_widths, pad, border));
                last_was_sep = true;
            }
            continue;
        };

        let mut wrapped_cells: Vec<Vec<Line<'static>>> = Vec::with_capacity(num_cols);
        let mut row_h = 1usize;
        for (c, cell_spans) in row_spans.into_iter().enumerate() {
            let cw = col_widths[c].max(1);
            let lines = if cell_spans.is_empty() {
                vec![Line::raw("")]
            } else {
                wrap_line(Vec::new(), Vec::new(), cell_spans, cw as u16, true)
            };
            row_h = row_h.max(lines.len());
            wrapped_cells.push(lines);
        }

        for sub_idx in 0..row_h {
            let mut spans: Vec<Span<'static>> = Vec::new();
            spans.push(Span::raw("  ".to_string()));
            for (c, cell_lines) in wrapped_cells.iter().enumerate() {
                let cw = col_widths[c];
                spans.push(Span::styled("│".to_string(), border));
                if pad > 0 {
                    spans.push(Span::raw(" ".repeat(pad)));
                }
                let (clamped, used) = cell_lines
                    .get(sub_idx)
                    .map(|l| clamp_spans_to_width(&l.spans, cw))
                    .unwrap_or_else(|| (Vec::new(), 0));
                let slack = cw.saturating_sub(used);
                let (left_pad, right_pad) = match aligns[c] {
                    CellAlign::Left => (0, slack),
                    CellAlign::Right => (slack, 0),
                    CellAlign::Center => (slack / 2, slack - slack / 2),
                };
                if left_pad > 0 {
                    spans.push(Span::raw(" ".repeat(left_pad)));
                }
                spans.extend(clamped);
                if right_pad > 0 {
                    spans.push(Span::raw(" ".repeat(right_pad)));
                }
                if pad > 0 {
                    spans.push(Span::raw(" ".repeat(pad)));
                }
            }
            spans.push(Span::styled("│".to_string(), border));
            out.push(Line::from(spans));
        }
        last_was_sep = false;
    }

    out.push(table_border_line("╰", "┴", "╯", &col_widths, pad, border));
    out
}

fn parse_opening_fence(trimmed: &str) -> Option<(char, usize, String)> {
    let first = trimmed.chars().next()?;
    if first != '`' && first != '~' {
        return None;
    }
    let count = trimmed.chars().take_while(|&c| c == first).count();
    if count < 3 {
        return None;
    }
    let info = trimmed[count * first.len_utf8()..].trim();
    let lang = info
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    Some((first, count, lang))
}

fn is_closing_fence(trimmed: &str, ch: char, min_len: usize) -> bool {
    let count = trimmed.chars().take_while(|&c| c == ch).count();
    count >= min_len && trimmed[count * ch.len_utf8()..].trim().is_empty()
}

fn is_hr(trimmed: &str) -> bool {
    let mut marker = None;
    let mut count = 0usize;
    for ch in trimmed.chars() {
        if ch.is_whitespace() {
            continue;
        }
        if matches!(ch, '-' | '*' | '_') {
            if marker.is_none_or(|m| m == ch) {
                marker = Some(ch);
                count += 1;
            } else {
                return false;
            }
        } else {
            return false;
        }
    }
    count >= 3
}

fn parse_heading(trimmed: &str) -> Option<(usize, &str)> {
    let level = trimmed.bytes().take_while(|&b| b == b'#').count();
    if !(1..=6).contains(&level) {
        return None;
    }
    let rest = trimmed.get(level..)?;
    rest.strip_prefix(' ').map(|text| (level, text.trim_end()))
}

fn parse_blockquote(trimmed: &str) -> Option<(usize, &str)> {
    if !trimmed.starts_with('>') {
        return None;
    }
    let mut rest = trimmed;
    let mut depth = 0usize;
    while let Some(after) = rest.strip_prefix('>') {
        depth += 1;
        rest = after.strip_prefix(' ').unwrap_or(after);
    }
    Some((depth, rest))
}

fn is_table_line(trimmed: &str) -> bool {
    (trimmed.starts_with('|') && trimmed.ends_with('|') && trimmed.len() >= 3)
        || (trimmed.matches('|').count() >= 2 && trimmed.contains(" | "))
}

fn is_table_separator(trimmed: &str) -> bool {
    let mut has_dash = false;
    for ch in trimmed.chars() {
        if ch == '-' {
            has_dash = true;
        } else if !matches!(ch, '|' | ':' | ' ' | '\t') {
            return false;
        }
    }
    has_dash && trimmed.contains('|')
}

fn parse_list_item<'a>(line: &'a str, theme: &Theme) -> Option<(usize, String, Style, &'a str)> {
    let indent = line.bytes().take_while(|&b| b == b' ').count();
    let rest = line.get(indent..)?;
    let accent = theme.accent_style().add_modifier(Modifier::BOLD);

    // Task checkboxes: - [x] / - [ ] / * [x] / * [ ]
    for prefix in ["- ", "* ", "+ "] {
        if let Some(after) = rest.strip_prefix(prefix) {
            if let Some(body) = after
                .strip_prefix("[x] ")
                .or_else(|| after.strip_prefix("[X] "))
            {
                return Some((
                    indent,
                    "☑ ".to_string(),
                    rgb_fg(theme.user()).add_modifier(Modifier::BOLD),
                    body,
                ));
            }
            if let Some(body) = after.strip_prefix("[ ] ") {
                return Some((indent, "☐ ".to_string(), theme.muted_style(), body));
            }
            let bullet = if indent >= 2 { "◦ " } else { "• " };
            return Some((indent, bullet.to_string(), accent, after));
        }
    }

    // Ordered list: 1. / 1)
    let digits = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits > 0 && digits <= 5 {
        let after_num = rest.get(digits..)?;
        if let Some(body) = after_num.strip_prefix(". ") {
            return Some((indent, format!("{}. ", &rest[..digits]), accent, body));
        }
        if let Some(body) = after_num.strip_prefix(") ") {
            return Some((indent, format!("{}) ", &rest[..digits]), accent, body));
        }
    }
    None
}

#[derive(Default)]
struct NoClose {
    backtick_mask: u64,
    link: bool,
    triple_star: bool,
    double_star: bool,
    double_under: bool,
    tilde: bool,
    star: bool,
    under: bool,
}

/// Parses a Markdown link `[label](url)` allowing one level of balanced parentheses in `url`.
/// Returns `(label, total_consumed_bytes)`.
fn parse_link(rest: &str) -> Option<(&str, usize)> {
    let body = rest.strip_prefix('[')?;
    let mut close_bracket = None;
    for (idx, ch) in body.char_indices() {
        if matches!(ch, '[' | '\n') {
            return None;
        }
        if ch == ']' {
            close_bracket = Some(idx);
            break;
        }
    }
    let mid = close_bracket?;
    if mid == 0 {
        return None;
    }
    let after_open_paren = body.get(mid + 1..)?.strip_prefix('(')?;
    let mut depth = 0u8;
    let mut url_end = None;
    for (idx, ch) in after_open_paren.char_indices() {
        if ch.is_whitespace() {
            return None;
        }
        if ch == '(' {
            if depth >= 1 {
                return None;
            }
            depth += 1;
        } else if ch == ')' {
            if depth == 0 {
                url_end = Some(idx);
                break;
            }
            depth -= 1;
        }
    }
    let end = url_end?;
    if end == 0 {
        return None;
    }
    let label = &body[..mid];
    let consumed = 1 + mid + 2 + end + 1;
    Some((label, consumed))
}

/// Single-pass UTF-8-safe linear-time inline Markdown parser.
pub(super) fn inline_spans(text: &str, base: Style, theme: &Theme) -> Vec<Span<'static>> {
    let mut out: Vec<Span<'static>> = Vec::new();
    let mut plain = String::new();
    let mut i = 0usize;
    let mut no_close = NoClose::default();

    let flush = |out: &mut Vec<Span<'static>>, buf: &mut String| {
        if !buf.is_empty() {
            push_span(out, std::mem::take(buf), base);
        }
    };

    let inline_code_style = if base.bg.is_none() {
        base.patch(theme.style_on_pill(theme.code()))
    } else {
        base.patch(rgb_fg(theme.code()))
    };

    while i < text.len() {
        let rest = &text[i..];

        // Inline code: `...` (or ``...``); advance by full run length when unclosed.
        if rest.starts_with('`') {
            let ticks = rest.bytes().take_while(|&b| b == b'`').count();
            let bit = 1u64 << ticks.min(63);
            if no_close.backtick_mask & bit == 0 {
                let delim = &rest[..ticks];
                if let Some(close) = rest[ticks..].find(delim) {
                    let code = &rest[ticks..ticks + close];
                    flush(&mut out, &mut plain);
                    push_span(&mut out, code.to_string(), inline_code_style);
                    i += ticks + close + ticks;
                    continue;
                }
                if ticks < 63 {
                    no_close.backtick_mask |= bit;
                }
            }
            plain.push_str(&rest[..ticks]);
            i += ticks;
            continue;
        }

        // Link: [label](url) with no nested brackets in label and 1-level balanced parens in URL.
        if rest.starts_with('[') && !no_close.link {
            if let Some((label, consumed)) = parse_link(rest) {
                flush(&mut out, &mut plain);
                let link_style = base
                    .patch(rgb_fg(theme.folder()))
                    .add_modifier(Modifier::UNDERLINED);
                push_span(&mut out, label.to_string(), link_style);
                i += consumed;
                continue;
            }
            if !rest[1..].contains("](") {
                no_close.link = true;
            }
        }

        // Bold + italic: ***...***
        if rest.starts_with("***") && !no_close.triple_star {
            if let Some(close) = find_closing(rest, 3, "***", false, false)
                && close > 0
            {
                let inner = &rest[3..3 + close];
                flush(&mut out, &mut plain);
                for s in inline_spans(
                    inner,
                    base.add_modifier(Modifier::BOLD | Modifier::ITALIC),
                    theme,
                ) {
                    push_span(&mut out, s.content.into_owned(), s.style);
                }
                i += 3 + close + 3;
                continue;
            }
            no_close.triple_star = true;
        }

        // Bold: **...**
        if rest.starts_with("**") && !no_close.double_star {
            if let Some(close) = find_closing(rest, 2, "**", false, false)
                && close > 0
            {
                let inner = &rest[2..2 + close];
                flush(&mut out, &mut plain);
                for s in inline_spans(inner, base.add_modifier(Modifier::BOLD), theme) {
                    push_span(&mut out, s.content.into_owned(), s.style);
                }
                i += 2 + close + 2;
                continue;
            }
            no_close.double_star = true;
        }

        // Bold: __...__ (word boundaries only)
        if rest.starts_with("__") && !no_close.double_under && is_left_boundary(text, i) {
            if let Some(close) = find_closing(rest, 2, "__", true, false)
                && close > 0
            {
                let inner = &rest[2..2 + close];
                flush(&mut out, &mut plain);
                for s in inline_spans(inner, base.add_modifier(Modifier::BOLD), theme) {
                    push_span(&mut out, s.content.into_owned(), s.style);
                }
                i += 2 + close + 2;
                continue;
            }
            if !rest[2..].contains("__") {
                no_close.double_under = true;
            }
        }

        // Strikethrough: ~~...~~
        if rest.starts_with("~~") && !no_close.tilde {
            if let Some(close) = find_closing(rest, 2, "~~", false, false)
                && close > 0
            {
                let inner = &rest[2..2 + close];
                flush(&mut out, &mut plain);
                let strike = base
                    .patch(theme.muted_style())
                    .add_modifier(Modifier::CROSSED_OUT);
                push_span(&mut out, inner.to_string(), strike);
                i += 2 + close + 2;
                continue;
            }
            no_close.tilde = true;
        }

        // Italic: *...* (supports `*2 * 3*` via disallow_preceding_ws).
        if rest.starts_with('*')
            && !rest.starts_with("**")
            && !no_close.star
            && rest[1..].chars().next().is_some_and(|c| !c.is_whitespace())
        {
            if let Some(close) = find_closing(rest, 1, "*", false, true)
                && close > 0
            {
                let inner = &rest[1..1 + close];
                flush(&mut out, &mut plain);
                for s in inline_spans(inner, base.add_modifier(Modifier::ITALIC), theme) {
                    push_span(&mut out, s.content.into_owned(), s.style);
                }
                i += 1 + close + 1;
                continue;
            }
            no_close.star = true;
        }

        // Italic: _..._ (word boundaries only so snake_case stays untouched)
        if rest.starts_with('_')
            && !rest.starts_with("__")
            && !no_close.under
            && is_left_boundary(text, i)
            && rest[1..].chars().next().is_some_and(|c| !c.is_whitespace())
        {
            if let Some(close) = find_closing(rest, 1, "_", true, true)
                && close > 0
            {
                let inner = &rest[1..1 + close];
                flush(&mut out, &mut plain);
                for s in inline_spans(inner, base.add_modifier(Modifier::ITALIC), theme) {
                    push_span(&mut out, s.content.into_owned(), s.style);
                }
                i += 1 + close + 1;
                continue;
            }
            if !rest[1..].contains('_') {
                no_close.under = true;
            }
        }

        if let Some(ch) = rest.chars().next() {
            plain.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    flush(&mut out, &mut plain);
    out
}

fn is_left_boundary(text: &str, idx: usize) -> bool {
    text[..idx]
        .chars()
        .next_back()
        .is_none_or(|c| !c.is_alphanumeric())
}

fn find_closing(
    rest: &str,
    open_len: usize,
    delim: &str,
    word_boundary: bool,
    disallow_preceding_ws: bool,
) -> Option<usize> {
    let body = rest.get(open_len..)?;
    let mut from = 0usize;
    while from < body.len() {
        let rel = body[from..].find(delim)?;
        let pos = from + rel;
        let after_idx = pos + delim.len();
        let left_ok = !disallow_preceding_ws
            || body[..pos]
                .chars()
                .next_back()
                .is_some_and(|c| !c.is_whitespace());
        let right_ok = !word_boundary
            || body[after_idx..]
                .chars()
                .next()
                .is_none_or(|c| !c.is_alphanumeric());
        if left_ok && right_ok {
            return Some(pos);
        }
        from = after_idx;
    }
    None
}

fn push_span(out: &mut Vec<Span<'static>>, text: String, style: Style) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = out.last_mut()
        && last.style == style
    {
        last.content.to_mut().push_str(&text);
    } else {
        out.push(Span::styled(text, style));
    }
}

/// Lightweight single-pass code tokenizer that preserves every character verbatim.
pub(super) fn code_spans(line: &str, lang: &str, theme: &Theme) -> Vec<Span<'static>> {
    let comment_style = theme.muted_style().add_modifier(Modifier::ITALIC);
    let string_style = rgb_fg(theme.user());
    let literal_style = rgb_fg(theme.accent());
    let keyword_style = rgb_fg(theme.code()).add_modifier(Modifier::BOLD);
    let punct_style = theme.muted_style();
    let hash_comments = matches!(
        lang,
        "py" | "python"
            | "sh"
            | "bash"
            | "zsh"
            | "fish"
            | "toml"
            | "yaml"
            | "yml"
            | "ps1"
            | "powershell"
            | "rb"
            | "ruby"
    );

    let mut spans = Vec::new();
    let mut idx = 0usize;
    while idx < line.len() {
        let rest = &line[idx..];
        if rest.starts_with("//") || (hash_comments && rest.starts_with('#')) {
            push_span(&mut spans, rest.to_string(), comment_style);
            break;
        }
        let Some(ch) = rest.chars().next() else {
            break;
        };
        if matches!(ch, '"' | '\'' | '`') {
            let end = string_end(rest, ch);
            push_span(&mut spans, rest[..end].to_string(), string_style);
            idx += end;
        } else if ch.is_ascii_digit() {
            let end = take_while_len(rest, |c| {
                c.is_ascii_alphanumeric() || matches!(c, '.' | '_')
            });
            push_span(&mut spans, rest[..end].to_string(), literal_style);
            idx += end;
        } else if ch == '_' || ch.is_ascii_alphabetic() {
            let end = take_while_len(rest, |c| c == '_' || c.is_ascii_alphanumeric());
            let word = &rest[..end];
            let style = if is_keyword(word) {
                keyword_style
            } else if is_literal(word) {
                literal_style
            } else {
                Style::new()
            };
            push_span(&mut spans, word.to_string(), style);
            idx += end;
        } else {
            let len = ch.len_utf8();
            let style = if ch.is_whitespace() {
                Style::new()
            } else {
                punct_style
            };
            push_span(&mut spans, ch.to_string(), style);
            idx += len;
        }
    }
    spans
}

fn string_end(s: &str, quote: char) -> usize {
    let mut escaped = false;
    for (idx, ch) in s.char_indices().skip(1) {
        if escaped {
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == quote {
            return idx + ch.len_utf8();
        }
    }
    s.len()
}

fn take_while_len(s: &str, mut pred: impl FnMut(char) -> bool) -> usize {
    s.char_indices()
        .find_map(|(idx, ch)| (!pred(ch)).then_some(idx))
        .unwrap_or(s.len())
}

fn is_keyword(word: &str) -> bool {
    matches!(
        word,
        "as" | "async"
            | "await"
            | "break"
            | "case"
            | "catch"
            | "class"
            | "const"
            | "continue"
            | "def"
            | "do"
            | "else"
            | "enum"
            | "except"
            | "export"
            | "finally"
            | "fn"
            | "for"
            | "from"
            | "function"
            | "if"
            | "impl"
            | "import"
            | "in"
            | "interface"
            | "let"
            | "loop"
            | "match"
            | "mod"
            | "move"
            | "mut"
            | "pub"
            | "return"
            | "self"
            | "static"
            | "struct"
            | "then"
            | "trait"
            | "try"
            | "type"
            | "use"
            | "var"
            | "where"
            | "while"
            | "with"
            | "yield"
    )
}

fn is_literal(word: &str) -> bool {
    matches!(
        word,
        "true" | "false" | "null" | "None" | "Some" | "Ok" | "Err" | "True" | "False"
    )
}

/// Applies UTF-8-safe case-insensitive query highlighting over styled spans.
pub(super) fn highlight_spans(
    spans: Vec<Span<'static>>,
    terms: &[String],
    hit: Style,
) -> Vec<Span<'static>> {
    if terms.iter().all(String::is_empty) {
        return spans;
    }
    let mut out = Vec::with_capacity(spans.len());
    for span in spans {
        out.extend(super::list::highlight_terms(
            span.content.as_ref(),
            terms,
            span.style,
            span.style.patch(hit),
        ));
    }
    out
}

/// Wraps styled spans to `max_width` cells with separate first-line and continuation prefixes.
pub(super) fn wrap_line(
    first_prefix: Vec<Span<'static>>,
    cont_prefix: Vec<Span<'static>>,
    content: Vec<Span<'static>>,
    max_width: u16,
    trim_wrap_ws: bool,
) -> Vec<Line<'static>> {
    let limit = usize::from(max_width.max(4));
    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut cur: Vec<Span<'static>> = first_prefix;
    let first_w: usize = spans_width(&cur);
    let mut cur_w: usize = first_w;
    let cont_w = spans_width(&cont_prefix);
    let mut has_content = false;

    // Flatten spans into grapheme clusters while merging adjacent equal styles on emit.
    let push_grapheme = |cur: &mut Vec<Span<'static>>, g: &str, style: Style| {
        if let Some(last) = cur.last_mut()
            && last.style == style
        {
            last.content.to_mut().push_str(g);
        } else {
            cur.push(Span::styled(g.to_string(), style));
        }
    };

    // Collect grapheme clusters for word-aware wrapping without splitting ZWJ/VS16/combining marks.
    let mut atoms: Vec<(&str, Style, usize)> = Vec::new();
    for span in &content {
        let style = span.style;
        for g in graphemes(span.content.as_ref()) {
            atoms.push((g, style, width(g)));
        }
    }

    let is_ws = |g: &str| g.chars().all(char::is_whitespace);

    let mut i = 0usize;
    while i < atoms.len() {
        let (g, style, cw) = atoms[i];
        if cur_w + cw <= limit || !has_content {
            push_grapheme(&mut cur, g, style);
            cur_w += cw;
            has_content = true;
            i += 1;
            continue;
        }
        // Try breaking backward at the last whitespace on the current line (prose only).
        let active_prefix_w = if lines.is_empty() { first_w } else { cont_w };
        if trim_wrap_ws
            && !is_ws(g)
            && let Some(back) = find_last_space_split(&cur, cur_w.saturating_sub(active_prefix_w))
        {
            let tail = take_tail_graphemes(&mut cur, back);
            lines.push(Line::from(cur));
            cur = cont_prefix.clone();
            cur_w = cont_w;
            has_content = false;
            for (tg, ts, tw) in tail {
                if !has_content && is_ws(&tg) {
                    continue;
                }
                push_grapheme(&mut cur, &tg, ts);
                cur_w += tw;
                has_content = true;
            }
            if cur_w + cw <= limit {
                push_grapheme(&mut cur, g, style);
                cur_w += cw;
                has_content = true;
                i += 1;
                continue;
            }
        }
        if has_content {
            lines.push(Line::from(cur));
            cur = cont_prefix.clone();
            cur_w = cont_w;
            has_content = false;
            if trim_wrap_ws && is_ws(g) {
                i += 1;
                continue;
            }
        }
        push_grapheme(&mut cur, g, style);
        cur_w += cw;
        has_content = true;
        i += 1;
    }

    lines.push(Line::from(cur));
    lines
}

fn spans_width(spans: &[Span<'_>]) -> usize {
    spans.iter().map(|s| width(s.content.as_ref())).sum()
}

/// Returns how many trailing graphemes follow the last whitespace inside the content portion,
/// requiring at least one non-whitespace content grapheme to remain on the current line.
fn find_last_space_split(cur: &[Span<'_>], max_content_cells: usize) -> Option<usize> {
    if max_content_cells == 0 {
        return None;
    }
    let mut graphemes_out: Vec<(&str, usize)> = Vec::new();
    for span in cur {
        for g in graphemes(span.content.as_ref()) {
            graphemes_out.push((g, width(g)));
        }
    }
    let mut content_cells = 0usize;
    let mut content_start = graphemes_out.len();
    for (idx, &(_, gw)) in graphemes_out.iter().enumerate().rev() {
        if content_cells + gw > max_content_cells {
            break;
        }
        content_cells += gw;
        content_start = idx;
    }
    let content = &graphemes_out[content_start..];
    for (trailing, (idx, &(g, _))) in content.iter().enumerate().rev().enumerate() {
        if g.chars().all(char::is_whitespace) {
            let has_left_text = content[..idx]
                .iter()
                .any(|(lg, _)| !lg.chars().all(char::is_whitespace));
            return (has_left_text && trailing > 0 && trailing < 24).then_some(trailing);
        }
    }
    None
}

fn take_tail_graphemes(cur: &mut Vec<Span<'static>>, count: usize) -> Vec<(String, Style, usize)> {
    let mut tail = Vec::with_capacity(count);
    let mut left = count;
    while left > 0 {
        let Some(last) = cur.last_mut() else {
            break;
        };
        let style = last.style;
        let last_range = grapheme_indices(last.content.as_ref())
            .next_back()
            .map(|(idx, g)| (idx, g.to_string()));
        let Some((idx, g)) = last_range else {
            cur.pop();
            continue;
        };
        let gw = width(&g);
        last.content.to_mut().truncate(idx);
        if last.content.is_empty() {
            cur.pop();
        }
        tail.push((g, style, gw));
        left -= 1;
    }
    tail.reverse();
    tail
}

fn rgb_fg(color: Option<Rgb>) -> Style {
    color.map_or_else(Style::new, |Rgb(r, g, b)| {
        Style::new().fg(Color::Rgb(r, g, b))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sessiontower_core::state::Background;

    fn lines_text(lines: &[Line<'_>]) -> String {
        lines
            .iter()
            .map(|l| {
                l.spans
                    .iter()
                    .map(|s| s.content.as_ref())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn renders_headings_inline_styles_links_tasks_and_keeps_snake_case() {
        let theme = Theme::for_background(Some(Background::Rgb([36, 39, 58])));
        let turn = Turn {
            role: Role::Assistant,
            at: None,
            text: "# Main Title\n\nCheck **bold**, *italic*, `code_id`, snake_case_var, and [Docs](https://example.com).\n- [x] Done task\n- [ ] Open task\n| a | b |\n|---|---|\n| 1 | 2 |\n```rust\nfn fix() { let s = \"ok\"; }\n```".into(),
        };
        let lines = render_turn_lines(&turn, &theme, &[], 60);
        let text = lines_text(&lines);
        assert!(text.contains("Main Title"), "{text}");
        assert!(!text.contains("# Main"), "{text}");
        assert!(
            text.contains("bold") && !text.contains("**bold**"),
            "{text}"
        );
        assert!(
            text.contains("italic") && !text.contains("*italic*"),
            "{text}"
        );
        assert!(
            text.contains("code_id") && !text.contains("`code_id`"),
            "{text}"
        );
        assert!(text.contains("snake_case_var"), "{text}");
        assert!(
            text.contains("Docs") && !text.contains("https://example.com"),
            "{text}"
        );
        assert!(text.contains("☑ Done task"), "{text}");
        assert!(text.contains("☐ Open task"), "{text}");
        assert!(text.contains("fn fix() { let s = \"ok\"; }"), "{text}");
        assert!(text.contains("╭─ rust"), "{text}");

        let fn_span = lines
            .iter()
            .flat_map(|l| l.spans.iter())
            .find(|s| s.content.as_ref() == "fn")
            .expect("fn keyword span");
        assert!(fn_span.style.add_modifier.contains(Modifier::BOLD));
    }

    #[test]
    fn wraps_korean_lines_with_hanging_prefix_and_highlights_terms() {
        let theme = Theme::for_background(Some(Background::Dark));
        let turn = Turn {
            role: Role::Assistant,
            at: None,
            text: "- 한글 문장을 좁은 폭에서 깔끔하게 줄바꿈하고 로그인 키워드를 강조합니다".into(),
        };
        let lines = render_turn_lines(&turn, &theme, &["로그인".into()], 28);
        assert!(
            lines.len() >= 2,
            "expected wrapping: {}",
            lines_text(&lines)
        );
        let text = lines_text(&lines);
        assert!(text.contains("• 한글"), "{text}");
        assert!(text.contains("로그인"), "{text}");
        let hit = lines
            .iter()
            .flat_map(|l| l.spans.iter())
            .find(|s| s.content.as_ref() == "로그인")
            .expect("highlighted term");
        assert!(hit.style.add_modifier.contains(Modifier::BOLD));
    }

    #[test]
    fn italic_math_balanced_links_unclosed_delims_graphemes_and_merged_code_spans() {
        let theme = Theme::for_background(Some(Background::Dark));

        // `*2 * 3*` stays italic with inner spaces around `*`.
        let math_spans = inline_spans("*2 * 3*", Style::new(), &theme);
        assert_eq!(math_spans.len(), 1);
        assert_eq!(math_spans[0].content.as_ref(), "2 * 3");
        assert!(math_spans[0].style.add_modifier.contains(Modifier::ITALIC));

        // Link allows one level of balanced parentheses in URL and rejects brackets in label.
        let link_spans = inline_spans(
            "[Rust](https://en.wikipedia.org/wiki/Rust_(lang)) and [a[b]](https://x)",
            Style::new(),
            &theme,
        );
        let text: String = link_spans.iter().map(|s| s.content.as_ref()).collect();
        assert!(
            text.contains("Rust") && !text.contains("wikipedia"),
            "{text}"
        );
        assert!(text.contains("[a[b]](https://x)"), "{text}");

        // Unclosed delimiters remain literal and linear-time.
        let hostile = format!(
            "{} {} {}",
            "`".repeat(200),
            "*".repeat(200),
            "_".repeat(200)
        );
        let hostile_spans = inline_spans(&hostile, Style::new(), &theme);
        let hostile_text: String = hostile_spans.iter().map(|s| s.content.as_ref()).collect();
        assert!(hostile_text.contains('`'));

        // ZWJ emoji and VS16 heart wrap cleanly without splitting clusters.
        let family = "👨‍👩‍👧";
        let wrapped = wrap_line(
            Vec::new(),
            Vec::new(),
            vec![Span::raw(format!("{family} ❤️ {family} {family}"))],
            6,
            true,
        );
        for line in &wrapped {
            let s: String = line.spans.iter().map(|sp| sp.content.as_ref()).collect();
            for g in graphemes(&s) {
                assert!(g == family || g == "❤️" || g == " ", "split cluster: {g:?}");
            }
        }

        // Adjacent equal-style code spans are merged.
        let code = code_spans("let a = foo + bar;   // comment", "rust", &theme);
        assert!(code.len() < 12, "expected merged spans, got {}", code.len());
    }

    #[test]
    fn renders_aligned_box_grid_tables_with_korean_empty_headers_and_wrapping() {
        let theme = Theme::for_background(Some(Background::Rgb([36, 39, 58])));
        let turn = Turn {
            role: Role::Assistant,
            at: None,
            text: "\
| | 순수 재귀 | 메모이제이션 |
| :--- | :---: | ---: |
| 상태 | **모든 노드** | `a | b` |
| 설명 | 매우 긴 한글 설명 문장을 좁은 폭에서 셀 내부 줄바꿈으로 정렬합니다 | 42 |
"
            .into(),
        };
        let lines = render_turn_lines(&turn, &theme, &[], 56);
        let row_strs: Vec<String> = lines
            .iter()
            .map(|l| {
                l.spans
                    .iter()
                    .map(|s| s.content.as_ref())
                    .collect::<String>()
            })
            .collect();
        assert!(row_strs.len() >= 6, "{}", row_strs.join("\n"));
        assert!(
            row_strs[0].contains('╭') && row_strs[0].contains('┬') && row_strs[0].contains('╮')
        );
        assert!(row_strs.last().unwrap().contains('╰') && row_strs.last().unwrap().contains('┴'));
        assert!(
            row_strs
                .iter()
                .any(|r| r.contains('├') && r.contains('┼') && r.contains('┤'))
        );
        // Pipe inside inline code stays inside the cell rather than creating an extra column.
        assert!(row_strs.iter().any(|r| r.contains("a | b")));
        // Every table row has identical total display width and identical column separator positions.
        let expected_w = width(&row_strs[0]);
        assert!(expected_w <= 56, "table overflowed width: {expected_w}");
        let sep_positions = |s: &str| -> Vec<usize> {
            let mut col = 0usize;
            let mut pos = Vec::new();
            for g in graphemes(s) {
                if matches!(g, "╭" | "┬" | "╮" | "├" | "┼" | "┤" | "╰" | "┴" | "╯" | "│")
                {
                    pos.push(col);
                }
                col += width(g);
            }
            pos
        };
        let expected_cols = sep_positions(&row_strs[0]);
        assert_eq!(
            expected_cols.len(),
            4,
            "expected 3 columns (4 borders): {expected_cols:?}"
        );
        for r in &row_strs {
            assert_eq!(
                width(r),
                expected_w,
                "row width mismatch:\n{}",
                row_strs.join("\n")
            );
            assert_eq!(
                sep_positions(r),
                expected_cols,
                "column divider misalignment:\n{}",
                row_strs.join("\n")
            );
        }
    }

    #[test]
    fn renders_closed_four_sided_code_boxes_full_width_rules_and_tabs() {
        let theme = Theme::for_background(Some(Background::Dark));
        let turn = Turn {
            role: Role::Assistant,
            at: None,
            text: "\
---
```rust
fn check() {
\tlet msg = \"한글 주석과 매우 긴 코드 줄이 오른쪽 테두리를 넘지 않고 깔끔하게 줄바꿈되는지 확인합니다\";
}
```
┌───────┐
│ *raw* │
└───────┘
"
            .into(),
        };
        let max_w: u16 = 64;
        let lines = render_turn_lines(&turn, &theme, &[], max_w);
        let row_strs: Vec<String> = lines
            .iter()
            .map(|l| {
                l.spans
                    .iter()
                    .map(|s| s.content.as_ref())
                    .collect::<String>()
            })
            .collect();
        // Horizontal rule spans full content width (not clamped to 48).
        assert_eq!(width(&row_strs[0]), usize::from(max_w));
        // Code box spans from row 1 through its closing `╰...╯` row.
        let code_end = row_strs
            .iter()
            .position(|r| r.contains('╰') && r.contains('╯'))
            .expect("closing code box row");
        assert!(row_strs[1].contains("╭─ rust") && row_strs[1].ends_with('╮'));
        for r in &row_strs[1..=code_end] {
            assert_eq!(
                width(r),
                usize::from(max_w),
                "code box width mismatch:\n{}",
                row_strs.join("\n")
            );
        }
        // Tab expanded to 4 spaces.
        assert!(
            row_strs[2..code_end]
                .iter()
                .any(|r| r.contains("    let msg"))
        );
        // Unfenced box-drawing lines preserve `*raw*` verbatim.
        assert!(row_strs.iter().any(|r| r.contains("│ *raw* │")));
    }
}
