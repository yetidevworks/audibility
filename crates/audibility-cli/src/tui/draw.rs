use audibility_core::db::books::Book;
use audibility_core::score::Verdict;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Cell, Clear, Paragraph, Row, Table, TableState, Tabs, Wrap};
use ratatui::Frame;

use super::app::{App, Tab};
use crate::config::Column;

pub fn draw(frame: &mut Frame, app: &mut App) {
    let [tabs_area, main_area, status_area] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(3),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    draw_tabs(frame, tabs_area, app);
    app.table_area = Some(main_area);
    match app.tab {
        Tab::Library | Tab::Forgotten => draw_book_table(frame, main_area, app),
        Tab::Releases => draw_releases(frame, main_area, app),
    }
    draw_status(frame, status_area, app);

    if app.show_detail {
        draw_detail(frame, app);
    }
    if app.release_popup.is_some() {
        draw_release_popup(frame, app);
    }
    if app.series_popup.is_some() {
        draw_series_popup(frame, app);
    }
}

fn draw_series_popup(frame: &mut Frame, app: &App) {
    let Some(view) = &app.series_popup else {
        return;
    };
    let height = (view.items.len() as u16 + 4).min(frame.area().height.saturating_sub(2));
    let area = centered(frame.area(), 84, height);
    frame.render_widget(Clear, area);

    let owned_count = view.items.iter().filter(|i| i.owned).count();
    let mut lines: Vec<Line> = Vec::new();
    if !view.from_catalog {
        lines.push(
            Line::from("  (catalog unavailable — showing owned books only)")
                .style(Style::new().fg(Color::DarkGray).italic()),
        );
    }
    for (pos, item) in view.items.iter().enumerate() {
        let selected = pos == view.sel;
        let marker = if selected { "▶ " } else { "  " };
        let owned_mark = if item.owned {
            Span::styled("✓ ", Style::new().fg(Color::Green).bold())
        } else {
            Span::styled("· ", Style::new().fg(Color::DarkGray))
        };
        let title_style = if selected {
            Style::new().bold().fg(Color::Yellow)
        } else if item.owned {
            Style::new()
        } else {
            Style::new().fg(Color::DarkGray)
        };
        let progress = match item.percent {
            Some(p) if p > 0.0 => format!("  {p:.0}%"),
            Some(_) => "  unstarted".to_string(),
            None => String::new(),
        };
        lines.push(Line::from(vec![
            Span::styled(marker, title_style),
            owned_mark,
            Span::styled(
                format!("#{:<5}", item.sequence.as_deref().unwrap_or("?")),
                Style::new().fg(Color::Cyan),
            ),
            Span::styled(item.title.clone(), title_style),
            Span::styled(
                format!(
                    "  {}{}",
                    crate::config::display_date(item.release_date.as_deref()),
                    progress
                ),
                Style::new().fg(Color::DarkGray),
            ),
        ]));
    }

    let title = format!(
        " {} — {}/{} owned (o opens on audible · Esc closes) ",
        view.series_title,
        owned_count,
        view.items.len()
    );
    let popup = Paragraph::new(lines).block(Block::bordered().title(title));
    frame.render_widget(popup, area);
}

fn draw_release_popup(frame: &mut Frame, app: &App) {
    let Some(matches) = &app.release_popup else {
        return;
    };
    let height = (matches.len() as u16 * 2 + 4).min(frame.area().height.saturating_sub(2));
    let area = centered(frame.area(), 84, height);
    frame.render_widget(Clear, area);

    let mut lines: Vec<Line> = Vec::new();
    for (pos, &rel_idx) in matches.iter().enumerate() {
        let rel = &app.releases[rel_idx];
        let selected = pos == app.release_sel;
        let marker = if selected { "▶ " } else { "  " };
        let head_style = if selected {
            Style::new().bold().fg(Color::Yellow)
        } else {
            Style::new().bold()
        };
        lines.push(Line::from(vec![
            Span::styled(marker, head_style),
            Span::styled(
                rel.title.clone().unwrap_or_else(|| rel.asin.clone()),
                head_style,
            ),
            Span::raw(format!(
                "  {}",
                match crate::config::display_date(rel.release_date.as_deref()) {
                    d if d.is_empty() => "date unknown".to_string(),
                    d => d,
                }
            )),
        ]));
        let mut detail = format!(
            "    {}",
            rel.author.as_deref().unwrap_or("unknown author")
        );
        if let Some(series) = &rel.series_title {
            detail.push_str(&format!(
                "  ·  {series} #{}",
                rel.series_sequence.as_deref().unwrap_or("?")
            ));
        }
        detail.push_str(&format!("  ·  {}", app.product_url(&rel.asin)));
        lines.push(Line::from(detail).style(Style::new().fg(Color::DarkGray)));
    }

    let popup = Paragraph::new(lines).block(
        Block::bordered().title(" Pending releases (o/Enter opens on audible · Esc closes) "),
    );
    frame.render_widget(popup, area);
}

