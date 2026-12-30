use super::app::{App, Focus};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
};
use sessiontower_core::{
    config::{Action, KeySpec},
    i18n::I18n,
    model::{AgentId, ListScope, Rgb, UNTITLED},
    state::now_ms,
    text::{fit, grapheme_indices, terminal_line, truncate, width},
};
use std::path::Path;

/// Renders the full list screen (search box, agent filter bar, sessions list, footer)
/// and returns the preview area when the preview pane is visible.
pub(super) fn render_screen(frame: &mut Frame, app: &mut App<'_>, area: Rect) -> Option<Rect> {
    app.layout_rects.clear();
    if area.is_empty() {
        return None;
    }
    if area.height < 12 || area.width < 36 {
        render_compact(frame, app, area);
        return None;
    }
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(1),
            Constraint::Min(4),
            Constraint::Length(1),
        ])
        .split(area);

    let (list_area, preview_area) = app.preview_areas(chunks[2]);
    app.layout_rects.search_box = Some(chunks[0]);
    app.layout_rects.list_panel = Some(list_area);
    app.layout_rects.preview = preview_area;
    let modal_open = app.picker.is_some();

    draw_search_box(frame, app, chunks[0], modal_open);
    draw_filter_bar(frame, app, chunks[1]);
    draw_list_panel(frame, app, list_area);
    draw_footer(frame, app, chunks[3]);

    preview_area
}

fn render_compact(frame: &mut Frame, app: &mut App<'_>, area: Rect) {
    let lang = &app.lang;
    let scope = match &app.scope {
        ListScope::All => lang.t("tui-scope-all"),
        ListScope::CurrentFolder(path) => lang.t_args(
            "tui-scope-here",
            &[("folder", pretty_folder(path, &app.ctx.env.home, 20).into())],
        ),
    };
    put(
        frame,
        area,
        0,
        Line::raw(truncate(&scope, area.width.into()))
            .style(Style::new().add_modifier(Modifier::BOLD)),
    );
    if area.height == 1 {
        return;
    }
    let filter = format!("> {}", app.filter);
    put(
        frame,
        area,
        1,
        Line::raw(truncate(&filter, area.width.into())),
    );
    let bottom = if area.height >= 4 {
        area.height - 1
    } else {
        area.height
    };
    if area.height >= 4 {
        draw_footer(
            frame,
            app,
            Rect::new(area.x, area.y + bottom, area.width, 1),
        );
    }
    if bottom <= 2 {
        app.page = 1;
        return;
    }
    let rows_rect = Rect::new(area.x, area.y + 2, area.width, bottom - 2);
    app.layout_rects.list_rows = rows_rect;
    draw_rows(frame, app, rows_rect);
    let cursor_x = area.x
        + (2 + width(&tail_fit(
            &app.filter,
            usize::from(area.width).saturating_sub(3),
        )))
        .min(usize::from(area.width.saturating_sub(1))) as u16;
    if app.picker.is_none() && area.width > 2 {
        frame.set_cursor_position((cursor_x, area.y + 1));
    }
}

