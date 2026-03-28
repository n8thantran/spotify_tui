---
active: true
iteration: 1
session_id: 
max_iterations: 25
completion_promise: "SPOTIFY_TUI_COMPLETE"
started_at: "2026-03-28T07:42:10Z"
---

Build a full-featured Spotify TUI client in Rust. Use spotify_player (https://github.com/aome510/spotify-player) as the reference for keybinds, UI layout, and feature set. Requirements: authenticate via Spotify OAuth/PKCE, full playback control (play, pause, skip, seek, shuffle, repeat, volume), library browsing (playlists, albums, artists, saved tracks), search, queue management, device switching (Spotify Connect), and real-time now-playing display with progress bar. Use ratatui for the TUI framework, librespot for audio playback/Spotify protocol, and tokio for async. Structure the project with clean module separation (auth, player, ui, api, input). Audio must actually play through the terminal — not just a remote controller. Set up Cargo.toml with all dependencies, implement keybinds matching spotify_player defaults (q quit, space toggle, n/p next/prev, / search, etc.), and include a README with setup instructions. Work incrementally — get auth + playback working first, then layer on UI and features. Keep iterating until the app compiles, runs, authenticates, and plays audio with a functional TUI.
