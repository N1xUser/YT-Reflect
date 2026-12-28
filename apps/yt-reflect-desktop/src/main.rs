#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod artwork;
mod auth_store;
mod backend;
mod clipboard;
mod diagnostics;
mod discord;
mod discord_stream;
mod google_auth;
mod library;
#[cfg(feature = "memory-profile")]
mod memory_profile;
mod model;
mod panels;
mod prefs;
mod transport;
mod tray;
mod video_embed;
mod wallpaper;

use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::OsString;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, SyncSender};
use std::time::{Duration, Instant};

use artwork::{ArtworkCache, ArtworkLoaded};
use backend::{Backend, BackendEvent, BackendJob};
use library::Sleep;
use model::{
    PlayQueue, QueueItem, TrackSource, album_to_ui, artist_to_ui, catalog_item_to_card,
    file_stem_name, lyrics_to_ui, playlist_summary_to_ref, playlist_to_ui, search_filter_to_domain,
    sections_to_shelves, track_position, track_to_ui,
};
use prefs::Preferences;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, Modifiers, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};
use yt_reflect_audio::{Audio, SPECTRUM_BANDS, Snapshot, TrackInfo};
use yt_reflect_domain::catalog::{
    AlbumPage, ArtistPage, AuthSession, CatalogItem, ExploreFeed, HomeFeed, MoodCategory,
    PlaylistPage, ResolvedAudioStream, SearchPage, Track,
};
use yt_reflect_domain::equalizer::{DolbyAtmosMode, EqualizerPreset};
use yt_reflect_domain::lyrics::Lyrics;
use yt_reflect_ui::ui::{
    CollectionVerb, DrawerTab, Hit, LibraryFilter, MenuPage, NavTab, NowPlayingMode, Route,
    SearchFilterTab, UiAccountState, UiAction, UiArtistDetail, UiBrowsePage, UiCard,
    UiCollectionDetail, UiContextMenu, UiDiscordState, UiDownload, UiEqState, UiItemKind,
    UiLyricLine, UiMoodCard, UiPlayback, UiPlaylistRef, UiSearchPage, UiShelf, UiTrack,
    UiViewState, compose_ui, fps_from_fraction, hit_at, hover_target_at, same_target,
    toggle_action_key, volume_fraction,
};
use yt_reflect_ui::{
    APP_NAME, AppBackgroundMode, ArtworkPixels, AudioQualityPref, BackgroundVideoQuality,
    Bootstrap, DrawResult, GlassConfig, GlassToggle, GraphicsInstance, PlayerLayout, PlayerToggle,
    Rect, Renderer, Scene, SettingsTab, Spring, UiAnimState,
};

const AUDIO_TYPES: &[&str] = &[
    "wav", "flac", "mp3", "m4a", "aac", "alac", "ogg", "oga", "mka", "webm", "aiff", "aif",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum WallpaperTask {
    Startup,
    Import,
    SwitchQuality,
}

enum Event {
    Audio(yt_reflect_audio::Event),
    System(souvlaki::MediaControlEvent),
    Tray(tray::TrayAction),
    DiscordStreamChanged(bool),
    Backend(Box<BackendEvent>),
    Artwork(ArtworkLoaded),
    VideoReady,
    Driver {
        epoch: u64,
        instance: GraphicsInstance,
    },
    Graphics {
        epoch: u64,
        renderer: Box<Result<Renderer, String>>,
    },
    Picked(Vec<PathBuf>),
    PickedWallpaper(Option<(PathBuf, BackgroundVideoQuality)>),
    WallpaperReady(u64, WallpaperTask, std::io::Result<wallpaper::Asset>),
    WallpaperFrame(u64, std::io::Result<ArtworkPixels>),
    LocalMedia {
        request: u64,
        lyrics: Lyrics,
        artwork: Option<ArtworkPixels>,
    },
}

struct LocalMediaJob {
    request: u64,
    path: PathBuf,
    artwork: Option<Box<[u8]>>,
}

struct Standby {
    request: u64,
    index: usize,
    /// The song it is for, because the queue can change while it waits.
    id: String,
    attempt: usize,
    info: Option<TrackInfo>,
}

/// How often to ask for another stream of a song before giving up on it.
const STREAM_ATTEMPTS: usize = 3;
const QUICK_PICKS: usize = 20;
const OFFLINE_RETRY: Duration = Duration::from_secs(3);
/// Prepare the next song this long before the end, even if the current one is still arriving.
const PREPARE_BEFORE_NS: u64 = 45_000_000_000;

struct LaunchOptions {
    smoke: bool,
    mood_bench: bool,
    ephemeral: bool,
    collapsed: bool,
    paths: Vec<PathBuf>,
    initial_route: Option<Route>,
    initial_settings_tab: Option<SettingsTab>,
    initial_search: Option<String>,
    initial_play: Option<String>,
    initial_panel: Option<DrawerTab>,
}

struct PreparedHomeFeed {
    chip: Option<usize>,
    feed: HomeFeed,
    shelves: Vec<UiShelf>,
}

struct MoodBench {
    active: bool,
    finished: bool,
    started_at: Option<Instant>,
    next_step_at: Option<Instant>,
    step_index: usize,
    steps: Vec<(Option<usize>, &'static str, u64)>,
    frame_total_us: Vec<u64>,
    feed_prep_us: Vec<u64>,
    compose_us: Vec<u64>,
    gpu_upload_us: Vec<u64>,
    draw_us: Vec<u64>,
    cur_feed_prep_us: u64,
    cur_gpu_upload_us: u64,
    cur_uploads: u32,
    max_uploads_per_frame: u32,
    total_uploads: u64,
}

impl MoodBench {
    fn new(active: bool) -> Self {
        Self {
            active,
            finished: false,
            started_at: None,
            next_step_at: None,
            step_index: 0,
            steps: Vec::new(),
            frame_total_us: Vec::new(),
            feed_prep_us: Vec::new(),
            compose_us: Vec::new(),
            gpu_upload_us: Vec::new(),
            draw_us: Vec::new(),
            cur_feed_prep_us: 0,
            cur_gpu_upload_us: 0,
            cur_uploads: 0,
            max_uploads_per_frame: 0,
            total_uploads: 0,
        }
    }

    fn record_feed_prep(&mut self, us: u64) {
        if self.started_at.is_some() {
            self.cur_feed_prep_us = self.cur_feed_prep_us.saturating_add(us);
        }
    }

    fn record_gpu_upload(&mut self, us: u64, count: u32) {
        if self.started_at.is_some() {
            self.cur_gpu_upload_us = self.cur_gpu_upload_us.saturating_add(us);
            self.cur_uploads = self.cur_uploads.saturating_add(count);
            self.total_uploads = self.total_uploads.saturating_add(u64::from(count));
        }
    }

    fn finish_frame(&mut self, compose_us: u64, draw_us: u64) {
        if self.started_at.is_none() {
            return;
        }
        let prep = std::mem::take(&mut self.cur_feed_prep_us);
        let upload = std::mem::take(&mut self.cur_gpu_upload_us);
        let uploads = std::mem::take(&mut self.cur_uploads);
        self.max_uploads_per_frame = self.max_uploads_per_frame.max(uploads);
        let total = prep
            .saturating_add(compose_us)
            .saturating_add(upload)
            .saturating_add(draw_us);
        self.feed_prep_us.push(prep);
        self.compose_us.push(compose_us);
        self.gpu_upload_us.push(upload);
        self.draw_us.push(draw_us);
        self.frame_total_us.push(total);
    }

    fn init_steps(&mut self, chips: &[String]) {
        let find = |needle: &str, fallback: usize| -> Option<usize> {
            chips
                .iter()
                .position(|c| c.to_ascii_lowercase().contains(needle))
                .or_else(|| (fallback < chips.len()).then_some(fallback))
        };
        let relax = find("relax", 0);
        let energize = find("energize", 1);
        let sad = find("sad", 2);
        self.steps = vec![
            (relax, "Relax", 1200),
            (energize, "Energize", 1200),
            (sad, "Sad", 1200),
            (None, "All", 1200),
            (relax, "Relax(rapid)", 150),
            (energize, "Energize(rapid)", 150),
            (sad, "Sad(settle)", 1200),
            (None, "All", 1200),
            (relax, "Relax", 1200),
            (None, "All", 1200),
        ];
        let now = Instant::now();
        self.started_at = Some(now);
        self.next_step_at = Some(now + Duration::from_millis(200));
        eprintln!(
            "MOOD_BENCH_START chips={:?} relax={:?} energize={:?} sad={:?}",
            chips, relax, energize, sad
        );
    }

    fn print_report(&self, signed_in: bool) {
        fn pct(samples: &[u64], p: f64) -> f64 {
            if samples.is_empty() {
                return 0.0;
            }
            let mut v = samples.to_vec();
            v.sort_unstable();
            let idx = (((v.len() - 1) as f64) * p).round() as usize;
            v[idx.min(v.len() - 1)] as f64 / 1000.0
        }
        fn max_ms(samples: &[u64]) -> f64 {
            samples.iter().copied().max().unwrap_or(0) as f64 / 1000.0
        }
        let peak_mb = peak_working_set_bytes() as f64 / (1024.0 * 1024.0);
        eprintln!(
            "MOOD_BENCH signed_in={} frames={} total_p50_ms={:.2} total_p95_ms={:.2} total_p99_ms={:.2} total_max_ms={:.2}",
            signed_in,
            self.frame_total_us.len(),
            pct(&self.frame_total_us, 0.50),
            pct(&self.frame_total_us, 0.95),
            pct(&self.frame_total_us, 0.99),
            max_ms(&self.frame_total_us),
        );
        eprintln!(
            "MOOD_BENCH_STAGES feed_prep_p99_ms={:.2} feed_prep_max_ms={:.2} compose_p99_ms={:.2} compose_max_ms={:.2} gpu_upload_p99_ms={:.2} gpu_upload_max_ms={:.2} draw_p99_ms={:.2} draw_max_ms={:.2}",
            pct(&self.feed_prep_us, 0.99),
            max_ms(&self.feed_prep_us),
            pct(&self.compose_us, 0.99),
            max_ms(&self.compose_us),
            pct(&self.gpu_upload_us, 0.99),
            max_ms(&self.gpu_upload_us),
            pct(&self.draw_us, 0.99),
            max_ms(&self.draw_us),
        );
        eprintln!(
            "MOOD_BENCH_MEM peak_ram_mib={:.2} total_gpu_uploads={} max_uploads_per_frame={}",
            peak_mb, self.total_uploads, self.max_uploads_per_frame,
        );
    }
}

#[cfg(target_os = "windows")]
fn peak_working_set_bytes() -> usize {
    use std::ffi::c_void;
    #[repr(C)]
    struct ProcessMemoryCounters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn K32GetProcessMemoryInfo(
            process: *mut c_void,
            counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
    }
    let mut pmc = ProcessMemoryCounters {
        cb: size_of::<ProcessMemoryCounters>() as u32,
        page_fault_count: 0,
        peak_working_set_size: 0,
        working_set_size: 0,
        quota_peak_paged_pool_usage: 0,
        quota_paged_pool_usage: 0,
        quota_peak_non_paged_pool_usage: 0,
        quota_non_paged_pool_usage: 0,
        pagefile_usage: 0,
        peak_pagefile_usage: 0,
    };
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, pmc.cb) };
    if ok != 0 {
        pmc.peak_working_set_size
    } else {
        0
    }
}

#[cfg(not(target_os = "windows"))]
fn peak_working_set_bytes() -> usize {
    0
}

#[derive(Clone, PartialEq, Eq)]
struct Location {
    route: Route,
    collection: Option<String>,
}

/// Work in progress stays longer, until its result replaces it.
fn status_time(status: &str) -> Duration {
    if status.ends_with("...") || status.starts_with("Loading ") {
        return Duration::from_secs(20);
    }
    let reading = 1600 + status.chars().count() as u64 * 45;
    Duration::from_millis(reading.clamp(2400, 7000))
}

fn advance_opacity(value: &mut f32, target: f32, step: f32) -> bool {
    let last = *value;
    *value += (target - *value).clamp(-step, step);
    *value != last
}

struct App {
    diagnostics: diagnostics::Diagnostics,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    bootstrap: Option<Bootstrap>,
    graphics_epoch: u64,
    graphics_pending: bool,
    graphics_failed: bool,
    graphics_jobs: Vec<std::thread::JoinHandle<()>>,
    proxy: EventLoopProxy<Event>,
    audio: Audio,
    backend: Backend,
    artwork: ArtworkCache,
    transport: Option<transport::SystemTransport>,
    tray: Option<tray::SystemTray>,
    local_media: SyncSender<LocalMediaJob>,
    prefs: Preferences,
    prefs_path: Option<PathBuf>,
    scene: Scene,
    hits: Vec<Hit>,
    started: Instant,
    first_frame: bool,
    current: u64,
    serial: u64,
    nav_epoch: u64,
    search_epoch: u64,
    standby: Option<Standby>,
    standby_failed: bool,
    metadata: Option<TrackInfo>,
    resolved_stream: Option<ResolvedAudioStream>,
    play_queue: PlayQueue,
    /// What the listener asked for, also while there is nothing to play yet.
    want_playing: bool,
    saver: prefs::Saver,
    pending_seek: Option<u64>,
    /// There was no connection. Ask for the stream again at this moment.
    retry_at: Option<Instant>,
    /// The current song plays from a downloaded file.
    from_download: bool,
    /// Songs in a row that could not be played.
    failures: u32,
    /// The song whose radio was asked for, even with autoplay off.
    radio_request: u64,
    autoplay_seed: Option<(u64, String)>,
    sleep: Sleep,
    download_states: HashMap<String, UiDownload>,
    download_cancels: HashMap<String, Arc<AtomicBool>>,
    levels: [f32; SPECTRUM_BANDS],
    layout_menu_open: bool,
    dirty: Cell<bool>,
    next_frame: Instant,
    lyrics: Lyrics,
    lyrics_ui: Vec<UiLyricLine>,
    route: Route,
    back_stack: Vec<Location>,
    forward_stack: Vec<Location>,
    collection_id: Option<String>,
    collection_opacity: f32,
    collection_loading: bool,
    dock_opacity: f32,
    dock_started: bool,
    active_tab: NavTab,
    drawer: DrawerTab,
    drawer_visible: DrawerTab,
    settings_tab: SettingsTab,
    now_playing_mode: NowPlayingMode,
    quality_menu_open: bool,
    video_embed: Option<video_embed::VideoEmbed>,
    library_filter: LibraryFilter,
    custom_background: Option<ArtworkPixels>,
    wallpaper_id: u64,
    wallpaper_player: Option<wallpaper::Player>,
    anim: UiAnimState,
    scroll_spring: Spring,
    drawer_scroll_spring: Spring,
    max_scroll_y: f32,
    max_drawer_scroll_y: f32,
    loading_more: bool,
    stream_retry_offset: usize,
    last_lyric_idx: Option<usize>,
    last_frame: Instant,
    discord_rpc: discord::DiscordRpc,
    discord_stream: discord_stream::DiscordStreamWatcher,
    output_devices: Vec<String>,
    last_discord_key: Option<(String, bool, u64)>,
    last_discord_update: Instant,
    toggle_springs: HashMap<u64, Spring>,
    toggle_positions: HashMap<u64, f32>,
    drag_slider: Option<(Rect, UiAction)>,
    home_feed: Option<HomeFeed>,
    home_chips: Vec<String>,
    active_home_chip: Option<usize>,
    displayed_home_chip: Option<usize>,
    home_epoch: u64,
    home_loading: bool,
    home_pending: Option<PreparedHomeFeed>,
    home_opacity: f32,
    home_shelves: Vec<UiShelf>,
    speed_dial: Vec<UiTrack>,
    playlists: Vec<UiPlaylistRef>,
    library_artists: Vec<UiCard>,
    library_albums: Vec<UiCard>,
    radio_feed: Option<HomeFeed>,
    radio_cards: Vec<UiCard>,
    explore_feed: Option<ExploreFeed>,
    explore_shelves: Vec<UiShelf>,
    explore_moods: Vec<UiMoodCard>,
    explore_mood_items: Vec<MoodCategory>,
    browse_feed: Option<HomeFeed>,
    browse_ui: Option<UiBrowsePage>,
    liked_items: Vec<QueueItem>,
    liked_tracks: Vec<UiTrack>,
    latest_recently_played_items: Vec<QueueItem>,
    recently_played_items: Vec<QueueItem>,
    recently_played_tracks: Vec<UiTrack>,
    auth_session: Option<AuthSession>,
    login_window: Option<google_auth::GoogleLoginWindow>,
    pending_google_signin: bool,
    account_syncing: bool,
    account_status: Option<String>,
    new_playlist_open: bool,
    new_playlist_name: String,
    playlist_picker_track_id: Option<String>,
    ephemeral: bool,
    search_query: String,
    search_focused: bool,
    search_filter: SearchFilterTab,
    search_page: Option<SearchPage>,
    search_pages: Vec<UiSearchPage>,
    search_loading: bool,
    artist_page: Option<ArtistPage>,
    artist_ui: Option<UiArtistDetail>,
    album_page: Option<AlbumPage>,
    playlist_page: Option<PlaylistPage>,
    collection_ui: Option<UiCollectionDetail>,
    context_menu: Option<UiContextMenu>,
    track_index: HashMap<String, Track>,
    scroll_y: f32,
    drawer_scroll_y: f32,
    cursor: [f32; 2],
    drawer_rect: Option<Rect>,
    side_rect: Option<Rect>,
    max_side_scroll_y: f32,
    sidebar_spring: Spring,
    settings_nav_spring: Spring,
    settings_query: String,
    settings_search_focused: bool,
    settings_over: Route,
    settings_over_scroll_y: f32,
    comments: panels::CommentsPanel,
    related: panels::RelatedPanel,
    sleep_minutes: u16,
    lyrics_source: String,
    /// Searches for the lyrics of this song that have not answered yet.
    lyrics_searches: u32,
    shelf_pages: HashMap<usize, usize>,
    modifiers: Modifiers,
    hover: Option<UiAction>,
    pressed: Option<UiAction>,
    status: Option<String>,
    status_shown: Option<(String, Instant)>,
    loading: bool,
    loaded: bool,
    ended_handled: bool,
    hidden: bool,
    picker_open: bool,
    smoke: bool,
    smoke_result: Option<Result<(), String>>,
    mood_bench: MoodBench,
}

