use crate::StreamSource;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::time::{Duration, Instant};

pub const RATE: u32 = 48_000;
const BLOCK: usize = 3840;

pub fn ffmpeg() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        let local = exe.with_file_name("ffmpeg.exe");
        if local.is_file() {
            return local;
        }
    }
    if let Some(root) = std::env::var_os("LOCALAPPDATA") {
        let dir = PathBuf::from(root).join("YT-Reflect/tools/imageio_ffmpeg/binaries");
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if name.starts_with("ffmpeg-") && name.ends_with(".exe") {
                    return entry.path();
                }
            }
        }
    }
    "ffmpeg".into()
}

pub struct LiveAudio {
    child: Child,
    rx: mpsc::Receiver<Box<[u8; BLOCK]>>,
    cancel: Arc<AtomicBool>,
    bytes: Box<[u8; BLOCK]>,
    offset: usize,
}

impl LiveAudio {
    pub fn open(source: &StreamSource, cancel: Arc<AtomicBool>) -> Result<Self, String> {
        if !source.url.starts_with("https://") {
            return Err("Invalid live stream URL".into());
        }
        let mut cmd = Command::new(ffmpeg());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        cmd.args([
            "-nostdin",
            "-loglevel",
            "error",
            "-protocol_whitelist",
            "https,tls,tcp,crypto",
            "-rw_timeout",
            "8000000",
            "-live_start_index",
            "-2",
            "-analyzeduration",
            "500000",
            "-probesize",
            "65536",
        ]);
        if let Some(ua) = &source.user_agent {
            cmd.args(["-user_agent", ua]);
        }
        let mut child = cmd
            .args([
                "-i",
                &source.url,
                "-map",
                "0:a:0",
                "-vn",
                "-ac",
                "2",
                "-ar",
                "48000",
                "-f",
                "f32le",
                "pipe:1",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Cannot start FFmpeg for live audio ({e})"))?;
        let mut out = child.stdout.take().unwrap();
        let (tx, rx) = mpsc::sync_channel(600);
        let live = Self {
            child,
            rx,
            cancel,
            bytes: Box::new([0; BLOCK]),
            offset: BLOCK,
        };
        std::thread::Builder::new()
            .name("live-audio".into())
            .spawn(move || {
                loop {
                    let mut block = Box::new([0; BLOCK]);
                    if out.read_exact(block.as_mut()).is_err() || tx.send(block).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(live)
    }

    pub fn next_frame(&mut self) -> Result<[f32; 2], String> {
        if self.offset == BLOCK {
            let start = Instant::now();
            loop {
                if self.cancel.load(Ordering::Acquire) {
                    return Err("Stream cancelled".into());
                }
                match self.rx.recv_timeout(Duration::from_millis(25)) {
                    Ok(block) => {
                        self.bytes = block;
                        self.offset = 0;
                        break;
                    }
                    Err(mpsc::RecvTimeoutError::Timeout)
                        if start.elapsed() < Duration::from_secs(15) =>
                    {
                        continue;
                    }
                    _ => {
                        let _ = self.child.kill();
                        return Err("Live audio interrupted".into());
                    }
                }
            }
        }
        let sample = &self.bytes[self.offset..self.offset + 8];
        self.offset += 8;
        Ok([
            f32::from_le_bytes(sample[..4].try_into().unwrap()),
            f32::from_le_bytes(sample[4..].try_into().unwrap()),
        ])
    }
}

impl Drop for LiveAudio {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