fn draw_search_box(frame: &mut Frame, app: &mut App<'_>, area: Rect, modal_open: bool) {
    let lang = &app.lang;
    let theme = &app.theme;
    let list_focused = app.focus == Focus::List && !modal_open;
    let border_style = if !list_focused {
        theme.border_style()
    } else if !app.filter.is_empty() {
        theme.accent_style()
    } else {
        theme.border_style()
    };
    let title = format!(" {} ", lang.t("tui-search-title"));
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(border_style)
        .title(Span::styled(
            title,
            if list_focused {
                theme.accent_style().add_modifier(Modifier::BOLD)
            } else {
                theme.muted_style()
            },
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.is_empty() {
        return;
    }

    let total_w = usize::from(inner.width);
    let prompt_str = " ❯ ";
    let prompt_w = width(prompt_str);
    let lang_badge = format!(" {} ", lang.t("tui-lang-badge"));
    let lang_w = width(&lang_badge);
    let count_str = if app.rows.is_empty() {
        " 0/0 ".to_string()
    } else {
        format!(" {}/{} ", app.selected + 1, app.rows.len())
    };
    let refresh_str = if app.refreshing() {
        format!(" ↻ {} ", lang.t("tui-refreshing"))
    } else {
        String::new()
    };

    // Reserve at least 14 cells for the query field before showing right-side metadata.
    let min_query = 14usize;
    let mut right_spans: Vec<Span<'static>> = Vec::new();
    let mut right_w = 0usize;
    if !refresh_str.is_empty()
        && prompt_w + min_query + width(&count_str) + width(&refresh_str) + lang_w < total_w
    {
        let rw = width(&refresh_str);
        right_spans.push(Span::styled(refresh_str, theme.accent_style()));
        right_w += rw;
    }
    if prompt_w + min_query + right_w + width(&count_str) + lang_w < total_w {
        let cw = width(&count_str);
        right_spans.push(Span::styled(count_str, theme.muted_style()));
        right_w += cw;
    }
    let show_lang = prompt_w + min_query + right_w + lang_w < total_w;
    if show_lang {
        right_spans.push(Span::raw(" "));
        right_w += 1;
        let badge_style = if theme.pill_bg().is_some() {
            theme
                .style_on_pill(theme.accent())
                .add_modifier(Modifier::BOLD)
        } else {
            Style::new().add_modifier(Modifier::BOLD)
        };
        right_spans.push(Span::styled(lang_badge, badge_style));
        right_w += lang_w;
    }

    let input_w = total_w.saturating_sub(prompt_w + right_w);
    let prompt_style = if list_focused {
        theme.accent_style().add_modifier(Modifier::BOLD)
    } else {
        theme.muted_style()
    };
    let mut left_spans = vec![Span::styled(prompt_str.to_string(), prompt_style)];

    let mut cursor_offset = 0usize;
    if app.filter.is_empty() {
        if input_w > 0 {
            let ph = truncate(&lang.t("tui-search-placeholder"), input_w);
            left_spans.push(Span::styled(
                ph,
                theme.muted_style().add_modifier(Modifier::ITALIC),
            ));
        }
    } else {
        let visible = tail_fit(&app.filter, input_w.saturating_sub(1));
        cursor_offset = width(&visible);
        left_spans.extend(styled_query_spans(&visible, theme));
    }

    let left_rect = Rect::new(
        inner.x,
        inner.y,
        input_w.saturating_add(prompt_w).min(total_w) as u16,
        1,
    );
    frame.render_widget(Paragraph::new(Line::from(left_spans)), left_rect);

    if right_w > 0 {
        let rx = inner.x + inner.width.saturating_sub(right_w as u16);
        let right_rect = Rect::new(rx, inner.y, right_w.min(total_w) as u16, 1);
        frame.render_widget(Paragraph::new(Line::from(right_spans)), right_rect);
        if show_lang {
            let lx = inner.x + inner.width.saturating_sub(lang_w as u16);
            app.layout_rects.lang_pill = Some(Rect::new(lx, inner.y, lang_w as u16, 1));
        }
    }

    if list_focused {
        let cursor_x = inner.x + (prompt_w + cursor_offset).min(total_w.saturating_sub(1)) as u16;
        if cursor_x < inner.right() {
            frame.set_cursor_position((cursor_x, inner.y));
        }
    }
}

fn styled_query_spans(query: &str, theme: &super::theme::Theme) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    let folder_style = rgb_fg(theme.folder()).add_modifier(Modifier::BOLD);
    let agent_style = theme.accent_style().add_modifier(Modifier::BOLD);
    let plain_style = Style::new().add_modifier(Modifier::BOLD);

    for chunk in query.split_inclusive(char::is_whitespace) {
        let token_len = chunk.trim_end_matches(char::is_whitespace).len();
        let (token, ws) = chunk.split_at(token_len);
        if !token.is_empty() {
            let style = if token
                .get(..4)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("dir:"))
            {
                folder_style
            } else if token
                .get(..6)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("agent:"))
            {
                agent_style
            } else {
                plain_style
            };
            spans.push(Span::styled(token.to_string(), style));
        }
        if !ws.is_empty() {
            spans.push(Span::raw(ws.to_string()));
        }
    }
    spans
}