impl App {
    fn new(
        proxy: EventLoopProxy<Event>,
        prefs_path: Option<PathBuf>,
        smoke: bool,
    ) -> Result<Self, String> {
        let (local_media, rx) = mpsc::sync_channel::<LocalMediaJob>(4);
        let media_proxy = proxy.clone();
        std::thread::Builder::new()
            .name("yt-reflect-media".into())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    let job = rx.try_iter().last().unwrap_or(job);
                    let lyrics = Lyrics::read(&job.path.with_extension("lrc")).unwrap_or_default();
                    let artwork = job
                        .artwork
                        .as_deref()
                        .and_then(|bytes| ArtworkPixels::decode_with_max(bytes, 1024))
                        .or_else(|| sidecar(&job.path));
                    if media_proxy
                        .send_event(Event::LocalMedia {
                            request: job.request,
                            lyrics,
                            artwork,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .map_err(|error| error.to_string())?;

        let audio_proxy = proxy.clone();
        let audio = Audio::new(move |event| {
            let _ = audio_proxy.send_event(Event::Audio(event));
        })
        .map_err(|error| error.to_string())?;

        let backend_proxy = proxy.clone();
        let backend = Backend::new(move |event| {
            let _ = backend_proxy.send_event(Event::Backend(Box::new(event)));
        })?;

        let art_proxy = proxy.clone();
        let artwork = ArtworkCache::new(backend.client(), move |loaded| {
            let _ = art_proxy.send_event(Event::Artwork(loaded));
        })?;

        let prefs = prefs_path
            .as_deref()
            .and_then(|path| Preferences::load(path).ok())
            .unwrap_or_default();
        audio.volume(prefs.volume);
        let initial_eq = if prefs.eq_enabled && !prefs.dolby_atmos {
            prefs.eq_gains
        } else {
            [0.0; 10]
        };
        let _ = audio.equalizer(initial_eq);
        let _ = audio.set_normalization(prefs.audio_normalization);
        let _ = audio.set_dolby_atmos(prefs.dolby_atmos, prefs.dolby_atmos_mode);
        if prefs.audio_output_device.is_some() {
            let _ = audio.set_output_device(prefs.audio_output_device.clone());
        }
        let discord_rpc =
            discord::DiscordRpc::spawn(prefs.discord_rpc_enabled, prefs.discord_client_id.clone());
        let stream_proxy = proxy.clone();
        let discord_stream = discord_stream::DiscordStreamWatcher::spawn(
            prefs.discord_mute_on_stream,
            move |active| {
                let _ = stream_proxy.send_event(Event::DiscordStreamChanged(active));
            },
        );
        let output_devices = yt_reflect_audio::list_output_devices();

        let mut play_queue = PlayQueue::new(prefs.queue.repeat, prefs.shuffle);
        if !prefs.session.is_empty() {
            let items = prefs.session.iter().map(QueueItem::from_saved).collect();
            play_queue.restore(items, prefs.session_index);
        } else if !prefs.queue.paths().is_empty() {
            play_queue.add_local(prefs.queue.paths().to_vec());
            if let Some(idx) = prefs.queue.index() {
                play_queue.select(idx);
            }
        }
        let resumes = play_queue.current_item().is_some();
        let download_states = prefs
            .downloads
            .iter()
            .map(|download| (download.track.id.clone(), UiDownload::Done))
            .collect();

        let mut anim = UiAnimState::default();
        anim.set_sidebar_collapsed(prefs.sidebar_collapsed);
        anim.trigger_startup_splash();
        let custom_bg_path = prefs.custom_bg_path.clone();
        let custom_bg_original = prefs.custom_bg_original.clone();
        let custom_bg_fps = prefs.custom_bg_fps;
        let custom_bg_quality = prefs.background_config.video_quality;
        let ephemeral = prefs_path.is_none();

        let mut app = Self {
            window: None,
            renderer: None,
            bootstrap: None,
            graphics_epoch: 0,
            graphics_pending: false,
            graphics_failed: false,
            graphics_jobs: Vec::new(),
            proxy,
            audio,
            backend,
            artwork,
            transport: None,
            tray: None,
            local_media,
            prefs,
            diagnostics: diagnostics::Diagnostics::new(!ephemeral),
            prefs_path,
            scene: Scene::default(),
            hits: Vec::new(),
            started: Instant::now(),
            first_frame: false,
            current: 0,
            serial: 0,
            nav_epoch: 0,
            search_epoch: 0,
            standby: None,
            standby_failed: false,
            metadata: None,
            resolved_stream: None,
            play_queue,
            want_playing: false,
            retry_at: None,
            saver: prefs::Saver::default(),
            pending_seek: None,
            from_download: false,
            failures: 0,
            radio_request: 0,
            autoplay_seed: None,
            sleep: Sleep::Off,
            download_states,
            download_cancels: HashMap::new(),
            levels: [0.0; SPECTRUM_BANDS],
            layout_menu_open: false,
            dirty: Cell::new(true),
            next_frame: Instant::now(),
            lyrics: Lyrics::default(),
            lyrics_ui: Vec::new(),
            route: Route::Tab(NavTab::Home),
            back_stack: Vec::new(),
            forward_stack: Vec::new(),
            collection_id: None,
            collection_opacity: 1.0,
            collection_loading: false,
            dock_opacity: 0.0,
            dock_started: resumes,
            active_tab: NavTab::Home,
            drawer: DrawerTab::None,
            drawer_visible: DrawerTab::None,
            settings_tab: SettingsTab::LiquidGlass,
            now_playing_mode: NowPlayingMode::Song,
            quality_menu_open: false,
            video_embed: None,
            library_filter: LibraryFilter::All,
            custom_background: None,
            wallpaper_id: 0,
            wallpaper_player: None,
            anim,
            scroll_spring: Spring::new(0.0, 210.0, 28.0),
            drawer_scroll_spring: Spring::new(0.0, 170.0, 25.0),
            max_scroll_y: 0.0,
            max_drawer_scroll_y: 0.0,
            loading_more: false,
            stream_retry_offset: 0,
            last_lyric_idx: None,
            last_frame: Instant::now(),
            discord_rpc,
            discord_stream,
            output_devices,
            last_discord_key: None,
            last_discord_update: Instant::now() - Duration::from_secs(10),
            toggle_springs: HashMap::new(),
            toggle_positions: HashMap::new(),
            drag_slider: None,
            home_feed: None,
            home_chips: Vec::new(),
            active_home_chip: None,
            displayed_home_chip: None,
            home_epoch: 0,
            home_loading: false,
            home_pending: None,
            home_opacity: 1.0,
            home_shelves: Vec::new(),
            speed_dial: Vec::new(),
            playlists: Vec::new(),
            library_artists: Vec::new(),
            library_albums: Vec::new(),
            radio_feed: None,
            radio_cards: Vec::new(),
            explore_feed: None,
            explore_shelves: Vec::new(),
            explore_moods: Vec::new(),
            explore_mood_items: Vec::new(),
            browse_feed: None,
            browse_ui: None,
            liked_items: Vec::new(),
            liked_tracks: Vec::new(),
            latest_recently_played_items: Vec::new(),
            recently_played_items: Vec::new(),
            recently_played_tracks: Vec::new(),
            auth_session: None,
            login_window: None,
            pending_google_signin: false,
            account_syncing: false,
            account_status: None,
            new_playlist_open: false,
            new_playlist_name: String::new(),
            playlist_picker_track_id: None,
            ephemeral,
            search_query: String::new(),
            search_focused: false,
            search_filter: SearchFilterTab::All,
            search_page: None,
            search_pages: Vec::new(),
            search_loading: false,
            artist_page: None,
            artist_ui: None,
            album_page: None,
            playlist_page: None,
            collection_ui: None,
            context_menu: None,
            track_index: HashMap::new(),
            scroll_y: 0.0,
            drawer_scroll_y: 0.0,
            cursor: [0.0; 2],
            drawer_rect: None,
            side_rect: None,
            max_side_scroll_y: 0.0,
            sidebar_spring: Spring::new(0.0, 210.0, 28.0),
            settings_nav_spring: Spring::new(0.0, 210.0, 28.0),
            settings_query: String::new(),
            settings_search_focused: false,
            settings_over: Route::Tab(NavTab::Home),
            settings_over_scroll_y: 0.0,
            comments: panels::CommentsPanel::default(),
            related: panels::RelatedPanel::default(),
            sleep_minutes: 0,
            lyrics_source: String::new(),
            lyrics_searches: 0,
            shelf_pages: HashMap::new(),
            modifiers: Modifiers::default(),
            hover: None,
            pressed: None,
            status: None,
            status_shown: None,
            loading: false,
            loaded: false,
            ended_handled: false,
            hidden: false,
            picker_open: false,
            smoke,
            smoke_result: None,
            mood_bench: MoodBench::new(false),
        };
        app.rebuild_radio_cards();
        app.rebuild_speed_dial();
        app.rebuild_local_library_lists();
        if let Some(bg_path) = custom_bg_path {
            app.load_startup_wallpaper(
                bg_path,
                custom_bg_original,
                custom_bg_fps,
                custom_bg_quality,
            );
        }
        if !app.ephemeral
            && let Some(session) = auth_store::load()
        {
            app.apply_auth_session(session, false);
        }
        Ok(app)
    }

    fn apply_auth_session(&mut self, session: AuthSession, save_disk: bool) {
        if save_disk && !self.ephemeral {
            let _ = auth_store::save(&session);
        }
        if let Some(url) = session.account_avatar_url.as_deref() {
            self.artwork.request_thumb(Some(url));
        }
        self.backend.set_auth(Some(session.clone()));
        self.auth_session = Some(session);
        self.account_syncing = true;
        self.account_status = Some(String::from(
            "Connected to YouTube Music. Syncing library...",
        ));
        self.backend.send(BackendJob::AccountInfo);
        self.backend.send(BackendJob::SyncLibrary);
        self.request_home(None);
        self.backend.send(BackendJob::Radio);
    }

    fn sign_out(&mut self) {
        self.login_window = None;
        self.pending_google_signin = false;
        self.auth_session = None;
        self.account_syncing = false;
        self.account_status = Some(String::from("Signed out"));
        self.backend.set_auth(None);
        if !self.ephemeral {
            auth_store::clear();
        }
        self.rebuild_local_library_lists();
        self.request_home(None);
        self.backend.send(BackendJob::Radio);
    }

    fn cancel_pressed_track(&mut self) {
        if matches!(self.pressed, Some(UiAction::PlayTrack { .. })) {
            self.pressed = None;
        }
    }

    fn local_library_items(&self) -> Vec<QueueItem> {
        self.prefs
            .recently_played
            .iter()
            .map(QueueItem::from_saved)
            .chain(
                self.prefs
                    .queue
                    .paths()
                    .iter()
                    .cloned()
                    .map(QueueItem::from_local),
            )
            .collect()
    }

    fn refresh_recently_played_view(&mut self) {
        self.recently_played_items = self.latest_recently_played_items.clone();
        self.recently_played_tracks = self
            .recently_played_items
            .iter()
            .map(|item| item.to_ui_track(&mut self.artwork))
            .collect();
        self.cancel_pressed_track();
    }

    fn record_recent_track(&mut self, item: &QueueItem) {
        let Some(saved) = item.to_saved() else {
            return;
        };
        if item.artist.is_empty() && item.title == "Loading track..." {
            // Its details arrive in a moment, and it is recorded then.
            return;
        }
        self.prefs.record_recent(saved);
        self.latest_recently_played_items
            .retain(|existing| existing.id != item.id);
        self.latest_recently_played_items.insert(0, item.clone());
        self.latest_recently_played_items.truncate(64);
        if self.recently_played_items.is_empty() {
            self.refresh_recently_played_view();
        }
    }

    fn sync_liked_item(&mut self, id: &str, liked: bool) {
        if liked {
            if !self.liked_items.iter().any(|existing| existing.id == id)
                && let Some(item) = self.queue_item_for_id(id)
            {
                let ui = item.to_ui_track(&mut self.artwork);
                self.liked_items.insert(0, item);
                self.liked_tracks.insert(0, ui);
                self.cancel_pressed_track();
            }
        } else {
            let before = self.liked_items.len();
            self.liked_items.retain(|existing| existing.id != id);
            self.liked_tracks.retain(|existing| existing.id != id);
            if self.liked_items.len() != before {
                self.cancel_pressed_track();
            }
        }
    }

    fn rebuild_local_library_lists(&mut self) {
        if self.auth_session.is_none() {
            self.latest_recently_played_items = self
                .prefs
                .recently_played
                .iter()
                .map(QueueItem::from_saved)
                .collect();
            if self.recently_played_items.is_empty()
                || self.route != Route::LibrarySection(LibraryFilter::RecentlyPlayed)
            {
                self.refresh_recently_played_view();
            }
            self.liked_items = self
                .prefs
                .liked_ids
                .iter()
                .filter_map(|id| self.queue_item_for_id(id))
                .collect();
            self.liked_tracks = self
                .liked_items
                .iter()
                .map(|item| item.to_ui_track(&mut self.artwork))
                .collect();
            self.cancel_pressed_track();
        }
    }

    fn bootstrap_online_feeds(&mut self) {
        if self.smoke {
            return;
        }
        if self.auth_session.is_none() {
            self.request_home(None);
            self.backend.send(BackendJob::Radio);
        }
        self.backend.send(BackendJob::Explore);
    }

    /// The frame itself is asked for in `about_to_wait`, which keeps to the frame rate limit.
    fn redraw(&self) {
        self.dirty.set(true);
    }

    fn refresh_rate(&self) -> f64 {
        self.window
            .as_ref()
            .and_then(|window| window.current_monitor())
            .and_then(|monitor| monitor.refresh_rate_millihertz())
            .map_or(60.0, |rate| f64::from(rate.max(24_000)) / 1000.0)
    }

    fn checkpoint(&mut self) {
        if self.loaded {
            let snapshot = self.audio.snapshot();
            if let Some(next) = &self.standby
                && next.request == snapshot.request
            {
                self.play_queue.select(next.index);
            }
            self.prefs.position_ns = snapshot.position_ns;
        }
        self.prefs.queue.repeat = self.play_queue.repeat;
        self.prefs.shuffle = self.play_queue.shuffled();
        let session = self
            .play_queue
            .items
            .iter()
            .map(QueueItem::to_session)
            .collect();
        self.prefs
            .record_session(session, self.play_queue.current.unwrap_or(0));
        if let Some(path) = &self.prefs_path
            && let Err(error) = self.saver.save(&self.prefs, path)
        {
            eprintln!("Could not save {APP_NAME} settings: {error}");
        }
    }

    fn sync_discord_and_tray(&mut self, snap: &Snapshot) {
        let current = self.play_queue.current_item();
        let (track_id, title, artist, album, thumbnail_url, duration_secs) =
            if let Some(item) = current {
                let dur = snap
                    .duration_ns
                    .map(|ns| ns / 1_000_000_000)
                    .or(item.duration_secs);
                (
                    item.id.clone(),
                    item.title.clone(),
                    item.artist.clone(),
                    item.album.clone(),
                    item.thumbnail_url.clone(),
                    dur,
                )
            } else {
                (
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    None,
                    None,
                )
            };

        if let Some(tray) = &self.tray {
            tray.update_status(tray::TrayTrackStatus {
                playing: snap.playing,
                title: title.clone(),
                artist: artist.clone(),
            });
        }

        if !self.prefs.discord_rpc_enabled {
            return;
        }

        let pos_secs = snap.position_ns / 1_000_000_000;
        let should_push = match &self.last_discord_key {
            Some((prev_id, prev_playing, prev_pos)) => {
                if *prev_id != track_id || *prev_playing != snap.playing {
                    true
                } else if snap.playing {
                    let elapsed = self.last_discord_update.elapsed().as_secs();
                    let expected = prev_pos.saturating_add(elapsed);
                    pos_secs.abs_diff(expected) >= 4
                } else {
                    false
                }
            }
            None => true,
        };

        if should_push {
            self.last_discord_key = Some((track_id.clone(), snap.playing, pos_secs));
            self.last_discord_update = Instant::now();
            let payload = if title.is_empty() {
                None
            } else {
                Some(discord::DiscordPresenceTrack {
                    id: track_id,
                    title,
                    artist,
                    album,
                    thumbnail_url,
                    playing: snap.playing,
                    position_secs: pos_secs,
                    duration_secs,
                })
            };
            self.discord_rpc.update(payload);
        }
    }

    fn sync_toggle_springs(&mut self, dt: f32) -> bool {
        let g = self.prefs.glass_config;
        let p = self.prefs.player_config;
        let pairs: [(UiAction, bool); 27] = [
            (UiAction::ToggleSidebar, self.prefs.sidebar_collapsed),
            (UiAction::ToggleShuffle, self.play_queue.shuffled()),
            (UiAction::ToggleAutoplay, self.prefs.autoplay),
            (
                UiAction::ToggleRecommendedAlbums,
                self.prefs.hide_recommended_albums,
            ),
            (
                UiAction::ToggleGlassBool(GlassToggle::ChromaticEnabled),
                g.chromatic_enabled,
            ),
            (
                UiAction::ToggleGlassBool(GlassToggle::DepthEffect),
                g.depth_effect,
            ),
            (
                UiAction::ToggleGlassBool(GlassToggle::AdaptiveContrast),
                g.adaptive_contrast,
            ),
            (
                UiAction::ToggleGlassBool(GlassToggle::GlassMiniPlayer),
                g.glass_mini_player,
            ),
            (
                UiAction::ToggleGlassBool(GlassToggle::GlassNavBar),
                g.glass_nav_bar,
            ),
            (
                UiAction::ToggleGlassBool(GlassToggle::GlassSidePanel),
                g.glass_side_panel,
            ),
            (
                UiAction::ToggleGlassBool(GlassToggle::SidePanelOverride),
                g.side_panel.enabled,
            ),
            (
                UiAction::ToggleGlassBool(GlassToggle::EdgeBlurTop),
                g.edge_blur_top,
            ),
            (
                UiAction::ToggleGlassBool(GlassToggle::EdgeBlurBottom),
                g.edge_blur_bottom,
            ),
            (
                UiAction::TogglePlayerOption(PlayerToggle::Video),
                p.video_enabled,
            ),
            (
                UiAction::TogglePlayerOption(PlayerToggle::FullBleed),
                p.full_bleed,
            ),
            (
                UiAction::TogglePlayerOption(PlayerToggle::GlassBackground),
                p.glass_background,
            ),
            (
                UiAction::TogglePlayerOption(PlayerToggle::ArtworkShadow),
                p.artwork_shadow,
            ),
            (
                UiAction::TogglePlayerOption(PlayerToggle::ShowNextTrack),
                p.show_next_track,
            ),
            (
                UiAction::TogglePlayerOption(PlayerToggle::ShowVolumeBar),
                p.show_volume_bar,
            ),
            (
                UiAction::TogglePlayerOption(PlayerToggle::WavySeekBar),
                p.wavy_seek_bar,
            ),
            (UiAction::ToggleLyricsGlow, self.prefs.lyrics_config.glow),
            (
                UiAction::ToggleEqEnabled,
                self.prefs.eq_enabled && !self.prefs.dolby_atmos,
            ),
            (
                UiAction::ToggleAudioNormalization,
                self.prefs.audio_normalization,
            ),
            (UiAction::ToggleDolbyAtmos, self.prefs.dolby_atmos),
            (UiAction::ToggleDiscordRpc, self.prefs.discord_rpc_enabled),
            (
                UiAction::ToggleDiscordMuteOnStream,
                self.prefs.discord_mute_on_stream,
            ),
            (
                UiAction::ToggleKeyboardShortcuts,
                self.prefs.keyboard_shortcuts_enabled,
            ),
        ];

        let mut animating = false;
        for (action, enabled) in pairs {
            if let Some(key) = toggle_action_key(&action) {
                let target = if enabled { 1.0 } else { 0.0 };
                let spring = self
                    .toggle_springs
                    .entry(key)
                    .or_insert_with(|| Spring::new(target, 380.0, 26.0));
                spring.set_target(target);
                if spring.step(dt) {
                    animating = true;
                }
                self.toggle_positions
                    .insert(key, spring.value.clamp(0.0, 1.0));
            }
        }
        animating
    }

    fn index_track(&mut self, track: &Track) {
        if !track.video_id.is_empty() {
            self.track_index
                .insert(track.video_id.clone(), track.clone());
        }
    }

    fn index_catalog_items(&mut self, items: &[CatalogItem]) {
        for item in items {
            if let CatalogItem::Song(track) = item {
                self.index_track(track);
            }
        }
    }

    fn rebuild_speed_dial(&mut self) {
        let mut tracks = Vec::new();
        for saved in &self.prefs.recently_played {
            if self.prefs.is_disliked(&saved.id) || self.prefs.is_hidden(&saved.id) {
                continue;
            }
            tracks.push(QueueItem::from_saved(saved).to_ui_track(&mut self.artwork));
            if tracks.len() >= QUICK_PICKS {
                break;
            }
        }
        if tracks.len() < QUICK_PICKS
            && let Some(home) = &self.home_feed
        {
            for section in &home.sections {
                for item in &section.items {
                    if let CatalogItem::Song(track) = item {
                        if tracks.iter().any(|t| t.id == track.video_id) {
                            continue;
                        }
                        tracks.push(track_to_ui(track, &mut self.artwork));
                        if tracks.len() >= QUICK_PICKS {
                            break;
                        }
                    }
                }
                if tracks.len() >= QUICK_PICKS {
                    break;
                }
            }
        }
        self.speed_dial = tracks;
    }

    fn load_queue_index(&mut self, index: usize, position_ns: u64, play: bool) {
        let Some(item) = self.play_queue.items.get(index).cloned() else {
            return;
        };
        let request = self.serial.wrapping_add(1);
        self.serial = request;
        self.current = request;
        self.play_queue.select(index);
        self.want_playing = play;
        self.pending_seek = None;
        self.retry_at = None;
        self.from_download = false;
        self.audio.stop();
        self.standby = None;
        self.standby_failed = false;
        self.loading = true;
        self.loaded = false;
        self.ended_handled = false;
        self.stream_retry_offset = 0;
        self.prefs.position_ns = position_ns;
        self.metadata = None;
        self.resolved_stream = None;
        self.lyrics = Lyrics::default();
        self.lyrics_ui.clear();
        self.lyrics_source.clear();
        self.lyrics_searches = 0;

        if item.to_saved().is_some() {
            self.record_recent_track(&item);
            if self.route != Route::Tab(NavTab::Radio) || self.radio_cards.is_empty() {
                self.rebuild_radio_cards();
            }
        }

        match &item.source {
            TrackSource::Local(path) => {
                if !self.audio.load(request, path.clone(), position_ns, play) {
                    self.loading = false;
                    self.status = Some("Audio worker is busy. Try again.".into());
                    return;
                }
                self.status = Some("Opening local audio".into());
                self.artwork.set_local_hero(None, self.renderer.as_mut());
            }
            TrackSource::YouTube {
                video_id,
                playlist_id,
            } => {
                self.status = Some(format!("Streaming {}", item.title));
                self.artwork.clear_hero(self.renderer.as_mut());
                self.artwork.request_hero(item.thumbnail_url.as_deref());
                self.artwork.request_thumb(item.thumbnail_url.as_deref());
                self.anim.trigger_art_bounce();
                self.redraw();
                self.ensure_transport();
                if let Some(transport) = &mut self.transport {
                    transport.metadata_fields(
                        &item.title,
                        (!item.artist.is_empty()).then_some(item.artist.as_str()),
                        (!item.album.is_empty()).then_some(item.album.as_str()),
                        item.duration_secs.map(|s| s.saturating_mul(1_000_000_000)),
                    );
                    transport.volume(self.prefs.volume);
                }
                let download = self.prefs.download(video_id).cloned();
                self.from_download = download.is_some_and(|download| {
                    self.audio.load_file(
                        request,
                        download.path,
                        download.loudness_db_x100,
                        position_ns,
                        play,
                    )
                });
                if !self.from_download {
                    self.backend.resolve_stream(
                        request,
                        false,
                        video_id.clone(),
                        audio_quality_mode(self.prefs.audio_quality),
                        self.stream_retry_offset,
                    );
                }
                self.lyrics_searches += 1;
                self.backend.send(BackendJob::Lyrics {
                    request,
                    video_id: video_id.clone(),
                    title: item.title.clone(),
                    artist: item.artist.clone(),
                    duration_secs: item.duration_secs,
                    lyrics_browse_id: None,
                });
                if self.play_queue.items.len() <= 1 {
                    self.backend.send(BackendJob::NextQueue {
                        request,
                        video_id: Some(video_id.clone()),
                        playlist_id: playlist_id.clone(),
                    });
                }
                if self.backend.is_authenticated() {
                    self.backend.send(BackendJob::RegisterPlayback {
                        video_id: video_id.clone(),
                        playlist_id: playlist_id.clone(),
                    });
                }
            }
        }
        self.redraw();
    }

    fn play_single_track(&mut self, item: QueueItem) {
        if let Some(idx) = self.play_queue.set_items(vec![item], 0) {
            self.load_queue_index(idx, 0, true);
        }
    }

    fn play_track_list(&mut self, items: Vec<QueueItem>, start_index: usize) {
        if let Some(idx) = self.play_queue.set_items(items, start_index) {
            self.load_queue_index(idx, 0, true);
        }
    }

    fn queue_item_for_id(&self, id: &str) -> Option<QueueItem> {
        if let Some(track) = self.track_index.get(id) {
            return Some(QueueItem::from_track(track));
        }
        if let Some(item) = self.play_queue.items.iter().find(|t| t.id == id) {
            return Some(item.clone());
        }
        if let Some(saved) = self.prefs.recently_played.iter().find(|t| t.id == id) {
            return Some(QueueItem::from_saved(saved));
        }
        if let Some(download) = self.prefs.download(id) {
            return Some(QueueItem::from_saved(&download.track));
        }
        if !id.is_empty() && !id.starts_with("local:") {
            return Some(QueueItem::from_video_id(id));
        }
        None
    }

    fn add_local_paths(&mut self, paths: Vec<PathBuf>, start: bool) {
        if paths.is_empty() {
            return;
        }
        let initial = self.play_queue.current_item().is_none();
        let _ = self.prefs.queue.add(paths.clone());
        if let Some(first) = self.play_queue.add_local(paths) {
            if start || initial {
                self.load_queue_index(first, 0, true);
            }
            self.redraw();
        }
    }

    fn ensure_transport(&mut self) {
        if self.transport.is_none()
            && let Some(window) = &self.window
        {
            let proxy = self.proxy.clone();
            self.transport = transport::SystemTransport::attach(window, move |event| {
                let _ = proxy.send_event(Event::System(event));
            });
        }
    }

    fn seek(&mut self, position: u64) {
        if self.loaded && !self.loading {
            if self.audio.seek(self.current, position) {
                self.ended_handled = false;
                self.prefs.position_ns = position;
            } else {
                self.status = Some("Audio worker is busy. Try again.".into());
            }
        } else if self.play_queue.current_item().is_some() {
            // Nothing to move yet. Start from there once the song opens.
            self.prefs.position_ns = position;
            self.pending_seek = Some(position);
        }
    }

    fn toggle_play(&mut self) {
        if let Some(current) = self.play_queue.current {
            let snap = self.audio.snapshot();
            if self.loading {
                self.set_playing(!self.want_playing);
            } else if !self.loaded || snap.ended {
                let position = if snap.ended && self.loaded {
                    0
                } else {
                    self.prefs.position_ns
                };
                self.failures = 0;
                self.load_queue_index(current, position, true);
            } else {
                self.set_playing(!snap.playing);
            }
        } else if let Some(first) = self.first_playable_track() {
            self.play_single_track(first);
        } else {
            self.choose_files();
        }
    }

    fn first_playable_track(&self) -> Option<QueueItem> {
        if let Some(saved) = self.prefs.recently_played.first() {
            return Some(QueueItem::from_saved(saved));
        }
        if let Some(home) = &self.home_feed {
            for section in &home.sections {
                for item in &section.items {
                    if let CatalogItem::Song(track) = item {
                        return Some(QueueItem::from_track(track));
                    }
                }
            }
        }
        None
    }

    fn choose_files(&mut self) {
        self.choose_audio(false);
    }

    fn choose_folder(&mut self) {
        self.choose_audio(true);
    }

    fn choose_audio(&mut self, folder: bool) {
        if self.picker_open {
            return;
        }
        self.picker_open = true;
        let proxy = self.proxy.clone();
        let result = std::thread::Builder::new()
            .name("yt-reflect-file-dialog".into())
            .spawn(move || {
                let dialog = rfd::FileDialog::new();
                let paths = if folder {
                    dialog
                        .pick_folder()
                        .map_or_else(Vec::new, |root| scan_folder(&root))
                } else {
                    dialog
                        .add_filter("Audio", AUDIO_TYPES)
                        .pick_files()
                        .unwrap_or_default()
                };
                let _ = proxy.send_event(Event::Picked(paths));
            });
        if let Err(error) = result {
            self.picker_open = false;
            self.status = Some(error.to_string());
        }
    }

    fn choose_background_image(&mut self) {
        if self.picker_open {
            return;
        }
        self.picker_open = true;
        let proxy = self.proxy.clone();
        let default_quality = self.prefs.background_config.video_quality;
        let result = std::thread::Builder::new()
            .name("yt-reflect-bg-dialog".into())
            .spawn(move || {
                let picked = rfd::FileDialog::new()
                    .add_filter("Images and videos", wallpaper::EXTENSIONS)
                    .pick_file()
                    .map(|path| {
                        let mut quality = default_quality;
                        if wallpaper::is_video(&path)
                            && let Ok(probe) = wallpaper::probe_video(&path)
                            && probe.exceeds_balanced()
                        {
                            let choice = rfd::MessageDialog::new()
                                .set_title("Compress background video?")
                                .set_description(format!(
                                    "This video is {} × {}. Compress to 1366 × 768 at 60 FPS for smoother playback, or keep the original resolution and quality?",
                                    probe.width, probe.height
                                ))
                                .set_level(rfd::MessageLevel::Info)
                                .set_buttons(rfd::MessageButtons::YesNo)
                                .show();
                            quality = match choice {
                                rfd::MessageDialogResult::Yes => BackgroundVideoQuality::Balanced,
                                _ => BackgroundVideoQuality::Original,
                            };
                        }
                        (path, quality)
                    });
                let _ = proxy.send_event(Event::PickedWallpaper(picked));
            });
        if let Err(error) = result {
            self.picker_open = false;
            self.status = Some(error.to_string());
        }
    }

    fn wallpaper_folder(&self) -> PathBuf {
        self.prefs_path
            .as_ref()
            .and_then(|p| p.parent())
            .map(Path::to_owned)
            .unwrap_or_else(std::env::temp_dir)
            .join("YT-Reflect-Wallpapers")
    }

    fn load_startup_wallpaper(
        &mut self,
        path: PathBuf,
        original: Option<PathBuf>,
        fps: Option<f64>,
        quality: BackgroundVideoQuality,
    ) {
        self.wallpaper_id += 1;
        diagnostics::record(format_args!("Preparing background, startup=true"));
        let id = self.wallpaper_id;
        let proxy = self.proxy.clone();
        if let Err(e) = std::thread::Builder::new()
            .name("wallpaper-load".into())
            .spawn(move || {
                let result = wallpaper::load(path, original, fps, quality, id, proxy.clone());
                let _ = proxy.send_event(Event::WallpaperReady(id, WallpaperTask::Startup, result));
            })
        {
            self.status = Some(e.to_string());
        }
    }

    fn import_wallpaper(&mut self, path: PathBuf, quality: BackgroundVideoQuality) {
        self.wallpaper_id += 1;
        diagnostics::record(format_args!("Preparing background, import=true"));
        let id = self.wallpaper_id;
        let folder = self.wallpaper_folder();
        let proxy = self.proxy.clone();
        self.status = Some("Preparing background...".into());
        if let Err(e) = std::thread::Builder::new()
            .name("wallpaper-load".into())
            .spawn(move || {
                let result = wallpaper::import(&path, &folder, quality, id, proxy.clone());
                let _ = proxy.send_event(Event::WallpaperReady(id, WallpaperTask::Import, result));
            })
        {
            self.status = Some(e.to_string());
        }
    }

    fn switch_wallpaper_quality(&mut self, quality: BackgroundVideoQuality) {
        if self.wallpaper_player.is_none() {
            self.prefs.background_config.video_quality = quality;
            self.save_background(&[]);
            return;
        }
        if quality == self.prefs.background_config.video_quality {
            if self
                .wallpaper_player
                .as_ref()
                .is_some_and(|p| p.id != self.wallpaper_id)
            {
                self.wallpaper_id += 1;
                self.status = None;
            }
            return;
        }
        let original = self
            .prefs
            .custom_bg_original
            .as_ref()
            .filter(|p| p.is_file())
            .cloned();
        let (source, keep_original) = if let Some(orig) = original {
            (orig.clone(), Some(orig))
        } else if quality == BackgroundVideoQuality::Original {
            self.status = Some("Original quality requires re-importing the source video.".into());
            return;
        } else if let Some(current) = self
            .prefs
            .custom_bg_path
            .as_ref()
            .filter(|p| p.is_file())
            .cloned()
        {
            (current, None)
        } else {
            self.status = Some("Original quality requires re-importing the source video.".into());
            return;
        };

        self.wallpaper_id += 1;
        diagnostics::record(format_args!("Preparing background quality={quality:?}"));
        let id = self.wallpaper_id;
        let folder = self.wallpaper_folder();
        let proxy = self.proxy.clone();
        self.status = Some(format!("Preparing {}...", quality.label()));
        if let Err(e) = std::thread::Builder::new()
            .name("wallpaper-quality".into())
            .spawn(move || {
                let result = wallpaper::transcode(
                    &source,
                    &folder,
                    quality,
                    keep_original,
                    id,
                    proxy.clone(),
                );
                let _ = proxy.send_event(Event::WallpaperReady(
                    id,
                    WallpaperTask::SwitchQuality,
                    result,
                ));
            })
        {
            self.status = Some(e.to_string());
        }
    }

    fn remove_managed_wallpaper(&self, path: &Path) {
        if path.parent() == Some(self.wallpaper_folder().as_path())
            && path
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("wallpaper-"))
        {
            let _ = std::fs::remove_file(path);
        }
    }

    fn save_background(&mut self, old: &[Option<PathBuf>]) {
        // Files are deleted below, so this has to be on the disk and nothing older may follow it.
        self.saver.finish();
        if let Some(path) = &self.prefs_path
            && let Err(e) = self.prefs.save(path)
        {
            self.status = Some(format!("Could not save background ({e})"));
            return;
        }
        for path in old.iter().flatten() {
            if self.prefs.custom_bg_path.as_deref() == Some(path.as_path())
                || self.prefs.custom_bg_original.as_deref() == Some(path.as_path())
            {
                continue;
            }
            self.remove_managed_wallpaper(path);
        }
    }

    fn show_wallpaper(&mut self, art: ArtworkPixels) {
        if let Some(renderer) = &mut self.renderer {
            renderer.set_background_image(Some(&art));
        }
        self.custom_background = Some(art);
    }

    fn side_spring(&mut self) -> &mut Spring {
        if self.route == Route::Settings {
            &mut self.settings_nav_spring
        } else {
            &mut self.sidebar_spring
        }
    }

    fn reset_scroll(&mut self) {
        self.scroll_y = 0.0;
        self.scroll_spring = Spring::smooth(0.0);
    }

    fn location(&self) -> Location {
        Location {
            route: self.route,
            collection: self.collection_id.clone(),
        }
    }

    fn navigate_to(&mut self, route: Route) {
        self.navigate_to_location(Location {
            route,
            collection: None,
        });
    }

    fn navigate_to_location(&mut self, next: Location) {
        let current = self.location();
        self.context_menu = None;
        if current == next {
            return;
        }
        if next.route == Route::Settings {
            self.settings_over = match current.route {
                Route::NowPlaying => Route::Tab(self.active_tab),
                route => route,
            };
            self.settings_over_scroll_y = if current.route == Route::NowPlaying {
                0.0
            } else {
                self.scroll_y
            };
        }
        self.back_stack.push(current);
        if self.back_stack.len() > 32 {
            self.back_stack.remove(0);
        }
        self.forward_stack.clear();
        self.enter_location(next);
    }

    fn enter_location(&mut self, next: Location) {
        self.context_menu = None;
        self.layout_menu_open = false;
        self.quality_menu_open = false;
        self.settings_search_focused = false;
        let leaving_settings = self.route == Route::Settings && next.route != Route::Settings;
        self.route = next.route;
        if let Route::Tab(tab) = next.route {
            self.active_tab = tab;
        }
        self.reset_scroll();
        if leaving_settings {
            self.settings_query.clear();
            if self.route == self.settings_over {
                self.scroll_y = self.settings_over_scroll_y;
                self.scroll_spring = Spring::smooth(self.scroll_y);
                self.max_scroll_y = self.max_scroll_y.max(self.scroll_y);
            }
        }
        self.loading_more = false;
        self.anim.trigger_route_bounce();
        if self.collection_id != next.collection || self.collection_loading {
            self.nav_epoch = self.nav_epoch.wrapping_add(1);
            self.collection_id = next.collection;
            self.collection_ui = None;
            self.playlist_page = None;
            self.album_page = None;
            self.collection_opacity = 0.0;
            self.collection_loading = self.collection_id.is_some();
            if let Some(id) = self.collection_id.clone() {
                self.status = None;
                self.backend.send(if next.route == Route::Playlist {
                    BackendJob::Playlist {
                        epoch: self.nav_epoch,
                        playlist_id: id,
                    }
                } else {
                    BackendJob::Album {
                        epoch: self.nav_epoch,
                        browse_id: id,
                    }
                });
            }
        }
        if next.route == Route::NowPlaying {
            self.restore_current_hero();
        }
    }

    fn request_home(&mut self, chip_index: Option<usize>) {
        let chip = match chip_index {
            Some(index) => {
                let Some(chip) = self
                    .home_feed
                    .as_ref()
                    .and_then(|feed| feed.chips.get(index))
                else {
                    return;
                };
                Some(chip.clone())
            }
            None => None,
        };
        self.active_home_chip = chip_index;
        self.home_epoch = self.home_epoch.wrapping_add(1);
        self.home_pending = None;
        self.home_loading = true;
        self.loading_more = false;
        self.backend.send(BackendJob::Home {
            epoch: self.home_epoch,
            chip_index,
            browse_id: chip.as_ref().map(|chip| chip.browse_id.clone()),
            params: chip.and_then(|chip| chip.params),
        });
    }

    fn prepare_home_feed(&mut self, chip: Option<usize>, mut feed: HomeFeed) -> PreparedHomeFeed {
        let prep_start = Instant::now();
        self.filter_feed(&mut feed);
        let shelves = sections_to_shelves(&feed.sections, &mut self.artwork);
        self.mood_bench
            .record_feed_prep(prep_start.elapsed().as_micros() as u64);
        PreparedHomeFeed {
            chip,
            feed,
            shelves,
        }
    }

    fn install_home_feed(&mut self, prepared: PreparedHomeFeed) {
        let prep_start = Instant::now();
        let PreparedHomeFeed {
            chip,
            mut feed,
            shelves,
        } = prepared;
        for section in &feed.sections {
            self.index_catalog_items(&section.items);
        }
        if chip.is_none() {
            self.home_chips = feed.chips.iter().map(|chip| chip.title.clone()).collect();
        } else if let Some(previous) = &mut self.home_feed {
            feed.chips = std::mem::take(&mut previous.chips);
        }
        self.home_shelves = shelves;
        self.shelf_pages.clear();
        self.home_feed = Some(feed);
        self.displayed_home_chip = chip;
        self.status = None;
        self.reset_scroll();
        if chip.is_none() {
            self.rebuild_speed_dial();
        }
        self.mood_bench
            .record_feed_prep(prep_start.elapsed().as_micros() as u64);
    }

    fn advance_home(&mut self, dt: f32) -> bool {
        let visible = self.route == Route::Tab(NavTab::Home) && !self.hidden;
        let hiding = self.home_pending.is_some();
        let opacity = if hiding { 0.0 } else { 1.0 };
        let changed = advance_opacity(
            &mut self.home_opacity,
            opacity,
            if visible {
                dt / if hiding { 0.12 } else { 0.20 }
            } else {
                1.0
            },
        );
        if self.home_opacity == 0.0
            && let Some(prepared) = self.home_pending.take()
        {
            self.install_home_feed(prepared);
            return true;
        }
        changed
    }

    fn trigger_load_more(&mut self) {
        if self.loading_more {
            return;
        }
        match self.route {
            Route::Tab(NavTab::Home) if !self.home_loading && self.home_pending.is_none() => {
                if let Some(cont) = self.home_feed.as_ref().and_then(|f| f.continuation.clone()) {
                    self.loading_more = true;
                    self.backend.send(BackendJob::HomeMore {
                        epoch: self.home_epoch,
                        continuation: cont,
                    });
                }
            }
            Route::Tab(NavTab::Search) => {
                if let Some(cont) = self
                    .search_page
                    .as_ref()
                    .and_then(|p| p.continuation.clone())
                {
                    self.loading_more = true;
                    self.backend.send(BackendJob::SearchMore {
                        epoch: self.search_epoch,
                        continuation: cont,
                    });
                }
            }
            Route::Browse => {
                if let Some(cont) = self
                    .browse_feed
                    .as_ref()
                    .and_then(|f| f.continuation.clone())
                {
                    self.loading = true;
                    self.loading_more = true;
                    self.backend.send(BackendJob::BrowseMore {
                        epoch: self.nav_epoch,
                        continuation: cont,
                    });
                }
            }
            Route::Playlist => {
                if let Some(cont) = self
                    .playlist_page
                    .as_ref()
                    .and_then(|p| p.continuation.clone())
                {
                    self.loading = true;
                    self.loading_more = true;
                    self.backend.send(BackendJob::PlaylistMore {
                        epoch: self.nav_epoch,
                        continuation: cont,
                    });
                }
            }
            _ => {}
        }
    }

    fn go_back(&mut self) {
        self.context_menu = None;
        if let Some(previous) = self.back_stack.pop() {
            self.forward_stack.push(self.location());
            self.enter_location(previous);
        }
    }

    fn go_forward(&mut self) {
        self.context_menu = None;
        if let Some(next) = self.forward_stack.pop() {
            self.back_stack.push(self.location());
            self.enter_location(next);
        }
    }

    fn restore_current_hero(&mut self) {
        if let Some(item) = self.play_queue.current_item()
            && let Some(url) = item.thumbnail_url.clone()
        {
            self.artwork.request_hero(Some(&url));
        }
    }

    fn open_artist(&mut self, browse_id: String) {
        if browse_id.trim().is_empty() {
            return;
        }
        self.navigate_to(Route::Artist);
        self.loading = true;
        self.status = Some("Loading artist".into());
        self.nav_epoch = self.nav_epoch.wrapping_add(1);
        self.backend.send(BackendJob::Artist {
            epoch: self.nav_epoch,
            browse_id,
        });
    }

    fn open_album(&mut self, browse_id: String) {
        if !browse_id.trim().is_empty() {
            self.navigate_to_location(Location {
                route: Route::Album,
                collection: Some(browse_id),
            });
        }
    }

    fn open_playlist(&mut self, playlist_id: String) {
        if !playlist_id.trim().is_empty() {
            self.navigate_to_location(Location {
                route: Route::Playlist,
                collection: Some(playlist_id),
            });
        }
    }

    fn trigger_search(&mut self) {
        let query = self.search_query.trim().to_owned();
        self.loading_more = false;
        self.search_page = None;
        self.search_pages.clear();
        self.reset_scroll();
        if query.is_empty() {
            self.search_loading = false;
            return;
        }
        self.prefs.record_search(&query);
        self.search_loading = true;
        self.search_epoch = self.search_epoch.wrapping_add(1);
        let filter = search_filter_to_domain(self.search_filter);
        self.backend.send(BackendJob::Search {
            epoch: self.search_epoch,
            query,
            filter,
        });
    }

    fn rebuild_radio_cards(&mut self) {
        let mut cards = Vec::new();
        for saved in &self.prefs.recently_played {
            if self.prefs.is_disliked(&saved.id) || self.prefs.is_hidden(&saved.id) {
                continue;
            }
            cards.push(UiCard {
                id: saved.id.clone(),
                title: saved.title.clone(),
                subtitle: saved.artist.clone(),
                kind: UiItemKind::Radio,
                image: self.artwork.request_thumb(saved.thumbnail_url.as_deref()),
                badge: Some(String::from("RADIO")),
            });
        }
        if let Some(feed) = &self.radio_feed {
            for section in &feed.sections {
                for item in &section.items {
                    let mut card = catalog_item_to_card(item, &mut self.artwork);
                    if cards.iter().any(|c| c.id == card.id) {
                        continue;
                    }
                    if card.kind == UiItemKind::Song {
                        card.kind = UiItemKind::Radio;
                    }
                    cards.push(card);
                    if cards.len() >= 36 {
                        break;
                    }
                }
                if cards.len() >= 36 {
                    break;
                }
            }
        }
        self.radio_cards = cards;
    }

    fn activate(&mut self, action: UiAction) {
        match action {
            UiAction::SelectTab(tab) => {
                self.navigate_to(Route::Tab(tab));
                self.search_focused = tab == NavTab::Search;
                match tab {
                    NavTab::Home
                        if self.home_feed.is_none()
                            && !self.home_loading
                            && self.home_pending.is_none() =>
                    {
                        self.request_home(None);
                    }
                    NavTab::Radio => {
                        self.rebuild_radio_cards();
                        if self.radio_feed.is_none() {
                            self.loading = true;
                            self.backend.send(BackendJob::Radio);
                        }
                    }
                    NavTab::Explore if self.explore_feed.is_none() => {
                        self.loading = true;
                        self.backend.send(BackendJob::Explore);
                    }
                    _ => {}
                }
            }
            UiAction::ToggleSidebar => {
                self.prefs.sidebar_collapsed = !self.prefs.sidebar_collapsed;
                self.anim
                    .set_sidebar_collapsed(self.prefs.sidebar_collapsed);
            }
            UiAction::Back => self.go_back(),
            UiAction::Forward => self.go_forward(),
            UiAction::RefreshHome => {
                self.status = Some("Refreshing feeds".into());
                self.request_home(None);
                self.backend.send(BackendJob::Radio);
            }
            UiAction::DismissBanner => {
                self.prefs.show_ytm_banner = false;
            }
            UiAction::OpenSettings => {
                self.search_focused = false;
                self.navigate_to(Route::Settings);
            }
            UiAction::OpenAccountSettings => {
                self.search_focused = false;
                self.settings_tab = SettingsTab::Account;
                self.navigate_to(Route::Settings);
            }
            UiAction::OpenSettingsTab(tab) => {
                self.search_focused = false;
                self.drawer = DrawerTab::None;
                self.anim.set_drawer_open(false);
                self.settings_tab = tab;
                self.navigate_to(Route::Settings);
            }
            UiAction::SignInGoogle => {
                self.pending_google_signin = true;
                self.account_status = Some(String::from("Opening Google Sign-In..."));
            }
            UiAction::ImportCookiesClipboard => match clipboard::read_text() {
                Ok(raw) => match auth_store::build_session_from_cookie(raw, None, None) {
                    Ok(session) => self.apply_auth_session(session, true),
                    Err(err) => {
                        self.account_status = Some(err.clone());
                        self.status = Some(err);
                    }
                },
                Err(err) => {
                    self.account_status = Some(err.clone());
                    self.status = Some(err);
                }
            },
            UiAction::OpenYtmBrowser => {
                let _ = open::that("https://music.youtube.com/");
                self.account_status = Some(String::from(
                    "Opened music.youtube.com in browser. Copy cookies and click Paste Cookies.",
                ));
            }
            UiAction::SyncLibrary => {
                if self.backend.is_authenticated() {
                    self.account_syncing = true;
                    self.account_status = Some(String::from("Syncing YouTube Music library..."));
                    self.backend.send(BackendJob::AccountInfo);
                    self.backend.send(BackendJob::SyncLibrary);
                } else {
                    self.account_status = Some(String::from("Sign in first to sync library"));
                }
            }
            UiAction::SignOut => self.sign_out(),
            UiAction::OpenShelf(index) => {
                if let Some(section) = self
                    .home_feed
                    .as_ref()
                    .and_then(|feed| feed.sections.get(index))
                    .cloned()
                {
                    self.navigate_to(Route::Browse);
                    if let Some(browse_id) = section.browse_id.filter(|id| !id.is_empty()) {
                        self.loading = true;
                        self.status = Some(format!("Loading {}", section.title));
                        self.nav_epoch = self.nav_epoch.wrapping_add(1);
                        self.backend.send(BackendJob::Browse {
                            epoch: self.nav_epoch,
                            title: section.title,
                            subtitle: section.strapline,
                            browse_id,
                            params: section.params,
                        });
                    } else {
                        let mut tracks = Vec::new();
                        let mut cards = Vec::new();
                        for item in &section.items {
                            match item {
                                CatalogItem::Song(t) => {
                                    tracks.push(track_to_ui(t, &mut self.artwork));
                                }
                                other => {
                                    cards.push(catalog_item_to_card(other, &mut self.artwork));
                                }
                            }
                        }
                        let shelves = if cards.is_empty() {
                            Vec::new()
                        } else {
                            vec![UiShelf {
                                title: section.title.clone(),
                                strapline: section.strapline.clone(),
                                cards,
                            }]
                        };
                        self.browse_feed = None;
                        self.browse_ui = Some(UiBrowsePage {
                            title: section.title,
                            subtitle: section.strapline,
                            shelves,
                            tracks,
                            has_more: false,
                        });
                    }
                }
            }
            UiAction::LoadMore => {
                self.trigger_load_more();
            }
            UiAction::ToggleNewPlaylist => {
                self.new_playlist_open = !self.new_playlist_open;
                if self.new_playlist_open {
                    self.search_focused = false;
                } else {
                    self.new_playlist_name.clear();
                }
            }
            UiAction::CancelNewPlaylist => {
                self.new_playlist_open = false;
                self.new_playlist_name.clear();
            }
            UiAction::SubmitNewPlaylist => {
                let title = self.new_playlist_name.trim().to_owned();
                if !title.is_empty() {
                    self.new_playlist_open = false;
                    self.new_playlist_name.clear();
                    if self.backend.is_authenticated() {
                        self.status = Some(format!("Creating playlist {title}..."));
                        self.backend.send(BackendJob::CreatePlaylist { title });
                    } else {
                        self.status = Some(String::from(
                            "Sign in with Google to create YouTube Music playlists",
                        ));
                    }
                }
            }
            UiAction::OpenPlaylistPicker(track_id) => {
                self.context_menu = None;
                self.playlist_picker_track_id = Some(track_id);
            }
            UiAction::ClosePlaylistPicker => {
                self.playlist_picker_track_id = None;
            }
            UiAction::AddTrackToPlaylist {
                playlist_id,
                track_id,
            } => {
                self.playlist_picker_track_id = None;
                if self.backend.is_authenticated() {
                    self.status = Some(String::from("Adding track to playlist..."));
                    self.backend.send(BackendJob::AddToPlaylist {
                        playlist_id,
                        video_id: track_id,
                    });
                } else {
                    self.status = Some(String::from(
                        "Sign in with Google to add tracks to YouTube Music playlists",
                    ));
                }
            }
            UiAction::SelectSettingsTab(tab) => {
                if self.settings_tab != tab {
                    self.settings_tab = tab;
                    self.reset_scroll();
                    self.anim.trigger_route_bounce();
                }
            }
            UiAction::OpenLibrarySection(filter) => {
                self.library_filter = filter;
                self.active_tab = NavTab::Library;
                if filter == LibraryFilter::RecentlyPlayed {
                    self.refresh_recently_played_view();
                }
                self.navigate_to(Route::LibrarySection(filter));
            }
            UiAction::OpenPlaylist(id) => self.open_playlist(id),
            UiAction::OpenNowPlaying => {
                self.search_focused = false;
                self.restore_current_hero();
                self.anim.trigger_now_playing_bounce();
                self.navigate_to(Route::NowPlaying);
            }
            UiAction::CloseNowPlaying => {
                if self.route == Route::NowPlaying {
                    self.go_back();
                }
            }
            UiAction::SetNowPlayingMode(mode) => {
                let mode =
                    if mode == NowPlayingMode::Video && !self.prefs.player_config.video_enabled {
                        NowPlayingMode::Song
                    } else {
                        mode
                    };
                if self.now_playing_mode != mode {
                    let rank = |m: NowPlayingMode| match m {
                        NowPlayingMode::Song => 0i32,
                        NowPlayingMode::Video => 1,
                        NowPlayingMode::Lyrics => 2,
                    };
                    let dir = if rank(mode) > rank(self.now_playing_mode) {
                        1.0
                    } else {
                        -1.0
                    };
                    self.now_playing_mode = mode;
                    self.quality_menu_open = false;
                    self.anim.trigger_mode_slide(dir);
                    self.anim.clear_hover();
                    if mode == NowPlayingMode::Lyrics {
                        self.drawer_scroll_y = 0.0;
                        self.drawer_scroll_spring.snap(0.0);
                        self.last_lyric_idx = None;
                    }
                }
            }
            UiAction::SetDrawer(DrawerTab::Lyrics)
                if self.lyrics_missing() && self.drawer != DrawerTab::Lyrics =>
            {
                self.context_menu = None;
                self.status = Some("This song has no lyrics".into());
            }
            UiAction::SetDrawer(tab) => {
                self.anim.clear_hover();
                self.context_menu = None;
                self.comments.ui.focused = false;
                if self.route == Route::Settings && tab != DrawerTab::None {
                    self.go_back();
                    if self.drawer == tab {
                        self.redraw();
                        return;
                    }
                }
                if self.drawer == tab || tab == DrawerTab::None {
                    self.drawer = DrawerTab::None;
                    self.anim.set_drawer_open(false);
                } else {
                    let was_closed =
                        self.drawer == DrawerTab::None || self.anim.drawer_open.target < 0.5;
                    self.drawer = tab;
                    self.drawer_visible = tab;
                    self.drawer_scroll_y = 0.0;
                    self.drawer_scroll_spring = Spring::new(0.0, 170.0, 25.0);
                    if tab == DrawerTab::Lyrics {
                        self.last_lyric_idx = None;
                    }
                    if was_closed {
                        self.anim.set_drawer_open(true);
                    }
                }
            }
            UiAction::TogglePlay => self.toggle_play(),
            UiAction::ToggleShuffle => {
                let shuffle = !self.play_queue.shuffled();
                self.play_queue.set_shuffle(shuffle);
                self.prefs.shuffle = shuffle;
                self.status = Some(if shuffle { "Shuffle on" } else { "Shuffle off" }.into());
            }
            UiAction::Previous => {
                if self.loaded && self.audio.snapshot().position_ns >= 3_000_000_000 {
                    self.seek(0);
                } else if let Some(index) = self.play_queue.previous() {
                    self.load_queue_index(index, 0, true);
                }
            }
            UiAction::Next => self.skip_to_next(),
            UiAction::Seek(fraction) => {
                let dur = self.track_duration(self.audio.snapshot());
                if let Some(duration) = dur {
                    self.seek((duration as f64 * f64::from(fraction.clamp(0.0, 1.0))) as u64);
                }
            }
            UiAction::Volume(value) => {
                if value.is_finite() {
                    self.prefs.volume = value.clamp(0.0, 1.0);
                    self.audio.set_muted(false);
                    self.audio.volume(self.prefs.volume);
                    if let Some(transport) = &mut self.transport {
                        transport.volume(self.prefs.volume);
                    }
                }
            }
            UiAction::ToggleMute => {
                let muted = self.audio.toggle_mute();
                self.status = Some(if muted { "Muted" } else { "Unmuted" }.into());
            }
            UiAction::ToggleLike => {
                if let Some(id) = self.play_queue.current_item().map(|t| t.id.clone()) {
                    self.set_like(id);
                }
            }
            UiAction::ToggleDislike => {
                if let Some(id) = self.play_queue.current_item().map(|t| t.id.clone()) {
                    self.set_dislike(id);
                }
            }
            UiAction::ToggleStarArtist => {
                if let Some(artist) = &mut self.artist_ui {
                    let id = artist.id.clone();
                    let starred = self.prefs.toggle_star_artist(&id);
                    artist.starred = starred;
                    if self.backend.is_authenticated() {
                        self.backend.send(BackendJob::SubscribeChannel {
                            channel_id: id,
                            subscribe: starred,
                        });
                    }
                    self.status = Some(
                        if starred {
                            "Artist pinned"
                        } else {
                            "Artist unpinned"
                        }
                        .into(),
                    );
                }
            }
            UiAction::ToggleRepeat => {
                self.play_queue.repeat = self.play_queue.repeat.cycle();
                self.status = Some(
                    match self.play_queue.repeat_mode_u8() {
                        1 => "Repeating the whole queue",
                        2 => "Repeating this song",
                        _ => "Repeat off",
                    }
                    .into(),
                );
            }
            UiAction::ToggleCrossfade => {
                self.prefs.crossfade_ms = match self.prefs.crossfade_ms {
                    0 => 3000,
                    3000 => 6000,
                    _ => 0,
                };
            }
            UiAction::ToggleAudioNormalization => {
                self.prefs.audio_normalization = !self.prefs.audio_normalization;
                let _ = self.audio.set_normalization(self.prefs.audio_normalization);
                self.checkpoint();
            }
            UiAction::ToggleDolbyAtmos => {
                self.prefs.dolby_atmos = !self.prefs.dolby_atmos;
                let _ = self
                    .audio
                    .set_dolby_atmos(self.prefs.dolby_atmos, self.prefs.dolby_atmos_mode);
                let applied_eq = if self.prefs.dolby_atmos || !self.prefs.eq_enabled {
                    [0.0; 10]
                } else {
                    self.prefs.eq_gains
                };
                let _ = self.audio.equalizer(applied_eq);
                self.checkpoint();
            }
            UiAction::SelectDolbyAtmosMode(index) => {
                if let Some(&mode) = DolbyAtmosMode::ALL.get(index) {
                    self.prefs.dolby_atmos_mode = mode;
                    self.prefs.dolby_atmos = true;
                    let _ = self.audio.set_dolby_atmos(true, mode);
                    let _ = self.audio.equalizer([0.0; 10]);
                    self.checkpoint();
                }
            }
            UiAction::SelectAudioOutputDevice(device) => {
                self.prefs.audio_output_device = device.clone();
                let _ = self.audio.set_output_device(device);
                self.checkpoint();
            }
            UiAction::RefreshAudioOutputDevices => {
                self.output_devices = yt_reflect_audio::list_output_devices();
            }
            UiAction::ToggleDiscordRpc => {
                self.prefs.discord_rpc_enabled = !self.prefs.discord_rpc_enabled;
                self.discord_rpc.set_enabled(self.prefs.discord_rpc_enabled);
                self.last_discord_key = None;
                self.checkpoint();
            }
            UiAction::ToggleDiscordMuteOnStream => {
                self.prefs.discord_mute_on_stream = !self.prefs.discord_mute_on_stream;
                self.discord_stream
                    .set_enabled(self.prefs.discord_mute_on_stream);
                if !self.prefs.discord_mute_on_stream {
                    self.audio.set_stream_muted(false);
                } else {
                    self.audio
                        .set_stream_muted(self.discord_stream.is_streaming());
                }
                self.checkpoint();
            }
            UiAction::ToggleKeyboardShortcuts => {
                self.prefs.keyboard_shortcuts_enabled = !self.prefs.keyboard_shortcuts_enabled;
                self.checkpoint();
            }
            UiAction::ToggleEqEnabled => {
                if self.prefs.dolby_atmos {
                    return;
                }
                self.prefs.eq_enabled = !self.prefs.eq_enabled;
                let applied = if self.prefs.eq_enabled {
                    self.prefs.eq_gains
                } else {
                    [0.0; 10]
                };
                let _ = self.audio.equalizer(applied);
            }
            UiAction::ResetEqFlat => {
                if self.prefs.dolby_atmos {
                    return;
                }
                self.prefs.equalizer = EqualizerPreset::Flat;
                self.prefs.eq_gains = [0.0; 10];
                if self.prefs.eq_enabled {
                    let _ = self.audio.equalizer([0.0; 10]);
                }
            }
            UiAction::SetEqBand { band, gain } => {
                if self.prefs.dolby_atmos {
                    return;
                }
                if band < 10 {
                    self.prefs.eq_enabled = true;
                    self.prefs.eq_gains[band] = gain.clamp(-12.0, 12.0);
                    let _ = self.audio.equalizer(self.prefs.eq_gains);
                }
            }
            UiAction::SelectEqPreset(index) => {
                if self.prefs.dolby_atmos {
                    return;
                }
                if let Some(&preset) = EqualizerPreset::ALL.get(index) {
                    let gains = preset.gains();
                    self.prefs.equalizer = preset;
                    self.prefs.eq_gains = gains;
                    self.prefs.eq_enabled = true;
                    let _ = self.audio.equalizer(gains);
                }
            }
            UiAction::SelectHomeAll => {
                if self.active_home_chip.is_some() || self.home_feed.is_none() {
                    self.request_home(None);
                }
            }
            UiAction::SelectHomeChip(index) => {
                self.request_home((self.active_home_chip != Some(index)).then_some(index));
            }
            UiAction::SelectMood(index) => {
                if let Some(mood) = self.explore_mood_items.get(index).cloned() {
                    self.navigate_to(Route::Browse);
                    self.loading = true;
                    self.status = Some(format!("Loading {}", mood.title));
                    self.nav_epoch = self.nav_epoch.wrapping_add(1);
                    self.backend.send(BackendJob::Browse {
                        epoch: self.nav_epoch,
                        title: mood.title,
                        subtitle: Some(String::from("Moods and Genres")),
                        browse_id: mood.browse_id,
                        params: mood.params,
                    });
                }
            }
            UiAction::PlayCard {
                kind: kind @ (UiItemKind::Album | UiItemKind::Playlist),
                id,
            } => self.use_collection(kind, id, CollectionVerb::Play),
            UiAction::OpenCard { kind, id } | UiAction::PlayCard { kind, id } => match kind {
                UiItemKind::Song | UiItemKind::Radio => {
                    if let Some(item) = self.queue_item_for_id(&id) {
                        self.play_single_track(item);
                        if kind == UiItemKind::Radio {
                            self.radio_request = self.current;
                        }
                    }
                }
                UiItemKind::Artist => self.open_artist(id),
                UiItemKind::Album => self.open_album(id),
                UiItemKind::Playlist => self.open_playlist(id),
            },
            UiAction::PlayTrack { id, index } => {
                if self.route == Route::Artist
                    && let Some(page) = &self.artist_page
                    && !page.top_songs.is_empty()
                {
                    let items: Vec<QueueItem> =
                        page.top_songs.iter().map(QueueItem::from_track).collect();
                    if let Some(start) = track_position(&items, &id, index) {
                        self.play_track_list(items, start);
                    }
                } else if self.route == Route::Album
                    && let Some(page) = &self.album_page
                    && !page.songs.is_empty()
                {
                    let items: Vec<QueueItem> =
                        page.songs.iter().map(QueueItem::from_track).collect();
                    if let Some(start) = track_position(&items, &id, index) {
                        self.play_track_list(items, start);
                    }
                } else if self.route == Route::Playlist
                    && let Some(page) = &self.playlist_page
                    && !page.songs.is_empty()
                {
                    let items: Vec<QueueItem> =
                        page.songs.iter().map(QueueItem::from_track).collect();
                    if let Some(start) = track_position(&items, &id, index) {
                        self.play_track_list(items, start);
                        self.extend_from_open_playlist();
                    }
                } else if self.route == Route::LibrarySection(LibraryFilter::Downloaded) {
                    let items = self.downloaded_items();
                    if let Some(start) = track_position(&items, &id, index) {
                        self.play_track_list(items, start);
                    }
                } else if self.route == Route::LibrarySection(LibraryFilter::RecentlyPlayed) {
                    let items = if self.recently_played_items.is_empty() {
                        self.local_library_items()
                    } else {
                        self.recently_played_items.clone()
                    };
                    if let Some(start) = track_position(&items, &id, index) {
                        self.play_track_list(items, start);
                    }
                } else if self.route == Route::LibrarySection(LibraryFilter::LikedSongs) {
                    let items = self.liked_items.clone();
                    if let Some(start) = track_position(&items, &id, index) {
                        self.play_track_list(items, start);
                    }
                } else if matches!(
                    self.route,
                    Route::Tab(NavTab::Library) | Route::LibrarySection(_)
                ) {
                    let items = self.local_library_items();
                    if let Some(start) = track_position(&items, &id, index) {
                        self.play_track_list(items, start);
                    }
                } else if let Some(item) = self.queue_item_for_id(&id) {
                    self.play_single_track(item);
                }
            }
            UiAction::PlayQueueTrack(index) => {
                if index < self.play_queue.items.len() {
                    self.load_queue_index(index, 0, true);
                }
            }
            UiAction::PlayArtistTop => {
                if let Some(page) = &self.artist_page
                    && !page.top_songs.is_empty()
                {
                    let items: Vec<QueueItem> =
                        page.top_songs.iter().map(QueueItem::from_track).collect();
                    self.play_track_list(items, 0);
                }
            }
            UiAction::PlayCollection => {
                let open = self
                    .collection_ui
                    .as_ref()
                    .map(|open| (open.kind, open.id.clone()));
                if let Some((kind, id)) = open {
                    self.use_collection(kind, id, CollectionVerb::Play);
                }
            }
            UiAction::OpenCurrentArtist => {
                if let Some(artist_id) = self
                    .play_queue
                    .current_item()
                    .and_then(|item| item.artist_id.clone())
                {
                    self.open_artist(artist_id);
                }
            }
            UiAction::SeekLyric(at_ms) => self.seek(at_ms.saturating_mul(1_000_000)),
            UiAction::FocusSearch => {
                self.navigate_to(Route::Tab(NavTab::Search));
                self.search_focused = true;
            }
            UiAction::ClearSearch => {
                self.search_query.clear();
                self.search_page = None;
                self.search_pages.clear();
                self.search_loading = false;
                self.loading_more = false;
                self.search_epoch = self.search_epoch.wrapping_add(1);
                self.reset_scroll();
                self.search_focused = true;
            }
            UiAction::SubmitSearch => self.trigger_search(),
            UiAction::SetSearchFilter(filter) => {
                if self.search_filter != filter {
                    self.search_filter = filter;
                    if !self.search_query.trim().is_empty() {
                        self.trigger_search();
                    }
                }
            }
            UiAction::OpenLocalFiles => self.choose_files(),
            UiAction::OpenLocalFolder => self.choose_folder(),
            UiAction::OpenContextMenu { track_id, x, y } => {
                self.open_track_menu(track_id, x, y);
            }
            UiAction::OpenCardMenu { kind, id, x, y } => self.open_card_menu(kind, id, x, y),
            UiAction::Collection { kind, id, verb } => {
                self.context_menu = None;
                self.use_collection(kind, id, verb);
            }
            UiAction::ContextToggleDislike(id) => {
                self.context_menu = None;
                self.set_dislike(id);
            }
            UiAction::ContextRemoveFromPlaylist(id) => {
                self.context_menu = None;
                self.remove_from_open_playlist(&id);
            }
            UiAction::ContextRemoveFromQueue(index) => {
                self.context_menu = None;
                if self.play_queue.remove(index) {
                    self.status = Some("Removed from queue".into());
                }
            }
            UiAction::ContextDownload(id) => {
                self.context_menu = None;
                self.download_song(&id);
            }
            UiAction::ContextRemoveDownload(id) => {
                self.context_menu = None;
                self.remove_download(&id);
            }
            UiAction::ContextHide { id, title } => {
                self.context_menu = None;
                self.hide_recommendation(&id, &title);
            }
            UiAction::ToggleLayoutMenu => {
                self.layout_menu_open = !self.layout_menu_open;
                self.quality_menu_open = false;
            }
            UiAction::ToggleAutoplay => {
                self.prefs.autoplay = !self.prefs.autoplay;
                self.autoplay_seed = None;
                self.status = Some(
                    if self.prefs.autoplay {
                        "Similar songs will follow the queue"
                    } else {
                        "The music stops when the queue ends"
                    }
                    .into(),
                );
                self.checkpoint();
            }
            UiAction::ToggleRecommendedAlbums => {
                self.prefs.hide_recommended_albums = !self.prefs.hide_recommended_albums;
                if self.prefs.hide_recommended_albums {
                    self.refilter_recommendations();
                } else {
                    self.reload_recommendations();
                }
                self.checkpoint();
            }
            UiAction::RestoreHidden => {
                self.prefs.hidden.clear();
                self.reload_recommendations();
                self.status = Some("Hidden recommendations can appear again".into());
                self.checkpoint();
            }
            UiAction::ClearQueue => {
                self.play_queue.clear_upcoming();
                self.status = Some("Queue cleared".into());
            }
            UiAction::OpenDownloadsFolder => self.open_downloads_folder(),
            UiAction::SetMaxFps(fps) => {
                self.prefs.max_fps = if fps == 0 {
                    0
                } else {
                    fps.clamp(prefs::MIN_FPS, prefs::MAX_FPS)
                };
                self.checkpoint();
            }
            UiAction::MaxFpsSlider(fraction) => {
                self.prefs.max_fps = fps_from_fraction(fraction);
            }
            UiAction::CloseContextMenu => {
                self.context_menu = None;
            }
            UiAction::ContextPlayNext(id) => {
                self.context_menu = None;
                if let Some(item) = self.queue_item_for_id(&id) {
                    let title = item.title.clone();
                    self.play_queue.insert_next(item);
                    self.status = Some(format!("Playing next: {title}"));
                }
            }
            UiAction::ContextAddToQueue(id) => {
                self.context_menu = None;
                if let Some(item) = self.queue_item_for_id(&id) {
                    let title = item.title.clone();
                    self.play_queue.append_one(item);
                    self.status = Some(format!("Added to queue: {title}"));
                }
            }
            UiAction::ContextStartRadio(id) => {
                self.context_menu = None;
                if let Some(item) = self.queue_item_for_id(&id) {
                    self.play_single_track(item);
                    self.radio_request = self.current;
                }
            }
            UiAction::ContextToggleLike(id) => {
                self.context_menu = None;
                self.set_like(id);
            }
            UiAction::ContextGoToArtist(artist_id) => {
                self.context_menu = None;
                self.open_artist(artist_id);
            }
            UiAction::ContextGoToAlbum(album_id) => {
                self.context_menu = None;
                self.open_album(album_id);
            }
            UiAction::OpenDebugTerminal => match self.diagnostics.open() {
                Ok(()) => self.status = None,
                Err(error) => {
                    self.status = Some(format!("Could not open debug terminal ({error})"))
                }
            },
            UiAction::CloseDebugTerminal => self.diagnostics.close(),
            UiAction::SetGlassRenderScale(scale) => {
                self.prefs.glass_config.render_scale_percent = scale;
                diagnostics::record(format_args!("Liquid Glass render scale {scale}%"));
                self.checkpoint();
            }
            UiAction::SetGlassAntialiasing(quality) => {
                self.prefs.glass_config.antialiasing = quality;
                diagnostics::record(format_args!(
                    "Liquid Glass antialiasing set to {} sample(s)",
                    quality.samples()
                ));
                self.checkpoint();
            }
            UiAction::SetGlassPreset(preset) => {
                self.prefs.glass_config = GlassConfig {
                    antialiasing: self.prefs.glass_config.antialiasing,
                    render_scale_percent: self.prefs.glass_config.render_scale_percent,
                    ..GlassConfig::from_preset(preset)
                };
                self.status = Some(format!("Glass preset: {}", preset.label()));
            }
            UiAction::SetGlassStyle(style) => {
                self.prefs.glass_config.style = style;
                self.status = Some(format!("Glass style: {}", style.label()));
            }
            UiAction::SetGlassParam { param, value } => {
                let mapped = param.from_fraction(value);
                self.prefs.glass_config.apply_param(param, mapped);
            }
            UiAction::ToggleGlassBool(toggle) => {
                self.prefs.glass_config.apply_toggle(toggle);
            }
            UiAction::SetGlassColor { slot, hex } => {
                self.prefs.glass_config.apply_color(slot, hex);
            }
            UiAction::SetSidePanelParam { param, value } => {
                let mapped = param.from_fraction(value);
                self.prefs
                    .glass_config
                    .side_panel
                    .apply_param(param, mapped);
            }
            UiAction::ResetGlassConfig => {
                self.prefs.glass_config = GlassConfig {
                    antialiasing: self.prefs.glass_config.antialiasing,
                    render_scale_percent: self.prefs.glass_config.render_scale_percent,
                    ..GlassConfig::default()
                };
                self.status = Some("Glass settings reset to Crystal".into());
            }
            UiAction::SetBackgroundMode(mode) => {
                self.prefs.background_config.mode = mode;
                self.save_background(&[]);
            }
            UiAction::SetBackgroundPlayback(mode) => {
                self.prefs.background_config.playback = mode;
                self.save_background(&[]);
            }
            UiAction::SetBackgroundVideoQuality(quality) => {
                self.switch_wallpaper_quality(quality);
            }
            UiAction::SetBackgroundParam(param, value) => {
                self.prefs.background_config.set(param, value);
            }
            UiAction::ChooseBackgroundImage => self.choose_background_image(),
            UiAction::ClearBackgroundImage => {
                self.custom_background = None;
                self.wallpaper_id += 1;
                self.wallpaper_player = None;
                let old_path = self.prefs.custom_bg_path.take();
                let old_orig = self.prefs.custom_bg_original.take();
                self.prefs.custom_bg_fps = None;
                if self.prefs.background_config.mode == AppBackgroundMode::CustomImage {
                    self.prefs.background_config.mode = AppBackgroundMode::Solid;
                }
                if let Some(renderer) = &mut self.renderer {
                    renderer.set_background_image(None);
                }
                self.status = Some("Background cleared".into());
                self.save_background(&[old_path, old_orig]);
            }
            UiAction::TogglePlayerOption(toggle) => {
                self.prefs.player_config.apply_toggle(toggle);
                if toggle == PlayerToggle::Video {
                    if !self.prefs.player_config.video_enabled {
                        self.video_embed = None;
                        if self.now_playing_mode == NowPlayingMode::Video {
                            self.now_playing_mode = NowPlayingMode::Song;
                            self.anim.trigger_mode_slide(-1.0);
                        }
                    }
                    self.checkpoint();
                }
            }
            UiAction::SetPlayerLayout(layout) => {
                self.prefs.player_config.set_layout(layout);
            }
            UiAction::SetSliderStyle(style) => {
                self.prefs.player_config.set_slider_style(style);
            }
            UiAction::ToggleQualityMenu => {
                self.quality_menu_open = !self.quality_menu_open;
                self.layout_menu_open = false;
            }
            UiAction::SetAudioQuality(q) => {
                self.prefs.audio_quality = q;
                self.quality_menu_open = false;
                self.status = Some(format!("Audio quality: {} ({})", q.label(), q.detail()));
                if let Some(idx) = self.play_queue.current
                    && let Some(item) = self.play_queue.items.get(idx)
                    && matches!(item.source, TrackSource::YouTube { .. })
                {
                    let position = if self.loaded {
                        self.audio.snapshot().position_ns
                    } else {
                        self.prefs.position_ns
                    };
                    let playing = self.wants_to_play();
                    if self.loaded || self.loading {
                        self.load_queue_index(idx, position, playing);
                    }
                }
            }
            UiAction::SetLyricsFont(font) => {
                self.prefs.lyrics_config.font = font;
            }
            UiAction::SetLyricsSize(value) => {
                self.prefs.lyrics_config.text_size = 14.0 + value.clamp(0.0, 1.0) * 18.0;
            }
            UiAction::ToggleLyricsGlow => {
                self.prefs.lyrics_config.glow = !self.prefs.lyrics_config.glow;
            }
            UiAction::Share => {
                self.context_menu = None;
                if let Some(item) = self.play_queue.current_item()
                    && let TrackSource::YouTube { video_id, .. } = &item.source
                {
                    let url = format!("https://music.youtube.com/watch?v={video_id}");
                    let _ = open::that(&url);
                    self.status = Some(format!("Opened {url}"));
                } else if let Some(artist) = &self.artist_ui {
                    let url = format!("https://music.youtube.com/channel/{}", artist.id);
                    let _ = open::that(&url);
                    self.status = Some(format!("Opened {url}"));
                }
            }
            UiAction::ArtistInfo => {
                if let Some(desc) = self
                    .artist_ui
                    .as_ref()
                    .and_then(|a| a.description.as_deref())
                {
                    let preview: String = desc.chars().take(120).collect();
                    self.status = Some(preview);
                }
            }
            UiAction::MoreMenu => {
                let target = if self.drawer == DrawerTab::Equalizer {
                    DrawerTab::None
                } else {
                    DrawerTab::Equalizer
                };
                self.activate(UiAction::SetDrawer(target));
            }
            UiAction::SleepTimer => self.cycle_sleep(),
            UiAction::Block => {}
            UiAction::CloseSettings => {
                if self.back_stack.is_empty() {
                    self.navigate_to(Route::Tab(self.active_tab));
                } else {
                    self.go_back();
                }
            }
            UiAction::FocusSettingsSearch => self.settings_search_focused = true,
            UiAction::ClearSettingsSearch => {
                self.settings_query.clear();
                self.settings_search_focused = true;
            }
            UiAction::ToggleFullscreen => self.toggle_fullscreen(),
            UiAction::OpenProjectPage => {
                let _ = open::that("https://github.com/N1xUser/YT-Reflect");
            }
            UiAction::OpenSleepMenu { x, y } => {
                self.context_menu = Some(UiContextMenu {
                    x,
                    y,
                    title: String::from("Sleep timer"),
                    page: MenuPage::Sleep,
                    ..Default::default()
                });
                self.anim.trigger_context_pop();
            }
            UiAction::OpenMenuPage(page) => {
                if let Some(menu) = &mut self.context_menu {
                    menu.page = page;
                }
            }
            UiAction::SetSleep(choice) => {
                self.context_menu = None;
                self.set_sleep(choice);
            }
            UiAction::NudgeLyrics(change) => self.nudge_lyrics(change),
            UiAction::CopyLink { kind, id } => {
                self.context_menu = None;
                self.copy_link(kind, &id);
            }
            UiAction::PageShelf { shelf, page } => {
                self.shelf_pages.insert(shelf, page);
            }
            action @ (UiAction::ReloadComments
            | UiAction::SortComments { .. }
            | UiAction::LoadMoreComments
            | UiAction::LoadMoreReplies(_)
            | UiAction::ToggleReplies(_)
            | UiAction::ExpandComment(_)
            | UiAction::LikeComment(_)
            | UiAction::ReplyToComment(_)
            | UiAction::FocusComment
            | UiAction::CancelComment
            | UiAction::SubmitComment) => self.comment_action(action),
            UiAction::AudioOutput => {
                self.output_devices = yt_reflect_audio::list_output_devices();
                self.activate(UiAction::OpenSettingsTab(SettingsTab::Equalizer));
            }
        }
        self.redraw();
    }

    fn key(&mut self, key: &Key, text: Option<&str>, repeat: bool) {
        if self.new_playlist_open {
            match key {
                Key::Named(NamedKey::Escape) => {
                    self.activate(UiAction::CancelNewPlaylist);
                    return;
                }
                Key::Named(NamedKey::Enter) => {
                    self.activate(UiAction::SubmitNewPlaylist);
                    return;
                }
                Key::Named(NamedKey::Backspace) => {
                    self.new_playlist_name.pop();
                    self.redraw();
                    return;
                }
                _ => {
                    if !self.modifiers.state().control_key()
                        && !self.modifiers.state().alt_key()
                        && let Some(raw) = text
                    {
                        let mut changed = false;
                        for ch in raw.chars() {
                            if !ch.is_control() && self.new_playlist_name.len() < 80 {
                                self.new_playlist_name.push(ch);
                                changed = true;
                            }
                        }
                        if changed {
                            self.redraw();
                            return;
                        }
                    }
                }
            }
        }
        if key == &Key::Named(NamedKey::F11) {
            if !repeat {
                self.toggle_fullscreen();
            }
            return;
        }
        if self.comments.ui.focused
            && self.drawer == DrawerTab::Comments
            && self.comment_key(key, text)
        {
            self.redraw();
            return;
        }
        if self.settings_search_focused && self.route == Route::Settings {
            let handled = match key {
                Key::Named(NamedKey::Escape | NamedKey::Enter) => {
                    self.settings_search_focused = false;
                    true
                }
                _ => panels::edit_text(&mut self.settings_query, key, text, &self.modifiers, 60),
            };
            if handled {
                self.settings_nav_spring.snap(0.0);
                self.redraw();
                return;
            }
        }
        if self.search_focused {
            match key {
                Key::Named(NamedKey::Escape) => {
                    self.search_focused = false;
                    self.redraw();
                    return;
                }
                Key::Named(NamedKey::Enter) => {
                    self.trigger_search();
                    self.redraw();
                    return;
                }
                Key::Named(NamedKey::Backspace) => {
                    self.search_query.pop();
                    self.redraw();
                    return;
                }
                _ => {
                    if !self.modifiers.state().control_key()
                        && !self.modifiers.state().alt_key()
                        && let Some(raw) = text
                    {
                        let mut changed = false;
                        for ch in raw.chars() {
                            if !ch.is_control() && self.search_query.len() < 120 {
                                self.search_query.push(ch);
                                changed = true;
                            }
                        }
                        if changed {
                            self.redraw();
                            return;
                        }
                    }
                }
            }
        }

        if !self.prefs.keyboard_shortcuts_enabled {
            return;
        }

        if key == &Key::Named(NamedKey::Space) && !repeat {
            self.toggle_play();
            self.redraw();
            return;
        }
        match key {
            Key::Character(ch) if !repeat => match ch.to_lowercase().as_str() {
                "o" if self.modifiers.state().control_key()
                    && self.modifiers.state().shift_key() =>
                {
                    self.choose_folder()
                }
                "o" if self.modifiers.state().control_key() => self.choose_files(),
                "l" if self.modifiers.state().control_key() => {
                    self.activate(UiAction::FocusSearch);
                }
                "b" if self.modifiers.state().control_key() => {
                    self.activate(UiAction::ToggleSidebar);
                }
                "," if self.modifiers.state().control_key() => {
                    self.activate(UiAction::OpenSettings);
                }
                "/" => self.activate(UiAction::FocusSearch),
                "1" => self.activate(UiAction::SelectTab(NavTab::Home)),
                "2" => self.activate(UiAction::SelectTab(NavTab::Radio)),
                "3" => self.activate(UiAction::SelectTab(NavTab::Library)),
                "4" => self.activate(UiAction::SelectTab(NavTab::Explore)),
                "5" => self.activate(UiAction::SelectTab(NavTab::Search)),
                "n" => {
                    if self.route == Route::NowPlaying {
                        self.activate(UiAction::CloseNowPlaying);
                    } else {
                        self.activate(UiAction::OpenNowPlaying);
                    }
                }
                "q" => self.activate(UiAction::SetDrawer(DrawerTab::Queue)),
                "l" => self.activate(UiAction::SetDrawer(DrawerTab::Lyrics)),
                "e" => self.activate(UiAction::SetDrawer(DrawerTab::Equalizer)),
                "c" if !self.modifiers.state().control_key() => {
                    self.activate(UiAction::SetDrawer(DrawerTab::Comments));
                }
                "t" if !self.modifiers.state().control_key() => {
                    self.activate(UiAction::SleepTimer);
                }
                "m" => self.activate(UiAction::ToggleMute),
                "s" => self.activate(UiAction::ToggleShuffle),
                "r" => self.activate(UiAction::ToggleRepeat),
                "f" => self.activate(UiAction::ToggleLike),
                "d" => self.activate(UiAction::ToggleDislike),
                _ => {}
            },
            Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowRight) => {
                let forward = key == &Key::Named(NamedKey::ArrowRight);
                if self.modifiers.state().alt_key() {
                    if !repeat {
                        if forward {
                            self.go_forward();
                        } else {
                            self.go_back();
                        }
                    }
                } else if self.modifiers.state().control_key() {
                    if !repeat {
                        self.activate(if forward {
                            UiAction::Next
                        } else {
                            UiAction::Previous
                        });
                    }
                } else {
                    let current = if self.loaded {
                        self.audio.snapshot().position_ns
                    } else {
                        self.prefs.position_ns
                    };
                    const STEP: u64 = 5_000_000_000;
                    self.seek(if forward {
                        current.saturating_add(STEP)
                    } else {
                        current.saturating_sub(STEP)
                    });
                }
            }
            Key::Named(NamedKey::ArrowUp) => {
                self.activate(UiAction::Volume(self.prefs.volume + 0.05))
            }
            Key::Named(NamedKey::ArrowDown) => {
                self.activate(UiAction::Volume(self.prefs.volume - 0.05))
            }
            Key::Named(NamedKey::Escape) => {
                if self.context_menu.is_some() {
                    self.context_menu = None;
                } else if self.playlist_picker_track_id.is_some() {
                    self.playlist_picker_track_id = None;
                } else if self.layout_menu_open || self.quality_menu_open {
                    self.layout_menu_open = false;
                    self.quality_menu_open = false;
                } else if self.route == Route::Settings {
                    self.activate(UiAction::CloseSettings);
                } else if self.drawer != DrawerTab::None {
                    self.activate(UiAction::SetDrawer(DrawerTab::None));
                } else if !self.back_stack.is_empty() {
                    self.go_back();
                }
            }
            Key::Named(NamedKey::MediaPlayPause) if !repeat => self.toggle_play(),
            Key::Named(NamedKey::MediaTrackNext) if !repeat => self.activate(UiAction::Next),
            Key::Named(NamedKey::MediaTrackPrevious) if !repeat => {
                self.activate(UiAction::Previous)
            }
            _ => {}
        }
        self.redraw();
    }

