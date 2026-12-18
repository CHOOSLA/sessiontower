use super::app::App;
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::Paragraph,
};
use relay_core::{
    i18n::I18n,
    model::{ListScope, Rgb, UNTITLED},
    state::now_ms,
    text::{fit, terminal_line, truncate, truncate_middle, width},
};

pub(super) fn render(frame: &mut Frame, app: &mut App<'_>, area: Rect) {
    if area.is_empty() {
        return;
    }
    let lang = &app.ctx.lang;
    let scope = match &app.scope {
        ListScope::All => lang.t("tui-all-folders"),
        ListScope::CurrentFolder(path) => lang.t_args(
            "tui-current-folder",
            &[(
                "folder",
                terminal_line(&path.to_string_lossy()).into_owned().into(),
            )],
        ),
    };
    put(
        frame,
        area,
        0,
        Line::raw(truncate(&scope, area.width.into())).bold(),
    );
    if area.height == 1 {
        return;
    }
    let filter = lang.t_args("tui-filter", &[("query", app.filter.as_str().into())]);
    put(
        frame,
        area,
        1,
        Line::raw(truncate(&filter, area.width.into())),
    );
    let mut bottom = area.height;
    if area.height >= 4 {
        bottom -= 1;
        let keys = &app.ctx.config.keys;
        use relay_core::config::Action;
        let help = lang.t_args(
            "tui-help",
            &[
                ("resume", keys.get(Action::Resume).to_string().into()),
                ("relay", keys.get(Action::Relay).to_string().into()),
                ("new", keys.get(Action::NewSession).to_string().into()),
                ("folder", keys.get(Action::FolderToggle).to_string().into()),
                (
                    "preview",
                    keys.get(Action::PreviewToggle).to_string().into(),
                ),
            ],
        );
        put(
            frame,
            area,
            bottom,
            Line::raw(truncate(&help, area.width.into())),
        );
    }
    if app.has_warnings && bottom >= 4 {
        bottom -= 1;
        put(
            frame,
            area,
            bottom,
            Line::raw(truncate(&lang.t("tui-skipped-records"), area.width.into())),
        );
    }
    if bottom <= 2 {
        return;
    }
    if app.rows.is_empty() {
        put(
            frame,
            area,
            2,
            Line::raw(truncate(&lang.t("tui-no-sessions"), area.width.into())),
        );
        return;
    }
    let available = usize::from(bottom - 2);
    let lines =
        |index: usize| 1 + usize::from(available > 1 && app.rows[index].via_message.is_some());
    let mut first = app.selected;
    let mut used = lines(first);
    while first > app.scroll && used + lines(first - 1) <= available {
        first -= 1;
        used += lines(first);
    }
    app.scroll = first;
    let mut row_y = 2;
    let mut displayed = 0;
    let now = now_ms();
    for (index, row) in app.rows.iter().enumerate().skip(first) {
        if row_y >= bottom {
            break;
        }
        let session = &app.sessions[row.index];
        let agent = app
            .ctx
            .agents
            .iter()
            .find(|agent| agent.id == session.agent);
        let glyph = agent.map_or("", |agent| agent.glyph.as_str());
        let agent_name = format!("{glyph} {}", session.agent.display_name());
        let agent_style = if app.ctx.env.var("NO_COLOR").is_none() {
            agent
                .and_then(|agent| agent.color)
                .map_or_else(Style::default, |Rgb(r, g, b)| {
                    Style::default().fg(Color::Rgb(r, g, b))
                })
        } else {
            Style::default()
        };
        let title = if session.title == UNTITLED {
            lang.t("untitled").into()
        } else {
            terminal_line(&session.title)
        };
        let divergence = session.diverged.then(|| lang.t("diverged-marker"));
        let active = index == app.selected;
        let style = if active {
            Style::default().add_modifier(Modifier::REVERSED)
        } else {
            Style::default()
        };
        let indicator = match (active, session.diverged) {
            (true, true) => "›!",
            (true, false) => "› ",
            (false, true) => " !",
            (false, false) => "  ",
        };
        let cells = usize::from(area.width);
        let content = if cells >= 60 {
            let agent_cells = 15;
            let folder_cells = (cells / 4).min(45);
            let time_cells = 13;
            let title_cells = cells - agent_cells - folder_cells - time_cells - 5;
            let path = session
                .cwd
                .as_deref()
                .map(|path| truncate_middle(&terminal_line(&path.to_string_lossy()), folder_cells))
                .unwrap_or_default();
            let time = elapsed(lang, now, session.last_at);
            vec![
                Span::raw(indicator),
                Span::styled(fit(&agent_name, agent_cells), agent_style),
                Span::raw(" "),
                Span::raw(fit(
                    &row_title(&title, divergence.as_deref(), title_cells),
                    title_cells,
                )),
                Span::raw(" "),
                Span::raw(fit(&path, folder_cells)),
                Span::raw(" "),
                Span::raw(fit(&time, time_cells)),
            ]
        } else {
            let prefix = truncate(&format!("{indicator}{} ", session.agent.as_str()), cells);
            let remaining = cells.saturating_sub(width(&prefix));
            vec![
                Span::styled(prefix, agent_style),
                Span::raw(row_title(&title, divergence.as_deref(), remaining)),
            ]
        };
        put(frame, area, row_y, Line::from(content).style(style));
        row_y += 1;
        displayed += 1;
        if let Some(line) = row.via_message.as_deref()
            && row_y < bottom
            && available > 1
        {
            let line = app
                .query
                .excerpt(&terminal_line(line), cells.saturating_sub(4));
            put(frame, area, row_y, Line::raw(format!("    {line}")));
            row_y += 1;
        }
    }
    app.page = displayed.max(1);
}

fn row_title(title: &str, divergence: Option<&str>, cells: usize) -> String {
    let Some(marker) = divergence else {
        return truncate(title, cells);
    };
    let separator = " · ";
    let marker_width = width(marker) + width(separator);
    if cells > marker_width {
        format!(
            "{}{separator}{marker}",
            truncate(title, cells - marker_width)
        )
    } else {
        truncate(marker, cells)
    }
}

fn put(frame: &mut Frame, area: Rect, offset: u16, line: Line<'_>) {
    frame.render_widget(
        Paragraph::new(line),
        Rect::new(area.x, area.y + offset, area.width, 1),
    );
}

fn elapsed(lang: &I18n, now: i64, at: Option<i64>) -> String {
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