fn draw_tabs(frame: &mut Frame, area: Rect, app: &App) {
    let titles = [Tab::Library, Tab::Releases, Tab::Forgotten]
        .iter()
        .map(|t| {
            let extra = match t {
                Tab::Releases if !app.releases.is_empty() => {
                    format!(" {} ({})", t.title(), app.releases.len())
                }
                _ => format!(" {} ", t.title()),
            };
            Line::from(extra)
        })
        .collect::<Vec<_>>();
    let tabs = Tabs::new(titles)
        .select(app.tab.index())
        .highlight_style(Style::new().bold().fg(Color::Yellow));
    frame.render_widget(tabs, area);
}

fn verdict_style(v: Verdict) -> Style {
    match v {
        Verdict::Finished => Style::new().fg(Color::Green),
        Verdict::Partial => Style::new().fg(Color::Yellow),
        Verdict::Abandoned => Style::new().fg(Color::Red),
        Verdict::Unstarted => Style::new().fg(Color::DarkGray),
    }
}

fn draw_book_table(frame: &mut Frame, area: Rect, app: &mut App) {
    let viewport = area.height.saturating_sub(3) as usize; // borders + header
    // Keep the selection inside the visible window; only build visible rows.
    if app.selected < app.offset {
        app.offset = app.selected;
    } else if viewport > 0 && app.selected >= app.offset + viewport {
        app.offset = app.selected + 1 - viewport;
    }
    let end = (app.offset + viewport).min(app.view.len());

    let columns = &app.config.columns;
    let rows: Vec<Row> = app.view[app.offset..end]
        .iter()
        .map(|&i| {
            let book = &app.books[i];
            let style = verdict_style(app.verdict(book));
            Row::new(
                columns
                    .iter()
                    .map(|col| match col {
                        Column::New => {
                            let count = app.release_counts[i];
                            if count > 0 {
                                Cell::from(format!("●{count}"))
                                    .style(Style::new().bold().fg(Color::Magenta))
                            } else {
                                Cell::from("")
                            }
                        }
                        _ => Cell::from(col.value(book)),
                    })
                    .collect::<Vec<_>>(),
            )
            .style(style)
        })
        .collect();

    let header = Row::new(columns.iter().map(|c| c.header()).collect::<Vec<_>>())
        .style(Style::new().bold().fg(Color::Cyan));
    let widths: Vec<Constraint> = columns.iter().map(|c| c.constraint()).collect();

    let title = format!(
        " {} — {} books, sort: {}{} ",
        app.tab.title(),
        app.view.len(),
        app.sort_key.label(),
        if app.sort_desc { " ↓" } else { " ↑" },
    );

    let table = Table::new(rows, widths)
        .header(header)
        .block(Block::bordered().title(title))
        .row_highlight_style(Style::new().add_modifier(Modifier::REVERSED));

    let mut state = TableState::default();
    if !app.view.is_empty() {
        state.select(Some(app.selected - app.offset));
    }
    frame.render_stateful_widget(table, area, &mut state);
}

fn draw_releases(frame: &mut Frame, area: Rect, app: &mut App) {
    // Same viewport windowing as the book table, so mouse-click row mapping
    // (which uses app.offset) stays correct here too.
    let viewport = area.height.saturating_sub(3) as usize;
    if app.selected < app.offset {
        app.offset = app.selected;
    } else if viewport > 0 && app.selected >= app.offset + viewport {
        app.offset = app.selected + 1 - viewport;
    }
    let end = (app.offset + viewport).min(app.releases.len());

    let rows: Vec<Row> = app.releases[app.offset.min(end)..end]
        .iter()
        .map(|rel| {
            Row::new(vec![
                Cell::from(format!("{:.1}", rel.score)),
                Cell::from(rel.title.clone().unwrap_or_else(|| rel.asin.clone())),
                Cell::from(rel.author.clone().unwrap_or_default()),
                Cell::from(
                    rel.series_title
                        .as_deref()
                        .map(|s| {
                            format!("{s} #{}", rel.series_sequence.as_deref().unwrap_or("?"))
                        })
                        .unwrap_or_default(),
                ),
                Cell::from(crate::config::display_date(rel.release_date.as_deref())),
            ])
        })
        .collect();

    let empty = rows.is_empty();
    let header = Row::new(vec!["Score", "Title", "Author", "Series", "Release"])
        .style(Style::new().bold().fg(Color::Cyan));
    let table = Table::new(
        rows,
        [
            Constraint::Length(6),
            Constraint::Min(30),
            Constraint::Length(22),
            Constraint::Length(26),
            Constraint::Length(10),
        ],
    )
    .header(header)
    .block(Block::bordered().title(" New Releases — run `audibility sync` to refresh "))
    .row_highlight_style(Style::new().add_modifier(Modifier::REVERSED));

    let mut state = TableState::default();
    if !empty {
        state.select(Some(app.selected.saturating_sub(app.offset)));
    }
    frame.render_stateful_widget(table, area, &mut state);
}

