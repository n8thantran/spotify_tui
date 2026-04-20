use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph},
};

use crate::app::{App, InputMode};
use super::{ACCENT, BG_DARK, BG_SURFACE, TEXT_PRIMARY, TEXT_SECONDARY, TEXT_DIM, centered_rect};

pub fn render_popup(frame: &mut Frame, app: &App) {
    let area = centered_rect(80, 80, frame.area());
    frame.render_widget(Clear, area);

    let block = Block::default()
        .title(Span::styled(" Search ", Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(ACCENT))
        .style(Style::default().bg(BG_DARK));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let chunks = Layout::vertical([
        Constraint::Length(1), // Search input
        Constraint::Length(1), // Spacer
        Constraint::Percentage(55), // Tracks
        Constraint::Percentage(45), // Albums / Artists / Playlists
    ]).split(inner);

    // Search input line
    let is_typing = app.input_mode == InputMode::Search;
    let cursor = if is_typing { "█" } else { "" };
    let input = Paragraph::new(Span::styled(
        format!(" / {}{}", app.search_query, cursor),
        Style::default().fg(if is_typing { ACCENT } else { TEXT_PRIMARY }),
    ));
    frame.render_widget(input, chunks[0]);

    if let Some(ref results) = app.search_results {
        // Tracks (top section, selectable)
        render_tracks(frame, app, results, chunks[2], !is_typing);

        // Bottom row: Albums | Artists | Playlists
        let bottom_cols = Layout::horizontal([
            Constraint::Percentage(34),
            Constraint::Percentage(33),
            Constraint::Percentage(33),
        ]).split(chunks[3]);

        render_albums(frame, results, bottom_cols[0]);
        render_artists(frame, results, bottom_cols[1]);
        render_playlists(frame, results, bottom_cols[2]);
    } else {
        frame.render_widget(
            Paragraph::new(Span::styled("  Type and press Enter to search", Style::default().fg(TEXT_DIM))),
            chunks[2],
        );
    }
}

fn render_tracks(
    frame: &mut Frame,
    app: &App,
    results: &crate::api::SearchResults,
    area: Rect,
    show_selection: bool,
) {
    let block = Block::default()
        .title(Span::styled(
            format!(" Tracks ({}) ", results.tracks.len()),
            Style::default().fg(ACCENT),
        ))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(ACCENT))
        .style(Style::default().bg(BG_DARK));

    if results.tracks.is_empty() {
        frame.render_widget(
            Paragraph::new(Span::styled("  No tracks found", Style::default().fg(TEXT_DIM)))
                .block(block),
            area,
        );
        return;
    }

    let items: Vec<ListItem> = results.tracks.iter().map(|t| {
        let duration = format_duration(t.duration_ms);
        ListItem::new(Line::from(vec![
            Span::styled(format!(" {}", t.name), Style::default().fg(TEXT_PRIMARY)),
            Span::styled(format!(" — {}", t.artist), Style::default().fg(TEXT_SECONDARY)),
            Span::styled(format!(" [{}]", duration), Style::default().fg(TEXT_DIM)),
        ]))
    }).collect();

    let list = List::new(items)
        .block(block)
        .highlight_style(Style::default().fg(BG_DARK).bg(ACCENT).add_modifier(Modifier::BOLD))
        .highlight_symbol("▸");

    let mut state = ListState::default();
    if show_selection {
        state.select(Some(app.search_selected_idx));
    }
    frame.render_stateful_widget(list, area, &mut state);
}

fn render_albums(frame: &mut Frame, results: &crate::api::SearchResults, area: Rect) {
    let block = Block::default()
        .title(Span::styled(
            format!(" Albums ({}) ", results.albums.len()),
            Style::default().fg(TEXT_SECONDARY),
        ))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(BG_SURFACE))
        .style(Style::default().bg(BG_DARK));

    let items: Vec<ListItem> = results.albums.iter().map(|a| {
        ListItem::new(Line::from(vec![
            Span::styled(format!(" {}", a.name), Style::default().fg(TEXT_PRIMARY)),
            Span::styled(format!(" — {}", a.artist), Style::default().fg(TEXT_DIM)),
        ]))
    }).collect();

    frame.render_widget(List::new(items).block(block), area);
}

fn render_artists(frame: &mut Frame, results: &crate::api::SearchResults, area: Rect) {
    let block = Block::default()
        .title(Span::styled(
            format!(" Artists ({}) ", results.artists.len()),
            Style::default().fg(TEXT_SECONDARY),
        ))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(BG_SURFACE))
        .style(Style::default().bg(BG_DARK));

    let items: Vec<ListItem> = results.artists.iter().map(|a| {
        ListItem::new(Span::styled(format!(" {}", a.name), Style::default().fg(TEXT_PRIMARY)))
    }).collect();

    frame.render_widget(List::new(items).block(block), area);
}

fn render_playlists(frame: &mut Frame, results: &crate::api::SearchResults, area: Rect) {
    let block = Block::default()
        .title(Span::styled(
            format!(" Playlists ({}) ", results.playlists.len()),
            Style::default().fg(TEXT_SECONDARY),
        ))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(BG_SURFACE))
        .style(Style::default().bg(BG_DARK));

    let items: Vec<ListItem> = results.playlists.iter().map(|p| {
        ListItem::new(Line::from(vec![
            Span::styled(format!(" {}", p.name), Style::default().fg(TEXT_PRIMARY)),
            Span::styled(format!(" by {}", p.owner), Style::default().fg(TEXT_DIM)),
        ]))
    }).collect();

    frame.render_widget(List::new(items).block(block), area);
}

fn format_duration(ms: u64) -> String {
    let total_secs = ms / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{}:{:02}", mins, secs)
}
