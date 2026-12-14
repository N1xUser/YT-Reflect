use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime};

const LOG_TAIL_BYTES: u64 = 24 * 1024;
const LOG_FRESHNESS_SECS: u64 = 15;

enum Command {
    SetEnabled(bool),
    Shutdown,
}

pub struct DiscordStreamWatcher {
    tx: Option<Sender<Command>>,
    worker: Option<JoinHandle<()>>,
    streaming: Arc<AtomicBool>,
}

impl DiscordStreamWatcher {
    pub fn spawn(enabled: bool, on_change: impl Fn(bool) + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel();
        let streaming = Arc::new(AtomicBool::new(false));
        let worker_streaming = Arc::clone(&streaming);
        let worker = thread::Builder::new()
            .name(String::from("yt-reflect-discord-stream"))
            .spawn(move || {
                let mut active_enabled = enabled;
                let mut last_state = false;
                loop {
                    let timeout = if active_enabled {
                        Duration::from_millis(1000)
                    } else {
                        Duration::from_secs(30)
                    };
                    match rx.recv_timeout(timeout) {
                        Ok(Command::SetEnabled(next)) => {
                            active_enabled = next;
                            if !active_enabled && last_state {
                                last_state = false;
                                worker_streaming.store(false, Ordering::Release);
                                on_change(false);
                            }
                        }
                        Ok(Command::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
                        Err(RecvTimeoutError::Timeout) => {}
                    }
                    if !active_enabled {
                        continue;
                    }
                    let detected = detect_discord_streaming();
                    if detected != last_state {
                        last_state = detected;
                        worker_streaming.store(detected, Ordering::Release);
                        on_change(detected);
                    }
                }
            })
            .ok();
        Self {
            tx: Some(tx),
            worker,
            streaming,
        }
    }

    pub fn set_enabled(&self, enabled: bool) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Command::SetEnabled(enabled));
        }
    }

    pub fn is_streaming(&self) -> bool {
        self.streaming.load(Ordering::Acquire)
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

impl Drop for DiscordStreamWatcher {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn detect_discord_streaming() -> bool {
    if detect_discord_webrtc_log_streaming() {
        return true;
    }
    detect_discord_stream_window()
}

fn discord_log_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    #[cfg(target_os = "windows")]
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let base = PathBuf::from(appdata);
        for channel in ["discord", "discordptb", "discordcanary"] {
            dirs.push(base.join(channel).join("logs"));
        }
    }
    #[cfg(target_os = "linux")]
    if let Some(home) = std::env::var_os("HOME") {
        let base = PathBuf::from(home).join(".config");
        for channel in ["discord", "discordptb", "discordcanary"] {
            dirs.push(base.join(channel).join("logs"));
        }
    }
    dirs
}

fn find_newest_webrtc_log(dirs: &[PathBuf]) -> Option<(PathBuf, SystemTime)> {
    let mut newest: Option<(PathBuf, SystemTime)> = None;
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if !name_str.starts_with("discord-webrtc_") {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.len() == 0 {
                continue;
            }
            let Ok(modified) = meta.modified() else {
                continue;
            };
            if newest.as_ref().is_none_or(|(_, prev)| modified > *prev) {
                newest = Some((entry.path(), modified));
            }
        }
    }
    newest
}

fn read_tail(path: &Path, max_bytes: u64) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let start = len.saturating_sub(max_bytes);
    if start > 0 {
        file.seek(SeekFrom::Start(start)).ok()?;
    }
    let mut buf = Vec::with_capacity((len - start) as usize);
    file.read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

fn detect_discord_webrtc_log_streaming() -> bool {
    let dirs = discord_log_dirs();
    let Some((path, modified)) = find_newest_webrtc_log(&dirs) else {
        return false;
    };
    let age = SystemTime::now()
        .duration_since(modified)
        .unwrap_or(Duration::from_secs(0));
    if age > Duration::from_secs(LOG_FRESHNESS_SECS) {
        return false;
    }
    let Some(tail) = read_tail(&path, LOG_TAIL_BYTES) else {
        return false;
    };
    parse_webrtc_stream_active(&tail)
}

fn parse_webrtc_stream_active(log_tail: &str) -> bool {
    let mut active = false;
    for line in log_tail.lines() {
        if is_webrtc_stream_stop_line(line) {
            active = false;
        } else if is_webrtc_stream_active_line(line) {
            active = true;
        }
    }
    active
}

fn is_webrtc_stream_active_line(line: &str) -> bool {
    line.contains("Loopback audio received frames:")
        || line.contains("Outbound screen share stats")
        || line.contains("[stream] Outbound audio stats")
        || line.contains("Audio stream: game,")
        || line.contains("Graphics capture display frame wanted")
        || line.contains("[RTCControlSocket(stream)]")
}

