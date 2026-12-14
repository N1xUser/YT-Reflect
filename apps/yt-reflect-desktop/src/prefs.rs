use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use yt_reflect_domain::equalizer::{DolbyAtmosMode, EqualizerPreset};
use yt_reflect_domain::queue::Queue;
use yt_reflect_ui::{AppBackgroundConfig, AudioQualityPref, GlassConfig, LyricsConfig, PlayerConfig};
use serde::{Deserialize, Serialize};

const SETTINGS_MAX: u64 = 2 * 1024 * 1024;
const MAX_RECENT_TRACKS: usize = 64;
const MAX_RECENT_SEARCHES: usize = 24;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub artist_id: Option<String>,
    pub album: String,
    pub duration_secs: Option<u64>,
    pub thumbnail_url: Option<String>,
    pub explicit: bool,
    pub is_video: bool,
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
        Ok(prefs)
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        let directory = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        fs::create_dir_all(directory)?;
        let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut file = File::create(&temporary)?;
        serde_json::to_writer(&mut file, self)?;
        file.flush()?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)?;
        #[cfg(unix)]
        File::open(directory)?.sync_all()?;
        Ok(())
    }

    pub fn is_liked(&self, id: &str) -> bool {
        self.liked_ids.iter().any(|item| item == id)
    }

    pub fn toggle_like(&mut self, id: &str) -> bool {
        if let Some(pos) = self.liked_ids.iter().position(|item| item == id) {
            self.liked_ids.remove(pos);
            false
        } else {
            self.liked_ids.push(id.to_owned());
            true
        }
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
    }
}
