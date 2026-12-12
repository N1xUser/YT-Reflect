use std::sync::{Arc, Mutex, mpsc};
use std::thread;

use yt_reflect_domain::catalog::{
    AccountInfo, AlbumPage, ArtistPage, AuthSession, CatalogItem, ExploreFeed, HistoryPage,
    HomeFeed, LibraryPage, MoodSection, NextQueuePage, PlaylistPage, ResolvedAudioStream,
    ResolvedLyrics, SearchFilter, SearchPage,
};
use yt_reflect_domain::innertube::InnertubeClient;

pub enum BackendJob {
    Home {
        epoch: u64,
        chip_index: Option<usize>,
        browse_id: Option<String>,
        params: Option<String>,
    },
    HomeMore {
        epoch: u64,
        continuation: String,
    },
    Radio,
    Explore,
    MoodPreview {
        index: usize,
        browse_id: String,
        params: Option<String>,
    },
    Browse {
        epoch: u64,
        title: String,
        subtitle: Option<String>,
        browse_id: String,
        params: Option<String>,
    },
    BrowseMore {
        epoch: u64,
        continuation: String,
    },
    Search {
        epoch: u64,
        query: String,
        filter: SearchFilter,
    },
    SearchMore {
        epoch: u64,
        continuation: String,
    },
    Artist {
        epoch: u64,
        browse_id: String,
    },
    Album {
        epoch: u64,
        browse_id: String,
    },
    Playlist {
        epoch: u64,
        playlist_id: String,
    },
    PlaylistMore {
        epoch: u64,
        continuation: String,
    },
    NextQueue {
        request: u64,
        video_id: Option<String>,
        playlist_id: Option<String>,
    },
    Lyrics {
        request: u64,
        video_id: String,
        title: String,
        artist: String,
        duration_secs: Option<u64>,
        lyrics_browse_id: Option<String>,
    },
    AccountInfo,
    SyncLibrary,
    LikeVideo {
        video_id: String,
        liked: bool,
    },
    SubscribeChannel {
        channel_id: String,
        subscribe: bool,
    },
    CreatePlaylist {
        title: String,
    },
    AddToPlaylist {
        playlist_id: String,
        video_id: String,
    },
    RegisterPlayback {
        video_id: String,
        playlist_id: Option<String>,
    },
}

pub enum StreamJob {
    Resolve {
        request: u64,
        prefetch: bool,
        video_id: String,
        quality_mode: u8,
        client_offset: usize,
    },
}

pub struct LibrarySyncBundle {
    pub playlists: Option<LibraryPage>,
    pub liked: Option<PlaylistPage>,
    pub albums: Option<LibraryPage>,
    pub artists: Option<LibraryPage>,
    pub history: Option<HistoryPage>,
}

pub enum BackendEvent {
    Home {
        epoch: u64,
        chip_index: Option<usize>,
        result: Result<HomeFeed, String>,
    },
    HomeMore {
        epoch: u64,
        result: Result<HomeFeed, String>,
    },
    Radio {
        result: Result<HomeFeed, String>,
    },
    Explore {
        result: Result<(ExploreFeed, Vec<MoodSection>), String>,
    },
    MoodPreview {
        index: usize,
        thumbnail_url: Option<String>,
    },
    Browse {
        epoch: u64,
        title: String,
        subtitle: Option<String>,
        result: Result<HomeFeed, String>,
    },
    BrowseMore {
        epoch: u64,
        result: Result<HomeFeed, String>,
    },
    Search {
        epoch: u64,
        result: Result<SearchPage, String>,
    },
    SearchMore {
        epoch: u64,
        result: Result<SearchPage, String>,
    },
    Artist {
        epoch: u64,
        result: Result<ArtistPage, String>,
    },
    Album {
        epoch: u64,
        result: Result<AlbumPage, String>,
    },
    Playlist {
        epoch: u64,
        result: Result<PlaylistPage, String>,
    },
    PlaylistMore {
        epoch: u64,
        result: Result<PlaylistPage, String>,
    },
    NextQueue {
        request: u64,
        result: Result<NextQueuePage, String>,
    },
    Stream {
        request: u64,
        prefetch: bool,
        result: Result<ResolvedAudioStream, String>,
    },
    Lyrics {
        request: u64,
        result: Option<ResolvedLyrics>,
    },
    AccountInfo {
        result: Result<AccountInfo, String>,
    },
    LibrarySynced(Box<LibrarySyncBundle>),
    PlaylistCreated {
        title: String,
        result: Result<String, String>,
    },
    WriteStatus {
        message: String,
    },
}

