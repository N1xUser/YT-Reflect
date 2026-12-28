use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::thread::{self, JoinHandle};

use serde::{Deserialize, Serialize};
use yt_reflect_domain::equalizer::{DolbyAtmosMode, EqualizerPreset};
use yt_reflect_domain::queue::Queue;
use yt_reflect_ui::{
    AppBackgroundConfig, AudioQualityPref, GlassConfig, LyricsConfig, PlayerConfig,
};

const SETTINGS_MAX: u64 = 32 * 1024 * 1024;
const MAX_RECENT_TRACKS: usize = 64;
const MAX_RECENT_SEARCHES: usize = 24;
const MAX_SESSION_TRACKS: usize = 200;
pub const MIN_FPS: u32 = 30;
pub const MAX_FPS: u32 = 300;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub artist_id: Option<String>,
    pub album: String,
    pub album_id: Option<String>,
    pub duration_secs: Option<u64>,
    pub thumbnail_url: Option<String>,
    pub explicit: bool,
    pub is_video: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DownloadedTrack {
    pub track: SavedTrack,
    pub path: PathBuf,
    pub loudness_db_x100: Option<i32>,
    pub bytes: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HiddenItem {
    pub id: String,
    pub title: String,
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub queue: Queue,
    pub equalizer: EqualizerPreset,
    pub eq_enabled: bool,
    pub eq_gains: [f32; 10],
    pub audio_quality: AudioQualityPref,
    pub audio_normalization: bool,
    pub dolby_atmos: bool,
    pub dolby_atmos_mode: DolbyAtmosMode,
    pub audio_output_device: Option<String>,
    pub discord_rpc_enabled: bool,
    pub discord_mute_on_stream: bool,
    pub discord_client_id: Option<String>,
    pub crossfade_ms: u64,
    pub volume: f32,
    pub position_ns: u64,
    pub liked_ids: Vec<String>,
    pub starred_artists: Vec<String>,
    pub recently_played: Vec<SavedTrack>,
    pub recent_searches: Vec<String>,
    pub glass_config: GlassConfig,
    pub background_config: AppBackgroundConfig,
    pub custom_bg_path: Option<PathBuf>,
    pub custom_bg_original: Option<PathBuf>,
    pub custom_bg_fps: Option<f64>,
    pub player_config: PlayerConfig,
    pub lyrics_config: LyricsConfig,
    pub keyboard_shortcuts_enabled: bool,
    pub sidebar_collapsed: bool,
    pub shuffle: bool,
    pub show_ytm_banner: bool,
    /// Zero follows the monitor.
    pub max_fps: u32,
    pub autoplay: bool,
    pub disliked_ids: Vec<String>,
    pub hidden: Vec<HiddenItem>,
    pub hide_recommended_albums: bool,
    pub downloads: Vec<DownloadedTrack>,
    pub session: Vec<SavedTrack>,
    pub lyrics_offsets: HashMap<String, i32>,
    pub session_index: usize,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            queue: Queue::default(),
            equalizer: EqualizerPreset::Flat,
            eq_enabled: true,
            eq_gains: [0.0; 10],
            audio_quality: AudioQualityPref::Auto,
            audio_normalization: false,
            dolby_atmos: false,
            dolby_atmos_mode: DolbyAtmosMode::Dynamic,
            audio_output_device: None,
            discord_rpc_enabled: false,
            discord_mute_on_stream: false,
            discord_client_id: None,
            crossfade_ms: 0,
            volume: 0.8,
            position_ns: 0,
            liked_ids: Vec::new(),
            starred_artists: Vec::new(),
            recently_played: Vec::new(),
            recent_searches: Vec::new(),
            glass_config: GlassConfig::default(),
            background_config: AppBackgroundConfig::default(),
            custom_bg_path: None,
            custom_bg_original: None,
            custom_bg_fps: None,
            player_config: PlayerConfig::default(),
            lyrics_config: LyricsConfig::default(),
            keyboard_shortcuts_enabled: true,
            sidebar_collapsed: false,
            shuffle: false,
            show_ytm_banner: true,
            max_fps: 0,
            autoplay: true,
            disliked_ids: Vec::new(),
            hidden: Vec::new(),
            hide_recommended_albums: false,
            downloads: Vec::new(),
            session: Vec::new(),
            lyrics_offsets: HashMap::new(),
            session_index: 0,
        }
    }
}

