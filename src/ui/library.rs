use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::Span,
    widgets::{Block, Borders, List, ListItem, ListState},
};

use crate::app::{App, FocusedPanel};
use super::{ACCENT, BG_DARK, BG_SURFACE, TEXT_PRIMARY, TEXT_DIM};

pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let has_tracks = !app.playlist_tracks.is_empty();

    if has_tracks {
        // Split: top panels + bottom tracks
        let rows = Layout::vertical([
            Constraint::Percentage(40),
            Constraint::Percentage(60),
        ]).split(area);

        render_panels(frame, app, rows[0]);
        render_track_list(frame, app, rows[1]);
    } else {
        // Full height panels
        render_panels(frame, app, area);
    }
}

fn render_panels(frame: &mut Frame, app: &App, area: Rect) {
    let columns = Layout::horizontal([
        Constraint::Percentage(40),
        Constraint::Percentage(35),
        Constraint::Percentage(25),
    ]).split(area);

    render_list_panel(
        frame, "Playlists",
        &app.playlists.iter().map(|p| p.name.clone()).collect::<Vec<_>>(),
        app.selected_playlist_idx,
        app.focused_panel == FocusedPanel::Playlists,
        columns[0],
    );
    render_list_panel(
        frame, "Albums",
        &app.albums.iter().map(|a| format!("{} — {}", a.name, a.artist)).collect::<Vec<_>>(),
        app.selected_album_idx,
        app.focused_panel == FocusedPanel::Albums,
        columns[1],
    );
    render_list_panel(
        frame, "Artists",
        &app.artists.iter().map(|a| a.name.clone()).collect::<Vec<_>>(),
        app.selected_artist_idx,
        app.focused_panel == FocusedPanel::Artists,
        columns[2],
    );
}

fn render_list_panel(
    frame: &mut Frame,
    title: &str,
    items_data: &[String],
    selected_idx: usize,
    focused: bool,
    area: Rect,
) {
    let block = Block::default()
        .title(Span::styled(
            format!(" {} ({}) ", title, items_data.len()),
            Style::default().fg(if focused { ACCENT } else { TEXT_DIM }),
        ))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if focused { ACCENT } else { BG_SURFACE }))
        .style(Style::default().bg(BG_DARK));

    let items: Vec<ListItem> = items_data.iter().map(|name| {
        ListItem::new(Span::styled(format!(" {}", name), Style::default().fg(TEXT_PRIMARY)))
    }).collect();

    let list = List::new(items)
        .block(block)
        .highlight_style(Style::default().fg(BG_DARK).bg(ACCENT).add_modifier(Modifier::BOLD))
        .highlight_symbol("▸");

    let mut state = ListState::default();
    if focused {
        state.select(Some(selected_idx));
    }
    frame.render_stateful_widget(list, area, &mut state);
}

fn render_track_list(frame: &mut Frame, app: &App, area: Rect) {
    let focused = app.focused_panel == FocusedPanel::Tracks;

    let block = Block::default()
        .title(Span::styled(
            format!(" Tracks ({}) — Enter: play, Z: queue, Backspace: close ", app.playlist_tracks.len()),
            Style::default().fg(if focused { ACCENT } else { TEXT_DIM }),
        ))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if focused { ACCENT } else { BG_SURFACE }))
        .style(Style::default().bg(BG_DARK));

    let items: Vec<ListItem> = app.playlist_tracks.iter().enumerate().map(|(i, t)| {
        let duration = format_duration(t.duration_ms);
        ListItem::new(Span::styled(
            format!(" {:<4}{:<40}{:<30}{}", i + 1, truncate(&t.name, 38), truncate(&t.artist, 28), duration),
            Style::default().fg(TEXT_PRIMARY),
        ))
    }).collect();

    let list = List::new(items)
        .block(block)
        .highlight_style(Style::default().fg(BG_DARK).bg(ACCENT).add_modifier(Modifier::BOLD))
        .highlight_symbol("▸");

    let mut state = ListState::default();
    if focused {
        state.select(Some(app.selected_track_idx));
    }
    frame.render_stateful_widget(list, area, &mut state);
}

fn format_duration(ms: u64) -> String {
    let total_secs = ms / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{}:{:02}", mins, secs)
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() > max {
        let truncated: String = s.chars().take(max.saturating_sub(3)).collect();
        format!("{}...", truncated)
    } else {
        s.to_string()
    }
}
