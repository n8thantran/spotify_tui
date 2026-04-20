mod app;
mod auth;
mod api;
mod input;
mod player;
mod ui;

use anyhow::Result;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging to file so it doesn't interfere with TUI
    let log_dir = dirs::data_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("spotify-tui");
    std::fs::create_dir_all(&log_dir)?;
    let log_file = std::fs::File::create(log_dir.join("spotify-tui.log"))?;
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .with_writer(log_file)
        .with_ansi(false)
        .init();

    // Authenticate via rspotify (OAuth browser flow) for Web API access
    let (spotify, client_id) = auth::authenticate().await?;

    // Start librespot player for local audio playback
    let (player, player_events) = player::SpotifyPlayer::new(&client_id).await?;

    // Run the TUI application
    let mut app = app::App::new(spotify, player, player_events);
    app.run().await?;

    Ok(())
}