fn draw_filter_bar(frame: &mut Frame, app: &mut App<'_>, area: Rect) {
    if area.is_empty() {
        return;
    }
    let lang = &app.lang;
    let theme = &app.theme;
    let (total_count, agent_counts) = app.agent_counts();
    let pill_bg = theme.pill_bg();

    let mut left_spans: Vec<Span<'static>> = Vec::new();
    let mut tab_rects: Vec<(Rect, Option<AgentId>)> = Vec::new();
    let mut cur_x = area.x;
    let all_active = app.agent_filter.is_none();
    let all_color = match pill_bg {
        Some(bg) if all_active => theme.accent().and_then(|c| theme.checked_on(c, bg)),
        _ => theme.accent(),
    };
    let tab_w = push_tab(
        &mut left_spans,
        &lang.t("tui-agent-all"),
        total_count,
        all_active,
        all_color,
        pill_bg,
        theme,
    );
    tab_rects.push((Rect::new(cur_x, area.y, tab_w as u16, 1), None));
    cur_x = cur_x.saturating_add(tab_w as u16);

    for (id, count) in agent_counts {
        let agent = app.ctx.agents.iter().find(|a| a.id == id);
        let glyph = agent.map_or("", |a| a.glyph.as_str());
        let label = if glyph.is_empty() {
            short_agent_name(id).to_string()
        } else {
            format!("{glyph} {}", short_agent_name(id))
        };
        let active = app.agent_filter == Some(id);
        let color = match pill_bg {
            Some(bg) if active => theme.agent_on(id, agent.and_then(|a| a.color), bg),
            _ => theme.agent(id, agent.and_then(|a| a.color)),
        };
        left_spans.push(Span::raw(" "));
        cur_x = cur_x.saturating_add(1);
        let tw = push_tab(
            &mut left_spans,
            &label,
            count,
            active,
            color,
            pill_bg,
            theme,
        );
        tab_rects.push((Rect::new(cur_x, area.y, tw as u16, 1), Some(id)));
        cur_x = cur_x.saturating_add(tw as u16);
    }

    let left_w: usize = left_spans.iter().map(|s| width(s.content.as_ref())).sum();
    let total_w = usize::from(area.width);

    let mut right_spans: Vec<Span<'static>> = Vec::new();
    let mut right_w = 0usize;

    let scope_text = match &app.scope {
        ListScope::All => format!(" {} ", lang.t("tui-scope-all")),
        ListScope::CurrentFolder(path) => {
            let name = pretty_folder(path, &app.ctx.env.home, 18);
            format!(
                " {} ",
                lang.t_args("tui-scope-here", &[("folder", name.into())])
            )
        }
    };
    let scope_active = matches!(app.scope, ListScope::CurrentFolder(_));
    let scope_w = width(&scope_text) + usize::from(scope_active);
    let warn_text = format!(" {} ", lang.t("tui-warnings-badge"));
    let warn_w = width(&warn_text);

    if app.has_warnings && left_w + 2 + warn_w + scope_w <= total_w {
        let warn_style = match theme.warning() {
            Some(Rgb(r, g, b)) => Style::new().fg(Color::Rgb(r, g, b)),
            None => Style::new().add_modifier(Modifier::BOLD),
        };
        right_spans.push(Span::styled(warn_text, warn_style));
        right_spans.push(Span::raw(" "));
        right_w += warn_w + 1;
    }

    let show_scope = left_w + 1 + scope_w <= total_w;
    if show_scope {
        if scope_active {
            let folder_color = match pill_bg {
                Some(bg) => theme.folder().and_then(|c| theme.checked_on(c, bg)),
                None => theme.folder(),
            };
            let mut style = rgb_fg(folder_color).add_modifier(Modifier::BOLD);
            if let Some(Rgb(r, g, b)) = pill_bg {
                style = style.bg(Color::Rgb(r, g, b));
                right_spans.push(Span::styled("▌".to_string(), style));
            } else {
                style = style.add_modifier(Modifier::REVERSED);
                right_spans.push(Span::styled("›".to_string(), style));
            }
            right_spans.push(Span::styled(scope_text, style));
        } else {
            right_spans.push(Span::styled(scope_text, theme.muted_style()));
        }
        right_w += scope_w;
    }

    let left_budget = total_w.saturating_sub(right_w + usize::from(right_w > 0));
    let left_right = area.x + left_budget.min(total_w) as u16;
    app.layout_rects.agent_tabs = tab_rects
        .into_iter()
        .filter_map(|(r, id)| {
            if r.x >= left_right {
                return None;
            }
            let clipped_w = r.width.min(left_right.saturating_sub(r.x));
            Some((Rect::new(r.x, r.y, clipped_w, 1), id))
        })
        .collect();

    frame.render_widget(
        Paragraph::new(Line::from(left_spans)),
        Rect::new(area.x, area.y, left_budget.min(total_w) as u16, 1),
    );
    if right_w > 0 {
        let rx = area.x + area.width.saturating_sub(right_w as u16);
        frame.render_widget(
            Paragraph::new(Line::from(right_spans)),
            Rect::new(rx, area.y, right_w.min(total_w) as u16, 1),
        );
        if show_scope {
            let sx = area.x + area.width.saturating_sub(scope_w as u16);
            app.layout_rects.scope_pill = Some(Rect::new(sx, area.y, scope_w as u16, 1));
        }
    }
}

fn push_tab(
    out: &mut Vec<Span<'static>>,
    label: &str,
    count: usize,
    active: bool,
    color: Option<Rgb>,
    pill_bg: Option<Rgb>,
    theme: &super::theme::Theme,
) -> usize {
    let text = format!(" {label} {count} ");
    if active {
        if let Some(bg) = pill_bg {
            let fg = theme.style_on_pill(color).add_modifier(Modifier::BOLD);
            out.push(Span::styled("▌".to_string(), fg));
            out.push(Span::styled(text.clone(), fg));
            let _ = bg;
            1 + width(&text)
        } else {
            let style = Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD);
            let full = format!("›{text}");
            let w = width(&full);
            out.push(Span::styled(full, style));
            w
        }
    } else {
        let l = format!(" {label} ");
        let c = format!("{count} ");
        let w = width(&l) + width(&c);
        out.push(Span::styled(l, rgb_fg(color)));
        out.push(Span::styled(c, theme.muted_style()));
        w
    }
}