impl Preferences {
    pub fn load(path: &Path) -> io::Result<Self> {
        let mut bytes = Vec::new();
        File::open(path)?
            .take(SETTINGS_MAX + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > SETTINGS_MAX {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "YT-Reflect settings file is too large",
            ));
        }
        let mut prefs: Self = serde_json::from_slice(&bytes)?;
        prefs.queue.validate();
        prefs.volume = prefs.volume.clamp(0.0, 1.0);
        prefs.crossfade_ms = prefs.crossfade_ms.min(6000);
        prefs.recently_played.truncate(MAX_RECENT_TRACKS);
        prefs.recent_searches.truncate(MAX_RECENT_SEARCHES);
        if prefs.max_fps != 0 {
            prefs.max_fps = prefs.max_fps.clamp(MIN_FPS, MAX_FPS);
        }
        prefs.downloads.retain(|item| item.path.is_file());
        Ok(prefs)
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        write_settings(path, &serde_json::to_vec(self)?)
    }

    pub fn is_liked(&self, id: &str) -> bool {
        self.liked_ids.iter().any(|item| item == id)
    }

    pub fn toggle_like(&mut self, id: &str) -> bool {
        if let Some(pos) = self.liked_ids.iter().position(|item| item == id) {
            self.liked_ids.remove(pos);
            false
        } else {
            self.disliked_ids.retain(|item| item != id);
            self.liked_ids.push(id.to_owned());
            true
        }
    }

    pub fn is_disliked(&self, id: &str) -> bool {
        self.disliked_ids.iter().any(|item| item == id)
    }

    /// A song is liked or disliked, never both.
    pub fn toggle_dislike(&mut self, id: &str) -> bool {
        if let Some(pos) = self.disliked_ids.iter().position(|item| item == id) {
            self.disliked_ids.remove(pos);
            return false;
        }
        self.liked_ids.retain(|item| item != id);
        self.disliked_ids.push(id.to_owned());
        true
    }

    pub fn is_hidden(&self, id: &str) -> bool {
        self.hidden.iter().any(|item| item.id == id)
    }

    pub fn hide(&mut self, id: &str, title: &str) {
        if !id.is_empty() && !self.is_hidden(id) {
            self.hidden.push(HiddenItem {
                id: id.to_owned(),
                title: title.to_owned(),
            });
        }
    }

    pub fn download(&self, id: &str) -> Option<&DownloadedTrack> {
        self.downloads.iter().find(|item| item.track.id == id)
    }

    pub fn record_session(&mut self, tracks: Vec<SavedTrack>, current: usize) {
        // Keep the current song and what follows it when the queue is very long.
        let skipped = if tracks.len() > MAX_SESSION_TRACKS {
            current
                .saturating_sub(20)
                .min(tracks.len() - MAX_SESSION_TRACKS)
        } else {
            0
        };
        self.session = tracks
            .into_iter()
            .skip(skipped)
            .take(MAX_SESSION_TRACKS)
            .collect();
        self.session_index = current - skipped.min(current);
    }

    pub fn is_starred_artist(&self, id: &str) -> bool {
        self.starred_artists.iter().any(|item| item == id)
    }

    pub fn toggle_star_artist(&mut self, id: &str) -> bool {
        if let Some(pos) = self.starred_artists.iter().position(|item| item == id) {
            self.starred_artists.remove(pos);
            false
        } else {
            self.starred_artists.push(id.to_owned());
            true
        }
    }

    pub fn record_recent(&mut self, track: SavedTrack) {
        if track.id.is_empty() {
            return;
        }
        self.recently_played.retain(|item| item.id != track.id);
        self.recently_played.insert(0, track);
        self.recently_played.truncate(MAX_RECENT_TRACKS);
    }

    pub fn record_search(&mut self, query: &str) {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return;
        }
        self.recent_searches
            .retain(|item| !item.eq_ignore_ascii_case(trimmed));
        self.recent_searches.insert(0, trimmed.to_owned());
        self.recent_searches.truncate(MAX_RECENT_SEARCHES);
    }
}

