#![allow(dead_code)]
use anyhow::Result;
use rspotify::{
    model::{
        AdditionalType, AlbumId, ArtistId, Device, FullTrack, Market, PlayableItem,
        PlaylistId, SearchType, SimplifiedAlbum, SimplifiedArtist,
        SimplifiedPlaylist,
    },
    prelude::*,
    AuthCodeSpotify,
};

#[derive(Debug, Clone)]
pub struct TrackInfo {
    pub name: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub uri: String,
    pub id: Option<String>,
    pub album_art_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PlaylistInfo {
    pub name: String,
    pub id: String,
    pub owner: String,
    pub track_count: u32,
}

#[derive(Debug, Clone)]
pub struct AlbumInfo {
    pub name: String,
    pub id: String,
    pub artist: String,
    pub track_count: u32,
    pub uri: String,
}

#[derive(Debug, Clone)]
pub struct ArtistInfo {
    pub name: String,
    pub id: String,
    pub genres: Vec<String>,
    pub uri: String,
}

#[derive(Debug, Clone)]
pub struct DeviceInfo {
    pub id: Option<String>,
    pub name: String,
    pub device_type: String,
    pub is_active: bool,
    pub volume_percent: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct PlaybackState {
    pub is_playing: bool,
    pub track: Option<TrackInfo>,
    pub progress_ms: Option<u64>,
    pub device: Option<DeviceInfo>,
    pub shuffle: bool,
    pub repeat: String,
    pub volume_percent: Option<u32>,
    pub album_art_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SearchResults {
    pub tracks: Vec<TrackInfo>,
    pub albums: Vec<AlbumInfo>,
    pub artists: Vec<ArtistInfo>,
    pub playlists: Vec<PlaylistInfo>,
}

fn smallest_image_url(images: &[rspotify::model::Image]) -> Option<String> {
    // Prefer ~300px image for terminal display, fallback to smallest
    images
        .iter()
        .min_by_key(|img| {
            let size = img.width.unwrap_or(9999);
            // Prefer images closest to 300px
            (size as i32 - 300).unsigned_abs()
        })
        .map(|img| img.url.clone())
}

impl From<&FullTrack> for TrackInfo {
    fn from(track: &FullTrack) -> Self {
        Self {
            name: track.name.clone(),
            artist: track
                .artists
                .iter()
                .map(|a| a.name.clone())
                .collect::<Vec<_>>()
                .join(", "),
            album: track.album.name.clone(),
            duration_ms: track.duration.num_milliseconds() as u64,
            uri: track.id.as_ref().map(|id| id.uri()).unwrap_or_default(),
            id: track.id.as_ref().map(|id| id.to_string()),
            album_art_url: smallest_image_url(&track.album.images),
        }
    }
}

impl From<&SimplifiedPlaylist> for PlaylistInfo {
    fn from(p: &SimplifiedPlaylist) -> Self {
        Self {
            name: p.name.clone(),
            id: p.id.to_string(),
            owner: p.owner.display_name.clone().unwrap_or_default(),
            track_count: p.tracks.total,
        }
    }
}

impl From<&SimplifiedAlbum> for AlbumInfo {
    fn from(a: &SimplifiedAlbum) -> Self {
        Self {
            name: a.name.clone(),
            id: a
                .id
                .as_ref()
                .map(|id| id.to_string())
                .unwrap_or_default(),
            artist: a
                .artists
                .iter()
                .map(|a| a.name.clone())
                .collect::<Vec<_>>()
                .join(", "),
            track_count: 0,
            uri: a
                .id
                .as_ref()
                .map(|id| id.uri())
                .unwrap_or_default(),
        }
    }
}

impl From<&SimplifiedArtist> for ArtistInfo {
    fn from(a: &SimplifiedArtist) -> Self {
        Self {
            name: a.name.clone(),
            id: a
                .id
                .as_ref()
                .map(|id| id.to_string())
                .unwrap_or_default(),
            genres: vec![],
            uri: a
                .id
                .as_ref()
                .map(|id| id.uri())
                .unwrap_or_default(),
        }
    }
}

fn device_info_from(d: &Device) -> DeviceInfo {
    DeviceInfo {
        id: d.id.clone(),
        name: d.name.clone(),
        device_type: format!("{:?}", d._type),
        is_active: d.is_active,
        volume_percent: d.volume_percent,
    }
}

pub async fn get_playback_state(
    spotify: &AuthCodeSpotify,
) -> Result<Option<PlaybackState>> {
    let additional = [AdditionalType::Track, AdditionalType::Episode];
    let playback = spotify
        .current_playback(None, Some(&additional))
        .await?;

    Ok(playback.map(|p| {
        let (track, album_art_url) = match p.item {
            Some(PlayableItem::Track(ref t)) => {
                let art = smallest_image_url(&t.album.images);
                (Some(TrackInfo::from(t)), art)
            }
            _ => (None, None),
        };
        let device = device_info_from(&p.device);
        let volume = p.device.volume_percent;
        PlaybackState {
            is_playing: p.is_playing,
            track,
            progress_ms: p.progress.map(|d| d.num_milliseconds() as u64),
            device: Some(device),
            shuffle: p.shuffle_state,
            repeat: format!("{:?}", p.repeat_state),
            volume_percent: volume,
            album_art_url,
        }
    }))
}

pub async fn get_user_playlists(
    spotify: &AuthCodeSpotify,
) -> Result<Vec<PlaylistInfo>> {
    let mut playlists = vec![];
    let mut offset = 0;
    loop {
        let page = spotify
            .current_user_playlists_manual(Some(50), Some(offset))
            .await?;
        for p in &page.items {
            playlists.push(PlaylistInfo::from(p));
        }
        if page.next.is_none() {
            break;
        }
        offset += 50;
    }
    Ok(playlists)
}

pub async fn get_saved_albums(
    spotify: &AuthCodeSpotify,
) -> Result<Vec<AlbumInfo>> {
    let mut albums = vec![];
    let mut offset = 0;
    loop {
        let page = spotify
            .current_user_saved_albums_manual(None, Some(50), Some(offset))
            .await?;
        for item in &page.items {
            albums.push(AlbumInfo {
                name: item.album.name.clone(),
                id: item.album.id.to_string(),
                artist: item
                    .album
                    .artists
                    .iter()
                    .map(|a| a.name.clone())
                    .collect::<Vec<_>>()
                    .join(", "),
                track_count: item.album.tracks.total,
                uri: item.album.id.uri(),
            });
        }
        if page.next.is_none() {
            break;
        }
        offset += 50;
    }
    Ok(albums)
}

pub async fn get_followed_artists(
    spotify: &AuthCodeSpotify,
) -> Result<Vec<ArtistInfo>> {
    let mut artists = vec![];
    let mut after: Option<String> = None;
    loop {
        let page = spotify
            .current_user_followed_artists(after.as_deref(), Some(50))
            .await?;
        for a in &page.items {
            artists.push(ArtistInfo {
                name: a.name.clone(),
                id: a.id.to_string(),
                genres: a.genres.clone(),
                uri: a.id.uri(),
            });
        }
        if page
            .cursors
            .as_ref()
            .and_then(|c| c.after.as_ref())
            .is_none()
        {
            break;
        }
        after = page.cursors.and_then(|c| c.after);
    }
    Ok(artists)
}

pub async fn get_artist_top_tracks(
    spotify: &AuthCodeSpotify,
    artist_id: &str,
) -> Result<Vec<TrackInfo>> {
    let id = ArtistId::from_id_or_uri(artist_id)?;
    let tracks = spotify
        .artist_top_tracks(id, Some(Market::FromToken))
        .await?;
    Ok(tracks.iter().map(TrackInfo::from).collect())
}

pub async fn get_album_tracks(
    spotify: &AuthCodeSpotify,
    album_id: &str,
) -> Result<Vec<TrackInfo>> {
    let id = AlbumId::from_id_or_uri(album_id)?;
    let album = spotify.album(id, None).await?;
    Ok(album
        .tracks
        .items
        .iter()
        .map(|t| TrackInfo {
            name: t.name.clone(),
            artist: t
                .artists
                .iter()
                .map(|a| a.name.clone())
                .collect::<Vec<_>>()
                .join(", "),
            album: album.name.clone(),
            duration_ms: t.duration.num_milliseconds() as u64,
            uri: t.id.as_ref().map(|id| id.uri()).unwrap_or_default(),
            id: t.id.as_ref().map(|id| id.to_string()),
            album_art_url: smallest_image_url(&album.images),
        })
        .collect())
}

pub async fn get_playlist_tracks(
    spotify: &AuthCodeSpotify,
    playlist_id: &str,
) -> Result<Vec<TrackInfo>> {
    let id = PlaylistId::from_id_or_uri(playlist_id)?;
    let mut tracks = vec![];
    let mut offset = 0;
    loop {
        let page = spotify
            .playlist_items_manual(id.clone(), None, None, Some(100), Some(offset))
            .await?;
        for item in &page.items {
            if let Some(PlayableItem::Track(ref t)) = item.track {
                tracks.push(TrackInfo::from(t));
            }
        }
        if page.next.is_none() {
            break;
        }
        offset += 100;
    }
    Ok(tracks)
}

pub async fn search(
    spotify: &AuthCodeSpotify,
    query: &str,
) -> Result<SearchResults> {
    let mut results = SearchResults {
        tracks: vec![],
        albums: vec![],
        artists: vec![],
        playlists: vec![],
    };

    if let Ok(result) = spotify
        .search(query, SearchType::Track, None, None, Some(20), None)
        .await
    {
        if let rspotify::model::SearchResult::Tracks(page) = result {
            results.tracks = page.items.iter().map(TrackInfo::from).collect();
        }
    }

    if let Ok(result) = spotify
        .search(query, SearchType::Album, None, None, Some(10), None)
        .await
    {
        if let rspotify::model::SearchResult::Albums(page) = result {
            results.albums = page.items.iter().map(AlbumInfo::from).collect();
        }
    }

    if let Ok(result) = spotify
        .search(query, SearchType::Artist, None, None, Some(10), None)
        .await
    {
        if let rspotify::model::SearchResult::Artists(page) = result {
            results.artists = page
                .items
                .iter()
                .map(|a| ArtistInfo {
                    name: a.name.clone(),
                    id: a.id.to_string(),
                    genres: a.genres.clone(),
                    uri: a.id.uri(),
                })
                .collect();
        }
    }

    if let Ok(result) = spotify
        .search(query, SearchType::Playlist, None, None, Some(10), None)
        .await
    {
        if let rspotify::model::SearchResult::Playlists(page) = result {
            results.playlists = page.items.iter().map(PlaylistInfo::from).collect();
        }
    }

    Ok(results)
}

pub async fn get_devices(spotify: &AuthCodeSpotify) -> Result<Vec<DeviceInfo>> {
    let devices = spotify.device().await?;
    Ok(devices.iter().map(|d| device_info_from(d)).collect())
}

pub async fn transfer_playback(
    spotify: &AuthCodeSpotify,
    device_id: &str,
) -> Result<()> {
    spotify.transfer_playback(device_id, Some(true)).await?;
    Ok(())
}

pub async fn toggle_playback(
    spotify: &AuthCodeSpotify,
    is_playing: bool,
    device_id: Option<&str>,
) -> Result<()> {
    if is_playing {
        spotify.pause_playback(device_id).await?;
    } else {
        spotify.resume_playback(device_id, None).await?;
    }
    Ok(())
}

pub async fn next_track(
    spotify: &AuthCodeSpotify,
    device_id: Option<&str>,
) -> Result<()> {
    spotify.next_track(device_id).await?;
    Ok(())
}

pub async fn prev_track(
    spotify: &AuthCodeSpotify,
    device_id: Option<&str>,
) -> Result<()> {
    spotify.previous_track(device_id).await?;
    Ok(())
}

pub async fn seek_track(
    spotify: &AuthCodeSpotify,
    position_ms: u64,
    device_id: Option<&str>,
) -> Result<()> {
    spotify
        .seek_track(
            chrono::Duration::milliseconds(position_ms as i64),
            device_id,
        )
        .await?;
    Ok(())
}

pub async fn set_volume(
    spotify: &AuthCodeSpotify,
    volume: u8,
    device_id: Option<&str>,
) -> Result<()> {
    spotify.volume(volume, device_id).await?;
    Ok(())
}

pub async fn toggle_shuffle(
    spotify: &AuthCodeSpotify,
    state: bool,
    device_id: Option<&str>,
) -> Result<()> {
    spotify.shuffle(!state, device_id).await?;
    Ok(())
}

pub async fn cycle_repeat(
    spotify: &AuthCodeSpotify,
    current: &str,
    device_id: Option<&str>,
) -> Result<()> {
    use rspotify::model::RepeatState;
    let next = match current {
        "Off" => RepeatState::Context,
        "Context" => RepeatState::Track,
        _ => RepeatState::Off,
    };
    spotify.repeat(next, device_id).await?;
    Ok(())
}

pub async fn play_track_uris(
    spotify: &AuthCodeSpotify,
    uris: Vec<String>,
    device_id: Option<&str>,
) -> Result<()> {
    use rspotify::model::{PlayableId, TrackId};

    let ids: Vec<PlayableId> = uris
        .iter()
        .filter_map(|uri| TrackId::from_uri(uri).ok().map(PlayableId::Track))
        .collect();

    spotify
        .start_uris_playback(ids, device_id, None, None)
        .await?;
    Ok(())
}

pub async fn play_context(
    spotify: &AuthCodeSpotify,
    context_uri: &str,
    device_id: Option<&str>,
) -> Result<()> {
    use rspotify::model::PlayContextId;

    if let Ok(id) = AlbumId::from_uri(context_uri) {
        spotify
            .start_context_playback(PlayContextId::Album(id), device_id, None, None)
            .await?;
    } else if let Ok(id) = ArtistId::from_uri(context_uri) {
        spotify
            .start_context_playback(PlayContextId::Artist(id), device_id, None, None)
            .await?;
    } else if let Ok(id) = PlaylistId::from_uri(context_uri) {
        spotify
            .start_context_playback(PlayContextId::Playlist(id), device_id, None, None)
            .await?;
    }
    Ok(())
}

pub async fn add_to_queue(
    spotify: &AuthCodeSpotify,
    track_uri: &str,
    device_id: Option<&str>,
) -> Result<()> {
    use rspotify::model::{PlayableId, TrackId};
    let id = TrackId::from_uri(track_uri)?;
    spotify
        .add_item_to_queue(PlayableId::Track(id), device_id)
        .await?;
    Ok(())
}

pub async fn get_queue(spotify: &AuthCodeSpotify) -> Result<Vec<TrackInfo>> {
    let queue = spotify.current_user_queue().await?;
    Ok(queue
        .queue
        .iter()
        .filter_map(|item| match item {
            PlayableItem::Track(t) => Some(TrackInfo::from(t)),
            _ => None,
        })
        .collect())
}

/// Fetch an image from a URL and return the raw bytes
pub async fn fetch_image(url: &str) -> Result<Vec<u8>> {
    let response = reqwest::get(url).await?;
    let bytes = response.bytes().await?;
    Ok(bytes.to_vec())
}
