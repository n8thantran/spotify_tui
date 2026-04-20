use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect, Alignment},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Gauge, Paragraph},
};

use crate::app::App;
use super::{ACCENT, BG_DARK, BG_SURFACE, TEXT_PRIMARY, TEXT_SECONDARY, TEXT_DIM};

pub fn render_playback_bar(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(BG_SURFACE))
        .style(Style::default().bg(BG_DARK));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ]).split(inner);

    if let Some(ref pb) = app.playback {
        if let Some(ref track) = pb.track {
            let playing_indicator = if pb.is_playing { "▶" } else { "⏸" };
            let track_line = Line::from(vec![
                Span::styled(format!(" {} ", playing_indicator), Style::default().fg(ACCENT)),
                Span::styled(&track.name, Style::default().fg(TEXT_PRIMARY).add_modifier(Modifier::BOLD)),
            ]);
            frame.render_widget(Paragraph::new(track_line), chunks[0]);

            let info_line = Line::from(vec![
                Span::styled("   ", Style::default()),
                Span::styled(&track.artist, Style::default().fg(TEXT_SECONDARY)),
                Span::styled(" — ", Style::default().fg(TEXT_DIM)),
                Span::styled(&track.album, Style::default().fg(TEXT_DIM)),
            ]);
            frame.render_widget(Paragraph::new(info_line), chunks[1]);

            let duration_ms = track.duration_ms.max(1);
            let progress = (app.progress_ms as f64 / duration_ms as f64).min(1.0);
            let elapsed = format_duration(app.progress_ms);
            let total = format_duration(duration_ms);

            let shuffle = if pb.shuffle { " ⤮" } else { "" };
            let repeat = match pb.repeat.as_str() {
                "Track" => " ↻1",
                "Context" => " ↻",
                _ => "",
            };
            let vol = pb.volume_percent.map(|v| format!(" vol:{}%", v)).unwrap_or_default();
            let label = format!(" {} / {}{}{}{}", elapsed, total, shuffle, repeat, vol);

            let gauge = Gauge::default()
                .gauge_style(Style::default().fg(ACCENT).bg(BG_SURFACE))
                .ratio(progress)
                .label(Span::styled(label, Style::default().fg(TEXT_PRIMARY)));

            frame.render_widget(gauge, chunks[2]);
        } else {
            frame.render_widget(
                Paragraph::new(Span::styled(" No track playing", Style::default().fg(TEXT_DIM))),
                chunks[0],
            );
        }
    } else {
        frame.render_widget(
            Paragraph::new(Span::styled(
                " No active playback — press 'r' to refresh or 'D' to select a device",
                Style::default().fg(TEXT_DIM),
            )),
            chunks[0],
        );
    }
}

pub fn render_now_playing_page(frame: &mut Frame, app: &App, area: Rect) {
    // No border — let the content breathe
    let bg = Block::default().style(Style::default().bg(BG_DARK));
    frame.render_widget(bg, area);

    if let Some(ref pb) = app.playback {
        if let Some(ref track) = pb.track {
            let has_art = app.album_art.is_some();
            let art_height = if has_art { app.album_art.as_ref().map(|a| a.len() as u16).unwrap_or(0) } else { 0 };
            let art_width: u16 = if has_art { app.album_art.as_ref().map(|a| a.first().map(|r| r.len() as u16).unwrap_or(0)).unwrap_or(0) } else { 0 };

            // Total content height: art + gap + track + artist + album + gap + status
            let content_height = art_height + 1 + 1 + 1 + 1 + 1 + 1;
            let v_pad = area.height.saturating_sub(content_height) / 2;
            let h_pad = area.width.saturating_sub(art_width.max(40)) / 2;

            // Center vertically
            let vert = Layout::vertical([
                Constraint::Length(v_pad),
                Constraint::Length(content_height),
                Constraint::Min(0),
            ]).split(area);

            // Center horizontally
            let horiz = Layout::horizontal([
                Constraint::Length(h_pad),
                Constraint::Length(art_width.max(40)),
                Constraint::Min(0),
            ]).split(vert[1]);

            let center = horiz[1];

            if has_art {
                let art_area = Rect { x: center.x, y: center.y, width: art_width, height: art_height };

                if let Some(ref art_rows) = app.album_art {
                    let art_text: Vec<Line> = art_rows
                        .iter()
                        .map(|row| {
                            let spans: Vec<Span> = row
                                .iter()
                                .map(|(top, bot)| {
                                    Span::styled(
                                        "\u{2580}",
                                        Style::default()
                                            .fg(Color::Rgb(top[0], top[1], top[2]))
                                            .bg(Color::Rgb(bot[0], bot[1], bot[2])),
                                    )
                                })
                                .collect();
                            Line::from(spans)
                        })
                        .collect();
                    frame.render_widget(Paragraph::new(art_text), art_area);
                }
            }

            // Text below art (or centered if no art)
            let text_y = center.y + if has_art { art_height + 1 } else { 0 };
            let text_area = Rect { x: center.x, y: text_y, width: center.width, height: 6 };
            let text_chunks = Layout::vertical([
                Constraint::Length(1), // track name
                Constraint::Length(1), // artist
                Constraint::Length(1), // album
                Constraint::Length(1), // spacer
                Constraint::Length(1), // status
                Constraint::Min(0),
            ]).split(text_area);

            frame.render_widget(
                Paragraph::new(Span::styled(&track.name, Style::default().fg(TEXT_PRIMARY).add_modifier(Modifier::BOLD)))
                    .alignment(Alignment::Center),
                text_chunks[0],
            );
            frame.render_widget(
                Paragraph::new(Span::styled(&track.artist, Style::default().fg(ACCENT)))
                    .alignment(Alignment::Center),
                text_chunks[1],
            );
            frame.render_widget(
                Paragraph::new(Span::styled(&track.album, Style::default().fg(TEXT_SECONDARY)))
                    .alignment(Alignment::Center),
                text_chunks[2],
            );

            let playing = if pb.is_playing { "▶ Playing" } else { "⏸ Paused" };
            let shuffle_str = if pb.shuffle { " │ Shuffle" } else { "" };
            let repeat_str = if pb.repeat != "Off" { format!(" │ Repeat: {}", pb.repeat) } else { String::new() };
            let device_str = pb.device.as_ref().map(|d| format!(" │ {}", d.name)).unwrap_or_default();

            frame.render_widget(
                Paragraph::new(Span::styled(
                    format!("{}{}{}{}", playing, shuffle_str, repeat_str, device_str),
                    Style::default().fg(TEXT_DIM),
                )).alignment(Alignment::Center),
                text_chunks[4],
            );
        }
    } else {
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(""),
                Line::from(Span::styled("No active playback", Style::default().fg(TEXT_DIM))),
                Line::from(""),
                Line::from(Span::styled(
                    "Start playing on any Spotify device, then press 'r' to refresh",
                    Style::default().fg(TEXT_DIM),
                )),
            ]).alignment(Alignment::Center),
            area,
        );
    }
}

fn format_duration(ms: u64) -> String {
    let total_secs = ms / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{}:{:02}", mins, secs)
}
