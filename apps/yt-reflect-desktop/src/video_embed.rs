#[cfg(target_os = "windows")]
mod imp {
    use std::borrow::Cow;
    use std::cell::Cell;
    use std::rc::Rc;

    use yt_reflect_ui::Rect;
    use winit::window::Window;
    use wry::http::{Request, Response};
    use wry::{
        NewWindowResponse, Rect as WryRect, WebView, WebViewBuilder, WebViewBuilderExtWindows,
        dpi::{LogicalPosition, LogicalSize},
    };

    const PROTOCOL: &str = "yt-reflect-desktop";
    const PLAYER_ORIGIN: &str = "https://yt-reflect-desktop.localhost/";
    const DARK: (u8, u8, u8, u8) = (6, 8, 13, 255);

    pub struct VideoEmbed {
        webview: WebView,
        video_id: String,
        bounds: Rect,
        visible: bool,
        ready: Rc<Cell<bool>>,
        generation: Rc<Cell<u64>>,
    }

    fn player_page(request: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
        if request.uri().path() != "/" {
            return Response::builder()
                .status(404)
                .body(Cow::Borrowed(&[][..]))
                .expect("valid error response");
        }
        Response::builder()
            .header("Content-Type", "text/html; charset=utf-8")
            .header("Referrer-Policy", "strict-origin-when-cross-origin")
            .header("Cache-Control", "no-store")
            .body(Cow::Borrowed(
                include_bytes!("../assets/video.html").as_slice(),
            ))
            .expect("valid video response")
    }

    fn location_for(id: &str, start: u64, generation: u64) -> String {
        format!("{PLAYER_ORIGIN}?v={id}&t={start}&r={generation}")
    }

    fn web_bounds(rect: Rect) -> WryRect {
        WryRect {
            position: LogicalPosition::new(f64::from(rect.x), f64::from(rect.y)).into(),
            size: LogicalSize::new(f64::from(rect.w), f64::from(rect.h)).into(),
        }
    }

    fn valid_id(id: &str) -> bool {
        id.len() == 11
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    }

    impl VideoEmbed {
        pub fn sync(
            slot: &mut Option<Self>,
            window: &Window,
            video_id: &str,
            bounds: Option<Rect>,
            start_secs: u64,
            wake: impl Fn() + 'static,
        ) {
            let Some(rect) = bounds.filter(|rect| rect.w >= 200.0 && rect.h >= 200.0) else {
                if let Some(embed) = slot.as_mut() {
                    embed.show(false);
                }
                return;
            };
            if !valid_id(video_id) {
                *slot = None;
                return;
            }
            if let Some(embed) = slot.as_mut() {
                if embed.video_id != video_id {
                    embed.show(false);
                    embed.ready.set(false);
                    embed.video_id = video_id.to_owned();
                    let generation = embed.generation.get().wrapping_add(1);
                    embed.generation.set(generation);
                    let _ = embed
                        .webview
                        .load_url(&location_for(video_id, start_secs, generation));
                }
                if (embed.bounds.x - rect.x).abs() > 0.5
                    || (embed.bounds.y - rect.y).abs() > 0.5
                    || (embed.bounds.w - rect.w).abs() > 0.5
                    || (embed.bounds.h - rect.h).abs() > 0.5
                {
                    embed.bounds = rect;
                    let _ = embed.webview.set_bounds(web_bounds(rect));
                }
                embed.show(embed.ready.get());
                return;
            }

            let generation = Rc::new(Cell::new(1_u64));
            let ready = Rc::new(Cell::new(false));
            let requested_generation = Rc::clone(&generation);
            let document_ready = Rc::clone(&ready);
            let trace = std::env::var_os("YT_REFLECT_TRACE_VIDEO").is_some();
            if let Ok(webview) = WebViewBuilder::new()
                .with_https_scheme(true)
                .with_custom_protocol(PROTOCOL.into(), |_, request| player_page(request))
                .with_url(location_for(video_id, start_secs, 1))
                .with_navigation_handler(|url| url.starts_with(PLAYER_ORIGIN))
                .with_new_window_req_handler(|url, _| {
                    if let Some(id) = url.strip_prefix("https://www.youtube.com/watch?v=")
                        && valid_id(id)
                    {
                        let _ = open::that(url);
                    }
                    NewWindowResponse::Deny
                })
                .with_ipc_handler(move |request| {
                    if request.uri().host() != Some("yt-reflect-desktop.localhost") {
                        return;
                    }
                    let Some((epoch, signal)) = request.body().split_once(' ') else {
                        return;
                    };
                    if epoch.parse::<u64>().ok() != Some(requested_generation.get()) {
                        return;
                    }
                    if trace {
                        eprintln!("Video: {signal}");
                    }
                    if signal == "document-ready" {
                        document_ready.set(true);
                        wake();
                    }
                })
                .with_autoplay(true)
                .with_focused(false)
                .with_visible(false)
                .with_bounds(web_bounds(rect))
                .with_background_color(DARK)
                .build_as_child(window)
            {
                *slot = Some(Self {
                    webview,
                    video_id: video_id.to_owned(),
                    bounds: rect,
                    visible: false,
                    ready,
                    generation,
                });
            }
        }

        fn show(&mut self, visible: bool) {
            if self.visible != visible && self.webview.set_visible(visible).is_ok() {
                self.visible = visible;
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use yt_reflect_ui::Rect;
    use winit::window::Window;

    pub struct VideoEmbed;

    impl VideoEmbed {
        pub fn sync(
            _slot: &mut Option<Self>,
            _window: &Window,
            _video_id: &str,
            _bounds: Option<Rect>,
            _start_secs: u64,
            _wake: impl Fn() + 'static,
        ) {
        }
    }
}

pub use imp::VideoEmbed;
