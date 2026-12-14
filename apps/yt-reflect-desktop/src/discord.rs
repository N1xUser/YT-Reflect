use std::io::{Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

const DEFAULT_CLIENT_ID: &str = "1352410782909038694";
const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;
const OP_CLOSE: u32 = 2;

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
        let worker = thread::Builder::new()
            .name(String::from("yt-reflect-discord-rpc"))
            .spawn(move || run_worker(rx, worker_status, enabled, client_id))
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

struct IpcConn {
    #[cfg(target_os = "windows")]
    pipe: std::fs::File,
    #[cfg(unix)]
    stream: std::os::unix::net::UnixStream,
    nonce: u64,
}

impl IpcConn {
    fn connect(client_id: &str) -> Option<Self> {
        let mut conn = Self::open_transport()?;
        let handshake = json!({
            "v": 1,
            "client_id": client_id,
        });
        if conn.write_packet(OP_HANDSHAKE, &handshake).is_err() {
            return None;
        }
        let _ = conn.read_packet();
        Some(conn)
    }

    #[cfg(target_os = "windows")]
    fn open_transport() -> Option<Self> {
        use std::fs::OpenOptions;
        for index in 0..10 {
            let path = format!(r"\\.\pipe\discord-ipc-{index}");
            if let Ok(pipe) = OpenOptions::new().read(true).write(true).open(&path) {
                return Some(Self { pipe, nonce: 1 });
            }
        }
        None
    }

    #[cfg(unix)]
    fn open_transport() -> Option<Self> {
        use std::os::unix::net::UnixStream;
        let bases = [
            std::env::var("XDG_RUNTIME_DIR").ok(),
            std::env::var("TMPDIR").ok(),
            Some(String::from("/tmp")),
        ];
        for base in bases.into_iter().flatten() {
            for index in 0..10 {
                let path = format!("{base}/discord-ipc-{index}");
                if let Ok(stream) = UnixStream::connect(&path) {
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
                    let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));
                    return Some(Self { stream, nonce: 1 });
                }
            }
        }
        None
    }

    #[cfg(not(any(target_os = "windows", unix)))]
    fn open_transport() -> Option<Self> {
        None
    }

    fn write_packet(&mut self, opcode: u32, payload: &Value) -> std::io::Result<()> {
        let bytes = serde_json::to_vec(payload)?;
        let mut header = [0u8; 8];
        header[0..4].copy_from_slice(&opcode.to_le_bytes());
        header[4..8].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
        #[cfg(target_os = "windows")]
        {
            self.pipe.write_all(&header)?;
            self.pipe.write_all(&bytes)?;
            self.pipe.flush()?;
        }
        #[cfg(unix)]
        {
            self.stream.write_all(&header)?;
            self.stream.write_all(&bytes)?;
            self.stream.flush()?;
        }
        Ok(())
    }

    fn read_packet(&mut self) -> std::io::Result<(u32, Vec<u8>)> {
        let mut header = [0u8; 8];
        #[cfg(target_os = "windows")]
        self.pipe.read_exact(&mut header)?;
        #[cfg(unix)]
        self.stream.read_exact(&mut header)?;
        let opcode = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
        let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        if len > 256 * 1024 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "IPC frame too large",
            ));
        }
        let mut body = vec![0u8; len];
        #[cfg(target_os = "windows")]
        self.pipe.read_exact(&mut body)?;
        #[cfg(unix)]
        self.stream.read_exact(&mut body)?;
        Ok((opcode, body))
    }

    fn set_activity(&mut self, track: Option<&DiscordPresenceTrack>) -> std::io::Result<()> {
        self.nonce = self.nonce.wrapping_add(1);
        let activity = track.map(build_activity_json).unwrap_or(Value::Null);
        let payload = json!({
            "cmd": "SET_ACTIVITY",
            "args": {
                "pid": std::process::id(),
                "activity": activity,
            },
            "nonce": self.nonce.to_string(),
        });
        self.write_packet(OP_FRAME, &payload)?;
        let _ = self.read_packet();
        Ok(())
    }

    fn close(mut self) {
        let _ = self.set_activity(None);
        let _ = self.write_packet(OP_CLOSE, &json!({}));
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
        out.push(' ');
    }
    out
}