    fn pump(&mut self) {
        if self.retry_at.is_some_and(|at| at <= Instant::now()) {
            self.retry_at = None;
            if let Some(item) = self.play_queue.current_item() {
                self.resolve_current(item.id.clone());
            }
        }
        let snapshot = self.audio.snapshot();
        if let Some(transport) = &mut self.transport {
            transport.playback(snapshot);
        }
        if self
            .standby
            .as_ref()
            .is_some_and(|next| next.request == snapshot.request && next.info.is_some())
        {
            let next = self.standby.take().unwrap();
            self.current = next.request;
            self.standby_failed = false;
            self.stream_retry_offset = 0;
            self.pending_seek = None;
            self.from_download = self.prefs.download(&next.id).is_some();
            self.prefs.position_ns = 0;
            self.resolved_stream = None;
            self.lyrics = Lyrics::default();
            self.lyrics_ui.clear();
            self.lyrics_source.clear();
            self.lyrics_searches = 0;
            self.play_queue.select(next.index);
            if let Some(item) = self.play_queue.current_item().cloned() {
                if item.to_saved().is_some() {
                    self.record_recent_track(&item);
                    if self.route != Route::Tab(NavTab::Radio) || self.radio_cards.is_empty() {
                        self.rebuild_radio_cards();
                    }
                }
                match &item.source {
                    TrackSource::Local(_) => {
                        self.artwork.set_local_hero(None, self.renderer.as_mut());
                    }
                    TrackSource::YouTube {
                        video_id,
                        playlist_id,
                    } => {
                        self.artwork.clear_hero(self.renderer.as_mut());
                        self.artwork.request_hero(item.thumbnail_url.as_deref());
                        self.artwork.request_thumb(item.thumbnail_url.as_deref());
                        self.anim.trigger_art_bounce();
                        self.lyrics_searches += 1;
                        self.backend.send(BackendJob::Lyrics {
                            request: next.request,
                            video_id: video_id.clone(),
                            title: item.title.clone(),
                            artist: item.artist.clone(),
                            duration_secs: item.duration_secs,
                            lyrics_browse_id: None,
                        });
                        if self.backend.is_authenticated() {
                            self.backend.send(BackendJob::RegisterPlayback {
                                video_id: video_id.clone(),
                                playlist_id: playlist_id.clone(),
                            });
                        }
                    }
                }
            }
            self.accept_track(next.request, next.info.unwrap());
        }
        self.advance_sleep();
        self.keep_queue_going();
        if snapshot.ended && self.loaded && !self.ended_handled {
            self.ended_handled = true;
            let next = self.automatic_next();
            self.set_playing(false);
            if self.sleep == Sleep::EndOfTrack {
                self.sleep = Sleep::Off;
            }
            if let Some(next) = next {
                self.load_queue_index(next, 0, true);
            }
            self.redraw();
        }
        if !self.loaded || self.loading || snapshot.ended || snapshot.request != self.current {
            return;
        }
        let Some(duration) = snapshot.duration_ns else {
            return;
        };
        let left = duration.saturating_sub(snapshot.position_ns);
        let next = self
            .automatic_next()
            .and_then(|index| Some((index, self.play_queue.items.get(index)?.clone())));
        if let Some(standby) = &mut self.standby {
            match &next {
                Some((index, item)) if item.id == standby.id => standby.index = *index,
                // The queue changed. Too close to the end the two songs may be blending already.
                _ if left > (self.prefs.crossfade_ms + 1500) * 1_000_000 => {
                    self.audio.drop_prepared(standby.request);
                    self.standby = None;
                    self.standby_failed = false;
                }
                _ => {}
            }
        }
        if self.standby.is_none()
            && !self.standby_failed
            && (snapshot.buffered >= 0.999 || left <= PREPARE_BEFORE_NS)
            && let Some((index, item)) = next
        {
            let request = self.serial.wrapping_add(1);
            let standby = Standby {
                request,
                index,
                id: item.id,
                attempt: 0,
                info: None,
            };
            let file = match &item.source {
                TrackSource::Local(path) => Some((path.clone(), None)),
                TrackSource::YouTube { video_id, .. } => self
                    .prefs
                    .download(video_id)
                    .map(|download| (download.path.clone(), download.loudness_db_x100)),
            };
            if let Some((path, loudness)) = file {
                if self.audio.prepare_file(
                    self.current,
                    request,
                    path,
                    loudness,
                    self.prefs.crossfade_ms,
                ) {
                    self.serial = request;
                    self.standby = Some(standby);
                }
            } else {
                self.serial = request;
                self.standby = Some(standby);
                self.resolve_standby();
            }
        }
    }

