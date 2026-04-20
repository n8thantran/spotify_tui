mod playback;
mod library;
mod search;
mod queue;

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Tabs, Clear},
};

use crate::app::{App, Page, Popup, InputMode};

// Color palette
pub const ACCENT: Color = Color::Rgb(30, 215, 96);  // Spotify green
pub const BG_DARK: Color = Color::Rgb(18, 18, 18);
pub const BG_SURFACE: Color = Color::Rgb(40, 40, 40);
pub const TEXT_PRIMARY: Color = Color::White;
pub const TEXT_SECONDARY: Color = Color::Rgb(179, 179, 179);
pub const TEXT_DIM: Color = Color::Rgb(100, 100, 100);

pub fn render(frame: &mut Frame, app: &App) {
    // Fill background
    let bg = Block::default().style(Style::default().bg(BG_DARK));
    frame.render_widget(bg, frame.area());

    let chunks = Layout::vertical([
        Constraint::Length(1),  // Tab bar
        Constraint::Min(0),    // Main content
        Constraint::Length(4), // Now playing bar
        Constraint::Length(1), // Status bar
    ]).split(frame.area());

    render_tabs(frame, app, chunks[0]);

    match app.page {
        Page::NowPlaying => playback::render_now_playing_page(frame, app, chunks[1]),
        Page::Library => library::render(frame, app, chunks[1]),
        Page::Queue => queue::render(frame, app, chunks[1]),
    }

    playback::render_playback_bar(frame, app, chunks[2]);
    render_status_bar(frame, app, chunks[3]);

    // Render popups on top
    match app.popup {
        Popup::DeviceSelect => render_device_popup(frame, app),
        Popup::Search => search::render_popup(frame, app),
        Popup::None => {}
    }
}

fn render_tabs(frame: &mut Frame, app: &App, area: Rect) {
    let titles = vec!["1:Now Playing", "2:Library", "z:Queue"];
    let selected = match app.page {
        Page::NowPlaying => 0,
        Page::Library => 1,
        Page::Queue => 2,
    };

    let tabs = Tabs::new(titles)
        .select(selected)
        .style(Style::default().fg(TEXT_DIM).bg(BG_SURFACE))
        .highlight_style(Style::default().fg(ACCENT).add_modifier(Modifier::BOLD))
        .divider(Span::styled(" │ ", Style::default().fg(TEXT_DIM)));

    frame.render_widget(tabs, area);
}

fn render_status_bar(frame: &mut Frame, app: &App, area: Rect) {
    let msg = if let Some((ref msg, _)) = app.status_message {
        msg.clone()
    } else if app.input_mode == InputMode::Search {
        format!(" / {}_", app.search_query)
    } else {
        " q:quit  space:play/pause  n/p:next/prev  /:search  D:devices  +/-:vol  tab:focus".to_string()
    };

    let style = if app.input_mode == InputMode::Search {
        Style::default().fg(Color::Yellow).bg(BG_SURFACE)
    } else {
        Style::default().fg(TEXT_DIM).bg(BG_SURFACE)
    };

    let paragraph = Paragraph::new(Line::from(Span::styled(msg, style)));
    frame.render_widget(paragraph, area);
}

fn render_device_popup(frame: &mut Frame, app: &App) {
    let area = centered_rect(50, 40, frame.area());

    frame.render_widget(Clear, area);

    let block = Block::default()
        .title(Span::styled(
            " Devices ",
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(ACCENT))
        .style(Style::default().bg(BG_SURFACE));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    if app.devices.is_empty() {
        let msg = Paragraph::new(Span::styled(
            "  No devices found. Start Spotify on a device first.",
            Style::default().fg(TEXT_DIM),
        ));
        frame.render_widget(msg, inner);
        return;
    }

    let items: Vec<Line> = app.devices.iter().enumerate().map(|(i, d)| {
        let marker = if d.is_active { " ▶ " } else { "   " };
        let selected = i == app.device_selected_idx;
        let style = if selected {
            Style::default().fg(BG_DARK).bg(ACCENT).add_modifier(Modifier::BOLD)
        } else if d.is_active {
            Style::default().fg(ACCENT)
        } else {
            Style::default().fg(TEXT_PRIMARY)
        };
        Line::from(Span::styled(
            format!("{}{} ({})", marker, d.name, d.device_type),
            style,
        ))
    }).collect();

    let paragraph = Paragraph::new(items);
    frame.render_widget(paragraph, inner);
}

pub fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::vertical([
        Constraint::Percentage((100 - percent_y) / 2),
        Constraint::Percentage(percent_y),
        Constraint::Percentage((100 - percent_y) / 2),
    ]).split(r);

    Layout::horizontal([
        Constraint::Percentage((100 - percent_x) / 2),
        Constraint::Percentage(percent_x),
        Constraint::Percentage((100 - percent_x) / 2),
    ]).split(popup_layout[1])[1]
}

