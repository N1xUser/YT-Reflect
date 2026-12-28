mod auth;
mod comments;
mod lyrics_client;
mod parser;

use std::collections::HashSet;
use std::error::Error;
use std::fmt;
use std::io::Read;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::blocking::Client;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use serde_json::{Value, json};

use crate::catalog::{
    AccountInfo, AlbumPage, ArtistItemsPage, ArtistPage, AuthSession, CatalogItem, ExploreFeed,
    HistoryPage, HomeFeed, LibraryPage, MoodSection, NextQueuePage, PlaylistPage, RelatedPage,
    ResolvedAudioStream, ResolvedLyrics, SearchFilter, SearchPage, SearchSuggestions,
    SearchSummary, ShelfSection,
};
use crate::lyrics::Lyrics;

const ORIGIN_YOUTUBE_MUSIC: &str = "https://music.youtube.com";
const REFERER_YOUTUBE_MUSIC: &str = "https://music.youtube.com/";
const API_URL_YOUTUBE_MUSIC: &str = "https://music.youtube.com/youtubei/v1/";
const ORIGIN_YOUTUBE: &str = "https://www.youtube.com";
const API_URL_YOUTUBE: &str = "https://www.youtube.com/youtubei/v1/";
const USER_AGENT_WEB: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0";
const MAX_IMAGE_BYTES: usize = 8 * 1024 * 1024;
const MAX_RETRIES: usize = 3;

#[derive(Clone, Debug)]
pub enum InnertubeError {
    Network(String),
    HttpStatus(u16),
    RateLimited { retry_after_ms: u64 },
    Parse(String),
    NotPlayable(String),
    NoAudioStream(String),
    InvalidInput(String),
    AuthRequired,
}

impl fmt::Display for InnertubeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Network(msg) => write!(f, "network error: {msg}"),
            Self::HttpStatus(code) => write!(f, "http status {code}"),
            Self::RateLimited { retry_after_ms } => {
                write!(f, "rate limited (retry after {retry_after_ms} ms)")
            }
            Self::Parse(msg) => write!(f, "parse error: {msg}"),
            Self::NotPlayable(msg) => write!(f, "not playable: {msg}"),
            Self::NoAudioStream(msg) => write!(f, "no audio stream: {msg}"),
            Self::InvalidInput(msg) => write!(f, "invalid input: {msg}"),
            Self::AuthRequired => write!(f, "google account sign-in required"),
        }
    }
}

impl Error for InnertubeError {}

#[derive(Clone, Copy, Debug)]
struct ClientProfile {
    client_name: &'static str,
    client_version: &'static str,
    client_id: &'static str,
    user_agent: &'static str,
    os_name: Option<&'static str>,
    os_version: Option<&'static str>,
    device_make: Option<&'static str>,
    device_model: Option<&'static str>,
    android_sdk_version: Option<&'static str>,
    is_embedded: bool,
    api_host: &'static str,
}

const CLIENT_WEB_REMIX: ClientProfile = ClientProfile {
    client_name: "WEB_REMIX",
    client_version: "1.20260213.01.00",
    client_id: "67",
    user_agent: USER_AGENT_WEB,
    os_name: None,
    os_version: None,
    device_make: None,
    device_model: None,
    android_sdk_version: None,
    is_embedded: false,
    api_host: API_URL_YOUTUBE_MUSIC,
};

const CLIENT_ANDROID_VR_1_43: ClientProfile = ClientProfile {
    client_name: "ANDROID_VR",
    client_version: "1.43.32",
    client_id: "28",
    user_agent: "com.google.android.apps.youtube.vr.oculus/1.43.32 (Linux; U; Android 12; en_US; Quest 3; Build/SQ3A.220605.009.A1; Cronet/107.0.5284.2)",
    os_name: Some("Android"),
    os_version: Some("12"),
    device_make: Some("Oculus"),
    device_model: Some("Quest 3"),
    android_sdk_version: Some("32"),
    is_embedded: false,
    api_host: API_URL_YOUTUBE_MUSIC,
};

const CLIENT_ANDROID_VR_1_61: ClientProfile = ClientProfile {
    client_name: "ANDROID_VR",
    client_version: "1.61.48",
    client_id: "28",
    user_agent: "com.google.android.apps.youtube.vr.oculus/1.61.48 (Linux; U; Android 12; en_US; Quest 3; Build/SQ3A.220605.009.A1; Cronet/132.0.6808.3)",
    os_name: Some("Android"),
    os_version: Some("12"),
    device_make: Some("Oculus"),
    device_model: Some("Quest 3"),
    android_sdk_version: Some("32"),
    is_embedded: false,
    api_host: API_URL_YOUTUBE_MUSIC,
};

const CLIENT_ANDROID_VR_1_65: ClientProfile = ClientProfile {
    client_name: "ANDROID_VR",
    client_version: "1.65.10",
    client_id: "28",
    user_agent: "com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip",
    os_name: Some("Android"),
    os_version: Some("12L"),
    device_make: Some("Oculus"),
    device_model: Some("Quest 3"),
    android_sdk_version: Some("32"),
    is_embedded: false,
    api_host: API_URL_YOUTUBE_MUSIC,
};

const CLIENT_IOS: ClientProfile = ClientProfile {
    client_name: "IOS",
    client_version: "21.03.1",
    client_id: "5",
    user_agent: "com.google.ios.youtube/21.03.1 (iPhone16,2; U; CPU iOS 18_2 like Mac OS X;)",
    os_name: Some("iOS"),
    os_version: Some("18.2.22C152"),
    device_make: Some("Apple"),
    device_model: Some("iPhone16,2"),
    android_sdk_version: None,
    is_embedded: false,
    api_host: "https://www.youtube.com/youtubei/v1/",
};

const CLIENT_IPADOS: ClientProfile = ClientProfile {
    client_name: "IOS",
    client_version: "21.03.3",
    client_id: "5",
    user_agent: "com.google.ios.youtube/21.03.3 (iPad7,6; U; CPU iPadOS 17_7_10 like Mac OS X; en-US)",
    os_name: Some("iPadOS"),
    os_version: Some("17.7.10.21H450"),
    device_make: Some("Apple"),
    device_model: Some("iPad7,6"),
    android_sdk_version: None,
    is_embedded: false,
    api_host: "https://www.youtube.com/youtubei/v1/",
};

const CLIENT_VISIONOS: ClientProfile = ClientProfile {
    client_name: "VISIONOS",
    client_version: "1.02",
    client_id: "101",
    user_agent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15",
    os_name: Some("visionOS"),
    os_version: Some("26.5.23O471"),
    device_make: Some("Apple"),
    device_model: Some("RealityDevice17,1"),
    android_sdk_version: None,
    is_embedded: false,
    api_host: API_URL_YOUTUBE,
};

const CLIENT_IOS_PRODUCER: ClientProfile = ClientProfile {
    client_name: "IOS_PRODUCER",
    client_version: "0.147.945",
    client_id: "92",
    user_agent: "com.google.ios.youtubeproducer/0.147.945 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
    os_name: Some("iPhone"),
    os_version: Some("18.3.2.22D82"),
    device_make: Some("Apple"),
    device_model: Some("iPhone16,2"),
    android_sdk_version: None,
    is_embedded: false,
    api_host: API_URL_YOUTUBE,
};

const CLIENT_TV_EMBEDDED: ClientProfile = ClientProfile {
    client_name: "TVHTML5_SIMPLY_EMBEDDED_PLAYER",
    client_version: "2.0",
    client_id: "85",
    user_agent: "Mozilla/5.0 (PlayStation; PlayStation 4/12.02) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/15.4 Safari/605.1.15",
    os_name: None,
    os_version: None,
    device_make: None,
    device_model: None,
    android_sdk_version: None,
    is_embedded: true,
    api_host: API_URL_YOUTUBE_MUSIC,
};

const CLIENT_ANDROID_CREATOR: ClientProfile = ClientProfile {
    client_name: "ANDROID_CREATOR",
    client_version: "25.03.101",
    client_id: "14",
    user_agent: "com.google.android.apps.youtube.creator/25.03.101 (Linux; U; Android 15; en_US; Pixel 9 Pro Fold; Build/AP3A.241005.015.A2; Cronet/132.0.6779.0)",
    os_name: Some("Android"),
    os_version: Some("15"),
    device_make: Some("Google"),
    device_model: Some("Pixel 9 Pro Fold"),
    android_sdk_version: Some("35"),
    is_embedded: false,
    api_host: API_URL_YOUTUBE_MUSIC,
};

const CLIENT_TVHTML5: ClientProfile = ClientProfile {
    client_name: "TVHTML5",
    client_version: "7.20260213.00.00",
    client_id: "7",
    user_agent: "Mozilla/5.0(SMART-TV; Linux; Tizen 4.0.0.2) AppleWebkit/605.1.15 (KHTML, like Gecko) SamsungBrowser/9.2 TV Safari/605.1.15",
    os_name: None,
    os_version: None,
    device_make: None,
    device_model: None,
    android_sdk_version: None,
    is_embedded: false,
    api_host: API_URL_YOUTUBE_MUSIC,
};