    /// Asks for the stream of the next song.
    fn resolve_standby(&self) {
        if let Some(next) = &self.standby {
            self.backend.resolve_stream(
                next.request,
                true,
                next.id.clone(),
                audio_quality_mode(self.prefs.audio_quality),
                next.attempt,
            );
        }
    }

    /// The next song could not be prepared. Try another way, or leave it for when its turn comes.
    fn retry_standby(&mut self) {
        let Some(next) = &mut self.standby else {
            return;
        };
        next.attempt += 1;
        if next.attempt < STREAM_ATTEMPTS && !next.id.starts_with("local:") {
            self.resolve_standby();
        } else {
            self.standby = None;
            self.standby_failed = true;
        }
    }

    /// Playback broke in a way the audio engine could not repair by itself.
    fn recover_current(&mut self, message: String) {
        let snapshot = self.audio.snapshot();
        if self.loaded && snapshot.request == self.current && snapshot.position_ns > 0 {
            self.prefs.position_ns = snapshot.position_ns;
        }
        let video_id = match self.play_queue.current_item().map(|item| &item.source) {
            Some(TrackSource::YouTube { video_id, .. }) => video_id.clone(),
            _ => {
                self.give_up_on_track(message);
                return;
            }
        };
        if std::mem::take(&mut self.from_download) {
            diagnostics::record(format_args!("Downloaded file failed, streaming instead"));
        } else if message.starts_with("network error") {
            // Every song would fail now, so skipping would only lose the place in the queue.
            self.loading = true;
            self.retry_at = Some(Instant::now() + OFFLINE_RETRY);
            self.status = Some("No connection. Trying again...".into());
            self.redraw();
            return;
        } else if self.stream_retry_offset < STREAM_ATTEMPTS {
            self.stream_retry_offset += 1;
        } else {
            self.give_up_on_track(message);
            return;
        }
        self.loading = true;
        self.resolve_current(video_id);
    }