impl BackendEvent {
    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Self::Home { .. } => "Home",
            Self::HomeMore { .. } => "HomeMore",
            Self::Radio { .. } => "Radio",
            Self::Explore { .. } => "Explore",
            Self::MoodPreview { .. } => "MoodPreview",
            Self::Browse { .. } => "Browse",
            Self::BrowseMore { .. } => "BrowseMore",
            Self::Search { .. } => "Search",
            Self::SearchMore { .. } => "SearchMore",
            Self::Artist { .. } => "Artist",
            Self::Album { .. } => "Album",
            Self::Playlist { .. } => "Playlist",
            Self::PlaylistMore { .. } => "PlaylistMore",
            Self::NextQueue { .. } => "NextQueue",
            Self::Stream { .. } => "Stream",
            Self::Lyrics { .. } => "Lyrics",
            Self::AccountInfo { .. } => "AccountInfo",
            Self::LibrarySynced(..) => "LibrarySynced",
            Self::PlaylistCreated { .. } => "PlaylistCreated",
            Self::WriteStatus { .. } => "WriteStatus",
        }
    }
}

pub struct Backend {
    client: InnertubeClient,
    browse_tx: mpsc::Sender<BackendJob>,
    stream_tx: mpsc::Sender<StreamJob>,
    prefetch_tx: mpsc::Sender<StreamJob>,
}

impl Backend {
    pub fn new(emit: impl Fn(BackendEvent) + Send + Sync + 'static) -> Result<Self, String> {
        let client = InnertubeClient::new().map_err(|e| e.to_string())?;
        let emit = Arc::new(emit);

        let (browse_tx, browse_rx) = mpsc::channel::<BackendJob>();
        let browse_rx = Arc::new(Mutex::new(browse_rx));

        for worker_idx in 0..3 {
            let rx = Arc::clone(&browse_rx);
            let client = client.clone();
            let emit = Arc::clone(&emit);
            thread::Builder::new()
                .name(format!("yt-reflect-net-{worker_idx}"))
                .spawn(move || {
                    if worker_idx == 0 {
                        let _ = client.refresh_visitor_data();
                    }
                    loop {
                        let job = {
                            let Ok(guard) = rx.lock() else {
                                break;
                            };
                            guard.recv()
                        };
                        let Ok(job) = job else {
                            break;
                        };
                        if let Some(event) = run_browse_job(&client, job) {
                            emit(event);
                        }
                    }
                })
                .map_err(|e| e.to_string())?;
        }

        let stream_worker = |name: &str| -> Result<_, String> {
            let (tx, stream_rx) = mpsc::channel::<StreamJob>();
            let stream_client = client.clone();
            let stream_emit = Arc::clone(&emit);
            thread::Builder::new()
                .name(name.into())
                .spawn(move || {
                    while let Ok(first) = stream_rx.recv() {
                        let job = stream_rx.try_iter().last().unwrap_or(first);
                        let StreamJob::Resolve {
                            request,
                            prefetch,
                            video_id,
                            quality_mode,
                            client_offset,
                        } = job;
                        crate::diagnostics::record(format_args!("Resolving audio request {request}, prefetch={prefetch}"));
                        let result = stream_client
                            .resolve_audio_stream_with_options(&video_id, quality_mode, client_offset)
                            .map_err(|e| e.to_string());
                        crate::diagnostics::record(format_args!("Audio source request {request} complete, success={}", result.is_ok()));
                        stream_emit(BackendEvent::Stream {
                            request,
                            prefetch,
                            result,
                        });
                    }
                })
                .map_err(|e| e.to_string())?;
            Ok(tx)
        };
        let stream_tx = stream_worker("yt-reflect-stream-resolve")?;
        let prefetch_tx = stream_worker("yt-reflect-stream-prefetch")?;

        Ok(Self {
            client,
            browse_tx,
            stream_tx,
            prefetch_tx,
        })
    }