fn draw_list_panel(frame: &mut Frame, app: &mut App<'_>, area: Rect) {
    if area.is_empty() {
        return;
    }
    let title = format!(
        " {} ({}) ",
        app.lang.t("tui-sessions-title"),
        app.rows.len()
    );
    let active_panel = app.focus == Focus::List && app.picker.is_none();
    let title_style = if active_panel {
        Style::new().fg(Color::Reset).add_modifier(Modifier::BOLD)
    } else {
        app.theme.muted_style()
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(app.theme.border_style())
        .title(Span::styled(title, title_style));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.is_empty() {
        return;
    }
    app.layout_rects.list_rows = inner;
    let displayed = draw_rows(frame, app, inner);
    let total = app.rows.len();
    if total > displayed && area.height >= 3 {
        let track = Rect::new(area.right().saturating_sub(1), inner.y, 1, inner.height);
        let max_offset = total.saturating_sub(displayed);
        draw_border_scrollbar(
            frame,
            track,
            total,
            displayed,
            app.scroll.min(max_offset),
            app.theme.muted_style(),
            app.theme.border_style(),
        );
    }
}

/// Renders a 1-cell border scrollbar with a capped thumb and distinct glyph (`▐`) so it
/// never merges with box borders or stretches across nearly the entire track.
pub(super) fn draw_border_scrollbar(
    frame: &mut Frame,
    track: Rect,
    total: usize,
    viewport: usize,
    offset_from_top: usize,
    thumb_style: Style,
    track_style: Style,
) {
    if total <= viewport || track.width == 0 || track.height == 0 {
        return;
    }
    let track_len = usize::from(track.height);
    let max_scroll = total - viewport;
    let raw_thumb = (viewport.saturating_mul(track_len) / total.max(1)).max(1);
    let max_thumb = (track_len / 3)
        .max(2)
        .min(track_len.saturating_sub(1).max(1));
    let thumb_len = raw_thumb.min(max_thumb);
    let movable = track_len.saturating_sub(thumb_len);
    let clamped = offset_from_top.min(max_scroll);
    let thumb_start = if movable == 0 || clamped == 0 {
        0
    } else if clamped >= max_scroll {
        movable
    } else {
        let pos = (clamped.saturating_mul(movable) + max_scroll / 2) / max_scroll;
        if movable >= 2 {
            pos.clamp(1, movable - 1)
        } else {
            pos
        }
    };
    let thumb_end = thumb_start + thumb_len;
    let lines: Vec<Line<'static>> = (0..track_len)
        .map(|row| {
            if (thumb_start..thumb_end).contains(&row) {
                Line::from(Span::styled("▐", thumb_style))
            } else {
                Line::from(Span::styled("│", track_style))
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), track);
}

fn draw_rows(frame: &mut Frame, app: &mut App<'_>, inner: Rect) -> usize {
    let lang = &app.lang;
    let theme = &app.theme;
    let available = usize::from(inner.height);
    if available == 0 {
        return 0;
    }
    if app.rows.is_empty() {
        let key = if app.sessions.is_empty() && app.refreshing() {
            "tui-loading-sessions"
        } else {
            "tui-no-sessions"
        };
        let msg = truncate(&lang.t(key), usize::from(inner.width));
        put(
            frame,
            inner,
            0,
            Line::from(Span::styled(
                format!("  {msg}"),
                theme.muted_style().add_modifier(Modifier::ITALIC),
            )),
        );
        return 0;
    }
    let row_lines =
        |index: usize| 1 + usize::from(available > 1 && app.rows[index].via_message.is_some());
    let mut first = app.selected.min(app.rows.len().saturating_sub(1));
    let mut used = row_lines(first);
    while first > app.scroll && used + row_lines(first - 1) <= available {
        first -= 1;
        used += row_lines(first);
    }
    app.scroll = first;

    let cells = usize::from(inner.width);
    let now = now_ms();
    let sel_bg = theme.selected_bg();
    let terms = app.query.terms();
    let home = &app.ctx.env.home;
    let modal_open = app.picker.is_some();

    let mut row_y = 0u16;
    let mut displayed = 0usize;
    app.layout_rects.row_hits.clear();

    for (index, row) in app.rows.iter().enumerate().skip(first) {
        if usize::from(row_y) >= available {
            break;
        }
        let session = &app.sessions[row.index];
        let agent = app.ctx.agents.iter().find(|a| a.id == session.agent);
        let glyph = agent.map_or("", |a| a.glyph.as_str());
        let active = index == app.selected && !modal_open;
        let row_bg = active.then_some(sel_bg).flatten();

        let base_style = if let Some(Rgb(r, g, b)) = row_bg {
            Style::new().bg(Color::Rgb(r, g, b))
        } else if active {
            Style::new().add_modifier(Modifier::REVERSED)
        } else if modal_open {
            theme.dim_body_style()
        } else {
            Style::new()
        };

        let on_surface = |color: Option<Rgb>| -> Option<Rgb> {
            match (color, row_bg) {
                (Some(c), Some(bg)) => theme.checked_on(c, bg),
                (c, _) => c,
            }
        };

        let agent_color = if active && row_bg.is_none() {
            None
        } else if modal_open {
            theme.muted()
        } else {
            match row_bg {
                Some(bg) => theme.agent_on(session.agent, agent.and_then(|a| a.color), bg),
                None => theme.agent(session.agent, agent.and_then(|a| a.color)),
            }
        };
        let agent_style = base_style
            .patch(rgb_fg(agent_color))
            .add_modifier(if modal_open {
                Modifier::empty()
            } else {
                Modifier::BOLD
            });

        let warn_style = if active && row_bg.is_none() {
            base_style.add_modifier(Modifier::BOLD)
        } else {
            base_style
                .patch(rgb_fg(on_surface(theme.warning())))
                .add_modifier(Modifier::BOLD)
        };

        let indicator = match (active, session.diverged) {
            (true, true) => {
                if row_bg.is_some() {
                    Span::styled("▌!".to_string(), warn_style)
                } else {
                    Span::styled("›!".to_string(), base_style)
                }
            }
            (true, false) => {
                if row_bg.is_some() {
                    Span::styled("▌ ".to_string(), agent_style)
                } else {
                    Span::styled("› ".to_string(), base_style)
                }
            }
            (false, true) => Span::styled(" !".to_string(), warn_style),
            (false, false) => Span::styled("  ".to_string(), base_style),
        };

        let title = if session.title == UNTITLED {
            lang.t("untitled").into()
        } else {
            terminal_line(&session.title)
        };
        let hit_style = if active && row_bg.is_none() {
            base_style.add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
        } else if let Some(accent) = on_surface(theme.accent()) {
            base_style
                .fg(Color::Rgb(accent.0, accent.1, accent.2))
                .add_modifier(Modifier::BOLD)
        } else {
            base_style.add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
        };
        let title_base = if active {
            base_style.add_modifier(Modifier::BOLD)
        } else {
            base_style
        };

        let mut spans: Vec<Span<'static>> = vec![indicator];
        let mut used_w = 2usize;

        if cells >= 50 {
            let agent_w = if cells >= 96 { 14 } else { 8 };
            let folder_w = if cells >= 72 { 18 } else { 12 };
            let time_w = 9;
            let gaps = 3;
            let title_w = cells.saturating_sub(2 + agent_w + folder_w + time_w + gaps);

            let agent_label = if cells >= 96 {
                format!("{glyph} {}", session.agent.display_name())
            } else if glyph.is_empty() {
                short_agent_name(session.agent).to_string()
            } else {
                format!("{glyph} {}", short_agent_name(session.agent))
            };
            let agent_fit = fit(agent_label.trim(), agent_w);
            spans.push(Span::styled(agent_fit, agent_style));
            spans.push(Span::styled(" ".to_string(), base_style));
            used_w += agent_w + 1;

            let diverged_tag = session
                .diverged
                .then(|| format!(" [{}]", lang.t("diverged-marker")));
            let tag_w = diverged_tag.as_deref().map_or(0, width);
            let title_budget = title_w.saturating_sub(tag_w).max(title_w.min(10));
            let clipped_title = truncate(&title, title_budget);
            let drawn_title_w = width(&clipped_title);
            spans.extend(highlight_terms(
                &clipped_title,
                terms,
                title_base,
                hit_style,
            ));
            if let Some(tag) = diverged_tag {
                let tag_clipped = truncate(&tag, title_w.saturating_sub(drawn_title_w));
                let tag_clipped_w = width(&tag_clipped);
                used_w += drawn_title_w + tag_clipped_w;
                spans.push(Span::styled(tag_clipped, warn_style));
                let pad = title_w.saturating_sub(drawn_title_w + tag_clipped_w);
                if pad > 0 {
                    spans.push(Span::styled(" ".repeat(pad), base_style));
                    used_w += pad;
                }
            } else {
                let pad = title_w.saturating_sub(drawn_title_w);
                spans.push(Span::styled(" ".repeat(pad), base_style));
                used_w += drawn_title_w + pad;
            }
            spans.push(Span::styled(" ".to_string(), base_style));
            used_w += 1;

            let folder = session
                .cwd
                .as_deref()
                .map(|path| pretty_folder(path, home, folder_w))
                .unwrap_or_default();
            let folder_style = if (active && row_bg.is_none()) || modal_open {
                base_style
            } else {
                base_style.patch(rgb_fg(on_surface(theme.folder())))
            };
            spans.push(Span::styled(fit(&folder, folder_w), folder_style));
            spans.push(Span::styled(" ".to_string(), base_style));
            used_w += folder_w + 1;

            let (age, is_recent) = short_age(lang, now, session.last_at);
            let age_fit = fit_right(&age, time_w);
            let age_style = if (active && row_bg.is_none()) || modal_open {
                base_style
            } else if is_recent {
                base_style.patch(rgb_fg(on_surface(theme.user())))
            } else if let Some(m) = on_surface(theme.muted()) {
                base_style.fg(Color::Rgb(m.0, m.1, m.2))
            } else {
                base_style.add_modifier(Modifier::DIM)
            };
            spans.push(Span::styled(age_fit, age_style));
            used_w += time_w;
        } else if cells >= 44 {
            let agent_w = 7;
            let time_w = 9;
            let title_w = cells.saturating_sub(2 + agent_w + time_w + 2);
            let agent_label = fit(short_agent_name(session.agent), agent_w);
            spans.push(Span::styled(agent_label, agent_style));
            spans.push(Span::styled(" ".to_string(), base_style));
            let clipped = truncate(&title, title_w);
            let pad = title_w.saturating_sub(width(&clipped));
            spans.extend(highlight_terms(&clipped, terms, title_base, hit_style));
            spans.push(Span::styled(" ".repeat(pad + 1), base_style));
            let (age, is_recent) = short_age(lang, now, session.last_at);
            let age_style = if (active && row_bg.is_none()) || modal_open {
                base_style
            } else if is_recent {
                base_style.patch(rgb_fg(on_surface(theme.user())))
            } else if let Some(m) = on_surface(theme.muted()) {
                base_style.fg(Color::Rgb(m.0, m.1, m.2))
            } else {
                base_style.add_modifier(Modifier::DIM)
            };
            spans.push(Span::styled(fit_right(&age, time_w), age_style));
            used_w = cells;
        } else {
            let prefix = truncate(
                &format!("{} ", short_agent_name(session.agent)),
                cells.saturating_sub(2),
            );
            let prefix_w = width(&prefix);
            let rem = cells.saturating_sub(2 + prefix_w);
            spans.push(Span::styled(prefix, agent_style));
            let clipped = truncate(&title, rem);
            used_w += prefix_w + width(&clipped);
            spans.extend(highlight_terms(&clipped, terms, title_base, hit_style));
        }

        if used_w < cells {
            spans.push(Span::styled(" ".repeat(cells - used_w), base_style));
        }
        app.layout_rects.row_hits.push((inner.y + row_y, index));
        put(frame, inner, row_y, Line::from(spans));
        row_y += 1;
        displayed += 1;

        if let Some(line) = row.via_message.as_deref()
            && usize::from(row_y) < available
            && available > 1
        {
            let prefix = "   └ ";
            let prefix_w = width(prefix);
            let excerpt = app
                .query
                .excerpt(&terminal_line(line), cells.saturating_sub(prefix_w));
            let mut ex_spans = vec![Span::styled(prefix.to_string(), theme.muted_style())];
            let ex_base = theme.muted_style();
            let ex_hit = theme.accent_style().add_modifier(Modifier::BOLD);
            ex_spans.extend(highlight_terms(&excerpt, terms, ex_base, ex_hit));
            app.layout_rects.row_hits.push((inner.y + row_y, index));
            put(frame, inner, row_y, Line::from(ex_spans));
            row_y += 1;
        }
    }
    app.page = displayed.max(1);
    displayed
}

fn draw_footer(frame: &mut Frame, app: &App<'_>, area: Rect) {
    if area.is_empty() {
        return;
    }
    let lang = &app.lang;
    let theme = &app.theme;
    let keys = &app.ctx.config.keys;

    let secondary_free = |spec_str: &str| {
        KeySpec::parse(spec_str).is_some_and(|spec| keys.action_for(&spec).is_none())
    };
    let mut items: Vec<(String, String, bool)> = if app.focus == Focus::Preview {
        let mut v = vec![
            ("↑/↓".into(), lang.t("tui-action-scroll"), true),
            ("PgUp/PgDn".into(), lang.t("tui-action-page"), false),
            (
                display_key(keys.get(Action::Resume)),
                lang.t("tui-action-resume"),
                true,
            ),
            (
                display_key(keys.get(Action::Relay)),
                lang.t("tui-action-relay"),
                false,
            ),
        ];
        if secondary_free("ctrl-l") {
            v.push(("Ctrl+L".into(), lang.t("tui-action-lang"), false));
        }
        v.push(("Esc".into(), lang.t("tui-action-back"), false));
        v
    } else {
        let mut v = vec![
            (
                display_key(keys.get(Action::Resume)),
                lang.t("tui-action-resume"),
                true,
            ),
            (
                display_key(keys.get(Action::Relay)),
                lang.t("tui-action-relay"),
                true,
            ),
        ];
        if secondary_free("ctrl-r") {
            v.push(("Ctrl+R".into(), lang.t("tui-action-focus"), false));
        }
        v.push((
            display_key(keys.get(Action::NewSession)),
            lang.t("tui-action-new"),
            false,
        ));
        if secondary_free("ctrl-a") {
            v.push(("Ctrl+A".into(), lang.t("tui-action-agent"), false));
        }
        v.push((
            display_key(keys.get(Action::FolderToggle)),
            lang.t("tui-action-folder"),
            false,
        ));
        if secondary_free("ctrl-l") {
            v.push(("Ctrl+L".into(), lang.t("tui-action-lang"), false));
        }
        v.push(("Esc".into(), lang.t("tui-action-quit"), false));
        v
    };
    let _ = &mut items;

    let max_w = usize::from(area.width);
    let mut keep = items.len();
    let measure = |count: usize| -> usize {
        items[..count]
            .iter()
            .enumerate()
            .map(|(i, (k, label, _))| usize::from(i > 0) * 2 + width(k) + 2 + 1 + width(label))
            .sum()
    };
    while keep > 1 && measure(keep) > max_w {
        keep -= 1;
    }

    let mut spans: Vec<Span<'static>> = Vec::new();
    for (i, (key, label, primary)) in items[..keep].iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw("  "));
        }
        spans.push(Span::styled(
            format!(" {key} "),
            theme.keycap_style(*primary && app.picker.is_none()),
        ));
        spans.push(Span::styled(format!(" {label}"), theme.muted_style()));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

/// Highlights case-insensitive occurrences of `terms` in `text` without ever slicing
/// across UTF-8 character boundaries.
pub(super) fn highlight_terms(
    text: &str,
    terms: &[String],
    base: Style,
    hit: Style,
) -> Vec<Span<'static>> {
    let active_terms: Vec<&str> = terms
        .iter()
        .map(String::as_str)
        .filter(|t| !t.is_empty())
        .collect();
    if active_terms.is_empty() || text.is_empty() {
        return vec![Span::styled(text.to_string(), base)];
    }

    let mut lowered = String::with_capacity(text.len());
    // (l_start, l_end, orig_start, orig_end) sorted by l_start for O(log N) binary search.
    let mut bounds: Vec<(usize, usize, usize, usize)> = Vec::with_capacity(text.chars().count());
    for (orig_start, ch) in text.char_indices() {
        let orig_end = orig_start + ch.len_utf8();
        let l_start = lowered.len();
        for lc in ch.to_lowercase() {
            lowered.push(lc);
        }
        let l_end = lowered.len();
        bounds.push((l_start, l_end, orig_start, orig_end));
    }

    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for term in active_terms {
        let mut from = 0usize;
        while from < lowered.len() {
            let Some(rel) = lowered[from..].find(term) else {
                break;
            };
            let m_start = from + rel;
            let m_end = m_start + term.len();
            let start_idx = bounds.partition_point(|&(_, le, _, _)| le <= m_start);
            let end_idx = bounds.partition_point(|&(ls, _, _, _)| ls < m_end);
            if start_idx < end_idx && start_idx < bounds.len() {
                let os = bounds[start_idx].2;
                let oe = bounds[end_idx - 1].3;
                if os < oe {
                    ranges.push((os, oe));
                }
            }
            from = m_end.max(from + 1);
            while from < lowered.len() && !lowered.is_char_boundary(from) {
                from += 1;
            }
        }
    }
    if ranges.is_empty() {
        return vec![Span::styled(text.to_string(), base)];
    }
    ranges.sort_unstable();
    let mut merged: Vec<(usize, usize)> = Vec::with_capacity(ranges.len());
    for (s, e) in ranges {
        if let Some(last) = merged.last_mut()
            && s <= last.1
        {
            last.1 = last.1.max(e);
        } else {
            merged.push((s, e));
        }
    }

    let mut spans = Vec::new();
    let mut cursor = 0usize;
    for (s, e) in merged {
        if cursor < s {
            spans.push(Span::styled(text[cursor..s].to_string(), base));
        }
        spans.push(Span::styled(text[s..e].to_string(), hit));
        cursor = e;
    }
    if cursor < text.len() {
        spans.push(Span::styled(text[cursor..].to_string(), base));
    }
    spans
}