const CLIENT_ANDROID: ClientProfile = ClientProfile {
    client_name: "ANDROID",
    client_version: "21.03.38",
    client_id: "3",
    user_agent: "com.google.android.youtube/21.03.38 (Linux; U; Android 14) gzip",
    os_name: Some("Android"),
    os_version: Some("14"),
    device_make: Some("Google"),
    device_model: Some("Pixel 8"),
    android_sdk_version: Some("34"),
    is_embedded: false,
    api_host: API_URL_YOUTUBE_MUSIC,
};

const PLAYER_CLIENTS: &[ClientProfile] = &[
    CLIENT_VISIONOS,
    CLIENT_IOS_PRODUCER,
    CLIENT_IOS,
    CLIENT_IPADOS,
    CLIENT_ANDROID_VR_1_61,
    CLIENT_ANDROID_VR_1_43,
    CLIENT_ANDROID_VR_1_65,
    CLIENT_TV_EMBEDDED,
    CLIENT_TVHTML5,
    CLIENT_ANDROID_CREATOR,
    CLIENT_ANDROID,
    CLIENT_WEB_REMIX,
];

/// Without a PO token googlevideo may serve only about the first megabyte of a file.
const GATED_STREAM_BYTES: u64 = 900 * 1024;
const TAIL_PROBE_BYTES: u64 = 1024;

#[derive(Clone, Debug)]
struct SessionState {
    gl: String,
    hl: String,
    visitor_data: Option<String>,
    cookie: Option<String>,
    data_sync_id: Option<String>,
    auth: Option<AuthSession>,
}