/// Songs are saved here with readable names, so other players can open them as well.
pub fn downloads_directory(ephemeral: bool) -> PathBuf {
    match location().filter(|_| !ephemeral) {
        Some(settings) => settings.with_file_name("Downloads"),
        None => std::env::temp_dir().join("YT-Reflect-Downloads"),
    }
}

fn write_settings(path: &Path, settings: &[u8]) -> io::Result<()> {
    let directory = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(directory)?;
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = File::create(&temporary)?;
    file.write_all(settings)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&temporary, path)?;
    #[cfg(unix)]
    File::open(directory)?.sync_all()?;
    Ok(())
}

/// Saves the settings without making the window wait for the disk.
#[derive(Default)]
pub struct Saver {
    worker: Option<(Sender<Vec<u8>>, JoinHandle<()>)>,
}

impl Saver {
    pub fn save(&mut self, prefs: &Preferences, path: &Path) -> io::Result<()> {
        let settings = serde_json::to_vec(prefs)?;
        if self.worker.is_none() {
            let (sender, receiver) = channel::<Vec<u8>>();
            let path = path.to_owned();
            let thread = thread::Builder::new()
                .name("Settings".into())
                .spawn(move || {
                    while let Ok(mut settings) = receiver.recv() {
                        // Only the latest settings matter.
                        while let Ok(newer) = receiver.try_recv() {
                            settings = newer;
                        }
                        if let Err(error) = write_settings(&path, &settings) {
                            eprintln!("Could not save settings: {error}");
                        }
                    }
                })?;
            self.worker = Some((sender, thread));
        }
        if let Some((sender, _)) = &self.worker {
            let _ = sender.send(settings);
        }
        Ok(())
    }

    /// Waits until everything is on the disk.
    pub fn finish(&mut self) {
        if let Some((sender, thread)) = self.worker.take() {
            drop(sender);
            let _ = thread.join();
        }
    }
}

pub fn location() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let directory = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(target_os = "windows"))]
    let directory = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .map(|p| p.join(".config"))
        });
    directory.map(|root| root.join("YT-Reflect").join("settings.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_profile_without_video_enabled_defaults_false() {
        let legacy_json = r#"{"player_config":{"layout":"Squared","full_bleed":false}}"#;
        let prefs: Preferences = serde_json::from_str(legacy_json).expect("legacy json");
        assert!(!prefs.player_config.video_enabled);
        assert!(prefs.autoplay);
        assert_eq!(prefs.max_fps, 0);
    }

    #[test]
    fn likes_and_dislikes_exclude_each_other() {
        let mut prefs = Preferences::default();
        assert!(prefs.toggle_like("a"));
        assert!(prefs.toggle_dislike("a"));
        assert!(!prefs.is_liked("a") && prefs.is_disliked("a"));
        assert!(prefs.toggle_like("a"));
        assert!(prefs.is_liked("a") && !prefs.is_disliked("a"));
        assert!(prefs.toggle_dislike("a"));
        assert!(!prefs.toggle_dislike("a"));
        assert!(!prefs.is_liked("a") && !prefs.is_disliked("a"));
    }

    #[test]
    fn long_sessions_keep_the_current_song() {
        let mut prefs = Preferences::default();
        let tracks = |count: usize| {
            (0..count)
                .map(|i| SavedTrack {
                    id: i.to_string(),
                    ..Default::default()
                })
                .collect::<Vec<_>>()
        };
        for (count, current) in [(3, 1), (500, 0), (500, 250), (500, 499)] {
            prefs.record_session(tracks(count), current);
            assert!(prefs.session.len() <= MAX_SESSION_TRACKS);
            assert_eq!(prefs.session[prefs.session_index].id, current.to_string());
        }
    }
}