pub(super) fn short_agent_name(id: AgentId) -> &'static str {
    match id {
        AgentId::Claude => "Claude",
        AgentId::Codex => "Codex",
        AgentId::Agy => "Agy",
    }
}

/// Formats a folder path concisely for list rows: `~` for home, `parent/name` when wide
/// enough and meaningful, otherwise the folder basename.
pub(super) fn pretty_folder(path: &Path, home: &Path, max_cells: usize) -> String {
    if path == home {
        return "~".to_string();
    }
    let name = path
        .file_name()
        .map(|n| terminal_line(&n.to_string_lossy()).into_owned())
        .unwrap_or_else(|| terminal_line(&path.to_string_lossy()).into_owned());
    if max_cells >= 18
        && let Some(parent) = path.parent()
        && parent != home
        && let Some(parent_name) = parent.file_name()
    {
        let joined = format!("{}/{}", terminal_line(&parent_name.to_string_lossy()), name);
        if width(&joined) <= max_cells {
            return joined;
        }
    }
    truncate(&name, max_cells)
}

fn tail_fit(s: &str, max_cells: usize) -> String {
    if width(s) <= max_cells {
        return s.to_string();
    }
    if max_cells == 0 {
        return String::new();
    }
    let budget = max_cells.saturating_sub(1);
    let mut start = s.len();
    let mut used = 0usize;
    for (idx, g) in grapheme_indices(s).rev() {
        let cw = width(g);
        if cw > 0 && used + cw > budget {
            break;
        }
        start = idx;
        used += cw;
    }
    format!("…{}", &s[start..])
}