    fn resolve_current(&self, video_id: String) {
        self.backend.resolve_stream(
            self.current,
            false,
            video_id,
            audio_quality_mode(self.prefs.audio_quality),
            self.stream_retry_offset,
        );
    }

    fn accept_track(&mut self, request: u64, mut info: TrackInfo) {
        self.loading = false;
        self.loaded = true;
        self.ended_handled = false;
        self.failures = 0;
        self.status = None;
        if let Some(position) = self.pending_seek.take() {
            self.seek(position);
        }
        self.ensure_transport();
        if let Some(item) = self.play_queue.current_item().cloned() {
            match item.source {
                TrackSource::Local(path) => {
                    if let Some(transport) = &mut self.transport {
                        transport.metadata(&info, file_stem_name(&path));
                        transport.volume(self.prefs.volume);
                    }
                    let _ = self.local_media.try_send(LocalMediaJob {
                        request,
                        path,
                        artwork: info.artwork.take(),
                    });
                }
                TrackSource::YouTube { .. } => {
                    if let Some(transport) = &mut self.transport {
                        transport.metadata_fields(
                            &item.title,
                            (!item.artist.is_empty()).then_some(item.artist.as_str()),
                            (!item.album.is_empty()).then_some(item.album.as_str()),
                            info.duration_ns.or_else(|| {
                                item.duration_secs.map(|s| s.saturating_mul(1_000_000_000))
                            }),
                        );
                        transport.volume(self.prefs.volume);
                    }
                }
            }
        }
        self.metadata = Some(info);
        self.checkpoint();
        self.redraw();
    }