#[derive(Clone)]
pub struct InnertubeClient {
    http: Client,
    probe_http: Client,
    state: Arc<RwLock<SessionState>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProbeResult {
    RangeReadable,
    PrefixReadable,
    ProgressiveReadable,
    Refused,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct StreamTarget {
    itag: u32,
    content_length: Option<u64>,
}

impl StreamTarget {
    fn matches(self, candidate: &parser::RawAudioCandidate) -> bool {
        candidate.itag == self.itag
            && (self.content_length.is_none() || candidate.content_length == self.content_length)
    }
}

#[derive(Default)]
struct StreamSearch {
    next: AtomicUsize,
    ready: AtomicBool,
    target: Option<StreamTarget>,
}

fn live_audio_url(playlist: &str, quality: u8) -> Option<&str> {
    let preferred = if quality == 3 { "233" } else { "234" };
    playlist
        .lines()
        .filter(|line| line.starts_with("#EXT-X-MEDIA:") && line.contains("TYPE=AUDIO"))
        .filter_map(|line| {
            let url = line.split_once(r#"URI=""#)?.1.split_once('"')?.0;
            let group = line.split_once(r#"GROUP-ID=""#)?.1.split_once('"')?.0;
            url.starts_with("https://")
                .then_some((group == preferred, url))
        })
        .max_by_key(|(preferred, _)| *preferred)
        .map(|(_, url)| url)
}

impl InnertubeClient {
    pub fn new() -> Result<Self, InnertubeError> {
        Self::with_locale("US", "en")
    }

    pub fn with_locale(
        gl: impl Into<String>,
        hl: impl Into<String>,
    ) -> Result<Self, InnertubeError> {
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(6))
            .timeout(Duration::from_secs(18))
            .pool_max_idle_per_host(16)
            .build()
            .map_err(|e| InnertubeError::Network(e.to_string()))?;

        let probe_http = Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(8))
            .pool_max_idle_per_host(2)
            .build()
            .map_err(|e| InnertubeError::Network(e.to_string()))?;

        Ok(Self {
            http,
            probe_http,
            state: Arc::new(RwLock::new(SessionState {
                gl: gl.into(),
                hl: hl.into(),
                visitor_data: None,
                cookie: None,
                data_sync_id: None,
                auth: None,
            })),
        })
    }

    pub fn set_cookie(&self, cookie: Option<String>) {
        if let Ok(mut guard) = self.state.write() {
            guard.cookie = cookie.clone();
            if let Some(c) = cookie {
                if let Some(existing) = &mut guard.auth {
                    existing.cookie = c;
                } else {
                    guard.auth = Some(AuthSession {
                        cookie: c,
                        visitor_data: guard.visitor_data.clone(),
                        data_sync_id: guard.data_sync_id.clone(),
                        ..Default::default()
                    });
                }
            } else {
                guard.auth = None;
                guard.data_sync_id = None;
            }
        }
    }

    pub fn set_auth(&self, auth: Option<AuthSession>) {
        if let Ok(mut guard) = self.state.write() {
            match auth {
                Some(mut session) => {
                    let normalized_sync =
                        auth::normalize_data_sync_id(session.data_sync_id.as_deref());
                    session.data_sync_id = normalized_sync.clone();
                    guard.cookie = if session.cookie.trim().is_empty() {
                        None
                    } else {
                        Some(session.cookie.clone())
                    };
                    if let Some(v) = &session.visitor_data
                        && !v.trim().is_empty()
                    {
                        guard.visitor_data = Some(v.clone());
                    }
                    guard.data_sync_id = normalized_sync;
                    guard.auth = Some(session);
                }
                None => {
                    guard.cookie = None;
                    guard.data_sync_id = None;
                    guard.auth = None;
                }
            }
        }
    }

    pub fn auth(&self) -> Option<AuthSession> {
        self.state.read().ok().and_then(|g| g.auth.clone())
    }

    pub fn is_authenticated(&self) -> bool {
        self.state
            .read()
            .ok()
            .and_then(|g| g.cookie.as_deref().and_then(auth::extract_sapisid))
            .is_some()
    }

    pub fn sapisidhash_from_cookie(cookie: &str, epoch_secs: u64) -> Option<String> {
        auth::sapisidhash(cookie, epoch_secs, ORIGIN_YOUTUBE_MUSIC)
    }

    pub fn account_info(&self) -> Result<AccountInfo, InnertubeError> {
        if !self.is_authenticated() {
            return Err(InnertubeError::AuthRequired);
        }
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None)
        });
        let json = self.post_json(&CLIENT_WEB_REMIX, "account/account_menu", &body, None)?;
        let mut info = parser::parse_account_info(&json)
            .ok_or_else(|| InnertubeError::Parse(String::from("active account info missing")))?;
        if let Ok(mut guard) = self.state.write() {
            if info.data_sync_id.is_none() {
                info.data_sync_id = guard.data_sync_id.clone();
            } else {
                let normalized = auth::normalize_data_sync_id(info.data_sync_id.as_deref());
                info.data_sync_id = normalized.clone();
                if normalized.is_some() {
                    guard.data_sync_id = normalized.clone();
                }
            }
            if let Some(session) = &mut guard.auth {
                session.account_name = Some(info.name.clone());
                session.account_email = info.email.clone();
                session.account_handle = info.handle.clone();
                session.account_avatar_url = info.avatar_url.clone();
                if info.data_sync_id.is_some() {
                    session.data_sync_id = info.data_sync_id.clone();
                }
            }
        }
        Ok(info)
    }

    pub fn mood_and_genres(&self) -> Result<Vec<MoodSection>, InnertubeError> {
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None),
            "browseId": "FEmusic_moods_and_genres"
        });
        let json = self.post_json(&CLIENT_WEB_REMIX, "browse", &body, None)?;
        Ok(parser::parse_mood_sections(&json))
    }

    pub fn browse_mood(
        &self,
        browse_id: &str,
        params: Option<&str>,
    ) -> Result<HomeFeed, InnertubeError> {
        self.browse(browse_id, params)
    }

    pub fn browse_continuation(&self, continuation: &str) -> Result<HomeFeed, InnertubeError> {
        if continuation.trim().is_empty() {
            return Err(InnertubeError::InvalidInput(String::from(
                "empty continuation",
            )));
        }
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None)
        });
        let json = self.post_json(&CLIENT_WEB_REMIX, "browse", &body, Some(continuation))?;
        Ok(parser::parse_home_feed(&json))
    }

    fn library_browse(
        &self,
        browse_id: &str,
        tab_index: usize,
    ) -> Result<LibraryPage, InnertubeError> {
        if !self.is_authenticated() {
            return Err(InnertubeError::AuthRequired);
        }
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None),
            "browseId": browse_id
        });
        let json = self.post_json(&CLIENT_WEB_REMIX, "browse", &body, None)?;
        Ok(parser::parse_library_page(&json, tab_index))
    }

    pub fn library_playlists(&self) -> Result<LibraryPage, InnertubeError> {
        self.library_browse("FEmusic_liked_playlists", 0)
    }

    pub fn library_liked_songs(&self) -> Result<PlaylistPage, InnertubeError> {
        if !self.is_authenticated() {
            return Err(InnertubeError::AuthRequired);
        }
        self.playlist("LM")
    }

    pub fn library_albums(&self) -> Result<LibraryPage, InnertubeError> {
        self.library_browse("FEmusic_liked_albums", 0)
    }

    pub fn library_artists(&self) -> Result<LibraryPage, InnertubeError> {
        self.library_browse("FEmusic_library_corpus_artists", 0)
    }

    pub fn library_songs(&self) -> Result<LibraryPage, InnertubeError> {
        self.library_browse("FEmusic_liked_videos", 0)
    }

    pub fn library_continuation(&self, continuation: &str) -> Result<LibraryPage, InnertubeError> {
        if !self.is_authenticated() {
            return Err(InnertubeError::AuthRequired);
        }
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None)
        });
        let json = self.post_json(&CLIENT_WEB_REMIX, "browse", &body, Some(continuation))?;
        Ok(parser::parse_library_page(&json, 0))
    }

    pub fn history(&self) -> Result<HistoryPage, InnertubeError> {
        if !self.is_authenticated() {
            return Err(InnertubeError::AuthRequired);
        }
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None),
            "browseId": "FEmusic_history"
        });
        let json = self.post_json(&CLIENT_WEB_REMIX, "browse", &body, None)?;
        Ok(parser::parse_history_page(&json))
    }

    pub fn related(&self, related_browse_id: &str) -> Result<RelatedPage, InnertubeError> {
        if related_browse_id.trim().is_empty() {
            return Err(InnertubeError::InvalidInput(String::from(
                "empty related_browse_id",
            )));
        }
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None),
            "browseId": related_browse_id
        });
        let json = self.post_json(&CLIENT_WEB_REMIX, "browse", &body, None)?;
        Ok(parser::parse_related_page(&json))
    }

    pub fn artist_items(
        &self,
        browse_id: &str,
        params: Option<&str>,
    ) -> Result<ArtistItemsPage, InnertubeError> {
        if browse_id.trim().is_empty() {
            return Err(InnertubeError::InvalidInput(String::from(
                "empty artist_items browse_id",
            )));
        }
        let mut map = serde_json::Map::new();
        map.insert(
            String::from("context"),
            self.build_context(&CLIENT_WEB_REMIX, None),
        );
        map.insert(
            String::from("browseId"),
            Value::String(browse_id.to_owned()),
        );
        if let Some(p) = params {
            map.insert(String::from("params"), Value::String(p.to_owned()));
        }
        let json = self.post_json(&CLIENT_WEB_REMIX, "browse", &Value::Object(map), None)?;
        Ok(parser::parse_artist_items_page(&json))
    }

    pub fn artist_items_continuation(
        &self,
        continuation: &str,
    ) -> Result<ArtistItemsPage, InnertubeError> {
        if continuation.trim().is_empty() {
            return Err(InnertubeError::InvalidInput(String::from(
                "empty continuation",
            )));
        }
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None)
        });
        let json = self.post_json(&CLIENT_WEB_REMIX, "browse", &body, Some(continuation))?;
        Ok(parser::parse_artist_items_page(&json))
    }

    pub fn like_video(&self, video_id: &str, liked: bool) -> Result<(), InnertubeError> {
        if !self.is_authenticated() {
            return Err(InnertubeError::AuthRequired);
        }
        let endpoint = if liked {
            "like/like"
        } else {
            "like/removelike"
        };
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None),
            "target": { "videoId": video_id }
        });
        self.post_json_once(&CLIENT_WEB_REMIX, endpoint, &body)?;
        Ok(())
    }

    pub fn dislike_video(&self, video_id: &str, disliked: bool) -> Result<(), InnertubeError> {
        if !self.is_authenticated() {
            return Err(InnertubeError::AuthRequired);
        }
        let endpoint = if disliked {
            "like/dislike"
        } else {
            "like/removelike"
        };
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None),
            "target": { "videoId": video_id }
        });
        self.post_json_once(&CLIENT_WEB_REMIX, endpoint, &body)?;
        Ok(())
    }

    pub fn like_playlist(&self, playlist_id: &str, liked: bool) -> Result<(), InnertubeError> {
        if !self.is_authenticated() {
            return Err(InnertubeError::AuthRequired);
        }
        let endpoint = if liked {
            "like/like"
        } else {
            "like/removelike"
        };
        let clean_id = playlist_id.strip_prefix("VL").unwrap_or(playlist_id);
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None),
            "target": { "playlistId": clean_id }
        });
        self.post_json_once(&CLIENT_WEB_REMIX, endpoint, &body)?;
        Ok(())
    }

    pub fn subscribe_channel(
        &self,
        channel_id: &str,
        subscribe: bool,
    ) -> Result<(), InnertubeError> {
        if !self.is_authenticated() {
            return Err(InnertubeError::AuthRequired);
        }
        let endpoint = if subscribe {
            "subscription/subscribe"
        } else {
            "subscription/unsubscribe"
        };
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None),
            "channelIds": [channel_id]
        });
        self.post_json_once(&CLIENT_WEB_REMIX, endpoint, &body)?;
        Ok(())
    }

    pub fn create_playlist(&self, title: &str) -> Result<String, InnertubeError> {
        if !self.is_authenticated() {
            return Err(InnertubeError::AuthRequired);
        }
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return Err(InnertubeError::InvalidInput(String::from(
                "empty playlist title",
            )));
        }
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None),
            "title": trimmed,
            "privacyStatus": "PRIVATE"
        });
        let json = self.post_json_once(&CLIENT_WEB_REMIX, "playlist/create", &body)?;
        json.get("playlistId")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| InnertubeError::Parse(String::from("playlistId missing")))
    }

    pub fn add_to_playlist(&self, playlist_id: &str, video_id: &str) -> Result<(), InnertubeError> {
        if !self.is_authenticated() {
            return Err(InnertubeError::AuthRequired);
        }
        let clean_id = playlist_id.strip_prefix("VL").unwrap_or(playlist_id);
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None),
            "playlistId": clean_id,
            "actions": [
                {
                    "action": "ACTION_ADD_VIDEO",
                    "addedVideoId": video_id
                }
            ]
        });
        self.post_json_once(&CLIENT_WEB_REMIX, "browse/edit_playlist", &body)?;
        Ok(())
    }

    pub fn remove_from_playlist(
        &self,
        playlist_id: &str,
        video_id: &str,
        set_video_id: &str,
    ) -> Result<(), InnertubeError> {
        if !self.is_authenticated() {
            return Err(InnertubeError::AuthRequired);
        }
        let clean_id = playlist_id.strip_prefix("VL").unwrap_or(playlist_id);
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None),
            "playlistId": clean_id,
            "actions": [
                {
                    "action": "ACTION_REMOVE_VIDEO",
                    "removedVideoId": video_id,
                    "setVideoId": set_video_id
                }
            ]
        });
        self.post_json_once(&CLIENT_WEB_REMIX, "browse/edit_playlist", &body)?;
        Ok(())
    }

    pub fn delete_playlist(&self, playlist_id: &str) -> Result<(), InnertubeError> {
        if !self.is_authenticated() {
            return Err(InnertubeError::AuthRequired);
        }
        let clean_id = playlist_id.strip_prefix("VL").unwrap_or(playlist_id);
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None),
            "playlistId": clean_id
        });
        self.post_json_once(&CLIENT_WEB_REMIX, "playlist/delete", &body)?;
        Ok(())
    }

    pub fn register_playback_history(
        &self,
        video_id: &str,
        playlist_id: Option<&str>,
    ) -> Result<(), InnertubeError> {
        if !self.is_authenticated() {
            return Err(InnertubeError::AuthRequired);
        }
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, Some(video_id)),
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true
        });
        let player_json = self.post_json(&CLIENT_WEB_REMIX, "player", &body, None)?;
        let Some(base_url) = parser::parse_playback_tracking_url(&player_json) else {
            return Ok(());
        };
        let tracking_url = base_url.replace("https://s.youtube.com", ORIGIN_YOUTUBE_MUSIC);
        let mut parsed =
            url::Url::parse(&tracking_url).map_err(|e| InnertubeError::Parse(e.to_string()))?;
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let alphabet = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_";
        let mut cpn = String::with_capacity(16);
        let mut seed = ts as u64 ^ 0x517c_c1b7_2722_0a95;
        for _ in 0..16 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let idx = ((seed >> 32) as usize) % alphabet.len();
            cpn.push(alphabet[idx] as char);
        }
        {
            let mut pairs = parsed.query_pairs_mut();
            pairs.append_pair("ver", "2");
            pairs.append_pair("c", CLIENT_WEB_REMIX.client_name);
            pairs.append_pair("cpn", &cpn);
            if let Some(pl) = playlist_id {
                pairs.append_pair("list", pl);
                pairs.append_pair(
                    "referrer",
                    &format!("https://music.youtube.com/playlist?list={pl}"),
                );
            }
        }
        let headers = self.build_headers(&CLIENT_WEB_REMIX);
        let resp = self
            .http
            .get(parsed)
            .headers(headers)
            .send()
            .map_err(|e| InnertubeError::Network(e.to_string()))?;
        if !resp.status().is_success() {
            return Err(InnertubeError::HttpStatus(resp.status().as_u16()));
        }
        Ok(())
    }

    pub fn refresh_visitor_data(&self) -> Result<String, InnertubeError> {
        let resp = self
            .http
            .get("https://music.youtube.com/sw.js_data")
            .header("User-Agent", USER_AGENT_WEB)
            .header("Accept", "*/*")
            .send()
            .map_err(|e| InnertubeError::Network(e.to_string()))?;
        let text = resp
            .text()
            .map_err(|e| InnertubeError::Network(e.to_string()))?;
        let trimmed = text.strip_prefix(")]}'").unwrap_or(&text).trim();
        let json: Value =
            serde_json::from_str(trimmed).map_err(|e| InnertubeError::Parse(e.to_string()))?;
        let visitor = json
            .pointer("/0/2/0/0/13")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| InnertubeError::Parse(String::from("visitorData missing")))?;
        if let Ok(mut guard) = self.state.write() {
            guard.visitor_data = Some(visitor.clone());
        }
        Ok(visitor)
    }

    pub fn home(
        &self,
        continuation: Option<&str>,
        params: Option<&str>,
    ) -> Result<HomeFeed, InnertubeError> {
        let body = if continuation.is_some() {
            json!({
                "context": self.build_context(&CLIENT_WEB_REMIX, None)
            })
        } else {
            let mut map = serde_json::Map::new();
            map.insert(
                String::from("context"),
                self.build_context(&CLIENT_WEB_REMIX, None),
            );
            map.insert(
                String::from("browseId"),
                Value::String(String::from("FEmusic_home")),
            );
            if let Some(p) = params {
                map.insert(String::from("params"), Value::String(p.to_owned()));
            }
            Value::Object(map)
        };
        let json = self.post_json(&CLIENT_WEB_REMIX, "browse", &body, continuation)?;
        Ok(parser::parse_home_feed(&json))
    }

    pub fn radio_feed(&self) -> Result<HomeFeed, InnertubeError> {
        let home = self.home(None, None)?;
        let mut sections = Vec::new();
        for section in &home.sections {
            let lower = section.title.to_ascii_lowercase();
            if lower.contains("quick picks")
                || lower.contains("radio")
                || lower.contains("mix")
                || lower.contains("listen again")
                || lower.contains("recommended")
                || lower.contains("play")
            {
                sections.push(section.clone());
            }
        }
        if sections.is_empty() {
            sections = home.sections.clone();
        }
        Ok(HomeFeed {
            chips: home.chips,
            sections,
            continuation: home.continuation,
            background_url: home.background_url,
        })
    }

    pub fn explore(&self) -> Result<ExploreFeed, InnertubeError> {
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None),
            "browseId": "FEmusic_explore"
        });
        let json = self.post_json(&CLIENT_WEB_REMIX, "browse", &body, None)?;
        let charts = self.charts().unwrap_or_default();
        Ok(parser::parse_explore_feed(&json, charts))
    }

    pub fn charts(&self) -> Result<Vec<ShelfSection>, InnertubeError> {
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None),
            "browseId": "FEmusic_charts",
            "params": "ggMGCgQIgAQ%3D"
        });
        let json = self.post_json(&CLIENT_WEB_REMIX, "browse", &body, None)?;
        Ok(parser::parse_charts_sections(&json))
    }

    pub fn browse(
        &self,
        browse_id: &str,
        params: Option<&str>,
    ) -> Result<HomeFeed, InnertubeError> {
        if browse_id.trim().is_empty() {
            return Err(InnertubeError::InvalidInput(String::from(
                "empty browse_id",
            )));
        }
        let mut map = serde_json::Map::new();
        map.insert(
            String::from("context"),
            self.build_context(&CLIENT_WEB_REMIX, None),
        );
        map.insert(
            String::from("browseId"),
            Value::String(browse_id.to_owned()),
        );
        if let Some(p) = params {
            map.insert(String::from("params"), Value::String(p.to_owned()));
        }
        let json = self.post_json(&CLIENT_WEB_REMIX, "browse", &Value::Object(map), None)?;
        Ok(parser::parse_home_feed(&json))
    }

    pub fn search_summary(&self, query: &str) -> Result<SearchSummary, InnertubeError> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(SearchSummary::default());
        }
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None),
            "query": q
        });
        let json = self.post_json(&CLIENT_WEB_REMIX, "search", &body, None)?;
        Ok(parser::parse_search_summary(&json))
    }

    pub fn search(&self, query: &str, filter: SearchFilter) -> Result<SearchPage, InnertubeError> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(SearchPage::default());
        }
        if matches!(filter, SearchFilter::All) {
            return self.search_all_enriched(q);
        }
        self.search_filtered(q, filter)
    }

    fn search_filtered(&self, q: &str, filter: SearchFilter) -> Result<SearchPage, InnertubeError> {
        let mut map = serde_json::Map::new();
        map.insert(
            String::from("context"),
            self.build_context(&CLIENT_WEB_REMIX, None),
        );
        map.insert(String::from("query"), Value::String(q.to_owned()));
        if let Some(params) = filter.params() {
            map.insert(String::from("params"), Value::String(params.to_owned()));
        }
        let json = self.post_json(&CLIENT_WEB_REMIX, "search", &Value::Object(map), None)?;
        Ok(parser::parse_search_page(&json))
    }

    fn search_all_enriched(&self, q: &str) -> Result<SearchPage, InnertubeError> {
        let (summary_res, songs_res, videos_res, playlists_res) = std::thread::scope(|scope| {
            let s_handle = scope.spawn(|| self.search_summary(q));
            let songs_handle = scope.spawn(|| self.search_filtered(q, SearchFilter::Songs));
            let videos_handle = scope.spawn(|| self.search_filtered(q, SearchFilter::Videos));
            let playlists_handle = scope.spawn(|| self.search_filtered(q, SearchFilter::Playlists));
            (
                s_handle.join().unwrap_or_else(|_| {
                    Err(InnertubeError::Network(String::from(
                        "search task panicked",
                    )))
                }),
                songs_handle.join().unwrap_or_else(|_| {
                    Err(InnertubeError::Network(String::from("songs task panicked")))
                }),
                videos_handle.join().unwrap_or_else(|_| {
                    Err(InnertubeError::Network(String::from(
                        "videos task panicked",
                    )))
                }),
                playlists_handle.join().unwrap_or_else(|_| {
                    Err(InnertubeError::Network(String::from(
                        "playlists task panicked",
                    )))
                }),
            )
        });

        let mut items = Vec::new();
        let mut seen = HashSet::new();
        let mut push_unique = |item: CatalogItem| -> bool {
            let key = format!("{}:{}", item_kind_tag(&item), item.id());
            if item.id().is_empty() || !seen.insert(key) {
                return false;
            }
            items.push(item);
            true
        };

        let summary_ok = match summary_res {
            Ok(summary) => {
                for section in summary.sections {
                    for item in section.items {
                        push_unique(item);
                    }
                }
                true
            }
            Err(_) => false,
        };

        let mut continuation = None;
        let songs_ok = match songs_res {
            Ok(page) => {
                continuation = page.continuation;
                let mut added = 0_usize;
                for item in page.items {
                    if added >= 12 {
                        break;
                    }
                    if push_unique(item) {
                        added += 1;
                    }
                }
                true
            }
            Err(_) => false,
        };

        let videos_ok = match videos_res {
            Ok(page) => {
                if continuation.is_none() {
                    continuation = page.continuation;
                }
                let mut added = 0_usize;
                for item in page.items {
                    if added >= 10 {
                        break;
                    }
                    if push_unique(item) {
                        added += 1;
                    }
                }
                true
            }
            Err(_) => false,
        };

        let playlists_ok = match playlists_res {
            Ok(page) => {
                let mut added = 0_usize;
                for item in page.items {
                    if added >= 12 {
                        break;
                    }
                    if push_unique(item) {
                        added += 1;
                    }
                }
                true
            }
            Err(_) => false,
        };

        if !summary_ok && !songs_ok && !videos_ok && !playlists_ok {
            return Err(InnertubeError::Network(String::from(
                "all search requests failed",
            )));
        }

        Ok(SearchPage {
            items,
            continuation,
        })
    }

    pub fn search_continuation(&self, continuation: &str) -> Result<SearchPage, InnertubeError> {
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None)
        });
        let json = self.post_json(&CLIENT_WEB_REMIX, "search", &body, Some(continuation))?;
        Ok(parser::parse_search_page(&json))
    }

    pub fn search_suggestions(&self, query: &str) -> Result<SearchSuggestions, InnertubeError> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(SearchSuggestions::default());
        }
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None),
            "input": q
        });
        let json = self.post_json(
            &CLIENT_WEB_REMIX,
            "music/get_search_suggestions",
            &body,
            None,
        )?;
        Ok(parser::parse_search_suggestions(&json))
    }

    pub fn artist(&self, browse_id: &str) -> Result<ArtistPage, InnertubeError> {
        if browse_id.trim().is_empty() {
            return Err(InnertubeError::InvalidInput(String::from(
                "empty artist browse_id",
            )));
        }
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None),
            "browseId": browse_id
        });
        let json = self.post_json(&CLIENT_WEB_REMIX, "browse", &body, None)?;
        Ok(parser::parse_artist_page(&json, browse_id))
    }

    pub fn album(&self, browse_id: &str) -> Result<AlbumPage, InnertubeError> {
        if browse_id.trim().is_empty() {
            return Err(InnertubeError::InvalidInput(String::from(
                "empty album browse_id",
            )));
        }
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None),
            "browseId": browse_id
        });
        let json = self.post_json(&CLIENT_WEB_REMIX, "browse", &body, None)?;
        let mut page = parser::parse_album_page(&json, browse_id);
        if page.songs.is_empty()
            && let Some(pl_id) = page.album.playlist_id.clone()
            && let Ok(pl) = self.playlist(&pl_id)
        {
            page.songs = pl.songs;
        }
        Ok(page)
    }

    pub fn playlist(&self, playlist_id: &str) -> Result<PlaylistPage, InnertubeError> {
        let trimmed = playlist_id.trim();
        if trimmed.is_empty() {
            return Err(InnertubeError::InvalidInput(String::from(
                "empty playlist_id",
            )));
        }
        let browse_id = if trimmed.starts_with("VL") {
            trimmed.to_owned()
        } else {
            format!("VL{trimmed}")
        };
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None),
            "browseId": browse_id
        });
        let json = self.post_json(&CLIENT_WEB_REMIX, "browse", &body, None)?;
        Ok(parser::parse_playlist_page(&json, trimmed))
    }

    pub fn playlist_continuation(
        &self,
        continuation: &str,
    ) -> Result<PlaylistPage, InnertubeError> {
        let body = json!({
            "context": self.build_context(&CLIENT_WEB_REMIX, None)
        });
        let json = self.post_json(&CLIENT_WEB_REMIX, "browse", &body, Some(continuation))?;
        Ok(parser::parse_playlist_page(&json, ""))
    }

    pub fn next_queue(
        &self,
        video_id: Option<&str>,
        playlist_id: Option<&str>,
        continuation: Option<&str>,
    ) -> Result<NextQueuePage, InnertubeError> {
        let mut map = serde_json::Map::new();
        map.insert(
            String::from("context"),
            self.build_context(&CLIENT_WEB_REMIX, None),
        );
        if let Some(vid) = video_id {
            map.insert(String::from("videoId"), Value::String(vid.to_owned()));
        }
        let effective_playlist = playlist_id
            .map(str::to_owned)
            .or_else(|| video_id.map(|vid| format!("RDAMVM{vid}")));
        if let Some(pl) = &effective_playlist {
            map.insert(String::from("playlistId"), Value::String(pl.clone()));
        }
        map.insert(String::from("isAudioOnly"), Value::Bool(true));
        map.insert(
            String::from("enablePersistentPlaylistPanel"),
            Value::Bool(true),
        );
        map.insert(
            String::from("tunerSettingValue"),
            Value::String(String::from("AUTOMIX_SETTING_NORMAL")),
        );

        let json = self.post_json(&CLIENT_WEB_REMIX, "next", &Value::Object(map), continuation)?;
        let (mut page, automix) = parser::parse_next_queue(&json);

        if continuation.is_none()
            && page.tracks.len() <= 1
            && let Some(target) = automix
            && let Ok(mut auto_page) = self.next_queue_raw(
                target.video_id.as_deref(),
                target.playlist_id.as_deref(),
                target.params.as_deref(),
            )
        {
            let mut combined = page.tracks;
            for t in auto_page.tracks.drain(..) {
                if !combined
                    .iter()
                    .any(|existing| existing.video_id == t.video_id)
                {
                    combined.push(t);
                }
            }
            page.tracks = combined;
            if page.continuation.is_none() {
                page.continuation = auto_page.continuation;
            }
            if page.playlist_id.is_none() {
                page.playlist_id = auto_page.playlist_id;
            }
        }

        Ok(page)
    }

    fn next_queue_raw(
        &self,
        video_id: Option<&str>,
        playlist_id: Option<&str>,
        params: Option<&str>,
    ) -> Result<NextQueuePage, InnertubeError> {
        let mut map = serde_json::Map::new();
        map.insert(
            String::from("context"),
            self.build_context(&CLIENT_WEB_REMIX, None),
        );
        if let Some(vid) = video_id {
            map.insert(String::from("videoId"), Value::String(vid.to_owned()));
        }
        if let Some(pl) = playlist_id {
            map.insert(String::from("playlistId"), Value::String(pl.to_owned()));
        }
        if let Some(p) = params {
            map.insert(String::from("params"), Value::String(p.to_owned()));
        }
        map.insert(String::from("isAudioOnly"), Value::Bool(true));
        let json = self.post_json(&CLIENT_WEB_REMIX, "next", &Value::Object(map), None)?;
        let (page, _) = parser::parse_next_queue(&json);
        Ok(page)
    }

    pub fn resolve_audio_stream(
        &self,
        video_id: &str,
    ) -> Result<ResolvedAudioStream, InnertubeError> {
        self.resolve_audio_stream_with_quality(video_id, 0)
    }

    pub fn resolve_audio_stream_with_quality(
        &self,
        video_id: &str,
        quality_mode: u8,
    ) -> Result<ResolvedAudioStream, InnertubeError> {
        self.resolve_audio_stream_with_options(video_id, quality_mode, 0)
    }

    pub fn resolve_audio_stream_with_options(
        &self,
        video_id: &str,
        quality_mode: u8,
        client_offset: usize,
    ) -> Result<ResolvedAudioStream, InnertubeError> {
        self.find_audio_stream(video_id, quality_mode, client_offset, None)
    }

    /// Finds a new URL for exactly the same media file, so a player can continue mid-song.
    pub fn refresh_audio_stream(
        &self,
        video_id: &str,
        itag: u32,
        content_length: Option<u64>,
        client_offset: usize,
    ) -> Result<ResolvedAudioStream, InnertubeError> {
        let target = StreamTarget {
            itag,
            content_length,
        };
        self.find_audio_stream(video_id, 0, client_offset, Some(target))
    }

    fn find_audio_stream(
        &self,
        video_id: &str,
        quality_mode: u8,
        client_offset: usize,
        target: Option<StreamTarget>,
    ) -> Result<ResolvedAudioStream, InnertubeError> {
        let vid = video_id.trim();
        if vid.is_empty() {
            return Err(InnertubeError::InvalidInput(String::from("empty video_id")));
        }

        let search = Arc::new(StreamSearch {
            target,
            ..Default::default()
        });
        let (tx, rx) = std::sync::mpsc::channel();
        let mut fallback = None;
        let mut error = None;
        let mut started = false;
        for worker in 0..2 {
            let client = self.clone();
            let id = vid.to_owned();
            let sender = tx.clone();
            let worker_search = Arc::clone(&search);
            let task = std::thread::Builder::new()
                .name(format!("stream-source-{worker}"))
                .spawn(move || {
                    let result =
                        client.try_player_clients(&id, quality_mode, client_offset, &worker_search);
                    let _ = sender.send(result);
                });
            if task.is_err() {
                continue;
            }
            started = true;
            if worker == 0 {
                match rx.recv_timeout(Duration::from_millis(400)) {
                    Ok(Ok(stream)) if !stream.is_complete() => fallback = Some(stream),
                    Ok(result) => return result,
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                    Err(_) => break,
                }
            }
        }
        drop(tx);
        if !started {
            return self.try_player_clients(vid, quality_mode, client_offset, &search);
        }
        for result in rx {
            match result {
                Ok(stream) if stream.is_complete() => return Ok(stream),
                Ok(stream) => fallback = Some(stream),
                Err(err) => error = Some(err),
            }
        }
        fallback.ok_or_else(|| {
            error.unwrap_or_else(|| {
                InnertubeError::NoAudioStream(format!("no playable audio stream for {vid}"))
            })
        })
    }

    fn try_player_clients(
        &self,
        vid: &str,
        quality_mode: u8,
        client_offset: usize,
        search: &StreamSearch,
    ) -> Result<ResolvedAudioStream, InnertubeError> {
        let mut progressive_fallback: Option<ResolvedAudioStream> = None;
        let mut last_error: Option<String> = None;

        let total = PLAYER_CLIENTS.len();
        let start = client_offset % total;
        while !search.ready.load(Ordering::Relaxed) {
            let step = search.next.fetch_add(1, Ordering::Relaxed);
            if step >= total {
                break;
            }
            let client = &PLAYER_CLIENTS[(start + step) % total];
            let body = json!({
                "context": self.build_context(client, Some(vid)),
                "videoId": vid,
                "contentCheckOk": true,
                "racyCheckOk": true
            });

            let response = match self.post_json(client, "player", &body, None) {
                Ok(val) => val,
                Err(err) => {
                    last_error = Some(err.to_string());
                    continue;
                }
            };

            if response
                .pointer("/videoDetails/isLive")
                .and_then(Value::as_bool)
                == Some(true)
            {
                let Some(manifest) = response
                    .pointer("/streamingData/hlsManifestUrl")
                    .and_then(Value::as_str)
                    .filter(|url| url.starts_with("https://"))
                else {
                    continue;
                };
                let Ok(mut playlist) = self
                    .probe_http
                    .get(manifest)
                    .header("User-Agent", client.user_agent)
                    .send()
                    .and_then(|r| r.error_for_status())
                else {
                    continue;
                };
                let mut body = String::new();
                if playlist
                    .by_ref()
                    .take(512 * 1024)
                    .read_to_string(&mut body)
                    .is_err()
                {
                    continue;
                }
                let Some(url) = live_audio_url(&body, quality_mode) else {
                    continue;
                };
                search.ready.store(true, Ordering::Relaxed);
                return Ok(ResolvedAudioStream {
                    video_id: vid.to_owned(),
                    url: url.to_owned(),
                    mime_type: "application/vnd.apple.mpegurl".into(),
                    codec: crate::catalog::AudioCodec::Aac,
                    user_agent: client.user_agent.to_owned(),
                    client_name: client.client_name.to_owned(),
                    ..Default::default()
                });
            }

            let loudness_db_x100 = parser::parse_player_loudness_x100(&response);

            let (mut candidates, _) = match parser::parse_player_audio_candidates(&response) {
                Ok(res) => res,
                Err(reason) => {
                    last_error = Some(reason);
                    continue;
                }
            };
            if let Some(target) = search.target {
                candidates.retain(|candidate| target.matches(candidate));
            }
            match quality_mode {
                1 => candidates.sort_by_key(|candidate| std::cmp::Reverse(candidate.bitrate_bps)),
                2 => candidates.sort_by_key(|c| c.bitrate_bps.abs_diff(128_000)),
                3 => candidates.sort_by_key(|a| a.bitrate_bps),
                _ => {}
            }

            for candidate in candidates {
                if search.ready.load(Ordering::Relaxed) {
                    break;
                }
                let is_web_client = matches!(
                    client.client_name,
                    "WEB_REMIX" | "WEB" | "TVHTML5_SIMPLY_EMBEDDED_PLAYER" | "VISIONOS"
                );
                let mut headers = vec![
                    (String::from("User-Agent"), client.user_agent.to_owned()),
                    (String::from("Accept"), String::from("*/*")),
                ];
                if is_web_client {
                    headers.push((String::from("Origin"), ORIGIN_YOUTUBE_MUSIC.to_owned()));
                    headers.push((String::from("Referer"), REFERER_YOUTUBE_MUSIC.to_owned()));
                }

                let mut initial_bytes = Vec::new();
                let probe = self.probe_audio_stream(
                    &candidate.url,
                    &headers,
                    candidate.content_length,
                    &mut initial_bytes,
                );

                let resolved = ResolvedAudioStream {
                    initial_bytes,
                    video_id: vid.to_owned(),
                    url: candidate.url,
                    itag: candidate.itag,
                    mime_type: candidate.mime_type,
                    codec: candidate.codec,
                    bitrate_bps: candidate.bitrate_bps,
                    bitrate_kbps: (candidate.bitrate_bps + 500) / 1000,
                    sample_rate_hz: candidate.sample_rate_hz,
                    channels: candidate.channels,
                    duration_ms: candidate.duration_ms,
                    content_length: candidate.content_length,
                    loudness_db_x100: candidate.loudness_db_x100.or(loudness_db_x100),
                    is_range_readable: probe == ProbeResult::RangeReadable,
                    user_agent: client.user_agent.to_owned(),
                    request_headers: headers,
                    client_name: client.client_name.to_owned(),
                };

                match probe {
                    ProbeResult::RangeReadable => {
                        search.ready.store(true, Ordering::Relaxed);
                        return Ok(resolved);
                    }
                    ProbeResult::PrefixReadable | ProbeResult::ProgressiveReadable => {
                        if progressive_fallback.is_none() {
                            progressive_fallback = Some(resolved);
                        }
                    }
                    ProbeResult::Refused | ProbeResult::Unavailable => {}
                }
            }
        }

        if let Some(fallback) = progressive_fallback {
            return Ok(fallback);
        }

        Err(InnertubeError::NoAudioStream(last_error.unwrap_or_else(
            || format!("no playable audio stream for {vid}"),
        )))
    }

    pub fn fetch_lyrics(
        &self,
        video_id: &str,
        title: &str,
        artist: &str,
        duration_secs: Option<u64>,
        lyrics_browse_id: Option<&str>,
    ) -> Result<Option<ResolvedLyrics>, InnertubeError> {
        if let Some(found) = lyrics_client::fetch_lrclib(&self.http, title, artist, duration_secs) {
            return Ok(Some(found));
        }

        let browse_id = match lyrics_browse_id {
            Some(id) if !id.is_empty() => Some(id.to_owned()),
            _ if !video_id.trim().is_empty() => self
                .next_queue(Some(video_id), None, None)
                .ok()
                .and_then(|q| q.lyrics_browse_id),
            _ => None,
        };

        if let Some(id) = browse_id {
            let body = json!({
                "context": self.build_context(&CLIENT_WEB_REMIX, None),
                "browseId": id
            });
            if let Ok(json) = self.post_json(&CLIENT_WEB_REMIX, "browse", &body, None)
                && let Some(raw) = parser::parse_browse_lyrics(&json)
            {
                let parsed = Lyrics::parse(&raw);
                if !parsed.lines.is_empty() {
                    return Ok(Some(ResolvedLyrics {
                        source: String::from("YouTube Music"),
                        synced: false,
                        lyrics: parsed,
                        raw,
                    }));
                }
            }
        }

        Ok(None)
    }

    pub fn fetch_image_bytes(&self, url: &str) -> Result<Vec<u8>, InnertubeError> {
        let normalized = parser::normalize_thumbnail_url(url);
        if !normalized.starts_with("https://") && !normalized.starts_with("http://") {
            return Err(InnertubeError::InvalidInput(String::from(
                "invalid image url",
            )));
        }
        let resp = self
            .http
            .get(&normalized)
            .header("User-Agent", USER_AGENT_WEB)
            .header("Accept", "image/*,*/*;q=0.8")
            .send()
            .map_err(|e| InnertubeError::Network(e.to_string()))?;
        if !resp.status().is_success() {
            return Err(InnertubeError::HttpStatus(resp.status().as_u16()));
        }
        let mut bytes = Vec::new();
        resp.take((MAX_IMAGE_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|e| InnertubeError::Network(e.to_string()))?;
        if bytes.len() > MAX_IMAGE_BYTES {
            return Err(InnertubeError::Parse(String::from(
                "image exceeds 8 MiB limit",
            )));
        }
        Ok(bytes)
    }

    pub fn upscale_thumbnail_url(url: &str, size_px: u32) -> String {
        parser::upscale_thumbnail_url(url, size_px)
    }

    fn probe_audio_stream(
        &self,
        url: &str,
        headers: &[(String, String)],
        content_length: Option<u64>,
        initial_bytes: &mut Vec<u8>,
    ) -> ProbeResult {
        let start = 0;
        let end = content_length
            .filter(|&len| len > 0)
            .unwrap_or(u64::MAX)
            .min(crate::catalog::STREAM_PREFIX_BYTES)
            - 1;
        let use_query_range = url.contains("googlevideo.com/videoplayback")
            && !url.contains("&range=")
            && !url.contains("?range=");
        let mut req = if use_query_range {
            let ranged = format!("{url}&range={start}-{end}");
            self.probe_http
                .get(&ranged)
                .header("Accept-Encoding", "identity")
        } else {
            self.probe_http
                .get(url)
                .header("Accept-Encoding", "identity")
                .header("Range", format!("bytes={start}-{end}"))
        };
        for (k, v) in headers {
            req = req.header(k.as_str(), v.as_str());
        }
        let resp = match req.send() {
            Ok(r) => r,
            Err(_) => return ProbeResult::Unavailable,
        };

        let status = resp.status().as_u16();
        if matches!(status, 401 | 403 | 404 | 410 | 416) {
            return ProbeResult::Refused;
        }
        if status != 200 && status != 206 {
            return ProbeResult::Unavailable;
        }

        let content_type = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();

        if !content_type.starts_with("audio/")
            && !matches!(
                content_type.as_str(),
                "video/mp4" | "video/webm" | "application/octet-stream"
            )
        {
            return ProbeResult::Refused;
        }

        if status == 206 || use_query_range {
            if resp.take(end + 2).read_to_end(initial_bytes).is_err() || initial_bytes.is_empty() {
                return ProbeResult::Unavailable;
            }
            if initial_bytes.len() as u64 != end + 1 {
                initial_bytes.clear();
            }
            match content_length {
                Some(total)
                    if total > GATED_STREAM_BYTES
                        && !self.tail_is_readable(url, headers, total, use_query_range) =>
                {
                    ProbeResult::PrefixReadable
                }
                _ => ProbeResult::RangeReadable,
            }
        } else if resp.take(1).read(&mut [0]).unwrap_or(0) == 0 {
            ProbeResult::Unavailable
        } else {
            ProbeResult::ProgressiveReadable
        }
    }

    fn tail_is_readable(
        &self,
        url: &str,
        headers: &[(String, String)],
        total: u64,
        use_query_range: bool,
    ) -> bool {
        let (start, end) = (total - TAIL_PROBE_BYTES, total - 1);
        let mut req = if use_query_range {
            self.probe_http.get(format!("{url}&range={start}-{end}"))
        } else {
            self.probe_http
                .get(url)
                .header("Range", format!("bytes={start}-{end}"))
        }
        .header("Accept-Encoding", "identity");
        for (k, v) in headers {
            req = req.header(k.as_str(), v.as_str());
        }
        req.send().is_ok_and(|resp| resp.status().is_success())
    }

    fn build_context(&self, client: &ClientProfile, embed_video_id: Option<&str>) -> Value {
        let (gl, hl, visitor_data, data_sync_id) = match self.state.read() {
            Ok(guard) => (
                guard.gl.clone(),
                guard.hl.clone(),
                guard.visitor_data.clone(),
                guard.data_sync_id.clone(),
            ),
            Err(_) => (String::from("US"), String::from("en"), None, None),
        };

        let mut client_obj = serde_json::Map::new();
        client_obj.insert(
            String::from("clientName"),
            Value::String(client.client_name.to_owned()),
        );
        client_obj.insert(
            String::from("clientVersion"),
            Value::String(client.client_version.to_owned()),
        );
        client_obj.insert(
            String::from("userAgent"),
            Value::String(client.user_agent.to_owned()),
        );
        client_obj.insert(String::from("gl"), Value::String(gl));
        client_obj.insert(String::from("hl"), Value::String(hl));
        if let Some(v) = visitor_data {
            client_obj.insert(String::from("visitorData"), Value::String(v));
        }
        if let Some(os) = client.os_name {
            client_obj.insert(String::from("osName"), Value::String(os.to_owned()));
        }
        if let Some(osv) = client.os_version {
            client_obj.insert(String::from("osVersion"), Value::String(osv.to_owned()));
        }
        if let Some(make) = client.device_make {
            client_obj.insert(String::from("deviceMake"), Value::String(make.to_owned()));
        }
        if let Some(model) = client.device_model {
            client_obj.insert(String::from("deviceModel"), Value::String(model.to_owned()));
        }
        if let Some(sdk) = client.android_sdk_version {
            client_obj.insert(
                String::from("androidSdkVersion"),
                Value::String(sdk.to_owned()),
            );
        }

        let mut root = serde_json::Map::new();
        root.insert(String::from("client"), Value::Object(client_obj));
        let login_supported = matches!(
            client.client_name,
            "WEB_REMIX" | "TVHTML5" | "TVHTML5_SIMPLY_EMBEDDED_PLAYER" | "ANDROID"
        );
        if login_supported && let Some(sync_id) = data_sync_id {
            root.insert(String::from("user"), json!({ "onBehalfOfUser": sync_id }));
        }
        if client.is_embedded
            && let Some(vid) = embed_video_id
        {
            root.insert(
                String::from("thirdParty"),
                json!({ "embedUrl": format!("https://www.youtube.com/watch?v={vid}") }),
            );
        }
        Value::Object(root)
    }

    fn build_headers(&self, client: &ClientProfile) -> HeaderMap {
        let mut headers = HeaderMap::new();
        let insert = |headers: &mut HeaderMap, name: &'static str, val: &str| {
            if let (Ok(k), Ok(v)) = (
                HeaderName::from_bytes(name.as_bytes()),
                HeaderValue::from_str(val),
            ) {
                headers.insert(k, v);
            }
        };
        insert(&mut headers, "User-Agent", client.user_agent);
        insert(&mut headers, "Content-Type", "application/json");
        insert(&mut headers, "X-Goog-Api-Format-Version", "1");
        insert(&mut headers, "X-YouTube-Client-Name", client.client_id);
        insert(
            &mut headers,
            "X-YouTube-Client-Version",
            client.client_version,
        );
        let is_yt_direct = client.api_host == API_URL_YOUTUBE;
        let is_web_or_tv = matches!(
            client.client_name,
            "WEB_REMIX" | "TVHTML5" | "TVHTML5_SIMPLY_EMBEDDED_PLAYER"
        );
        if is_yt_direct {
            insert(&mut headers, "Origin", ORIGIN_YOUTUBE);
        } else if is_web_or_tv {
            insert(&mut headers, "X-Origin", ORIGIN_YOUTUBE_MUSIC);
            insert(&mut headers, "Origin", ORIGIN_YOUTUBE_MUSIC);
            insert(&mut headers, "Referer", REFERER_YOUTUBE_MUSIC);
        }
        let login_supported = matches!(
            client.client_name,
            "WEB_REMIX" | "TVHTML5" | "TVHTML5_SIMPLY_EMBEDDED_PLAYER" | "ANDROID"
        );
        if let Ok(guard) = self.state.read() {
            if let Some(visitor) = &guard.visitor_data {
                insert(&mut headers, "X-Goog-Visitor-Id", visitor);
            }
            if login_supported && let Some(cookie) = &guard.cookie {
                insert(&mut headers, "Cookie", cookie);
                insert(&mut headers, "X-Goog-AuthUser", "0");
                if let Some(sync_id) = &guard.data_sync_id {
                    insert(&mut headers, "X-Goog-PageId", sync_id);
                }
                let epoch_secs = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                if let Some(auth_header) =
                    auth::sapisidhash(cookie, epoch_secs, ORIGIN_YOUTUBE_MUSIC)
                {
                    insert(&mut headers, "Authorization", &auth_header);
                }
            }
        }
        headers
    }

    fn post_json_once(
        &self,
        client: &ClientProfile,
        endpoint: &str,
        body: &Value,
    ) -> Result<Value, InnertubeError> {
        let url = format!("{}{endpoint}?prettyPrint=false", client.api_host);
        let headers = self.build_headers(client);
        let resp = self
            .http
            .post(&url)
            .headers(headers)
            .json(body)
            .send()
            .map_err(|e| InnertubeError::Network(e.to_string()))?;
        let status = resp.status().as_u16();
        if status == 401 || status == 403 {
            return Err(InnertubeError::AuthRequired);
        }
        if !resp.status().is_success() {
            return Err(InnertubeError::HttpStatus(status));
        }
        resp.json()
            .map_err(|e| InnertubeError::Parse(e.to_string()))
    }

    fn post_json(
        &self,
        client: &ClientProfile,
        endpoint: &str,
        body: &Value,
        continuation: Option<&str>,
    ) -> Result<Value, InnertubeError> {
        let mut url = format!("{}{endpoint}?prettyPrint=false", client.api_host);
        if let Some(tok) = continuation {
            let encoded: String = url::form_urlencoded::byte_serialize(tok.as_bytes()).collect();
            url.push_str("&continuation=");
            url.push_str(&encoded);
            url.push_str("&ctoken=");
            url.push_str(&encoded);
        }

        let mut backoff_ms = 350_u64;
        for attempt in 0..MAX_RETRIES {
            let headers = self.build_headers(client);
            let result = self.http.post(&url).headers(headers).json(body).send();
            match result {
                Ok(resp) => {
                    let status = resp.status().as_u16();
                    if status == 429 {
                        let retry_ms = resp
                            .headers()
                            .get("retry-after")
                            .and_then(|v| v.to_str().ok())
                            .and_then(|s| s.parse::<u64>().ok())
                            .map(|s| s * 1000)
                            .unwrap_or(2_000);
                        if attempt + 1 >= MAX_RETRIES || retry_ms > 5_000 {
                            return Err(InnertubeError::RateLimited {
                                retry_after_ms: retry_ms,
                            });
                        }
                        std::thread::sleep(Duration::from_millis(retry_ms));
                        continue;
                    }
                    if (500..=599).contains(&status) && attempt + 1 < MAX_RETRIES {
                        std::thread::sleep(Duration::from_millis(backoff_ms));
                        backoff_ms *= 2;
                        continue;
                    }
                    if !resp.status().is_success() {
                        return Err(InnertubeError::HttpStatus(status));
                    }
                    let json: Value = resp
                        .json()
                        .map_err(|e| InnertubeError::Parse(e.to_string()))?;
                    if let Some(visitor) = json
                        .pointer("/responseContext/visitorData")
                        .and_then(Value::as_str)
                        && let Ok(mut guard) = self.state.write()
                        && guard.visitor_data.is_none()
                    {
                        guard.visitor_data = Some(visitor.to_owned());
                    }
                    return Ok(json);
                }
                Err(err) => {
                    if attempt + 1 >= MAX_RETRIES {
                        return Err(InnertubeError::Network(err.to_string()));
                    }
                    std::thread::sleep(Duration::from_millis(backoff_ms));
                    backoff_ms *= 2;
                }
            }
        }
        Err(InnertubeError::Network(String::from(
            "request retries exhausted",
        )))
    }
}