fn build_activity_json(track: &DiscordPresenceTrack) -> Value {
    let details = clamp_discord_text(
        if track.title.is_empty() {
            "YT-Reflect"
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
        String::from("Listening on YT-Reflect")
    } else {
        String::from("Paused")
    };
    let state = clamp_discord_text(&state_raw, 128);

    let mut activity = json!({
        "type": 2,
        "details": details,
        "state": state,
        "instance": false,
    });

    if track.playing {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let start = now.saturating_sub(track.position_secs);
        let mut ts = json!({ "start": start });
        if let Some(dur) = track.duration_secs
            && dur > 0
        {
            ts["end"] = json!(start.saturating_add(dur));
        }
        activity["timestamps"] = ts;
    }

    let mut assets = json!({
        "large_text": clamp_discord_text(
            if track.album.is_empty() {
                "YT-Reflect"
            } else {
                &track.album
            },
            128
        ),
    });
    if let Some(url) = &track.thumbnail_url
        && (url.starts_with("https://") || url.starts_with("http://"))
    {
        assets["large_image"] = json!(url);
    }
    activity["assets"] = assets;

    if !track.id.is_empty()
        && track.id.len() <= 24
        && track
            .id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        activity["buttons"] = json!([
            {
                "label": "Listen on YouTube Music",
                "url": format!("https://music.youtube.com/watch?v={}", track.id),
            }
        ]);
    }

    activity
}

fn run_worker(
    rx: Receiver<Command>,
    status: Arc<AtomicU8>,
    mut enabled: bool,
    client_id: Option<String>,
) {
    let mut conn: Option<IpcConn> = None;
    let mut latest: Option<DiscordPresenceTrack> = None;
    let mut dirty = true;
    let mut last_attempt = Instant::now() - Duration::from_secs(10);

    loop {
        let timeout = if enabled && conn.is_none() {
            Duration::from_secs(4)
        } else {
            Duration::from_secs(15)
        };

        match rx.recv_timeout(timeout) {
            Ok(Command::SetEnabled(next)) => {
                if enabled != next {
                    enabled = next;
                    if !enabled {
                        if let Some(c) = conn.take() {
                            c.close();
                        }
                        status.store(DiscordRpcStatus::Disabled as u8, Ordering::Release);
                    } else {
                        status.store(DiscordRpcStatus::Disconnected as u8, Ordering::Release);
                        dirty = true;
                        last_attempt = Instant::now() - Duration::from_secs(10);
                    }
                }
            }
            Ok(Command::Update(track)) => {
                latest = track;
                dirty = true;
            }
            Ok(Command::Shutdown) | Err(RecvTimeoutError::Disconnected) => {
                if let Some(c) = conn.take() {
                    c.close();
                }
                status.store(DiscordRpcStatus::Disabled as u8, Ordering::Release);
                break;
            }
            Err(RecvTimeoutError::Timeout) => {}
        }

        if !enabled {
            continue;
        }

        if conn.is_none() && last_attempt.elapsed() >= Duration::from_secs(4) {
            last_attempt = Instant::now();
            let id = client_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(DEFAULT_CLIENT_ID);
            if let Some(connected) = IpcConn::connect(id) {
                conn = Some(connected);
                status.store(DiscordRpcStatus::Connected as u8, Ordering::Release);
                dirty = true;
            } else {
                status.store(DiscordRpcStatus::Disconnected as u8, Ordering::Release);
            }
        }

        if dirty
            && let Some(active) = conn.as_mut()
        {
            if active.set_activity(latest.as_ref()).is_err() {
                conn = None;
                status.store(DiscordRpcStatus::Disconnected as u8, Ordering::Release);
            } else {
                dirty = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_listening_activity_payload() {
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
        let payload = build_activity_json(&track);
        assert_eq!(payload["type"], 2);
        assert_eq!(payload["details"], "Never Gonna Give You Up");
        assert!(payload["timestamps"]["start"].as_u64().is_some());
        assert!(payload["timestamps"]["end"].as_u64().is_some());
        assert_eq!(
            payload["buttons"][0]["url"],
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ"
        );
    }
}
