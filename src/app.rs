use anyhow::Result;
use crossterm::event::{self, Event, KeyEventKind};
use ratatui::DefaultTerminal;
use rspotify::AuthCodeSpotify;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

use crate::api::{self, DeviceInfo, PlaybackState, SearchResults, TrackInfo, PlaylistInfo, AlbumInfo, ArtistInfo};
use crate::input::{self, Action};
use crate::player::{PlayerEvent, SpotifyPlayer};
use crate::ui;

const TICK_RATE: Duration = Duration::from_millis(250);
const POLL_INTERVAL: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq)]
pub enum Page {
    NowPlaying,
    Library,
    Queue,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InputMode {
    Normal,
    Search,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FocusedPanel {
    Playlists,
    Albums,
    Artists,
    Tracks,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Popup {
    None,
    DeviceSelect,
    Search,
}

pub struct App {
    pub spotify: AuthCodeSpotify,
    pub player: SpotifyPlayer,
    pub player_events: mpsc::UnboundedReceiver<PlayerEvent>,

    // State
    pub running: bool,
    pub page: Page,
    pub input_mode: InputMode,
    pub focused_panel: FocusedPanel,
    pub popup: Popup,

    // Playback
    pub playback: Option<PlaybackState>,
    pub last_poll: Instant,
    pub progress_ms: u64,
    pub last_progress_update: Instant,

    // Library
    pub playlists: Vec<PlaylistInfo>,
    pub albums: Vec<AlbumInfo>,
    pub artists: Vec<ArtistInfo>,
    pub playlist_tracks: Vec<TrackInfo>,
    pub selected_playlist_idx: usize,
    pub selected_album_idx: usize,
    pub selected_artist_idx: usize,
    pub selected_track_idx: usize,

    // Search
    pub search_query: String,
    pub search_results: Option<SearchResults>,
    pub search_selected_idx: usize,

    // Queue
    pub queue: Vec<TrackInfo>,
    pub queue_selected_idx: usize,

    // Devices
    pub devices: Vec<DeviceInfo>,
    pub device_selected_idx: usize,

    // Album art - stored as rows of (top_rgb, bottom_rgb) pixel pairs for half-block rendering
    pub album_art: Option<Vec<Vec<([u8; 3], [u8; 3])>>>,
    pub album_art_url: Option<String>,
    art_tx: mpsc::UnboundedSender<Vec<Vec<([u8; 3], [u8; 3])>>>,
    art_rx: mpsc::UnboundedReceiver<Vec<Vec<([u8; 3], [u8; 3])>>>,

    // Status message
    pub status_message: Option<(String, Instant)>,
}

impl App {
    pub fn new(
        spotify: AuthCodeSpotify,
        player: SpotifyPlayer,
        player_events: mpsc::UnboundedReceiver<PlayerEvent>,
    ) -> Self {
        let (art_tx, art_rx) = mpsc::unbounded_channel();
        Self {
            spotify,
            player,
            player_events,
            running: true,
            page: Page::NowPlaying,
            input_mode: InputMode::Normal,
            focused_panel: FocusedPanel::Playlists,
            popup: Popup::None,
            playback: None,
            last_poll: Instant::now() - POLL_INTERVAL,
            progress_ms: 0,
            last_progress_update: Instant::now(),
            playlists: vec![],
            albums: vec![],
            artists: vec![],
            playlist_tracks: vec![],
            selected_playlist_idx: 0,
            selected_album_idx: 0,
            selected_artist_idx: 0,
            selected_track_idx: 0,
            search_query: String::new(),
            search_results: None,
            search_selected_idx: 0,
            queue: vec![],
            queue_selected_idx: 0,
            devices: vec![],
            device_selected_idx: 0,
            album_art: None,
            album_art_url: None,
            art_tx,
            art_rx,
            status_message: None,
        }
    }

    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.status_message = Some((msg.into(), Instant::now()));
    }

    fn current_list_len(&self) -> usize {
        if self.popup == Popup::Search {
            return self.search_results.as_ref()
                .map(|r| r.tracks.len())
                .unwrap_or(0);
        }
        match self.page {
            Page::Library => match self.focused_panel {
                FocusedPanel::Playlists => self.playlists.len(),
                FocusedPanel::Albums => self.albums.len(),
                FocusedPanel::Artists => self.artists.len(),
                FocusedPanel::Tracks => self.playlist_tracks.len(),
            },
            Page::Queue => self.queue.len(),
            _ => 0,
        }
    }

    fn selected_idx_mut(&mut self) -> &mut usize {
        if self.popup == Popup::Search {
            return &mut self.search_selected_idx;
        }
        match self.page {
            Page::Library => match self.focused_panel {
                FocusedPanel::Playlists => &mut self.selected_playlist_idx,
                FocusedPanel::Albums => &mut self.selected_album_idx,
                FocusedPanel::Artists => &mut self.selected_artist_idx,
                FocusedPanel::Tracks => &mut self.selected_track_idx,
            },
            Page::Queue => &mut self.queue_selected_idx,
            _ => &mut self.selected_playlist_idx,
        }
    }

    pub async fn run(&mut self) -> Result<()> {
        let mut terminal = ratatui::init();

        // Initial data load
        self.poll_playback().await;

        let result = self.event_loop(&mut terminal).await;

        ratatui::restore();
        result
    }

    async fn event_loop(&mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        while self.running {
            // Render
            terminal.draw(|frame| ui::render(frame, self))?;

            // Update progress locally if playing
            if let Some(ref pb) = self.playback {
                if pb.is_playing {
                    let elapsed = self.last_progress_update.elapsed().as_millis() as u64;
                    self.progress_ms += elapsed;
                }
            }
            self.last_progress_update = Instant::now();

            // Poll playback state periodically
            if self.last_poll.elapsed() >= POLL_INTERVAL {
                self.poll_playback().await;
                self.last_poll = Instant::now();
            }

            // Handle crossterm events
            if event::poll(TICK_RATE)? {
                if let Event::Key(key) = event::read()? {
                    if key.kind == KeyEventKind::Press {
                        let action = input::handle_key_event(key, self);
                        self.handle_action(action).await;
                    }
                }
            }

            // Drain player events
            while let Ok(PlayerEvent::Stopped) = self.player_events.try_recv() {
                self.set_status("Player stopped");
            }

            // Check for album art updates
            if let Ok(art) = self.art_rx.try_recv() {
                self.album_art = Some(art);
            }

            // Clear old status messages
            if let Some((_, when)) = &self.status_message {
                if when.elapsed() > Duration::from_secs(3) {
                    self.status_message = None;
                }
            }
        }

        Ok(())
    }

    async fn poll_playback(&mut self) {
        match api::get_playback_state(&self.spotify).await {
            Ok(Some(state)) => {
                self.progress_ms = state.progress_ms.unwrap_or(0);
                // Check if album art changed - fetch in background
                let new_art_url = state.album_art_url.clone();
                if new_art_url != self.album_art_url {
                    self.album_art_url = new_art_url.clone();
                    if let Some(url) = new_art_url {
                        let tx = self.art_tx.clone();
                        tokio::spawn(async move {
                            if let Ok(bytes) = api::fetch_image(&url).await {
                                let art = image_to_halfblocks(&bytes, 32, 16);
                                let _ = tx.send(art);
                            }
                        });
                    } else {
                        self.album_art = None;
                    }
                }
                self.playback = Some(state);
            }
            Ok(None) => {
                self.playback = None;
                self.album_art = None;
                self.album_art_url = None;
            }
            Err(e) => {
                tracing::error!("Failed to poll playback: {}", e);
            }
        }
    }

    async fn handle_action(&mut self, action: Action) {
        match action {
            Action::Quit => {
                self.player.shutdown();
                self.running = false;
            }
            Action::TogglePlayback => {
                if let Some(ref pb) = self.playback {
                    let is_playing = pb.is_playing;
                    let device_id = pb.device.as_ref().and_then(|d| d.id.clone());
                    if let Err(e) = api::toggle_playback(&self.spotify, is_playing, device_id.as_deref()).await {
                        self.set_status(format!("Error: {}", e));
                    } else {
                        self.poll_playback().await;
                    }
                }
            }
            Action::NextTrack => {
                let device_id = self.playback.as_ref()
                    .and_then(|p| p.device.as_ref())
                    .and_then(|d| d.id.clone());
                if let Err(e) = api::next_track(&self.spotify, device_id.as_deref()).await {
                    self.set_status(format!("Error: {}", e));
                } else {
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    self.poll_playback().await;
                }
            }
            Action::PreviousTrack => {
                let device_id = self.playback.as_ref()
                    .and_then(|p| p.device.as_ref())
                    .and_then(|d| d.id.clone());
                if let Err(e) = api::prev_track(&self.spotify, device_id.as_deref()).await {
                    self.set_status(format!("Error: {}", e));
                } else {
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    self.poll_playback().await;
                }
            }
            Action::VolumeUp => {
                if let Some(ref mut pb) = self.playback {
                    let vol = pb.volume_percent.unwrap_or(50).min(95) + 5;
                    let device_id = pb.device.as_ref().and_then(|d| d.id.clone());
                    // Update local state immediately for responsiveness
                    pb.volume_percent = Some(vol);
                    let spotify = self.spotify.clone();
                    tokio::spawn(async move {
                        let _ = api::set_volume(&spotify, vol as u8, device_id.as_deref()).await;
                    });
                }
            }
            Action::VolumeDown => {
                if let Some(ref mut pb) = self.playback {
                    let vol = pb.volume_percent.unwrap_or(50).saturating_sub(5);
                    let device_id = pb.device.as_ref().and_then(|d| d.id.clone());
                    pb.volume_percent = Some(vol);
                    let spotify = self.spotify.clone();
                    tokio::spawn(async move {
                        let _ = api::set_volume(&spotify, vol as u8, device_id.as_deref()).await;
                    });
                }
            }
            Action::SeekForward => {
                if let Some(ref pb) = self.playback {
                    let pos = self.progress_ms + 5000;
                    let device_id = pb.device.as_ref().and_then(|d| d.id.clone());
                    if let Err(e) = api::seek_track(&self.spotify, pos, device_id.as_deref()).await {
                        self.set_status(format!("Error: {}", e));
                    } else {
                        self.progress_ms = pos;
                    }
                }
            }
            Action::SeekBackward => {
                if let Some(ref pb) = self.playback {
                    let pos = self.progress_ms.saturating_sub(5000);
                    let device_id = pb.device.as_ref().and_then(|d| d.id.clone());
                    if let Err(e) = api::seek_track(&self.spotify, pos, device_id.as_deref()).await {
                        self.set_status(format!("Error: {}", e));
                    } else {
                        self.progress_ms = pos;
                    }
                }
            }
            Action::ToggleShuffle => {
                if let Some(ref pb) = self.playback {
                    let shuffle = pb.shuffle;
                    let device_id = pb.device.as_ref().and_then(|d| d.id.clone());
                    if let Err(e) = api::toggle_shuffle(&self.spotify, shuffle, device_id.as_deref()).await {
                        self.set_status(format!("Error: {}", e));
                    } else {
                        self.poll_playback().await;
                    }
                }
            }
            Action::CycleRepeat => {
                if let Some(ref pb) = self.playback {
                    let repeat = pb.repeat.clone();
                    let device_id = pb.device.as_ref().and_then(|d| d.id.clone());
                    if let Err(e) = api::cycle_repeat(&self.spotify, &repeat, device_id.as_deref()).await {
                        self.set_status(format!("Error: {}", e));
                    } else {
                        self.poll_playback().await;
                    }
                }
            }
            Action::SelectNext => {
                if self.popup == Popup::DeviceSelect {
                    let len = self.devices.len();
                    if len > 0 {
                        self.device_selected_idx = (self.device_selected_idx + 1).min(len - 1);
                    }
                } else {
                    let len = self.current_list_len();
                    if len > 0 {
                        let idx = self.selected_idx_mut();
                        *idx = (*idx + 1).min(len - 1);
                    }
                }
            }
            Action::SelectPrev => {
                if self.popup == Popup::DeviceSelect {
                    self.device_selected_idx = self.device_selected_idx.saturating_sub(1);
                } else {
                    let idx = self.selected_idx_mut();
                    *idx = idx.saturating_sub(1);
                }
            }
            Action::PageDown => {
                let len = self.current_list_len();
                if len > 0 {
                    let idx = self.selected_idx_mut();
                    *idx = (*idx + 10).min(len - 1);
                }
            }
            Action::PageUp => {
                let idx = self.selected_idx_mut();
                *idx = idx.saturating_sub(10);
            }
            Action::JumpTop => {
                let idx = self.selected_idx_mut();
                *idx = 0;
            }
            Action::JumpBottom => {
                let len = self.current_list_len();
                if len > 0 {
                    let idx = self.selected_idx_mut();
                    *idx = len - 1;
                }
            }
            Action::Enter => {
                self.handle_enter().await;
            }
            Action::FocusNext => {
                let has_tracks = !self.playlist_tracks.is_empty();
                self.focused_panel = match self.focused_panel {
                    FocusedPanel::Playlists => FocusedPanel::Albums,
                    FocusedPanel::Albums => FocusedPanel::Artists,
                    FocusedPanel::Artists => if has_tracks { FocusedPanel::Tracks } else { FocusedPanel::Playlists },
                    FocusedPanel::Tracks => FocusedPanel::Playlists,
                };
            }
            Action::FocusPrev => {
                let has_tracks = !self.playlist_tracks.is_empty();
                self.focused_panel = match self.focused_panel {
                    FocusedPanel::Playlists => if has_tracks { FocusedPanel::Tracks } else { FocusedPanel::Artists },
                    FocusedPanel::Albums => FocusedPanel::Playlists,
                    FocusedPanel::Artists => FocusedPanel::Albums,
                    FocusedPanel::Tracks => FocusedPanel::Artists,
                };
            }
            Action::Back => {
                if self.page == Page::Library && self.focused_panel == FocusedPanel::Tracks {
                    self.focused_panel = FocusedPanel::Playlists;
                    self.playlist_tracks.clear();
                }
            }
            Action::GoLibrary => {
                self.page = Page::Library;
                self.focused_panel = FocusedPanel::Playlists;
                if self.playlists.is_empty() {
                    self.load_library().await;
                }
            }
            Action::GoSearch => {
                self.popup = Popup::Search;
                self.input_mode = InputMode::Search;
                self.search_query.clear();
            }
            Action::GoQueue => {
                self.page = Page::Queue;
                self.load_queue().await;
            }
            Action::GoNowPlaying => {
                self.page = Page::NowPlaying;
                self.poll_playback().await;
            }
            Action::DeviceSwitch => {
                self.load_devices().await;
                self.popup = Popup::DeviceSelect;
                self.device_selected_idx = 0;
            }
            Action::AddToQueue => {
                self.add_selected_to_queue().await;
            }
            Action::StartSearch => {
                self.popup = Popup::Search;
                self.input_mode = InputMode::Search;
                self.search_query.clear();
            }
            Action::SearchInput(c) => {
                self.search_query.push(c);
            }
            Action::SearchBackspace => {
                self.search_query.pop();
            }
            Action::SearchSubmit => {
                self.input_mode = InputMode::Normal;
                let query = self.search_query.clone();
                if !query.is_empty() {
                    self.execute_search(&query).await;
                }
            }
            Action::Escape => {
                if self.popup != Popup::None {
                    self.popup = Popup::None;
                } else if self.input_mode == InputMode::Search {
                    self.input_mode = InputMode::Normal;
                }
            }
            Action::Refresh => {
                self.poll_playback().await;
                self.set_status("Refreshed");
            }
            Action::Noop => {}
        }
    }

    async fn handle_enter(&mut self) {
        tracing::debug!(
            "handle_enter: page={:?} panel={:?} playlists={} albums={} artists={}",
            self.page, self.focused_panel, self.playlists.len(),
            self.albums.len(), self.artists.len()
        );

        // Handle search popup Enter (play selected track)
        if self.popup == Popup::Search && self.input_mode == InputMode::Normal {
            if let Some(ref results) = self.search_results {
                if let Some(track) = results.tracks.get(self.search_selected_idx) {
                    let uri = track.uri.clone();
                    let name = track.name.clone();
                    if !uri.is_empty() {
                        let device_id = self.playback.as_ref()
                            .and_then(|p| p.device.as_ref())
                            .and_then(|d| d.id.clone());
                        if let Err(e) = api::play_track_uris(&self.spotify, vec![uri], device_id.as_deref()).await {
                            self.set_status(format!("Error: {}", e));
                        } else {
                            self.set_status(format!("Playing {}", name));
                            self.popup = Popup::None;
                            tokio::time::sleep(Duration::from_millis(300)).await;
                            self.poll_playback().await;
                        }
                    }
                }
            }
            return;
        }

        if self.popup == Popup::DeviceSelect {
            if let Some(device) = self.devices.get(self.device_selected_idx) {
                if let Some(ref id) = device.id {
                    let id = id.clone();
                    let name = device.name.clone();
                    if let Err(e) = api::transfer_playback(&self.spotify, &id).await {
                        self.set_status(format!("Error: {}", e));
                    } else {
                        self.set_status(format!("Switched to {}", name));
                        self.popup = Popup::None;
                        tokio::time::sleep(Duration::from_millis(500)).await;
                        self.poll_playback().await;
                    }
                }
            }
            return;
        }

        match self.page {
            Page::Library => {
                match self.focused_panel {
                    FocusedPanel::Playlists => {
                        if self.playlists.is_empty() {
                            self.set_status("No playlists loaded. Loading library...");
                            self.load_library().await;
                            return;
                        }
                        if let Some(playlist) = self.playlists.get(self.selected_playlist_idx) {
                            let id = playlist.id.clone();
                            self.set_status(format!("Loading {}...", playlist.name));
                            match api::get_playlist_tracks(&self.spotify, &id).await {
                                Ok(tracks) => {
                                    self.playlist_tracks = tracks;
                                    self.focused_panel = FocusedPanel::Tracks;
                                    self.selected_track_idx = 0;
                                }
                                Err(e) => self.set_status(format!("Error: {}", e)),
                            }
                        }
                    }
                    FocusedPanel::Tracks => {
                        if let Some(track) = self.playlist_tracks.get(self.selected_track_idx) {
                            let name = track.name.clone();
                            let device_id = self.playback.as_ref()
                                .and_then(|p| p.device.as_ref())
                                .and_then(|d| d.id.clone());
                            let uris: Vec<String> = self.playlist_tracks[self.selected_track_idx..]
                                .iter()
                                .map(|t| t.uri.clone())
                                .filter(|u| !u.is_empty())
                                .collect();
                            if !uris.is_empty() {
                                if let Err(e) = api::play_track_uris(&self.spotify, uris, device_id.as_deref()).await {
                                    self.set_status(format!("Error: {}", e));
                                } else {
                                    self.set_status(format!("Playing {}", name));
                                    tokio::time::sleep(Duration::from_millis(300)).await;
                                    self.poll_playback().await;
                                }
                            }
                        }
                    }
                    FocusedPanel::Albums => {
                        if let Some(album) = self.albums.get(self.selected_album_idx) {
                            let id = album.id.clone();
                            self.set_status(format!("Loading {}...", album.name));
                            match api::get_album_tracks(&self.spotify, &id).await {
                                Ok(tracks) => {
                                    self.playlist_tracks = tracks;
                                    self.focused_panel = FocusedPanel::Tracks;
                                    self.selected_track_idx = 0;
                                }
                                Err(e) => self.set_status(format!("Error: {}", e)),
                            }
                        }
                    }
                    FocusedPanel::Artists => {
                        if let Some(artist) = self.artists.get(self.selected_artist_idx) {
                            let id = artist.id.clone();
                            self.set_status(format!("Loading top tracks for {}...", artist.name));
                            match api::get_artist_top_tracks(&self.spotify, &id).await {
                                Ok(tracks) => {
                                    self.playlist_tracks = tracks;
                                    self.focused_panel = FocusedPanel::Tracks;
                                    self.selected_track_idx = 0;
                                }
                                Err(e) => self.set_status(format!("Error: {}", e)),
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    async fn load_library(&mut self) {
        self.set_status("Loading library...");
        match api::get_user_playlists(&self.spotify).await {
            Ok(p) => self.playlists = p,
            Err(e) => {
                self.set_status(format!("Error loading playlists: {}", e));
                return;
            }
        }
        match api::get_saved_albums(&self.spotify).await {
            Ok(a) => self.albums = a,
            Err(e) => tracing::error!("Error loading albums: {}", e),
        }
        match api::get_followed_artists(&self.spotify).await {
            Ok(a) => self.artists = a,
            Err(e) => tracing::error!("Error loading artists: {}", e),
        }
        self.set_status("Library loaded");
    }

    async fn load_queue(&mut self) {
        match api::get_queue(&self.spotify).await {
            Ok(q) => {
                self.queue = q;
                self.queue_selected_idx = 0;
            }
            Err(e) => self.set_status(format!("Error loading queue: {}", e)),
        }
    }

    async fn load_devices(&mut self) {
        match api::get_devices(&self.spotify).await {
            Ok(d) => self.devices = d,
            Err(e) => self.set_status(format!("Error loading devices: {}", e)),
        }
    }

    async fn execute_search(&mut self, query: &str) {
        self.set_status(format!("Searching: {}...", query));
        match api::search(&self.spotify, query).await {
            Ok(results) => {
                self.search_results = Some(results);
                self.search_selected_idx = 0;
                self.set_status("Search complete");
            }
            Err(e) => self.set_status(format!("Search error: {}", e)),
        }
    }

    async fn add_selected_to_queue(&mut self) {
        let track_uri = if self.popup == Popup::Search {
            self.search_results.as_ref()
                .and_then(|r| r.tracks.get(self.search_selected_idx))
                .map(|t| t.uri.clone())
        } else {
            match self.page {
                Page::Library if self.focused_panel == FocusedPanel::Tracks => {
                    self.playlist_tracks.get(self.selected_track_idx).map(|t| t.uri.clone())
                }
                _ => None,
            }
        };

        if let Some(uri) = track_uri {
            if !uri.is_empty() {
                let device_id = self.playback.as_ref()
                    .and_then(|p| p.device.as_ref())
                    .and_then(|d| d.id.clone());
                match api::add_to_queue(&self.spotify, &uri, device_id.as_deref()).await {
                    Ok(_) => self.set_status("Added to queue"),
                    Err(e) => self.set_status(format!("Error: {}", e)),
                }
            }
        }
    }
}

/// Convert image bytes to pixel pair rows for half-block rendering via ratatui styles.
/// Each row is a Vec of (top_rgb, bottom_rgb) pairs. Using the upper half block (▀),
/// foreground = top pixel color, background = bottom pixel color.
fn image_to_halfblocks(bytes: &[u8], width: u32, height: u32) -> Vec<Vec<([u8; 3], [u8; 3])>> {
    let img = match image::load_from_memory(bytes) {
        Ok(img) => img,
        Err(_) => return vec![],
    };

    let img = img.resize_exact(width, height * 2, image::imageops::FilterType::Triangle);
    let rgb = img.to_rgb8();

    let mut rows = Vec::new();
    for y in (0..height * 2).step_by(2) {
        let mut row = Vec::new();
        for x in 0..width {
            let top = rgb.get_pixel(x, y);
            let bottom = if y + 1 < height * 2 {
                rgb.get_pixel(x, y + 1)
            } else {
                top
            };
            row.push(([top[0], top[1], top[2]], [bottom[0], bottom[1], bottom[2]]));
        }
        rows.push(row);
    }
    rows
}