fn item_kind_tag(item: &CatalogItem) -> &'static str {
    match item {
        CatalogItem::Song(_) => "song",
        CatalogItem::Album(_) => "album",
        CatalogItem::Artist(_) => "artist",
        CatalogItem::Playlist(_) => "playlist",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{AudioCodec, CatalogItem};

    #[test]
    fn upscale_thumbnail_updates_googleusercontent_size() {
        let raw = "https://lh3.googleusercontent.com/abc123=w120-h120-l90-rj";
        let upscaled = InnertubeClient::upscale_thumbnail_url(raw, 1024);
        assert_eq!(
            upscaled,
            "https://lh3.googleusercontent.com/abc123=w1024-h1024-l90-rj"
        );
    }

    #[test]
    fn audio_codec_and_badge_formatting() {
        assert_eq!(
            AudioCodec::from_mime_type("audio/webm; codecs=\"opus\""),
            AudioCodec::Opus
        );
        assert_eq!(
            AudioCodec::from_mime_type("audio/mp4; codecs=\"mp4a.40.2\""),
            AudioCodec::Aac
        );
        let stream = ResolvedAudioStream {
            codec: AudioCodec::Opus,
            bitrate_kbps: 146,
            sample_rate_hz: 48_000,
            ..Default::default()
        };
        assert_eq!(stream.badge_text(), "OPUS 146kbps 48.0kHz");
    }

    #[test]
    fn live_innertube_search_and_stream_resolution() {
        let client = InnertubeClient::new().expect("client init");
        let search = client
            .search("Daft Punk Get Lucky", SearchFilter::Songs)
            .expect("live search songs");
        assert!(
            !search.items.is_empty(),
            "expected non-empty live search results"
        );

        let first_track = search
            .items
            .iter()
            .find_map(|item| match item {
                CatalogItem::Song(track) => Some(track),
                _ => None,
            })
            .expect("expected at least one song in search results");
        assert!(!first_track.video_id.is_empty());
        assert!(!first_track.title.is_empty());
        assert!(first_track.thumbnail_url.is_some());

        let stream = client
            .resolve_audio_stream(&first_track.video_id)
            .expect("live stream resolution");
        assert!(stream.url.starts_with("https://"));
        assert!(stream.bitrate_kbps > 0);
        assert!(stream.sample_rate_hz > 0);
        assert_ne!(stream.codec, AudioCodec::Unknown);
    }

    #[test]
    fn live_innertube_home_explore_and_lyrics() {
        let client = InnertubeClient::new().expect("client init");
        let home = client.home(None, None).expect("live home feed");
        assert!(!home.sections.is_empty(), "expected home sections");

        let explore = client.explore().expect("live explore feed");
        assert!(
            !explore.moods.is_empty() || !explore.sections.is_empty(),
            "expected explore moods or sections"
        );

        let lyrics = client
            .fetch_lyrics("", "Get Lucky", "Daft Punk", Some(248), None)
            .expect("lrclib fetch");
        assert!(lyrics.is_some(), "expected lyrics from LRCLIB");
    }

    #[test]
    fn live_innertube_artist_queue_radio_and_artwork() {
        let client = InnertubeClient::new().expect("client init");

        let artists = client
            .search("Daft Punk", SearchFilter::Artists)
            .expect("live search artists");
        let artist_id = artists
            .items
            .iter()
            .find_map(|item| match item {
                CatalogItem::Artist(a) => Some(a.browse_id.clone()),
                _ => None,
            })
            .expect("expected artist result");

        let artist_page = client.artist(&artist_id).expect("live artist page");
        assert!(!artist_page.name.is_empty());
        assert!(
            !artist_page.top_songs.is_empty(),
            "expected top songs on artist page"
        );

        let seed = &artist_page.top_songs[0];
        let queue = client
            .next_queue(Some(&seed.video_id), None, None)
            .expect("live next queue");
        assert!(!queue.tracks.is_empty(), "expected up-next tracks");

        let radio = client.radio_feed().expect("live radio feed");
        assert!(!radio.sections.is_empty(), "expected radio sections");

        if let Some(thumb) = seed.thumbnail_url.as_deref() {
            let bytes = client.fetch_image_bytes(thumb).expect("artwork bytes");
            assert!(bytes.len() > 256, "expected non-empty artwork image bytes");
        }
    }

    #[test]
    fn live_search_daft_punk_songs_have_artists_and_non_403_streams() {
        let client = InnertubeClient::new().expect("client init");
        let summary = client.search_summary("Daft Punk").expect("search summary");
        let summary_songs: Vec<_> = summary
            .sections
            .iter()
            .flat_map(|s| s.items.iter())
            .filter_map(|item| match item {
                CatalogItem::Song(track) => Some(track),
                _ => None,
            })
            .collect();
        assert!(
            !summary_songs.is_empty(),
            "expected summary songs for Daft Punk"
        );
        for song in &summary_songs {
            assert!(
                !song.artist_display().is_empty(),
                "summary song '{}' ({}) missing artist",
                song.title,
                song.video_id
            );
        }

        let filtered = client
            .search("Daft Punk", SearchFilter::Songs)
            .expect("search songs");
        let songs: Vec<_> = filtered
            .items
            .iter()
            .filter_map(|item| match item {
                CatalogItem::Song(track) => Some(track),
                _ => None,
            })
            .collect();
        assert!(!songs.is_empty(), "expected filtered songs for Daft Punk");
        for song in &songs {
            assert!(
                !song.artist_display().is_empty(),
                "filtered song '{}' ({}) missing artist",
                song.title,
                song.video_id
            );
        }

        let target = summary_songs
            .iter()
            .find(|s| s.title.to_ascii_lowercase().contains("superheroes"))
            .copied()
            .unwrap_or(summary_songs[0]);
        let stream = client
            .resolve_audio_stream(&target.video_id)
            .expect("resolve stream for Daft Punk song");
        assert!(stream.is_range_readable, "expected range-readable stream");

        let mut req = client
            .probe_http
            .get(&stream.url)
            .header("Range", "bytes=0-524287");
        for (k, v) in &stream.request_headers {
            req = req.header(k.as_str(), v.as_str());
        }
        let resp = req.send().expect("512 KiB chunk fetch");
        assert!(
            resp.status().is_success(),
            "expected 200/206 for 512 KiB chunk, got {}",
            resp.status()
        );
    }

    #[test]
    fn sha1_and_sapisidhash_and_cookie_parsing() {
        assert_eq!(
            auth::sha1_hex(b"abc"),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(
            auth::sha1_hex(b""),
            "da39a3ee5e6b4b0d3255bfef95601890afd80709"
        );

        let cookie = "VISITOR_INFO1_LIVE=xyz; SAPISID=test_sapisid_value; SID=abc";
        let header = InnertubeClient::sapisidhash_from_cookie(cookie, 1_700_000_000)
            .expect("sapisidhash header");
        let expected_hash =
            auth::sha1_hex(b"1700000000 test_sapisid_value https://music.youtube.com");
        assert_eq!(header, format!("SAPISIDHASH 1700000000_{expected_hash}"));

        let fallback_cookie = "__Secure-3PAPISID=fallback_sid; OTHER=1";
        assert!(InnertubeClient::sapisidhash_from_cookie(fallback_cookie, 1_700_000_000).is_some());
        assert!(InnertubeClient::sapisidhash_from_cookie("SID=only_sid", 1_700_000_000).is_none());

        assert_eq!(
            auth::normalize_data_sync_id(Some("12345||67890")),
            Some(String::from("12345"))
        );
        assert_eq!(auth::normalize_data_sync_id(Some("null")), None);

        let client = InnertubeClient::new().expect("client init");
        assert!(!client.is_authenticated());
        client.set_auth(Some(AuthSession {
            cookie: cookie.to_owned(),
            data_sync_id: Some(String::from("chan_1||chan_2")),
            ..Default::default()
        }));
        assert!(client.is_authenticated());
        assert_eq!(
            client.auth().and_then(|a| a.data_sync_id),
            Some(String::from("chan_1"))
        );
        client.set_auth(None);
        assert!(!client.is_authenticated());
        assert!(matches!(
            client.like_video("dQw4w9WgXcQ", true),
            Err(InnertubeError::AuthRequired)
        ));
    }

    #[test]
    fn live_innertube_moods_charts_home_chips_and_related() {
        let client = InnertubeClient::new().expect("client init");

        let mood_sections = client.mood_and_genres().expect("mood_and_genres");
        assert!(!mood_sections.is_empty(), "expected mood sections");
        let first_mood = &mood_sections[0].items[0];
        let mood_feed = client
            .browse_mood(&first_mood.browse_id, first_mood.params.as_deref())
            .expect("browse_mood");
        assert!(
            !mood_feed.sections.is_empty(),
            "expected sections for mood '{}'",
            first_mood.title
        );

        let charts = client.charts().expect("charts");
        assert!(!charts.is_empty(), "expected chart sections");

        let home = client.home(None, None).expect("home");
        if let Some(chip) = home.chips.first() {
            let filtered = client
                .home(None, chip.params.as_deref())
                .expect("home chip filter");
            assert!(
                !filtered.sections.is_empty(),
                "expected sections for chip '{}'",
                chip.title
            );
        }

        let queue = client
            .next_queue(Some("dQw4w9WgXcQ"), None, None)
            .expect("next_queue");
        if let Some(related_id) = queue.related_browse_id.as_deref() {
            let related = client.related(related_id).expect("related");
            assert!(
                !related.songs.is_empty()
                    || !related.albums.is_empty()
                    || !related.artists.is_empty()
                    || !related.playlists.is_empty(),
                "expected related items"
            );
        }
    }
}
