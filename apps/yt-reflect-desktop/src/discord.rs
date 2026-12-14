use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use discord_presence::Client;
use discord_presence::models::{Activity, ActivityType, DisplayType};

const DEFAULT_CLIENT_ID: u64 = 1_177_081_335_727_267_940;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum DiscordRpcStatus {
    Disabled = 0,
    Disconnected = 1,
    Connected = 2,
}

impl DiscordRpcStatus {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Disconnected,
            2 => Self::Connected,
            _ => Self::Disabled,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscordPresenceTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub thumbnail_url: Option<String>,
    pub playing: bool,
    pub position_secs: u64,
    pub duration_secs: Option<u64>,
}

enum Command {
    SetEnabled(bool),
    Update(Option<DiscordPresenceTrack>),
    Shutdown,
}

pub struct DiscordRpc {
    tx: Option<Sender<Command>>,
    worker: Option<JoinHandle<()>>,
    status: Arc<AtomicU8>,
}

impl DiscordRpc {
    pub fn spawn(enabled: bool, client_id: Option<String>) -> Self {
        let (tx, rx) = mpsc::channel();
        let status = Arc::new(AtomicU8::new(if enabled {
            DiscordRpcStatus::Disconnected as u8
        } else {
            DiscordRpcStatus::Disabled as u8
        }));
        let worker_status = Arc::clone(&status);
        let parsed_id = client_id
            .as_deref()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .filter(|&id| id > 0)
            .unwrap_or(DEFAULT_CLIENT_ID);
        let worker = thread::Builder::new()
            .name(String::from("yt-reflect-discord-rpc"))
            .spawn(move || run_worker(rx, worker_status, enabled, parsed_id))
            .ok();
        Self {
            tx: Some(tx),
            worker,
            status,
        }
    }

    pub fn set_enabled(&self, enabled: bool) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Command::SetEnabled(enabled));
        }
    }

    pub fn update(&self, track: Option<DiscordPresenceTrack>) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Command::Update(track));
        }
    }

    pub fn status(&self) -> DiscordRpcStatus {
        DiscordRpcStatus::from_u8(self.status.load(Ordering::Acquire))
    }

    pub fn shutdown(&mut self) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(Command::Shutdown);
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Drop for DiscordRpc {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn clamp_discord_text(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let count = trimmed.chars().count();
    let mut out = if count > max_chars {
        let mut s: String = trimmed.chars().take(max_chars.saturating_sub(3)).collect();
        s.push_str("...");
        s
    } else {
        trimmed.to_owned()
    };
    if out.chars().count() < 2 {
        out.push('\u{3164}');
    }
    out
}

fn build_activity(act: Activity, track: &DiscordPresenceTrack) -> Activity {
    let details = clamp_discord_text(
        if track.title.is_empty() {
            "Youtube Reflect"
        } else {
            &track.title
        },
        128,
    );
    let state_raw = if !track.artist.is_empty() && !track.album.is_empty() {
        format!("{} - {}", track.artist, track.album)
    } else if !track.artist.is_empty() {
        track.artist.clone()
    } else if track.playing {
        String::from("Listening on Youtube Reflect")
    } else {
        String::from("Paused")
    };
    let state = clamp_discord_text(&state_raw, 128);

    let mut act = act
        .name("Youtube Reflect")
        .activity_type(ActivityType::Listening)
        .status_display(DisplayType::Details)
        .details(details)
        .state(state)
        .instance(false);

    if track.playing {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let start = now.saturating_sub(track.position_secs);
        let end = track
            .duration_secs
            .filter(|&d| d > 0)
            .map(|d| start.saturating_add(d));
        act = act.timestamps(|ts| {
            let ts = ts.start(start);
            if let Some(end_ts) = end {
                ts.end(end_ts)
            } else {
                ts
            }
        });
    }

    let large_text = clamp_discord_text(
        if track.album.is_empty() {
            "Youtube Reflect"
        } else {
            &track.album
        },
        128,
    );
    let thumb = track
        .thumbnail_url
        .as_deref()
        .filter(|u| u.starts_with("https://") || u.starts_with("http://"))
        .map(str::to_owned);

    act = act.assets(|mut assets| {
        assets = assets.large_text(large_text);
        if let Some(url) = thumb {
            assets = assets.large_image(url);
        }
        assets
    });

    if !track.id.is_empty()
        && track.id.len() <= 24
        && track
            .id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        let url = format!("https://music.youtube.com/watch?v={}", track.id);
        act = act.append_buttons(|button| button.label("Listen on Youtube Reflect").url(url));
    }

    act
}

