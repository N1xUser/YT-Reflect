use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;

use yt_reflect_audio::{StreamRefresh, StreamSource};

use yt_reflect_domain::catalog::{
    AccountInfo, AlbumPage, ArtistPage, AuthSession, CatalogItem, CommentsPage, ExploreFeed,
    HistoryPage, HomeFeed, LibraryPage, MoodSection, NextQueuePage, PlaylistPage, RelatedPage,
    ResolvedAudioStream, ResolvedLyrics, SearchFilter, SearchPage, Track,
};
use yt_reflect_domain::innertube::InnertubeClient;

use crate::prefs::SavedTrack;

/// Long playlists come in pages of about a hundred songs.
const MAX_COLLECTION_PAGES: usize = 50;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Collection {
    Album(String),
    Playlist(String),
}

/// What to do with all the songs of an album or playlist once they are known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollectionUse {
    Play,
    Shuffle,
    PlayNext,
    Enqueue,
    Download,
    /// Adds the remaining songs to the queue with this serial number.
    Extend(u64),
}

pub struct DownloadJob {
    pub track: SavedTrack,
    pub directory: PathBuf,
    pub quality_mode: u8,
    pub cancelled: Arc<AtomicBool>,
}

pub enum DownloadUpdate {
    Progress(u32),
    Done {
        track: Box<SavedTrack>,
        path: PathBuf,
        loudness_db_x100: Option<i32>,
        bytes: u64,
    },
    Cancelled,
    Failed(String),
}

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
    /// More songs like the last one in the queue.
    Autoplay {
        queue: u64,
        video_id: String,
    },
    Collect {
        collection: Collection,
        purpose: CollectionUse,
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
    DislikeVideo {
        video_id: String,
        disliked: bool,
    },
    RemoveFromPlaylist {
        playlist_id: String,
        video_id: String,
        set_video_id: String,
    },
    SavePlaylist {
        playlist_id: String,
        saved: bool,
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
    Related {
        epoch: u64,
        video_id: String,
    },
    Comments {
        epoch: u64,
        video_id: String,
    },
    CommentsMore {
        epoch: u64,
        token: String,
        replace: bool,
        parent: Option<String>,
    },
    SendComment {
        epoch: u64,
        params: String,
        parent: Option<String>,
        text: String,
    },
    LikeComment {
        epoch: u64,
        id: String,
        action: String,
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
    Autoplay {
        queue: u64,
        result: Result<NextQueuePage, String>,
    },
    Collected {
        purpose: CollectionUse,
        result: Result<(String, Vec<Track>), String>,
    },
    Download {
        video_id: String,
        update: DownloadUpdate,
    },
    RemovedFromPlaylist {
        playlist_id: String,
        result: Result<(), String>,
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
    Related {
        epoch: u64,
        result: Result<RelatedPage, String>,
    },
    Comments {
        epoch: u64,
        result: Result<Option<CommentsPage>, String>,
    },
    CommentsMore {
        epoch: u64,
        replace: bool,
        parent: Option<String>,
        result: Result<CommentsPage, String>,
    },
    CommentSent {
        epoch: u64,
        parent: Option<String>,
        text: String,
        result: Result<(), String>,
    },
    CommentLikeFailed {
        epoch: u64,
        id: String,
        error: String,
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
            Self::Autoplay { .. } => "Autoplay",
            Self::Collected { .. } => "Collected",
            Self::Download { .. } => "Download",
            Self::RemovedFromPlaylist { .. } => "RemovedFromPlaylist",
            Self::Stream { .. } => "Stream",
            Self::Lyrics { .. } => "Lyrics",
            Self::AccountInfo { .. } => "AccountInfo",
            Self::LibrarySynced(..) => "LibrarySynced",
            Self::PlaylistCreated { .. } => "PlaylistCreated",
            Self::WriteStatus { .. } => "WriteStatus",
            Self::Related { .. } => "Related",
            Self::Comments { .. } => "Comments",
            Self::CommentsMore { .. } => "CommentsMore",
            Self::CommentSent { .. } => "CommentSent",
            Self::CommentLikeFailed { .. } => "CommentLikeFailed",
        }
    }
}

pub struct Backend {
    client: InnertubeClient,
    browse_tx: mpsc::Sender<BackendJob>,
    stream_tx: mpsc::Sender<StreamJob>,
    prefetch_tx: mpsc::Sender<StreamJob>,
    download_tx: mpsc::Sender<DownloadJob>,
}

/// A stream that can replace its own URL while it plays.
pub fn stream_source(client: &InnertubeClient, stream: &ResolvedAudioStream) -> StreamSource {
    let source = StreamSource::from(stream);
    if stream.is_live() || stream.itag == 0 {
        return source;
    }
    let client = client.clone();
    let (video_id, itag) = (stream.video_id.clone(), stream.itag);
    let content_length = stream.content_length;
    source.with_refresh(StreamRefresh::new(move |attempt| {
        let result = client.refresh_audio_stream(&video_id, itag, content_length, attempt + 1);
        crate::diagnostics::record(format_args!(
            "Audio URL renewed without stopping, attempt {}, success={}",
            attempt + 1,
            result.is_ok()
        ));
        result.ok().map(|stream| StreamSource::from(&stream))
    }))
}

fn file_name(track: &SavedTrack, extension: &str) -> String {
    let name = if track.artist.is_empty() {
        track.title.clone()
    } else {
        format!("{} - {}", track.artist, track.title)
    };
    let name: String = name
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(100)
        .collect();
    format!("{} [{}].{extension}", name.trim(), track.id)
}

fn run_download(
    client: &InnertubeClient,
    job: &DownloadJob,
    progress: impl FnMut(u32),
) -> Result<DownloadUpdate, String> {
    let mut resolved = Err(String::from("No audio stream"));
    for offset in 0..3 {
        if job.cancelled.load(Ordering::Acquire) {
            return Ok(DownloadUpdate::Cancelled);
        }
        resolved = client
            .resolve_audio_stream_with_options(&job.track.id, job.quality_mode, offset)
            .map_err(|error| error.to_string());
        if resolved.is_ok() {
            break;
        }
    }
    let stream = resolved?;
    if stream.is_live() {
        return Err("Live streams cannot be downloaded".into());
    }
    std::fs::create_dir_all(&job.directory).map_err(|error| error.to_string())?;
    let extension = if stream.mime_type.contains("webm") {
        "webm"
    } else {
        "m4a"
    };
    let path = job.directory.join(file_name(&job.track, extension));
    let result = yt_reflect_audio::download(
        &stream_source(client, &stream),
        &path,
        Arc::clone(&job.cancelled),
        progress,
    );
    if job.cancelled.load(Ordering::Acquire) {
        let _ = std::fs::remove_file(&path);
        return Ok(DownloadUpdate::Cancelled);
    }
    let mut track = job.track.clone();
    track.duration_secs = track
        .duration_secs
        .or_else(|| stream.duration_ms.map(|ms| ms / 1000));
    Ok(DownloadUpdate::Done {
        track: Box::new(track),
        path,
        loudness_db_x100: stream.loudness_db_x100,
        bytes: result?,
    })
}

pub fn remove_download(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Every song of a playlist, not only its first page.
fn whole_playlist(client: &InnertubeClient, id: &str) -> Result<PlaylistPage, String> {
    let mut page = client.playlist(id).map_err(|error| error.to_string())?;
    follow_pages(client, &mut page);
    Ok(page)
}

fn follow_pages(client: &InnertubeClient, page: &mut PlaylistPage) {
    for _ in 0..MAX_COLLECTION_PAGES {
        let Some(continuation) = page.continuation.take() else {
            break;
        };
        let Ok(more) = client.playlist_continuation(&continuation) else {
            break;
        };
        if more.songs.is_empty() {
            break;
        }
        page.songs.extend(more.songs);
        page.continuation = more.continuation.filter(|next| *next != continuation);
    }
}

fn collect(
    client: &InnertubeClient,
    collection: &Collection,
) -> Result<(String, Vec<Track>), String> {
    match collection {
        Collection::Album(id) => {
            let page = client.album(id).map_err(|error| error.to_string())?;
            Ok((page.album.title, page.songs))
        }
        Collection::Playlist(id) => {
            whole_playlist(client, id).map(|page| (page.playlist.title, page.songs))
        }
    }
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
                        crate::diagnostics::record(format_args!(
                            "Resolving audio request {request}, prefetch={prefetch}"
                        ));
                        let result = stream_client
                            .resolve_audio_stream_with_options(
                                &video_id,
                                quality_mode,
                                client_offset,
                            )
                            .map_err(|e| e.to_string());
                        crate::diagnostics::record(format_args!(
                            "Audio source request {request} complete, success={}",
                            result.is_ok()
                        ));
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

        let (download_tx, download_rx) = mpsc::channel::<DownloadJob>();
        let download_rx = Arc::new(Mutex::new(download_rx));
        for worker in 0..2 {
            let rx = Arc::clone(&download_rx);
            let client = client.clone();
            let emit = Arc::clone(&emit);
            thread::Builder::new()
                .name(format!("yt-reflect-download-{worker}"))
                .spawn(move || {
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
                        let video_id = job.track.id.clone();
                        let mut shown = 0;
                        let update = run_download(&client, &job, |permille| {
                            if permille >= shown + 20 {
                                shown = permille;
                                emit(BackendEvent::Download {
                                    video_id: job.track.id.clone(),
                                    update: DownloadUpdate::Progress(permille),
                                });
                            }
                        })
                        .unwrap_or_else(DownloadUpdate::Failed);
                        emit(BackendEvent::Download { video_id, update });
                    }
                })
                .map_err(|e| e.to_string())?;
        }

        Ok(Self {
            client,
            browse_tx,
            stream_tx,
            prefetch_tx,
            download_tx,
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

    pub fn download(&self, job: DownloadJob) {
        let _ = self.download_tx.send(job);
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
        BackendJob::Autoplay { queue, video_id } => Some(BackendEvent::Autoplay {
            queue,
            result: client
                .next_queue(Some(&video_id), None, None)
                .map_err(|e| e.to_string()),
        }),
        BackendJob::Collect {
            collection,
            purpose,
        } => Some(BackendEvent::Collected {
            purpose,
            result: collect(client, &collection),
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
                liked: client.library_liked_songs().ok().map(|mut page| {
                    follow_pages(client, &mut page);
                    page
                }),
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
        BackendJob::DislikeVideo { video_id, disliked } => {
            let message = match client.dislike_video(&video_id, disliked) {
                Ok(()) if disliked => String::from("Disliked on YouTube Music"),
                Ok(()) => String::from("Removed dislike on YouTube Music"),
                Err(err) => format!("Could not sync dislike: {err}"),
            };
            Some(BackendEvent::WriteStatus { message })
        }
        BackendJob::RemoveFromPlaylist {
            playlist_id,
            video_id,
            set_video_id,
        } => Some(BackendEvent::RemovedFromPlaylist {
            result: client
                .remove_from_playlist(&playlist_id, &video_id, &set_video_id)
                .map_err(|e| e.to_string()),
            playlist_id,
        }),
        BackendJob::SavePlaylist { playlist_id, saved } => {
            let message = match client.like_playlist(&playlist_id, saved) {
                Ok(()) if saved => String::from("Saved to your YouTube Music library"),
                Ok(()) => String::from("Removed from your YouTube Music library"),
                Err(err) => format!("Could not update your library: {err}"),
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
        BackendJob::Related { epoch, video_id } => {
            let result = client
                .next_queue(Some(&video_id), None, None)
                .and_then(|page| match page.related_browse_id {
                    Some(id) => client.related(&id),
                    None => Ok(RelatedPage::default()),
                })
                .map_err(|e| e.to_string());
            Some(BackendEvent::Related { epoch, result })
        }
        BackendJob::Comments { epoch, video_id } => Some(BackendEvent::Comments {
            epoch,
            result: client.comments(&video_id).map_err(|e| e.to_string()),
        }),
        BackendJob::CommentsMore {
            epoch,
            token,
            replace,
            parent,
        } => Some(BackendEvent::CommentsMore {
            epoch,
            replace,
            result: client
                .comments_continuation(&token, u8::from(parent.is_some()))
                .map_err(|e| e.to_string()),
            parent,
        }),
        BackendJob::SendComment {
            epoch,
            params,
            parent,
            text,
        } => {
            let result = if parent.is_some() {
                client.reply_to_comment(&params, &text)
            } else {
                client.post_comment(&params, &text)
            }
            .map_err(|e| e.to_string());
            Some(BackendEvent::CommentSent {
                epoch,
                parent,
                text,
                result,
            })
        }
        BackendJob::LikeComment { epoch, id, action } => {
            client
                .comment_action(&action)
                .err()
                .map(|error| BackendEvent::CommentLikeFailed {
                    epoch,
                    id,
                    error: error.to_string(),
                })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_names_are_valid_on_windows() {
        let track = SavedTrack {
            id: "dQw4w9WgXcQ".into(),
            title: "What? / A \"Song\": part <1>".into(),
            artist: "AC/DC".into(),
            ..Default::default()
        };
        let name = file_name(&track, "m4a");
        assert!(name.ends_with(" [dQw4w9WgXcQ].m4a"));
        assert!(!name.contains(['<', '>', ':', '"', '/', '\\', '|', '?', '*']));
        let long = SavedTrack {
            id: "id".into(),
            title: "o".repeat(400),
            ..Default::default()
        };
        assert!(file_name(&long, "webm").chars().count() < 120);
    }
}
