use std::time::Duration;

use yt_reflect_audio::{Snapshot, TrackInfo};
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
};
use winit::window::Window;

pub struct SystemTransport {
    controls: MediaControls,
    last_status: Option<(u64, bool, bool, u64)>,
}

impl SystemTransport {
    pub fn attach(
        window: &Window,
        event: impl Fn(MediaControlEvent) + Send + 'static,
    ) -> Option<Self> {
        #[cfg(target_os = "windows")]
        let hwnd = {
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            match window.window_handle().ok()?.as_raw() {
                RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as *mut std::ffi::c_void),
                _ => return None,
            }
        };
        #[cfg(not(target_os = "windows"))]
        let hwnd = {
            let _ = window;
            None
        };
        let mut controls = MediaControls::new(PlatformConfig {
            dbus_name: "yt_reflect_desktop",
            display_name: yt_reflect_ui::APP_NAME,
            hwnd,
        })
        .ok()?;
        controls.attach(event).ok()?;
        Some(Self {
            controls,
            last_status: None,
        })
    }

    pub fn metadata(&mut self, track: &TrackInfo, fallback: &str) {
        let _ = self.controls.set_metadata(MediaMetadata {
            title: track.title.as_deref().or(Some(fallback)),
            artist: track.artist.as_deref(),
            album: track.album.as_deref(),
            duration: track.duration_ns.map(Duration::from_nanos),
            ..Default::default()
        });
    }

    pub fn metadata_fields(
        &mut self,
        title: &str,
        artist: Option<&str>,
        album: Option<&str>,
        duration_ns: Option<u64>,
    ) {
        let _ = self.controls.set_metadata(MediaMetadata {
            title: Some(title),
            artist,
            album,
            duration: duration_ns.map(Duration::from_nanos),
            ..Default::default()
        });
    }

    pub fn playback(&mut self, snapshot: Snapshot) {
        let state = (
            snapshot.request,
            snapshot.playing,
            snapshot.ended,
            snapshot.position_ns / 1_000_000_000,
        );
        if self.last_status == Some(state) {
            return;
        }
        self.last_status = Some(state);
        let progress = Some(MediaPosition(Duration::from_nanos(snapshot.position_ns)));
        let playback = if snapshot.ended {
            MediaPlayback::Stopped
        } else if snapshot.playing {
            MediaPlayback::Playing { progress }
        } else {
            MediaPlayback::Paused { progress }
        };
        let _ = self.controls.set_playback(playback);
    }

    pub fn volume(&mut self, volume: f32) {
        #[cfg(target_os = "linux")]
        let _ = self.controls.set_volume(f64::from(volume));
        #[cfg(not(target_os = "linux"))]
        let _ = volume;
    }
}
