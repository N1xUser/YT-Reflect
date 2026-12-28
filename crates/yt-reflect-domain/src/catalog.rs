use serde::{Deserialize, Serialize};

use crate::lyrics::Lyrics;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct ArtistRef {
    pub id: Option<String>,
    pub name: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct AlbumRef {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct Track {
    pub video_id: String,
    pub title: String,
    pub artists: Vec<ArtistRef>,
    pub album: Option<AlbumRef>,
    pub duration_secs: Option<u64>,
    pub thumbnail_url: Option<String>,
    pub explicit: bool,
    pub is_video: bool,
    pub set_video_id: Option<String>,
    pub playlist_id: Option<String>,
}

impl Track {
    pub fn artist_display(&self) -> String {
        if self.artists.is_empty() {
            String::new()
        } else {
            self.artists
                .iter()
                .map(|artist| artist.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct AlbumSummary {
    pub browse_id: String,
    pub playlist_id: Option<String>,
    pub title: String,
    pub artists: Vec<ArtistRef>,
    pub year: Option<u32>,
    pub thumbnail_url: Option<String>,
    pub explicit: bool,
}

impl AlbumSummary {
    pub fn artist_display(&self) -> String {
        self.artists
            .iter()
            .map(|artist| artist.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct ArtistSummary {
    pub browse_id: String,
    pub name: String,
    pub subscribers: Option<String>,
    pub thumbnail_url: Option<String>,
    pub radio_playlist_id: Option<String>,
    pub shuffle_playlist_id: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct PlaylistSummary {
    pub id: String,
    pub title: String,
    pub author: Option<String>,
    pub song_count: Option<String>,
    pub thumbnail_url: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub enum CatalogItem {
    Song(Track),
    Album(AlbumSummary),
    Artist(ArtistSummary),
    Playlist(PlaylistSummary),
}

impl CatalogItem {
    pub fn id(&self) -> &str {
        match self {
            Self::Song(song) => &song.video_id,
            Self::Album(album) => &album.browse_id,
            Self::Artist(artist) => &artist.browse_id,
            Self::Playlist(playlist) => &playlist.id,
        }
    }

    pub fn title(&self) -> &str {
        match self {
            Self::Song(song) => &song.title,
            Self::Album(album) => &album.title,
            Self::Artist(artist) => &artist.name,
            Self::Playlist(playlist) => &playlist.title,
        }
    }

    pub fn subtitle(&self) -> String {
        match self {
            Self::Song(song) => song.artist_display(),
            Self::Album(album) => {
                let artists = album.artist_display();
                match (artists.is_empty(), album.year) {
                    (false, Some(year)) => format!("{artists} - {year}"),
                    (false, None) => artists,
                    (true, Some(year)) => year.to_string(),
                    (true, None) => String::from("Album"),
                }
            }
            Self::Artist(artist) => artist
                .subscribers
                .clone()
                .unwrap_or_else(|| String::from("Artist")),
            Self::Playlist(playlist) => match (&playlist.author, &playlist.song_count) {
                (Some(author), Some(count)) => format!("{author} - {count}"),
                (Some(author), None) => author.clone(),
                (None, Some(count)) => count.clone(),
                (None, None) => String::from("Playlist"),
            },
        }
    }

    pub fn thumbnail_url(&self) -> Option<&str> {
        match self {
            Self::Song(song) => song.thumbnail_url.as_deref(),
            Self::Album(album) => album.thumbnail_url.as_deref(),
            Self::Artist(artist) => artist.thumbnail_url.as_deref(),
            Self::Playlist(playlist) => playlist.thumbnail_url.as_deref(),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct ShelfSection {
    pub title: String,
    pub strapline: Option<String>,
    pub items: Vec<CatalogItem>,
    pub browse_id: Option<String>,
    pub params: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct HomeChip {
    pub title: String,
    pub browse_id: String,
    pub params: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct HomeFeed {
    pub chips: Vec<HomeChip>,
    pub sections: Vec<ShelfSection>,
    pub continuation: Option<String>,
    pub background_url: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct MoodCategory {
    pub title: String,
    pub browse_id: String,
    pub params: Option<String>,
    pub color: Option<u32>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct ExploreFeed {
    pub new_releases: Vec<AlbumSummary>,
    pub moods: Vec<MoodCategory>,
    pub charts: Vec<ShelfSection>,
    pub sections: Vec<ShelfSection>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub enum SearchFilter {
    #[default]
    All,
    Songs,
    Videos,
    Albums,
    Artists,
    Playlists,
    CommunityPlaylists,
}

impl SearchFilter {
    pub fn params(self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::Songs => Some("EgWKAQIIAWoKEAkQBRAKEAMQBA%3D%3D"),
            Self::Videos => Some("EgWKAQIQAWoKEAkQChAFEAMQBA%3D%3D"),
            Self::Albums => Some("EgWKAQIYAWoKEAkQChAFEAMQBA%3D%3D"),
            Self::Artists => Some("EgWKAQIgAWoKEAkQChAFEAMQBA%3D%3D"),
            Self::Playlists => Some("EgeKAQQoADgBagwQDhAKEAMQBRAJEAQ%3D"),
            Self::CommunityPlaylists => Some("EgeKAQQoAEABagoQAxAEEAoQCRAF"),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct SearchSummary {
    pub sections: Vec<ShelfSection>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct SearchPage {
    pub items: Vec<CatalogItem>,
    pub continuation: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct SearchSuggestions {
    pub queries: Vec<String>,
    pub items: Vec<CatalogItem>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct ArtistPage {
    pub browse_id: String,
    pub name: String,
    pub description: Option<String>,
    pub subscribers: Option<String>,
    pub monthly_listeners: Option<String>,
    pub thumbnail_url: Option<String>,
    pub radio_playlist_id: Option<String>,
    pub shuffle_playlist_id: Option<String>,
    pub top_songs: Vec<Track>,
    pub latest_release: Option<AlbumSummary>,
    pub sections: Vec<ShelfSection>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct AlbumPage {
    pub album: AlbumSummary,
    pub description: Option<String>,
    pub songs: Vec<Track>,
    pub other_versions: Vec<AlbumSummary>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct PlaylistPage {
    pub playlist: PlaylistSummary,
    pub songs: Vec<Track>,
    pub continuation: Option<String>,
    pub related: Vec<CatalogItem>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct NextQueuePage {
    pub title: Option<String>,
    pub tracks: Vec<Track>,
    pub current_index: Option<usize>,
    pub lyrics_browse_id: Option<String>,
    pub related_browse_id: Option<String>,
    pub continuation: Option<String>,
    pub playlist_id: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub enum AudioCodec {
    Opus,
    Aac,
    Flac,
    Mp3,
    Vorbis,
    #[default]
    Unknown,
}

impl AudioCodec {
    pub fn from_mime_type(mime: &str) -> Self {
        let lower = mime.to_ascii_lowercase();
        if lower.contains("opus") || lower.contains("audio/webm") {
            Self::Opus
        } else if lower.contains("mp4a") || lower.contains("aac") || lower.contains("audio/mp4") {
            Self::Aac
        } else if lower.contains("flac") {
            Self::Flac
        } else if lower.contains("mpeg") || lower.contains("mp3") {
            Self::Mp3
        } else if lower.contains("vorbis") || lower.contains("ogg") {
            Self::Vorbis
        } else {
            Self::Unknown
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Opus => "OPUS",
            Self::Aac => "AAC",
            Self::Flac => "FLAC",
            Self::Mp3 => "MP3",
            Self::Vorbis => "VORBIS",
            Self::Unknown => "AUDIO",
        }
    }
}

pub const STREAM_PREFIX_BYTES: u64 = 32 * 1024;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct ResolvedAudioStream {
    #[serde(skip)]
    pub initial_bytes: Vec<u8>,
    pub video_id: String,
    pub url: String,
    pub itag: u32,
    pub mime_type: String,
    pub codec: AudioCodec,
    pub bitrate_bps: u32,
    pub bitrate_kbps: u32,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub duration_ms: Option<u64>,
    pub content_length: Option<u64>,
    pub loudness_db_x100: Option<i32>,
    pub is_range_readable: bool,
    pub user_agent: String,
    pub request_headers: Vec<(String, String)>,
    pub client_name: String,
}

impl ResolvedAudioStream {
    pub fn is_live(&self) -> bool {
        self.mime_type == "application/vnd.apple.mpegurl"
    }

    /// Whether every byte can be fetched, not only the first megabyte.
    pub fn is_complete(&self) -> bool {
        self.is_range_readable || self.is_live()
    }

    pub fn sample_rate_khz(&self) -> f32 {
        self.sample_rate_hz as f32 / 1000.0
    }

    pub fn badge_text(&self) -> String {
        if self.sample_rate_hz > 0 && self.bitrate_kbps > 0 {
            format!(
                "{} {}kbps {:.1}kHz",
                self.codec.label(),
                self.bitrate_kbps,
                self.sample_rate_khz()
            )
        } else if self.bitrate_kbps > 0 {
            format!("{} {}kbps", self.codec.label(), self.bitrate_kbps)
        } else {
            self.codec.label().to_owned()
        }
    }
}

#[derive(Clone, Debug)]
pub struct ResolvedLyrics {
    pub source: String,
    pub synced: bool,
    pub lyrics: Lyrics,
    pub raw: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct AuthSession {
    pub cookie: String,
    pub visitor_data: Option<String>,
    pub data_sync_id: Option<String>,
    pub account_name: Option<String>,
    pub account_email: Option<String>,
    pub account_handle: Option<String>,
    pub account_avatar_url: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct AccountInfo {
    pub name: String,
    pub email: Option<String>,
    pub handle: Option<String>,
    pub avatar_url: Option<String>,
    pub data_sync_id: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct MoodSection {
    pub title: String,
    pub items: Vec<MoodCategory>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct LibraryPage {
    pub items: Vec<CatalogItem>,
    pub continuation: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct HistoryPage {
    pub sections: Vec<ShelfSection>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct RelatedPage {
    pub songs: Vec<Track>,
    pub albums: Vec<AlbumSummary>,
    pub artists: Vec<ArtistSummary>,
    pub playlists: Vec<PlaylistSummary>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct ArtistItemsPage {
    pub title: String,
    pub items: Vec<CatalogItem>,
    pub continuation: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Comment {
    pub id: String,
    pub author: String,
    pub avatar_url: String,
    pub published: String,
    pub text: String,
    pub likes: String,
    pub likes_when_liked: String,
    pub replies: String,
    pub by_creator: bool,
    pub hearted: bool,
    pub liked: bool,
    pub depth: u8,
    pub replies_token: Option<String>,
    pub reply_params: Option<String>,
    pub like_action: Option<String>,
    pub unlike_action: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommentsPage {
    pub count: Option<String>,
    pub comments: Vec<Comment>,
    pub continuation: Option<String>,
    pub top_token: Option<String>,
    pub newest_token: Option<String>,
    pub create_params: Option<String>,
}