fn start_client(client_id: u64, status: Arc<AtomicU8>) -> Client {
    let mut client = Client::new(client_id);
    let ready_status = Arc::clone(&status);
    client
        .on_ready(move |_| {
            ready_status.store(DiscordRpcStatus::Connected as u8, Ordering::Release);
        })
        .persist();
    let disc_status = Arc::clone(&status);
    client
        .on_disconnected(move |_| {
            disc_status.store(DiscordRpcStatus::Disconnected as u8, Ordering::Release);
        })
        .persist();
    let err_status = Arc::clone(&status);
    client
        .on_error(move |_| {
            if !Client::is_ready() {
                err_status.store(DiscordRpcStatus::Disconnected as u8, Ordering::Release);
            }
        })
        .persist();
    client.start();
    client
}

fn stop_client(client: Option<Client>) {
    if let Some(mut c) = client {
        let _ = c.clear_activity();
        let _ = c.shutdown();
    }
}

fn run_worker(
    rx: Receiver<Command>,
    status: Arc<AtomicU8>,
    mut enabled: bool,
    client_id: u64,
) {
    let mut client: Option<Client> = if enabled {
        Some(start_client(client_id, Arc::clone(&status)))
    } else {
        None
    };
    let mut latest: Option<DiscordPresenceTrack> = None;
    let mut dirty = true;
    let mut last_ready = false;
    let mut last_push = Instant::now() - Duration::from_secs(10);

    loop {
        let timeout = if enabled {
            Duration::from_millis(800)
        } else {
            Duration::from_secs(10)
        };

        match rx.recv_timeout(timeout) {
            Ok(Command::SetEnabled(next)) => {
                if enabled != next {
                    enabled = next;
                    if !enabled {
                        stop_client(client.take());
                        status.store(DiscordRpcStatus::Disabled as u8, Ordering::Release);
                        last_ready = false;
                    } else {
                        status.store(DiscordRpcStatus::Disconnected as u8, Ordering::Release);
                        client = Some(start_client(client_id, Arc::clone(&status)));
                        dirty = true;
                        last_ready = false;
                    }
                }
            }
            Ok(Command::Update(track)) => {
                latest = track;
                dirty = true;
            }
            Ok(Command::Shutdown) | Err(RecvTimeoutError::Disconnected) => {
                stop_client(client.take());
                status.store(DiscordRpcStatus::Disabled as u8, Ordering::Release);
                break;
            }
            Err(RecvTimeoutError::Timeout) => {}
        }

        if !enabled {
            continue;
        }

        let is_ready = Client::is_ready();
        if is_ready {
            status.store(DiscordRpcStatus::Connected as u8, Ordering::Release);
            if !last_ready {
                dirty = true;
            }
        } else {
            status.store(DiscordRpcStatus::Disconnected as u8, Ordering::Release);
        }
        last_ready = is_ready;

        if dirty
            && is_ready
            && last_push.elapsed() >= Duration::from_millis(500)
            && let Some(active) = client.as_mut()
        {
            let res = match &latest {
                Some(track) => active.set_activity(|act| build_activity(act, track)),
                None => active.clear_activity(),
            };
            if res.is_ok() {
                dirty = false;
                last_push = Instant::now();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_listening_activity_with_discord_presence() {
        let track = DiscordPresenceTrack {
            id: String::from("dQw4w9WgXcQ"),
            title: String::from("Never Gonna Give You Up"),
            artist: String::from("Rick Astley"),
            album: String::from("Whenever You Need Somebody"),
            thumbnail_url: Some(String::from("https://lh3.googleusercontent.com/cover.jpg")),
            playing: true,
            position_secs: 42,
            duration_secs: Some(213),
        };
        let act = build_activity(Activity::new(), &track);
        assert_eq!(act.details.as_deref(), Some("Never Gonna Give You Up"));
        assert_eq!(act.activity_type, Some(ActivityType::Listening));
        assert!(act.timestamps.is_some());
        assert!(act.assets.is_some());
        assert!(!act.buttons.is_empty());
    }
}
