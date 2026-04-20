use anyhow::{Context, Result};
use librespot::connect::{ConnectConfig, Spirc};
use librespot::core::{
    authentication::Credentials,
    cache::Cache,
    config::SessionConfig,
    session::Session,
};
use librespot::oauth::OAuthClientBuilder;
use librespot::playback::{
    audio_backend,
    config::{AudioFormat, PlayerConfig},
    mixer::{self, Mixer, MixerConfig},
    player::Player,
};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::mpsc;

#[derive(Debug, Clone)]
pub enum PlayerEvent {
    Stopped,
}

pub struct SpotifyPlayer {
    #[allow(dead_code)]
    session: Session,
    spirc: Option<Spirc>,
}

const SCOPES: &[&str] = &[
    "streaming",
    "user-read-playback-state",
    "user-modify-playback-state",
    "user-read-currently-playing",
];

fn cache_dir() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("spotify-tui")
        .join("player")
}

impl SpotifyPlayer {
    pub async fn new(client_id: &str) -> Result<(Self, mpsc::UnboundedReceiver<PlayerEvent>)> {
        let (event_tx, event_rx) = mpsc::unbounded_channel();

        let cache_path = cache_dir();
        let cache = Cache::new(
            Some(&cache_path),
            Some(&cache_path),
            None,
            None,
        )
        .context("Failed to create cache")?;

        // Check for cached credentials first (from previous successful auth)
        let credentials = if let Some(cached_creds) = cache.credentials() {
            println!("Using cached player credentials.");
            cached_creds
        } else {
            // Need to do OAuth PKCE flow to get initial credentials
            println!("\nAuthenticating with Spotify for audio playback...");
            println!("(A browser window will open)\n");

            let redirect_uri = "http://127.0.0.1:8989/login";
            let cid = client_id.to_string();

            let oauth_token = tokio::task::spawn_blocking(move || {
                let oauth_client =
                    OAuthClientBuilder::new(&cid, redirect_uri, SCOPES.to_vec())
                        .open_in_browser()
                        .build()
                        .context("Failed to build OAuth client")?;

                oauth_client
                    .get_access_token()
                    .context("Failed to get OAuth token for playback")
            })
            .await
            .context("OAuth task panicked")??;

            println!("Audio auth successful!");

            // Convert access token to reusable stored credentials via a temp session.
            // We connect once just to exchange the token, then cache the credentials.
            let tmp_session = Session::new(SessionConfig::default(), Some(cache.clone()));
            let token_creds = Credentials::with_access_token(&oauth_token.access_token);

            tmp_session
                .connect(token_creds, true)
                .await
                .context("Failed initial session connect")?;

            tmp_session.shutdown();
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            // Drop the temp session completely
            drop(tmp_session);
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;

            cache
                .credentials()
                .context("No credentials were cached after initial auth")?
        };

        // Create a fresh session - do NOT call session.connect() ourselves.
        // Spirc::new calls session.connect() internally, and the session uses
        // a OnceLock for the connection channel which can only be set once.
        let session = Session::new(SessionConfig::default(), Some(cache));

        // Set up audio backend
        let backend =
            audio_backend::find(None).context("No audio backend available")?;

        let player_config = PlayerConfig::default();
        let audio_format = AudioFormat::default();

        // Create mixer for volume control
        let mixer_config = MixerConfig::default();
        let mixer_fn = mixer::find(None).context("No mixer available")?;
        let mixer: Arc<dyn Mixer> =
            mixer_fn(mixer_config).context("Failed to create mixer")?;

        let soft_volume = mixer.get_soft_volume();

        // Create the player
        let player: Arc<Player> = Player::new(
            player_config,
            session.clone(),
            soft_volume,
            move || backend(None, audio_format),
        );

        // Set up Spirc (Spotify Connect)
        // Spirc::new handles session.connect() internally
        let connect_config = ConnectConfig {
            name: "Spotify TUI".to_string(),
            ..Default::default()
        };

        let (spirc, spirc_task) = Spirc::new(
            connect_config,
            session.clone(),
            credentials,
            player,
            mixer,
        )
        .await
        .context("Failed to create Spirc")?;

        // Spawn the Spirc event loop
        tokio::spawn(async move {
            spirc_task.await;
            let _ = event_tx.send(PlayerEvent::Stopped);
        });

        tracing::info!("Spotify Connect device 'Spotify TUI' is now available");
        println!("Device 'Spotify TUI' is now available for playback.");

        Ok((
            Self {
                session,
                spirc: Some(spirc),
            },
            event_rx,
        ))
    }

    pub fn shutdown(&mut self) {
        if let Some(ref spirc) = self.spirc {
            let _ = spirc.shutdown();
        }
        self.spirc = None;
    }
}
