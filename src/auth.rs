use anyhow::{Context, Result};
use rspotify::{
    prelude::*,
    scopes, AuthCodeSpotify, Credentials, OAuth,
};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const REDIRECT_URI: &str = "http://127.0.0.1:8888/callback";
const CALLBACK_PORT: u16 = 8888;

#[derive(Debug, Serialize, Deserialize)]
struct Config {
    client_id: String,
    client_secret: String,
    #[serde(default = "default_redirect_uri")]
    redirect_uri: String,
}

fn default_redirect_uri() -> String {
    REDIRECT_URI.to_string()
}

fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("spotify-tui")
}

fn config_path() -> PathBuf {
    config_dir().join("config.toml")
}

fn cache_path() -> PathBuf {
    config_dir().join(".spotify_token_cache.json")
}

fn is_placeholder(s: &str) -> bool {
    s.is_empty() || s.starts_with("paste_") || s == "your_client_id_here" || s == "your_client_secret_here"
}

fn prompt(label: &str) -> Result<String> {
    print!("{}: ", label);
    std::io::stdout().flush()?;
    let mut input = String::new();
    std::io::stdin().read_line(&mut input)?;
    Ok(input.trim().to_string())
}

fn load_or_prompt_config() -> Result<Config> {
    let path = config_path();

    if path.exists() {
        let contents = std::fs::read_to_string(&path).context("Failed to read config file")?;
        let config: Config = toml::from_str(&contents).context("Failed to parse config.toml")?;
        if !is_placeholder(&config.client_id) && !is_placeholder(&config.client_secret) {
            return Ok(config);
        }
    }

    if let (Ok(id), Ok(secret)) = (
        std::env::var("SPOTIFY_CLIENT_ID"),
        std::env::var("SPOTIFY_CLIENT_SECRET"),
    ) {
        return Ok(Config {
            client_id: id,
            client_secret: secret,
            redirect_uri: std::env::var("SPOTIFY_REDIRECT_URI")
                .unwrap_or_else(|_| REDIRECT_URI.to_string()),
        });
    }

    println!();
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    println!(" Spotify TUI first-run setup");
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    println!();
    println!(" 1. Open https://developer.spotify.com/dashboard");
    println!(" 2. Create an app (any name/description)");
    println!(" 3. Add Redirect URI: {}", REDIRECT_URI);
    println!(" 4. Copy your Client ID and Client Secret below");
    println!();

    let client_id = prompt("Client ID")?;
    if client_id.is_empty() {
        anyhow::bail!("Client ID is required");
    }
    let client_secret = prompt("Client Secret")?;
    if client_secret.is_empty() {
        anyhow::bail!("Client Secret is required");
    }

    std::fs::create_dir_all(config_dir())?;
    let config = Config {
        client_id,
        client_secret,
        redirect_uri: REDIRECT_URI.to_string(),
    };
    std::fs::write(&path, toml::to_string_pretty(&config)?)?;
    println!();
    println!("Saved to: {}", path.display());
    println!();

    Ok(config)
}

async fn wait_for_callback() -> Result<String> {
    let addr = format!("127.0.0.1:{}", CALLBACK_PORT);
    let listener = TcpListener::bind(&addr)
        .await
        .with_context(|| format!("Failed to bind {} (is another instance running?)", addr))?;

    let (mut stream, _) = listener.accept().await.context("Accept failed")?;

    let mut buf = vec![0u8; 4096];
    let n = stream.read(&mut buf).await.context("Read failed")?;
    let request = String::from_utf8_lossy(&buf[..n]);

    let first_line = request.lines().next().unwrap_or("");
    let path = first_line.split_whitespace().nth(1).unwrap_or("");

    let body = "<!DOCTYPE html><html><head><meta charset='utf-8'><title>Spotify TUI</title>\
        <style>body{font-family:-apple-system,system-ui,sans-serif;background:#121212;color:#fff;\
        display:flex;align-items:center;justify-content:center;height:100vh;margin:0;text-align:center}\
        h1{color:#1ed760}</style></head><body><div><h1>Authenticated</h1>\
        <p>You can close this tab and return to the terminal.</p></div></body></html>";
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.shutdown().await;

    Ok(format!("http://127.0.0.1:{}{}", CALLBACK_PORT, path))
}

fn scopes() -> std::collections::HashSet<String> {
    scopes!(
        "user-read-playback-state",
        "user-modify-playback-state",
        "user-read-currently-playing",
        "user-read-recently-played",
        "user-library-read",
        "user-library-modify",
        "user-top-read",
        "playlist-read-private",
        "playlist-read-collaborative",
        "playlist-modify-public",
        "playlist-modify-private",
        "streaming"
    )
}

/// Returns (AuthCodeSpotify client, client_id)
pub async fn authenticate() -> Result<(AuthCodeSpotify, String)> {
    let config = load_or_prompt_config()?;
    let client_id = config.client_id.clone();

    let creds = Credentials::new(&config.client_id, &config.client_secret);
    let oauth = OAuth {
        redirect_uri: config.redirect_uri.clone(),
        scopes: scopes(),
        ..Default::default()
    };

    std::fs::create_dir_all(config_dir())?;
    let rspotify_config = rspotify::Config {
        cache_path: cache_path(),
        token_cached: true,
        token_refreshing: true,
        ..Default::default()
    };

    let spotify = AuthCodeSpotify::with_config(creds, oauth, rspotify_config);

    if let Ok(Some(token)) = spotify.read_token_cache(true).await {
        *spotify.token.lock().await.unwrap() = Some(token);
        match spotify.me().await {
            Ok(user) => {
                let name = user.display_name.unwrap_or_default();
                println!("Authenticated as: {}", name);
                tracing::info!("Authenticated as: {}", name);
                let _ = spotify.write_token_cache().await;
                return Ok((spotify, client_id));
            }
            Err(e) => {
                tracing::info!("Cached token failed ({}), re-authenticating...", e);
                println!("Token expired, re-authenticating...");
            }
        }
    }

    let url = spotify.get_authorize_url(false)?;
    println!();
    println!("Opening browser for Spotify authorization...");
    println!("If it doesn't open automatically, visit:");
    println!("  {}", url);
    println!();
    let _ = open::that(&url);

    println!("Waiting for authorization callback on {}...", REDIRECT_URI);
    let callback_url = wait_for_callback().await?;

    let code = spotify
        .parse_response_code(&callback_url)
        .context("Failed to parse authorization code from callback URL")?;
    spotify.request_token(&code).await?;
    spotify.write_token_cache().await?;

    let user = spotify.me().await?;
    let name = user.display_name.unwrap_or_default();
    println!("Authenticated as: {}", name);

    Ok((spotify, client_id))
}
