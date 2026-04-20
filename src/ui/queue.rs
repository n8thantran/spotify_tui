use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::Span,
    widgets::{Block, Borders, List, ListItem, ListState},
};

use crate::app::App;
use super::{ACCENT, BG_DARK, TEXT_PRIMARY, TEXT_DIM};

pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .title(Span::styled(
            format!(" Queue ({} tracks) ", app.queue.len()),
            Style::default().fg(ACCENT),
        ))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(ACCENT))
        .style(Style::default().bg(BG_DARK));

    if app.queue.is_empty() {
        let msg = List::new(vec![
            ListItem::new(Span::styled("  Queue is empty", Style::default().fg(TEXT_DIM))),
        ]).block(block);
        frame.render_widget(msg, area);
        return;
    }

    let items: Vec<ListItem> = app.queue.iter().enumerate().map(|(i, t)| {
        let duration = format_duration(t.duration_ms);
        ListItem::new(Span::styled(
            format!(" {:<4}{:<45}{:<30}{}", i + 1, truncate(&t.name, 43), truncate(&t.artist, 28), duration),
            Style::default().fg(TEXT_PRIMARY),
        ))
    }).collect();

    let list = List::new(items)
        .block(block)
        .highlight_style(Style::default().fg(BG_DARK).bg(ACCENT).add_modifier(Modifier::BOLD))
        .highlight_symbol("▸");

    let mut state = ListState::default();
    state.select(Some(app.queue_selected_idx));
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
