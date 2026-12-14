use crate::{
    AppBackgroundConfig, AppBackgroundMode, AudioQualityPref, Color, Glass, GlassColorSlot,
    GlassConfig, GlassParam, GlassPreset, GlassStyle, GlassToggle, Icon, Layer, LyricsConfig,
    LyricsFont, PlayerConfig, PlayerLayout, PlayerToggle, Rect, Scene, SettingsTab, SidePanelParam,
    SliderStyle, TextAlign, TextWeight, TextureId, UiAnimState, color,
};
use crate::{BackgroundParam, BackgroundPlayback};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NavTab {
    #[default]
    Home,
    Radio,
    Library,
    Explore,
    Search,
}

impl NavTab {
    pub const ALL: [Self; 5] = [
        Self::Home,
        Self::Radio,
        Self::Library,
        Self::Explore,
        Self::Search,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Radio => "Radio",
            Self::Library => "Library",
            Self::Explore => "Explore",
            Self::Search => "Search",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Self::Home => Icon::Home,
            Self::Radio => Icon::Radio,
            Self::Library => Icon::Library,
            Self::Explore => Icon::Explore,
            Self::Search => Icon::Search,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LibraryFilter {
    #[default]
    All,
    RecentlyPlayed,
    Artists,
    Albums,
    LikedSongs,
    Downloaded,
    Stats,
    Playlists,
}

impl LibraryFilter {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Your Library",
            Self::RecentlyPlayed => "Recently Played",
            Self::Artists => "Artists",
            Self::Albums => "Albums",
            Self::LikedSongs => "Liked Songs",
            Self::Downloaded => "Downloaded",
            Self::Stats => "Stats",
            Self::Playlists => "All Playlists",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Tab(NavTab),
    Artist,
    Album,
    Playlist,
    Browse,
    NowPlaying,
    Settings,
    LibrarySection(LibraryFilter),
}

impl Default for Route {
    fn default() -> Self {
        Self::Tab(NavTab::Home)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NowPlayingMode {
    #[default]
    Song,
    Video,
    Lyrics,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DrawerTab {
    #[default]
    None,
    Queue,
    Lyrics,
    Equalizer,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchFilterTab {
    #[default]
    All,
    Songs,
    Videos,
    Albums,
    Artists,
    Playlists,
}

impl SearchFilterTab {
    pub const ALL: [Self; 6] = [
        Self::All,
        Self::Songs,
        Self::Videos,
        Self::Albums,
        Self::Artists,
        Self::Playlists,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Songs => "Songs",
            Self::Videos => "Videos",
            Self::Albums => "Albums",
            Self::Artists => "Artists",
            Self::Playlists => "Playlists",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UiItemKind {
    #[default]
    Song,
    Album,
    Artist,
    Playlist,
    Radio,
}

#[derive(Clone, Debug, Default)]
pub struct UiCard {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub kind: UiItemKind,
    pub image: Option<TextureId>,
    pub badge: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct UiTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub artist_id: Option<String>,
    pub duration_text: String,
    pub image: Option<TextureId>,
    pub explicit: bool,
    pub is_video: bool,
}

#[derive(Clone, Debug, Default)]
pub struct UiShelf {
    pub title: String,
    pub strapline: Option<String>,
    pub cards: Vec<UiCard>,
}

#[derive(Clone, Debug, Default)]
pub struct UiPlaylistRef {
    pub id: String,
    pub title: String,
    pub count_text: String,
    pub image: Option<TextureId>,
}

#[derive(Clone, Debug, Default)]
pub struct UiContextMenu {
    pub x: f32,
    pub y: f32,
    pub track_id: String,
    pub title: String,
    pub artist: String,
    pub artist_id: Option<String>,
    pub album_id: Option<String>,
    pub liked: bool,
}

#[derive(Clone, Debug, Default)]
pub struct UiArtistDetail {
    pub id: String,
    pub name: String,
    pub subscribers: Option<String>,
    pub description: Option<String>,
    pub hero_image: Option<TextureId>,
    pub latest_release: Option<UiCard>,
    pub top_songs: Vec<UiTrack>,
    pub sections: Vec<UiShelf>,
    pub starred: bool,
}

#[derive(Clone, Debug, Default)]
pub struct UiAccountState {
    pub signed_in: bool,
    pub signing_in: bool,
    pub syncing: bool,
    pub name: String,
    pub email: String,
    pub handle: String,
    pub avatar: Option<TextureId>,
    pub status: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct UiBrowsePage {
    pub title: String,
    pub subtitle: Option<String>,
    pub shelves: Vec<UiShelf>,
    pub tracks: Vec<UiTrack>,
    pub has_more: bool,
}

#[derive(Clone, Debug, Default)]
pub struct UiCollectionDetail {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub year: Option<String>,
    pub description: Option<String>,
    pub image: Option<TextureId>,
    pub tracks: Vec<UiTrack>,
}

#[derive(Clone, Debug, Default)]
pub struct UiLyricWord {
    pub start: usize,
    pub end: usize,
    pub at_ms: u64,
}

#[derive(Clone, Debug, Default)]
pub struct UiLyricLine {
    pub text: String,
    pub at_ms: Option<u64>,
    pub words: Vec<UiLyricWord>,
}

#[derive(Clone, Debug)]
pub struct UiPlayback {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub artist_id: Option<String>,
    pub image: Option<TextureId>,
    pub playing: bool,
    pub buffering: bool,
    pub position_ns: u64,
    pub duration_ns: u64,
    pub live: bool,
    pub volume: f32,
    pub muted: bool,
    pub liked: bool,
    pub repeat_mode: u8,
    pub codec_badge: String,
    pub mode: NowPlayingMode,
    pub has_track: bool,
}

impl Default for UiPlayback {
    fn default() -> Self {
        Self {
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            artist_id: None,
            image: None,
            playing: false,
            buffering: false,
            position_ns: 0,
            duration_ns: 0,
            live: false,
            volume: 0.8,
            muted: false,
            liked: false,
            repeat_mode: 0,
            codec_badge: String::new(),
            mode: NowPlayingMode::Song,
            has_track: false,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct UiEqState {
    pub enabled: bool,
    pub preset_index: usize,
    pub preset_labels: Vec<String>,
    pub gains: [f32; 10],
    pub crossfade_ms: u64,
    pub normalization_enabled: bool,
    pub dolby_atmos_enabled: bool,
    pub dolby_atmos_mode_index: usize,
    pub dolby_atmos_mode_labels: Vec<String>,
    pub output_devices: Vec<String>,
    pub selected_output_device: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct UiDiscordState {
    pub rpc_enabled: bool,
    pub rpc_status: String,
    pub mute_on_stream: bool,
    pub stream_detected: bool,
}

#[derive(Clone, Debug)]
pub struct UiMoodCard {
    pub title: String,
    pub color: u32,
    pub image: Option<TextureId>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct UiLayoutMetrics {
    pub max_scroll_y: f32,
    pub max_drawer_scroll_y: f32,
    pub video_rect: Option<Rect>,
}

#[derive(Clone, Debug, Default)]
pub struct UiSearchPage {
    pub tracks: Vec<UiTrack>,
    pub cards: Vec<UiCard>,
}

#[derive(Clone, Debug)]
pub struct UiViewState<'a> {
    pub route: Route,
    pub active_tab: NavTab,
    pub drawer: DrawerTab,
    pub drawer_visible: DrawerTab,
    pub settings_tab: SettingsTab,
    pub sidebar_collapsed: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub greeting: String,
    pub show_ytm_banner: bool,
    pub home_chips: &'a [String],
    pub active_home_chip: Option<usize>,
    pub home_opacity: f32,
    pub home_loading: bool,
    pub collection_opacity: f32,
    pub collection_loading: bool,
    pub dock_opacity: f32,
    pub home_shelves: &'a [UiShelf],
    pub speed_dial: &'a [UiTrack],
    pub radio_cards: &'a [UiCard],
    pub explore_shelves: &'a [UiShelf],
    pub explore_moods: &'a [UiMoodCard],
    pub library_tracks: Vec<UiTrack>,
    pub library_filter: LibraryFilter,
    pub library_artists: &'a [UiCard],
    pub library_albums: &'a [UiCard],
    pub playlists: &'a [UiPlaylistRef],
    pub liked_count: usize,
    pub downloaded_count: usize,
    pub search_query: String,
    pub search_focused: bool,
    pub search_filter: SearchFilterTab,
    pub search_pages: &'a [UiSearchPage],
    pub search_loading: bool,
    pub artist: Option<&'a UiArtistDetail>,
    pub collection: Option<&'a UiCollectionDetail>,
    pub browse: Option<&'a UiBrowsePage>,
    pub account: UiAccountState,
    pub liked_tracks: &'a [UiTrack],
    pub recently_played_tracks: &'a [UiTrack],
    pub new_playlist_open: bool,
    pub new_playlist_name: String,
    pub playlist_picker_track_id: Option<String>,
    pub has_more: bool,
    pub loading_more: bool,
    pub queue: Vec<UiTrack>,
    pub queue_index: Option<usize>,
    pub lyrics: &'a [UiLyricLine],
    pub playback: UiPlayback,
    pub eq: UiEqState,
    pub discord: UiDiscordState,
    pub context_menu: Option<UiContextMenu>,
    pub glass_config: GlassConfig,
    pub background_config: AppBackgroundConfig,
    pub has_custom_background: bool,
    pub background_video: bool,
    pub debug_terminal_open: bool,
    pub player_config: PlayerConfig,
    pub lyrics_config: LyricsConfig,
    pub keyboard_shortcuts_enabled: bool,
    pub toggle_positions: Option<&'a std::collections::HashMap<u64, f32>>,
    pub audio_quality: AudioQualityPref,
    pub quality_menu_open: bool,
    pub anim: UiAnimState,
    pub shuffle: bool,
    pub scroll_y: f32,
    pub drawer_scroll_y: f32,
    pub hover: Option<UiAction>,
    pub cursor: [f32; 2],
    pub preview_seek: Option<f32>,
    pub status: Option<String>,
    pub loading: bool,
}

impl Default for UiViewState<'_> {
    fn default() -> Self {
        Self {
            route: Route::Tab(NavTab::Home),
            active_tab: NavTab::Home,
            drawer: DrawerTab::None,
            drawer_visible: DrawerTab::None,
            settings_tab: SettingsTab::LiquidGlass,
            sidebar_collapsed: false,
            can_go_back: false,
            can_go_forward: false,
            greeting: "Good evening".into(),
            show_ytm_banner: true,
            home_chips: &[],
            active_home_chip: None,
            home_opacity: 1.0,
            home_loading: false,
            collection_opacity: 1.0,
            collection_loading: false,
            dock_opacity: 0.0,
            home_shelves: &[],
            speed_dial: &[],
            radio_cards: &[],
            explore_shelves: &[],
            explore_moods: &[],
            library_tracks: Vec::new(),
            library_filter: LibraryFilter::All,
            library_artists: &[],
            library_albums: &[],
            playlists: &[],
            liked_count: 0,
            downloaded_count: 0,
            search_query: String::new(),
            search_focused: false,
            search_filter: SearchFilterTab::All,
            search_pages: &[],
            search_loading: false,
            artist: None,
            collection: None,
            browse: None,
            account: UiAccountState::default(),
            liked_tracks: &[],
            recently_played_tracks: &[],
            new_playlist_open: false,
            new_playlist_name: String::new(),
            playlist_picker_track_id: None,
            has_more: false,
            loading_more: false,
            queue: Vec::new(),
            queue_index: None,
            lyrics: &[],
            playback: UiPlayback::default(),
            eq: UiEqState::default(),
            discord: UiDiscordState::default(),
            context_menu: None,
            glass_config: GlassConfig::default(),
            background_config: AppBackgroundConfig::default(),
            has_custom_background: false,
            background_video: false,
            debug_terminal_open: false,
            player_config: PlayerConfig::default(),
            lyrics_config: LyricsConfig::default(),
            keyboard_shortcuts_enabled: true,
            toggle_positions: None,
            audio_quality: AudioQualityPref::Auto,
            quality_menu_open: false,
            anim: UiAnimState::default(),
            shuffle: false,
            scroll_y: 0.0,
            drawer_scroll_y: 0.0,
            hover: None,
            cursor: [-1.0; 2],
            preview_seek: None,
            status: None,
            loading: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum UiAction {
    SelectTab(NavTab),
    ToggleSidebar,
    Back,
    Forward,
    RefreshHome,
    DismissBanner,
    OpenSettings,
    OpenAccountSettings,
    OpenSettingsTab(SettingsTab),
    SelectSettingsTab(SettingsTab),
    SignInGoogle,
    ImportCookiesClipboard,
    OpenYtmBrowser,
    SyncLibrary,
    SignOut,
    OpenShelf(usize),
    LoadMore,
    ToggleNewPlaylist,
    SubmitNewPlaylist,
    CancelNewPlaylist,
    OpenPlaylistPicker(String),
    ClosePlaylistPicker,
    AddTrackToPlaylist {
        playlist_id: String,
        track_id: String,
    },
    OpenLibrarySection(LibraryFilter),
    OpenPlaylist(String),
    OpenNowPlaying,
    CloseNowPlaying,
    SetNowPlayingMode(NowPlayingMode),
    SetDrawer(DrawerTab),
    TogglePlay,
    ToggleShuffle,
    Previous,
    Next,
    Seek(f32),
    Volume(f32),
    ToggleMute,
    ToggleLike,
    ToggleStarArtist,
    ToggleRepeat,
    ToggleCrossfade,
    ToggleAudioNormalization,
    ToggleDolbyAtmos,
    SelectDolbyAtmosMode(usize),
    SelectAudioOutputDevice(Option<String>),
    RefreshAudioOutputDevices,
    ToggleDiscordRpc,
    ToggleDiscordMuteOnStream,
    ToggleKeyboardShortcuts,
    ToggleEqEnabled,
    ResetEqFlat,
    SetEqBand {
        band: usize,
        gain: f32,
    },
    SelectEqPreset(usize),
    SelectHomeChip(usize),
    SelectHomeAll,
    SelectMood(usize),
    OpenCard {
        kind: UiItemKind,
        id: String,
    },
    PlayCard {
        kind: UiItemKind,
        id: String,
    },
    PlayTrack {
        id: String,
        index: usize,
    },
    PlayQueueTrack(usize),
    PlayArtistTop,
    PlayCollection,
    OpenCurrentArtist,
    SeekLyric(u64),
    FocusSearch,
    ClearSearch,
    SubmitSearch,
    SetSearchFilter(SearchFilterTab),
    OpenLocalFiles,
    OpenLocalFolder,
    MoreMenu,
    Share,
    ArtistInfo,
    SleepTimer,
    AudioOutput,
    OpenContextMenu {
        track_id: String,
        x: f32,
        y: f32,
    },
    CloseContextMenu,
    ContextPlayNext(String),
    ContextAddToQueue(String),
    ContextStartRadio(String),
    ContextToggleLike(String),
    ContextGoToArtist(String),
    ContextGoToAlbum(String),
    SetGlassPreset(GlassPreset),
    SetGlassStyle(GlassStyle),
    SetGlassParam {
        param: GlassParam,
        value: f32,
    },
    ToggleGlassBool(GlassToggle),
    SetGlassColor {
        slot: GlassColorSlot,
        hex: u32,
    },
    SetSidePanelParam {
        param: SidePanelParam,
        value: f32,
    },
    ResetGlassConfig,
    SetGlassAntialiasing(crate::GlassAntialiasing),
    SetGlassRenderScale(u32),
    OpenDebugTerminal,
    CloseDebugTerminal,
    SetBackgroundMode(AppBackgroundMode),
    SetBackgroundParam(BackgroundParam, f32),
    SetBackgroundPlayback(BackgroundPlayback),
    SetBackgroundVideoQuality(crate::BackgroundVideoQuality),
    ChooseBackgroundImage,
    ClearBackgroundImage,
    TogglePlayerOption(PlayerToggle),
    SetPlayerLayout(PlayerLayout),
    SetSliderStyle(SliderStyle),
    ToggleQualityMenu,
    SetAudioQuality(AudioQualityPref),
    SetLyricsFont(LyricsFont),
    SetLyricsSize(f32),
    ToggleLyricsGlow,
}

#[derive(Clone, Debug)]
pub struct Hit {
    pub bounds: Rect,
    pub action: UiAction,
}

pub fn toggle_action_key(action: &UiAction) -> Option<u64> {
    use crate::{GlassToggle, PlayerToggle};
    Some(match action {
        UiAction::ToggleGlassBool(t) => match t {
            GlassToggle::ChromaticEnabled => 101,
            GlassToggle::DepthEffect => 102,
            GlassToggle::AdaptiveContrast => 103,
            GlassToggle::GlassMiniPlayer => 104,
            GlassToggle::GlassNavBar => 105,
            GlassToggle::GlassSidePanel => 106,
            GlassToggle::SidePanelOverride => 107,
            GlassToggle::EdgeBlurTop => 108,
            GlassToggle::EdgeBlurBottom => 109,
        },
        UiAction::TogglePlayerOption(t) => match t {
            PlayerToggle::Video => 201,
            PlayerToggle::FullBleed => 202,
            PlayerToggle::GlassBackground => 203,
            PlayerToggle::ArtworkShadow => 204,
            PlayerToggle::ShowNextTrack => 205,
            PlayerToggle::ShowVolumeBar => 206,
            PlayerToggle::WavySeekBar => 207,
        },
        UiAction::ToggleLyricsGlow => 301,
        UiAction::ToggleEqEnabled => 302,
        UiAction::ToggleAudioNormalization => 303,
        UiAction::ToggleDolbyAtmos => 304,
        UiAction::ToggleDiscordRpc => 305,
        UiAction::ToggleDiscordMuteOnStream => 306,
        UiAction::ToggleKeyboardShortcuts => 307,
        _ => return None,
    })
}

pub fn hover_target_at(hits: &[Hit], x: f32, y: f32) -> Option<(Rect, f32)> {
    let hit = hits.iter().rev().find(|hit| hit.bounds.contains(x, y))?;
    match &hit.action {
        UiAction::PlayTrack { .. }
        | UiAction::PlayQueueTrack(_)
        | UiAction::SetAudioQuality(_) => Some((hit.bounds, 14.0)),
        UiAction::OpenCard { .. } | UiAction::PlayCard { .. } => {
            if hit.bounds.w <= 44.0 && hit.bounds.h <= 44.0 {
                Some((hit.bounds, hit.bounds.h * 0.5))
            } else {
                Some((hit.bounds.inset(-4.0), 20.0))
            }
        }
        UiAction::SelectMood(_) => Some((hit.bounds.inset(-2.0), 16.0)),
        UiAction::OpenLibrarySection(_) | UiAction::OpenPlaylist(_) | UiAction::SelectTab(_) => {
            if hit.bounds.h <= 64.0 {
                Some((hit.bounds, 14.0))
            } else {
                Some((hit.bounds.inset(-4.0), 20.0))
            }
        }
        UiAction::OpenLocalFiles | UiAction::OpenLocalFolder | UiAction::ToggleNewPlaylist => {
            if hit.bounds.h > 64.0 {
                Some((hit.bounds.inset(-4.0), 20.0))
            } else {
                Some((hit.bounds, (hit.bounds.h * 0.5).clamp(12.0, 22.0)))
            }
        }
        UiAction::SelectHomeChip(_)
        | UiAction::SelectHomeAll
        | UiAction::SelectSettingsTab(_)
        | UiAction::SetPlayerLayout(_)
        | UiAction::SetSliderStyle(_)
        | UiAction::SelectEqPreset(_)
        | UiAction::SetGlassAntialiasing(_)
        | UiAction::SetGlassPreset(_)
        | UiAction::SetGlassStyle(_)
        | UiAction::SetBackgroundPlayback(_)
        | UiAction::SetBackgroundMode(_)
        | UiAction::SetLyricsFont(_)
        | UiAction::SetSearchFilter(_)
        | UiAction::ToggleQualityMenu
        | UiAction::LoadMore
        | UiAction::ResetEqFlat
        | UiAction::ToggleCrossfade
        | UiAction::SelectDolbyAtmosMode(_)
        | UiAction::OpenSettingsTab(_) => {
            Some((hit.bounds, (hit.bounds.h * 0.5).clamp(12.0, 22.0)))
        }
        _ => None,
    }
}

pub fn volume_fraction(bounds: Rect, x: f32) -> f32 {
    if (bounds.h - 34.0).abs() < 0.5 && bounds.w > 140.0 {
        let min_fill = 62.0_f32.min(bounds.w - 6.0);
        let zero_x = bounds.x + 3.0 + min_fill;
        let full_x = bounds.x + bounds.w - 3.0;
        ((x - zero_x) / (full_x - zero_x).max(1.0)).clamp(0.0, 1.0)
    } else {
        ((x - bounds.x) / bounds.w.max(1.0)).clamp(0.0, 1.0)
    }
}

pub fn hit_at(hits: &[Hit], x: f32, y: f32) -> Option<UiAction> {
    let hit = hits.iter().rev().find(|hit| hit.bounds.contains(x, y))?;
    let fraction = ((x - hit.bounds.x) / hit.bounds.w.max(1.0)).clamp(0.0, 1.0);
    Some(match &hit.action {
        UiAction::Seek(_) => UiAction::Seek(fraction),
        UiAction::Volume(_) => UiAction::Volume(volume_fraction(hit.bounds, x)),
        UiAction::SetGlassParam { param, .. } => UiAction::SetGlassParam {
            param: *param,
            value: param.from_fraction(fraction),
        },
        UiAction::SetSidePanelParam { param, .. } => UiAction::SetSidePanelParam {
            param: *param,
            value: param.from_fraction(fraction),
        },
        UiAction::SetBackgroundParam(p, _) => UiAction::SetBackgroundParam(*p, fraction),
        UiAction::SetLyricsSize(_) => UiAction::SetLyricsSize(16.0 + fraction * 20.0),
        UiAction::SetEqBand { band, .. } => UiAction::SetEqBand {
            band: *band,
            gain: -12.0 + fraction * 24.0,
        },
        action => action.clone(),
    })
}

pub fn same_target(a: &UiAction, b: &UiAction) -> bool {
    a == b
        || matches!((a,b), (UiAction::SetBackgroundParam(x, _), UiAction::SetBackgroundParam(y, _)) if x == y)
        || matches!(
            (a, b),
            (UiAction::Seek(_), UiAction::Seek(_))
                | (UiAction::Volume(_), UiAction::Volume(_))
                | (UiAction::SetLyricsSize(_), UiAction::SetLyricsSize(_))
        )
        || matches!(
            (a, b),
            (
                UiAction::SetGlassParam { param: pa, .. },
                UiAction::SetGlassParam { param: pb, .. }
            ) if pa == pb
        )
        || matches!(
            (a, b),
            (
                UiAction::SetSidePanelParam { param: pa, .. },
                UiAction::SetSidePanelParam { param: pb, .. }
            ) if pa == pb
        )
        || matches!(
            (a, b),
            (
                UiAction::SetEqBand { band: ba, .. },
                UiAction::SetEqBand { band: bb, .. }
            ) if ba == bb
        )
        || matches!(
            (a, b),
            (
                UiAction::OpenContextMenu { track_id: ta, .. },
                UiAction::OpenContextMenu { track_id: tb, .. }
            ) if ta == tb
        )
}

fn adaptive_columns(
    inner_w: f32,
    target_w: f32,
    gap: f32,
    min_cols: usize,
    max_cols: usize,
) -> usize {
    let raw = ((inner_w + gap) / (target_w + gap)).floor().max(1.0) as usize;
    raw.clamp(min_cols, max_cols)
}

fn radio_grid_metrics(inner_w: f32) -> (usize, f32) {
    let gap = 16.0;
    let cols = adaptive_columns(inner_w, 210.0, gap, 2, 10);
    let card_w = ((inner_w - gap * (cols as f32 - 1.0)) / cols as f32).max(150.0);
    (cols, card_w)
}

struct Palette {
    bg: Color,
    surface: Color,
    surface_hover: Color,
    card_plate: Color,
    text_primary: Color,
    text_secondary: Color,
    text_dim: Color,
    accent: Color,
    switch_green: Color,
    white: Color,
    dark_ink: Color,
    glass_dark: Color,
    glass_button: Color,
    dock_top: f32,
}

impl Palette {
    fn from_config(cfg: &GlassConfig, dock_top: f32) -> Self {
        Self {
            bg: color(0x040507, 1.0),
            surface: color(0x13151C, 0.90),
            surface_hover: color(0x1D202B, 0.94),
            card_plate: color(0x0A0C12, 0.84),
            text_primary: color(0xF6F8FC, 1.0),
            text_secondary: color(0xA4AEBF, 1.0),
            text_dim: color(0x6E778A, 1.0),
            accent: color(0xFF3355, 1.0),
            switch_green: color(0x30D158, 1.0),
            white: color(0xF8FAFF, 1.0),
            dark_ink: color(0x090B10, 1.0),
            glass_dark: color(cfg.surface_tint, 0.42),
            glass_button: color(cfg.surface_tint, 0.36),
            dock_top,
        }
    }
}

pub fn compose_ui(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    width: f32,
    height: f32,
    state: &UiViewState,
) -> UiLayoutMetrics {
    scene.reset();
    hits.clear();
    let mut metrics = UiLayoutMetrics::default();
    if width < 320.0 || height < 240.0 {
        return metrics;
    }
    let dock_top = if state.dock_opacity > 0.0 && state.playback.has_track {
        height - 86.0
    } else {
        height
    };
    let pal = Palette::from_config(&state.glass_config, dock_top);
    scene.set_background(pal.bg);
    scene.set_glass_config(state.glass_config);

    let drawer_anim = state.anim.drawer_open.value.clamp(0.0, 1.15);
    let active_drawer = if state.drawer != DrawerTab::None {
        state.drawer
    } else if drawer_anim > 0.01 {
        state.drawer_visible
    } else {
        DrawerTab::None
    };

    if state.route == Route::NowPlaying {
        let (drawer_h_max, video_rect) = compose_now_playing(
            scene,
            hits,
            width,
            height,
            active_drawer,
            drawer_anim,
            state,
            &pal,
        );
        metrics.max_drawer_scroll_y = drawer_h_max;
        metrics.video_rect = video_rect;
        let has_drawer = active_drawer != DrawerTab::None && width >= 860.0 && drawer_anim > 0.01;
        let drawer_w = if has_drawer {
            (width * 0.40).clamp(320.0, 460.0) * drawer_anim.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let area_w = width
            - if has_drawer {
                drawer_w + 24.0 * drawer_anim.clamp(0.0, 1.0)
            } else {
                0.0
            };
        compose_now_playing_toast(scene, area_w, state, &pal);
        if state.anim.hover_alpha.value > 0.02 {
            compose_hover_glass(scene, state, pal.dock_top);
        }
        if let Some(menu) = &state.context_menu {
            compose_context_menu(scene, hits, width, height, menu, state, &pal);
        }
        compose_startup_splash(scene, hits, width, height, state, &pal);
        return metrics;
    }

    let header_h = 58.0;
    let narrow = width < 820.0;
    let target_w = if state.sidebar_collapsed || narrow {
        66.0
    } else {
        220.0
    };
    let sidebar_w = if narrow {
        66.0
    } else if (state.anim.sidebar_w.target - target_w).abs() < 1.0 {
        state.anim.sidebar_w.value.clamp(60.0, 236.0)
    } else {
        target_w
    };
    let collapsed = sidebar_w < 120.0;
    let sidebar_rect = Rect::new(0.0, header_h, sidebar_w, (height - header_h).max(0.0));

    let has_drawer = active_drawer != DrawerTab::None && width >= 920.0 && drawer_anim > 0.01;
    let full_drawer_w = (width * 0.30).clamp(290.0, 380.0);
    let drawer_w = if has_drawer {
        full_drawer_w * drawer_anim.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let main_x = sidebar_rect.x + sidebar_rect.w + 14.0;
    let main_w = (width
        - main_x
        - if has_drawer {
            drawer_w + 26.0 * drawer_anim.clamp(0.0, 1.0)
        } else {
            14.0
        })
    .max(260.0);
    let route_bounce = if matches!(state.route, Route::Album | Route::Playlist) {
        0.0
    } else {
        (1.0 - state.anim.route_pop.value) * 8.0
    };
    let main_rect = Rect::new(
        main_x,
        header_h + 6.0 + route_bounce,
        main_w,
        height - header_h - 16.0,
    );

    scene.set_layer(Layer::Base);
    compose_app_background(scene, width, height, state);

    let content_bottom = match state.route {
        Route::Tab(NavTab::Home) => compose_home(scene, hits, main_rect, height, state, &pal),
        Route::Tab(NavTab::Explore) => compose_explore(scene, hits, main_rect, height, state, &pal),
        Route::Tab(NavTab::Radio) => {
            compose_radio(scene, hits, main_rect, height, state, &pal);
            let (cols, card_w) = radio_grid_metrics((main_rect.w - 32.0).max(200.0));
            let rows = state.radio_cards.len().div_ceil(cols) as f32;
            main_rect.y + 88.0 - state.scroll_y + rows * (card_w + 16.0)
        }
        Route::Tab(NavTab::Library) | Route::LibrarySection(_) => {
            compose_library(scene, hits, main_rect, height, state, &pal)
        }
        Route::Tab(NavTab::Search) => compose_search(scene, hits, main_rect, height, state, &pal),
        Route::Artist => {
            compose_artist(scene, hits, main_rect, height, state, &pal);
            main_rect.y + 1800.0 - state.scroll_y
        }
        Route::Album | Route::Playlist if state.collection.is_some() => {
            let first_hit = hits.len();
            let bottom = scene.with_opacity(smooth_opacity(state.collection_opacity), |scene| {
                compose_collection(scene, hits, main_rect, height, state, &pal)
            });
            if state.collection_opacity < 0.45 {
                hits.truncate(first_hit);
            }
            bottom
        }
        Route::Album | Route::Playlist => {
            compose_collection(scene, hits, main_rect, height, state, &pal)
        }
        Route::Browse => compose_browse(scene, hits, main_rect, height, state, &pal),
        Route::Settings => compose_settings(scene, hits, main_rect, height, state, &pal),
        Route::NowPlaying => main_rect.y,
    };
    metrics.max_scroll_y = ((content_bottom + state.scroll_y)
        - (height
            - if state.dock_opacity > 0.0 {
                112.0
            } else {
                32.0
            }))
    .max(0.0);

    if state.glass_config.edge_blur_top && state.glass_config.edge_blur_strength > 0.01 {
        let h = header_h + state.glass_config.edge_blur_height.clamp(24.0, 140.0);
        scene.edge_blur(
            Rect::new(0.0, 0.0, width, h),
            1.0,
            state.glass_config.edge_blur_strength,
        );
    }
    if state.glass_config.edge_blur_bottom && state.glass_config.edge_blur_strength > 0.01 {
        let h = state.glass_config.edge_blur_height.clamp(24.0, 140.0) + 28.0;
        scene.edge_blur(
            Rect::new(0.0, (height - h).max(0.0), width, h),
            -1.0,
            state.glass_config.edge_blur_strength,
        );
    }

    scene.set_layer(Layer::Overlay);
    compose_top_header(scene, hits, width, header_h, state, &pal);
    compose_sidebar(scene, hits, sidebar_rect, collapsed, state, &pal);
    if state.anim.hover_alpha.value > 0.02 {
        compose_hover_glass(scene, state, pal.dock_top);
    }

    if has_drawer {
        let slide_off = (1.0 - drawer_anim) * (full_drawer_w + 28.0);
        let wobble_y = (drawer_anim - 1.0) * -8.0;
        let drawer_rect = Rect::new(
            width - full_drawer_w - 14.0 + slide_off,
            header_h + 6.0 + wobble_y,
            full_drawer_w,
            height - header_h - 102.0,
        );
        metrics.max_drawer_scroll_y =
            compose_drawer(scene, hits, drawer_rect, active_drawer, state, &pal);
    }

    if state.route == Route::Tab(NavTab::Home) {
        let fab_x = main_rect.x + main_rect.w - 56.0;
        let fab_y = height - 180.0;
        glass_circle_button(
            scene,
            hits,
            Rect::new(fab_x, fab_y, 44.0, 44.0),
            Icon::Mic,
            UiAction::FocusSearch,
            false,
            &state.hover,
            &pal,
        );
        glass_circle_button(
            scene,
            hits,
            Rect::new(fab_x, fab_y + 54.0, 44.0, 44.0),
            Icon::Shuffle,
            UiAction::ToggleShuffle,
            state.shuffle,
            &state.hover,
            &pal,
        );
    }

    let dock_h = 64.0;
    let dock_w = (main_rect.w - 24.0).clamp(480.0_f32.min(width - 28.0), 860.0);
    let dock_x = (main_rect.x + (main_rect.w - dock_w) * 0.5).max(14.0);
    let dock_y = height - dock_h - 14.0;
    if state.dock_opacity > 0.0 && state.playback.has_track {
        let opacity = smooth_opacity(state.dock_opacity);
        let dock_top = dock_y + (1.0 - opacity) * 12.0;
        let first_hit = hits.len();
        scene.with_opacity(opacity, |scene| {
            compose_floating_player_dock(
                scene,
                hits,
                Rect::new(dock_x, dock_top, dock_w, dock_h),
                state,
                &pal,
            );
        });
        if state.dock_opacity < 0.45 {
            hits.truncate(first_hit);
        }
    }

    let toast_y = if state.dock_opacity > 0.0 {
        dock_y - 42.0
    } else {
        height - 54.0
    };
    compose_status_toast(scene, width, toast_y, state, &pal);

    if let Some(menu) = &state.context_menu {
        compose_context_menu(scene, hits, width, height, menu, state, &pal);
    }

    if let Some(track_id) = &state.playlist_picker_track_id {
        compose_playlist_picker(scene, hits, width, height, track_id, state, &pal);
    }
    compose_startup_splash(scene, hits, width, height, state, &pal);
    metrics
}

fn compose_startup_splash(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    width: f32,
    height: f32,
    state: &UiViewState,
    pal: &Palette,
) {
    let opacity = state.anim.splash_opacity();
    if opacity <= 0.001 {
        return;
    }
    if opacity > 0.35 {
        hits.clear();
    }
    scene.set_layer(Layer::Overlay);
    let logo_size = 96.0 * state.anim.splash_logo_scale();
    let logo_x = (width - logo_size) * 0.5;
    let logo_y = (height - logo_size) * 0.5 - 18.0;
    let logo_opacity = state.anim.splash_logo_opacity();
    scene.with_opacity(opacity, |scene| {
        scene.solid(Rect::new(0.0, 0.0, width, height), 0.0, pal.bg);
        scene.with_opacity(logo_opacity, |scene| {
            scene.logo(Rect::new(logo_x, logo_y, logo_size, logo_size));
            scene.text_styled(
                Rect::new((width - 280.0) * 0.5, logo_y + logo_size + 18.0, 280.0, 28.0),
                20.0,
                TextWeight::Bold,
                TextAlign::Center,
                pal.text_primary,
                crate::APP_NAME,
            );
        });
    });
}

fn compose_hover_glass(scene: &mut Scene, state: &UiViewState, dock_top: f32) {
    let a = state.anim.hover_alpha.value.clamp(0.0, 1.0);
    let w = state.anim.hover_w.value;
    let h = state.anim.hover_h.value;
    if a <= 0.02 || w < 8.0 || h < 8.0 {
        return;
    }
    let bounds = Rect::new(state.anim.hover_x.value, state.anim.hover_y.value, w, h);
    if h > 64.0 && (bounds.y < 54.0 || bounds.y + bounds.h > dock_top + 4.0) {
        return;
    }
    let max_r = (w.min(h) * 0.5).max(0.0);
    let radius = state.anim.hover_r.value.clamp(0.0, max_r);
    scene.glass_styled(Glass {
        bounds,
        radius,
        tint: color(state.glass_config.surface_tint, (0.30 * a).clamp(0.0, 0.36)),
        lens: 14.0 * a,
        rim: 0.26 * a,
        saturation: 1.50,
        aberration: 0.04 * a,
        shadow: 0.10 * a,
        is_side_panel: false,
    });
}

fn compose_app_background(scene: &mut Scene, width: f32, height: f32, state: &UiViewState) {
    let full = Rect::new(0.0, 0.0, width, height);
    match state.background_config.mode {
        AppBackgroundMode::Solid => {}
        AppBackgroundMode::ArtworkGlass => {
            if state.playback.has_track || state.playback.image.is_some() {
                scene.artwork_or_image(full, 0.0, state.playback.image);
                scene.solid(
                    full,
                    0.0,
                    color(0x040508, state.background_config.dim.clamp(0.0, 1.0)),
                );
            }
        }
        AppBackgroundMode::CustomImage => {
            if state.has_custom_background {
                scene.wallpaper(full, 0.0, state.background_config);
                scene.solid(
                    full,
                    0.0,
                    color(0x040508, state.background_config.dim.clamp(0.0, 1.0)),
                );
            }
        }
    }
}

fn compose_top_header(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    width: f32,
    header_h: f32,
    state: &UiViewState,
    pal: &Palette,
) {
    if state.glass_config.glass_nav_bar {
        scene.glass_styled(Glass {
            bounds: Rect::new(0.0, 0.0, width, header_h),
            radius: 0.0,
            tint: color(state.glass_config.surface_tint, 0.52),
            lens: 5.0,
            rim: 0.05,
            saturation: 1.35,
            aberration: 0.01,
            shadow: 0.0,
            is_side_panel: false,
        });
    } else {
        scene.solid(
            Rect::new(0.0, 0.0, width, header_h),
            0.0,
            color(0x06080D, 0.94),
        );
    }

    let cy = (header_h - 36.0) * 0.5;
    glass_circle_button(
        scene,
        hits,
        Rect::new(14.0, cy, 36.0, 36.0),
        Icon::Sidebar,
        UiAction::ToggleSidebar,
        state.sidebar_collapsed,
        &state.hover,
        pal,
    );

    scene.logo(Rect::new(62.0, cy + 4.0, 28.0, 28.0));
    let show_name = width >= 680.0;
    if show_name {
        scene.text_styled(
            Rect::new(98.0, cy + 9.0, 72.0, 20.0),
            15.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_primary,
            "Reflect",
        );
    }

    let back_x = if show_name { 174.0 } else { 102.0 };
    let back_rect = Rect::new(back_x, cy, 34.0, 34.0);
    let fwd_rect = Rect::new(back_x + 40.0, cy, 34.0, 34.0);
    glass_circle_button_dim(
        scene,
        hits,
        back_rect,
        Icon::Back,
        UiAction::Back,
        state.can_go_back,
        &state.hover,
        pal,
    );
    glass_circle_button_dim(
        scene,
        hits,
        fwd_rect,
        Icon::ChevronRight,
        UiAction::Forward,
        state.can_go_forward,
        &state.hover,
        pal,
    );

    let search_left = back_x + 88.0;
    let search_w = (width * 0.36)
        .clamp(180.0, 470.0)
        .min((width - search_left - 101.0).max(55.0));
    let search_x = ((width - search_w) * 0.5).max(search_left);
    let search_rect = Rect::new(search_x, (header_h - 38.0) * 0.5, search_w, 38.0);
    scene.glass_styled(Glass {
        bounds: search_rect,
        radius: 19.0,
        tint: if state.search_focused {
            color(0x1C202E, 0.56)
        } else {
            color(state.glass_config.surface_tint, 0.42)
        },
        lens: 14.0,
        rim: if state.search_focused { 0.34 } else { 0.16 },
        saturation: 1.50,
        aberration: 0.04,
        shadow: 0.22,
        is_side_panel: false,
    });
    scene.icon(
        Rect::new(search_rect.x + 14.0, search_rect.y + 10.0, 18.0, 18.0),
        Icon::Search,
        if state.search_focused {
            pal.text_primary
        } else {
            pal.text_secondary
        },
    );
    let query_text = if state.search_query.is_empty() && !state.search_focused {
        "What do you want to play?".to_owned()
    } else if state.search_focused {
        format!("{}|", state.search_query)
    } else {
        state.search_query.clone()
    };
    scene.text_styled(
        Rect::new(
            search_rect.x + 40.0,
            search_rect.y + 10.0,
            search_rect.w - 78.0,
            18.0,
        ),
        14.0,
        if state.search_query.is_empty() {
            TextWeight::Regular
        } else {
            TextWeight::Bold
        },
        TextAlign::Left,
        if state.search_query.is_empty() && !state.search_focused {
            pal.text_dim
        } else {
            pal.text_primary
        },
        query_text,
    );
    hits.push(Hit {
        bounds: search_rect,
        action: UiAction::FocusSearch,
    });
    if !state.search_query.is_empty() {
        let clear_r = Rect::new(
            search_rect.x + search_rect.w - 34.0,
            search_rect.y + 5.0,
            28.0,
            28.0,
        );
        scene.icon(clear_r.inset(6.0), Icon::Close, pal.text_primary);
        hits.push(Hit {
            bounds: clear_r,
            action: UiAction::ClearSearch,
        });
    } else {
        scene.icon(
            Rect::new(
                search_rect.x + search_rect.w - 30.0,
                search_rect.y + 10.0,
                18.0,
                18.0,
            ),
            Icon::Mic,
            pal.text_secondary,
        );
    }

    let profile_r = Rect::new(width - 96.0, cy, 36.0, 36.0);
    if state.account.signed_in && state.account.avatar.is_some() {
        scene.image(profile_r, 18.0, state.account.avatar);
        hits.push(Hit {
            bounds: profile_r,
            action: UiAction::OpenAccountSettings,
        });
    } else {
        glass_circle_button(
            scene,
            hits,
            profile_r,
            Icon::User,
            UiAction::OpenAccountSettings,
            state.route == Route::Settings && state.settings_tab == SettingsTab::Account,
            &state.hover,
            pal,
        );
    }

    glass_circle_button(
        scene,
        hits,
        Rect::new(width - 52.0, cy, 36.0, 36.0),
        Icon::Settings,
        UiAction::OpenSettings,
        state.route == Route::Settings && state.settings_tab != SettingsTab::Account,
        &state.hover,
        pal,
    );
}

fn compose_sidebar(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    rect: Rect,
    collapsed: bool,
    state: &UiViewState,
    pal: &Palette,
) {
    let side_tint = if state.glass_config.side_panel.enabled {
        color(state.glass_config.side_panel.surface_tint, 0.50)
    } else {
        color(state.glass_config.surface_tint, 0.52)
    };
    if state.glass_config.glass_side_panel {
        scene.glass_styled(Glass {
            bounds: rect,
            radius: 0.0,
            tint: side_tint,
            lens: 5.0,
            rim: 0.05,
            saturation: 1.35,
            aberration: 0.01,
            shadow: 0.0,
            is_side_panel: true,
        });
    } else {
        scene.solid(rect, 0.0, color(0x06080D, 0.94));
    }
    scene.solid(
        Rect::new(rect.x + rect.w - 1.0, rect.y, 1.0, rect.h),
        0.0,
        color(0xFFFFFF, 0.08),
    );

    let mut y = rect.y + 12.0;
    let footer_h = 56.0;
    let max_y = rect.y + rect.h - footer_h - 8.0;

    for (tab, label, icon) in [
        (NavTab::Search, "Search", Icon::Search),
        (NavTab::Home, "Home", Icon::Home),
        (NavTab::Explore, "Explore", Icon::Explore),
        (NavTab::Radio, "Radio", Icon::Radio),
    ] {
        let active = matches!(state.route, Route::Tab(t) if t == tab);
        sidebar_row(
            scene,
            hits,
            Rect::new(rect.x + 8.0, y, rect.w - 16.0, 38.0),
            icon,
            label,
            collapsed,
            active,
            UiAction::SelectTab(tab),
            state,
            pal,
        );
        y += 40.0;
    }

    y += 10.0;
    if !collapsed && y + 20.0 < max_y {
        scene.text_styled(
            Rect::new(rect.x + 16.0, y, rect.w - 32.0, 16.0),
            12.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_dim,
            "Library",
        );
        y += 24.0;
    } else {
        scene.solid(
            Rect::new(rect.x + 14.0, y, rect.w - 28.0, 1.0),
            0.5,
            color(0xFFFFFF, 0.08),
        );
        y += 10.0;
    }

    for (filter, label, icon) in [
        (
            LibraryFilter::RecentlyPlayed,
            "Recently Played",
            Icon::Timer,
        ),
        (LibraryFilter::Artists, "Artists", Icon::Mic),
        (LibraryFilter::Albums, "Albums", Icon::Library),
        (LibraryFilter::LikedSongs, "Liked Songs", Icon::HeartFilled),
        (LibraryFilter::Downloaded, "Downloaded", Icon::Download),
        (LibraryFilter::Stats, "Stats", Icon::Equalizer),
    ] {
        if y + 36.0 > max_y {
            break;
        }
        let active = state.route == Route::LibrarySection(filter)
            || (state.route == Route::Tab(NavTab::Library) && state.library_filter == filter);
        sidebar_row(
            scene,
            hits,
            Rect::new(rect.x + 8.0, y, rect.w - 16.0, 34.0),
            icon,
            label,
            collapsed,
            active,
            UiAction::OpenLibrarySection(filter),
            state,
            pal,
        );
        y += 36.0;
    }

    y += 10.0;
    if !collapsed && y + 24.0 < max_y {
        scene.text_styled(
            Rect::new(rect.x + 16.0, y, rect.w - 60.0, 16.0),
            12.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_dim,
            "Playlists",
        );
        let plus_r = Rect::new(rect.x + rect.w - 32.0, y - 3.0, 22.0, 22.0);
        scene.icon(plus_r.inset(3.0), Icon::Plus, pal.text_secondary);
        hits.push(Hit {
            bounds: plus_r,
            action: UiAction::ToggleNewPlaylist,
        });
        y += 24.0;
    } else if y + 12.0 < max_y {
        scene.solid(
            Rect::new(rect.x + 14.0, y, rect.w - 28.0, 1.0),
            0.5,
            color(0xFFFFFF, 0.08),
        );
        y += 10.0;
    }

    if y + 36.0 <= max_y {
        let active = state.route == Route::Tab(NavTab::Library)
            || state.route == Route::LibrarySection(LibraryFilter::Playlists);
        sidebar_row(
            scene,
            hits,
            Rect::new(rect.x + 8.0, y, rect.w - 16.0, 34.0),
            Icon::Explore,
            "All Playlists",
            collapsed,
            active,
            UiAction::OpenLibrarySection(LibraryFilter::All),
            state,
            pal,
        );
        y += 38.0;
    }

    for pl in state.playlists {
        if y + 36.0 > max_y {
            break;
        }
        let row_r = Rect::new(rect.x + 8.0, y, rect.w - 16.0, 34.0);
        let action = UiAction::OpenPlaylist(pl.id.clone());
        if is_card_hovered(state, row_r, &action) {
            scene.solid(row_r, 12.0, color(0xFFFFFF, 0.08));
        }
        let thumb_x = if collapsed {
            row_r.x + (row_r.w - 26.0) * 0.5
        } else {
            row_r.x + 8.0
        };
        scene.image(Rect::new(thumb_x, row_r.y + 4.0, 26.0, 26.0), 8.0, pl.image);
        if !collapsed {
            scene.text_styled(
                Rect::new(thumb_x + 34.0, row_r.y + 9.0, row_r.w - 48.0, 16.0),
                13.0,
                TextWeight::Regular,
                TextAlign::Left,
                pal.text_secondary,
                &pl.title,
            );
        }
        hits.push(Hit {
            bounds: row_r,
            action,
        });
        y += 36.0;
    }

    let footer_y = rect.y + rect.h - footer_h;
    scene.solid(
        Rect::new(rect.x + 12.0, footer_y, rect.w - 24.0, 1.0),
        0.5,
        color(0xFFFFFF, 0.07),
    );
    let settings_active = state.route == Route::Settings;
    if collapsed {
        let gear_r = Rect::new(rect.x + (rect.w - 36.0) * 0.5, footer_y + 10.0, 36.0, 36.0);
        if settings_active || is_hovered(&state.hover, &UiAction::OpenSettings) {
            scene.solid(gear_r, 18.0, color(0xFFFFFF, 0.12));
        }
        scene.icon(
            gear_r.inset(8.0),
            Icon::Settings,
            if settings_active {
                pal.accent
            } else {
                pal.text_primary
            },
        );
        hits.push(Hit {
            bounds: gear_r,
            action: UiAction::OpenSettings,
        });
    } else {
        let foot_r = Rect::new(rect.x + 8.0, footer_y + 8.0, rect.w - 16.0, 42.0);
        let account_active =
            state.route == Route::Settings && state.settings_tab == SettingsTab::Account;
        if account_active || is_hovered(&state.hover, &UiAction::OpenAccountSettings) {
            scene.solid(foot_r, 14.0, color(0xFFFFFF, 0.09));
        }
        let avatar_r = Rect::new(foot_r.x + 6.0, foot_r.y + 6.0, 30.0, 30.0);
        if state.account.signed_in && state.account.avatar.is_some() {
            scene.image(avatar_r, 15.0, state.account.avatar);
        } else {
            scene.solid(avatar_r, 15.0, color(0x232836, 1.0));
            scene.icon(avatar_r.inset(6.0), Icon::User, pal.text_primary);
        }
        let display_name = if state.account.signed_in && !state.account.name.is_empty() {
            state.account.name.as_str()
        } else {
            "Your profile"
        };
        let display_sub = if state.account.signed_in {
            if !state.account.handle.is_empty() {
                state.account.handle.as_str()
            } else if !state.account.email.is_empty() {
                state.account.email.as_str()
            } else {
                "YouTube Music connected"
            }
        } else {
            "Sign in with Google"
        };
        scene.text_styled(
            Rect::new(foot_r.x + 44.0, foot_r.y + 5.0, foot_r.w - 78.0, 16.0),
            13.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_primary,
            display_name,
        );
        scene.text_styled(
            Rect::new(foot_r.x + 44.0, foot_r.y + 22.0, foot_r.w - 78.0, 14.0),
            11.0,
            TextWeight::Regular,
            TextAlign::Left,
            if state.account.signed_in {
                pal.switch_green
            } else {
                pal.text_dim
            },
            display_sub,
        );
        hits.push(Hit {
            bounds: Rect::new(foot_r.x, foot_r.y, foot_r.w - 34.0, foot_r.h),
            action: UiAction::OpenAccountSettings,
        });
        let gear_r = Rect::new(foot_r.x + foot_r.w - 32.0, foot_r.y + 7.0, 28.0, 28.0);
        scene.icon(
            gear_r.inset(5.0),
            Icon::Settings,
            if settings_active && !account_active {
                pal.accent
            } else {
                pal.text_secondary
            },
        );
        hits.push(Hit {
            bounds: gear_r,
            action: UiAction::OpenSettings,
        });
    }
}

#[expect(clippy::too_many_arguments)]
fn sidebar_row(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    rect: Rect,
    icon: Icon,
    label: &str,
    collapsed: bool,
    active: bool,
    action: UiAction,
    state: &UiViewState,
    pal: &Palette,
) {
    let hovered = is_hovered(&state.hover, &action);
    if active {
        scene.solid(
            rect,
            12.0,
            color(
                state.glass_config.pill_color,
                state.glass_config.pill_opacity.clamp(0.06, 0.45),
            ),
        );
    } else if hovered {
        scene.solid(rect, 12.0, color(0xFFFFFF, 0.03));
    }
    let text_ink = if state.glass_config.side_panel.enabled {
        color(state.glass_config.side_panel.text_color, 1.0)
    } else {
        pal.text_primary
    };
    let icon_color = if active {
        pal.accent
    } else if hovered {
        text_ink
    } else {
        pal.text_secondary
    };
    let icon_s = 18.0;
    let icon_x = if collapsed {
        rect.x + (rect.w - icon_s) * 0.5
    } else {
        rect.x + 12.0
    };
    scene.icon(
        Rect::new(icon_x, rect.y + (rect.h - icon_s) * 0.5, icon_s, icon_s),
        icon,
        icon_color,
    );
    if !collapsed {
        scene.text_styled(
            Rect::new(
                rect.x + 40.0,
                rect.y + (rect.h - 16.0) * 0.5,
                rect.w - 48.0,
                16.0,
            ),
            13.5,
            if active {
                TextWeight::Bold
            } else {
                TextWeight::Regular
            },
            TextAlign::Left,
            if active { text_ink } else { pal.text_secondary },
            label,
        );
    }
    hits.push(Hit {
        bounds: rect,
        action,
    });
}

fn smooth_opacity(value: f32) -> f32 {
    value * value * (3.0 - 2.0 * value)
}

fn compose_home(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    area: Rect,
    viewport_h: f32,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let pad = 16.0;
    let x0 = area.x + pad;
    let inner_w = (area.w - pad * 2.0).max(200.0);
    let mut y = area.y + 12.0 - state.scroll_y;

    let greeting = if state.greeting.is_empty() {
        "Good evening"
    } else {
        &state.greeting
    };
    scene.text_styled(
        Rect::new(x0, y, inner_w - 50.0, 44.0),
        36.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_primary,
        greeting,
    );
    let ref_r = Rect::new(x0 + inner_w - 36.0, y + 6.0, 34.0, 34.0);
    if is_hovered(&state.hover, &UiAction::RefreshHome) {
        scene.solid(ref_r, 17.0, pal.surface_hover);
    }
    scene.icon(ref_r.inset(7.0), Icon::Refresh, pal.text_secondary);
    hits.push(Hit {
        bounds: ref_r,
        action: UiAction::RefreshHome,
    });
    y += 54.0;

    let default_chips = [
        "All",
        "Podcasts",
        "Relax",
        "Energize",
        "Party",
        "Feel good",
        "Workout",
        "Romance",
        "Sad",
        "Commute",
        "Sleep",
        "Focus",
    ];
    let mut cx = x0;
    if state.home_chips.is_empty() {
        for (idx, chip) in default_chips.iter().enumerate() {
            let cw = (chip.len() as f32 * 8.2 + 28.0).clamp(52.0, 140.0);
            if cx + cw > x0 + inner_w {
                break;
            }
            let active = (idx == 0 && state.active_home_chip.is_none())
                || state.active_home_chip == Some(idx);
            pill_button_base(
                scene,
                hits,
                Rect::new(cx, y, cw, 32.0),
                chip,
                if idx == 0 {
                    UiAction::SelectHomeAll
                } else {
                    UiAction::SelectHomeChip(idx)
                },
                active,
                &state.hover,
                pal,
            );
            cx += cw + 8.0;
        }
    } else {
        let all_w = 52.0;
        pill_button_base(
            scene,
            hits,
            Rect::new(cx, y, all_w, 32.0),
            "All",
            UiAction::SelectHomeAll,
            state.active_home_chip.is_none(),
            &state.hover,
            pal,
        );
        cx += all_w + 8.0;
        for (idx, chip) in state.home_chips.iter().enumerate() {
            let cw = (chip.len() as f32 * 8.2 + 28.0).clamp(60.0, 150.0);
            if cx + cw > x0 + inner_w {
                break;
            }
            pill_button_base(
                scene,
                hits,
                Rect::new(cx, y, cw, 32.0),
                chip,
                UiAction::SelectHomeChip(idx),
                state.active_home_chip == Some(idx),
                &state.hover,
                pal,
            );
            cx += cw + 8.0;
        }
    }
    y += 48.0;

    if state.show_ytm_banner && !state.account.signed_in {
        let banner = Rect::new(x0, y, inner_w, 120.0);
        scene.solid(banner, 18.0, color(0x13151B, 0.92));
        scene.icon(
            Rect::new(banner.x + 22.0, banner.y + 22.0, 28.0, 28.0),
            Icon::MusicNote,
            pal.accent,
        );
        scene.text_styled(
            Rect::new(banner.x + 64.0, banner.y + 24.0, banner.w - 116.0, 22.0),
            15.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_primary,
            "Bring your YouTube Music library, playlists and mixes here.",
        );
        let dismiss_r = Rect::new(banner.x + banner.w - 38.0, banner.y + 14.0, 26.0, 26.0);
        scene.solid(dismiss_r, 13.0, color(0xFFFFFF, 0.08));
        scene.icon(dismiss_r.inset(6.0), Icon::Close, pal.text_secondary);
        hits.push(Hit {
            bounds: dismiss_r,
            action: UiAction::DismissBanner,
        });
        let cta = Rect::new(banner.x + 16.0, banner.y + 68.0, banner.w - 32.0, 36.0);
        let cta_hover = is_hovered(&state.hover, &UiAction::OpenAccountSettings);
        scene.solid(
            cta,
            10.0,
            if cta_hover {
                color(0x4A1D28, 0.96)
            } else {
                color(0x36161F, 0.92)
            },
        );
        scene.text_styled(
            Rect::new(cta.x, cta.y + 9.0, cta.w, 18.0),
            14.0,
            TextWeight::Bold,
            TextAlign::Center,
            pal.accent,
            "Get Started",
        );
        hits.push(Hit {
            bounds: cta,
            action: UiAction::OpenAccountSettings,
        });
        y += 140.0;
    }

    if state.home_loading && (state.home_opacity <= 0.02 || state.home_shelves.is_empty()) {
        compose_content_placeholder(scene, Rect::new(x0, y, inner_w, 120.0), pal);
        return y + 120.0;
    }

    let first_hit = hits.len();
    let bottom = scene.with_opacity(smooth_opacity(state.home_opacity), |scene| {
        if state.home_shelves.is_empty() && state.speed_dial.is_empty() {
            scene.text_styled(
                Rect::new(x0, y + 12.0, inner_w, 24.0),
                15.0,
                TextWeight::Regular,
                TextAlign::Left,
                pal.text_secondary,
                if state.home_loading {
                    "Loading YouTube Music..."
                } else {
                    "Use Search or open local audio files to start listening."
                },
            );
            return y + 40.0;
        }

        for (shelf_idx, shelf) in state.home_shelves.iter().enumerate() {
            let title_y = y;
            if title_y + 34.0 >= -20.0 && title_y <= viewport_h + 40.0 {
                let title_r = Rect::new(x0, title_y, inner_w - 80.0, 30.0);
                scene.text_styled(
                    title_r,
                    22.0,
                    TextWeight::Bold,
                    TextAlign::Left,
                    pal.text_primary,
                    &shelf.title,
                );
                let chev_x = (x0 + (shelf.title.len() as f32 * 11.5).min(inner_w - 110.0) + 10.0)
                    .min(x0 + inner_w - 90.0);
                scene.icon(
                    Rect::new(chev_x, title_y + 5.0, 18.0, 18.0),
                    Icon::ChevronRight,
                    pal.text_secondary,
                );
                hits.push(Hit {
                    bounds: title_r,
                    action: UiAction::OpenShelf(shelf_idx),
                });
            }
            y += 38.0;

            if shelf_idx == 0 {
                y = compose_top_picks_row(
                    scene,
                    hits,
                    x0,
                    y,
                    inner_w,
                    viewport_h,
                    &shelf.cards,
                    state,
                    pal,
                );
            } else {
                y = compose_card_grid(
                    scene,
                    hits,
                    x0,
                    y,
                    inner_w,
                    viewport_h,
                    &shelf.cards,
                    state,
                    pal,
                );
            }
            y += 28.0;

            if shelf_idx == 0 && !state.speed_dial.is_empty() {
                if y + 32.0 >= -20.0 && y <= viewport_h + 40.0 {
                    scene.text_styled(
                        Rect::new(x0, y, inner_w, 28.0),
                        22.0,
                        TextWeight::Bold,
                        TextAlign::Left,
                        pal.text_primary,
                        "Speed dial",
                    );
                }
                y += 36.0;
                y = compose_speed_dial_grid(
                    scene,
                    hits,
                    x0,
                    y,
                    inner_w,
                    viewport_h,
                    state.speed_dial,
                    state,
                    pal,
                );
                y += 28.0;
            }
        }

        if !state.explore_moods.is_empty() {
            if y + 32.0 >= -20.0 && y <= viewport_h + 40.0 {
                scene.text_styled(
                    Rect::new(x0, y, inner_w - 40.0, 28.0),
                    22.0,
                    TextWeight::Bold,
                    TextAlign::Left,
                    pal.text_primary,
                    "Mood and Genres",
                );
            }
            y += 38.0;
            y = compose_mood_cards(
                scene,
                hits,
                x0,
                y,
                inner_w,
                viewport_h,
                state.explore_moods,
                5,
                0,
                state,
                pal,
            );
            y += 28.0;
        }

        if state.has_more || state.loading_more {
            if y + 40.0 >= -20.0 && y <= viewport_h + 40.0 {
                pill_button_base(
                    scene,
                    hits,
                    Rect::new(x0, y, 152.0, 36.0),
                    if state.loading_more {
                        "Loading more..."
                    } else {
                        "Load more"
                    },
                    UiAction::LoadMore,
                    false,
                    &state.hover,
                    pal,
                );
            }
            y += 48.0;
        }
        y
    });
    if state.home_loading || state.home_opacity < 0.45 {
        hits.truncate(first_hit);
    }
    bottom
}

#[expect(clippy::too_many_arguments)]
fn compose_top_picks_row(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    x0: f32,
    y0: f32,
    inner_w: f32,
    viewport_h: f32,
    cards: &[UiCard],
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let gap = 16.0;
    let cols = adaptive_columns(inner_w, 196.0, gap, 2, 10);
    let card_w = ((inner_w - gap * (cols as f32 - 1.0)) / cols as f32).max(150.0);
    let card_h = card_w + 52.0;
    if y0 + card_h < -40.0 || y0 > viewport_h + 40.0 {
        return y0 + card_h;
    }
    for (i, card) in cards.iter().take(cols).enumerate() {
        let cx = x0 + i as f32 * (card_w + gap);
        let rect = Rect::new(cx, y0, card_w, card_h);
        let art_r = Rect::new(cx, y0, card_w, card_w);
        let more_r = Rect::new(cx + card_w - 38.0, y0 + 10.0, 28.0, 28.0);
        let open_action = UiAction::OpenCard {
            kind: card.kind,
            id: card.id.clone(),
        };
        let play_action = UiAction::PlayCard {
            kind: card.kind,
            id: card.id.clone(),
        };
        let more_action = UiAction::OpenContextMenu {
            track_id: card.id.clone(),
            x: more_r.x,
            y: more_r.y + 30.0,
        };
        let more_hover = is_hovered(&state.hover, &more_action);
        let hovered = is_hovered(&state.hover, &open_action)
            || is_hovered(&state.hover, &play_action)
            || more_hover;
        let hovered = hovered && rect.contains(state.cursor[0], state.cursor[1]);

        let layer = begin_card_hover(scene, rect, hovered, state, pal);
        scene.solid(rect, 18.0, color(0x13151C, 0.96));
        scene.image(art_r, 18.0, card.image);
        scene.solid(
            Rect::new(cx, y0 + card_w - 6.0, card_w, 58.0),
            16.0,
            pal.card_plate,
        );
        scene.text_styled(
            Rect::new(cx + 12.0, y0 + card_w + 8.0, card_w - 24.0, 20.0),
            14.0,
            TextWeight::Bold,
            TextAlign::Center,
            pal.text_primary,
            &card.title,
        );
        scene.text_styled(
            Rect::new(cx + 12.0, y0 + card_w + 28.0, card_w - 24.0, 16.0),
            12.0,
            TextWeight::Regular,
            TextAlign::Center,
            pal.text_secondary,
            &card.subtitle,
        );
        if hovered {
            scene.solid(
                more_r,
                14.0,
                if more_hover {
                    pal.accent
                } else {
                    color(0x0B0E16, 0.82)
                },
            );
            scene.icon(more_r.inset(6.0), Icon::More, pal.white);
        }
        scene.set_layer(layer);
        hits.push(Hit {
            bounds: rect,
            action: play_action,
        });
        hits.push(Hit {
            bounds: more_r,
            action: more_action,
        });
    }
    y0 + card_h
}

#[expect(clippy::too_many_arguments)]
fn compose_speed_dial_grid(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    x0: f32,
    y0: f32,
    inner_w: f32,
    viewport_h: f32,
    tracks: &[UiTrack],
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let gap = 14.0;
    let cols = adaptive_columns(inner_w, 300.0, gap, 1, 6);
    let col_w = ((inner_w - gap * (cols as f32 - 1.0)) / cols as f32).max(180.0);
    let row_h = 56.0;
    let mut max_y = y0;
    for (idx, track) in tracks.iter().take(cols * 3).enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let rx = x0 + col as f32 * (col_w + gap);
        let ry = y0 + row as f32 * (row_h + 8.0);
        max_y = ry + row_h;
        if ry + row_h < -20.0 || ry > viewport_h + 20.0 {
            continue;
        }
        let rect = Rect::new(rx, ry, col_w, row_h);
        let more_r = Rect::new(rx + col_w - 34.0, ry + 14.0, 28.0, 28.0);
        let play_action = UiAction::PlayTrack {
            id: track.id.clone(),
            index: idx,
        };
        let more_action = UiAction::OpenContextMenu {
            track_id: track.id.clone(),
            x: more_r.x,
            y: more_r.y + 28.0,
        };
        let active = state.playback.title == track.title && !track.title.is_empty();
        let more_hover = is_hovered(&state.hover, &more_action);
        let hovered = is_hovered(&state.hover, &play_action) || more_hover;
        let visible_below_header = ry >= 58.0 && ry + row_h <= viewport_h - 80.0;
        if active && visible_below_header {
            scene.glass_styled(Glass {
                bounds: rect,
                radius: 12.0,
                tint: color(0xFF2848, 0.28),
                lens: 14.0,
                rim: 0.22,
                saturation: 1.45,
                aberration: 0.035,
                shadow: 0.12,
                is_side_panel: false,
            });
        } else if active {
            scene.solid(rect, 12.0, color(0xFF3355, 0.18));
        }
        let prev_layer = scene.layer();
        if visible_below_header {
            scene.set_layer(Layer::Overlay);
        }
        scene.image(Rect::new(rx + 6.0, ry + 6.0, 44.0, 44.0), 10.0, track.image);
        scene.text_styled(
            Rect::new(rx + 58.0, ry + 10.0, col_w - 94.0, 18.0),
            14.0,
            TextWeight::Bold,
            TextAlign::Left,
            if active { pal.accent } else { pal.text_primary },
            &track.title,
        );
        scene.text_styled(
            Rect::new(rx + 58.0, ry + 30.0, col_w - 94.0, 16.0),
            12.0,
            TextWeight::Regular,
            TextAlign::Left,
            pal.text_secondary,
            &track.artist,
        );
        if hovered {
            if more_hover {
                scene.solid(more_r, 14.0, color(0xFFFFFF, 0.12));
            }
            scene.icon(
                more_r.inset(6.0),
                Icon::More,
                if more_hover {
                    pal.white
                } else {
                    pal.text_secondary
                },
            );
        }
        scene.set_layer(prev_layer);
        hits.push(Hit {
            bounds: rect,
            action: play_action,
        });
        hits.push(Hit {
            bounds: more_r,
            action: more_action,
        });
    }
    max_y
}

fn compose_explore(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    area: Rect,
    viewport_h: f32,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let pad = 16.0;
    let x0 = area.x + pad;
    let inner_w = (area.w - pad * 2.0).max(200.0);
    let mut y = area.y + 12.0 - state.scroll_y;

    scene.text_styled(
        Rect::new(x0, y, inner_w, 44.0),
        36.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_primary,
        "Moods & Genres",
    );
    y += 56.0;

    let fallback_moods;
    let moods = if state.explore_moods.is_empty() {
        fallback_moods = [
            UiMoodCard {
                title: "Chill".into(),
                color: 0xA8C5F8,
                image: None,
            },
            UiMoodCard {
                title: "Commute".into(),
                color: 0xE8C40E,
                image: None,
            },
            UiMoodCard {
                title: "Energize".into(),
                color: 0xEFE18C,
                image: None,
            },
            UiMoodCard {
                title: "Feel good".into(),
                color: 0x9EF29E,
                image: None,
            },
            UiMoodCard {
                title: "Focus".into(),
                color: 0xC6C9CE,
                image: None,
            },
            UiMoodCard {
                title: "Gaming".into(),
                color: 0x62666E,
                image: None,
            },
            UiMoodCard {
                title: "Party".into(),
                color: 0xC589F8,
                image: None,
            },
            UiMoodCard {
                title: "Romance".into(),
                color: 0xD90E18,
                image: None,
            },
            UiMoodCard {
                title: "Sad".into(),
                color: 0x9CA2AD,
                image: None,
            },
            UiMoodCard {
                title: "Sleep".into(),
                color: 0x7A4BE8,
                image: None,
            },
            UiMoodCard {
                title: "Workout".into(),
                color: 0xEC8638,
                image: None,
            },
            UiMoodCard {
                title: "African".into(),
                color: 0x0AA82B,
                image: None,
            },
            UiMoodCard {
                title: "Blues".into(),
                color: 0x3A82F6,
                image: None,
            },
            UiMoodCard {
                title: "Classical".into(),
                color: 0xB8BCC6,
                image: None,
            },
            UiMoodCard {
                title: "Dance & electronic".into(),
                color: 0x0AA8C7,
                image: None,
            },
        ];
        fallback_moods.as_slice()
    } else {
        state.explore_moods
    };

    let split = moods.len().min(10);
    if y + 30.0 >= -20.0 && y <= viewport_h + 40.0 {
        scene.text_styled(
            Rect::new(x0, y, inner_w, 26.0),
            20.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_primary,
            "Moods & moments",
        );
    }
    y += 34.0;
    y = compose_mood_cards(
        scene,
        hits,
        x0,
        y,
        inner_w,
        viewport_h,
        &moods[..split],
        split,
        0,
        state,
        pal,
    );
    y += 28.0;

    if moods.len() > split {
        if y + 30.0 >= -20.0 && y <= viewport_h + 40.0 {
            scene.text_styled(
                Rect::new(x0, y, inner_w, 26.0),
                20.0,
                TextWeight::Bold,
                TextAlign::Left,
                pal.text_primary,
                "Genres",
            );
        }
        y += 34.0;
        y = compose_mood_cards(
            scene,
            hits,
            x0,
            y,
            inner_w,
            viewport_h,
            &moods[split..],
            moods.len() - split,
            split,
            state,
            pal,
        );
        y += 28.0;
    }

    for shelf in state.explore_shelves {
        if y + 30.0 >= -20.0 && y <= viewport_h + 40.0 {
            scene.text_styled(
                Rect::new(x0, y, inner_w, 26.0),
                20.0,
                TextWeight::Bold,
                TextAlign::Left,
                pal.text_primary,
                &shelf.title,
            );
        }
        y += 34.0;
        y = compose_card_grid(
            scene,
            hits,
            x0,
            y,
            inner_w,
            viewport_h,
            &shelf.cards,
            state,
            pal,
        );
        y += 24.0;
    }
    y
}

#[expect(clippy::too_many_arguments)]
fn compose_mood_cards(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    x0: f32,
    y0: f32,
    inner_w: f32,
    viewport_h: f32,
    moods: &[UiMoodCard],
    limit: usize,
    index_offset: usize,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let gap = 14.0;
    let cols = adaptive_columns(inner_w, 190.0, gap, 2, 10);
    let card_w = ((inner_w - gap * (cols as f32 - 1.0)) / cols as f32).max(140.0);
    let card_h = (card_w * 0.60).clamp(88.0, 128.0);
    let mut max_y = y0;
    let icons = [
        Icon::Sparkles,
        Icon::MusicNote,
        Icon::Radio,
        Icon::HeartFilled,
        Icon::StarFilled,
        Icon::Equalizer,
    ];

    for (i, mood) in moods.iter().take(limit).enumerate() {
        let col = i % cols;
        let row = i / cols;
        let cx = x0 + col as f32 * (card_w + gap);
        let cy = y0 + row as f32 * (card_h + gap);
        max_y = cy + card_h;
        if cy + card_h < -20.0 || cy > viewport_h + 20.0 {
            continue;
        }
        let rect = Rect::new(cx, cy, card_w, card_h);
        let action = UiAction::SelectMood(index_offset + i);
        let hovered = is_hovered(&state.hover, &action);
        scene.solid(rect, 14.0, color(0x141720, 1.0));
        scene.solid(
            rect,
            14.0,
            color(mood.color, if hovered { 0.36 } else { 0.24 }),
        );
        scene.solid(
            Rect::new(cx, cy, 8.0, card_h),
            14.0,
            color(mood.color, 0.95),
        );

        let thumb_s = (card_h - 20.0).clamp(54.0, 88.0);
        let thumb_r = Rect::new(
            cx + card_w - thumb_s - 10.0,
            cy + (card_h - thumb_s) * 0.5,
            thumb_s,
            thumb_s,
        );
        let prev_layer = scene.layer();
        let can_overlay = cy >= 58.0 && cy + card_h <= viewport_h - 80.0;
        if can_overlay {
            scene.set_layer(Layer::Overlay);
        }
        scene.shadow(
            Rect::new(thumb_r.x, thumb_r.y + 4.0, thumb_r.w, thumb_r.h),
            12.0,
            10.0,
            0.38,
        );
        if mood.image.is_some() {
            scene.image(thumb_r, 12.0, mood.image);
        } else {
            scene.solid(thumb_r, 12.0, color(mood.color, 0.38));
            scene.solid(thumb_r.inset(3.0), 10.0, color(0x0E1118, 0.52));
            let icon = icons[(index_offset + i) % icons.len()];
            scene.icon(thumb_r.inset(thumb_s * 0.28), icon, pal.text_primary);
        }

        let text_w = (card_w - thumb_s - 30.0).max(60.0);
        scene.text_styled(
            Rect::new(cx + 16.0, cy + card_h - 32.0, text_w, 22.0),
            14.5,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_primary,
            &mood.title,
        );
        scene.set_layer(prev_layer);
        hits.push(Hit {
            bounds: rect,
            action,
        });
    }
    max_y
}

fn is_card_hovered(state: &UiViewState, bounds: Rect, action: &UiAction) -> bool {
    bounds.contains(state.cursor[0], state.cursor[1]) && is_hovered(&state.hover, action)
}

fn hover_glass_intersects(state: &UiViewState, bounds: Rect) -> bool {
    if state.anim.hover_alpha.value <= 0.02 {
        return false;
    }
    let hw = state.anim.hover_w.value;
    let hh = state.anim.hover_h.value;
    if hw < 8.0 || hh < 8.0 {
        return false;
    }
    let hx = state.anim.hover_x.value;
    let hy = state.anim.hover_y.value;
    hx < bounds.x + bounds.w
        && hx + hw > bounds.x
        && hy < bounds.y + bounds.h
        && hy + hh > bounds.y
}

fn begin_card_hover(
    scene: &mut Scene,
    bounds: Rect,
    hovered: bool,
    state: &UiViewState,
    pal: &Palette,
) -> Layer {
    let previous = scene.layer();
    let unobstructed = bounds.y >= 58.0 && bounds.y + bounds.h <= pal.dock_top;
    if !unobstructed {
        return previous;
    }
    if hovered {
        if state.anim.hover_alpha.value <= 0.02 {
            scene.glass_styled(Glass {
                bounds: bounds.inset(-4.0),
                radius: 20.0,
                tint: color(state.glass_config.surface_tint, 0.34),
                lens: 14.0,
                rim: 0.26,
                saturation: 1.50,
                aberration: 0.04,
                shadow: 0.16,
                is_side_panel: false,
            });
        }
        scene.set_layer(Layer::Overlay);
    } else if hover_glass_intersects(state, bounds) {
        scene.set_layer(Layer::Overlay);
    }
    previous
}

#[expect(clippy::too_many_arguments)]
fn compose_track_grid(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    x0: f32,
    y0: f32,
    inner_w: f32,
    viewport_h: f32,
    tracks: &[UiTrack],
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let rh = 58.0;
    let row_step = rh + 6.0;
    let cols = if inner_w >= 960.0 { 2 } else { 1 };
    let gap = 18.0;
    let col_w = if cols == 2 {
        (inner_w - gap) * 0.5
    } else {
        inner_w
    };
    for (idx, track) in tracks.iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let rx = x0 + col as f32 * (col_w + gap);
        let ry = y0 + row as f32 * row_step;
        if ry + rh >= -20.0 && ry <= viewport_h + 20.0 {
            compose_track_row(
                scene,
                hits,
                Rect::new(rx, ry, col_w, rh),
                track,
                state.playback.title == track.title && !track.title.is_empty(),
                UiAction::PlayTrack {
                    id: track.id.clone(),
                    index: idx,
                },
                &state.hover,
                pal,
            );
        }
    }
    let rows = tracks.len().div_ceil(cols);
    y0 + rows as f32 * row_step
}

fn compose_library(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    area: Rect,
    viewport_h: f32,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let pad = 16.0;
    let x0 = area.x + pad;
    let inner_w = (area.w - pad * 2.0).max(200.0);
    let mut y = area.y + 12.0 - state.scroll_y;

    let heading = match state.route {
        Route::LibrarySection(filter) => filter.label(),
        _ => "Your Library",
    };
    scene.text_styled(
        Rect::new(x0, y, inner_w - 340.0, 44.0),
        36.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_primary,
        heading,
    );
    pill_button_base(
        scene,
        hits,
        Rect::new(x0 + inner_w - 328.0, y + 6.0, 112.0, 32.0),
        "+ Playlist",
        UiAction::ToggleNewPlaylist,
        state.new_playlist_open,
        &state.hover,
        pal,
    );
    pill_button_base(
        scene,
        hits,
        Rect::new(x0 + inner_w - 208.0, y + 6.0, 98.0, 32.0),
        "Open audio",
        UiAction::OpenLocalFiles,
        false,
        &state.hover,
        pal,
    );
    pill_button_base(
        scene,
        hits,
        Rect::new(x0 + inner_w - 102.0, y + 6.0, 102.0, 32.0),
        "Open folder",
        UiAction::OpenLocalFolder,
        false,
        &state.hover,
        pal,
    );
    y += 58.0;

    if state.new_playlist_open {
        let bar = Rect::new(x0, y, inner_w.min(540.0), 46.0);
        scene.solid(bar, 14.0, pal.surface);
        let text = if state.new_playlist_name.is_empty() {
            "New playlist name...|"
        } else {
            &state.new_playlist_name
        };
        scene.text_styled(
            Rect::new(bar.x + 14.0, bar.y + 13.0, bar.w - 196.0, 20.0),
            14.0,
            TextWeight::Bold,
            TextAlign::Left,
            if state.new_playlist_name.is_empty() {
                pal.text_dim
            } else {
                pal.text_primary
            },
            text,
        );
        pill_button_base(
            scene,
            hits,
            Rect::new(bar.x + bar.w - 172.0, bar.y + 7.0, 82.0, 32.0),
            "Create",
            UiAction::SubmitNewPlaylist,
            true,
            &state.hover,
            pal,
        );
        pill_button_base(
            scene,
            hits,
            Rect::new(bar.x + bar.w - 84.0, bar.y + 7.0, 76.0, 32.0),
            "Cancel",
            UiAction::CancelNewPlaylist,
            false,
            &state.hover,
            pal,
        );
        y += 60.0;
    }

    if let Route::LibrarySection(filter) = state.route {
        match filter {
            LibraryFilter::RecentlyPlayed => {
                let list = if state.recently_played_tracks.is_empty() {
                    &state.library_tracks
                } else {
                    state.recently_played_tracks
                };
                if list.is_empty() {
                    scene.text_styled(
                        Rect::new(x0, y + 10.0, inner_w, 22.0),
                        15.0,
                        TextWeight::Regular,
                        TextAlign::Left,
                        pal.text_secondary,
                        "No recently played tracks yet.",
                    );
                }
                y = compose_track_grid(
                    scene, hits, x0, y, inner_w, viewport_h, list, state, pal,
                );
                return y + 24.0;
            }
            LibraryFilter::LikedSongs => {
                if state.liked_tracks.is_empty() {
                    scene.text_styled(
                        Rect::new(x0, y + 10.0, inner_w, 22.0),
                        15.0,
                        TextWeight::Regular,
                        TextAlign::Left,
                        pal.text_secondary,
                        "Like songs or sign in with Google to see your Liked Songs.",
                    );
                }
                y = compose_track_grid(
                    scene,
                    hits,
                    x0,
                    y,
                    inner_w,
                    viewport_h,
                    state.liked_tracks,
                    state,
                    pal,
                );
                return y + 24.0;
            }
            LibraryFilter::Downloaded => {
                if state.library_tracks.is_empty() {
                    scene.text_styled(
                        Rect::new(x0, y + 10.0, inner_w, 22.0),
                        15.0,
                        TextWeight::Regular,
                        TextAlign::Left,
                        pal.text_secondary,
                        "Open local audio files or a folder to populate Downloaded.",
                    );
                }
                y = compose_track_grid(
                    scene,
                    hits,
                    x0,
                    y,
                    inner_w,
                    viewport_h,
                    &state.library_tracks,
                    state,
                    pal,
                );
                return y + 24.0;
            }
            LibraryFilter::Artists => {
                if state.library_artists.is_empty() {
                    scene.text_styled(
                        Rect::new(x0, y + 10.0, inner_w, 22.0),
                        15.0,
                        TextWeight::Regular,
                        TextAlign::Left,
                        pal.text_secondary,
                        "Sign in with Google or browse artists to populate this section.",
                    );
                    return y + 60.0;
                } else {
                    return compose_card_grid(
                        scene,
                        hits,
                        x0,
                        y,
                        inner_w,
                        viewport_h,
                        state.library_artists,
                        state,
                        pal,
                    ) + 24.0;
                }
            }
            LibraryFilter::Albums => {
                if state.library_albums.is_empty() {
                    scene.text_styled(
                        Rect::new(x0, y + 10.0, inner_w, 22.0),
                        15.0,
                        TextWeight::Regular,
                        TextAlign::Left,
                        pal.text_secondary,
                        "Sign in with Google or save albums to populate this section.",
                    );
                    return y + 60.0;
                } else {
                    return compose_card_grid(
                        scene,
                        hits,
                        x0,
                        y,
                        inner_w,
                        viewport_h,
                        state.library_albums,
                        state,
                        pal,
                    ) + 24.0;
                }
            }
            _ => {}
        }
    }

    let gap = 16.0;
    let cols = adaptive_columns(inner_w, 180.0, gap, 2, 10);
    let card_w = ((inner_w - gap * (cols as f32 - 1.0)) / cols as f32).max(120.0);
    let row_h = card_w + 48.0;

    let smart_cards = [
        (
            "Liked Songs",
            format!("{} songs", state.liked_count),
            0xD62868,
            Icon::HeartFilled,
            UiAction::OpenLibrarySection(LibraryFilter::LikedSongs),
        ),
        (
            "Downloaded",
            format!("{} songs", state.downloaded_count),
            0x18A46B,
            Icon::Download,
            UiAction::OpenLibrarySection(LibraryFilter::Downloaded),
        ),
        (
            "My top 50",
            "Playlist".to_owned(),
            0xE67716,
            Icon::Equalizer,
            UiAction::OpenLibrarySection(LibraryFilter::Stats),
        ),
        (
            "Uploaded",
            format!("{} songs", state.library_tracks.len()),
            0x8B48E8,
            Icon::Cloud,
            UiAction::OpenLocalFiles,
        ),
        (
            "AI DJ Mix",
            "Build a set from a vibe".to_owned(),
            0x6E52ED,
            Icon::Sparkles,
            UiAction::SelectTab(NavTab::Radio),
        ),
    ];

    let mut idx_total = 0usize;
    let mut max_y = y;

    for (title, sub, hex, icon, action) in smart_cards {
        let col = idx_total % cols;
        let row = idx_total / cols;
        let cx = x0 + col as f32 * (card_w + gap);
        let cy = y + row as f32 * (row_h + 12.0);
        max_y = cy + row_h;
        if cy + row_h >= -20.0 && cy <= viewport_h + 20.0 {
            let bounds = Rect::new(cx, cy, card_w, row_h);
            let art_r = Rect::new(cx, cy, card_w, card_w);
            let layer = begin_card_hover(
                scene,
                bounds,
                is_card_hovered(state, bounds, &action),
                state,
                pal,
            );
            scene.solid(art_r, 16.0, color(hex, 1.0));
            let icon_s = (card_w * 0.34).clamp(28.0, 52.0);
            scene.icon(
                Rect::new(
                    cx + (card_w - icon_s) * 0.5,
                    cy + (card_w - icon_s) * 0.5,
                    icon_s,
                    icon_s,
                ),
                icon,
                pal.white,
            );
            scene.text_styled(
                Rect::new(cx + 2.0, cy + card_w + 8.0, card_w - 4.0, 18.0),
                14.0,
                TextWeight::Bold,
                TextAlign::Left,
                pal.text_primary,
                title,
            );
            scene.text_styled(
                Rect::new(cx + 2.0, cy + card_w + 27.0, card_w - 4.0, 16.0),
                12.0,
                TextWeight::Regular,
                TextAlign::Left,
                pal.text_secondary,
                sub,
            );
            scene.set_layer(layer);
            hits.push(Hit { bounds, action });
        }
        idx_total += 1;
    }

    for pl in state.playlists {
        let col = idx_total % cols;
        let row = idx_total / cols;
        let cx = x0 + col as f32 * (card_w + gap);
        let cy = y + row as f32 * (row_h + 12.0);
        max_y = cy + row_h;
        if cy + row_h >= -20.0 && cy <= viewport_h + 20.0 {
            let bounds = Rect::new(cx, cy, card_w, row_h);
            let art_r = Rect::new(cx, cy, card_w, card_w);
            let action = UiAction::OpenPlaylist(pl.id.clone());
            let hovered = is_card_hovered(state, bounds, &action);
            let layer = begin_card_hover(scene, bounds, hovered, state, pal);
            scene.image(art_r, 16.0, pl.image);
            if hovered {
                let pr = Rect::new(cx + card_w - 44.0, cy + card_w - 44.0, 34.0, 34.0);
                scene.solid(pr, 17.0, pal.white);
                scene.icon(pr.inset(9.0), Icon::Play, pal.dark_ink);
            }
            scene.text_styled(
                Rect::new(cx + 2.0, cy + card_w + 8.0, card_w - 4.0, 18.0),
                14.0,
                TextWeight::Bold,
                TextAlign::Left,
                pal.text_primary,
                &pl.title,
            );
            scene.text_styled(
                Rect::new(cx + 2.0, cy + card_w + 27.0, card_w - 4.0, 16.0),
                12.0,
                TextWeight::Regular,
                TextAlign::Left,
                pal.text_secondary,
                &pl.count_text,
            );
            scene.set_layer(layer);
            hits.push(Hit { bounds, action });
        }
        idx_total += 1;
    }

    for card in state
        .library_albums
        .iter()
        .chain(state.library_artists.iter())
    {
        let col = idx_total % cols;
        let row = idx_total / cols;
        let cx = x0 + col as f32 * (card_w + gap);
        let cy = y + row as f32 * (row_h + 12.0);
        max_y = cy + row_h;
        if cy + row_h >= -20.0 && cy <= viewport_h + 20.0 {
            let bounds = Rect::new(cx, cy, card_w, row_h);
            let art_r = Rect::new(cx, cy, card_w, card_w);
            let action = UiAction::OpenCard {
                kind: card.kind,
                id: card.id.clone(),
            };
            let radius = if card.kind == UiItemKind::Artist {
                card_w * 0.5
            } else {
                16.0
            };
            let layer = begin_card_hover(
                scene,
                bounds,
                is_card_hovered(state, bounds, &action),
                state,
                pal,
            );
            scene.image(art_r, radius, card.image);
            let align = if card.kind == UiItemKind::Artist {
                TextAlign::Center
            } else {
                TextAlign::Left
            };
            scene.text_styled(
                Rect::new(cx + 2.0, cy + card_w + 8.0, card_w - 4.0, 18.0),
                14.0,
                TextWeight::Bold,
                align,
                pal.text_primary,
                &card.title,
            );
            scene.text_styled(
                Rect::new(cx + 2.0, cy + card_w + 27.0, card_w - 4.0, 16.0),
                12.0,
                TextWeight::Regular,
                align,
                pal.text_secondary,
                &card.subtitle,
            );
            scene.set_layer(layer);
            hits.push(Hit { bounds, action });
        }
        idx_total += 1;
    }

    y = max_y + 28.0;
    if !state.library_tracks.is_empty() {
        if y < viewport_h + 40.0 {
            scene.text_styled(
                Rect::new(x0, y, inner_w, 26.0),
                20.0,
                TextWeight::Bold,
                TextAlign::Left,
                pal.text_primary,
                "Songs",
            );
        }
        y += 34.0;
        y = compose_track_grid(
            scene,
            hits,
            x0,
            y,
            inner_w,
            viewport_h,
            &state.library_tracks,
            state,
            pal,
        );
    }
    y + 24.0
}

fn compose_radio(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    area: Rect,
    viewport_h: f32,
    state: &UiViewState,
    pal: &Palette,
) {
    let pad = 16.0;
    let x0 = area.x + pad;
    let inner_w = (area.w - pad * 2.0).max(200.0);
    let mut y = area.y + 12.0 - state.scroll_y;

    scene.text_styled(
        Rect::new(x0, y, inner_w, 44.0),
        36.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_primary,
        "Radio",
    );
    y += 54.0;
    scene.text_styled(
        Rect::new(x0, y, inner_w, 26.0),
        20.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_primary,
        "Recently played",
    );
    y += 36.0;

    if state.radio_cards.is_empty() {
        scene.text_styled(
            Rect::new(x0, y + 8.0, inner_w, 22.0),
            15.0,
            TextWeight::Regular,
            TextAlign::Left,
            pal.text_secondary,
            if state.loading {
                "Loading Radio mixes..."
            } else {
                "Play a song or search to generate personalized radio mixes."
            },
        );
        return;
    }

    let gap = 16.0;
    let (cols, card_w) = radio_grid_metrics(inner_w);
    for (i, card) in state.radio_cards.iter().enumerate() {
        let col = i % cols;
        let row = i / cols;
        let cx = x0 + col as f32 * (card_w + gap);
        let cy = y + row as f32 * (card_w + gap);
        if cy + card_w < -40.0 || cy > viewport_h + 40.0 {
            continue;
        }
        let rect = Rect::new(cx, cy, card_w, card_w);
        let play_action = UiAction::PlayCard {
            kind: card.kind,
            id: card.id.clone(),
        };
        let hovered = is_card_hovered(state, rect, &play_action);
        let layer = begin_card_hover(scene, rect, hovered, state, pal);
        scene.image(rect, 18.0, card.image);
        scene.solid(
            Rect::new(cx, cy + card_w - 60.0, card_w, 60.0),
            16.0,
            pal.card_plate,
        );
        let badge_l = Rect::new(cx + 12.0, cy + 12.0, 32.0, 32.0);
        scene.solid(badge_l, 16.0, color(0x0D1018, 0.70));
        scene.icon(badge_l.inset(7.0), Icon::Radio, pal.white);
        let play_r = Rect::new(cx + card_w - 46.0, cy + 12.0, 34.0, 34.0);
        scene.solid(
            play_r,
            17.0,
            if is_hovered(&state.hover, &play_action) {
                pal.accent
            } else {
                color(0x0D1018, 0.74)
            },
        );
        scene.icon(play_r.inset(9.0), Icon::Play, pal.white);
        scene.text_styled(
            Rect::new(cx + 14.0, cy + card_w - 50.0, card_w - 28.0, 20.0),
            14.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_primary,
            &card.title,
        );
        scene.text_styled(
            Rect::new(cx + 14.0, cy + card_w - 28.0, card_w - 28.0, 16.0),
            12.0,
            TextWeight::Regular,
            TextAlign::Left,
            pal.text_secondary,
            &card.subtitle,
        );
        scene.set_layer(layer);
        hits.push(Hit {
            bounds: rect,
            action: play_action,
        });
    }
}

fn compose_search(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    area: Rect,
    viewport_h: f32,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let pad = 16.0;
    let x0 = area.x + pad;
    let inner_w = (area.w - pad * 2.0).max(200.0);
    let mut y = area.y + 12.0 - state.scroll_y;

    scene.text_styled(
        Rect::new(x0, y, inner_w, 44.0),
        36.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_primary,
        "Search",
    );
    y += 54.0;

    let mut fx = x0;
    for filter in SearchFilterTab::ALL {
        let label = filter.label();
        let fw = label.len() as f32 * 8.4 + 28.0;
        if fx + fw > x0 + inner_w {
            break;
        }
        pill_button_base(
            scene,
            hits,
            Rect::new(fx, y, fw, 32.0),
            label,
            UiAction::SetSearchFilter(filter),
            state.search_filter == filter,
            &state.hover,
            pal,
        );
        fx += fw + 8.0;
    }
    y += 48.0;

    if state.search_loading {
        scene.text_styled(
            Rect::new(x0, y + 8.0, inner_w, 22.0),
            15.0,
            TextWeight::Regular,
            TextAlign::Left,
            pal.text_secondary,
            "Searching YouTube Music...",
        );
        return y + 40.0;
    }

    let has_results = state
        .search_pages
        .iter()
        .any(|p| !p.tracks.is_empty() || !p.cards.is_empty());
    if !has_results {
        scene.text_styled(
            Rect::new(x0, y + 8.0, inner_w, 22.0),
            15.0,
            TextWeight::Regular,
            TextAlign::Left,
            pal.text_secondary,
            if state.search_query.is_empty() {
                "Type in the top search bar and press Enter."
            } else {
                "No results found. Try another query."
            },
        );
        return y + 40.0;
    }

    let mut track_index = 0usize;
    let mut any_tracks = false;
    let mut any_cards = false;
    let mut last_was_tracks = false;

    for page in state.search_pages {
        if !page.tracks.is_empty() {
            if !last_was_tracks {
                scene.text_styled(
                    Rect::new(x0, y, inner_w, 26.0),
                    20.0,
                    TextWeight::Bold,
                    TextAlign::Left,
                    pal.text_primary,
                    if any_tracks { "More songs" } else { "Songs" },
                );
                y += 34.0;
            }
            for track in &page.tracks {
                let rh = 58.0;
                if y + rh >= -20.0 && y <= viewport_h + 20.0 {
                    compose_track_row(
                        scene,
                        hits,
                        Rect::new(x0, y, inner_w, rh),
                        track,
                        state.playback.title == track.title && !track.title.is_empty(),
                        UiAction::PlayTrack {
                            id: track.id.clone(),
                            index: track_index,
                        },
                        &state.hover,
                        pal,
                    );
                }
                track_index += 1;
                y += rh + 6.0;
            }
            any_tracks = true;
            last_was_tracks = true;
        }

        if !page.cards.is_empty() {
            if last_was_tracks {
                y += 18.0;
            }
            scene.text_styled(
                Rect::new(x0, y, inner_w, 26.0),
                20.0,
                TextWeight::Bold,
                TextAlign::Left,
                pal.text_primary,
                if any_cards {
                    "More artists, albums and playlists"
                } else {
                    "Artists, albums and playlists"
                },
            );
            y += 34.0;
            y = compose_card_grid(
                scene,
                hits,
                x0,
                y,
                inner_w,
                viewport_h,
                &page.cards,
                state,
                pal,
            );
            y += 22.0;
            any_cards = true;
            last_was_tracks = false;
        }
    }

    if last_was_tracks {
        y += 18.0;
    }

    if state.has_more || state.loading_more {
        if y + 40.0 >= -20.0 && y <= viewport_h + 40.0 {
            pill_button_base(
                scene,
                hits,
                Rect::new(x0, y, 152.0, 36.0),
                if state.loading_more {
                    "Loading more..."
                } else {
                    "Load more"
                },
                UiAction::LoadMore,
                false,
                &state.hover,
                pal,
            );
        }
        y += 48.0;
    }
    y
}

fn compose_browse(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    area: Rect,
    viewport_h: f32,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let pad = 16.0;
    let x0 = area.x + pad;
    let inner_w = (area.w - pad * 2.0).max(200.0);
    let mut y = area.y + 12.0 - state.scroll_y;

    let Some(page) = state.browse else {
        scene.text_styled(
            Rect::new(x0, y + 12.0, inner_w, 24.0),
            16.0,
            TextWeight::Regular,
            TextAlign::Left,
            pal.text_secondary,
            "Loading browse page...",
        );
        return y + 40.0;
    };

    scene.text_styled(
        Rect::new(x0, y, inner_w, 44.0),
        34.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_primary,
        &page.title,
    );
    y += 48.0;
    if let Some(sub) = &page.subtitle {
        scene.text_styled(
            Rect::new(x0, y, inner_w, 20.0),
            14.0,
            TextWeight::Regular,
            TextAlign::Left,
            pal.text_secondary,
            sub,
        );
        y += 28.0;
    }

    for shelf in &page.shelves {
        if y > viewport_h + 60.0 {
            break;
        }
        if !shelf.title.is_empty() {
            scene.text_styled(
                Rect::new(x0, y, inner_w, 26.0),
                20.0,
                TextWeight::Bold,
                TextAlign::Left,
                pal.text_primary,
                &shelf.title,
            );
            y += 34.0;
        }
        y = compose_card_grid(
            scene,
            hits,
            x0,
            y,
            inner_w,
            viewport_h,
            &shelf.cards,
            state,
            pal,
        );
        y += 24.0;
    }

    for (idx, track) in page.tracks.iter().enumerate() {
        let rh = 58.0;
        if y + rh >= -20.0 && y <= viewport_h + 20.0 {
            compose_track_row(
                scene,
                hits,
                Rect::new(x0, y, inner_w, rh),
                track,
                state.playback.title == track.title && !track.title.is_empty(),
                UiAction::PlayTrack {
                    id: track.id.clone(),
                    index: idx,
                },
                &state.hover,
                pal,
            );
        }
        y += rh + 6.0;
    }

    if page.has_more || state.has_more || state.loading_more {
        y += 12.0;
        if y + 40.0 >= -20.0 && y <= viewport_h + 40.0 {
            pill_button_base(
                scene,
                hits,
                Rect::new(x0, y, 152.0, 36.0),
                if state.loading_more {
                    "Loading more..."
                } else {
                    "Load more"
                },
                UiAction::LoadMore,
                false,
                &state.hover,
                pal,
            );
        }
        y += 48.0;
    }
    y
}

fn compose_artist(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    area: Rect,
    viewport_h: f32,
    state: &UiViewState,
    pal: &Palette,
) {
    let Some(artist) = state.artist else {
        scene.text_styled(
            Rect::new(area.x + 20.0, area.y + 30.0, area.w - 40.0, 24.0),
            16.0,
            TextWeight::Regular,
            TextAlign::Left,
            pal.text_secondary,
            "Loading artist...",
        );
        return;
    };

    let pad = 16.0;
    let x0 = area.x + pad;
    let inner_w = (area.w - pad * 2.0).max(200.0);
    let hero_h = 300.0;
    let hero_y = area.y - state.scroll_y;
    let hero_rect = Rect::new(x0, hero_y, inner_w, hero_h);
    if artist.hero_image.is_some() {
        scene.image(hero_rect, 22.0, artist.hero_image);
    } else {
        scene.artwork(hero_rect, 22.0);
    }
    scene.solid(hero_rect, 22.0, color(0x06080E, 0.44));

    scene.text_styled(
        Rect::new(x0 + 20.0, hero_y + hero_h - 140.0, inner_w - 40.0, 46.0),
        40.0,
        TextWeight::Bold,
        TextAlign::Center,
        pal.text_primary,
        &artist.name,
    );
    if let Some(subs) = &artist.subscribers {
        scene.text_styled(
            Rect::new(x0 + 20.0, hero_y + hero_h - 92.0, inner_w - 40.0, 18.0),
            13.0,
            TextWeight::Regular,
            TextAlign::Center,
            pal.text_secondary,
            subs,
        );
    }

    let cx = x0 + inner_w * 0.5;
    let act_y = hero_y + hero_h - 68.0;
    let mut y = hero_y + hero_h + 20.0;

    if let Some(latest) = &artist.latest_release {
        let card = Rect::new(x0, y, inner_w.min(520.0), 88.0);
        let action = UiAction::OpenCard {
            kind: latest.kind,
            id: latest.id.clone(),
        };
        scene.solid(
            card,
            18.0,
            if is_hovered(&state.hover, &action) {
                pal.surface_hover
            } else {
                pal.surface
            },
        );
        scene.image(
            Rect::new(card.x + 10.0, card.y + 10.0, 68.0, 68.0),
            12.0,
            latest.image,
        );
        scene.text_styled(
            Rect::new(card.x + 92.0, card.y + 20.0, card.w - 108.0, 16.0),
            12.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_secondary,
            latest.badge.as_deref().unwrap_or("Latest release"),
        );
        scene.text_styled(
            Rect::new(card.x + 92.0, card.y + 42.0, card.w - 108.0, 22.0),
            17.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_primary,
            &latest.title,
        );
        hits.push(Hit {
            bounds: card,
            action,
        });
        y += 108.0;
    }

    if !artist.top_songs.is_empty() {
        scene.text_styled(
            Rect::new(x0, y, inner_w, 26.0),
            21.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_primary,
            "Top songs",
        );
        y += 36.0;
        for (idx, track) in artist.top_songs.iter().enumerate() {
            let rh = 58.0;
            if y + rh >= -20.0 && y <= viewport_h + 20.0 {
                compose_track_row(
                    scene,
                    hits,
                    Rect::new(x0, y, inner_w, rh),
                    track,
                    state.playback.title == track.title && !track.title.is_empty(),
                    UiAction::PlayTrack {
                        id: track.id.clone(),
                        index: idx,
                    },
                    &state.hover,
                    pal,
                );
            }
            y += rh + 6.0;
        }
        y += 18.0;
    }

    for shelf in &artist.sections {
        if y > viewport_h + 40.0 {
            break;
        }
        scene.text_styled(
            Rect::new(x0, y, inner_w, 26.0),
            20.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_primary,
            &shelf.title,
        );
        y += 34.0;
        y = compose_card_grid(
            scene,
            hits,
            x0,
            y,
            inner_w,
            viewport_h,
            &shelf.cards,
            state,
            pal,
        );
        y += 22.0;
    }

    if act_y + 56.0 > area.y && act_y < viewport_h {
        scene.set_layer(Layer::Overlay);
        glass_circle_button(
            scene,
            hits,
            Rect::new(cx - 84.0, act_y + 6.0, 42.0, 42.0),
            Icon::Info,
            UiAction::ArtistInfo,
            false,
            &state.hover,
            pal,
        );
        let play_r = Rect::new(cx - 28.0, act_y, 56.0, 56.0);
        scene.solid(play_r, 28.0, pal.white);
        scene.icon(play_r.inset(15.0), Icon::Play, pal.dark_ink);
        hits.push(Hit {
            bounds: play_r,
            action: UiAction::PlayArtistTop,
        });
        glass_circle_button(
            scene,
            hits,
            Rect::new(cx + 42.0, act_y + 6.0, 42.0, 42.0),
            if artist.starred {
                Icon::StarFilled
            } else {
                Icon::Star
            },
            UiAction::ToggleStarArtist,
            artist.starred,
            &state.hover,
            pal,
        );
        scene.set_layer(Layer::Base);
    }
}

fn compose_content_placeholder(scene: &mut Scene, area: Rect, pal: &Palette) {
    let mut ink = pal.text_secondary;
    ink[3] = 0.12;
    scene.solid(
        Rect::new(area.x, area.y + 12.0, area.w.min(186.0), 20.0),
        10.0,
        ink,
    );
    let width = ((area.w - 34.0) / 3.0).min(162.0);
    for index in 0..3 {
        let x = area.x + index as f32 * (width + 16.0);
        scene.solid(Rect::new(x, area.y + 49.0, width, width), 14.0, ink);
    }
}

fn compose_collection(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    area: Rect,
    viewport_h: f32,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let Some(col) = state.collection else {
        if state.collection_loading {
            compose_content_placeholder(
                scene,
                Rect::new(area.x + 16.0, area.y, area.w - 32.0, 130.0),
                pal,
            );
        } else if state.status.is_none() {
            scene.text_styled(
                Rect::new(area.x + 20.0, area.y + 30.0, area.w - 40.0, 24.0),
                16.0,
                TextWeight::Regular,
                TextAlign::Left,
                pal.text_secondary,
                "Collection unavailable",
            );
        }
        return area.y + 160.0;
    };

    let pad = 16.0;
    let x0 = area.x + pad;
    let inner_w = (area.w - pad * 2.0).max(200.0);
    let mut y = area.y + 12.0 - state.scroll_y;

    let art_s = 164.0;
    scene.image(Rect::new(x0, y, art_s, art_s), 18.0, col.image);
    let mx = x0 + art_s + 24.0;
    let mw = (inner_w - art_s - 24.0).max(120.0);
    scene.text_styled(
        Rect::new(mx, y + 8.0, mw, 36.0),
        30.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_primary,
        &col.title,
    );
    scene.text_styled(
        Rect::new(mx, y + 50.0, mw, 22.0),
        15.0,
        TextWeight::Regular,
        TextAlign::Left,
        pal.text_secondary,
        &col.subtitle,
    );
    if let Some(year) = &col.year {
        scene.text_styled(
            Rect::new(mx, y + 74.0, mw, 18.0),
            13.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_dim,
            year,
        );
    }
    let play_btn = Rect::new(mx, y + 108.0, 122.0, 40.0);
    scene.solid(play_btn, 20.0, pal.white);
    scene.icon(
        Rect::new(play_btn.x + 18.0, play_btn.y + 10.0, 20.0, 20.0),
        Icon::Play,
        pal.dark_ink,
    );
    scene.text_styled(
        Rect::new(play_btn.x + 44.0, play_btn.y + 11.0, 64.0, 18.0),
        14.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.dark_ink,
        "Play",
    );
    hits.push(Hit {
        bounds: play_btn,
        action: UiAction::PlayCollection,
    });

    y += art_s + 28.0;
    y = compose_track_grid(
        scene,
        hits,
        x0,
        y,
        inner_w,
        viewport_h,
        &col.tracks,
        state,
        pal,
    );
    if state.has_more || state.loading_more {
        y += 10.0;
        if y + 40.0 >= -20.0 && y <= viewport_h + 40.0 {
            pill_button_base(
                scene,
                hits,
                Rect::new(x0, y, 152.0, 36.0),
                if state.loading_more {
                    "Loading more..."
                } else {
                    "Load more"
                },
                UiAction::LoadMore,
                false,
                &state.hover,
                pal,
            );
        }
        y += 48.0;
    }
    y
}

fn compose_settings(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    area: Rect,
    viewport_h: f32,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let pad = 16.0;
    let x0 = area.x + pad;
    let inner_w = (area.w - pad * 2.0).max(240.0);
    let mut y = area.y + 12.0 - state.scroll_y;

    scene.text_styled(
        Rect::new(x0, y, 148.0, 44.0),
        34.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_primary,
        "Settings",
    );
    scene.text_styled(
        Rect::new(x0 + 152.0, y + 17.0, 140.0, 20.0),
        13.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_dim,
        crate::APP_VERSION,
    );
    pill_button_base(
        scene,
        hits,
        Rect::new(x0 + inner_w - 134.0, y + 6.0, 134.0, 34.0),
        "Reset Glass",
        UiAction::ResetGlassConfig,
        false,
        &state.hover,
        pal,
    );
    y += 52.0;

    let mut tx = x0;
    for tab in SettingsTab::ALL {
        let label = tab.label();
        let tw = (label.len() as f32 * 8.4 + 28.0).max(88.0);
        if tx + tw > x0 + inner_w {
            tx = x0;
            y += 42.0;
        }
        pill_button_base(
            scene,
            hits,
            Rect::new(tx, y, tw, 34.0),
            label,
            UiAction::SelectSettingsTab(tab),
            state.settings_tab == tab,
            &state.hover,
            pal,
        );
        tx += tw + 8.0;
    }
    y += 50.0;

    match state.settings_tab {
        SettingsTab::Account => {
            compose_settings_account(scene, hits, x0, y, inner_w, state, pal);
            y + 520.0
        }
        SettingsTab::LiquidGlass => {
            compose_settings_glass(scene, hits, x0, y, inner_w, viewport_h, state, pal)
        }
        SettingsTab::Graphics => {
            use crate::GlassAntialiasing::{Off, X4, X8, X16};
            scene.text_styled(
                Rect::new(x0, y, inner_w, 22.0),
                15.0,
                TextWeight::Bold,
                TextAlign::Left,
                pal.text_primary,
                "Liquid Glass anti-aliasing",
            );
            y += 32.0;
            let mut x = x0;
            for (label, quality) in [("Off", Off), ("4x", X4), ("8x", X8), ("16x", X16)] {
                if x + 80.0 > x0 + inner_w {
                    x = x0;
                    y += 44.0;
                }
                pill_button_base(
                    scene,
                    hits,
                    Rect::new(x, y, 80.0, 36.0),
                    label,
                    UiAction::SetGlassAntialiasing(quality),
                    quality == state.glass_config.antialiasing,
                    &state.hover,
                    pal,
                );
                x += 88.0;
            }
            y += 50.0;
            scene.text_styled(
                Rect::new(x0, y, inner_w, 22.0),
                15.0,
                TextWeight::Bold,
                TextAlign::Left,
                pal.text_primary,
                "Liquid Glass render resolution",
            );
            y += 32.0;
            let mut x = x0;
            for scale in [50, 60, 75, 90, 100] {
                if x + 74.0 > x0 + inner_w {
                    x = x0;
                    y += 44.0;
                }
                pill_button_base(
                    scene,
                    hits,
                    Rect::new(x, y, 74.0, 36.0),
                    &format!("{scale}%"),
                    UiAction::SetGlassRenderScale(scale),
                    scale == state.glass_config.render_scale_percent,
                    &state.hover,
                    pal,
                );
                x += 82.0;
            }
            y += 52.0;
            pill_button_base(
                scene,
                hits,
                Rect::new(x0, y, 188.0, 36.0),
                "Liquid Glass settings",
                UiAction::SelectSettingsTab(SettingsTab::LiquidGlass),
                false,
                &state.hover,
                pal,
            );
            y + 68.0
        }
        SettingsTab::Debug => {
            scene.text_styled(
                Rect::new(x0, y, inner_w, 22.0),
                14.0,
                TextWeight::Regular,
                TextAlign::Left,
                pal.text_secondary,
                "View playback, network and renderer events with live FPS.",
            );
            y += 32.0;
            let (label, action) = if state.debug_terminal_open {
                ("Close debug terminal", UiAction::CloseDebugTerminal)
            } else {
                ("Open debug terminal", UiAction::OpenDebugTerminal)
            };
            pill_button_base(
                scene, hits, Rect::new(x0, y, 190.0, 36.0),
                label, action, true, &state.hover, pal,
            );
            y + 70.0
        }
        SettingsTab::Background => {
            compose_settings_background(scene, hits, x0, y, inner_w, state, pal)
        }
        SettingsTab::PlayerLyrics => {
            compose_settings_player_lyrics(scene, hits, x0, y, inner_w, state, pal);
            y + 840.0
        }
        SettingsTab::Equalizer => {
            compose_settings_equalizer(scene, hits, x0, y, inner_w, viewport_h, state, pal)
        }
        SettingsTab::Discord => {
            compose_settings_discord(scene, hits, x0, y, inner_w, viewport_h, state, pal)
        }
    }
}

fn compose_settings_account(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    x0: f32,
    mut y: f32,
    inner_w: f32,
    state: &UiViewState,
    pal: &Palette,
) {
    let card_w = inner_w.min(640.0);
    if state.account.signed_in {
        let card = Rect::new(x0, y, card_w, 168.0);
        scene.solid(card, 20.0, pal.surface);
        let av = Rect::new(card.x + 22.0, card.y + 24.0, 68.0, 68.0);
        if state.account.avatar.is_some() {
            scene.image(av, 34.0, state.account.avatar);
        } else {
            scene.solid(av, 34.0, color(0x232836, 1.0));
            scene.icon(av.inset(16.0), Icon::User, pal.white);
        }
        let name = if state.account.name.is_empty() {
            "Google Account"
        } else {
            &state.account.name
        };
        scene.text_styled(
            Rect::new(card.x + 106.0, card.y + 30.0, card.w - 126.0, 26.0),
            21.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_primary,
            name,
        );
        let sub = if !state.account.email.is_empty() {
            state.account.email.as_str()
        } else if !state.account.handle.is_empty() {
            state.account.handle.as_str()
        } else {
            "Connected to YouTube Music"
        };
        scene.text_styled(
            Rect::new(card.x + 106.0, card.y + 58.0, card.w - 126.0, 20.0),
            14.0,
            TextWeight::Regular,
            TextAlign::Left,
            pal.text_secondary,
            sub,
        );
        let sync_label = if state.account.syncing {
            "Syncing Library..."
        } else {
            "Sync Library Now"
        };
        pill_button_base(
            scene,
            hits,
            Rect::new(card.x + 22.0, card.y + 112.0, 176.0, 38.0),
            sync_label,
            UiAction::SyncLibrary,
            true,
            &state.hover,
            pal,
        );
        let signout_r = Rect::new(card.x + 210.0, card.y + 112.0, 118.0, 38.0);
        scene.solid(signout_r, 19.0, color(0x3B1822, 0.94));
        scene.text_styled(
            Rect::new(signout_r.x, signout_r.y + 10.0, signout_r.w, 18.0),
            13.0,
            TextWeight::Bold,
            TextAlign::Center,
            pal.accent,
            "Sign Out",
        );
        hits.push(Hit {
            bounds: signout_r,
            action: UiAction::SignOut,
        });
        y += 186.0;
    } else {
        let card = Rect::new(x0, y, card_w, 224.0);
        scene.solid(card, 20.0, pal.surface);
        scene.icon(
            Rect::new(card.x + 22.0, card.y + 24.0, 30.0, 30.0),
            Icon::MusicNote,
            pal.accent,
        );
        scene.text_styled(
            Rect::new(card.x + 64.0, card.y + 24.0, card.w - 86.0, 26.0),
            20.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_primary,
            "Connect Google Account (YouTube Music)",
        );
        scene.text_styled(
            Rect::new(card.x + 64.0, card.y + 54.0, card.w - 86.0, 20.0),
            13.5,
            TextWeight::Regular,
            TextAlign::Left,
            pal.text_secondary,
            "Sync your personalized Home, Playlists, Liked Songs, History, and Library.",
        );
        let sign_label = if state.account.signing_in {
            "Opening Google Sign-In..."
        } else {
            "Sign in with Google"
        };
        pill_button_base(
            scene,
            hits,
            Rect::new(card.x + 22.0, card.y + 98.0, 210.0, 42.0),
            sign_label,
            UiAction::SignInGoogle,
            true,
            &state.hover,
            pal,
        );
        pill_button_base(
            scene,
            hits,
            Rect::new(card.x + 22.0, card.y + 154.0, 248.0, 38.0),
            "Paste Cookies from Clipboard",
            UiAction::ImportCookiesClipboard,
            false,
            &state.hover,
            pal,
        );
        pill_button_base(
            scene,
            hits,
            Rect::new(card.x + 282.0, card.y + 154.0, 248.0, 38.0),
            "Open YouTube Music in Browser",
            UiAction::OpenYtmBrowser,
            false,
            &state.hover,
            pal,
        );
        y += 242.0;
    }

    if let Some(status) = &state.account.status {
        let info = Rect::new(x0, y, card_w, 42.0);
        scene.solid(info, 14.0, color(0x161A26, 0.90));
        scene.text_styled(
            Rect::new(info.x + 14.0, info.y + 12.0, info.w - 28.0, 18.0),
            13.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_secondary,
            status,
        );
    }
}

#[expect(clippy::too_many_arguments)]
fn compose_settings_glass(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    x0: f32,
    mut y: f32,
    inner_w: f32,
    viewport_h: f32,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let preview_h = 172.0;
    let stage = Rect::new(x0, y, inner_w, preview_h);
    if stage.y + stage.h >= -20.0 && stage.y <= viewport_h + 20.0 {
        if state.has_custom_background {
            scene.wallpaper(stage, 22.0, state.background_config);
        } else if state.playback.has_track || state.playback.image.is_some() {
            scene.artwork_or_image(stage, 22.0, state.playback.image);
        } else if let Some(first_card) = state
            .home_shelves
            .first()
            .and_then(|s| s.cards.first())
            .and_then(|c| c.image)
        {
            scene.image(stage, 22.0, Some(first_card));
        } else {
            scene.solid(stage, 22.0, color(0x281D18, 1.0));
            scene.solid(
                Rect::new(stage.x + 28.0, stage.y + 22.0, stage.w * 0.34, 128.0),
                18.0,
                color(0x8C5840, 0.85),
            );
            scene.solid(
                Rect::new(
                    stage.x + stage.w * 0.44,
                    stage.y + 18.0,
                    stage.w * 0.48,
                    134.0,
                ),
                18.0,
                color(0x523B32, 0.85),
            );
        }

        scene.set_layer(Layer::Overlay);
        let nav_w = (stage.w * 0.56).clamp(240.0, 340.0);
        let nav_h = 56.0;
        let group_w = nav_w + 14.0 + nav_h;
        let gx = stage.x + (stage.w - group_w) * 0.5;
        let gy = stage.y + stage.h - nav_h - 18.0;
        let nav_r = Rect::new(gx, gy, nav_w, nav_h);
        scene.glass_styled(Glass {
            bounds: nav_r,
            radius: nav_h * 0.5,
            tint: color(state.glass_config.surface_tint, 0.42),
            lens: 20.0,
            rim: 0.24,
            saturation: 1.55,
            aberration: 0.06,
            shadow: 0.34,
            is_side_panel: false,
        });
        let tab_w = (nav_w - 10.0) / 3.0;
        let active_pill = Rect::new(nav_r.x + 5.0, nav_r.y + 5.0, tab_w, nav_h - 10.0);
        scene.solid(
            active_pill,
            active_pill.h * 0.5,
            color(
                state.glass_config.pill_color,
                state.glass_config.pill_opacity.clamp(0.04, 0.55),
            ),
        );
        for (i, (icon, label)) in [
            (Icon::Home, "Home"),
            (Icon::Radio, "Radio"),
            (Icon::Library, "Library"),
        ]
        .into_iter()
        .enumerate()
        {
            let tx = nav_r.x + 5.0 + i as f32 * tab_w;
            scene.icon(
                Rect::new(tx + (tab_w - 20.0) * 0.5, nav_r.y + 9.0, 20.0, 20.0),
                icon,
                pal.white,
            );
            scene.text_styled(
                Rect::new(tx, nav_r.y + 33.0, tab_w, 14.0),
                10.5,
                TextWeight::Bold,
                TextAlign::Center,
                pal.white,
                label,
            );
        }

        let orb_r = Rect::new(gx + nav_w + 14.0, gy, nav_h, nav_h);
        scene.glass_styled(Glass {
            bounds: orb_r,
            radius: nav_h * 0.5,
            tint: color(state.glass_config.surface_tint, 0.38),
            lens: 22.0,
            rim: 0.26,
            saturation: 1.55,
            aberration: 0.065,
            shadow: 0.34,
            is_side_panel: false,
        });
        scene.icon(orb_r.inset(16.0), Icon::Search, pal.white);
        scene.set_layer(Layer::Base);
    }
    y += preview_h + 22.0;

    scene.text_styled(
        Rect::new(x0, y, inner_w, 20.0),
        14.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_secondary,
        "Glass Style & Presets",
    );
    y += 28.0;
    let mut px = x0;
    for style in GlassStyle::ALL {
        let label = style.label();
        let sw = (label.len() as f32 * 8.6 + 28.0).max(80.0);
        pill_button_base(
            scene,
            hits,
            Rect::new(px, y, sw, 32.0),
            label,
            UiAction::SetGlassStyle(style),
            state.glass_config.style == style,
            &state.hover,
            pal,
        );
        px += sw + 8.0;
    }
    px += 12.0;
    for preset in GlassPreset::ALL {
        let label = preset.label();
        let pw = (label.len() as f32 * 8.6 + 28.0).max(84.0);
        if px + pw > x0 + inner_w {
            break;
        }
        pill_button_base(
            scene,
            hits,
            Rect::new(px, y, pw, 32.0),
            label,
            UiAction::SetGlassPreset(preset),
            state.glass_config.preset == preset,
            &state.hover,
            pal,
        );
        px += pw + 8.0;
    }
    y += 48.0;

    let cols = if inner_w >= 680.0 { 2 } else { 1 };
    let gap = 16.0;
    let col_w = ((inner_w - gap * (cols as f32 - 1.0)) / cols as f32).max(220.0);
    for (idx, param) in GlassParam::ALL.into_iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let sx = x0 + col as f32 * (col_w + gap);
        let sy = y + row as f32 * 70.0;
        if sy + 64.0 >= -20.0 && sy <= viewport_h + 20.0 {
            let card = Rect::new(sx, sy, col_w, 60.0);
            scene.solid(card, 14.0, pal.surface);
            let val = state.glass_config.get(param);
            scene.text_styled(
                Rect::new(card.x + 14.0, card.y + 9.0, card.w - 86.0, 18.0),
                13.0,
                TextWeight::Bold,
                TextAlign::Left,
                pal.text_primary,
                param.label(),
            );
            scene.text_styled(
                Rect::new(card.x + card.w - 72.0, card.y + 9.0, 58.0, 18.0),
                12.5,
                TextWeight::Bold,
                TextAlign::Right,
                pal.accent,
                format!("{val:.2}"),
            );
            let slider_r = Rect::new(card.x + 14.0, card.y + 32.0, card.w - 28.0, 20.0);
            compose_slider(
                scene,
                hits,
                slider_r,
                state.glass_config.param_normalized(param),
                UiAction::SetGlassParam { param, value: val },
                true,
                pal.white,
            );
        }
    }
    y += (GlassParam::ALL.len().div_ceil(cols) as f32) * 70.0 + 18.0;

    scene.text_styled(
        Rect::new(x0, y, inner_w, 20.0),
        14.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_secondary,
        "Appearance Colors",
    );
    y += 28.0;
    let swatches = [0x090B10, 0x161B28, 0x1E1426, 0x102428, 0x261218, 0xFFFFFF];
    for (slot, label, active_hex) in [
        (
            GlassColorSlot::SurfaceTint,
            "Surface Tint",
            state.glass_config.surface_tint,
        ),
        (
            GlassColorSlot::SelectionPill,
            "Selection Pill",
            state.glass_config.pill_color,
        ),
        (
            GlassColorSlot::Highlight,
            "Highlight Color",
            state.glass_config.highlight_color,
        ),
    ] {
        if y + 46.0 >= -20.0 && y <= viewport_h + 20.0 {
            let row = Rect::new(x0, y, inner_w, 44.0);
            scene.solid(row, 14.0, pal.surface);
            scene.text_styled(
                Rect::new(row.x + 14.0, row.y + 13.0, 180.0, 18.0),
                13.0,
                TextWeight::Bold,
                TextAlign::Left,
                pal.text_primary,
                label,
            );
            let mut sx = row.x + row.w - (swatches.len() as f32 * 34.0) - 8.0;
            for hex in swatches {
                let sw = Rect::new(sx, row.y + 9.0, 26.0, 26.0);
                scene.solid(sw, 13.0, color(hex, 1.0));
                if active_hex == hex {
                    scene.border(sw, 13.0, 2.0, pal.accent);
                }
                hits.push(Hit {
                    bounds: sw,
                    action: UiAction::SetGlassColor { slot, hex },
                });
                sx += 34.0;
            }
        }
        y += 50.0;
    }
    y += 12.0;

    scene.text_styled(
        Rect::new(x0, y, inner_w, 20.0),
        14.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_secondary,
        "Effects & Per Component",
    );
    y += 28.0;
    for (toggle, label, enabled) in [
        (
            GlassToggle::ChromaticEnabled,
            "Chromatic Aberration",
            state.glass_config.chromatic_enabled,
        ),
        (
            GlassToggle::DepthEffect,
            "Depth Effect",
            state.glass_config.depth_effect,
        ),
        (
            GlassToggle::AdaptiveContrast,
            "Adaptive Contrast",
            state.glass_config.adaptive_contrast,
        ),
        (
            GlassToggle::GlassMiniPlayer,
            "Glass Player Dock",
            state.glass_config.glass_mini_player,
        ),
        (
            GlassToggle::GlassNavBar,
            "Glass Top Header Bar",
            state.glass_config.glass_nav_bar,
        ),
        (
            GlassToggle::GlassSidePanel,
            "Glass Side Panel",
            state.glass_config.glass_side_panel,
        ),
        (
            GlassToggle::EdgeBlurTop,
            "Soft Edge Blur (Top)",
            state.glass_config.edge_blur_top,
        ),
        (
            GlassToggle::EdgeBlurBottom,
            "Soft Edge Blur (Bottom)",
            state.glass_config.edge_blur_bottom,
        ),
        (
            GlassToggle::SidePanelOverride,
            "Side Panel Effect Override",
            state.glass_config.side_panel.enabled,
        ),
    ] {
        if y + 48.0 >= -20.0 && y <= viewport_h + 20.0 {
            compose_toggle_row(
                scene,
                hits,
                Rect::new(x0, y, inner_w, 44.0),
                label,
                enabled,
                UiAction::ToggleGlassBool(toggle),
                state,
                pal,
            );
        }
        y += 50.0;
    }

    if state.glass_config.side_panel.enabled {
        y += 10.0;
        scene.text_styled(
            Rect::new(x0, y, inner_w, 20.0),
            14.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_secondary,
            "Side Panel Effect (overrides above)",
        );
        y += 28.0;
        for (idx, param) in SidePanelParam::ALL.into_iter().enumerate() {
            let col = idx % cols;
            let row = idx / cols;
            let sx = x0 + col as f32 * (col_w + gap);
            let sy = y + row as f32 * 70.0;
            if sy + 64.0 >= -20.0 && sy <= viewport_h + 20.0 {
                let card = Rect::new(sx, sy, col_w, 60.0);
                scene.solid(card, 14.0, pal.surface);
                let val = state.glass_config.side_panel.get(param);
                scene.text_styled(
                    Rect::new(card.x + 14.0, card.y + 9.0, card.w - 86.0, 18.0),
                    13.0,
                    TextWeight::Bold,
                    TextAlign::Left,
                    pal.text_primary,
                    param.label(),
                );
                scene.text_styled(
                    Rect::new(card.x + card.w - 72.0, card.y + 9.0, 58.0, 18.0),
                    12.5,
                    TextWeight::Bold,
                    TextAlign::Right,
                    pal.accent,
                    format!("{val:.2}"),
                );
                compose_slider(
                    scene,
                    hits,
                    Rect::new(card.x + 14.0, card.y + 32.0, card.w - 28.0, 20.0),
                    param.to_fraction(val),
                    UiAction::SetSidePanelParam { param, value: val },
                    true,
                    pal.white,
                );
            }
        }
        y += (SidePanelParam::ALL.len().div_ceil(cols) as f32) * 70.0 + 18.0;
    }
    y
}

fn compose_settings_background(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    x0: f32,
    mut y: f32,
    inner_w: f32,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    scene.text_styled(
        Rect::new(x0, y, inner_w, 20.0),
        14.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_secondary,
        "App Background Mode",
    );
    y += 28.0;
    let mut mx = x0;
    for mode in AppBackgroundMode::ALL {
        let label = mode.label();
        let mw = (label.len() as f32 * 8.4 + 28.0).max(110.0);
        if mx > x0 && mx + mw > x0 + inner_w {
            mx = x0;
            y += 44.0;
        }
        pill_button_base(
            scene,
            hits,
            Rect::new(mx, y, mw, 36.0),
            label,
            UiAction::SetBackgroundMode(mode),
            state.background_config.mode == mode,
            &state.hover,
            pal,
        );
        mx += mw + 10.0;
    }
    y += 54.0;

    pill_button_base(
        scene,
        hits,
        Rect::new(x0, y, 204.0, 38.0),
        "Choose image or video",
        UiAction::ChooseBackgroundImage,
        true,
        &state.hover,
        pal,
    );
    if state.has_custom_background {
        let dx = if inner_w >= 300.0 {
            214.0
        } else {
            y += 46.0;
            0.0
        };
        pill_button_base(
            scene,
            hits,
            Rect::new(x0 + dx, y, 86.0, 38.0),
            "Clear",
            UiAction::ClearBackgroundImage,
            false,
            &state.hover,
            pal,
        );
    }
    y += 54.0;
    let cfg = state.background_config;
    if state.background_video {
        let mut x = x0;
        for (label, mode, w) in [
            ("Loop", BackgroundPlayback::Loop, 82.0),
            ("Reverse", BackgroundPlayback::Reverse, 98.0),
            ("Ping-pong", BackgroundPlayback::PingPong, 116.0),
        ] {
            if x > x0 && x + w > x0 + inner_w {
                x = x0;
                y += 44.0;
            }
            pill_button_base(
                scene,
                hits,
                Rect::new(x, y, w, 36.0),
                label,
                UiAction::SetBackgroundPlayback(mode),
                cfg.playback == mode,
                &state.hover,
                pal,
            );
            x += w + 10.0;
        }
        y += 52.0;
        scene.text_styled(
            Rect::new(x0, y, inner_w, 22.0),
            14.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_primary,
            "Background video quality",
        );
        y += 30.0;
        x = x0;
        for quality in [crate::BackgroundVideoQuality::Original,
            crate::BackgroundVideoQuality::Balanced, crate::BackgroundVideoQuality::Performance] {
            let w = 166.0;
            if x > x0 && x + w > x0 + inner_w {
                x = x0;
                y += 44.0;
            }
            pill_button_base(
                scene, hits, Rect::new(x, y, w, 36.0), quality.label(),
                UiAction::SetBackgroundVideoQuality(quality), cfg.video_quality == quality,
                &state.hover, pal,
            );
            x += w + 10.0;
        }
        y += 52.0;
    }

    let w = inner_w.min(540.0);
    for (label, param, value) in [
        ("Dimming", BackgroundParam::Dim, cfg.dim),
        ("Opacity", BackgroundParam::Opacity, cfg.opacity),
        ("Blur", BackgroundParam::Blur, cfg.blur),
        ("Vibrance", BackgroundParam::Vibrance, cfg.vibrance),
        ("Vignette", BackgroundParam::Vignette, cfg.vignette),
    ] {
        if cfg.mode != AppBackgroundMode::CustomImage && param != BackgroundParam::Dim {
            continue;
        }
        scene.solid(Rect::new(x0, y, w, 62.0), 14.0, pal.surface);
        scene.text_styled(
            Rect::new(x0 + 14.0, y + 10.0, w - 84.0, 18.0),
            13.5,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_primary,
            label,
        );
        scene.text_styled(
            Rect::new(x0 + w - 70.0, y + 10.0, 56.0, 18.0),
            13.0,
            TextWeight::Bold,
            TextAlign::Right,
            pal.accent,
            format!("{:.0}%", value * 100.0),
        );
        compose_slider(
            scene,
            hits,
            Rect::new(x0 + 14.0, y + 34.0, w - 28.0, 20.0),
            value,
            UiAction::SetBackgroundParam(param, value),
            true,
            pal.white,
        );
        y += 72.0;
    }
    y + 32.0
}

fn compose_settings_player_lyrics(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    x0: f32,
    mut y: f32,
    inner_w: f32,
    state: &UiViewState,
    pal: &Palette,
) {
    scene.text_styled(
        Rect::new(x0, y, inner_w, 20.0),
        14.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_secondary,
        "Now Playing Layout",
    );
    y += 28.0;
    let mut lx = x0;
    for layout in PlayerLayout::ALL {
        let label = layout.label();
        let lw = (label.len() as f32 * 8.4 + 28.0).max(96.0);
        if lx + lw > x0 + inner_w && lx > x0 {
            lx = x0;
            y += 42.0;
        }
        pill_button_base(
            scene,
            hits,
            Rect::new(lx, y, lw, 34.0),
            label,
            UiAction::SetPlayerLayout(layout),
            state.player_config.layout == layout,
            &state.hover,
            pal,
        );
        lx += lw + 8.0;
    }
    y += 48.0;

    scene.text_styled(
        Rect::new(x0, y, inner_w, 20.0),
        14.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_secondary,
        "Seek Bar Style",
    );
    y += 28.0;
    let mut sx = x0;
    for style in SliderStyle::ALL {
        let label = style.label();
        let sw = (label.len() as f32 * 8.6 + 28.0).max(86.0);
        pill_button_base(
            scene,
            hits,
            Rect::new(sx, y, sw, 32.0),
            label,
            UiAction::SetSliderStyle(style),
            state.player_config.slider_style == style,
            &state.hover,
            pal,
        );
        sx += sw + 8.0;
    }
    y += 48.0;

    scene.text_styled(
        Rect::new(x0, y, inner_w, 20.0),
        14.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_secondary,
        "Now Playing Options",
    );
    y += 28.0;
    for (toggle, label, enabled) in [
        (
            PlayerToggle::Video,
            "Enable Video",
            state.player_config.video_enabled,
        ),
        (
            PlayerToggle::FullBleed,
            "Full-bleed artwork layout",
            state.player_config.full_bleed,
        ),
        (
            PlayerToggle::GlassBackground,
            "Liquid Glass player controls",
            state.player_config.glass_background,
        ),
        (
            PlayerToggle::ArtworkShadow,
            "Artwork drop shadow",
            state.player_config.artwork_shadow,
        ),
        (
            PlayerToggle::ShowNextTrack,
            "Show Up Next preview",
            state.player_config.show_next_track,
        ),
        (
            PlayerToggle::ShowVolumeBar,
            "Show volume bar",
            state.player_config.show_volume_bar,
        ),
        (
            PlayerToggle::WavySeekBar,
            "Wavy seek bar (Ondulado)",
            state.player_config.wavy_seek_bar,
        ),
    ] {
        compose_toggle_row(
            scene,
            hits,
            Rect::new(x0, y, inner_w.min(580.0), 44.0),
            label,
            enabled,
            UiAction::TogglePlayerOption(toggle),
            state,
            pal,
        );
        y += 50.0;
    }

    y += 14.0;
    scene.text_styled(
        Rect::new(x0, y, inner_w, 20.0),
        14.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_secondary,
        "Lyrics Font & Size",
    );
    y += 28.0;
    let mut fx = x0;
    for font in LyricsFont::ALL {
        let label = font.label();
        let fw = (label.len() as f32 * 8.6 + 28.0).max(82.0);
        pill_button_base(
            scene,
            hits,
            Rect::new(fx, y, fw, 32.0),
            label,
            UiAction::SetLyricsFont(font),
            state.lyrics_config.font == font,
            &state.hover,
            pal,
        );
        fx += fw + 8.0;
    }
    y += 48.0;

    let size_card = Rect::new(x0, y, inner_w.min(580.0), 62.0);
    scene.solid(size_card, 14.0, pal.surface);
    scene.text_styled(
        Rect::new(
            size_card.x + 14.0,
            size_card.y + 10.0,
            size_card.w - 84.0,
            18.0,
        ),
        13.5,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_primary,
        "Lyrics Text Size",
    );
    scene.text_styled(
        Rect::new(
            size_card.x + size_card.w - 70.0,
            size_card.y + 10.0,
            56.0,
            18.0,
        ),
        13.0,
        TextWeight::Bold,
        TextAlign::Right,
        pal.accent,
        format!("{}px", state.lyrics_config.text_size.round() as u32),
    );
    compose_slider(
        scene,
        hits,
        Rect::new(
            size_card.x + 14.0,
            size_card.y + 34.0,
            size_card.w - 28.0,
            20.0,
        ),
        ((state.lyrics_config.text_size - 16.0) / 20.0).clamp(0.0, 1.0),
        UiAction::SetLyricsSize(state.lyrics_config.text_size),
        true,
        pal.white,
    );
    y += 72.0;

    compose_toggle_row(
        scene,
        hits,
        Rect::new(x0, y, inner_w.min(580.0), 44.0),
        "Lyrics Highlight Glow",
        state.lyrics_config.glow,
        UiAction::ToggleLyricsGlow,
        state,
        pal,
    );
    y += 56.0;
    compose_toggle_row(
        scene,
        hits,
        Rect::new(x0, y, inner_w.min(580.0), 44.0),
        "Enable Keyboard Shortcuts",
        state.keyboard_shortcuts_enabled,
        UiAction::ToggleKeyboardShortcuts,
        state,
        pal,
    );
}

#[expect(clippy::too_many_arguments)]
fn compose_settings_equalizer(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    x0: f32,
    mut y: f32,
    inner_w: f32,
    viewport_h: f32,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let max_w = inner_w.min(680.0);

    if y + 24.0 >= -20.0 && y <= viewport_h + 40.0 {
        scene.text_styled(
            Rect::new(x0, y, max_w, 20.0),
            14.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_secondary,
            "Audio Enhancements",
        );
    }
    y += 28.0;

    if y + 48.0 >= -20.0 && y <= viewport_h + 40.0 {
        compose_toggle_row(
            scene,
            hits,
            Rect::new(x0, y, max_w, 44.0),
            "Audio Normalization (-14 LUFS)",
            state.eq.normalization_enabled,
            UiAction::ToggleAudioNormalization,
            state,
            pal,
        );
    }
    y += 52.0;

    if y + 48.0 >= -20.0 && y <= viewport_h + 40.0 {
        compose_toggle_row(
            scene,
            hits,
            Rect::new(x0, y, max_w, 44.0),
            "Dolby Atmos Spatial Audio (JOCForge)",
            state.eq.dolby_atmos_enabled,
            UiAction::ToggleDolbyAtmos,
            state,
            pal,
        );
    }
    y += 56.0;

    if state.eq.dolby_atmos_enabled {
        if y + 24.0 >= -20.0 && y <= viewport_h + 40.0 {
            scene.text_styled(
                Rect::new(x0, y, max_w, 20.0),
                14.0,
                TextWeight::Bold,
                TextAlign::Left,
                pal.text_secondary,
                "Dolby Atmos Profile",
            );
        }
        y += 28.0;
        let mut ax = x0;
        for (i, label) in state.eq.dolby_atmos_mode_labels.iter().enumerate() {
            let aw = (label.len() as f32 * 8.0 + 28.0).max(88.0);
            if ax + aw > x0 + max_w && ax > x0 {
                ax = x0;
                y += 42.0;
            }
            if y + 36.0 >= -20.0 && y <= viewport_h + 40.0 {
                pill_button_base(
                    scene,
                    hits,
                    Rect::new(ax, y, aw, 34.0),
                    label,
                    UiAction::SelectDolbyAtmosMode(i),
                    state.eq.dolby_atmos_mode_index == i,
                    &state.hover,
                    pal,
                );
            }
            ax += aw + 8.0;
        }
        y += 48.0;
    }

    let eq_locked = state.eq.dolby_atmos_enabled;
    let eq_active = state.eq.enabled && !eq_locked;
    let mut locked_hits = Vec::new();
    let eq_hits: &mut Vec<Hit> = if eq_locked { &mut locked_hits } else { hits };

    if eq_locked {
        if y + 24.0 >= -20.0 && y <= viewport_h + 40.0 {
            scene.text_styled(
                Rect::new(x0, y, max_w, 20.0),
                13.0,
                TextWeight::Regular,
                TextAlign::Left,
                pal.text_dim,
                "Manual 10-Band Equalizer and presets are disabled while Dolby Atmos is active.",
            );
        }
        y += 28.0;
    }

    if y + 48.0 >= -20.0 && y <= viewport_h + 40.0 {
        scene.with_opacity(if eq_locked { 0.45 } else { 1.0 }, |scene| {
            compose_toggle_row(
                scene,
                eq_hits,
                Rect::new(x0, y, max_w - 134.0, 44.0),
                "Enable 10-Band Equalizer",
                eq_active,
                UiAction::ToggleEqEnabled,
                state,
                pal,
            );
            pill_button_base(
                scene,
                eq_hits,
                Rect::new(x0 + max_w - 122.0, y + 4.0, 122.0, 36.0),
                "Reset Flat",
                UiAction::ResetEqFlat,
                false,
                &state.hover,
                pal,
            );
        });
    }
    y += 60.0;

    if y + 24.0 >= -20.0 && y <= viewport_h + 40.0 {
        scene.text_styled(
            Rect::new(x0, y, max_w, 20.0),
            14.0,
            TextWeight::Bold,
            TextAlign::Left,
            if eq_locked {
                pal.text_dim
            } else {
                pal.text_secondary
            },
            "Manual Equalizer Presets",
        );
    }
    y += 28.0;
    let mut px = x0;
    for (i, label) in state.eq.preset_labels.iter().enumerate() {
        let pw = (label.len() as f32 * 8.6 + 30.0).max(88.0);
        if y + 36.0 >= -20.0 && y <= viewport_h + 40.0 {
            scene.with_opacity(if eq_locked { 0.42 } else { 1.0 }, |scene| {
                pill_button_base(
                    scene,
                    eq_hits,
                    Rect::new(px, y, pw, 34.0),
                    label,
                    UiAction::SelectEqPreset(i),
                    !eq_locked && state.eq.preset_index == i,
                    &state.hover,
                    pal,
                );
            });
        }
        px += pw + 10.0;
    }
    y += 50.0;

    if y + 24.0 >= -20.0 && y <= viewport_h + 40.0 {
        scene.text_styled(
            Rect::new(x0, y, max_w, 20.0),
            14.0,
            TextWeight::Bold,
            TextAlign::Left,
            if eq_locked {
                pal.text_dim
            } else {
                pal.text_secondary
            },
            "10-Band Frequency Controls (-12 dB to +12 dB)",
        );
    }
    y += 28.0;

    let freqs = [
        "31 Hz", "62 Hz", "125 Hz", "250 Hz", "500 Hz", "1 kHz", "2 kHz", "4 kHz", "8 kHz",
        "16 kHz",
    ];
    let cols = if max_w >= 560.0 { 2 } else { 1 };
    let gap = 14.0;
    let col_w = ((max_w - gap * (cols as f32 - 1.0)) / cols as f32).max(220.0);
    for (band, &gain) in state.eq.gains.iter().enumerate() {
        let col = band % cols;
        let row = band / cols;
        let sx = x0 + col as f32 * (col_w + gap);
        let sy = y + row as f32 * 64.0;
        if sy + 58.0 >= -20.0 && sy <= viewport_h + 40.0 {
            scene.with_opacity(if eq_locked { 0.42 } else { 1.0 }, |scene| {
                let card = Rect::new(sx, sy, col_w, 56.0);
                scene.solid(card, 14.0, pal.surface);
                scene.text_styled(
                    Rect::new(card.x + 14.0, card.y + 8.0, 74.0, 18.0),
                    13.0,
                    TextWeight::Bold,
                    TextAlign::Left,
                    if eq_active {
                        pal.text_primary
                    } else {
                        pal.text_dim
                    },
                    freqs[band],
                );
                scene.text_styled(
                    Rect::new(card.x + card.w - 76.0, card.y + 8.0, 62.0, 18.0),
                    12.5,
                    TextWeight::Bold,
                    TextAlign::Right,
                    if gain.abs() > 0.05 && eq_active {
                        pal.accent
                    } else {
                        pal.text_secondary
                    },
                    format!("{:+.1} dB", gain),
                );
                let frac = ((gain + 12.0) / 24.0).clamp(0.0, 1.0);
                compose_slider(
                    scene,
                    eq_hits,
                    Rect::new(card.x + 14.0, card.y + 30.0, card.w - 28.0, 20.0),
                    frac,
                    UiAction::SetEqBand { band, gain },
                    eq_active,
                    if eq_active {
                        pal.accent
                    } else {
                        pal.text_dim
                    },
                );
            });
        }
    }
    y += (10usize.div_ceil(cols) as f32) * 64.0 + 18.0;

    if y + 48.0 >= -20.0 && y <= viewport_h + 40.0 {
        let fade_label = if state.eq.crossfade_ms == 0 {
            "Crossfade: Off (Click to cycle)".to_owned()
        } else {
            format!(
                "Crossfade: {}s (Click to cycle)",
                state.eq.crossfade_ms / 1000
            )
        };
        pill_button_base(
            scene,
            hits,
            Rect::new(x0, y, 260.0, 38.0),
            &fade_label,
            UiAction::ToggleCrossfade,
            state.eq.crossfade_ms > 0,
            &state.hover,
            pal,
        );
    }
    y += 58.0;

    if y + 24.0 >= -20.0 && y <= viewport_h + 40.0 {
        scene.text_styled(
            Rect::new(x0, y, max_w, 20.0),
            14.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_secondary,
            "Audio Streaming Quality",
        );
    }
    y += 28.0;
    let mut qx = x0;
    for q in AudioQualityPref::ALL {
        let label = format!("{} - {}", q.label(), q.detail());
        let qw = (label.len() as f32 * 7.6 + 28.0).max(120.0);
        if qx + qw > x0 + max_w && qx > x0 {
            qx = x0;
            y += 42.0;
        }
        if y + 36.0 >= -20.0 && y <= viewport_h + 40.0 {
            pill_button_base(
                scene,
                hits,
                Rect::new(qx, y, qw, 34.0),
                &label,
                UiAction::SetAudioQuality(q),
                state.audio_quality == q,
                &state.hover,
                pal,
            );
        }
        qx += qw + 8.0;
    }
    y += 54.0;

    y = compose_output_device_picker(scene, hits, x0, y, max_w, viewport_h, state, pal);
    y + 24.0
}

fn compose_output_device_picker(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    x0: f32,
    mut y: f32,
    max_w: f32,
    viewport_h: f32,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    if y + 36.0 >= -20.0 && y <= viewport_h + 40.0 {
        scene.text_styled(
            Rect::new(x0, y + 6.0, max_w - 110.0, 20.0),
            14.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_secondary,
            "Audio Output Device",
        );
        pill_button_base(
            scene,
            hits,
            Rect::new(x0 + max_w - 96.0, y, 96.0, 30.0),
            "Refresh",
            UiAction::RefreshAudioOutputDevices,
            false,
            &state.hover,
            pal,
        );
    }
    y += 38.0;

    let mut dx = x0;
    let default_w = 138.0;
    if y + 36.0 >= -20.0 && y <= viewport_h + 40.0 {
        pill_button_base(
            scene,
            hits,
            Rect::new(dx, y, default_w, 34.0),
            "System Default",
            UiAction::SelectAudioOutputDevice(None),
            state.eq.selected_output_device.is_none(),
            &state.hover,
            pal,
        );
    }
    dx += default_w + 8.0;

    for device in &state.eq.output_devices {
        let short_label = if device.chars().count() > 36 {
            let mut s: String = device.chars().take(33).collect();
            s.push_str("...");
            s
        } else {
            device.clone()
        };
        let dw = (short_label.len() as f32 * 7.4 + 26.0).clamp(110.0, max_w);
        if dx + dw > x0 + max_w && dx > x0 {
            dx = x0;
            y += 42.0;
        }
        if y + 36.0 >= -20.0 && y <= viewport_h + 40.0 {
            let selected = state.eq.selected_output_device.as_deref() == Some(device.as_str());
            pill_button_base(
                scene,
                hits,
                Rect::new(dx, y, dw, 34.0),
                &short_label,
                UiAction::SelectAudioOutputDevice(Some(device.clone())),
                selected,
                &state.hover,
                pal,
            );
        }
        dx += dw + 8.0;
    }
    y + 46.0
}

fn compose_settings_discord(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    x0: f32,
    mut y: f32,
    inner_w: f32,
    viewport_h: f32,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let max_w = inner_w.min(680.0);

    if y + 96.0 >= -20.0 && y <= viewport_h + 40.0 {
        let card = Rect::new(x0, y, max_w, 86.0);
        scene.solid(card, 16.0, pal.surface);
        scene.text_styled(
            Rect::new(card.x + 18.0, card.y + 16.0, card.w - 36.0, 22.0),
            16.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_primary,
            "Discord Integration",
        );
        let status_text = if state.discord.rpc_status.is_empty() {
            if state.discord.rpc_enabled {
                "Rich Presence: Waiting for Discord"
            } else {
                "Rich Presence: Disabled"
            }
        } else {
            state.discord.rpc_status.as_str()
        };
        scene.text_styled(
            Rect::new(card.x + 18.0, card.y + 44.0, card.w - 36.0, 20.0),
            13.5,
            TextWeight::Regular,
            TextAlign::Left,
            if state.discord.rpc_enabled {
                pal.accent
            } else {
                pal.text_secondary
            },
            status_text,
        );
    }
    y += 102.0;

    if y + 48.0 >= -20.0 && y <= viewport_h + 40.0 {
        compose_toggle_row(
            scene,
            hits,
            Rect::new(x0, y, max_w, 44.0),
            "Enable Discord Rich Presence",
            state.discord.rpc_enabled,
            UiAction::ToggleDiscordRpc,
            state,
            pal,
        );
    }
    y += 56.0;

    if y + 48.0 >= -20.0 && y <= viewport_h + 40.0 {
        compose_toggle_row(
            scene,
            hits,
            Rect::new(x0, y, max_w, 44.0),
            "Disable music during Discord streams",
            state.discord.mute_on_stream,
            UiAction::ToggleDiscordMuteOnStream,
            state,
            pal,
        );
    }
    y += 52.0;

    if y + 44.0 >= -20.0 && y <= viewport_h + 40.0 {
        let stream_note = if !state.discord.mute_on_stream {
            "Automatically mutes YT-Reflect while a Discord screen share or Go Live stream is active."
        } else if state.discord.stream_detected {
            "Active Discord stream detected: music output is currently muted."
        } else {
            "Stream privacy active: monitoring Discord for active screen shares."
        };
        scene.text_styled(
            Rect::new(x0 + 4.0, y, max_w - 8.0, 36.0),
            13.0,
            TextWeight::Regular,
            TextAlign::Left,
            if state.discord.stream_detected {
                pal.accent
            } else {
                pal.text_secondary
            },
            stream_note,
        );
    }
    y += 48.0;

    if y + 36.0 >= -20.0 && y <= viewport_h + 40.0 {
        scene.text_styled(
            Rect::new(x0 + 4.0, y, max_w - 8.0, 34.0),
            12.5,
            TextWeight::Regular,
            TextAlign::Left,
            pal.text_dim,
            "Tip: To keep listening privately while streaming, select a secondary output device below that Discord does not capture.",
        );
    }
    y += 42.0;

    y = compose_output_device_picker(scene, hits, x0, y, max_w, viewport_h, state, pal);
    y + 24.0
}

#[expect(clippy::too_many_arguments)]
fn compose_toggle_row(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    rect: Rect,
    label: &str,
    enabled: bool,
    action: UiAction,
    state: &UiViewState,
    pal: &Palette,
) {
    let prev_layer = scene.layer();
    let in_base_visible =
        prev_layer == Layer::Base && rect.y >= 58.0 && rect.y + rect.h <= pal.dock_top;
    let hovered = is_hovered(&state.hover, &action);
    let row_bg = if hovered {
        [
            (pal.surface[0] + 0.035).min(1.0),
            (pal.surface[1] + 0.035).min(1.0),
            (pal.surface[2] + 0.045).min(1.0),
            (pal.surface[3] + 0.06).min(1.0),
        ]
    } else {
        pal.surface
    };
    scene.solid(rect, 14.0, row_bg);
    let t = toggle_action_key(&action)
        .and_then(|key| state.toggle_positions.and_then(|map| map.get(&key).copied()))
        .unwrap_or(if enabled { 1.0 } else { 0.0 })
        .clamp(0.0, 1.0);
    let off_col = color(0x2B303E, 1.0);
    let on_col = pal.switch_green;
    let track_col = [
        off_col[0] + (on_col[0] - off_col[0]) * t,
        off_col[1] + (on_col[1] - off_col[1]) * t,
        off_col[2] + (on_col[2] - off_col[2]) * t,
        off_col[3] + (on_col[3] - off_col[3]) * t,
    ];
    let sw = Rect::new(rect.x + rect.w - 64.0, rect.y + 10.0, 50.0, 24.0);
    scene.solid(sw, 12.0, track_col);
    let motion = (t * (1.0 - t) * 4.0).clamp(0.0, 1.0);
    let base_knob_w = 30.0;
    let knob_w = base_knob_w + 5.0 * motion;
    let knob_h = 28.0 - 1.5 * motion;
    let off_cx = sw.x - 3.0 + base_knob_w * 0.5;
    let on_cx = sw.x + sw.w - base_knob_w + 3.0 + base_knob_w * 0.5;
    let knob_cx = off_cx + (on_cx - off_cx) * t;
    let knob_rect = Rect::new(
        knob_cx - knob_w * 0.5,
        sw.y + sw.h * 0.5 - knob_h * 0.5,
        knob_w,
        knob_h,
    );
    if in_base_visible {
        scene.glass_styled(Glass {
            bounds: knob_rect,
            radius: knob_h * 0.5,
            tint: color(0xFFFFFF, 0.18 + 0.06 * t),
            lens: 18.0,
            rim: 0.42,
            saturation: 1.75,
            aberration: 0.075,
            shadow: 0.28,
            is_side_panel: false,
        });
        scene.set_layer(Layer::Overlay);
        scene.border(
            knob_rect,
            knob_h * 0.5,
            1.0,
            color(0xFFFFFF, 0.28 + 0.14 * t),
        );
    } else {
        scene.solid(knob_rect, knob_h * 0.5, pal.white);
    }
    scene.text_styled(
        Rect::new(rect.x + 14.0, rect.y + 13.0, rect.w - 92.0, 18.0),
        13.5,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_primary,
        label,
    );
    if in_base_visible {
        scene.set_layer(prev_layer);
    }
    hits.push(Hit {
        bounds: rect,
        action,
    });
}

fn compose_floating_player_dock(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    rect: Rect,
    state: &UiViewState,
    pal: &Palette,
) {
    if state.glass_config.glass_mini_player {
        scene.glass_styled(Glass {
            bounds: rect,
            radius: rect.h * 0.5,
            tint: pal.glass_dark,
            lens: 20.0,
            rim: 0.22,
            saturation: 1.55,
            aberration: 0.06,
            shadow: 0.42,
            is_side_panel: false,
        });
    } else {
        scene.solid(rect, rect.h * 0.5, color(0x11131A, 0.96));
    }
    hits.push(Hit {
        bounds: rect,
        action: UiAction::OpenNowPlaying,
    });

    let cy = rect.y + (rect.h - 30.0) * 0.5;
    let mut lx = rect.x + 16.0;
    for (icon, action, active) in [
        (Icon::Shuffle, UiAction::ToggleShuffle, state.shuffle),
        (Icon::Previous, UiAction::Previous, false),
        (
            if state.playback.playing {
                Icon::Pause
            } else {
                Icon::Play
            },
            UiAction::TogglePlay,
            false,
        ),
        (Icon::Next, UiAction::Next, false),
        (
            if state.playback.repeat_mode == 2 {
                Icon::RepeatOne
            } else {
                Icon::Repeat
            },
            UiAction::ToggleRepeat,
            state.playback.repeat_mode > 0,
        ),
    ] {
        let btn = Rect::new(lx, cy, 30.0, 30.0);
        if is_hovered(&state.hover, &action) {
            scene.solid(btn, 15.0, color(0xFFFFFF, 0.12));
        }
        scene.icon(
            btn.inset(6.0),
            icon,
            if active { pal.accent } else { pal.white },
        );
        hits.push(Hit {
            bounds: btn,
            action,
        });
        lx += 30.0;
    }

    let art_x = lx + 10.0;
    let art_r = Rect::new(art_x, rect.y + 10.0, 44.0, 44.0);
    scene.artwork_or_image(art_r, 10.0, state.playback.image);
    hits.push(Hit {
        bounds: art_r,
        action: UiAction::OpenNowPlaying,
    });

    let right_cluster_w = if rect.w >= 720.0 { 268.0 } else { 196.0 };
    let mid_x = art_r.x + art_r.w + 12.0;
    let mid_w = (rect.x + rect.w - right_cluster_w - mid_x - 10.0).max(80.0);
    let time_width = if state.playback.duration_ns >= 3_600_000_000_000 {
        102.0_f32
    } else {
        72.0
    }
    .min(mid_w - 24.0);
    let title = if state.playback.title.is_empty() {
        "Not Playing"
    } else {
        &state.playback.title
    };
    let artist = if state.playback.artist.is_empty() {
        "Select a song"
    } else {
        &state.playback.artist
    };
    scene.text_styled(
        Rect::new(mid_x, rect.y + 11.0, mid_w - time_width, 18.0),
        13.5,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_primary,
        title,
    );
    scene.text_styled(
        Rect::new(mid_x, rect.y + 29.0, mid_w - time_width, 14.0),
        11.5,
        TextWeight::Regular,
        TextAlign::Left,
        pal.text_secondary,
        artist,
    );
    let time_str = format!(
        "{}/{}",
        format_time(state.playback.position_ns),
        format_duration(&state.playback)
    );
    scene.text_styled(
        Rect::new(mid_x + mid_w - time_width, rect.y + 22.0, time_width, 14.0),
        11.0,
        TextWeight::Bold,
        TextAlign::Right,
        pal.text_secondary,
        time_str,
    );
    hits.push(Hit {
        bounds: Rect::new(mid_x, rect.y + 6.0, mid_w, 34.0),
        action: UiAction::OpenNowPlaying,
    });

    let duration = state.playback.duration_ns;
    let progress = state.preview_seek.unwrap_or_else(|| {
        if duration > 0 {
            (state.playback.position_ns as f64 / duration as f64) as f32
        } else {
            0.0
        }
    });
    let seek_r = Rect::new(mid_x, rect.y + 44.0, mid_w, 14.0);
    if state.player_config.wavy_seek_bar && duration > 0 {
        compose_wavy_slider(
            scene,
            hits,
            seek_r,
            progress,
            state.anim.wave_phase,
            UiAction::Seek(0.0),
            pal.white,
        );
    } else {
        compose_slider(
            scene,
            hits,
            seek_r,
            progress,
            UiAction::Seek(0.0),
            duration > 0,
            pal.white,
        );
    }

    let mut rx = rect.x + rect.w - right_cluster_w;
    for (icon, action, active) in [
        (
            if state.playback.liked {
                Icon::HeartFilled
            } else {
                Icon::Heart
            },
            UiAction::ToggleLike,
            state.playback.liked,
        ),
        (
            Icon::Lyrics,
            UiAction::SetDrawer(if state.drawer == DrawerTab::Lyrics {
                DrawerTab::None
            } else {
                DrawerTab::Lyrics
            }),
            state.drawer == DrawerTab::Lyrics,
        ),
        (
            Icon::Queue,
            UiAction::SetDrawer(if state.drawer == DrawerTab::Queue {
                DrawerTab::None
            } else {
                DrawerTab::Queue
            }),
            state.drawer == DrawerTab::Queue,
        ),
        (Icon::Expand, UiAction::OpenNowPlaying, false),
    ] {
        let btn = Rect::new(rx, cy, 30.0, 30.0);
        if is_hovered(&state.hover, &action) {
            scene.solid(btn, 15.0, color(0xFFFFFF, 0.12));
        }
        scene.icon(
            btn.inset(6.0),
            icon,
            if active { pal.accent } else { pal.white },
        );
        hits.push(Hit {
            bounds: btn,
            action,
        });
        rx += 32.0;
    }

    let mute_r = Rect::new(rx + 2.0, cy, 28.0, 30.0);
    scene.icon(
        mute_r.inset(5.0),
        if state.playback.muted || state.playback.volume <= 0.001 {
            Icon::VolumeMute
        } else {
            Icon::VolumeHigh
        },
        pal.white,
    );
    hits.push(Hit {
        bounds: mute_r,
        action: UiAction::ToggleMute,
    });
    let vol_w = (rect.x + rect.w - (rx + 34.0) - 18.0).max(36.0);
    compose_slider(
        scene,
        hits,
        Rect::new(rx + 34.0, rect.y + 22.0, vol_w, 20.0),
        if state.playback.muted {
            0.0
        } else {
            state.playback.volume
        },
        UiAction::Volume(0.0),
        true,
        pal.white,
    );
}

fn compose_context_menu(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    width: f32,
    height: f32,
    menu: &UiContextMenu,
    state: &UiViewState,
    pal: &Palette,
) {
    hits.push(Hit {
        bounds: Rect::new(0.0, 0.0, width, height),
        action: UiAction::CloseContextMenu,
    });

    let items: Vec<(Icon, &str, UiAction)> = vec![
        (
            Icon::Queue,
            "Play next",
            UiAction::ContextPlayNext(menu.track_id.clone()),
        ),
        (
            Icon::Plus,
            "Add to queue",
            UiAction::ContextAddToQueue(menu.track_id.clone()),
        ),
        (
            Icon::Radio,
            "Start radio",
            UiAction::ContextStartRadio(menu.track_id.clone()),
        ),
        (Icon::Info, "Track insights", UiAction::OpenNowPlaying),
        (
            if menu.liked {
                Icon::HeartFilled
            } else {
                Icon::Heart
            },
            if menu.liked {
                "Remove from Liked Songs"
            } else {
                "Add to Liked Songs"
            },
            UiAction::ContextToggleLike(menu.track_id.clone()),
        ),
        (
            Icon::Folder,
            "Add to playlist",
            UiAction::OpenPlaylistPicker(menu.track_id.clone()),
        ),
        (
            Icon::Mic,
            "Go to artist",
            UiAction::ContextGoToArtist(
                menu.artist_id
                    .clone()
                    .unwrap_or_else(|| menu.artist.clone()),
            ),
        ),
        (
            Icon::Library,
            "Go to album",
            UiAction::ContextGoToAlbum(
                menu.album_id
                    .clone()
                    .unwrap_or_else(|| menu.track_id.clone()),
            ),
        ),
    ];

    let pop = (0.84 + 0.16 * state.anim.context_pop.value).clamp(0.78, 1.06);
    let menu_w = 248.0 * pop;
    let row_h = 38.0;
    let menu_h = (items.len() as f32 * row_h + 16.0) * pop;
    let mx = menu.x.clamp(16.0, (width - menu_w - 16.0).max(16.0));
    let my = menu.y.clamp(64.0, (height - menu_h - 16.0).max(64.0));
    let rect = Rect::new(mx, my, menu_w, menu_h);

    scene.glass_styled(Glass {
        bounds: rect,
        radius: 20.0,
        tint: color(state.glass_config.surface_tint, 0.62),
        lens: 20.0,
        rim: 0.24,
        saturation: 1.55,
        aberration: 0.055,
        shadow: 0.48,
        is_side_panel: false,
    });

    for (i, (icon, label, action)) in items.into_iter().enumerate() {
        let row_r = Rect::new(
            rect.x + 8.0,
            rect.y + 8.0 + i as f32 * row_h * pop,
            rect.w - 16.0,
            row_h * pop,
        );
        if is_hovered(&state.hover, &action) {
            scene.solid(row_r, 12.0, color(0xFFFFFF, 0.12));
        }
        scene.icon(
            Rect::new(row_r.x + 12.0, row_r.y + (row_r.h - 18.0) * 0.5, 18.0, 18.0),
            icon,
            pal.text_primary,
        );
        scene.text_styled(
            Rect::new(
                row_r.x + 40.0,
                row_r.y + (row_r.h - 16.0) * 0.5,
                row_r.w - 48.0,
                16.0,
            ),
            13.5,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_primary,
            label,
        );
        hits.push(Hit {
            bounds: row_r,
            action,
        });
    }
}

fn compose_playlist_picker(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    width: f32,
    height: f32,
    track_id: &str,
    state: &UiViewState,
    pal: &Palette,
) {
    scene.solid(
        Rect::new(0.0, 0.0, width, height),
        0.0,
        color(0x030407, 0.52),
    );
    hits.push(Hit {
        bounds: Rect::new(0.0, 0.0, width, height),
        action: UiAction::ClosePlaylistPicker,
    });

    let modal_w = 340.0_f32.min(width - 36.0);
    let rows = state.playlists.len().min(7);
    let modal_h = (114.0 + rows.max(1) as f32 * 48.0).min(height - 80.0);
    let rect = Rect::new(
        (width - modal_w) * 0.5,
        (height - modal_h) * 0.5,
        modal_w,
        modal_h,
    );
    scene.glass_styled(Glass {
        bounds: rect,
        radius: 22.0,
        tint: color(state.glass_config.surface_tint, 0.72),
        lens: 20.0,
        rim: 0.24,
        saturation: 1.55,
        aberration: 0.055,
        shadow: 0.54,
        is_side_panel: false,
    });
    scene.text_styled(
        Rect::new(rect.x + 18.0, rect.y + 18.0, rect.w - 64.0, 22.0),
        17.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_primary,
        "Add to playlist",
    );
    let close_r = Rect::new(rect.x + rect.w - 44.0, rect.y + 14.0, 30.0, 30.0);
    scene.solid(close_r, 15.0, color(0xFFFFFF, 0.10));
    scene.icon(close_r.inset(7.0), Icon::Close, pal.white);
    hits.push(Hit {
        bounds: close_r,
        action: UiAction::ClosePlaylistPicker,
    });

    let mut y = rect.y + 56.0;
    if state.playlists.is_empty() {
        scene.text_styled(
            Rect::new(rect.x + 18.0, y + 6.0, rect.w - 36.0, 20.0),
            13.5,
            TextWeight::Regular,
            TextAlign::Left,
            pal.text_secondary,
            "Sign in with Google or create a playlist first.",
        );
        y += 44.0;
    } else {
        for pl in state.playlists.iter().take(rows) {
            let row = Rect::new(rect.x + 12.0, y, rect.w - 24.0, 42.0);
            let action = UiAction::AddTrackToPlaylist {
                playlist_id: pl.id.clone(),
                track_id: track_id.to_owned(),
            };
            if is_hovered(&state.hover, &action) {
                scene.solid(row, 12.0, color(0xFFFFFF, 0.12));
            }
            scene.image(
                Rect::new(row.x + 6.0, row.y + 5.0, 32.0, 32.0),
                8.0,
                pl.image,
            );
            scene.text_styled(
                Rect::new(row.x + 48.0, row.y + 12.0, row.w - 58.0, 18.0),
                13.5,
                TextWeight::Bold,
                TextAlign::Left,
                pal.text_primary,
                &pl.title,
            );
            hits.push(Hit {
                bounds: row,
                action,
            });
            y += 48.0;
        }
    }

    pill_button_base(
        scene,
        hits,
        Rect::new(rect.x + 16.0, y + 6.0, rect.w - 32.0, 36.0),
        "+ New Playlist",
        UiAction::ToggleNewPlaylist,
        false,
        &state.hover,
        pal,
    );
}

#[expect(clippy::too_many_arguments)]
fn compose_now_playing(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    width: f32,
    height: f32,
    active_drawer: DrawerTab,
    drawer_anim: f32,
    state: &UiViewState,
    pal: &Palette,
) -> (f32, Option<Rect>) {
    scene.set_layer(Layer::Base);
    let full = Rect::new(0.0, 0.0, width, height);
    let layout = state.player_config.layout;
    let is_hero = layout == PlayerLayout::Hero || state.player_config.full_bleed;
    if state.playback.mode == NowPlayingMode::Lyrics {
        scene.set_layer(Layer::Base);
        scene.artwork_or_image(full, 0.0, state.playback.image);
        scene.backdrop_blur(full, 1.0, 1.45, color(0x05070B, 0.38));
        scene.set_layer(Layer::Overlay);
        return (
            compose_cinema_lyrics(scene, hits, width, height, state, pal),
            None,
        );
    }

    if is_hero {
        scene.artwork_or_image(full, 0.0, state.playback.image);
        scene.edge_blur(
            Rect::new(0.0, height * 0.42, width, height * 0.58),
            -1.0,
            0.94,
        );
        scene.solid(full, 0.0, color(0x05070B, 0.34));
    } else if state.player_config.glass_background {
        scene.artwork_or_image(full, 0.0, state.playback.image);
        scene.backdrop_blur(full, 1.0, 1.32, color(0x06080D, 0.48));
    } else {
        scene.solid(full, 0.0, pal.bg);
    }

    let has_drawer = active_drawer != DrawerTab::None && width >= 860.0 && drawer_anim > 0.01;
    let full_drawer_w = (width * 0.40).clamp(320.0, 460.0);
    let drawer_shift = if has_drawer {
        (full_drawer_w + 24.0) * drawer_anim.clamp(0.0, 1.06)
    } else {
        0.0
    };
    let area_w = (width - drawer_shift).max(360.0);
    let is_apple_v2 = layout == PlayerLayout::AppleMusicV2;
    let is_compact = layout == PlayerLayout::Compact;
    let col_w = if is_compact {
        (area_w - 64.0).min(410.0)
    } else if is_apple_v2 {
        (area_w - 48.0).min(540.0)
    } else {
        (area_w - 48.0).min(480.0)
    };
    let video_enabled = state.player_config.video_enabled;
    let effective_mode = if video_enabled || state.playback.mode != NowPlayingMode::Video {
        state.playback.mode
    } else {
        NowPlayingMode::Song
    };
    let slide_x = if effective_mode == NowPlayingMode::Video {
        0.0
    } else {
        state.anim.mode_slide.value * 12.0
    };
    let col_x = (area_w - col_w) * 0.5 + slide_x;

    let np_pop = state.anim.now_playing_pop.value;
    let enter_y = (1.0 - np_pop) * 28.0;
    let art_scale = (0.90 + 0.10 * np_pop) * state.anim.art_pop.value;

    let bar_y = height - 56.0 + enter_y * 0.35;
    let vol_y = bar_y - 46.0;
    let transport_y = if state.player_config.show_volume_bar {
        vol_y - 72.0
    } else {
        bar_y - 76.0
    };
    let time_y = transport_y - 38.0;
    let scrub_y = time_y - 26.0;
    let info_y = scrub_y - 66.0;
    let art_y = 68.0;
    let art_avail = (info_y - art_y - 18.0).max(96.0);

    scene.set_layer(Layer::Overlay);

    if is_compact {
        let card = Rect::new(
            col_x - 22.0,
            62.0 + enter_y * 0.3,
            col_w + 44.0,
            (height - 82.0).max(320.0),
        );
        scene.glass_styled(Glass {
            bounds: card,
            radius: 28.0,
            tint: color(state.glass_config.surface_tint, 0.48),
            lens: 20.0,
            rim: 0.24,
            saturation: 1.45,
            aberration: 0.045,
            shadow: 0.42,
            is_side_panel: false,
        });
    }

    let mut video_viewport = None;
    if effective_mode == NowPlayingMode::Video {
        let max_w = (area_w - 84.0).clamp(280.0, 760.0);
        let max_h = art_avail.max(160.0);
        let vw = max_w.min(max_h * (16.0 / 9.0));
        let vh = vw * (9.0 / 16.0);
        let vx = (area_w - vw) * 0.5;
        let vy = art_y + (art_avail - vh) * 0.5;
        let vrect = Rect::new(vx, vy, vw, vh);
        let wide_enough = vw >= 200.0 && vh >= 200.0;
        let opacity = smooth_opacity((1.0 - state.anim.mode_slide.value.abs()).clamp(0.0, 1.0))
            * np_pop.clamp(0.0, 1.0);
        scene.with_opacity(opacity, |scene| {
            scene.shadow(Rect::new(vx, vy + 8.0, vw, vh), 18.0, 22.0, 0.50);
            scene.solid(vrect, 18.0, color(0x06080D, 1.0));
            scene.border(vrect, 18.0, 1.5, color(0xFFFFFF, 0.16));
            if !state.playback.has_track || !wide_enough {
                scene.text_styled(
                    Rect::new(vx + 20.0, vy + vh * 0.5 - 12.0, vw - 40.0, 24.0),
                    15.0,
                    TextWeight::Bold,
                    TextAlign::Center,
                    pal.text_secondary,
                    if wide_enough {
                        "Play a YouTube Music song to watch its video"
                    } else {
                        "Enlarge the window to watch video"
                    },
                );
            }
        });
        if wide_enough && opacity >= 0.94 {
            video_viewport = Some(vrect);
        }
    } else if !is_hero {
        let max_art = if is_apple_v2 {
            420.0
        } else if is_compact {
            280.0
        } else {
            360.0
        };
        let base_size = art_avail.min(col_w - 16.0).min(max_art);
        let art_size = (base_size * art_scale).clamp(80.0, base_size * 1.12);
        let art_x = col_x + (col_w - art_size) * 0.5;
        let art_top = art_y + (art_avail - art_size) * 0.5 + enter_y * 0.5;
        let radius = match layout {
            PlayerLayout::Vinyl => art_size * 0.5,
            PlayerLayout::AppleMusicV2 => 18.0,
            PlayerLayout::Compact => 16.0,
            _ => 24.0,
        };
        if state.player_config.artwork_shadow {
            scene.shadow(
                Rect::new(art_x, art_top + 10.0, art_size, art_size),
                radius,
                26.0,
                0.54,
            );
        }
        if layout == PlayerLayout::Vinyl {
            let rim = Rect::new(art_x - 8.0, art_top - 8.0, art_size + 16.0, art_size + 16.0);
            scene.solid(rim, (art_size + 16.0) * 0.5, color(0x0A0C12, 0.96));
            scene.border(rim, (art_size + 16.0) * 0.5, 2.0, color(0xFFFFFF, 0.14));
            scene.artwork_or_image(
                Rect::new(art_x, art_top, art_size, art_size),
                radius,
                state.playback.image,
            );
            let groove = Rect::new(
                art_x + art_size * 0.14,
                art_top + art_size * 0.14,
                art_size * 0.72,
                art_size * 0.72,
            );
            scene.border(groove, groove.w * 0.5, 1.0, color(0xFFFFFF, 0.10));
            let hole_s = (art_size * 0.16).clamp(24.0, 56.0);
            let hole = Rect::new(
                art_x + (art_size - hole_s) * 0.5,
                art_top + (art_size - hole_s) * 0.5,
                hole_s,
                hole_s,
            );
            scene.solid(hole, hole_s * 0.5, color(0x0A0C12, 0.94));
            scene.border(hole, hole_s * 0.5, 2.0, color(0xFFFFFF, 0.24));
            let dot_r = art_size * 0.34;
            let dx = art_x + art_size * 0.5 + state.anim.vinyl_angle.cos() * dot_r - 4.0;
            let dy = art_top + art_size * 0.5 + state.anim.vinyl_angle.sin() * dot_r - 4.0;
            scene.solid(Rect::new(dx, dy, 8.0, 8.0), 4.0, color(0xFFFFFF, 0.34));
        } else {
            scene.artwork_or_image(
                Rect::new(art_x, art_top, art_size, art_size),
                radius,
                state.playback.image,
            );
        }
    }

    glass_circle_button(
        scene,
        hits,
        Rect::new(22.0, 18.0, 42.0, 42.0),
        Icon::Back,
        UiAction::CloseNowPlaying,
        false,
        &state.hover,
        pal,
    );

    let seg_w = if video_enabled { 246.0 } else { 172.0 };
    let seg_h = 36.0;
    let seg_rect = Rect::new((area_w - seg_w) * 0.5, 20.0, seg_w, seg_h);
    scene.glass_styled(Glass {
        bounds: seg_rect,
        radius: 18.0,
        tint: color(state.glass_config.surface_tint, 0.44),
        lens: 16.0,
        rim: 0.22,
        saturation: 1.50,
        aberration: 0.045,
        shadow: 0.24,
        is_side_panel: false,
    });
    if video_enabled {
        let third_w = (seg_w - 6.0) / 3.0;
        let song_rect = Rect::new(seg_rect.x + 3.0, seg_rect.y + 3.0, third_w, seg_h - 6.0);
        let video_rect = Rect::new(
            seg_rect.x + 3.0 + third_w,
            seg_rect.y + 3.0,
            third_w,
            seg_h - 6.0,
        );
        let lyrics_seg_rect = Rect::new(
            seg_rect.x + 3.0 + third_w * 2.0,
            seg_rect.y + 3.0,
            third_w,
            seg_h - 6.0,
        );
        let active_seg = match effective_mode {
            NowPlayingMode::Song => song_rect,
            NowPlayingMode::Video => video_rect,
            NowPlayingMode::Lyrics => lyrics_seg_rect,
        };
        scene.solid(
            active_seg,
            15.0,
            color(
                state.glass_config.pill_color,
                state.glass_config.pill_opacity.clamp(0.14, 0.45),
            ),
        );
        for (r, label, mode) in [
            (song_rect, "Song", NowPlayingMode::Song),
            (video_rect, "Video", NowPlayingMode::Video),
            (lyrics_seg_rect, "Lyrics", NowPlayingMode::Lyrics),
        ] {
            scene.text_styled(
                Rect::new(r.x, r.y + 7.0, r.w, 18.0),
                13.0,
                TextWeight::Bold,
                TextAlign::Center,
                pal.text_primary,
                label,
            );
            hits.push(Hit {
                bounds: r,
                action: UiAction::SetNowPlayingMode(mode),
            });
        }
    } else {
        let half_w = (seg_w - 6.0) * 0.5;
        let song_rect = Rect::new(seg_rect.x + 3.0, seg_rect.y + 3.0, half_w, seg_h - 6.0);
        let lyrics_seg_rect = Rect::new(
            seg_rect.x + 3.0 + half_w,
            seg_rect.y + 3.0,
            half_w,
            seg_h - 6.0,
        );
        let active_seg = match effective_mode {
            NowPlayingMode::Lyrics => lyrics_seg_rect,
            _ => song_rect,
        };
        scene.solid(
            active_seg,
            15.0,
            color(
                state.glass_config.pill_color,
                state.glass_config.pill_opacity.clamp(0.14, 0.45),
            ),
        );
        for (r, label, mode) in [
            (song_rect, "Song", NowPlayingMode::Song),
            (lyrics_seg_rect, "Lyrics", NowPlayingMode::Lyrics),
        ] {
            scene.text_styled(
                Rect::new(r.x, r.y + 7.0, r.w, 18.0),
                13.0,
                TextWeight::Bold,
                TextAlign::Center,
                pal.text_primary,
                label,
            );
            hits.push(Hit {
                bounds: r,
                action: UiAction::SetNowPlayingMode(mode),
            });
        }
    }

    let title = if state.playback.title.is_empty() {
        "Not Playing"
    } else {
        &state.playback.title
    };
    let artist = if state.playback.artist.is_empty() {
        "Select a song to start listening"
    } else {
        &state.playback.artist
    };
    scene.text_styled(
        Rect::new(col_x, info_y, col_w - 102.0, 32.0),
        24.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_primary,
        title,
    );
    let artist_rect = Rect::new(col_x, info_y + 32.0, col_w - 102.0, 22.0);
    scene.text_styled(
        artist_rect,
        16.0,
        TextWeight::Regular,
        TextAlign::Left,
        pal.text_secondary,
        artist,
    );
    if state.playback.artist_id.is_some() {
        hits.push(Hit {
            bounds: artist_rect,
            action: UiAction::OpenCurrentArtist,
        });
    }

    glass_circle_button(
        scene,
        hits,
        Rect::new(col_x + col_w - 92.0, info_y + 6.0, 40.0, 40.0),
        Icon::More,
        UiAction::MoreMenu,
        false,
        &state.hover,
        pal,
    );
    glass_circle_button(
        scene,
        hits,
        Rect::new(col_x + col_w - 44.0, info_y + 6.0, 40.0, 40.0),
        if state.playback.liked {
            Icon::HeartFilled
        } else {
            Icon::Heart
        },
        UiAction::ToggleLike,
        state.playback.liked,
        &state.hover,
        pal,
    );

    let duration = state.playback.duration_ns;
    let progress = state.preview_seek.unwrap_or_else(|| {
        if duration > 0 {
            (state.playback.position_ns as f64 / duration as f64) as f32
        } else {
            0.0
        }
    });
    let scrub_rect = Rect::new(col_x, scrub_y, col_w, 22.0);
    if (state.player_config.slider_style == SliderStyle::Wavy || state.player_config.wavy_seek_bar)
        && duration > 0
    {
        compose_wavy_slider(
            scene,
            hits,
            scrub_rect,
            progress,
            state.anim.wave_phase,
            UiAction::Seek(0.0),
            pal.white,
        );
    } else if state.player_config.slider_style == SliderStyle::Slim {
        let track_y = scrub_rect.y + scrub_rect.h * 0.5 - 1.5;
        scene.solid(
            Rect::new(scrub_rect.x, track_y, scrub_rect.w, 3.0),
            1.5,
            color(0xFFFFFF, 0.20),
        );
        let fill_w = (scrub_rect.w * progress.clamp(0.0, 1.0)).max(3.0);
        scene.solid(
            Rect::new(scrub_rect.x, track_y, fill_w, 3.0),
            1.5,
            pal.white,
        );
        hits.push(Hit {
            bounds: scrub_rect,
            action: UiAction::Seek(0.0),
        });
    } else {
        compose_slider(
            scene,
            hits,
            scrub_rect,
            progress,
            UiAction::Seek(0.0),
            duration > 0,
            pal.white,
        );
    }

    scene.text_styled(
        Rect::new(col_x, time_y + 4.0, 64.0, 18.0),
        12.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_secondary,
        format_time(state.playback.position_ns),
    );
    scene.text_styled(
        Rect::new(col_x + col_w - 64.0, time_y + 4.0, 64.0, 18.0),
        12.0,
        TextWeight::Bold,
        TextAlign::Right,
        pal.text_secondary,
        format_duration(&state.playback),
    );

    let badge_text = if !state.playback.codec_badge.is_empty() {
        state.playback.codec_badge.clone()
    } else if state.playback.buffering {
        "BUFFERING".to_owned()
    } else if state.playback.has_track {
        "OPUS - 48.0kHz".to_owned()
    } else {
        "READY".to_owned()
    };
    let pill_w = (badge_text.len() as f32 * 7.2 + 38.0).clamp(124.0, col_w - 136.0);
    let pill_rect = Rect::new(col_x + (col_w - pill_w) * 0.5, time_y, pill_w, 26.0);
    scene.glass_styled(Glass {
        bounds: pill_rect,
        radius: 13.0,
        tint: color(
            if state.quality_menu_open {
                0xFF3355
            } else {
                state.glass_config.surface_tint
            },
            if state.quality_menu_open { 0.40 } else { 0.46 },
        ),
        lens: 12.0,
        rim: 0.24,
        saturation: 1.50,
        aberration: 0.04,
        shadow: 0.20,
        is_side_panel: false,
    });
    scene.text_styled(
        Rect::new(
            pill_rect.x + 8.0,
            pill_rect.y + 6.0,
            pill_rect.w - 16.0,
            16.0,
        ),
        11.0,
        TextWeight::Bold,
        TextAlign::Center,
        pal.text_primary,
        badge_text,
    );
    hits.push(Hit {
        bounds: pill_rect,
        action: UiAction::ToggleQualityMenu,
    });

    let center_x = col_x + col_w * 0.5;
    transport_icon_button(
        scene,
        hits,
        Rect::new(center_x - 126.0, transport_y + 8.0, 48.0, 48.0),
        Icon::Previous,
        UiAction::Previous,
        &state.hover,
        pal,
    );
    transport_icon_button(
        scene,
        hits,
        Rect::new(center_x - 32.0, transport_y, 64.0, 64.0),
        if state.playback.playing {
            Icon::Pause
        } else {
            Icon::Play
        },
        UiAction::TogglePlay,
        &state.hover,
        pal,
    );
    transport_icon_button(
        scene,
        hits,
        Rect::new(center_x + 78.0, transport_y + 8.0, 48.0, 48.0),
        Icon::Next,
        UiAction::Next,
        &state.hover,
        pal,
    );

    if state.player_config.show_volume_bar {
        let vol_pill = Rect::new(col_x, vol_y, col_w - 50.0, 34.0);
        scene.glass_styled(Glass {
            bounds: vol_pill,
            radius: 17.0,
            tint: color(state.glass_config.surface_tint, 0.36),
            lens: 20.0,
            rim: 0.26,
            saturation: 1.60,
            aberration: 0.06,
            shadow: 0.24,
            is_side_panel: false,
        });
        let vol_val = if state.playback.muted {
            0.0
        } else {
            state.playback.volume.clamp(0.0, 1.0)
        };
        let min_fill = 62.0_f32.min(vol_pill.w - 6.0);
        let max_fill = (vol_pill.w - 6.0).max(min_fill);
        let fill_w = min_fill + (max_fill - min_fill) * vol_val;
        let inner_vol = Rect::new(vol_pill.x + 3.0, vol_pill.y + 3.0, fill_w, vol_pill.h - 6.0);
        scene.with_opacity(0.72, |scene| {
            scene.glass_styled(Glass {
                bounds: inner_vol,
                radius: 14.0,
                tint: color(
                    state.glass_config.pill_color,
                    state.glass_config.pill_opacity.clamp(0.10, 0.45),
                ),
                lens: 17.0,
                rim: 0.30,
                saturation: 1.65,
                aberration: 0.06,
                shadow: 0.0,
                is_side_panel: false,
            });
        });
        scene.icon(
            Rect::new(inner_vol.x + 10.0, inner_vol.y + 6.0, 16.0, 16.0),
            if state.playback.muted || vol_val <= 0.001 {
                Icon::VolumeMute
            } else {
                Icon::VolumeHigh
            },
            pal.white,
        );
        scene.text_styled(
            Rect::new(inner_vol.x + 30.0, inner_vol.y + 7.0, 32.0, 16.0),
            12.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.white,
            format!("{}", (vol_val * 100.0).round() as u32),
        );
        hits.push(Hit {
            bounds: vol_pill,
            action: UiAction::Volume(0.0),
        });
        glass_circle_button(
            scene,
            hits,
            Rect::new(col_x + col_w - 38.0, vol_y - 2.0, 38.0, 38.0),
            Icon::Output,
            UiAction::AudioOutput,
            false,
            &state.hover,
            pal,
        );
    }

    let queue_btn = Rect::new(col_x + 8.0, bar_y, 40.0, 40.0);
    let lyrics_btn = Rect::new(col_x + col_w - 48.0, bar_y, 40.0, 40.0);
    let mid_bar = Rect::new(center_x - 84.0, bar_y, 168.0, 40.0);
    scene.glass_styled(Glass {
        bounds: mid_bar,
        radius: 20.0,
        tint: color(state.glass_config.surface_tint, 0.44),
        lens: 16.0,
        rim: 0.22,
        saturation: 1.50,
        aberration: 0.04,
        shadow: 0.26,
        is_side_panel: false,
    });
    let drawer_showing = has_drawer && state.drawer != DrawerTab::None;
    glass_circle_button(
        scene,
        hits,
        queue_btn,
        Icon::Queue,
        UiAction::SetDrawer(if drawer_showing && state.drawer == DrawerTab::Queue {
            DrawerTab::None
        } else {
            DrawerTab::Queue
        }),
        drawer_showing && state.drawer == DrawerTab::Queue,
        &state.hover,
        pal,
    );
    footer_icon_button(
        scene,
        hits,
        Rect::new(mid_bar.x + 6.0, mid_bar.y + 3.0, 50.0, 34.0),
        Icon::Output,
        UiAction::AudioOutput,
        false,
        &state.hover,
        pal,
    );
    footer_icon_button(
        scene,
        hits,
        Rect::new(mid_bar.x + 59.0, mid_bar.y + 3.0, 50.0, 34.0),
        Icon::Equalizer,
        UiAction::SetDrawer(if drawer_showing && state.drawer == DrawerTab::Equalizer {
            DrawerTab::None
        } else {
            DrawerTab::Equalizer
        }),
        drawer_showing && state.drawer == DrawerTab::Equalizer,
        &state.hover,
        pal,
    );
    footer_icon_button(
        scene,
        hits,
        Rect::new(mid_bar.x + 112.0, mid_bar.y + 3.0, 50.0, 34.0),
        Icon::Timer,
        UiAction::SleepTimer,
        false,
        &state.hover,
        pal,
    );
    glass_circle_button(
        scene,
        hits,
        lyrics_btn,
        Icon::Lyrics,
        UiAction::SetDrawer(if drawer_showing && state.drawer == DrawerTab::Lyrics {
            DrawerTab::None
        } else {
            DrawerTab::Lyrics
        }),
        drawer_showing && state.drawer == DrawerTab::Lyrics,
        &state.hover,
        pal,
    );

    if state.quality_menu_open {
        let menu_w = 276.0;
        let item_h = 48.0;
        let menu_h = 44.0 + AudioQualityPref::ALL.len() as f32 * item_h + 12.0;
        let mx = (area_w - menu_w) * 0.5;
        let my = ((info_y - menu_h - 14.0).max(74.0)).min(height - menu_h - 80.0);
        let menu_r = Rect::new(mx, my, menu_w, menu_h);
        scene.shadow(Rect::new(mx, my + 8.0, menu_w, menu_h), 22.0, 28.0, 0.62);
        scene.solid(menu_r, 22.0, color(0x0D1018, 0.96));
        scene.border(menu_r, 22.0, 1.5, color(0xFFFFFF, 0.14));
        scene.text_styled(
            Rect::new(mx + 18.0, my + 14.0, menu_w - 36.0, 18.0),
            13.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_secondary,
            "Audio Streaming Quality",
        );
        let mut qy = my + 42.0;
        for q in AudioQualityPref::ALL {
            let row = Rect::new(mx + 10.0, qy, menu_w - 20.0, item_h - 6.0);
            let active = state.audio_quality == q;
            let hovered = is_hovered(&state.hover, &UiAction::SetAudioQuality(q));
            if active {
                scene.solid(row, 13.0, color(0xFF2848, 0.30));
                scene.border(row, 13.0, 1.0, color(0xFF3355, 0.65));
            } else if hovered {
                scene.solid(row, 13.0, color(0xFFFFFF, 0.08));
            }
            scene.text_styled(
                Rect::new(row.x + 14.0, row.y + 6.0, row.w - 28.0, 17.0),
                13.5,
                TextWeight::Bold,
                TextAlign::Left,
                if active { pal.white } else { pal.text_primary },
                q.label(),
            );
            scene.text_styled(
                Rect::new(row.x + 14.0, row.y + 23.0, row.w - 28.0, 14.0),
                11.5,
                TextWeight::Regular,
                TextAlign::Left,
                pal.text_secondary,
                q.detail(),
            );
            hits.push(Hit {
                bounds: row,
                action: UiAction::SetAudioQuality(q),
            });
            qy += item_h;
        }
    }

    if has_drawer {
        let slide_off = (1.0 - drawer_anim) * (full_drawer_w + 36.0);
        let wobble_y = (drawer_anim - 1.0) * -10.0;
        let drawer_rect = Rect::new(
            width - full_drawer_w - 18.0 + slide_off,
            18.0 + wobble_y,
            full_drawer_w,
            height - 36.0,
        );
        return (
            compose_drawer(scene, hits, drawer_rect, active_drawer, state, pal),
            video_viewport,
        );
    }
    (0.0, video_viewport)
}

fn compose_cinema_lyrics(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    width: f32,
    height: f32,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    glass_circle_button(
        scene,
        hits,
        Rect::new(22.0, 18.0, 42.0, 42.0),
        Icon::Back,
        UiAction::CloseNowPlaying,
        false,
        &state.hover,
        pal,
    );

    let video_enabled = state.player_config.video_enabled;
    let seg_w = if video_enabled { 246.0 } else { 172.0 };
    let seg_h = 36.0;
    let seg_rect = Rect::new((width - seg_w) * 0.5, 20.0, seg_w, seg_h);
    scene.glass_styled(Glass {
        bounds: seg_rect,
        radius: 18.0,
        tint: color(state.glass_config.surface_tint, 0.44),
        lens: 16.0,
        rim: 0.22,
        saturation: 1.50,
        aberration: 0.045,
        shadow: 0.24,
        is_side_panel: false,
    });
    if video_enabled {
        let third_w = (seg_w - 6.0) / 3.0;
        let song_rect = Rect::new(seg_rect.x + 3.0, seg_rect.y + 3.0, third_w, seg_h - 6.0);
        let video_rect = Rect::new(
            seg_rect.x + 3.0 + third_w,
            seg_rect.y + 3.0,
            third_w,
            seg_h - 6.0,
        );
        let lyrics_seg_rect = Rect::new(
            seg_rect.x + 3.0 + third_w * 2.0,
            seg_rect.y + 3.0,
            third_w,
            seg_h - 6.0,
        );
        scene.solid(
            lyrics_seg_rect,
            15.0,
            color(
                state.glass_config.pill_color,
                state.glass_config.pill_opacity.clamp(0.14, 0.45),
            ),
        );
        for (r, label, mode) in [
            (song_rect, "Song", NowPlayingMode::Song),
            (video_rect, "Video", NowPlayingMode::Video),
            (lyrics_seg_rect, "Lyrics", NowPlayingMode::Lyrics),
        ] {
            scene.text_styled(
                Rect::new(r.x, r.y + 7.0, r.w, 18.0),
                13.0,
                TextWeight::Bold,
                TextAlign::Center,
                pal.text_primary,
                label,
            );
            hits.push(Hit {
                bounds: r,
                action: UiAction::SetNowPlayingMode(mode),
            });
        }
    } else {
        let half_w = (seg_w - 6.0) * 0.5;
        let song_rect = Rect::new(seg_rect.x + 3.0, seg_rect.y + 3.0, half_w, seg_h - 6.0);
        let lyrics_seg_rect = Rect::new(
            seg_rect.x + 3.0 + half_w,
            seg_rect.y + 3.0,
            half_w,
            seg_h - 6.0,
        );
        scene.solid(
            lyrics_seg_rect,
            15.0,
            color(
                state.glass_config.pill_color,
                state.glass_config.pill_opacity.clamp(0.14, 0.45),
            ),
        );
        for (r, label, mode) in [
            (song_rect, "Song", NowPlayingMode::Song),
            (lyrics_seg_rect, "Lyrics", NowPlayingMode::Lyrics),
        ] {
            scene.text_styled(
                Rect::new(r.x, r.y + 7.0, r.w, 18.0),
                13.0,
                TextWeight::Bold,
                TextAlign::Center,
                pal.text_primary,
                label,
            );
            hits.push(Hit {
                bounds: r,
                action: UiAction::SetNowPlayingMode(mode),
            });
        }
    }

    let slide_x = state.anim.mode_slide.value * 12.0;
    let left_x = (width * 0.06).clamp(32.0, 96.0) + slide_x;
    let art_max = (width * 0.34).min(height - 230.0).clamp(180.0, 460.0);
    let art_size = (art_max * state.anim.art_pop.value).clamp(160.0, art_max * 1.06);
    let art_y = ((height - art_size - 120.0) * 0.5).max(82.0);
    if state.player_config.artwork_shadow {
        scene.shadow(
            Rect::new(left_x, art_y + 12.0, art_size, art_size),
            20.0,
            28.0,
            0.55,
        );
    }
    scene.artwork_or_image(
        Rect::new(left_x, art_y, art_size, art_size),
        20.0,
        state.playback.image,
    );

    let title = if state.playback.title.is_empty() {
        "Not Playing"
    } else {
        &state.playback.title
    };
    let artist = if state.playback.artist.is_empty() {
        "Select a song"
    } else {
        &state.playback.artist
    };
    let meta_y = art_y + art_size + 18.0;
    scene.text_styled(
        Rect::new(left_x, meta_y, art_size, 24.0),
        18.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_primary,
        title,
    );
    scene.text_styled(
        Rect::new(left_x, meta_y + 24.0, art_size, 18.0),
        14.0,
        TextWeight::Regular,
        TextAlign::Left,
        pal.text_secondary,
        artist,
    );

    let duration = state.playback.duration_ns;
    let progress = state.preview_seek.unwrap_or_else(|| {
        if duration > 0 {
            (state.playback.position_ns as f64 / duration as f64) as f32
        } else {
            0.0
        }
    });
    let scrub_y = meta_y + 52.0;
    compose_slider(
        scene,
        hits,
        Rect::new(left_x, scrub_y, art_size, 18.0),
        progress,
        UiAction::Seek(0.0),
        duration > 0,
        pal.white,
    );
    let ctrl_y = scrub_y + 26.0;
    let cx = left_x + art_size * 0.5;
    transport_icon_button(
        scene,
        hits,
        Rect::new(cx - 88.0, ctrl_y + 4.0, 40.0, 40.0),
        Icon::Previous,
        UiAction::Previous,
        &state.hover,
        pal,
    );
    transport_icon_button(
        scene,
        hits,
        Rect::new(cx - 24.0, ctrl_y, 48.0, 48.0),
        if state.playback.playing {
            Icon::Pause
        } else {
            Icon::Play
        },
        UiAction::TogglePlay,
        &state.hover,
        pal,
    );
    transport_icon_button(
        scene,
        hits,
        Rect::new(cx + 48.0, ctrl_y + 4.0, 40.0, 40.0),
        Icon::Next,
        UiAction::Next,
        &state.hover,
        pal,
    );

    let right_x = left_x + art_size + (width * 0.06).clamp(36.0, 84.0);
    let right_w = (width - right_x - 40.0).max(240.0);
    let body = Rect::new(right_x, 82.0, right_w, (height - 116.0).max(160.0));
    if state.lyrics.is_empty() {
        scene.text_styled(
            Rect::new(body.x, body.y + body.h * 0.42, body.w, 34.0),
            26.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.text_secondary,
            "No synced lyrics available for this track.",
        );
        return 0.0;
    }

    let position_ms = state.playback.position_ns / 1_000_000;
    let active_idx = active_lyric_index(
        state.lyrics,
        state.playback.position_ns,
        state.playback.duration_ns,
    );
    let active_size = (state.lyrics_config.text_size * 1.65).clamp(30.0, 44.0);
    let line_step = (active_size + 24.0).max(58.0);
    let base_step = (state.lyrics_config.text_size.clamp(16.0, 36.0) + 20.0).max(38.0);
    let scale_ratio = line_step / base_step;
    let scroll_px = state.anim.lyrics_scroll.value * scale_ratio + state.drawer_scroll_y;
    let pop = state.anim.lyrics_active_pop.value;
    let pop_y = (1.0 - pop) * 10.0;
    let anchor_y = body.y + body.h * 0.24;

    for (i, line) in state.lyrics.iter().enumerate() {
        let is_active = active_idx == Some(i);
        let dist = active_idx.map_or(0.0, |a| (i as f32 - a as f32).abs());
        let lag = (1.0 - pop) * (dist.min(4.0) * 3.5);
        let y = anchor_y + (i as f32) * line_step - scroll_px + if is_active { pop_y } else { lag };
        let size = if is_active {
            (active_size * (0.96 + 0.06 * pop)).clamp(28.0, 48.0)
        } else {
            let shrink = (1.0 - dist.min(5.0) * 0.04).clamp(0.76, 0.90);
            (active_size * shrink).max(22.0)
        };
        if y < body.y || y + size + 8.0 > body.y + body.h {
            continue;
        }
        let top_t = ((y - body.y) / 110.0).clamp(0.0, 1.0);
        let bot_t = (((body.y + body.h) - (y + size)) / 130.0).clamp(0.0, 1.0);
        let top_fade = top_t * top_t * (3.0 - 2.0 * top_t);
        let bot_fade = bot_t * bot_t * (3.0 - 2.0 * bot_t);
        let dist_alpha = if is_active {
            1.0
        } else if dist <= 1.5 {
            0.44
        } else if dist <= 2.5 {
            0.30
        } else if dist <= 3.5 {
            0.20
        } else {
            0.12
        };
        let alpha = (top_fade.min(bot_fade) * dist_alpha).clamp(0.03, 1.0);
        let active_ink = [pal.white[0], pal.white[1], pal.white[2], alpha];
        let dim_ink = [pal.white[0], pal.white[1], pal.white[2], alpha * 0.40];

        if is_active && !line.words.is_empty() {
            let after = line.words.partition_point(|w| w.at_ms <= position_ms);
            let cut = if let Some(index) = after.checked_sub(1) {
                let word = &line.words[index];
                let end = line.words.get(after).map_or_else(
                    || {
                        state
                            .lyrics
                            .get(i + 1)
                            .and_then(|row| row.at_ms)
                            .unwrap_or(word.at_ms.saturating_add(750))
                    },
                    |next| next.at_ms,
                );
                let fraction = (position_ms.saturating_sub(word.at_ms) as f32
                    / end.saturating_sub(word.at_ms).max(1) as f32)
                    .clamp(0.0, 1.0);
                word.start as f32 + (word.end - word.start) as f32 * fraction
            } else {
                0.0
            };
            scene.lyric(
                Rect::new(body.x, y, body.w, size),
                size,
                active_ink,
                dim_ink,
                &line.text,
                cut,
            );
        } else {
            let blur_amt = if is_active {
                0.0
            } else {
                (dist * 0.72).clamp(0.45, 2.6)
            };
            scene.text_blurred(
                Rect::new(body.x, y, body.w, size + 8.0),
                size,
                TextWeight::Bold,
                TextAlign::Left,
                active_ink,
                &line.text,
                blur_amt,
            );
        }
        if let Some(ms) = line.at_ms {
            hits.push(Hit {
                bounds: Rect::new(body.x, y - 4.0, body.w, line_step - 4.0),
                action: UiAction::SeekLyric(ms),
            });
        }
    }
    ((state.lyrics.len() as f32) * line_step - body.h).max(0.0)
}

fn compose_drawer(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    rect: Rect,
    active_drawer: DrawerTab,
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    scene.glass_styled(Glass {
        bounds: rect,
        radius: 24.0,
        tint: color(state.glass_config.surface_tint, 0.58),
        lens: 16.0,
        rim: 0.20,
        saturation: 1.50,
        aberration: 0.04,
        shadow: 0.40,
        is_side_panel: true,
    });

    let pad = 16.0;
    let mut tx = rect.x + pad;
    let ty = rect.y + 14.0;
    for (tab, label) in [
        (DrawerTab::Queue, "Queue"),
        (DrawerTab::Lyrics, "Lyrics"),
        (DrawerTab::Equalizer, "EQ"),
    ] {
        let bw = label.len() as f32 * 8.6 + 24.0;
        let btn = Rect::new(tx, ty, bw, 32.0);
        let active = active_drawer == tab;
        let action = UiAction::SetDrawer(tab);
        scene.solid(
            btn,
            16.0,
            if active {
                pal.white
            } else if is_hovered(&state.hover, &action) {
                color(0xFFFFFF, 0.16)
            } else {
                color(0xFFFFFF, 0.08)
            },
        );
        scene.text_styled(
            Rect::new(btn.x, btn.y + 8.0, btn.w, 16.0),
            13.0,
            TextWeight::Bold,
            TextAlign::Center,
            if active {
                pal.dark_ink
            } else {
                pal.text_primary
            },
            label,
        );
        hits.push(Hit {
            bounds: btn,
            action,
        });
        tx += bw + 8.0;
    }

    let close_rect = Rect::new(rect.x + rect.w - pad - 32.0, ty, 32.0, 32.0);
    scene.solid(close_rect, 16.0, color(0xFFFFFF, 0.10));
    scene.icon(close_rect.inset(8.0), Icon::Close, pal.text_primary);
    hits.push(Hit {
        bounds: close_rect,
        action: UiAction::SetDrawer(DrawerTab::None),
    });

    let tab_bounce = (1.0 - state.anim.drawer_tab_pop.value) * 16.0;
    let body = Rect::new(
        rect.x + pad,
        rect.y + 60.0 + tab_bounce,
        rect.w - pad * 2.0,
        (rect.h - 74.0).max(40.0),
    );
    match active_drawer {
        DrawerTab::Queue => {
            compose_queue_drawer(scene, hits, body, state, pal);
            ((state.queue.len() as f32) * 60.0 - body.h).max(0.0)
        }
        DrawerTab::Lyrics => {
            compose_lyrics_drawer(scene, hits, body, state, pal);
            let active_size = state.lyrics_config.text_size.clamp(16.0, 36.0);
            let line_step = (active_size + 20.0).max(38.0);
            ((state.lyrics.len() as f32) * line_step - body.h).max(0.0)
        }
        DrawerTab::Equalizer => {
            compose_eq_drawer(scene, hits, body, state, pal);
            0.0
        }
        DrawerTab::None => 0.0,
    }
}

fn compose_queue_drawer(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    body: Rect,
    state: &UiViewState,
    pal: &Palette,
) {
    if state.queue.is_empty() {
        scene.text_styled(
            Rect::new(body.x, body.y + 12.0, body.w, 22.0),
            14.0,
            TextWeight::Regular,
            TextAlign::Left,
            pal.text_secondary,
            "Queue is empty. Play a song to populate Up Next.",
        );
        return;
    }
    let row_h = 54.0;
    let step = row_h + 6.0;
    let base_y = body.y - state.drawer_scroll_y;
    let body_bottom = body.y + body.h;
    for (idx, track) in state.queue.iter().enumerate() {
        let y = base_y + (idx as f32) * step;
        if y + row_h <= body.y {
            continue;
        }
        if y >= body_bottom {
            break;
        }
        let top_clip = ((y - body.y + row_h * 0.45) / (row_h * 0.65)).clamp(0.0, 1.0);
        let bot_clip = ((body_bottom - (y + row_h * 0.55)) / (row_h * 0.65)).clamp(0.0, 1.0);
        let edge_fade = (top_clip.min(bot_clip)).clamp(0.0, 1.0);
        if edge_fade <= 0.02 {
            continue;
        }
        let first_hit = hits.len();
        scene.with_opacity(edge_fade, |scene| {
            compose_track_row(
                scene,
                hits,
                Rect::new(body.x, y, body.w, row_h),
                track,
                state.queue_index == Some(idx),
                UiAction::PlayQueueTrack(idx),
                &state.hover,
                pal,
            );
        });
        if y < body.y - 4.0 || y + row_h > body_bottom + 4.0 {
            hits.truncate(first_hit);
        }
    }
}

fn active_lyric_index(
    lyrics: &[UiLyricLine],
    position_ns: u64,
    duration_ns: u64,
) -> Option<usize> {
    if lyrics.is_empty() {
        return None;
    }
    let has_synced = lyrics.iter().any(|line| line.at_ms.is_some());
    if has_synced {
        let position_ms = position_ns / 1_000_000;
        let mut active_idx = None;
        for (i, line) in lyrics.iter().enumerate() {
            if let Some(at) = line.at_ms
                && at <= position_ms
            {
                active_idx = Some(i);
            }
        }
        active_idx
    } else if duration_ns > 0 {
        let frac = (position_ns as f64 / duration_ns as f64).clamp(0.0, 0.999);
        let idx = (frac * lyrics.len() as f64).floor() as usize;
        Some(idx.min(lyrics.len() - 1))
    } else {
        Some(0)
    }
}

fn compose_lyrics_drawer(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    body: Rect,
    state: &UiViewState,
    pal: &Palette,
) {
    if state.lyrics.is_empty() {
        scene.text_styled(
            Rect::new(body.x, body.y + 12.0, body.w, 22.0),
            15.0,
            TextWeight::Regular,
            TextAlign::Left,
            pal.text_secondary,
            "No synced lyrics available for this track.",
        );
        return;
    }
    let position_ms = state.playback.position_ns / 1_000_000;
    let active_idx = active_lyric_index(
        state.lyrics,
        state.playback.position_ns,
        state.playback.duration_ns,
    );
    let active_size = state.lyrics_config.text_size.clamp(16.0, 36.0);
    let line_step = (active_size + 20.0).max(38.0);
    let scroll_px = state.anim.lyrics_scroll.value + state.drawer_scroll_y;
    let pop = state.anim.lyrics_active_pop.value;
    let pop_y = (1.0 - pop) * 7.0;

    for (i, line) in state.lyrics.iter().enumerate() {
        let is_active = active_idx == Some(i);
        let dist_from_active = active_idx.map_or(0.0, |a| (i as f32 - a as f32).abs());
        let lag = (1.0 - pop) * (dist_from_active.min(4.0) * 2.5);
        let y = body.y + (i as f32) * line_step - scroll_px + if is_active { pop_y } else { lag };
        let size = if is_active {
            (active_size * (0.94 + 0.08 * pop)).clamp(15.0, 40.0)
        } else {
            let shrink = (1.0 - dist_from_active.min(5.0) * 0.035).clamp(0.76, 0.90);
            (active_size * shrink).max(13.5)
        };
        if y < body.y + 4.0 || y + size + 4.0 > body.y + body.h - 4.0 {
            continue;
        }
        let top_t = ((y - (body.y + 4.0)) / 84.0).clamp(0.0, 1.0);
        let bot_t = (((body.y + body.h - 4.0) - (y + size)) / 96.0).clamp(0.0, 1.0);
        let top_fade = top_t * top_t * (3.0 - 2.0 * top_t);
        let bot_fade = bot_t * bot_t * (3.0 - 2.0 * bot_t);
        let dist_alpha = if is_active {
            1.0
        } else if dist_from_active <= 1.5 {
            0.70
        } else if dist_from_active <= 2.5 {
            0.48
        } else if dist_from_active <= 3.5 {
            0.34
        } else {
            0.22
        };
        let edge_alpha = (top_fade.min(bot_fade) * dist_alpha).clamp(0.04, 1.0);
        let active_ink = [
            pal.text_primary[0],
            pal.text_primary[1],
            pal.text_primary[2],
            pal.text_primary[3] * edge_alpha,
        ];
        let dim_ink = [
            pal.text_dim[0],
            pal.text_dim[1],
            pal.text_dim[2],
            pal.text_dim[3] * edge_alpha,
        ];
        let sec_ink = [
            pal.text_secondary[0],
            pal.text_secondary[1],
            pal.text_secondary[2],
            pal.text_secondary[3] * edge_alpha,
        ];
        if is_active && !line.words.is_empty() {
            let after = line.words.partition_point(|w| w.at_ms <= position_ms);
            let cut = if let Some(index) = after.checked_sub(1) {
                let word = &line.words[index];
                let end = line.words.get(after).map_or_else(
                    || {
                        state
                            .lyrics
                            .get(i + 1)
                            .and_then(|row| row.at_ms)
                            .unwrap_or(word.at_ms.saturating_add(750))
                    },
                    |next| next.at_ms,
                );
                let fraction = (position_ms.saturating_sub(word.at_ms) as f32
                    / end.saturating_sub(word.at_ms).max(1) as f32)
                    .clamp(0.0, 1.0);
                word.start as f32 + (word.end - word.start) as f32 * fraction
            } else {
                0.0
            };
            scene.lyric(
                Rect::new(body.x, y, body.w, size),
                size,
                active_ink,
                dim_ink,
                &line.text,
                cut,
            );
        } else {
            let blur_amt = if is_active {
                0.0
            } else {
                (dist_from_active * 0.55).clamp(0.35, 2.0)
            };
            scene.text_blurred(
                Rect::new(body.x, y, body.w, size + 6.0),
                size,
                if is_active {
                    TextWeight::Bold
                } else {
                    TextWeight::Regular
                },
                TextAlign::Left,
                if is_active { active_ink } else { sec_ink },
                &line.text,
                blur_amt,
            );
        }
        if let Some(ms) = line.at_ms {
            hits.push(Hit {
                bounds: Rect::new(body.x, y - 2.0, body.w, line_step - 4.0),
                action: UiAction::SeekLyric(ms),
            });
        }
    }
}

fn compose_eq_drawer(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    body: Rect,
    state: &UiViewState,
    pal: &Palette,
) {
    let baseline = body.y + 88.0;
    scene.solid(Rect::new(body.x, baseline, body.w, 1.0), 0.5, pal.text_dim);
    let gap = 6.0;
    let bar_w = ((body.w - gap * 9.0) / 10.0).max(6.0);
    let freqs = [
        "32", "64", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
    ];
    for (i, gain) in state.eq.gains.into_iter().enumerate() {
        let bx = body.x + i as f32 * (bar_w + gap);
        let h = gain * 5.5;
        scene.solid(
            Rect::new(
                bx + 1.0,
                baseline - h.max(0.0),
                (bar_w - 2.0).max(2.0),
                h.abs().max(3.0),
            ),
            3.0,
            if gain >= 0.0 {
                pal.accent
            } else {
                pal.text_secondary
            },
        );
        if i % 2 == 0 {
            scene.text_styled(
                Rect::new(bx - 2.0, baseline + 34.0, bar_w + 10.0, 14.0),
                10.0,
                TextWeight::Bold,
                TextAlign::Center,
                pal.text_dim,
                freqs[i],
            );
        }
    }

    let mut py = baseline + 64.0;
    let col_w = (body.w - 8.0) * 0.5;
    if state.eq.dolby_atmos_enabled {
        scene.text_styled(
            Rect::new(body.x, py, body.w, 18.0),
            12.0,
            TextWeight::Bold,
            TextAlign::Left,
            pal.accent,
            "Dolby Atmos Active (Manual EQ locked)",
        );
        py += 24.0;
        for (i, label) in state.eq.dolby_atmos_mode_labels.iter().enumerate() {
            let px = body.x + (i % 2) as f32 * (col_w + 8.0);
            let y = py + (i / 2) as f32 * 38.0;
            let btn = Rect::new(px, y, col_w, 30.0);
            let active = state.eq.dolby_atmos_mode_index == i;
            let action = UiAction::SelectDolbyAtmosMode(i);
            scene.solid(
                btn,
                14.0,
                if active {
                    pal.white
                } else if is_hovered(&state.hover, &action) {
                    color(0xFFFFFF, 0.16)
                } else {
                    color(0xFFFFFF, 0.08)
                },
            );
            scene.text_styled(
                Rect::new(btn.x, btn.y + 7.0, btn.w, 16.0),
                12.0,
                TextWeight::Bold,
                TextAlign::Center,
                if active {
                    pal.dark_ink
                } else {
                    pal.text_primary
                },
                label,
            );
            hits.push(Hit {
                bounds: btn,
                action,
            });
        }
        py += (state.eq.dolby_atmos_mode_labels.len().div_ceil(2) as f32) * 38.0 + 12.0;
    } else {
        for (i, label) in state.eq.preset_labels.iter().enumerate() {
            let px = body.x + (i % 2) as f32 * (col_w + 8.0);
            let y = py + (i / 2) as f32 * 40.0;
            let btn = Rect::new(px, y, col_w, 32.0);
            let active = state.eq.preset_index == i;
            let action = UiAction::SelectEqPreset(i);
            scene.solid(
                btn,
                14.0,
                if active {
                    pal.white
                } else if is_hovered(&state.hover, &action) {
                    color(0xFFFFFF, 0.16)
                } else {
                    color(0xFFFFFF, 0.08)
                },
            );
            scene.text_styled(
                Rect::new(btn.x, btn.y + 8.0, btn.w, 16.0),
                13.0,
                TextWeight::Bold,
                TextAlign::Center,
                if active {
                    pal.dark_ink
                } else {
                    pal.text_primary
                },
                label,
            );
            hits.push(Hit {
                bounds: btn,
                action,
            });
        }
        py += (state.eq.preset_labels.len().div_ceil(2) as f32) * 40.0 + 12.0;
    }

    let fade_label = if state.eq.crossfade_ms == 0 {
        "Crossfade: Off".to_owned()
    } else {
        format!("Crossfade: {}s", state.eq.crossfade_ms / 1000)
    };
    let fade_btn = Rect::new(body.x, py, body.w, 36.0);
    scene.solid(
        fade_btn,
        16.0,
        if state.eq.crossfade_ms > 0 {
            pal.accent
        } else {
            color(0xFFFFFF, 0.10)
        },
    );
    scene.text_styled(
        Rect::new(fade_btn.x, fade_btn.y + 10.0, fade_btn.w, 18.0),
        13.0,
        TextWeight::Bold,
        TextAlign::Center,
        pal.text_primary,
        fade_label,
    );
    hits.push(Hit {
        bounds: fade_btn,
        action: UiAction::ToggleCrossfade,
    });

    let cfg_btn = Rect::new(body.x, py + 46.0, body.w, 38.0);
    let cfg_action = UiAction::OpenSettingsTab(SettingsTab::Equalizer);
    scene.solid(
        cfg_btn,
        16.0,
        if is_hovered(&state.hover, &cfg_action) {
            color(0xFFFFFF, 0.20)
        } else {
            color(0xFFFFFF, 0.12)
        },
    );
    scene.icon(
        Rect::new(cfg_btn.x + 14.0, cfg_btn.y + 10.0, 18.0, 18.0),
        Icon::Settings,
        pal.text_primary,
    );
    scene.text_styled(
        Rect::new(cfg_btn.x + 36.0, cfg_btn.y + 10.0, cfg_btn.w - 48.0, 18.0),
        13.0,
        TextWeight::Bold,
        TextAlign::Left,
        pal.text_primary,
        "Open Equalizer in Settings",
    );
    hits.push(Hit {
        bounds: cfg_btn,
        action: cfg_action,
    });
}

#[expect(clippy::too_many_arguments)]
fn compose_card_grid(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    x0: f32,
    y0: f32,
    inner_w: f32,
    viewport_h: f32,
    cards: &[UiCard],
    state: &UiViewState,
    pal: &Palette,
) -> f32 {
    let gap = 16.0;
    let cols = adaptive_columns(inner_w, 196.0, gap, 2, 10);
    let card_w = ((inner_w - gap * (cols as f32 - 1.0)) / cols as f32).max(120.0);
    let row_h = card_w + 52.0;
    let mut max_y = y0;

    for (i, card) in cards.iter().take(cols * 2).enumerate() {
        let col = i % cols;
        let row = i / cols;
        let cx = x0 + col as f32 * (card_w + gap);
        let cy = y0 + row as f32 * (row_h + 12.0);
        max_y = cy + row_h;
        if cy + row_h < -40.0 || cy > viewport_h + 40.0 {
            continue;
        }
        let art_rect = Rect::new(cx, cy, card_w, card_w);
        let open_action = UiAction::OpenCard {
            kind: card.kind,
            id: card.id.clone(),
        };
        let play_action = UiAction::PlayCard {
            kind: card.kind,
            id: card.id.clone(),
        };
        let radius = if card.kind == UiItemKind::Artist {
            card_w * 0.5
        } else {
            16.0
        };
        let card_bounds = Rect::new(cx, cy, card_w, row_h);
        let card_hovered = card_bounds.contains(state.cursor[0], state.cursor[1])
            && (is_hovered(&state.hover, &open_action) || is_hovered(&state.hover, &play_action));
        let layer = begin_card_hover(scene, card_bounds, card_hovered, state, pal);
        scene.image(art_rect, radius, card.image);
        let play_rect = Rect::new(cx + card_w - 44.0, cy + card_w - 44.0, 34.0, 34.0);
        scene.solid(
            play_rect,
            17.0,
            if is_hovered(&state.hover, &play_action) {
                pal.accent
            } else {
                color(0x0B0E16, 0.78)
            },
        );
        scene.icon(play_rect.inset(9.0), Icon::Play, pal.white);

        let align = if card.kind == UiItemKind::Artist {
            TextAlign::Center
        } else {
            TextAlign::Left
        };
        scene.text_styled(
            Rect::new(cx + 2.0, cy + card_w + 8.0, card_w - 4.0, 20.0),
            14.0,
            TextWeight::Bold,
            align,
            pal.text_primary,
            &card.title,
        );
        scene.text_styled(
            Rect::new(cx + 2.0, cy + card_w + 28.0, card_w - 4.0, 16.0),
            12.0,
            TextWeight::Regular,
            align,
            pal.text_secondary,
            &card.subtitle,
        );
        scene.set_layer(layer);

        hits.push(Hit {
            bounds: card_bounds,
            action: open_action,
        });
        hits.push(Hit {
            bounds: play_rect,
            action: play_action,
        });
    }
    max_y
}

#[expect(clippy::too_many_arguments)]
fn compose_track_row(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    rect: Rect,
    track: &UiTrack,
    active: bool,
    action: UiAction,
    hover: &Option<UiAction>,
    pal: &Palette,
) {
    let more_r = Rect::new(
        rect.x + rect.w - 34.0,
        rect.y + (rect.h - 28.0) * 0.5,
        28.0,
        28.0,
    );
    let more_action = UiAction::OpenContextMenu {
        track_id: track.id.clone(),
        x: more_r.x - 200.0,
        y: more_r.y + 28.0,
    };
    let more_hover = is_hovered(hover, &more_action);
    let _hovered = is_hovered(hover, &action) || more_hover;
    let prev_layer = scene.layer();
    let in_base_visible =
        prev_layer == Layer::Base && rect.y >= 58.0 && rect.y + rect.h <= pal.dock_top;
    if active {
        if prev_layer == Layer::Overlay || in_base_visible {
            scene.glass_styled(Glass {
                bounds: rect,
                radius: 12.0,
                tint: color(0xFF2848, 0.28),
                lens: 14.0,
                rim: 0.22,
                saturation: 1.45,
                aberration: 0.035,
                shadow: 0.12,
                is_side_panel: false,
            });
        } else {
            scene.solid(rect, 12.0, color(0xFF3355, 0.18));
        }
    }
    if in_base_visible {
        scene.set_layer(Layer::Overlay);
    }
    let art_s = (rect.h - 12.0).clamp(36.0, 46.0);
    let art_rect = Rect::new(rect.x + 8.0, rect.y + (rect.h - art_s) * 0.5, art_s, art_s);
    scene.image(art_rect, 10.0, track.image);

    let text_x = art_rect.x + art_rect.w + 12.0;
    let text_w = (rect.w - art_s - 116.0).max(60.0);
    scene.text_styled(
        Rect::new(text_x, rect.y + 10.0, text_w, 18.0),
        14.0,
        TextWeight::Bold,
        TextAlign::Left,
        if active { pal.accent } else { pal.text_primary },
        &track.title,
    );
    scene.text_styled(
        Rect::new(text_x, rect.y + 30.0, text_w, 16.0),
        12.0,
        TextWeight::Regular,
        TextAlign::Left,
        pal.text_secondary,
        &track.artist,
    );
    if !track.duration_text.is_empty() {
        scene.text_styled(
            Rect::new(
                rect.x + rect.w - 86.0,
                rect.y + (rect.h - 16.0) * 0.5,
                46.0,
                16.0,
            ),
            12.0,
            TextWeight::Bold,
            TextAlign::Right,
            pal.text_dim,
            &track.duration_text,
        );
    }
    if more_hover {
        scene.solid(more_r, 14.0, color(0xFFFFFF, 0.12));
    }
    scene.icon(
        more_r.inset(6.0),
        Icon::More,
        if more_hover { pal.white } else { pal.text_dim },
    );
    scene.set_layer(prev_layer);
    hits.push(Hit {
        bounds: rect,
        action,
    });
    hits.push(Hit {
        bounds: more_r,
        action: more_action,
    });
}

fn compose_now_playing_toast(scene: &mut Scene, area_w: f32, state: &UiViewState, pal: &Palette) {
    let Some(msg) = &state.status else {
        return;
    };
    let max_w = (area_w * 0.5 - 116.0).max(120.0);
    let w = (msg.len() as f32 * 7.8 + 32.0).clamp(120.0, max_w);
    let rect = Rect::new((area_w - w - 22.0).max(76.0), 22.0, w, 32.0);
    scene.glass_styled(Glass {
        bounds: rect,
        radius: 16.0,
        tint: color(state.glass_config.surface_tint, 0.68),
        lens: 12.0,
        rim: 0.20,
        saturation: 1.40,
        aberration: 0.03,
        shadow: 0.24,
        is_side_panel: false,
    });
    scene.text_styled(
        Rect::new(rect.x + 12.0, rect.y + 8.0, rect.w - 24.0, 16.0),
        12.0,
        TextWeight::Bold,
        TextAlign::Center,
        pal.text_primary,
        msg,
    );
}

fn compose_status_toast(scene: &mut Scene, width: f32, y: f32, state: &UiViewState, pal: &Palette) {
    let Some(msg) = &state.status else {
        return;
    };
    let w = (msg.len() as f32 * 8.0 + 36.0).clamp(180.0, width - 48.0);
    let rect = Rect::new((width - w) * 0.5, y, w, 32.0);
    scene.glass_styled(Glass {
        bounds: rect,
        radius: 16.0,
        tint: color(state.glass_config.surface_tint, 0.68),
        lens: 12.0,
        rim: 0.20,
        saturation: 1.40,
        aberration: 0.03,
        shadow: 0.24,
        is_side_panel: false,
    });
    scene.text_styled(
        Rect::new(rect.x + 14.0, rect.y + 8.0, rect.w - 28.0, 16.0),
        12.0,
        TextWeight::Bold,
        TextAlign::Center,
        pal.text_primary,
        msg,
    );
}

#[expect(clippy::too_many_arguments)]
fn glass_circle_button(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    rect: Rect,
    icon: Icon,
    action: UiAction,
    active: bool,
    hover: &Option<UiAction>,
    pal: &Palette,
) {
    let hovered = is_hovered(hover, &action);
    scene.glass_styled(Glass {
        bounds: rect,
        radius: rect.w * 0.5,
        tint: if hovered {
            color(0xFFFFFF, 0.16)
        } else {
            pal.glass_button
        },
        lens: 16.0,
        rim: 0.22,
        saturation: 1.55,
        aberration: 0.05,
        shadow: 0.26,
        is_side_panel: false,
    });
    scene.icon(
        rect.inset(rect.w * 0.27),
        icon,
        if active { pal.accent } else { pal.white },
    );
    hits.push(Hit {
        bounds: rect,
        action,
    });
}

#[expect(clippy::too_many_arguments)]
fn glass_circle_button_dim(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    rect: Rect,
    icon: Icon,
    action: UiAction,
    enabled: bool,
    hover: &Option<UiAction>,
    pal: &Palette,
) {
    let hovered = enabled && is_hovered(hover, &action);
    scene.glass_styled(Glass {
        bounds: rect,
        radius: rect.w * 0.5,
        tint: if hovered {
            color(0xFFFFFF, 0.14)
        } else {
            pal.glass_button
        },
        lens: 14.0,
        rim: if enabled { 0.20 } else { 0.10 },
        saturation: 1.45,
        aberration: 0.035,
        shadow: 0.20,
        is_side_panel: false,
    });
    scene.icon(
        rect.inset(rect.w * 0.28),
        icon,
        if enabled { pal.white } else { pal.text_dim },
    );
    if enabled {
        hits.push(Hit {
            bounds: rect,
            action,
        });
    }
}

fn transport_icon_button(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    rect: Rect,
    icon: Icon,
    action: UiAction,
    hover: &Option<UiAction>,
    pal: &Palette,
) {
    if is_hovered(hover, &action) {
        scene.solid(rect, rect.w * 0.5, color(0xFFFFFF, 0.12));
    }
    scene.icon(rect.inset(rect.w * 0.18), icon, pal.white);
    hits.push(Hit {
        bounds: rect,
        action,
    });
}

#[expect(clippy::too_many_arguments)]
fn footer_icon_button(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    rect: Rect,
    icon: Icon,
    action: UiAction,
    active: bool,
    hover: &Option<UiAction>,
    pal: &Palette,
) {
    if active {
        scene.solid(rect, rect.h * 0.5, color(0xFFFFFF, 0.18));
    } else if is_hovered(hover, &action) {
        scene.solid(rect, rect.h * 0.5, color(0xFFFFFF, 0.10));
    }
    let icon_s = 20.0;
    scene.icon(
        Rect::new(
            rect.x + (rect.w - icon_s) * 0.5,
            rect.y + (rect.h - icon_s) * 0.5,
            icon_s,
            icon_s,
        ),
        icon,
        if active { pal.accent } else { pal.white },
    );
    hits.push(Hit {
        bounds: rect,
        action,
    });
}

#[expect(clippy::too_many_arguments)]
fn pill_button_base(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    rect: Rect,
    label: &str,
    action: UiAction,
    active: bool,
    hover: &Option<UiAction>,
    pal: &Palette,
) {
    let hovered = is_hovered(hover, &action);
    let prev_layer = scene.layer();
    let can_glass = rect.y >= 58.0 && rect.y + rect.h <= pal.dock_top;
    if active && can_glass {
        scene.glass_styled(Glass {
            bounds: rect,
            radius: rect.h * 0.5,
            tint: color(0xFF2848, 0.34),
            lens: 14.0,
            rim: 0.26,
            saturation: 1.50,
            aberration: 0.04,
            shadow: 0.12,
            is_side_panel: false,
        });
    } else if active {
        scene.solid(rect, rect.h * 0.5, color(0xFF2848, 0.78));
    } else if hovered {
        scene.solid(rect, rect.h * 0.5, color(0xFFFFFF, 0.16));
    } else {
        scene.solid(rect, rect.h * 0.5, color(0x13151C, 0.72));
    }
    if can_glass {
        scene.set_layer(Layer::Overlay);
    }
    scene.text_styled(
        Rect::new(
            rect.x + 8.0,
            rect.y + (rect.h - 16.0) * 0.5,
            rect.w - 16.0,
            18.0,
        ),
        12.5,
        TextWeight::Bold,
        TextAlign::Center,
        pal.text_primary,
        label,
    );
    scene.set_layer(prev_layer);
    hits.push(Hit {
        bounds: rect,
        action,
    });
}

fn compose_slider(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    bounds: Rect,
    value: f32,
    action: UiAction,
    enabled: bool,
    fill: Color,
) {
    let clamped = value.clamp(0.0, 1.0);
    let cy = bounds.y + bounds.h * 0.5;
    scene.solid(
        Rect::new(bounds.x, cy - 2.5, bounds.w, 5.0),
        2.5,
        color(0xFFFFFF, 0.22),
    );
    if enabled {
        let filled_w = (bounds.w * clamped).clamp(0.0, bounds.w);
        if filled_w > 0.5 {
            scene.solid(Rect::new(bounds.x, cy - 2.5, filled_w, 5.0), 2.5, fill);
        }
        let thumb_r = 6.0;
        let thumb_cx = bounds.x + bounds.w * clamped;
        scene.solid(
            Rect::new(
                thumb_cx - thumb_r,
                cy - thumb_r,
                thumb_r * 2.0,
                thumb_r * 2.0,
            ),
            thumb_r,
            fill,
        );
        hits.push(Hit {
            bounds: Rect::new(bounds.x, bounds.y - 6.0, bounds.w, bounds.h + 12.0),
            action,
        });
    }
}

fn compose_wavy_slider(
    scene: &mut Scene,
    hits: &mut Vec<Hit>,
    bounds: Rect,
    value: f32,
    phase: f32,
    action: UiAction,
    fill: Color,
) {
    let clamped = value.clamp(0.0, 1.0);
    let cy = bounds.y + bounds.h * 0.5;
    let split_x = bounds.x + bounds.w * clamped;
    let remain_w = (bounds.x + bounds.w - split_x).max(0.0);
    if remain_w > 0.5 {
        scene.solid(
            Rect::new(split_x, cy - 2.0, remain_w, 4.0),
            2.0,
            color(0xFFFFFF, 0.22),
        );
    }
    let filled_w = (bounds.w * clamped).clamp(0.0, bounds.w);
    if filled_w > 4.0 {
        scene.wavy_bar(Rect::new(bounds.x, cy - 6.0, filled_w, 12.0), phase, fill);
    }
    let thumb_r = 6.0;
    scene.solid(
        Rect::new(
            split_x - thumb_r,
            cy - thumb_r,
            thumb_r * 2.0,
            thumb_r * 2.0,
        ),
        thumb_r,
        fill,
    );
    hits.push(Hit {
        bounds: Rect::new(bounds.x, bounds.y - 6.0, bounds.w, bounds.h + 12.0),
        action,
    });
}

fn is_hovered(hover: &Option<UiAction>, action: &UiAction) -> bool {
    hover.as_ref().is_some_and(|h| same_target(h, action))
}

fn format_duration(playback: &UiPlayback) -> String {
    if playback.live {
        "LIVE".into()
    } else if playback.duration_ns == 0 {
        "--:--".into()
    } else {
        format_time(playback.duration_ns)
    }
}

fn format_time(ns: u64) -> String {
    let seconds = ns / 1_000_000_000;
    if seconds >= 3600 {
        format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60)
    } else {
        format!("{}:{:02}", seconds / 60, seconds % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hovered_library_cards_keep_content_above_glass() {
        let playlist = UiPlaylistRef {
            id: "playlist".into(),
            title: "Playlist".into(),
            image: Some(TextureId(17)),
            ..Default::default()
        };
        let mut state = UiViewState {
            route: Route::LibrarySection(LibraryFilter::Stats),
            playlists: std::slice::from_ref(&playlist),
            ..Default::default()
        };
        let bounds = Rect::new(220.0, 58.0, 1100.0, 840.0);
        let pal = Palette::from_config(&state.glass_config, 840.0);
        let mut scene = Scene::default();
        let mut hits = Vec::new();
        let actions = [
            UiAction::OpenLibrarySection(LibraryFilter::Stats),
            UiAction::OpenPlaylist(playlist.id.clone()),
        ];
        for action in actions {
            scene.reset();
            scene.set_layer(Layer::Base);
            hits.clear();
            state.hover = None;
            compose_library(&mut scene, &mut hits, bounds, 900.0, &state, &pal);
            let card = hits.iter().find(|hit| hit.action == action).unwrap().bounds;
            state.cursor = [card.x + 10.0, card.y + 10.0];
            state.hover = Some(action);
            scene.reset();
            scene.set_layer(Layer::Base);
            hits.clear();
            compose_library(&mut scene, &mut hits, bounds, 900.0, &state, &pal);
            assert!(scene.glass.iter().any(|glass| glass.bounds == card.inset(-4.0)));
            assert!(scene.elements.iter().any(|element| matches!(element,
                crate::Element::Text { x, y, .. } if card.contains(*x, *y)
            )));
        }
    }

    #[test]
    fn volume_fill_blends_over_the_glass_track() {
        let mut scene = Scene::default();
        let mut hits = Vec::new();
        let mut state = UiViewState {
            route: Route::NowPlaying,
            ..Default::default()
        };
        state.playback.has_track = true;
        state.playback.volume = 0.74;
        compose_ui(&mut scene, &mut hits, 1280.0, 800.0, &state);
        let track = hits.iter().find(|hit| matches!(hit.action, UiAction::Volume(_))).unwrap().bounds;
        let outer = scene.glass.iter().position(|glass| glass.bounds == track).unwrap();
        assert!(scene.glass[outer + 1..].iter().any(|glass| {
            (0.0..1.0).contains(&glass.opacity)
                && glass.bounds.x == track.x + 3.0
                && glass.bounds.y == track.y + 3.0
        }));
    }

    #[test]
    fn playback_duration_distinguishes_long_tracks_and_live_streams() {
        let mut playback = UiPlayback::default();
        assert_eq!(format_duration(&playback), "--:--");
        playback.duration_ns = 36_085_000_000_000;
        assert_eq!(format_duration(&playback), "10:01:25");
        playback.live = true;
        assert_eq!(format_duration(&playback), "LIVE");
    }

    #[test]
    fn dock_hit_targets_appear_after_playback_reveal() {
        let mut scene = Scene::default();
        let mut hits = Vec::new();
        let mut state = UiViewState::default();
        state.playback.has_track = true;
        compose_ui(&mut scene, &mut hits, 1280.0, 820.0, &state);
        assert!(!hits.iter().any(|hit| hit.action == UiAction::TogglePlay));
        state.dock_opacity = 1.0;
        compose_ui(&mut scene, &mut hits, 1280.0, 820.0, &state);
        assert!(hits.iter().any(|hit| hit.action == UiAction::TogglePlay));
    }

    #[test]
    fn video_viewport_waits_for_the_centered_reveal() {
        let mut scene = Scene::default();
        let mut hits = Vec::new();
        let mut state = UiViewState {
            route: Route::NowPlaying,
            ..UiViewState::default()
        };
        state.player_config.video_enabled = true;
        state.playback.mode = NowPlayingMode::Video;
        state.playback.has_track = true;
        state.anim.mode_slide.snap(1.0);
        let entering = compose_ui(&mut scene, &mut hits, 1280.0, 820.0, &state);
        assert!(entering.video_rect.is_none());
        state.anim.mode_slide.snap(0.0);
        let ready = compose_ui(&mut scene, &mut hits, 1280.0, 820.0, &state);
        let rect = ready.video_rect.expect("video viewport");
        assert!((rect.x + rect.w * 0.5 - 640.0).abs() < 0.01);
        state.player_config.video_enabled = false;
        let disabled = compose_ui(&mut scene, &mut hits, 1280.0, 820.0, &state);
        assert!(disabled.video_rect.is_none());
        assert!(!hits.iter().any(|h| h.action == UiAction::SetNowPlayingMode(NowPlayingMode::Video)));
        state.playback.mode = NowPlayingMode::Lyrics;
        compose_ui(&mut scene, &mut hits, 1280.0, 820.0, &state);
        assert!(!hits.iter().any(|h| h.action == UiAction::SetNowPlayingMode(NowPlayingMode::Video)));
        assert!(!same_target(
            &UiAction::PlayTrack {
                id: String::from("a"),
                index: 0,
            },
            &UiAction::PlayTrack {
                id: String::from("b"),
                index: 0,
            }
        ));
        let (win_cols, win_w) = radio_grid_metrics(960.0);
        let (full_cols, full_w) = radio_grid_metrics(1630.0);
        assert_eq!(win_cols, 4);
        assert!(full_cols >= 7);
        assert!(win_w <= 240.0 && full_w <= 240.0);
    }

    #[test]
    fn graphics_quality_buttons_select_their_sample_count() {
        let mut scene = Scene::default();
        let mut hits = Vec::new();
        let state = UiViewState {
            route: Route::Settings,
            settings_tab: SettingsTab::Graphics,
            ..UiViewState::default()
        };
        compose_ui(&mut scene, &mut hits, 900.0, 700.0, &state);
        let mut samples = Vec::new();
        for hit in &hits {
            if let UiAction::SetGlassAntialiasing(quality) = hit.action {
                let b = hit.bounds;
                let selected = hit_at(&hits, b.x + b.w * 0.5, b.y + b.h * 0.5);
                assert_eq!(selected.as_ref(), Some(&hit.action));
                samples.push(quality.samples());
            }
        }
        assert_eq!(samples, [1, 4, 8, 16]);
    }

    #[test]
    fn video_background_controls_are_interactive() {
        let mut scene = Scene::default();
        let mut hits = Vec::new();
        let state = UiViewState {
            route: Route::Settings,
            settings_tab: SettingsTab::Background,
            has_custom_background: true,
            background_video: true,
            background_config: AppBackgroundConfig {
                mode: AppBackgroundMode::CustomImage,
                ..Default::default()
            },
            ..Default::default()
        };
        compose_ui(&mut scene, &mut hits, 1366.0, 900.0, &state);
        let mut sliders = 0;
        let mut modes = 0;
        let mut qualities = 0;
        for hit in &hits {
            let b = hit.bounds;
            let action = hit_at(&hits, b.x + b.w * 0.5, b.y + b.h * 0.5);
            match hit.action {
                UiAction::SetBackgroundParam(p, _) => {
                    assert_eq!(action, Some(UiAction::SetBackgroundParam(p, 0.5)));
                    sliders += 1;
                }
                UiAction::SetBackgroundPlayback(_) => {
                    assert_eq!(action.as_ref(), Some(&hit.action));
                    modes += 1;
                }
                UiAction::SetBackgroundVideoQuality(_) => {
                    assert_eq!(action.as_ref(), Some(&hit.action));
                    qualities += 1;
                }
                _ => {}
            }
        }
        assert_eq!((sliders, modes, qualities), (5, 3, 3));
    }

    #[test]
    fn search_pagination_appends_below_initial_cards() {
        let track = |id: &str| UiTrack {
            id: id.into(),
            title: format!("Song {id}"),
            artist: "Artist".into(),
            album: "Album".into(),
            duration_text: "3:00".into(),
            image: None,
            explicit: false,
            is_video: false,
            artist_id: None,
        };
        let card = |id: &str, kind: UiItemKind| UiCard {
            id: id.into(),
            title: format!("Card {id}"),
            subtitle: "Playlist".into(),
            kind,
            image: None,
            badge: None,
        };

        let page0 = UiSearchPage {
            tracks: vec![track("s1"), track("s2")],
            cards: vec![
                card("p1", UiItemKind::Playlist),
                card("a1", UiItemKind::Artist),
            ],
        };
        let page1 = UiSearchPage {
            tracks: vec![track("s3"), track("s4")],
            cards: vec![card("p2", UiItemKind::Playlist)],
        };
        let page2 = UiSearchPage {
            tracks: vec![track("s5")],
            cards: Vec::new(),
        };

        let mut scene = Scene::default();
        let mut hits_initial = Vec::new();
        let state_initial = UiViewState {
            route: Route::Tab(NavTab::Search),
            active_tab: NavTab::Search,
            search_query: "test".into(),
            search_pages: std::slice::from_ref(&page0),
            has_more: true,
            ..Default::default()
        };
        compose_ui(&mut scene, &mut hits_initial, 1280.0, 2200.0, &state_initial);

        let card_p1_before = hits_initial
            .iter()
            .find(|h| {
                matches!(
                    &h.action,
                    UiAction::OpenCard {
                        kind: UiItemKind::Playlist,
                        id,
                    } if id == "p1"
                )
            })
            .expect("initial playlist card")
            .bounds;

        let pages = vec![page0, page1, page2];
        let mut hits_paged = Vec::new();
        let state_paged = UiViewState {
            route: Route::Tab(NavTab::Search),
            active_tab: NavTab::Search,
            search_query: "test".into(),
            search_pages: &pages,
            has_more: true,
            ..Default::default()
        };
        compose_ui(&mut scene, &mut hits_paged, 1280.0, 2200.0, &state_paged);

        let card_p1_after = hits_paged
            .iter()
            .find(|h| {
                matches!(
                    &h.action,
                    UiAction::OpenCard {
                        kind: UiItemKind::Playlist,
                        id,
                    } if id == "p1"
                )
            })
            .expect("initial playlist card after pagination")
            .bounds;
        assert_eq!(card_p1_before, card_p1_after);

        let song_s3 = hits_paged
            .iter()
            .find(|h| matches!(&h.action, UiAction::PlayTrack { id, index: 2 } if id == "s3"))
            .expect("page 1 song")
            .bounds;
        assert!(song_s3.y > card_p1_after.y + card_p1_after.h);

        let card_p2 = hits_paged
            .iter()
            .find(|h| {
                matches!(
                    &h.action,
                    UiAction::OpenCard {
                        kind: UiItemKind::Playlist,
                        id,
                    } if id == "p2"
                )
            })
            .expect("page 1 playlist card")
            .bounds;
        assert!(card_p2.y > song_s3.y + song_s3.h);

        let song_s5 = hits_paged
            .iter()
            .find(|h| matches!(&h.action, UiAction::PlayTrack { id, index: 4 } if id == "s5"))
            .expect("page 2 song")
            .bounds;
        assert!(song_s5.y > card_p2.y + card_p2.h);
    }

    #[test]
    fn compose_all_routes_settings_and_exact_slider_math() {
        let mut scene = Scene::default();
        let mut hits = Vec::new();
        let mut state = UiViewState {
            route: Route::Settings,
            settings_tab: SettingsTab::LiquidGlass,
            ..UiViewState::default()
        };
        compose_ui(&mut scene, &mut hits, 1280.0, 800.0, &state);
        assert!(!hits.is_empty());
        assert!(!scene.glass.is_empty());

        let blur_hit = hits
            .iter()
            .find(|h| {
                matches!(
                    h.action,
                    UiAction::SetGlassParam {
                        param: GlassParam::BlurRadius,
                        ..
                    }
                )
            })
            .expect("blur slider hit");
        let mid_x = blur_hit.bounds.x + blur_hit.bounds.w * 0.5;
        let mid_y = blur_hit.bounds.y + blur_hit.bounds.h * 0.5;
        match hit_at(&hits, mid_x, mid_y) {
            Some(UiAction::SetGlassParam {
                param: GlassParam::BlurRadius,
                value,
            }) => assert!(
                (value - 1.5).abs() < 0.02,
                "expected midpoint 1.5, got {value}"
            ),
            other => panic!("unexpected hit: {:?}", other),
        }

        for tab in SettingsTab::ALL {
            state.settings_tab = tab;
            compose_ui(&mut scene, &mut hits, 1280.0, 800.0, &state);
            assert!(!hits.is_empty());
        }

        let mut anim = UiAnimState::default();
        anim.set_sidebar_collapsed(true);
        anim.trigger_route_bounce();
        assert!(anim.tick(0.016, true));

        anim.trigger_startup_splash();
        assert!((anim.splash_opacity() - 1.0).abs() < 0.001);
        for _ in 0..30 {
            anim.tick(0.05, false);
        }
        assert!(anim.splash_opacity() <= 0.001);
    }
}