    fn handle_backend_event(&mut self, event: BackendEvent) {
        if !matches!(
            event,
            BackendEvent::Download {
                update: backend::DownloadUpdate::Progress(_),
                ..
            }
        ) {
            diagnostics::record(format_args!("Backend {}", event.kind()));
        }
        match event {
            BackendEvent::Home {
                epoch,
                chip_index,
                result,
            } if epoch == self.home_epoch => {
                self.home_loading = false;
                match result {
                    Ok(feed) => {
                        let prepared = self.prepare_home_feed(chip_index, feed);
                        if self.home_feed.is_none() {
                            self.install_home_feed(prepared);
                            self.home_opacity = 0.0;
                        } else {
                            self.home_pending = Some(prepared);
                        }
                    }
                    Err(err) => {
                        self.active_home_chip = self.displayed_home_chip;
                        self.status = Some(format!("Home feed unavailable: {err}"));
                    }
                }
            }
            BackendEvent::HomeMore { epoch, result } if epoch == self.home_epoch => {
                self.loading_more = false;
                if let Ok(mut more) = result {
                    self.filter_feed(&mut more);
                    for section in &more.sections {
                        self.index_catalog_items(&section.items);
                    }
                    let new_shelves = sections_to_shelves(&more.sections, &mut self.artwork);
                    self.home_shelves.extend(new_shelves);
                    if let Some(feed) = &mut self.home_feed {
                        feed.sections.extend(more.sections);
                        feed.continuation = more.continuation;
                    }
                }
            }
            BackendEvent::Radio { result } => {
                self.loading = false;
                if let Ok(mut feed) = result {
                    self.filter_feed(&mut feed);
                    for section in &feed.sections {
                        self.index_catalog_items(&section.items);
                    }
                    self.radio_feed = Some(feed);
                    if self.route != Route::Tab(NavTab::Radio) || self.radio_cards.is_empty() {
                        self.rebuild_radio_cards();
                    }
                }
            }
            BackendEvent::Explore { result } => {
                self.loading = false;
                if let Ok((mut feed, mood_sections)) = result {
                    for section in &feed.sections {
                        self.index_catalog_items(&section.items);
                    }
                    for section in &feed.charts {
                        self.index_catalog_items(&section.items);
                    }
                    self.explore_shelves = self.explore_shelves_of(&mut feed);
                    let mut all_moods = Vec::new();
                    for section in mood_sections {
                        for m in section.items {
                            if !all_moods
                                .iter()
                                .any(|existing: &MoodCategory| existing.title == m.title)
                            {
                                all_moods.push(m);
                            }
                        }
                    }
                    for m in &feed.moods {
                        if !all_moods.iter().any(|existing| existing.title == m.title) {
                            all_moods.push(m.clone());
                        }
                    }
                    self.explore_moods = all_moods
                        .iter()
                        .map(|m| UiMoodCard {
                            title: m.title.clone(),
                            color: m.color.unwrap_or(0x305898),
                            image: None,
                        })
                        .collect();
                    for (idx, mood) in all_moods.iter().take(12).enumerate() {
                        if !mood.browse_id.is_empty() {
                            self.backend.send(BackendJob::MoodPreview {
                                index: idx,
                                browse_id: mood.browse_id.clone(),
                                params: mood.params.clone(),
                            });
                        }
                    }
                    self.explore_mood_items = all_moods;
                    self.explore_feed = Some(feed);
                }
            }
            BackendEvent::MoodPreview {
                index,
                thumbnail_url,
            } => {
                if let Some(mood) = self.explore_moods.get_mut(index)
                    && let Some(url) = thumbnail_url.as_deref()
                {
                    mood.image = self.artwork.request_thumb(Some(url));
                }
            }
            BackendEvent::Browse {
                epoch,
                title,
                subtitle,
                result,
            } if epoch == self.nav_epoch => {
                self.loading = false;
                match result {
                    Ok(feed) => {
                        for section in &feed.sections {
                            self.index_catalog_items(&section.items);
                        }
                        let mut tracks = Vec::new();
                        let mut shelves = Vec::new();
                        for section in &feed.sections {
                            let mut cards = Vec::new();
                            for item in &section.items {
                                match item {
                                    CatalogItem::Song(t) if section.items.len() <= 20 => {
                                        tracks.push(track_to_ui(t, &mut self.artwork));
                                    }
                                    other => {
                                        cards.push(catalog_item_to_card(other, &mut self.artwork));
                                    }
                                }
                            }
                            if !cards.is_empty() {
                                shelves.push(UiShelf {
                                    title: section.title.clone(),
                                    strapline: section.strapline.clone(),
                                    cards,
                                });
                            }
                        }
                        let has_more = feed.continuation.is_some();
                        self.browse_feed = Some(feed);
                        self.browse_ui = Some(UiBrowsePage {
                            title,
                            subtitle,
                            shelves,
                            tracks,
                            has_more,
                        });
                        self.status = None;
                    }
                    Err(err) => {
                        self.status = Some(format!("Browse unavailable: {err}"));
                    }
                }
            }
            BackendEvent::BrowseMore { epoch, result } if epoch == self.nav_epoch => {
                self.loading = false;
                self.loading_more = false;
                if let Ok(more) = result {
                    for section in &more.sections {
                        self.index_catalog_items(&section.items);
                    }
                    let new_shelves = sections_to_shelves(&more.sections, &mut self.artwork);
                    let has_more = more.continuation.is_some();
                    if let Some(feed) = &mut self.browse_feed {
                        feed.sections.extend(more.sections);
                        feed.continuation = more.continuation;
                    }
                    if let Some(ui) = &mut self.browse_ui {
                        ui.shelves.extend(new_shelves);
                        ui.has_more = has_more;
                    }
                }
            }
            BackendEvent::Search { epoch, result } if epoch == self.search_epoch => {
                self.search_loading = false;
                self.loading_more = false;
                match result {
                    Ok(page) => {
                        self.index_catalog_items(&page.items);
                        let mut tracks = Vec::new();
                        let mut cards = Vec::new();
                        for item in &page.items {
                            match item {
                                CatalogItem::Song(track) => {
                                    tracks.push(track_to_ui(track, &mut self.artwork));
                                }
                                other => {
                                    cards.push(catalog_item_to_card(other, &mut self.artwork));
                                }
                            }
                        }
                        self.search_pages = if tracks.is_empty() && cards.is_empty() {
                            Vec::new()
                        } else {
                            vec![UiSearchPage { tracks, cards }]
                        };
                        self.search_page = Some(page);
                        self.status = None;
                    }
                    Err(err) => {
                        self.status = Some(format!("Search failed: {err}"));
                    }
                }
            }
            BackendEvent::SearchMore { epoch, result } if epoch == self.search_epoch => {
                self.search_loading = false;
                self.loading_more = false;
                match result {
                    Ok(more) => {
                        self.index_catalog_items(&more.items);
                        let mut tracks = Vec::new();
                        let mut cards = Vec::new();
                        for item in &more.items {
                            match item {
                                CatalogItem::Song(track) => {
                                    tracks.push(track_to_ui(track, &mut self.artwork));
                                }
                                other => {
                                    cards.push(catalog_item_to_card(other, &mut self.artwork));
                                }
                            }
                        }
                        if !tracks.is_empty() || !cards.is_empty() {
                            self.search_pages.push(UiSearchPage { tracks, cards });
                        }
                        if let Some(page) = &mut self.search_page {
                            page.items.extend(more.items);
                            page.continuation = more.continuation;
                        }
                    }
                    Err(err) => {
                        self.status = Some(format!("Could not load more results: {err}"));
                    }
                }
            }
            BackendEvent::Artist { epoch, result } if epoch == self.nav_epoch => {
                self.loading = false;
                match result {
                    Ok(page) => {
                        for track in &page.top_songs {
                            self.index_track(track);
                        }
                        for section in &page.sections {
                            self.index_catalog_items(&section.items);
                        }
                        let starred = self.prefs.is_starred_artist(&page.browse_id);
                        self.artist_ui = Some(artist_to_ui(&page, starred, &mut self.artwork));
                        self.artist_page = Some(page);
                        self.status = None;
                    }
                    Err(err) => {
                        self.status = Some(format!("Artist unavailable: {err}"));
                    }
                }
            }
            BackendEvent::Album { epoch, result } if epoch == self.nav_epoch => {
                self.collection_loading = false;
                match result {
                    Ok(page) => {
                        for track in &page.songs {
                            self.index_track(track);
                        }
                        self.collection_ui = Some(album_to_ui(&page, &mut self.artwork));
                        self.album_page = Some(page);
                        self.status = None;
                    }
                    Err(err) => {
                        self.status = Some(format!("Album unavailable: {err}"));
                    }
                }
            }
            BackendEvent::Playlist { epoch, result } if epoch == self.nav_epoch => {
                self.collection_loading = false;
                match result {
                    Ok(page) => {
                        for track in &page.songs {
                            self.index_track(track);
                        }
                        self.collection_ui = Some(playlist_to_ui(&page, &mut self.artwork));
                        self.playlist_page = Some(page);
                        self.status = None;
                    }
                    Err(err) => {
                        self.status = Some(format!("Playlist unavailable: {err}"));
                    }
                }
            }
            BackendEvent::PlaylistMore { epoch, result } if epoch == self.nav_epoch => {
                self.loading = false;
                self.loading_more = false;
                if let Ok(more) = result {
                    for track in &more.songs {
                        self.index_track(track);
                    }
                    let extra: Vec<UiTrack> = more
                        .songs
                        .iter()
                        .map(|t| track_to_ui(t, &mut self.artwork))
                        .collect();
                    if let Some(page) = &mut self.playlist_page {
                        page.songs.extend(more.songs);
                        page.continuation = more.continuation;
                    }
                    if let Some(ui) = &mut self.collection_ui {
                        ui.tracks.extend(extra);
                    }
                }
            }
            BackendEvent::AccountInfo { result } => match result {
                Ok(info) => {
                    if let Some(session) = &mut self.auth_session {
                        session.account_name = Some(info.name.clone());
                        session.account_email = info.email.clone();
                        session.account_handle = info.handle.clone();
                        session.account_avatar_url = info.avatar_url.clone();
                        if info.data_sync_id.is_some() {
                            session.data_sync_id = info.data_sync_id.clone();
                        }
                        if let Some(url) = session.account_avatar_url.as_deref() {
                            self.artwork.request_thumb(Some(url));
                        }
                        self.backend.set_auth(Some(session.clone()));
                        if !self.ephemeral {
                            let _ = auth_store::save(session);
                        }
                    }
                    self.account_status = Some(format!("Signed in as {}", info.name));
                }
                Err(err) => {
                    self.account_status = Some(format!("Account verification error: {err}"));
                }
            },
            BackendEvent::LibrarySynced(bundle) => {
                self.account_syncing = false;
                if let Some(pl_page) = bundle.playlists {
                    self.index_catalog_items(&pl_page.items);
                    let mut synced_playlists = Vec::new();
                    for item in &pl_page.items {
                        if let CatalogItem::Playlist(pl) = item {
                            synced_playlists.push(playlist_summary_to_ref(pl, &mut self.artwork));
                        }
                    }
                    if !synced_playlists.is_empty() {
                        self.playlists = synced_playlists;
                    }
                }
                if let Some(liked) = bundle.liked {
                    for track in &liked.songs {
                        self.index_track(track);
                    }
                    self.liked_items = liked.songs.iter().map(QueueItem::from_track).collect();
                    for item in &self.liked_items {
                        if !self.prefs.is_liked(&item.id) {
                            self.prefs.toggle_like(&item.id);
                        }
                    }
                    self.liked_tracks = self
                        .liked_items
                        .iter()
                        .map(|item| item.to_ui_track(&mut self.artwork))
                        .collect();
                    self.cancel_pressed_track();
                }
                if let Some(albums) = bundle.albums {
                    self.index_catalog_items(&albums.items);
                    let mut cards = Vec::new();
                    for item in &albums.items {
                        cards.push(catalog_item_to_card(item, &mut self.artwork));
                    }
                    if !cards.is_empty() {
                        self.library_albums = cards;
                    }
                }
                if let Some(artists) = bundle.artists {
                    self.index_catalog_items(&artists.items);
                    let mut cards = Vec::new();
                    for item in &artists.items {
                        cards.push(catalog_item_to_card(item, &mut self.artwork));
                    }
                    if !cards.is_empty() {
                        self.library_artists = cards;
                    }
                }
                if let Some(history) = bundle.history {
                    let mut recent_items = Vec::new();
                    for section in &history.sections {
                        self.index_catalog_items(&section.items);
                        for item in &section.items {
                            if let CatalogItem::Song(track) = item {
                                recent_items.push(QueueItem::from_track(track));
                            }
                        }
                    }
                    if !recent_items.is_empty() {
                        self.latest_recently_played_items = recent_items;
                        if self.recently_played_items.is_empty()
                            || self.route != Route::LibrarySection(LibraryFilter::RecentlyPlayed)
                        {
                            self.refresh_recently_played_view();
                        }
                    }
                }
                self.account_status = Some(String::from("YouTube Music library synced"));
            }
            BackendEvent::PlaylistCreated { title, result } => match result {
                Ok(id) => {
                    self.playlists.insert(
                        0,
                        UiPlaylistRef {
                            id,
                            title: title.clone(),
                            count_text: String::from("0 songs"),
                            image: None,
                        },
                    );
                    self.status = Some(format!("Created playlist {title}"));
                }
                Err(err) => {
                    self.status = Some(format!("Could not create playlist: {err}"));
                }
            },
            BackendEvent::WriteStatus { message } => {
                self.status = Some(message);
            }
            BackendEvent::Related { epoch, result } => self.related_loaded(epoch, result),
            BackendEvent::Comments { epoch, result } => self.comments_loaded(epoch, result),
            BackendEvent::CommentsMore {
                epoch,
                replace,
                parent,
                result,
            } => self.more_comments_loaded(epoch, replace, parent, result),
            BackendEvent::CommentSent {
                epoch,
                parent,
                text,
                result,
            } => self.comment_sent(epoch, parent, text, result),
            BackendEvent::CommentLikeFailed { epoch, id, error } => {
                self.comment_like_failed(epoch, &id, &error);
            }
            BackendEvent::NextQueue {
                request,
                result: Ok(page),
            } if request == self.current => {
                for track in &page.tracks {
                    self.index_track(track);
                }
                if let Some(cur_idx) = self.play_queue.current
                    && let Some(cur_item) = self.play_queue.items.get(cur_idx)
                    && let TrackSource::YouTube { video_id, .. } = &cur_item.source
                {
                    let matched = page
                        .tracks
                        .iter()
                        .find(|t| t.video_id == *video_id)
                        .or_else(|| {
                            (cur_item.artist.is_empty())
                                .then(|| page.tracks.first())
                                .flatten()
                        });
                    if let Some(track) = matched {
                        let enriched = QueueItem::from_track(track);
                        let should_update = cur_item.artist.is_empty()
                            || cur_item.title == "YouTube Music"
                            || cur_item.title == "Loading track..."
                            || cur_item.thumbnail_url.is_none();
                        if should_update {
                            let thumb_url = enriched.thumbnail_url.clone().or_else(|| {
                                Some(format!(
                                    "https://i.ytimg.com/vi/{}/hqdefault.jpg",
                                    enriched.id
                                ))
                            });
                            let mut updated = enriched;
                            updated.thumbnail_url = thumb_url.clone();
                            self.artwork.request_hero(thumb_url.as_deref());
                            self.artwork.request_thumb(thumb_url.as_deref());
                            if updated.to_saved().is_some() {
                                self.record_recent_track(&updated);
                                if self.route != Route::Tab(NavTab::Radio)
                                    || self.radio_cards.is_empty()
                                {
                                    self.rebuild_radio_cards();
                                }
                            }
                            if let Some(transport) = &mut self.transport {
                                transport.metadata_fields(
                                    &updated.title,
                                    (!updated.artist.is_empty()).then_some(updated.artist.as_str()),
                                    (!updated.album.is_empty()).then_some(updated.album.as_str()),
                                    updated
                                        .duration_secs
                                        .map(|s| s.saturating_mul(1_000_000_000)),
                                );
                            }
                            if self.lyrics_ui.is_empty() && !updated.artist.is_empty() {
                                self.lyrics_searches += 1;
                                self.backend.send(BackendJob::Lyrics {
                                    request,
                                    video_id: updated.id.clone(),
                                    title: updated.title.clone(),
                                    artist: updated.artist.clone(),
                                    duration_secs: updated.duration_secs,
                                    lyrics_browse_id: page.lyrics_browse_id.clone(),
                                });
                            }
                            self.play_queue.items[cur_idx] = updated;
                        }
                    }
                }
                if self.prefs.autoplay || self.radio_request == request {
                    self.extend_with_similar(&page.tracks);
                }
            }
            BackendEvent::Autoplay {
                queue,
                result: Ok(page),
            } if queue == self.play_queue.serial => self.extend_with_similar(&page.tracks),
            BackendEvent::Collected { purpose, result } => match result {
                Ok((title, tracks)) => self.apply_collection(purpose, title, tracks),
                Err(error) => self.status = Some(format!("Could not load the songs: {error}")),
            },
            BackendEvent::Download { video_id, update } => self.update_download(video_id, update),
            BackendEvent::RemovedFromPlaylist {
                playlist_id,
                result,
            } => self.removed_from_playlist(&playlist_id, result),
            BackendEvent::Stream {
                request,
                prefetch,
                result,
            } => {
                if !prefetch && request == self.current {
                    match result {
                        Ok(stream) => {
                            let source = backend::stream_source(&self.backend.client(), &stream);
                            self.resolved_stream = Some(stream);
                            self.pending_seek = None;
                            if !self.audio.load_url(
                                request,
                                source,
                                self.prefs.position_ns,
                                self.want_playing,
                            ) {
                                self.loading = false;
                                self.status = Some("Audio worker is busy".into());
                            }
                        }
                        Err(err) => self.recover_current(err),
                    }
                } else if prefetch
                    && self
                        .standby
                        .as_ref()
                        .is_some_and(|next| next.request == request)
                {
                    match result {
                        Ok(stream) => {
                            let source = backend::stream_source(&self.backend.client(), &stream);
                            if !self.audio.prepare_url(
                                self.current,
                                request,
                                source,
                                self.prefs.crossfade_ms,
                            ) {
                                self.retry_standby();
                            }
                        }
                        Err(_) => self.retry_standby(),
                    }
                }
            }
            BackendEvent::Lyrics { request, result } if request == self.current => {
                self.lyrics_searches = self.lyrics_searches.saturating_sub(1);
                if let Some(resolved) = result {
                    self.lyrics = resolved.lyrics;
                    self.lyrics_source = resolved.source;
                    self.show_lyrics();
                }
            }
            _ => {}
        }
    }

    fn system_command(
        &mut self,
        event_loop: &ActiveEventLoop,
        command: souvlaki::MediaControlEvent,
    ) {
        use souvlaki::{MediaControlEvent as Cmd, SeekDirection};
        let snapshot = self.audio.snapshot();
        match command {
            Cmd::Play if !self.wants_to_play() && self.play_queue.current_item().is_some() => {
                self.toggle_play()
            }
            Cmd::Pause if snapshot.playing || self.loading => self.set_playing(false),
            Cmd::Toggle if self.play_queue.current_item().is_some() => self.toggle_play(),
            Cmd::Next => self.activate(UiAction::Next),
            Cmd::Previous => self.activate(UiAction::Previous),
            Cmd::Stop => {
                self.set_playing(false);
                self.seek(0);
            }
            Cmd::Seek(direction) | Cmd::SeekBy(direction, _) => {
                let amount = match command {
                    Cmd::SeekBy(_, duration) => duration.as_nanos().min(u64::MAX as u128) as u64,
                    _ => 5_000_000_000,
                };
                self.seek(match direction {
                    SeekDirection::Forward => snapshot.position_ns.saturating_add(amount),
                    SeekDirection::Backward => snapshot.position_ns.saturating_sub(amount),
                });
            }
            Cmd::SetPosition(position) => {
                self.seek(position.0.as_nanos().min(u64::MAX as u128) as u64)
            }
            Cmd::SetVolume(volume) => self.activate(UiAction::Volume(volume as f32)),
            Cmd::Raise => {
                if let Some(window) = &self.window {
                    window.set_minimized(false);
                    window.focus_window();
                }
            }
            Cmd::Quit => event_loop.exit(),
            _ => {}
        }
    }

    fn release_graphics(&mut self) {
        self.renderer = None;
        self.bootstrap = None;
        self.graphics_epoch = self.graphics_epoch.wrapping_add(1);
        self.graphics_pending = false;
        self.graphics_failed = false;
    }

    fn hide_window(&mut self) {
        self.hidden = true;
        self.video_embed = None;
        self.release_graphics();
    }

    fn begin_graphics(&mut self) {
        if self.graphics_pending || self.graphics_failed {
            return;
        }
        let epoch = self.graphics_epoch;
        let proxy = self.proxy.clone();
        let started = std::thread::Builder::new()
            .name("yt-reflect-driver".into())
            .spawn(move || {
                let instance = GraphicsInstance::default();
                let _ = proxy.send_event(Event::Driver { epoch, instance });
            });
        match started {
            Ok(job) => {
                self.graphics_pending = true;
                self.graphics_jobs.retain(|job| !job.is_finished());
                self.graphics_jobs.push(job);
            }
            Err(error) => {
                self.graphics_failed = true;
                self.status = Some(format!("Software graphics - {error}"));
            }
        }
    }

    fn prepare_graphics(&mut self, epoch: u64, instance: GraphicsInstance) {
        let Some(window) = self.window.as_ref().cloned() else {
            return;
        };
        let proxy = self.proxy.clone();
        let start = instance.capture(&window).and_then(|target| {
            let sender = proxy.clone();
            std::thread::Builder::new()
                .name("yt-reflect-gpu".into())
                .spawn(move || {
                    let renderer = Box::new(Renderer::new(window, target));
                    let _ = sender.send_event(Event::Graphics { epoch, renderer });
                })
                .map_err(|error| error.to_string())
        });
        match start {
            Ok(job) => {
                self.graphics_jobs.retain(|job| !job.is_finished());
                self.graphics_jobs.push(job);
            }
            Err(error) => {
                let _ = proxy.send_event(Event::Graphics {
                    epoch,
                    renderer: Box::new(Err(error)),
                });
            }
        }
    }

    fn lyrics_missing(&self) -> bool {
        self.loaded && !self.loading && self.lyrics_searches == 0 && self.lyrics_ui.is_empty()
    }

    /// Takes away the message at the bottom once there was time to read it. Says when to look again.
    fn expire_status(&mut self, now: Instant) -> Option<Instant> {
        let Some(status) = &self.status else {
            self.status_shown = None;
            return None;
        };
        let since = match &self.status_shown {
            Some((shown, since)) if shown == status => *since,
            _ => {
                self.status_shown = Some((status.clone(), now));
                now
            }
        };
        let until = since + status_time(status);
        if now < until {
            return Some(until);
        }
        self.status = None;
        self.status_shown = None;
        self.redraw();
        None
    }

    /// Lyrics are part of the page instead of being in the drawer.
    fn shows_live_lyrics(&self) -> bool {
        self.route == Route::NowPlaying
            && (self.now_playing_mode == NowPlayingMode::Lyrics
                || self.now_playing_mode == NowPlayingMode::Song
                    && self.prefs.player_config.layout == PlayerLayout::AppleMusic)
    }

    /// Follows the music fast when it gets louder and slowly when it fades.
    fn update_levels(&mut self, dt: f32, playing: bool) -> bool {
        let shown = !self.hidden
            && self.route == Route::NowPlaying
            && self.now_playing_mode == NowPlayingMode::Song
            && self.prefs.player_config.layout.shows_spectrum();
        let targets = if shown && playing {
            self.audio.spectrum()
        } else {
            [0.0; SPECTRUM_BANDS]
        };
        let mut moving = false;
        for (level, target) in self.levels.iter_mut().zip(targets) {
            let speed = if target > *level { 28.0 } else { 8.0 };
            *level += (target - *level) * (1.0 - (-dt * speed).exp());
            if *level < 0.002 && target == 0.0 {
                *level = 0.0;
            }
            moving |= *level != target;
        }
        shown && moving
    }

    fn is_live_track(&self) -> bool {
        self.resolved_stream
            .as_ref()
            .is_some_and(|stream| stream.mime_type == "application/vnd.apple.mpegurl")
    }

    fn track_duration(&self, snapshot: Snapshot) -> Option<u64> {
        if self.is_live_track() {
            return None;
        }
        snapshot
            .duration_ns
            .filter(|&duration| snapshot.request == self.current && duration > 0)
            .or_else(|| {
                self.resolved_stream
                    .as_ref()?
                    .duration_ms
                    .filter(|&ms| ms > 0)
                    .map(|ms| ms.saturating_mul(1_000_000))
            })
            .or_else(|| {
                self.play_queue
                    .current_item()?
                    .duration_secs
                    .filter(|&secs| secs > 0)
                    .map(|secs| secs.saturating_mul(1_000_000_000))
            })
    }

    fn build_ui_state(&mut self) -> UiViewState<'_> {
        let snapshot = if self.loaded {
            self.audio.snapshot()
        } else {
            Snapshot::default()
        };
        let current_item = self.play_queue.current_item().cloned();
        let has_track = current_item.is_some();

