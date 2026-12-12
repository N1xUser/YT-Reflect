use yt_reflect_domain::catalog::AuthSession;
use winit::event_loop::ActiveEventLoop;
use winit::window::WindowId;

#[cfg(target_os = "windows")]
mod imp {
    use std::sync::{Arc, Mutex};

    use yt_reflect_domain::catalog::AuthSession;
    use yt_reflect_domain::innertube::InnertubeClient;
    use winit::dpi::LogicalSize;
    use winit::event_loop::ActiveEventLoop;
    use winit::window::{Window, WindowId};
    use wry::{WebView, WebViewBuilder};

    const LOGIN_URL: &str = "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fmusic.youtube.com%2F";
    const YTM_URL: &str = "https://music.youtube.com/";
    const INIT_SCRIPT: &str = r#"
(function() {
  function report() {
    try {
      if (location.hostname === 'music.youtube.com' && window.ytcfg && typeof window.ytcfg.get === 'function') {
        var vd = window.ytcfg.get('VISITOR_DATA') || '';
        var ds = window.ytcfg.get('DATASYNC_ID') || '';
        var loggedIn = !!window.ytcfg.get('LOGGED_IN');
        if (window.ipc && typeof window.ipc.postMessage === 'function') {
          window.ipc.postMessage(JSON.stringify({ visitor_data: vd, data_sync_id: ds, logged_in: loggedIn }));
        }
      }
    } catch (_) {}
  }
  setInterval(report, 800);
  window.addEventListener('load', report);
})();
"#;

    #[derive(Default)]
    struct YtCfgState {
        visitor_data: Option<String>,
        data_sync_id: Option<String>,
        logged_in: bool,
    }

    pub struct GoogleLoginWindow {
        window: Arc<Window>,
        webview: WebView,
        ytcfg: Arc<Mutex<YtCfgState>>,
    }

    impl GoogleLoginWindow {
        pub fn open(event_loop: &ActiveEventLoop) -> Result<Self, String> {
            let attrs = Window::default_attributes()
                .with_title(format!("Sign in with Google - {}", yt_reflect_ui::APP_NAME))
                .with_inner_size(LogicalSize::new(520, 700))
                .with_min_inner_size(LogicalSize::new(420, 560));
            let window = Arc::new(event_loop.create_window(attrs).map_err(|e| e.to_string())?);
            let ytcfg = Arc::new(Mutex::new(YtCfgState::default()));
            let ytcfg_ipc = Arc::clone(&ytcfg);
            let webview = WebViewBuilder::new()
                .with_url(LOGIN_URL)
                .with_initialization_script(INIT_SCRIPT)
                .with_ipc_handler(move |msg| {
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(msg.body())
                        && let Ok(mut guard) = ytcfg_ipc.lock()
                    {
                        if let Some(vd) = val.get("visitor_data").and_then(|v| v.as_str())
                            && !vd.is_empty()
                        {
                            guard.visitor_data = Some(vd.to_owned());
                        }
                        if let Some(ds) = val.get("data_sync_id").and_then(|v| v.as_str())
                            && !ds.is_empty()
                        {
                            guard.data_sync_id = Some(ds.to_owned());
                        }
                        if let Some(li) = val.get("logged_in").and_then(|v| v.as_bool()) {
                            guard.logged_in = li;
                        }
                    }
                })
                .build(window.as_ref())
                .map_err(|e| e.to_string())?;
            Ok(Self {
                window,
                webview,
                ytcfg,
            })
        }

        pub fn window_id(&self) -> WindowId {
            self.window.id()
        }

        pub fn poll_session(&self) -> Option<AuthSession> {
            let url = self.webview.url().ok()?;
            if !url.contains("music.youtube.com") {
                return None;
            }
            let cookies = self.webview.cookies_for_url(YTM_URL).ok()?;
            if cookies.is_empty() {
                return None;
            }
            let mut pairs = Vec::with_capacity(cookies.len());
            let mut visitor_cookie = None;
            for c in &cookies {
                if c.name() == "VISITOR_INFO1_LIVE" {
                    visitor_cookie = Some(c.value().to_owned());
                }
                pairs.push(format!("{}={}", c.name(), c.value()));
            }
            let cookie_str = pairs.join("; ");
            InnertubeClient::sapisidhash_from_cookie(&cookie_str, 1)?;
            let (visitor_data, data_sync_id) = if let Ok(guard) = self.ytcfg.lock() {
                (
                    guard.visitor_data.clone().or(visitor_cookie),
                    guard.data_sync_id.clone(),
                )
            } else {
                (visitor_cookie, None)
            };
            Some(AuthSession {
                cookie: cookie_str,
                visitor_data,
                data_sync_id,
                account_name: None,
                account_email: None,
                account_handle: None,
                account_avatar_url: None,
            })
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use yt_reflect_domain::catalog::AuthSession;
    use winit::event_loop::ActiveEventLoop;
    use winit::window::WindowId;

    pub struct GoogleLoginWindow;

    impl GoogleLoginWindow {
        pub fn open(_event_loop: &ActiveEventLoop) -> Result<Self, String> {
            let _ = open::that("https://music.youtube.com/");
            Err(String::from(
                "Opened YouTube Music in your browser. Copy cookies and click Paste Cookies from Clipboard.",
            ))
        }

        pub fn window_id(&self) -> WindowId {
            unreachable!()
        }

        pub fn poll_session(&self) -> Option<AuthSession> {
            None
        }
    }
}

pub use imp::GoogleLoginWindow;

pub fn open_login_window(event_loop: &ActiveEventLoop) -> Result<GoogleLoginWindow, String> {
    GoogleLoginWindow::open(event_loop)
}

pub fn matches_window(login: &Option<GoogleLoginWindow>, id: WindowId) -> bool {
    login.as_ref().is_some_and(|w| w.window_id() == id)
}

pub fn poll_login(login: &Option<GoogleLoginWindow>) -> Option<AuthSession> {
    login.as_ref().and_then(GoogleLoginWindow::poll_session)
}