    pub fn client(&self) -> InnertubeClient {
        self.client.clone()
    }

    pub fn set_auth(&self, auth: Option<AuthSession>) {
        self.client.set_auth(auth);
    }

    pub fn is_authenticated(&self) -> bool {
        self.client.is_authenticated()
    }

    pub fn send(&self, job: BackendJob) {
        let _ = self.browse_tx.send(job);
    }

    pub fn resolve_stream(
        &self,
        request: u64,
        prefetch: bool,
        video_id: String,
        quality_mode: u8,
        client_offset: usize,
    ) {
        let tx = if prefetch {
            &self.prefetch_tx
        } else {
            &self.stream_tx
        };
        let _ = tx.send(StreamJob::Resolve {
            request,
            prefetch,
            video_id,
            quality_mode,
            client_offset,
        });
    }
}

fn run_browse_job(client: &InnertubeClient, job: BackendJob) -> Option<BackendEvent> {
    match job {
        BackendJob::Home {
            epoch,
            chip_index,
            browse_id,
            params,
        } => {
            let result = match browse_id.as_deref() {
                Some(id) if !id.is_empty() && id != "FEmusic_home" => {
                    client.browse(id, params.as_deref())
                }
                _ => client.home(None, params.as_deref()),
            }
            .map_err(|e| e.to_string());
            Some(BackendEvent::Home {
                epoch,
                chip_index,
                result,
            })
        }
        BackendJob::HomeMore {
            epoch,
            continuation,
        } => Some(BackendEvent::HomeMore {
            epoch,
            result: client
                .browse_continuation(&continuation)
                .map_err(|e| e.to_string()),
        }),
        BackendJob::Radio => Some(BackendEvent::Radio {
            result: client.radio_feed().map_err(|e| e.to_string()),
        }),
        BackendJob::Explore => {
            let result = client.explore().map(|feed| {
                let mood_sections = client.mood_and_genres().unwrap_or_default();
                (feed, mood_sections)
            });
            Some(BackendEvent::Explore {
                result: result.map_err(|e| e.to_string()),
            })
        }
        BackendJob::MoodPreview {
            index,
            browse_id,
            params,
        } => {
            let thumbnail_url = client
                .browse_mood(&browse_id, params.as_deref())
                .ok()
                .and_then(|feed| {
                    feed.sections.iter().find_map(|section| {
                        section.items.iter().find_map(|item| match item {
                            CatalogItem::Song(t) => t.thumbnail_url.clone(),
                            CatalogItem::Album(a) => a.thumbnail_url.clone(),
                            CatalogItem::Playlist(p) => p.thumbnail_url.clone(),
                            CatalogItem::Artist(a) => a.thumbnail_url.clone(),
                        })
                    })
                });
            Some(BackendEvent::MoodPreview {
                index,
                thumbnail_url,
            })
        }
        BackendJob::Browse {
            epoch,
            title,
            subtitle,
            browse_id,
            params,
        } => Some(BackendEvent::Browse {
            epoch,
            title,
            subtitle,
            result: client
                .browse_mood(&browse_id, params.as_deref())
                .map_err(|e| e.to_string()),
        }),
        BackendJob::BrowseMore {
            epoch,
            continuation,
        } => Some(BackendEvent::BrowseMore {
            epoch,
            result: client
                .browse_continuation(&continuation)
                .map_err(|e| e.to_string()),
        }),
        BackendJob::Search {
            epoch,
            query,
            filter,
        } => Some(BackendEvent::Search {
            epoch,
            result: client.search(&query, filter).map_err(|e| e.to_string()),
        }),
        BackendJob::SearchMore {
            epoch,
            continuation,
        } => Some(BackendEvent::SearchMore {
            epoch,
            result: client
                .search_continuation(&continuation)
                .map_err(|e| e.to_string()),
        }),
        BackendJob::Artist { epoch, browse_id } => Some(BackendEvent::Artist {
            epoch,
            result: client.artist(&browse_id).map_err(|e| e.to_string()),
        }),
        BackendJob::Album { epoch, browse_id } => Some(BackendEvent::Album {
            epoch,
            result: client.album(&browse_id).map_err(|e| e.to_string()),
        }),
        BackendJob::Playlist { epoch, playlist_id } => Some(BackendEvent::Playlist {
            epoch,
            result: client.playlist(&playlist_id).map_err(|e| e.to_string()),
        }),
        BackendJob::PlaylistMore {
            epoch,
            continuation,
        } => Some(BackendEvent::PlaylistMore {
            epoch,
            result: client
                .playlist_continuation(&continuation)
                .map_err(|e| e.to_string()),
        }),
        BackendJob::NextQueue {
            request,
            video_id,
            playlist_id,
        } => Some(BackendEvent::NextQueue {
            request,
            result: client
                .next_queue(video_id.as_deref(), playlist_id.as_deref(), None)
                .map_err(|e| e.to_string()),
        }),
        BackendJob::Lyrics {
            request,
            video_id,
            title,
            artist,
            duration_secs,
            lyrics_browse_id,
        } => Some(BackendEvent::Lyrics {
            request,
            result: client
                .fetch_lyrics(
                    &video_id,
                    &title,
                    &artist,
                    duration_secs,
                    lyrics_browse_id.as_deref(),
                )
                .ok()
                .flatten(),
        }),
        BackendJob::AccountInfo => Some(BackendEvent::AccountInfo {
            result: client.account_info().map_err(|e| e.to_string()),
        }),
        BackendJob::SyncLibrary => {
            let bundle = LibrarySyncBundle {
                playlists: client.library_playlists().ok(),
                liked: client.library_liked_songs().ok(),
                albums: client.library_albums().ok(),
                artists: client.library_artists().ok(),
                history: client.history().ok(),
            };
            Some(BackendEvent::LibrarySynced(Box::new(bundle)))
        }
        BackendJob::LikeVideo { video_id, liked } => {
            let message = match client.like_video(&video_id, liked) {
                Ok(()) => {
                    if liked {
                        String::from("Liked on YouTube Music")
                    } else {
                        String::from("Removed like on YouTube Music")
                    }
                }
                Err(err) => format!("Could not sync like: {err}"),
            };
            Some(BackendEvent::WriteStatus { message })
        }
        BackendJob::SubscribeChannel {
            channel_id,
            subscribe,
        } => {
            let message = match client.subscribe_channel(&channel_id, subscribe) {
                Ok(()) => {
                    if subscribe {
                        String::from("Subscribed on YouTube Music")
                    } else {
                        String::from("Unsubscribed on YouTube Music")
                    }
                }
                Err(err) => format!("Could not sync subscription: {err}"),
            };
            Some(BackendEvent::WriteStatus { message })
        }
        BackendJob::CreatePlaylist { title } => Some(BackendEvent::PlaylistCreated {
            result: client.create_playlist(&title).map_err(|e| e.to_string()),
            title,
        }),
        BackendJob::AddToPlaylist {
            playlist_id,
            video_id,
        } => {
            let message = match client.add_to_playlist(&playlist_id, &video_id) {
                Ok(()) => String::from("Added to YouTube Music playlist"),
                Err(err) => format!("Could not add to playlist: {err}"),
            };
            Some(BackendEvent::WriteStatus { message })
        }
        BackendJob::RegisterPlayback {
            video_id,
            playlist_id,
        } => {
            let _ = client.register_playback_history(&video_id, playlist_id.as_deref());
            None
        }
    }
}