        let (title, artist, album, artist_id, image, liked) = if let Some(item) = &current_item {
            let title = self
                .metadata
                .as_ref()
                .and_then(|m| m.title.clone())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| item.title.clone());
            let artist = self
                .metadata
                .as_ref()
                .and_then(|m| m.artist.clone())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| item.artist.clone());
            let album = self
                .metadata
                .as_ref()
                .and_then(|m| m.album.clone())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| item.album.clone());
            let img = self.artwork.request_thumb(item.thumbnail_url.as_deref());
            let liked = self.prefs.is_liked(&item.id);
            (title, artist, album, item.artist_id.clone(), img, liked)
        } else {
            (
                String::new(),
                String::new(),
                String::new(),
                None,
                None,
                false,
            )
        };

        let mut codec_badge = snapshot.format_badge();
        if codec_badge.is_empty()
            && let Some(stream) = &self.resolved_stream
        {
            codec_badge = stream.badge_text();
        }

        let disliked = current_item
            .as_ref()
            .is_some_and(|item| self.prefs.is_disliked(&item.id));
        let next_track = if self.route == Route::NowPlaying {
            self.play_queue
                .next(false)
                .filter(|&next| Some(next) != self.play_queue.current)
                .and_then(|next| self.play_queue.items.get(next))
                .map(|item| item.to_ui_track(&mut self.artwork))
        } else {
            None
        };
        let playback = UiPlayback {
            id: current_item
                .as_ref()
                .map(|item| item.id.clone())
                .unwrap_or_default(),
            title,
            artist,
            album,
            artist_id,
            image,
            // Do not flicker to paused while the next song opens.
            playing: if self.loading {
                self.want_playing
            } else {
                snapshot.playing
            },
            buffering: self.loading || snapshot.buffering,
            position_ns: if self.loaded && self.pending_seek.is_none() {
                snapshot.position_ns
            } else {
                self.prefs.position_ns
            },
            duration_ns: self.track_duration(snapshot).unwrap_or(0),
            live: self.is_live_track(),
            volume: self.prefs.volume,
            muted: self.audio.is_muted(),
            liked,
            disliked,
            buffered: snapshot.buffered,
            repeat_mode: self.play_queue.repeat_mode_u8(),
            codec_badge,
            mode: self.now_playing_mode,
            has_track,
        };

        let shown_route = if self.route == Route::Settings {
            self.settings_over
        } else {
            self.route
        };
        let library_tracks = if matches!(
            shown_route,
            Route::Tab(NavTab::Library) | Route::LibrarySection(_)
        ) {
            let items = if shown_route == Route::LibrarySection(LibraryFilter::Downloaded) {
                self.downloaded_items()
            } else {
                self.local_library_items()
            };
            items
                .into_iter()
                .map(|item| item.to_ui_track(&mut self.artwork))
                .collect()
        } else {
            Vec::new()
        };
        let queue = if self.drawer == DrawerTab::Queue
            || (self.drawer_visible == DrawerTab::Queue && self.anim.drawer_open.value > 0.01)
        {
            self.play_queue
                .items
                .iter()
                .map(|item| item.to_ui_track(&mut self.artwork))
                .collect()
        } else {
            Vec::new()
        };

        let preset_index = EqualizerPreset::ALL
            .iter()
            .position(|&p| p == self.prefs.equalizer)
            .unwrap_or(0);
        let atmos_mode_index = DolbyAtmosMode::ALL
            .iter()
            .position(|&m| m == self.prefs.dolby_atmos_mode)
            .unwrap_or(0);
        let eq = UiEqState {
            enabled: self.prefs.eq_enabled,
            preset_index,
            preset_labels: EqualizerPreset::ALL
                .iter()
                .map(|p| p.label().to_owned())
                .collect(),
            gains: self.prefs.eq_gains,
            crossfade_ms: self.prefs.crossfade_ms,
            normalization_enabled: self.prefs.audio_normalization,
            dolby_atmos_enabled: self.prefs.dolby_atmos,
            dolby_atmos_mode_index: atmos_mode_index,
            dolby_atmos_mode_labels: DolbyAtmosMode::ALL
                .iter()
                .map(|m| m.label().to_owned())
                .collect(),
            output_devices: self.output_devices.clone(),
            selected_output_device: self.prefs.audio_output_device.clone(),
        };

        let discord_status = match self.discord_rpc.status() {
            discord::DiscordRpcStatus::Disabled => "Rich Presence: Disabled",
            discord::DiscordRpcStatus::Disconnected => "Rich Presence: Waiting for Discord",
            discord::DiscordRpcStatus::Connected => "Rich Presence: Connected to Discord",
        };
        let discord = UiDiscordState {
            rpc_enabled: self.prefs.discord_rpc_enabled,
            rpc_status: String::from(discord_status),
            mute_on_stream: self.prefs.discord_mute_on_stream,
            stream_detected: self.discord_stream.is_streaming(),
        };

        let preview_seek = match &self.pressed {
            Some(UiAction::Seek(value)) => Some(*value),
            _ => None,
        };

        let account = if let Some(session) = &self.auth_session {
            UiAccountState {
                signed_in: true,
                signing_in: self.login_window.is_some(),
                syncing: self.account_syncing,
                name: session
                    .account_name
                    .clone()
                    .unwrap_or_else(|| String::from("Google Account")),
                email: session.account_email.clone().unwrap_or_default(),
                handle: session.account_handle.clone().unwrap_or_default(),
                avatar: self
                    .artwork
                    .request_thumb(session.account_avatar_url.as_deref()),
                status: self.account_status.clone(),
            }
        } else {
            UiAccountState {
                signed_in: false,
                signing_in: self.login_window.is_some() || self.pending_google_signin,
                syncing: false,
                name: String::new(),
                email: String::new(),
                handle: String::new(),
                avatar: None,
                status: self.account_status.clone(),
            }
        };

        let has_more = match self.route {
            Route::Tab(NavTab::Home) => self
                .home_feed
                .as_ref()
                .is_some_and(|f| f.continuation.is_some()),
            Route::Tab(NavTab::Search) => self
                .search_page
                .as_ref()
                .is_some_and(|p| p.continuation.is_some()),
            Route::Browse => self
                .browse_feed
                .as_ref()
                .is_some_and(|f| f.continuation.is_some()),
            Route::Playlist => self
                .playlist_page
                .as_ref()
                .is_some_and(|p| p.continuation.is_some()),
            _ => false,
        };

        UiViewState {
            route: self.route,
            active_tab: self.active_tab,
            drawer: self.drawer,
            drawer_visible: self.drawer_visible,
            settings_tab: self.settings_tab,
            sidebar_collapsed: self.prefs.sidebar_collapsed,
            can_go_back: !self.back_stack.is_empty(),
            can_go_forward: !self.forward_stack.is_empty(),
            greeting: String::from(library::greeting()),
            show_ytm_banner: self.prefs.show_ytm_banner && !account.signed_in,
            home_chips: &self.home_chips,
            active_home_chip: self.active_home_chip,
            home_opacity: self.home_opacity,
            home_loading: self.home_loading || self.home_pending.is_some(),
            collection_opacity: self.collection_opacity,
            collection_loading: self.collection_loading,
            dock_opacity: self.dock_opacity,
            home_shelves: &self.home_shelves,
            speed_dial: &self.speed_dial,
            playlists: &self.playlists,
            radio_cards: &self.radio_cards,
            explore_shelves: &self.explore_shelves,
            explore_moods: &self.explore_moods,
            library_filter: self.library_filter,
            library_tracks,
            library_artists: &self.library_artists,
            library_albums: &self.library_albums,
            liked_tracks: &self.liked_tracks,
            recently_played_tracks: &self.recently_played_tracks,
            liked_count: self.liked_tracks.len().max(self.prefs.liked_ids.len()),
            downloaded_count: self.prefs.downloads.len() + self.prefs.queue.paths().len(),
            search_query: self.search_query.clone(),
            search_focused: self.search_focused,
            search_filter: self.search_filter,
            search_pages: &self.search_pages,
            search_loading: self.search_loading,
            artist: self.artist_ui.as_ref(),
            collection: self.collection_ui.as_ref(),
            browse: self.browse_ui.as_ref(),
            account,
            new_playlist_open: self.new_playlist_open,
            new_playlist_name: self.new_playlist_name.clone(),
            playlist_picker_track_id: self.playlist_picker_track_id.clone(),
            has_more,
            loading_more: self.loading_more,
            queue,
            queue_index: self.play_queue.current,
            lyrics: &self.lyrics_ui,
            playback,
            eq,
            discord,
            context_menu: self.context_menu.clone(),
            glass_config: self.prefs.glass_config,
            background_config: self.prefs.background_config,
            has_custom_background: self.custom_background.is_some()
                || self.prefs.custom_bg_path.is_some(),
            background_video: self.wallpaper_player.is_some(),
            debug_terminal_open: self.diagnostics.is_open(),
            player_config: self.prefs.player_config,
            lyrics_config: self.prefs.lyrics_config,
            keyboard_shortcuts_enabled: self.prefs.keyboard_shortcuts_enabled,
            toggle_positions: Some(&self.toggle_positions),
            audio_quality: self.prefs.audio_quality,
            quality_menu_open: self.quality_menu_open,
            anim: self.anim,
            shuffle: self.play_queue.shuffled(),
            scroll_y: self.scroll_y,
            drawer_scroll_y: self.drawer_scroll_y,
            hover: self.hover.clone(),
            cursor: self.cursor,
            preview_seek,
            status: self.status.clone(),
            loading: self.loading,
            downloads: Some(&self.download_states),
            next_track,
            levels: &self.levels,
            layout_menu_open: self.layout_menu_open,
            sleep_label: self.sleep.label(Instant::now()),
            autoplay: self.prefs.autoplay,
            hide_recommended_albums: self.prefs.hide_recommended_albums,
            hidden_count: self.prefs.hidden.len(),
            max_fps: self.prefs.max_fps,
            sidebar_scroll_y: self.sidebar_spring.value.max(0.0),
            settings_nav_scroll_y: self.settings_nav_spring.value.max(0.0),
            settings_query: self.settings_query.clone(),
            settings_search_focused: self.settings_search_focused,
            settings_over: self.settings_over,
            settings_over_scroll_y: self.settings_over_scroll_y,
            comments: Some(&self.comments.ui),
            related: Some(&self.related.ui),
            sleep: self.sleep_choice(),
            lyrics_source: self.lyrics_source.clone(),
            lyrics_offset_ms: self.lyrics_offset(),
            lyrics_missing: self.lyrics_missing(),
            shelf_pages: Some(&self.shelf_pages),
        }
    }

    fn render(&mut self, event_loop: &ActiveEventLoop) {
        let Some(window) = self.window.as_ref().cloned() else {
            return;
        };
        if self.hidden {
            return;
        }
        let size = window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        let logical = size.to_logical::<f32>(window.scale_factor());
        let mut scene = std::mem::take(&mut self.scene);
        let mut hits = std::mem::take(&mut self.hits);
        let compose_start = Instant::now();
        let ui_state = self.build_ui_state();
        let metrics = compose_ui(
            &mut scene,
            &mut hits,
            logical.width,
            logical.height,
            &ui_state,
        );
        let compose_us = compose_start.elapsed().as_micros() as u64;
        self.scene = scene;
        self.hits = hits;
        self.max_scroll_y = metrics.max_scroll_y;
        self.max_drawer_scroll_y = metrics.max_drawer_scroll_y;
        self.max_side_scroll_y = metrics.max_side_scroll_y;
        self.side_rect = metrics.side_rect;
        self.drawer_rect = metrics.drawer_rect;
        if self.anim.hover_alpha.target > 0.5 {
            let synced = hover_target_at(&self.hits, self.cursor[0], self.cursor[1])
                .map(|(b, r)| (b.x, b.y, b.w, b.h, r));
            self.anim.set_hover_target(synced);
        }
        let current_vid = self
            .play_queue
            .current_item()
            .and_then(|item| match &item.source {
                TrackSource::YouTube { video_id, .. } => Some(video_id.as_str()),
                TrackSource::Local(_) => None,
            });
        let active_video_rect = if self.context_menu.is_none()
            && !self.quality_menu_open
            && !self.layout_menu_open
            && self.playlist_picker_track_id.is_none()
        {
            metrics.video_rect
        } else {
            None
        };
        let start_secs = self.audio.snapshot().position_ns / 1_000_000_000;
        if self.prefs.player_config.video_enabled
            && let Some(video_id) = current_vid
            && metrics.video_rect.is_some()
            && self.renderer.is_some()
        {
            let proxy = self.proxy.clone();
            video_embed::VideoEmbed::sync(
                &mut self.video_embed,
                &window,
                video_id,
                active_video_rect,
                start_secs,
                move || {
                    let _ = proxy.send_event(Event::VideoReady);
                },
            );
        } else {
            self.video_embed = None;
        }

        let refresh_rate = self.refresh_rate();
        let Some(renderer) = self.renderer.as_mut() else {
            if self.bootstrap.is_none() {
                self.bootstrap = Bootstrap::new(Arc::clone(&window)).ok();
            }
            if let Some(bootstrap) = &mut self.bootstrap
                && bootstrap.draw(&self.scene).is_ok()
                && !self.first_frame
            {
                self.first_frame = true;
                #[cfg(feature = "memory-profile")]
                memory_profile::frame_startup("bootstrap");
                if self.smoke {
                    println!(
                        "First {APP_NAME} interactive frame submitted in {} ms",
                        self.started.elapsed().as_millis()
                    );
                }
            }
            self.begin_graphics();
            return;
        };
        let upload_start = Instant::now();
        let uploaded = self
            .artwork
            .flush_uploads(renderer, 2, Duration::from_micros(1500));
        if uploaded > 0 {
            self.mood_bench
                .record_gpu_upload(upload_start.elapsed().as_micros() as u64, uploaded);
        }
        let unlocked = f64::from(self.prefs.max_fps) > refresh_rate + 1.0;
        renderer.set_unlocked(unlocked);
        let drawing = Instant::now();
        let draw_result = renderer.draw(&self.scene);
        let draw_duration = drawing.elapsed();
        self.mood_bench
            .finish_frame(compose_us, draw_duration.as_micros() as u64);
        self.artwork.ensure_visible(renderer.missing_images());
        match draw_result {
            DrawResult::Presented => {
                self.diagnostics.frame();
                #[cfg(feature = "memory-profile")]
                {
                    let (bytes, count) = self.artwork.profile_bytes();
                    memory_profile::frame(draw_duration, bytes, count);
                    if memory_profile::details_due() {
                        let snapshot = self.audio.snapshot();
                        eprintln!(
                            "state,{:?},{:?},{},{},{},{},{}",
                            self.route,
                            self.now_playing_mode,
                            self.auth_session.is_some(),
                            self.home_shelves.len(),
                            self.lyrics_ui.len(),
                            snapshot.playing,
                            snapshot.position_ns,
                        );
                        if let Some(report) = renderer.memory_report() {
                            eprintln!(
                                "wgpu,{},{},{},{}",
                                report.total_allocated_bytes,
                                report.total_reserved_bytes,
                                report.blocks.len(),
                                report.allocations.len(),
                            );
                            for allocation in report.allocations {
                                if allocation.size >= 1024 * 1024 {
                                    eprintln!(
                                        "gpu_resource,{},{}",
                                        allocation.size, allocation.name
                                    );
                                }
                            }
                        }
                    }
                }
                self.first_frame = true;
                if self.smoke {
                    println!(
                        "First {APP_NAME} WGPU frame submitted in {} ms",
                        self.started.elapsed().as_millis()
                    );
                    self.smoke_result = Some(Ok(()));
                    event_loop.exit();
                }
            }
            DrawResult::Deferred => self.redraw(),
            DrawResult::Hidden => {
                if self.smoke {
                    self.redraw();
                }
            }
            DrawResult::SurfaceLost => {
                diagnostics::record(format_args!("Graphics surface lost, reinitializing"));
                self.release_graphics();
                self.redraw();
            }
        }
    }
}

impl ApplicationHandler<Event> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            self.hidden = false;
            self.redraw();
            return;
        }
        let logo = yt_reflect_ui::app_logo().rgba;
        let (width, height) = logo.dimensions();
        let icon = winit::window::Icon::from_rgba(logo.into_raw(), width, height).ok();
        let attrs = Window::default_attributes()
            .with_title(APP_NAME)
            .with_window_icon(icon)
            .with_inner_size(LogicalSize::new(1280, 820))
            .with_min_inner_size(LogicalSize::new(820, 560));
        match event_loop.create_window(attrs) {
            Ok(window) => {
                self.window = Some(Arc::new(window));
                if self.tray.is_none() && !self.smoke && !self.mood_bench.active {
                    let proxy = self.proxy.clone();
                    self.tray = tray::SystemTray::spawn(move |action| {
                        let _ = proxy.send_event(Event::Tray(action));
                    });
                }
                self.redraw();
            }
            Err(error) => {
                self.smoke_result = Some(Err(error.to_string()));
                event_loop.exit();
            }
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        self.hide_window();
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: Event) {
        match event {
            Event::System(command) => self.system_command(event_loop, command),
            Event::Backend(be) => self.handle_backend_event(*be),
            Event::VideoReady => {}
            Event::Artwork(loaded) => {
                let high_res = loaded.high_res;
                let upload_start = Instant::now();
                let had_renderer = self.renderer.is_some();
                if self.artwork.insert(loaded, self.renderer.as_mut()) {
                    if high_res && had_renderer {
                        self.mood_bench
                            .record_gpu_upload(upload_start.elapsed().as_micros() as u64, 1);
                    }
                    self.redraw();
                }
            }
            Event::Driver { epoch, instance } if epoch == self.graphics_epoch && !self.hidden => {
                self.prepare_graphics(epoch, instance)
            }
            Event::Graphics { epoch, renderer } if epoch == self.graphics_epoch && !self.hidden => {
                self.graphics_pending = false;
                match *renderer {
                    Ok(mut renderer) => {
                        self.bootstrap = None;
                        if let Some(window) = &self.window {
                            let size = window.inner_size();
                            renderer.resize(size.width, size.height);
                        }
                        if let Some(item) = self.play_queue.current_item().cloned()
                            && matches!(item.source, TrackSource::YouTube { .. })
                        {
                            self.artwork.request_hero(item.thumbnail_url.as_deref());
                            self.artwork.request_thumb(item.thumbnail_url.as_deref());
                        }
                        self.artwork.sync_renderer(&mut renderer, &self.scene);
                        if let Some(bg) = &self.custom_background {
                            renderer.set_background_image(Some(bg));
                        }
                        diagnostics::record(format_args!("GPU renderer ready"));
                        self.renderer = Some(renderer);
                    }
                    Err(error) => {
                        if self.smoke || self.bootstrap.is_none() {
                            self.smoke_result = Some(Err(error));
                            event_loop.exit();
                        } else {
                            self.graphics_failed = true;
                            self.status = Some(format!("Software graphics - {error}"));
                        }
                    }
                }
            }
            Event::Audio(yt_reflect_audio::Event::Loaded { request, info })
                if request == self.current =>
            {
                diagnostics::record(format_args!(
                    "Audio ready for request {request}, codec {:?}, rate {}, duration {:?} ns",
                    info.codec, info.sample_rate, info.duration_ns
                ));
                self.accept_track(request, info);
            }
            Event::Audio(yt_reflect_audio::Event::Prepared { request, info }) => {
                if let Some(next) = &mut self.standby
                    && next.request == request
                {
                    next.info = Some(info);
                }
            }
            Event::Audio(yt_reflect_audio::Event::Failed { request, message })
                if request == self.current =>
            {
                diagnostics::record(format_args!(
                    "Audio failed for request {request}: {message}"
                ));
                self.recover_current(message);
            }
            Event::Audio(yt_reflect_audio::Event::Failed { request, .. })
                if self
                    .standby
                    .as_ref()
                    .is_some_and(|next| next.request == request) =>
            {
                self.retry_standby();
            }
            Event::LocalMedia {
                request,
                lyrics,
                artwork,
            } if request == self.current => {
                self.lyrics = lyrics;
                self.lyrics_source = String::from("This file");
                self.show_lyrics();
                self.artwork.set_local_hero(artwork, self.renderer.as_mut());
            }
            Event::Picked(paths) => {
                self.picker_open = false;
                self.add_local_paths(paths, true);
            }
            Event::Tray(tray::TrayAction::Show) => {
                if let Some(window) = &self.window {
                    window.set_visible(true);
                    window.set_minimized(false);
                    window.focus_window();
                    self.hidden = false;
                    self.redraw();
                }
            }
            Event::Tray(tray::TrayAction::PlayPause) => {
                self.activate(UiAction::TogglePlay);
                let snap = self.audio.snapshot();
                self.sync_discord_and_tray(&snap);
            }
            Event::Tray(tray::TrayAction::Next) => {
                self.activate(UiAction::Next);
                let snap = self.audio.snapshot();
                self.sync_discord_and_tray(&snap);
            }
            Event::Tray(tray::TrayAction::Previous) => {
                self.activate(UiAction::Previous);
                let snap = self.audio.snapshot();
                self.sync_discord_and_tray(&snap);
            }
            Event::Tray(tray::TrayAction::Exit) => {
                self.tray = None;
                event_loop.exit();
                return;
            }
            Event::DiscordStreamChanged(active) => {
                if self.prefs.discord_mute_on_stream {
                    self.audio.set_stream_muted(active);
                    self.redraw();
                }
            }
            Event::PickedWallpaper(picked) => {
                self.picker_open = false;
                if let Some((path, quality)) = picked {
                    self.import_wallpaper(path, quality);
                }
            }
            Event::WallpaperReady(id, task, result) => {
                if id != self.wallpaper_id {
                    if let Ok(asset) = result {
                        if task != WallpaperTask::Startup {
                            self.remove_managed_wallpaper(&asset.path);
                        }
                        if task == WallpaperTask::Import
                            && let Some(orig) = asset.original
                        {
                            self.remove_managed_wallpaper(&orig);
                        }
                    }
                    return;
                }
                match result {
                    Ok(asset) => {
                        self.wallpaper_player = asset.video;
                        self.show_wallpaper(asset.first);
                        diagnostics::record(format_args!(
                            "Background ready, video={}",
                            self.wallpaper_player.is_some()
                        ));
                        match task {
                            WallpaperTask::Import => {
                                let old_path = self.prefs.custom_bg_path.replace(asset.path);
                                let old_orig = std::mem::replace(
                                    &mut self.prefs.custom_bg_original,
                                    asset.original,
                                );
                                self.prefs.custom_bg_fps = asset.fps;
                                self.prefs.background_config.video_quality = asset.quality;
                                self.prefs.background_config.mode = AppBackgroundMode::CustomImage;
                                self.status = Some("Custom background applied".into());
                                self.save_background(&[old_path, old_orig]);
                            }
                            WallpaperTask::SwitchQuality => {
                                let old_path = self.prefs.custom_bg_path.replace(asset.path);
                                self.prefs.custom_bg_fps = asset.fps;
                                self.prefs.background_config.video_quality = asset.quality;
                                self.status =
                                    Some(format!("Background quality: {}", asset.quality.label()));
                                self.save_background(&[old_path]);
                            }
                            WallpaperTask::Startup => {}
                        }
                    }
                    Err(e) => {
                        diagnostics::record(format_args!("Background could not be loaded"));
                        let prefix = if task == WallpaperTask::SwitchQuality {
                            "Could not change background quality"
                        } else {
                            "Could not load background"
                        };
                        self.status = Some(format!("{prefix} ({e})"));
                    }
                }
            }
            Event::WallpaperFrame(id, frame) => {
                if let Some(player) = &mut self.wallpaper_player
                    && id == player.id
                {
                    player.pending = false;
                    match frame {
                        Ok(art) => self.show_wallpaper(art),
                        Err(e) => {
                            self.wallpaper_player = None;
                            self.status = Some(e.to_string());
                        }
                    }
                }
            }
            _ => {}
        }
        self.redraw();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if google_auth::matches_window(&self.login_window, id) {
            if matches!(event, WindowEvent::CloseRequested) {
                self.login_window = None;
                self.account_status = Some(String::from("Google Sign-In cancelled"));
                self.redraw();
            }
            return;
        }
        let Some(window) = self
            .window
            .as_ref()
            .filter(|window| window.id() == id)
            .cloned()
        else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => {
                if self.tray.is_some() && !self.smoke && !self.mood_bench.active {
                    window.set_visible(false);
                    self.hide_window();
                } else {
                    event_loop.exit();
                }
            }
            WindowEvent::RedrawRequested => self.render(event_loop),
            WindowEvent::Resized(size) => {
                if size.width == 0 || size.height == 0 || window.is_minimized() == Some(true) {
                    self.hide_window();
                } else {
                    self.hidden = false;
                    if let Some(renderer) = &mut self.renderer {
                        renderer.resize(size.width, size.height);
                    }
                    window.request_redraw();
                }
            }
            WindowEvent::Occluded(hidden) => {
                if hidden {
                    self.hide_window();
                } else {
                    self.hidden = false;
                }
                self.redraw();
            }
            WindowEvent::Focused(true) if window.is_minimized() == Some(false) => {
                self.hidden = false;
                self.redraw();
            }
            WindowEvent::ScaleFactorChanged { .. } => self.redraw(),
            WindowEvent::DroppedFile(path) => self.add_local_paths(vec![path], false),
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers,
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                self.key(&event.logical_key, event.text.as_deref(), event.repeat)
            }
            WindowEvent::CursorMoved { position, .. } => {
                let scale = self
                    .renderer
                    .as_ref()
                    .map_or(window.scale_factor(), |r| f64::from(r.scale_factor()));
                let coord = position.to_logical::<f32>(scale);
                self.cursor = [coord.x, coord.y];
                let hover_target = hover_target_at(&self.hits, coord.x, coord.y)
                    .map(|(b, r)| (b.x, b.y, b.w, b.h, r));
                self.anim.set_hover_target(hover_target);
                if let Some((bounds, template)) = self.drag_slider.clone() {
                    let frac = if matches!(template, UiAction::Volume(_)) {
                        volume_fraction(bounds, coord.x)
                    } else {
                        ((coord.x - bounds.x) / bounds.w.max(1.0)).clamp(0.0, 1.0)
                    };
                    let action = slider_action_with_fraction(&template, frac);
                    self.pressed = Some(action.clone());
                    if !matches!(action, UiAction::Seek(_)) {
                        self.activate(action);
                    } else {
                        self.redraw();
                    }
                }
                let target = hit_at(&self.hits, coord.x, coord.y);
                if self.hover != target {
                    self.hover = target;
                    self.redraw();
                }
            }
            WindowEvent::CursorLeft { .. } => {
                self.hover = None;
                self.anim.set_hover_target(None);
                self.redraw();
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            } => {
                let target = hit_at(&self.hits, self.cursor[0], self.cursor[1]);
                match target.and_then(|target| self.menu_for(&target)) {
                    Some(menu) => self.activate(menu),
                    None => self.context_menu = None,
                }
                self.redraw();
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                let matched_hit = self
                    .hits
                    .iter()
                    .rev()
                    .find(|h| h.bounds.contains(self.cursor[0], self.cursor[1]))
                    .cloned();
                let target = hit_at(&self.hits, self.cursor[0], self.cursor[1]);
                if state == ElementState::Pressed {
                    if !matches!(
                        target,
                        Some(UiAction::SetPlayerLayout(_) | UiAction::ToggleLayoutMenu)
                    ) {
                        self.layout_menu_open = false;
                    }
                    if !matches!(target, Some(UiAction::FocusSearch)) {
                        self.search_focused = false;
                    }
                    if !matches!(
                        target,
                        Some(UiAction::FocusSettingsSearch | UiAction::ClearSettingsSearch)
                    ) {
                        self.settings_search_focused = false;
                    }
                    if !matches!(
                        target,
                        Some(
                            UiAction::FocusComment
                                | UiAction::SubmitComment
                                | UiAction::ReplyToComment(_)
                        )
                    ) {
                        self.comments.ui.focused = false;
                    }
                    if let Some(hit) = matched_hit
                        && is_slider_action(&hit.action)
                    {
                        let frac = if matches!(hit.action, UiAction::Volume(_)) {
                            volume_fraction(hit.bounds, self.cursor[0])
                        } else {
                            ((self.cursor[0] - hit.bounds.x) / hit.bounds.w.max(1.0))
                                .clamp(0.0, 1.0)
                        };
                        let action = slider_action_with_fraction(&hit.action, frac);
                        self.drag_slider = Some((hit.bounds, hit.action));
                        self.pressed = Some(action.clone());
                        if !matches!(action, UiAction::Seek(_)) {
                            self.activate(action);
                        }
                    } else {
                        self.drag_slider = None;
                        self.pressed = target;
                    }
                } else {
                    if matches!(
                        self.drag_slider,
                        Some((_, UiAction::SetBackgroundParam(..)))
                    ) {
                        self.save_background(&[]);
                    }
                    let was_slider = self.drag_slider.take().is_some();
                    if let Some(pressed) = self.pressed.take() {
                        if was_slider {
                            if let UiAction::Seek(_) = pressed {
                                self.activate(pressed);
                            }
                        } else if let Some(now) = target
                            && same_target(&pressed, &now)
                        {
                            self.activate(now);
                        }
                    }
                }
                self.redraw();
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let over_volume = self
                    .hits
                    .iter()
                    .rev()
                    .find(|h| h.bounds.contains(self.cursor[0], self.cursor[1]))
                    .is_some_and(|h| {
                        matches!(h.action, UiAction::Volume(_) | UiAction::ToggleMute)
                    });
                if over_volume {
                    let raw_y = match delta {
                        MouseScrollDelta::LineDelta(_, y) => y,
                        MouseScrollDelta::PixelDelta(p) => (p.y as f32) / 30.0,
                    };
                    if raw_y.abs() > 0.001 {
                        let step = if raw_y > 0.0 { 0.05 } else { -0.05 };
                        let next = (self.prefs.volume + step).clamp(0.0, 1.0);
                        self.activate(UiAction::Volume(next));
                    }
                    return;
                }
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => -y * 72.0,
                    MouseScrollDelta::PixelDelta(p) => -(p.y as f32) * 1.25,
                };
                let inside = |rect: Option<Rect>| {
                    rect.is_some_and(|rect| rect.contains(self.cursor[0], self.cursor[1]))
                };
                let over_drawer = if self.drawer == DrawerTab::None {
                    self.shows_live_lyrics()
                } else {
                    inside(self.drawer_rect)
                };
                if inside(self.side_rect) {
                    let limit = self.max_side_scroll_y.max(0.0);
                    let spring = self.side_spring();
                    spring.set_target((spring.target + dy).clamp(0.0, limit));
                } else if over_drawer {
                    let next_target = (self.drawer_scroll_spring.target + dy)
                        .clamp(0.0, self.max_drawer_scroll_y.max(0.0));
                    self.drawer_scroll_spring.set_target(next_target);
                } else {
                    let next_target =
                        (self.scroll_spring.target + dy).clamp(0.0, self.max_scroll_y.max(0.0));
                    self.scroll_spring.set_target(next_target);
                    if self.max_scroll_y > 0.0 && next_target >= self.max_scroll_y - 360.0 {
                        self.trigger_load_more();
                    }
                }
                self.redraw();
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.pending_google_signin {
            self.pending_google_signin = false;
            if self.login_window.is_none() {
                match google_auth::open_login_window(event_loop) {
                    Ok(win) => {
                        self.login_window = Some(win);
                        self.account_status =
                            Some(String::from("Complete Google Sign-In in the popup window"));
                    }
                    Err(msg) => {
                        self.account_status = Some(msg.clone());
                        self.status = Some(msg);
                    }
                }
                self.redraw();
            }
        }
        if let Some(session) = google_auth::poll_login(&self.login_window) {
            self.login_window = None;
            self.apply_auth_session(session, true);
            self.redraw();
        }
        if !self.hidden
            && self
                .window
                .as_ref()
                .is_some_and(|window| window.is_minimized() == Some(true))
        {
            self.hide_window();
        }
        self.pump();
        if self.smoke && self.started.elapsed() > Duration::from_secs(12) {
            self.smoke_result = Some(Err(
                "No frame presented within the smoke test deadline".into()
            ));
            event_loop.exit();
            return;
        }
        if self.mood_bench.active {
            if self.mood_bench.started_at.is_none() {
                if self.renderer.is_some()
                    && !self.home_chips.is_empty()
                    && !self.home_loading
                    && self.home_pending.is_none()
                {
                    self.mood_bench.init_steps(&self.home_chips);
                } else if self.started.elapsed() > Duration::from_secs(20) {
                    self.smoke_result =
                        Some(Err("Mood bench timed out waiting for Home chips".into()));
                    event_loop.exit();
                    return;
                }
            } else if let Some(next_at) = self.mood_bench.next_step_at
                && Instant::now() >= next_at
            {
                if self.mood_bench.step_index < self.mood_bench.steps.len() {
                    let (chip, _label, wait_ms) = self.mood_bench.steps[self.mood_bench.step_index];
                    self.mood_bench.step_index += 1;
                    self.mood_bench.next_step_at =
                        Some(Instant::now() + Duration::from_millis(wait_ms));
                    self.request_home(chip);
                } else if !self.mood_bench.finished {
                    self.mood_bench.finished = true;
                    self.mood_bench.print_report(self.auth_session.is_some());
                    event_loop.exit();
                    return;
                }
            }
            self.redraw();
        }
        let now = Instant::now();
        let dt = (now.saturating_duration_since(self.last_frame).as_secs_f32()).min(0.05);
        self.last_frame = now;
        let snap = self.audio.snapshot();
        self.sync_discord_and_tray(&snap);
        let toggles_animating = self.sync_toggle_springs(dt);
        let playing = snap.playing;
        if self.scroll_spring.target > self.max_scroll_y {
            self.scroll_spring.set_target(self.max_scroll_y.max(0.0));
        }
        if self.drawer_scroll_spring.target > self.max_drawer_scroll_y {
            self.drawer_scroll_spring
                .set_target(self.max_drawer_scroll_y.max(0.0));
        }
        let side_limit = self.max_side_scroll_y.max(0.0);
        let side_spring = self.side_spring();
        if side_spring.target > side_limit {
            side_spring.set_target(side_limit);
        }
        let side_active = side_spring.step(dt);
        self.update_panels();
        let scroll_active = side_active | self.scroll_spring.step(dt);
        self.scroll_y = self
            .scroll_spring
            .value
            .clamp(0.0, self.max_scroll_y.max(0.0));
        if self.max_scroll_y > 0.0 && self.scroll_y >= self.max_scroll_y - 360.0 {
            self.trigger_load_more();
        }
        let drawer_active = self.drawer_scroll_spring.step(dt);
        self.drawer_scroll_y = self
            .drawer_scroll_spring
            .value
            .clamp(0.0, self.max_drawer_scroll_y.max(0.0));

        if !self.lyrics_ui.is_empty() {
            let has_synced = self.lyrics_ui.iter().any(|l| l.at_ms.is_some());
            let active_idx = if has_synced {
                let pos_ms = snap.position_ns / 1_000_000;
                let mut found = None;
                for (i, line) in self.lyrics_ui.iter().enumerate() {
                    if let Some(at) = line.at_ms
                        && at <= pos_ms
                    {
                        found = Some(i);
                    }
                }
                found
            } else {
                let dur_ns = snap.duration_ns.unwrap_or_else(|| {
                    self.play_queue
                        .current_item()
                        .and_then(|t| t.duration_secs)
                        .map_or(0, |s| s.saturating_mul(1_000_000_000))
                });
                if dur_ns > 0 {
                    let frac = (snap.position_ns as f64 / dur_ns as f64).clamp(0.0, 0.999);
                    let idx = (frac * self.lyrics_ui.len() as f64).floor() as usize;
                    Some(idx.min(self.lyrics_ui.len() - 1))
                } else {
                    Some(0)
                }
            };
            let active_size = self.prefs.lyrics_config.text_size.clamp(16.0, 36.0);
            let line_step = (active_size + 20.0).max(38.0);
            let target_y = (active_idx.unwrap_or(0).saturating_sub(2) as f32) * line_step;
            self.anim.lyrics_scroll.set_target(target_y);
            if active_idx != self.last_lyric_idx {
                self.last_lyric_idx = active_idx;
                self.anim.trigger_lyrics_line_bounce();
                if self.drawer == DrawerTab::None && self.shows_live_lyrics() {
                    self.drawer_scroll_spring.set_target(0.0);
                }
            }
        } else {
            self.last_lyric_idx = None;
            self.anim.lyrics_scroll.snap(0.0);
        }

        let home_animating = self.advance_home(dt);
        self.dock_started |= self.loaded && playing;
        let dock_animating =
            self.dock_started && advance_opacity(&mut self.dock_opacity, 1.0, dt / 0.24);
        let collection_animating = self.collection_ui.is_some()
            && advance_opacity(&mut self.collection_opacity, 1.0, dt / 0.24);
        let ui_animating = self.anim.tick(dt, playing);
        let levels_animating = self.update_levels(dt, playing);
        let wallpaper_deadline = if !self.hidden
            && self.renderer.is_some()
            && self.prefs.background_config.mode == AppBackgroundMode::CustomImage
            && let Some(player) = &mut self.wallpaper_player
        {
            player.update(self.prefs.background_config.playback)
        } else {
            None
        };
        let was_open = self.diagnostics.is_open();
        let diagnostics_deadline = self.diagnostics.tick(self.audio.snapshot(), self.hidden);
        if was_open != self.diagnostics.is_open() {
            self.redraw();
        }
        let status_deadline = self.expire_status(now);
        let next_deadline = wallpaper_deadline
            .into_iter()
            .chain(diagnostics_deadline)
            .chain(status_deadline)
            .min();
        let update = self.loading
            || self.search_loading
            || self.account_syncing
            || self.login_window.is_some()
            || playing
            || scroll_active
            || drawer_active
            || ui_animating
            || toggles_animating
            || levels_animating
            || home_animating
            || dock_animating
            || collection_animating
            || self.artwork.has_pending_uploads()
            || self.renderer.as_ref().is_some_and(Renderer::is_animating)
            || self.smoke
            || self.mood_bench.active;
        if update {
            self.redraw();
        }
        let refresh_rate = self.refresh_rate();
        let limit = f64::from(self.prefs.max_fps);
        // Without a limit, or with one the monitor cannot reach, presenting sets the pace.
        let pace = (limit > 0.0 && (limit < refresh_rate - 0.5 || limit > refresh_rate + 1.0))
            .then(|| Duration::from_secs_f64(1.0 / limit));
        let now = Instant::now();
        let mut wake = next_deadline;
        let mut wake_at = |at: Instant| wake = Some(wake.map_or(at, |wake| wake.min(at)));
        if let Some(at) = self.retry_at {
            wake_at(at);
        }
        if self.hidden {
            if update {
                wake_at(now + Duration::from_millis(200));
            }
        } else if self.dirty.get() {
            match pace {
                Some(_) if now < self.next_frame => wake_at(self.next_frame),
                _ => {
                    if let Some(window) = &self.window {
                        window.request_redraw();
                        self.dirty.set(false);
                    }
                    let interval =
                        pace.unwrap_or_else(|| Duration::from_secs_f64(1.0 / refresh_rate));
                    // Keep the rhythm, unless a frame came late.
                    self.next_frame = if now < self.next_frame + interval {
                        self.next_frame + interval
                    } else {
                        now + interval
                    };
                    if update {
                        wake_at(self.next_frame);
                    }
                }
            }
        }
        event_loop.set_control_flow(wake.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.checkpoint();
        self.saver.finish();
        diagnostics::record(format_args!("YT-Reflect session ended"));
        if self.ephemeral {
            self.wallpaper_player = None;
            let old_path = self.prefs.custom_bg_path.take();
            let old_orig = self.prefs.custom_bg_original.take();
            self.prefs.custom_bg_fps = None;
            self.save_background(&[old_path, old_orig]);
        }
        self.discord_stream.shutdown();
        self.discord_rpc.shutdown();
        self.tray = None;
        self.transport = None;
        self.audio.shutdown();
        self.release_graphics();
        for job in self.graphics_jobs.drain(..) {
            let _ = job.join();
        }
    }
}