fn draw_status(frame: &mut Frame, area: Rect, app: &App) {
    let line = if app.filtering {
        Line::from(vec![
            Span::styled("/", Style::new().bold().fg(Color::Yellow)),
            Span::raw(app.filter.clone()),
            Span::styled("▏", Style::new().fg(Color::Yellow)),
            Span::raw("  (Enter keep, Esc clear)"),
        ])
    } else if let Some(msg) = &app.status_msg {
        Line::from(format!(" {msg}")).style(Style::new().fg(Color::Yellow))
    } else {
        let filter = if app.filter.is_empty() {
            String::new()
        } else {
            format!("  filter: {}", app.filter)
        };
        Line::from(format!(
            " Tab switch · / filter · s sort · r reverse · Enter detail · o open on audible · n releases · S series · q quit{filter}"
        ))
        .style(Style::new().fg(Color::DarkGray))
    };
    frame.render_widget(Paragraph::new(line), area);
}

fn draw_detail(frame: &mut Frame, app: &App) {
    let Some(book) = app.selected_book() else {
        return;
    };
    let area = centered(frame.area(), 70, 18);
    frame.render_widget(Clear, area);

    let mut lines = vec![
        Line::from(Span::styled(
            book.title.clone(),
            Style::new().bold().fg(Color::Yellow),
        )),
    ];
    if let Some(sub) = &book.subtitle {
        lines.push(Line::from(sub.clone()).style(Style::new().italic()));
    }
    lines.push(Line::from(""));
    let mut field = |label: &str, value: String| {
        if !value.is_empty() {
            lines.push(Line::from(vec![
                Span::styled(format!("{label:>10}: "), Style::new().fg(Color::Cyan)),
                Span::raw(value),
            ]));
        }
    };
    field("Author", book.authors.join(", "));
    field("Narrator", book.narrators.join(", "));
    field("Series", series_label(book));
    field("Length", format_len(book.runtime_length_min));
    field(
        "Progress",
        format!(
            "{:.0}%{}",
            book.percent_complete,
            if book.is_finished { " (finished)" } else { "" }
        ),
    );
    field(
        "Rating",
        book.rating
            .map(|r| {
                format!(
                    "{r:.1} ({} ratings)",
                    book.num_ratings.unwrap_or(0)
                )
            })
            .unwrap_or_default(),
    );
    field("Purchased", short_date(book.purchase_date.as_deref()));
    field("Released", crate::config::display_date(book.release_date.as_deref()));
    field("Genres", book.genres.clone().unwrap_or_default());
    field("ASIN", book.asin.clone());
    field("Link", app.product_url(&book.asin));

    let popup = Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .block(Block::bordered().title(" Book (o opens page · Esc closes) "));
    frame.render_widget(popup, area);
}

fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let w = width.min(area.width);
    let h = height.min(area.height);
    Rect {
        x: area.x + (area.width - w) / 2,
        y: area.y + (area.height - h) / 2,
        width: w,
        height: h,
    }
}

fn series_label(book: &Book) -> String {
    match (&book.series_title, &book.series_sequence) {
        (Some(title), Some(seq)) => format!("{title} #{seq}"),
        (Some(title), None) => title.clone(),
        _ => String::new(),
    }
}

fn format_len(minutes: Option<i64>) -> String {
    match minutes {
        Some(m) if m > 0 => format!("{}h{:02}m", m / 60, m % 60),
        _ => String::new(),
    }
}

fn short_date(iso: Option<&str>) -> String {
    iso.map(|d| d.chars().take(10).collect()).unwrap_or_default()
}
