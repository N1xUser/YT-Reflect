use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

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
                        Duration::from_millis(1500)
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

#[cfg(target_os = "windows")]
fn detect_discord_streaming() -> bool {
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
        let exe_path = String::from_utf16_lossy(&path_buf[..path_len as usize]).to_ascii_lowercase();
        let is_discord = exe_path.ends_with("\\discord.exe")
            || exe_path.ends_with("\\discordptb.exe")
            || exe_path.ends_with("\\discordcanary.exe");
        if !is_discord {
            return 1;
        }

        let mut title_buf = [0u16; 256];
        let title_len = unsafe {
            GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32)
        };
        if title_len <= 0 {
            return 1;
        }
        let title = String::from_utf16_lossy(&title_buf[..title_len as usize]).to_ascii_lowercase();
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
fn detect_discord_streaming() -> bool {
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
}
