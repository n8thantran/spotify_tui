use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::app::{App, InputMode};

/// Describes an action the app should take in response to input.
#[derive(Debug, Clone)]
pub enum Action {
    Quit,
    TogglePlayback,
    NextTrack,
    PreviousTrack,
    VolumeUp,
    VolumeDown,
    SeekForward,
    SeekBackward,
    ToggleShuffle,
    CycleRepeat,
    SelectNext,
    SelectPrev,
    PageDown,
    PageUp,
    JumpTop,
    JumpBottom,
    Enter,
    FocusNext,
    FocusPrev,
    Back,
    GoLibrary,
    GoSearch,
    GoQueue,
    GoNowPlaying,
    DeviceSwitch,
    AddToQueue,
    StartSearch,
    SearchInput(char),
    SearchBackspace,
    SearchSubmit,
    Escape,
    Refresh,
    Noop,
}

pub fn handle_key_event(key: KeyEvent, app: &App) -> Action {
    // In search input mode, capture text
    if app.input_mode == InputMode::Search {
        return match key.code {
            KeyCode::Enter => Action::SearchSubmit,
            KeyCode::Esc => Action::Escape,
            KeyCode::Backspace => Action::SearchBackspace,
            KeyCode::Char(c) => Action::SearchInput(c),
            _ => Action::Noop,
        };
    }

    // Normal mode keybindings (matching spotify_player defaults)
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);

    match key.code {
        // Quit
        KeyCode::Char('q') => Action::Quit,
        KeyCode::Char('c') if ctrl => Action::Quit,

        // Playback
        KeyCode::Char(' ') => Action::TogglePlayback,
        KeyCode::Char('n') => Action::NextTrack,
        KeyCode::Char('p') => Action::PreviousTrack,
        KeyCode::Char('+') | KeyCode::Char('=') => Action::VolumeUp,
        KeyCode::Char('-') => Action::VolumeDown,
        KeyCode::Char('>') => Action::SeekForward,
        KeyCode::Char('<') => Action::SeekBackward,
        KeyCode::Char('s') if ctrl => Action::ToggleShuffle,
        KeyCode::Char('r') if ctrl => Action::CycleRepeat,
        KeyCode::Char('r') => Action::Refresh,

        // Navigation
        KeyCode::Char('j') | KeyCode::Down => Action::SelectNext,
        KeyCode::Char('k') | KeyCode::Up => Action::SelectPrev,
        KeyCode::Char('f') if ctrl => Action::PageDown,
        KeyCode::Char('b') if ctrl => Action::PageUp,
        KeyCode::Char('g') => Action::JumpTop, // simplified from gg
        KeyCode::Char('G') | KeyCode::End => Action::JumpBottom,
        KeyCode::Enter => Action::Enter,
        KeyCode::Tab => Action::FocusNext,
        KeyCode::BackTab => Action::FocusPrev,
        KeyCode::Backspace => Action::Back,
        KeyCode::Esc => Action::Escape,

        // Pages
        KeyCode::Char('1') => Action::GoNowPlaying,
        KeyCode::Char('2') => Action::GoLibrary,
        KeyCode::Char('z') => Action::GoQueue,

        // Search
        KeyCode::Char('/') => Action::StartSearch,

        // Device switching
        KeyCode::Char('D') => Action::DeviceSwitch,

        // Queue
        KeyCode::Char('Z') => Action::AddToQueue,

        _ => Action::Noop,
    }
}
