use std::fmt;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use yt_reflect_audio::Snapshot;

static FILE: Mutex<Option<File>> = Mutex::new(None);

pub fn record(message: fmt::Arguments<'_>) {
    if let Ok(mut file) = FILE.lock()
        && let Some(file) = file.as_mut()
    {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        let _ = writeln!(
            file,
            "[{}.{:03}] {message}",
            timestamp.as_secs(),
            timestamp.subsec_millis()
        );
    }
}

pub struct Diagnostics {
    path: PathBuf,
    terminal: Option<Child>,
    sampled_at: Instant,
    frames: u32,
}

impl Diagnostics {
    pub fn new(enabled: bool) -> Self {
        let path = crate::prefs::location()
            .map(|location| location.with_file_name("debug.log"))
            .unwrap_or_else(|| std::env::temp_dir().join("yt-reflect-debug.log"));
        if enabled {
            if let Ok(file) = open_log(&path)
                && let Ok(mut output) = FILE.lock()
            {
                *output = Some(file);
            }
            record(format_args!("YT-Reflect session started"));
        }
        Self {
            path,
            terminal: None,
            sampled_at: Instant::now(),
            frames: 0,
        }
    }

    pub fn open(&mut self) -> io::Result<()> {
        if self.is_open() {
            return Ok(());
        }
        {
            let mut file = FILE
                .lock()
                .map_err(|_| io::Error::other("Diagnostics unavailable"))?;
            if file.is_none() {
                *file = Some(open_log(&self.path)?);
            }
        }
        self.terminal = Some(open_terminal(&self.path)?);
        record(format_args!("Debug terminal opened"));
        self.sampled_at = Instant::now();
        self.frames = 0;
        Ok(())
    }

    pub fn close(&mut self) {
        if let Some(mut terminal) = self.terminal.take() {
            let _ = terminal.kill();
            let _ = terminal.wait();
            record(format_args!("Debug terminal closed"));
        }
    }

    pub fn is_open(&self) -> bool {
        self.terminal.is_some()
    }

    pub fn frame(&mut self) {
        if self.is_open() {
            self.frames = self.frames.saturating_add(1);
        }
    }

    pub fn tick(&mut self, snapshot: Snapshot, hidden: bool) -> Option<Instant> {
        let terminal = self.terminal.as_mut()?;
        if !matches!(terminal.try_wait(), Ok(None)) {
            self.terminal = None;
            record(format_args!("Debug terminal closed"));
            return None;
        }
        let elapsed = self.sampled_at.elapsed();
        if elapsed >= Duration::from_secs(1) {
            let fps = f64::from(self.frames) / elapsed.as_secs_f64();
            record(format_args!(
                "FPS {fps:.1} | visible={} | audio request={} playing={} buffering={} position={:.2}s underruns={}",
                !hidden,
                snapshot.request,
                snapshot.playing,
                snapshot.buffering,
                snapshot.position_ns as f64 / 1e9,
                snapshot.underruns
            ));
            self.sampled_at = Instant::now();
            self.frames = 0;
        }
        Some(self.sampled_at + Duration::from_secs(1))
    }
}

impl Drop for Diagnostics {
    fn drop(&mut self) {
        self.close();
    }
}

fn open_log(path: &std::path::Path) -> io::Result<File> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    File::create(path)
}

#[cfg(windows)]
fn open_terminal(path: &std::path::Path) -> io::Result<Child> {
    use std::os::windows::process::CommandExt;
    Command::new("powershell.exe")
        .creation_flags(0x00000010)
        .env("YT_REFLECT_DEBUG_LOG", path)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-Command",
            "$Host.UI.RawUI.WindowTitle = 'YT-Reflect Debug'; Get-Content -LiteralPath $env:YT_REFLECT_DEBUG_LOG -Tail 100 -Wait",
        ])
        .spawn()
}

#[cfg(not(windows))]
fn open_terminal(path: &std::path::Path) -> io::Result<Child> {
    let args = ["-e", "tail", "-n", "100", "-f"];
    Command::new("x-terminal-emulator")
        .args(args)
        .arg(path)
        .spawn()
        .or_else(|_| Command::new("xterm").args(args).arg(path).spawn())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    #[ignore = "opens a separate Windows terminal"]
    fn terminal_receives_fps_samples() {
        let mut diagnostics = Diagnostics::new(false);
        diagnostics.path =
            std::env::temp_dir().join(format!("yt-reflect-debug-test-{}.log", std::process::id()));
        diagnostics.open().unwrap();
        diagnostics.sampled_at = Instant::now() - Duration::from_secs(1);
        diagnostics.frame();
        assert!(diagnostics.tick(Snapshot::default(), false).is_some());
        diagnostics.close();
        *FILE.lock().unwrap() = None;
        let log = fs::read_to_string(&diagnostics.path).unwrap();
        assert!(log.contains("FPS 1.0"));
        fs::remove_file(&diagnostics.path).unwrap();
    }
}
