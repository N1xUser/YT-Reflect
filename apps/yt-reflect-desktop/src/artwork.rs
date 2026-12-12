use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use yt_reflect_domain::innertube::InnertubeClient;
use yt_reflect_ui::{ArtworkPixels, Renderer, TextureId};

const MAX_CACHE_ENTRIES: usize = 256;
const MAX_THUMB_CACHE_BYTES: usize = 16 * 1024 * 1024;
const MAX_PENDING_UPLOADS: usize = 64;
const MAX_IMG_BYTES: u64 = 8 * 1024 * 1024;

fn thumb_cache_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let root = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(target_os = "windows"))]
    let root = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")));
    let dir = root?.join("YT-Reflect").join("thumbs");
    let _ = fs::create_dir_all(&dir);
    Some(dir)
}

fn fetch_fast(http: &reqwest::blocking::Client, url: &str) -> Option<Vec<u8>> {
    let normalized = if let Some(rest) = url.strip_prefix("//") {
        format!("https://{rest}")
    } else {
        url.to_owned()
    };
    if !normalized.starts_with("https://") && !normalized.starts_with("http://") {
        return None;
    }
    let resp = http.get(&normalized).send().ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let mut bytes = Vec::with_capacity(32 * 1024);
    resp.take(MAX_IMG_BYTES + 1).read_to_end(&mut bytes).ok()?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_IMG_BYTES {
        return None;
    }
    Some(bytes)
}

pub struct ArtworkLoaded {
    pub id: TextureId,
    pub high_res: bool,
    pub pixels: Option<ArtworkPixels>,
    encoded: Option<Arc<[u8]>>,
}

struct ArtworkJob {
    id: TextureId,
    url: String,
    high_res: bool,
    encoded: Option<Arc<[u8]>>,
}

struct JobQueue {
    high: VecDeque<ArtworkJob>,
    low: VecDeque<ArtworkJob>,
    closed: bool,
}

impl JobQueue {
    fn new() -> Self {
        Self {
            high: VecDeque::new(),
            low: VecDeque::new(),
            closed: false,
        }
    }

    fn pop(&mut self) -> Option<ArtworkJob> {
        self.high.pop_front().or_else(|| self.low.pop_front())
    }
}

pub struct ArtworkCache {
    queue: Arc<(Mutex<JobQueue>, Condvar)>,
    in_flight: HashSet<(TextureId, bool)>,
    failed_at: HashMap<(TextureId, bool), Instant>,
    urls: HashMap<TextureId, String>,
    thumbs: HashMap<TextureId, Arc<[u8]>>,
    thumb_bytes: usize,
    order: VecDeque<TextureId>,
    pending_uploads: VecDeque<(TextureId, ArtworkPixels)>,
    pending_upload_ids: HashSet<TextureId>,
    hero: Option<(TextureId, ArtworkPixels)>,
    wanted_hero: Option<TextureId>,
}

impl Drop for ArtworkCache {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.queue;
        if let Ok(mut guard) = lock.lock() {
            guard.closed = true;
            cvar.notify_all();
        }
    }
}