fn audio_quality_mode(q: AudioQualityPref) -> u8 {
    match q {
        AudioQualityPref::Auto => 0,
        AudioQualityPref::High => 1,
        AudioQualityPref::Medium => 2,
        AudioQualityPref::Low => 3,
    }
}

fn is_slider_action(action: &UiAction) -> bool {
    matches!(
        action,
        UiAction::Seek(_)
            | UiAction::Volume(_)
            | UiAction::SetGlassParam { .. }
            | UiAction::SetSidePanelParam { .. }
            | UiAction::SetBackgroundParam(..)
            | UiAction::SetLyricsSize(_)
            | UiAction::SetEqBand { .. }
            | UiAction::MaxFpsSlider(_)
    )
}

fn slider_action_with_fraction(template: &UiAction, fraction: f32) -> UiAction {
    let f = fraction.clamp(0.0, 1.0);
    match template {
        UiAction::Seek(_) => UiAction::Seek(f),
        UiAction::Volume(_) => UiAction::Volume(f),
        UiAction::MaxFpsSlider(_) => UiAction::MaxFpsSlider(f),
        UiAction::SetGlassParam { param, .. } => UiAction::SetGlassParam {
            param: *param,
            value: f,
        },
        UiAction::SetSidePanelParam { param, .. } => UiAction::SetSidePanelParam {
            param: *param,
            value: f,
        },
        UiAction::SetBackgroundParam(param, _) => UiAction::SetBackgroundParam(*param, f),
        UiAction::SetLyricsSize(_) => UiAction::SetLyricsSize(f),
        UiAction::SetEqBand { band, .. } => UiAction::SetEqBand {
            band: *band,
            gain: -12.0 + f * 24.0,
        },
        other => other.clone(),
    }
}

fn sidecar(path: &Path) -> Option<ArtworkPixels> {
    for file in [
        path.with_extension("jpg"),
        path.with_extension("png"),
        path.with_file_name("cover.jpg"),
        path.with_file_name("cover.png"),
        path.with_file_name("folder.jpg"),
    ] {
        let Ok(file) = File::open(file) else {
            continue;
        };
        let mut bytes = Vec::new();
        if file
            .take(4 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .is_ok()
            && bytes.len() <= 4 * 1024 * 1024
            && let Some(art) = ArtworkPixels::decode_with_max(&bytes, 1024)
        {
            return Some(art);
        }
    }
    None
}

fn scan_folder(root: &Path) -> Vec<PathBuf> {
    const FILE_LIMIT: usize = 4096;
    const ENTRY_LIMIT: usize = 32768;
    let mut files = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    let mut visited = 0;
    while let Some(directory) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(directory) else {
            continue;
        };
        for entry in entries.flatten() {
            if files.len() >= FILE_LIMIT || visited >= ENTRY_LIMIT {
                break;
            }
            visited += 1;
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file()
                && path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| {
                        AUDIO_TYPES
                            .iter()
                            .any(|known| ext.eq_ignore_ascii_case(known))
                    })
            {
                files.push(path);
            }
        }
        if files.len() >= FILE_LIMIT || visited >= ENTRY_LIMIT {
            break;
        }
    }
    files.sort_unstable();
    files
}

fn audio_smoke(path: PathBuf) -> Result<(), String> {
    let (tx, rx) = mpsc::sync_channel(4);
    let audio = Audio::new(move |event| {
        let _ = tx.try_send(event);
    })
    .map_err(|error| error.to_string())?;
    audio.volume(0.0);
    if !audio.load(1, path, 0, true) {
        return Err("Could not enqueue audio".into());
    }
    match rx
        .recv_timeout(Duration::from_secs(10))
        .map_err(|error| error.to_string())?
    {
        yt_reflect_audio::Event::Failed { message, .. } => return Err(message),
        yt_reflect_audio::Event::Loaded { .. } => {}
        yt_reflect_audio::Event::Prepared { .. } => {
            return Err("Unexpected transition during audio smoke test".into());
        }
    }
    let start = Instant::now();
    let mut max_position = 0;
    while start.elapsed() < Duration::from_secs(3) {
        let snapshot = audio.snapshot();
        max_position = max_position.max(snapshot.position_ns);
        if snapshot.ended || max_position >= 150_000_000 {
            println!(
                "Audio output consumed {} ms, {} underrun callbacks",
                max_position / 1_000_000,
                snapshot.underruns
            );
            return (max_position > 0)
                .then_some(())
                .ok_or("Audio output consumed no frames".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err("Audio callback did not advance".into())
}

fn transition_smoke(first: PathBuf, second: PathBuf) -> Result<(), String> {
    let (tx, rx) = mpsc::sync_channel(8);
    let audio = Audio::new(move |event| {
        let _ = tx.try_send(event);
    })
    .map_err(|e| e.to_string())?;
    audio.volume(0.0);
    if !audio.load(1, first, 0, true) {
        return Err("Could not start transition fixture".into());
    }
    match rx
        .recv_timeout(Duration::from_secs(5))
        .map_err(|e| e.to_string())?
    {
        yt_reflect_audio::Event::Loaded { request: 1, .. } => {}
        yt_reflect_audio::Event::Failed { message, .. } => return Err(message),
        _ => return Err("Unexpected audio event".into()),
    }
    if !audio.prepare(1, 2, second, 600) {
        return Err("Could not prebuffer the second fixture".into());
    }
    match rx
        .recv_timeout(Duration::from_secs(5))
        .map_err(|e| e.to_string())?
    {
        yt_reflect_audio::Event::Prepared { request: 2, .. } => {}
        yt_reflect_audio::Event::Failed { message, .. } => return Err(message),
        _ => return Err("Second source was not prepared".into()),
    }
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(6) {
        let snapshot = audio.snapshot();
        if snapshot.request == 2 {
            println!(
                "Audible source switched to deck 2 at {} ms, {} underrun callbacks",
                snapshot.position_ns / 1_000_000,
                snapshot.underruns
            );
            return (snapshot.position_ns >= 550_000_000 && snapshot.position_ns < 900_000_000)
                .then_some(())
                .ok_or("Incoming clock is outside the overlap window".into());
        }
        if snapshot.ended {
            return Err("Playback ended before handing off to the second track".into());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Err("Transition timed out".into())
}

fn parse_launch_options(args: Vec<OsString>) -> LaunchOptions {
    let mut smoke = false;
    let mut mood_bench = false;
    let mut ephemeral = false;
    let mut collapsed = false;
    let mut paths = Vec::new();
    let mut initial_route = None;
    let mut initial_settings_tab = None;
    let mut initial_search = None;
    let mut initial_play = None;
    let mut initial_panel = None;

    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        let text = arg.to_string_lossy();
        match text.as_ref() {
            "--window-smoke" => {
                smoke = true;
                ephemeral = true;
            }
            "--mood-bench" => {
                mood_bench = true;
            }
            "--ephemeral" => ephemeral = true,
            "--collapsed" => collapsed = true,
            "--route" => {
                if let Some(val) = iter.next() {
                    let route_str = val.to_string_lossy().to_ascii_lowercase();
                    initial_route = match route_str.as_str() {
                        "home" => Some(Route::Tab(NavTab::Home)),
                        "radio" => Some(Route::Tab(NavTab::Radio)),
                        "library" => Some(Route::Tab(NavTab::Library)),
                        "explore" => Some(Route::Tab(NavTab::Explore)),
                        "search" => Some(Route::Tab(NavTab::Search)),
                        "nowplaying" | "playing" => Some(Route::NowPlaying),
                        "settings" | "glass" => Some(Route::Settings),
                        _ => None,
                    };
                }
            }
            "--settings-tab" => {
                if let Some(val) = iter.next() {
                    let tab_str = val.to_string_lossy().to_ascii_lowercase();
                    initial_settings_tab = match tab_str.as_str() {
                        "account" | "google" | "auth" => Some(SettingsTab::Account),
                        "glass" | "liquid" => Some(SettingsTab::LiquidGlass),
                        "graphics" => Some(SettingsTab::Graphics),
                        "debug" => Some(SettingsTab::Debug),
                        "background" | "bg" => Some(SettingsTab::Background),
                        "player" | "lyrics" => Some(SettingsTab::PlayerLyrics),
                        "audio" | "eq" | "equalizer" => Some(SettingsTab::Equalizer),
                        "discord" => Some(SettingsTab::Discord),
                        "general" => Some(SettingsTab::General),
                        "downloads" => Some(SettingsTab::Downloads),
                        "shortcuts" => Some(SettingsTab::Shortcuts),
                        "playback" => Some(SettingsTab::Playback),
                        "about" => Some(SettingsTab::About),
                        _ => None,
                    };
                }
            }
            "--panel" => {
                if let Some(val) = iter.next() {
                    initial_panel = match val.to_string_lossy().to_ascii_lowercase().as_str() {
                        "queue" => Some(DrawerTab::Queue),
                        "lyrics" => Some(DrawerTab::Lyrics),
                        "comments" => Some(DrawerTab::Comments),
                        "related" => Some(DrawerTab::Related),
                        "equalizer" => Some(DrawerTab::Equalizer),
                        _ => None,
                    };
                }
            }
            "--search" => {
                if let Some(val) = iter.next() {
                    initial_search = Some(val.to_string_lossy().into_owned());
                }
            }
            "--play" => {
                if let Some(val) = iter.next() {
                    initial_play = Some(val.to_string_lossy().into_owned());
                }
            }
            _ => paths.push(PathBuf::from(arg)),
        }
    }

    LaunchOptions {
        smoke,
        mood_bench,
        ephemeral,
        collapsed,
        paths,
        initial_route,
        initial_settings_tab,
        initial_search,
        initial_play,
        initial_panel,
    }
}

fn instance_lock(path: &Path) -> std::io::Result<Option<File>> {
    use std::fs::TryLockError;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

#[test]
fn instance_lock_releases_on_exit() {
    let path = std::env::temp_dir().join(format!("yt-reflect-{}.lock", getrandom::u64().unwrap()));
    let first = instance_lock(&path).unwrap().unwrap();
    assert!(instance_lock(&path).unwrap().is_none());
    drop(first);
    assert!(instance_lock(&path).unwrap().is_some());
    std::fs::remove_file(path).unwrap();
}

fn launch(args: Vec<OsString>) -> Result<(), String> {
    if args.iter().any(|arg| arg == "--help") {
        println!(
            "{APP_NAME} [--ephemeral] [--collapsed] [--route home|radio|library|explore|search|nowplaying|settings] [--panel queue|lyrics|comments|related|equalizer] [--search QUERY] [--play VIDEO_ID] [FILES...]\n{APP_NAME} --inspect FILE\n{APP_NAME} --audio-smoke FILE\n{APP_NAME} --transition-smoke FIRST SECOND\n{APP_NAME} --window-smoke"
        );
        return Ok(());
    }
    if args.first().is_some_and(|arg| arg == "--transition-smoke") {
        let first = args.get(1).ok_or("Select the first audio file")?;
        let second = args.get(2).ok_or("Select the second audio file")?;
        return transition_smoke(PathBuf::from(first), PathBuf::from(second));
    }
    if args
        .first()
        .is_some_and(|arg| arg == "--inspect" || arg == "--audio-smoke")
    {
        let path = args.get(1).ok_or("Select an audio file")?;
        if args[0] == "--audio-smoke" {
            return audio_smoke(PathBuf::from(path));
        }
        let (info, frames) = yt_reflect_audio::inspect(Path::new(path))?;
        println!(
            "Decoded frames={frames} rate_hz={} channels={} codec={}",
            info.sample_rate,
            info.channels,
            info.codec.as_str()
        );
        return Ok(());
    }

    let options = parse_launch_options(args);
    let _instance = if options.smoke {
        None
    } else {
        let path = prefs::location()
            .map(|path| path.with_file_name("instance.lock"))
            .unwrap_or_else(|| std::env::temp_dir().join("yt-reflect-instance.lock"));
        let lock = instance_lock(&path).map_err(|err| err.to_string())?;
        if tray::show_existing() || lock.is_none() {
            return Ok(());
        }
        lock
    };
    let started = Instant::now();
    let event_loop = EventLoop::<Event>::with_user_event()
        .build()
        .map_err(|error| error.to_string())?;
    let mut app = App::new(
        event_loop.create_proxy(),
        if options.ephemeral {
            None
        } else {
            prefs::location()
        },
        options.smoke,
    )?;
    app.started = started;
    app.mood_bench = MoodBench::new(options.mood_bench);
    if options.collapsed {
        app.prefs.sidebar_collapsed = true;
        app.anim.set_sidebar_collapsed(true);
    }
    if let Some(tab) = options.initial_settings_tab {
        app.settings_tab = tab;
    }
    if app.smoke && app.settings_tab == SettingsTab::Graphics {
        app.prefs.background_config.mode = AppBackgroundMode::CustomImage;
        app.prefs.background_config.blur = 1.0;
        app.prefs.glass_config.antialiasing = yt_reflect_ui::GlassAntialiasing::X16;
        app.custom_background = Some(yt_reflect_ui::app_logo());
    }
    app.bootstrap_online_feeds();

    if !options.paths.is_empty() {
        app.add_local_paths(options.paths, true);
        app.route = Route::NowPlaying;
    }
    if let Some(video_id) = options.initial_play {
        app.play_single_track(QueueItem::from_video_id(&video_id));
    }
    if let Some(query) = options.initial_search {
        app.active_tab = NavTab::Search;
        app.route = Route::Tab(NavTab::Search);
        app.search_query = query;
        app.trigger_search();
    }
    if let Some(panel) = options.initial_panel {
        app.activate(UiAction::SetDrawer(panel));
    }
    if let Some(route) = options.initial_route {
        if let Route::Tab(tab) = route {
            app.active_tab = tab;
        }
        app.route = route;
    }

    event_loop
        .run_app(&mut app)
        .map_err(|error| error.to_string())?;
    app.smoke_result.unwrap_or(Ok(()))
}

fn main() {
    #[cfg(feature = "memory-profile")]
    memory_profile::start();
    let result = launch(std::env::args_os().skip(1).collect());
    #[cfg(feature = "memory-profile")]
    memory_profile::finish();
    if let Err(error) = result {
        diagnostics::record(format_args!("Application stopped with an error"));
        eprintln!("{APP_NAME}: {error}");
        std::process::exit(1);
    }
}