fn fit_right(s: &str, cells: usize) -> String {
    let t = truncate(s, cells);
    let pad = cells.saturating_sub(width(&t));
    format!("{}{t}", " ".repeat(pad))
}

fn rgb_fg(color: Option<Rgb>) -> Style {
    color.map_or_else(Style::new, |Rgb(r, g, b)| {
        Style::new().fg(Color::Rgb(r, g, b))
    })
}

pub(super) fn display_key(spec: &sessiontower_core::config::KeySpec) -> String {
    if spec.code == "backtab" {
        let mut out = String::new();
        if spec.ctrl {
            out.push_str("Ctrl+");
        }
        if spec.alt {
            out.push_str("Alt+");
        }
        out.push_str("Shift+Tab");
        return out;
    }
    let mut out = String::new();
    if spec.ctrl {
        out.push_str("Ctrl+");
    }
    if spec.alt {
        out.push_str("Alt+");
    }
    if spec.shift {
        out.push_str("Shift+");
    }
    match spec.code.as_str() {
        "enter" => out.push_str("Enter"),
        "tab" => out.push_str("Tab"),
        "pageup" => out.push_str("PgUp"),
        "pagedown" => out.push_str("PgDn"),
        "home" => out.push_str("Home"),
        "end" => out.push_str("End"),
        "esc" => out.push_str("Esc"),
        "space" => out.push_str("Space"),
        "backspace" => out.push_str("Backspace"),
        "delete" => out.push_str("Delete"),
        "insert" => out.push_str("Insert"),
        "up" => out.push_str("Up"),
        "down" => out.push_str("Down"),
        "left" => out.push_str("Left"),
        "right" => out.push_str("Right"),
        code if code.starts_with('f') && code[1..].parse::<u8>().is_ok() => {
            out.push('F');
            out.push_str(&code[1..]);
        }
        code => out.push_str(&code.to_uppercase()),
    }
    out
}

fn short_age(lang: &I18n, now: i64, at: Option<i64>) -> (String, bool) {
    let Some(at) = at else {
        return (String::new(), false);
    };
    let minutes = now.saturating_sub(at).max(0) / 60_000;
    let is_recent = minutes < 60;
    let text = elapsed(lang, now, Some(at));
    let compact = text
        .replace(" min ago", "m ago")
        .replace(" h ago", "h ago")
        .replace(" d ago", "d ago");
    (compact, is_recent)
}

fn put(frame: &mut Frame, area: Rect, offset: u16, line: Line<'_>) {
    frame.render_widget(
        Paragraph::new(line),
        Rect::new(area.x, area.y + offset, area.width, 1),
    );
}

pub(crate) fn elapsed(lang: &I18n, now: i64, at: Option<i64>) -> String {
    let Some(at) = at else {
        return String::new();
    };
    let minutes = now.saturating_sub(at).max(0) / 60_000;
    let (key, count) = match minutes {
        0 => ("tui-time-now", 0),
        1..60 => ("tui-time-minutes", minutes),
        60..1_440 => ("tui-time-hours", minutes / 60),
        _ => ("tui-time-days", minutes / 1_440),
    };
    lang.t_args(key, &[("count", count.into())])
}