fn ytimg_hq_fallback(url: &str) -> Option<String> {
    let idx = url.find("i.ytimg.com/vi/")?;
    let rest = &url[idx + "i.ytimg.com/vi/".len()..];
    let vid = rest.split('/').next()?;
    if vid.len() >= 8 {
        Some(format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg"))
    } else {
        None
    }
}

impl ArtworkCache {
    #[cfg(feature = "memory-profile")]
    pub fn profile_bytes(&self) -> (usize, usize) {
        let hero = self
            .hero
            .as_ref()
            .map_or(0, |(_, pixels)| pixels.rgba.as_raw().capacity());
        let pending: usize = self
            .pending_uploads
            .iter()
            .map(|(_, pixels)| pixels.rgba.as_raw().capacity())
            .sum();
        (self.thumb_bytes + hero + pending, self.thumbs.len())
    }

    pub fn new(
        _client: InnertubeClient,
        emit: impl Fn(ArtworkLoaded) + Send + Sync + 'static,
    ) -> Result<Self, String> {
        let queue = Arc::new((Mutex::new(JobQueue::new()), Condvar::new()));
        let emit = Arc::new(emit);
        let cache_dir = Arc::new(thumb_cache_dir());
        let http = reqwest::blocking::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(10))
            .pool_max_idle_per_host(16)
            .build()
            .map_err(|e| e.to_string())?;

        for idx in 0..8 {
            let queue = Arc::clone(&queue);
            let http = http.clone();
            let emit = Arc::clone(&emit);
            let cache_dir = Arc::clone(&cache_dir);
            thread::Builder::new()
                .name(format!("yt-reflect-art-{idx}"))
                .spawn(move || {
                    let (lock, cvar) = &*queue;
                    loop {
                        let job = {
                            let Ok(mut guard) = lock.lock() else {
                                break;
                            };
                            loop {
                                if let Some(job) = guard.pop() {
                                    break Some(job);
                                }
                                if guard.closed {
                                    break None;
                                }
                                guard = match cvar.wait(guard) {
                                    Ok(g) => g,
                                    Err(_) => break None,
                                };
                            }
                        };
                        let Some(job) = job else {
                            break;
                        };
                        let target_px = if job.high_res { 1024 } else { 300 };
                        let max_dim = if job.high_res { 1024 } else { 256 };
                        if let Some(encoded) = job.encoded
                            && let Some(pixels) = ArtworkPixels::decode_with_max(&encoded, max_dim)
                        {
                            emit(ArtworkLoaded {
                                id: job.id,
                                high_res: job.high_res,
                                pixels: Some(pixels),
                                encoded: Some(encoded),
                            });
                            continue;
                        }
                        let cache_path = cache_dir.as_ref().as_ref().map(|dir| {
                            let suffix = if job.high_res { "hi" } else { "sm" };
                            dir.join(format!("{:016x}_{suffix}.img", job.id.0))
                        });
                        if let Some(path) = &cache_path
                            && let Ok(cached) = fs::read(path)
                            && let Some(pixels) = ArtworkPixels::decode_with_max(&cached, max_dim)
                        {
                            emit(ArtworkLoaded {
                                id: job.id,
                                high_res: job.high_res,
                                pixels: Some(pixels),
                                encoded: (!job.high_res).then(|| Arc::from(cached)),
                            });
                            continue;
                        }
                        let primary_url = if job.high_res {
                            InnertubeClient::upscale_thumbnail_url(&job.url, target_px)
                        } else {
                            job.url.clone()
                        };
                        let mut raw_bytes = fetch_fast(&http, &primary_url);
                        let mut pixels = raw_bytes
                            .as_deref()
                            .and_then(|b| ArtworkPixels::decode_with_max(b, max_dim));
                        if pixels.is_none() && primary_url != job.url {
                            raw_bytes = fetch_fast(&http, &job.url);
                            pixels = raw_bytes
                                .as_deref()
                                .and_then(|b| ArtworkPixels::decode_with_max(b, max_dim));
                        }
                        if pixels.is_none()
                            && let Some(hq_url) = ytimg_hq_fallback(&job.url)
                            && hq_url != job.url
                        {
                            raw_bytes = fetch_fast(&http, &hq_url);
                            pixels = raw_bytes
                                .as_deref()
                                .and_then(|b| ArtworkPixels::decode_with_max(b, max_dim));
                        }
                        if pixels.is_some()
                            && let (Some(path), Some(bytes)) = (&cache_path, &raw_bytes)
                        {
                            let _ = fs::write(path, bytes);
                        }
                        emit(ArtworkLoaded {
                            id: job.id,
                            high_res: job.high_res,
                            pixels,
                            encoded: if job.high_res {
                                None
                            } else {
                                raw_bytes.map(Arc::from)
                            },
                        });
                    }
                })
                .map_err(|e| e.to_string())?;
        }

        Ok(Self {
            queue,
            in_flight: HashSet::new(),
            failed_at: HashMap::new(),
            urls: HashMap::new(),
            thumbs: HashMap::new(),
            thumb_bytes: 0,
            order: VecDeque::new(),
            pending_uploads: VecDeque::new(),
            pending_upload_ids: HashSet::new(),
            hero: None,
            wanted_hero: None,
        })
    }

    fn enqueue(&self, job: ArtworkJob, high_priority: bool) {
        let (lock, cvar) = &*self.queue;
        if let Ok(mut guard) = lock.lock() {
            if high_priority {
                guard.high.push_back(job);
            } else {
                guard.low.push_back(job);
            }
            cvar.notify_one();
        }
    }

    pub fn register_thumb(&mut self, url: Option<&str>) -> Option<TextureId> {
        let raw = url?.trim();
        if raw.is_empty() {
            return None;
        }
        let id = Self::id_for_url(raw);
        self.urls.entry(id).or_insert_with(|| raw.to_owned());
        Some(id)
    }

    pub fn id_for_url(url: &str) -> TextureId {
        let mut hash: u64 = 0xcbf29ce484222325;
        for byte in url.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
        TextureId(hash.max(1))
    }

    pub fn request_thumb(&mut self, url: Option<&str>) -> Option<TextureId> {
        let raw = url?.trim();
        if raw.is_empty() {
            return None;
        }
        let id = Self::id_for_url(raw);
        let registered = self.urls.contains_key(&id);
        self.urls.entry(id).or_insert_with(|| raw.to_owned());
        if self.thumbs.contains_key(&id) {
            return Some(id);
        }
        let retry = self.failed_at.get(&(id, false)).map(Instant::elapsed);
        if registered && retry.is_none_or(|elapsed| elapsed < Duration::from_secs(30)) {
            return Some(id);
        }
        if self.in_flight.insert((id, false)) {
            self.enqueue(
                ArtworkJob {
                    id,
                    url: raw.to_owned(),
                    high_res: false,
                    encoded: None,
                },
                false,
            );
        }
        Some(id)
    }

    pub fn ensure_visible(&mut self, missing: &[TextureId]) {
        if missing.is_empty() {
            return;
        }
        let visible_set: HashSet<TextureId> = missing.iter().copied().collect();
        if !self.pending_uploads.is_empty() {
            let mut front = VecDeque::new();
            let mut back = VecDeque::new();
            while let Some(entry) = self.pending_uploads.pop_front() {
                if visible_set.contains(&entry.0) {
                    front.push_back(entry);
                } else {
                    back.push_back(entry);
                }
            }
            front.append(&mut back);
            self.pending_uploads = front;
        }
        for &id in missing {
            if self.pending_upload_ids.contains(&id) {
                continue;
            }
            if let Some(url) = self.urls.get(&id) {
                if self
                    .failed_at
                    .get(&(id, false))
                    .is_some_and(|t| t.elapsed() < Duration::from_secs(30))
                {
                    continue;
                }
                if self.in_flight.insert((id, false)) {
                    self.enqueue(
                        ArtworkJob {
                            id,
                            url: url.clone(),
                            high_res: false,
                            encoded: self.thumbs.get(&id).cloned(),
                        },
                        true,
                    );
                }
            }
        }
    }

    pub fn has_pending_uploads(&self) -> bool {
        !self.pending_uploads.is_empty()
    }

    pub fn flush_uploads(
        &mut self,
        renderer: &mut Renderer,
        max_uploads: usize,
        budget: Duration,
    ) -> u32 {
        let start = Instant::now();
        let mut uploaded = 0u32;
        while (uploaded as usize) < max_uploads {
            let Some((id, pixels)) = self.pending_uploads.pop_front() else {
                break;
            };
            self.pending_upload_ids.remove(&id);
            renderer.upload_image(id, &pixels);
            uploaded += 1;
            if start.elapsed() >= budget {
                break;
            }
        }
        uploaded
    }

    pub fn clear_hero(&mut self, renderer: Option<&mut Renderer>) {
        self.wanted_hero = None;
        self.hero = None;
        if let Some(renderer) = renderer {
            renderer.artwork(None);
        }
    }

    pub fn request_hero(&mut self, url: Option<&str>) -> Option<TextureId> {
        let raw = url?.trim();
        if raw.is_empty() {
            return None;
        }
        let id = Self::id_for_url(raw);
        self.wanted_hero = Some(id);
        if self.hero.as_ref().is_some_and(|(cur, _)| *cur == id) {
            return Some(id);
        }
        if self
            .failed_at
            .get(&(id, true))
            .is_some_and(|t| t.elapsed() < Duration::from_secs(10))
        {
            return Some(id);
        }
        if self.in_flight.insert((id, true)) {
            self.enqueue(
                ArtworkJob {
                    id,
                    url: raw.to_owned(),
                    high_res: true,
                    encoded: None,
                },
                true,
            );
        }
        Some(id)
    }

    pub fn insert(&mut self, loaded: ArtworkLoaded, renderer: Option<&mut Renderer>) -> bool {
        self.in_flight.remove(&(loaded.id, loaded.high_res));
        let Some(pixels) = loaded.pixels else {
            self.failed_at
                .insert((loaded.id, loaded.high_res), Instant::now());
            return false;
        };
        self.failed_at.remove(&(loaded.id, loaded.high_res));
        if loaded.high_res {
            if self.wanted_hero != Some(loaded.id) {
                return false;
            }
            if let Some(renderer) = renderer {
                renderer.artwork(Some(&pixels));
            }
            self.hero = Some((loaded.id, pixels));
        } else {
            if self.pending_upload_ids.insert(loaded.id) {
                self.pending_uploads.push_back((loaded.id, pixels));
                while self.pending_uploads.len() > MAX_PENDING_UPLOADS {
                    if let Some((evicted, _)) = self.pending_uploads.pop_back() {
                        self.pending_upload_ids.remove(&evicted);
                    }
                }
            }
            if let Some(encoded) = loaded.encoded
                && encoded.len() <= MAX_THUMB_CACHE_BYTES
                && !self.thumbs.contains_key(&loaded.id)
            {
                self.thumb_bytes += encoded.len();
                self.order.push_back(loaded.id);
                self.thumbs.insert(loaded.id, encoded);
                while self.order.len() > MAX_CACHE_ENTRIES
                    || self.thumb_bytes > MAX_THUMB_CACHE_BYTES
                {
                    if let Some(pixels) = self
                        .order
                        .pop_front()
                        .and_then(|oldest| self.thumbs.remove(&oldest))
                    {
                        self.thumb_bytes -= pixels.len();
                    }
                }
            }
        }
        true
    }

    pub fn set_local_hero(
        &mut self,
        pixels: Option<ArtworkPixels>,
        renderer: Option<&mut Renderer>,
    ) {
        match pixels {
            Some(art) => {
                if let Some(renderer) = renderer {
                    renderer.artwork(Some(&art));
                }
                self.hero = Some((TextureId(0), art));
            }
            None => {
                if let Some(renderer) = renderer {
                    renderer.artwork(None);
                }
                self.hero = None;
            }
        }
    }

    pub fn sync_renderer(&self, renderer: &mut Renderer, scene: &yt_reflect_ui::Scene) {
        if let Some((_, hero)) = &self.hero {
            renderer.artwork(Some(hero));
        }
        for id in scene.image_ids() {
            if !renderer.has_image(id)
                && let Some(encoded) = self.thumbs.get(&id)
                && let Some(pixels) = ArtworkPixels::decode_with_max(encoded, 256)
            {
                renderer.upload_image(id, &pixels);
            }
        }
    }
}