fn is_webrtc_stream_stop_line(line: &str) -> bool {
    line.contains("Application loopback capture stopped")
        || line.contains("CaptureBroker: destroying capture")
        || line.contains("Stopping graphics capture")
        || line.contains("stream)] Destroy RTCConnection")
}

#[cfg(target_os = "windows")]
fn detect_discord_stream_window() -> bool {
    use std::ffi::c_void;

    type Hwnd = *mut c_void;
    type Handle = *mut c_void;
    type Bool = i32;

    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumWindows(
            cb: unsafe extern "system" fn(Hwnd, isize) -> Bool,
            l_param: isize,
        ) -> Bool;
        fn IsWindowVisible(hwnd: Hwnd) -> Bool;
        fn GetWindowTextW(hwnd: Hwnd, buf: *mut u16, max_count: i32) -> i32;
        fn GetWindowThreadProcessId(hwnd: Hwnd, pid: *mut u32) -> u32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: Bool, pid: u32) -> Handle;
        fn QueryFullProcessImageNameW(
            process: Handle,
            flags: u32,
            name: *mut u16,
            size: *mut u32,
        ) -> Bool;
        fn CloseHandle(handle: Handle) -> Bool;
    }

    struct ScanState {
        found_stream: bool,
    }

    unsafe extern "system" fn enum_cb(hwnd: Hwnd, l_param: isize) -> Bool {
        let state = unsafe { &mut *(l_param as *mut ScanState) };
        if state.found_stream {
            return 0;
        }
        if unsafe { IsWindowVisible(hwnd) } == 0 {
            return 1;
        }
        let mut pid: u32 = 0;
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
        }
        if pid == 0 {
            return 1;
        }
        let proc = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if proc.is_null() {
            return 1;
        }
        let mut path_buf = [0u16; 512];
        let mut path_len = path_buf.len() as u32;
        let ok = unsafe {
            QueryFullProcessImageNameW(proc, 0, path_buf.as_mut_ptr(), &mut path_len)
        };
        unsafe {
            CloseHandle(proc);
        }
        if ok == 0 {
            return 1;
        }
        let exe_path =
            String::from_utf16_lossy(&path_buf[..path_len as usize]).to_ascii_lowercase();
        let is_discord = exe_path.ends_with("\\discord.exe")
            || exe_path.ends_with("\\discordptb.exe")
            || exe_path.ends_with("\\discordcanary.exe");
        if !is_discord {
            return 1;
        }

        let mut title_buf = [0u16; 256];
        let title_len =
            unsafe { GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32) };
        if title_len <= 0 {
            return 1;
        }
        let title =
            String::from_utf16_lossy(&title_buf[..title_len as usize]).to_ascii_lowercase();
        if is_discord_stream_window_title(&title) {
            state.found_stream = true;
            return 0;
        }
        1
    }

    let mut state = ScanState {
        found_stream: false,
    };
    unsafe {
        EnumWindows(enum_cb, (&mut state as *mut ScanState) as isize);
    }
    state.found_stream
}

#[cfg(not(target_os = "windows"))]
fn detect_discord_stream_window() -> bool {
    false
}

fn is_discord_stream_window_title(title_lower: &str) -> bool {
    title_lower.contains("discord - screen share")
        || title_lower.contains("screen share")
        || title_lower.contains("go live")
        || title_lower.contains("compartir pantalla")
        || title_lower.contains("transmision")
        || title_lower.contains("transmisión")
        || title_lower.contains("discord popout")
        || (title_lower.contains("discord") && title_lower.contains("stream"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_discord_stream_window_titles() {
        assert!(is_discord_stream_window_title("discord - screen share"));
        assert!(is_discord_stream_window_title("discord popout"));
        assert!(is_discord_stream_window_title("go live"));
        assert!(!is_discord_stream_window_title("#general - discord"));
    }

    #[test]
    fn detects_active_and_stopped_webrtc_streams() {
        let active_log = "\
[2026-12-13 22:37:23.311] [19416] (loopback_controller.cpp:562): Loopback audio received frames: 480\n\
[2026-12-13 22:37:24.830] [28540] (connection.cpp:1498): [stream] Outbound screen share stats for user: 123\n";
        assert!(parse_webrtc_stream_active(active_log));

        let stopped_log = "\
[2026-12-13 22:37:23.311] [19416] (loopback_controller.cpp:562): Loopback audio received frames: 480\n\
[2026-12-13 22:37:27.300] [10164] (loopback_controller.cpp:368): Application loopback capture stopped for pid 1\n\
[2026-12-13 22:37:27.806] [4904] JS console: [RTCConnection(1581496008192565278, stream)] Destroy RTCConnection\n";
        assert!(!parse_webrtc_stream_active(stopped_log));
    }
}
