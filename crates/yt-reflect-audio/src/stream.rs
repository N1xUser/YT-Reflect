use std::collections::{HashMap, HashSet};
use std::fmt;
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use reqwest::StatusCode;
use reqwest::blocking::Client;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, RANGE, USER_AGENT};
use symphonia::core::io::MediaSource;

use yt_reflect_domain::catalog::STREAM_PREFIX_BYTES;

const CHUNK_SIZE: u64 = 128 * 1024;

fn chunk_start(index: u64) -> u64 {
    if index == 0 {
        0
    } else {
        STREAM_PREFIX_BYTES.saturating_add((index - 1).saturating_mul(CHUNK_SIZE))
    }
}

fn chunk_index(position: u64) -> u64 {
    if position < STREAM_PREFIX_BYTES {
        0
    } else {
        1 + (position - STREAM_PREFIX_BYTES) / CHUNK_SIZE
    }
}

/// Read-ahead covers a whole song; long mixes keep a sliding window of about 24 MiB.
const MAX_AHEAD_CHUNKS: u64 = 192;
const MAX_CACHED_CHUNKS: usize = 256;
const DOWNLOAD_WORKERS: usize = 2;
const MAX_FULL_BODY_BYTES: u64 = 16 * 1024 * 1024;
const REQUEST_ATTEMPTS: u32 = 3;
/// How long one chunk may keep failing before playback is told about it.
const GIVE_UP_AFTER: Duration = Duration::from_secs(40);
const RETRY_PAUSE: Duration = Duration::from_secs(5);
const DEFAULT_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

fn is_googlevideo_playback(url: &str) -> bool {
    url.contains("googlevideo.com/videoplayback")
        && !url.contains("&range=")
        && !url.contains("?range=")
}

fn parse_url_clen(url: &str) -> Option<u64> {
    let query = url.split_once('?')?.1;
    for pair in query.split('&') {
        if let Some(val) = pair.strip_prefix("clen=")
            && let Ok(n) = val.parse::<u64>()
            && n > 0
        {
            return Some(n);
        }
    }
    None
}

/// Asks for a new URL of the same media file; the argument counts consecutive attempts.
#[derive(Clone)]
pub struct StreamRefresh(Arc<dyn Fn(usize) -> Option<StreamSource> + Send + Sync>);

impl StreamRefresh {
    pub fn new(refresh: impl Fn(usize) -> Option<StreamSource> + Send + Sync + 'static) -> Self {
        Self(Arc::new(refresh))
    }
}

impl fmt::Debug for StreamRefresh {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("StreamRefresh")
    }
}

impl PartialEq for StreamRefresh {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for StreamRefresh {}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StreamSource {
    pub refresh: Option<StreamRefresh>,
    pub initial_bytes: Vec<u8>,
    pub url: String,
    pub user_agent: Option<String>,
    pub headers: Vec<(String, String)>,
    pub mime_type: Option<String>,
    pub codec_hint: Option<String>,
    pub bitrate_kbps_hint: Option<u32>,
    pub sample_rate_hz_hint: Option<u32>,
    pub duration_ms_hint: Option<u64>,
    pub content_length_hint: Option<u64>,
    pub loudness_db_x100: Option<i32>,
}

impl StreamSource {
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            ..Default::default()
        }
    }

    pub fn with_user_agent(mut self, user_agent: impl Into<String>) -> Self {
        self.user_agent = Some(user_agent.into());
        self
    }

    pub fn with_headers(mut self, headers: Vec<(String, String)>) -> Self {
        self.headers = headers;
        self
    }

    pub fn with_header(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((key.into(), value.into()));
        self
    }

    pub fn with_refresh(mut self, refresh: StreamRefresh) -> Self {
        self.refresh = Some(refresh);
        self
    }

    pub fn with_mime_type(mut self, mime_type: impl Into<String>) -> Self {
        self.mime_type = Some(mime_type.into());
        self
    }

    pub fn with_codec_hint(mut self, codec: impl Into<String>) -> Self {
        self.codec_hint = Some(codec.into());
        self
    }

    pub fn with_bitrate_kbps(mut self, kbps: u32) -> Self {
        self.bitrate_kbps_hint = Some(kbps);
        self
    }

    pub fn with_sample_rate_hz(mut self, hz: u32) -> Self {
        self.sample_rate_hz_hint = Some(hz);
        self
    }

    pub fn with_duration_ms(mut self, ms: u64) -> Self {
        self.duration_ms_hint = Some(ms);
        self
    }

    pub fn with_content_length(mut self, len: u64) -> Self {
        self.content_length_hint = Some(len);
        self
    }

    pub fn guessed_extension(&self) -> Option<&'static str> {
        if let Some(mime) = self.mime_type.as_deref() {
            let lower = mime.to_ascii_lowercase();
            if lower.contains("webm") {
                return Some("webm");
            }
            if lower.contains("mp4") || lower.contains("m4a") || lower.contains("aac") {
                return Some("m4a");
            }
            if lower.contains("ogg") || lower.contains("opus") {
                return Some("ogg");
            }
            if lower.contains("mpeg") || lower.contains("mp3") {
                return Some("mp3");
            }
            if lower.contains("flac") {
                return Some("flac");
            }
            if lower.contains("wav") {
                return Some("wav");
            }
            if lower.contains("matroska") || lower.contains("mka") {
                return Some("mka");
            }
        }
        let clean = self.url.split('?').next().unwrap_or(&self.url);
        let lower = clean.to_ascii_lowercase();
        for ext in [
            "webm", "m4a", "mp4", "ogg", "opus", "mp3", "flac", "wav", "mka", "aac",
        ] {
            if lower.ends_with(&format!(".{ext}")) {
                return Some(ext);
            }
        }
        None
    }
}

impl From<&yt_reflect_domain::catalog::ResolvedAudioStream> for StreamSource {
    fn from(stream: &yt_reflect_domain::catalog::ResolvedAudioStream) -> Self {
        let mut source = Self::new(stream.url.clone())
            .with_user_agent(stream.user_agent.clone())
            .with_headers(stream.request_headers.clone())
            .with_mime_type(stream.mime_type.clone())
            .with_codec_hint(stream.codec.label());
        source.initial_bytes.clone_from(&stream.initial_bytes);
        if stream.bitrate_kbps > 0 {
            source = source.with_bitrate_kbps(stream.bitrate_kbps);
        }
        if stream.sample_rate_hz > 0 {
            source = source.with_sample_rate_hz(stream.sample_rate_hz);
        }
        if let Some(duration_ms) = stream.duration_ms {
            source = source.with_duration_ms(duration_ms);
        }
        if let Some(content_length) = stream.content_length {
            source = source.with_content_length(content_length);
        }
        source.loudness_db_x100 = stream.loudness_db_x100;
        source
    }
}

struct RangeResponse {
    status: StatusCode,
    total: Option<u64>,
    content_type: Option<String>,
    bytes: Vec<u8>,
}

enum FetchError {
    /// The URL itself no longer works: expired, or refused by the server.
    Refused(String),
    Network(String),
}

impl FetchError {
    fn message(self) -> String {
        match self {
            Self::Refused(message) | Self::Network(message) => message,
        }
    }
}

#[derive(Clone)]
struct Remote {
    version: usize,
    url: String,
    headers: HeaderMap,
}

impl Remote {
    fn new(source: &StreamSource, version: usize) -> Self {
        let mut headers = HeaderMap::new();
        let ua = source
            .user_agent
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(DEFAULT_USER_AGENT);
        if let Ok(value) = HeaderValue::from_str(ua) {
            headers.insert(USER_AGENT, value);
        }
        for (key, value) in &source.headers {
            if key.eq_ignore_ascii_case("range") {
                continue;
            }
            if let (Ok(name), Ok(val)) = (
                HeaderName::from_bytes(key.as_bytes()),
                HeaderValue::from_str(value),
            ) {
                headers.insert(name, val);
            }
        }
        Self {
            version,
            url: source.url.clone(),
            headers,
        }
    }
}

struct Failure {
    chunk: u64,
    message: String,
    at: Instant,
}

#[derive(Default)]
struct Buffer {
    chunks: HashMap<u64, Arc<Vec<u8>>>,
    in_flight: HashSet<u64>,
    reading: u64,
    total_len: Option<u64>,
    full_body: Option<Arc<Vec<u8>>>,
    content_type: Option<String>,
    failure: Option<Failure>,
    closed: bool,
}

impl Buffer {
    fn next_missing(&self) -> Option<u64> {
        if self.full_body.is_some() {
            return None;
        }
        (self.reading..self.reading.saturating_add(MAX_AHEAD_CHUNKS))
            .take_while(|&index| {
                self.total_len
                    .is_none_or(|total| chunk_start(index) < total)
            })
            .find(|index| !self.chunks.contains_key(index) && !self.in_flight.contains(index))
            // Until the length is known, only the chunk being read is certain to exist.
            .filter(|&index| self.total_len.is_some() || index == self.reading)
    }

    fn evict(&mut self) {
        while self.chunks.len() > MAX_CACHED_CHUNKS {
            let reading = self.reading;
            let Some(oldest) = self
                .chunks
                .keys()
                .copied()
                .max_by_key(|&index| (index < reading, index.abs_diff(reading)))
            else {
                break;
            };
            self.chunks.remove(&oldest);
        }
    }

    fn buffered_permille(&self) -> u32 {
        let Some(total) = self.total_len.filter(|&total| total > 0) else {
            return 0;
        };
        if self.full_body.is_some() {
            return 1000;
        }
        let mut index = self.reading;
        while self.chunks.contains_key(&index) {
            index += 1;
        }
        (chunk_start(index).min(total).saturating_mul(1000) / total) as u32
    }
}

struct Shared {
    client: Client,
    buffer: Mutex<Buffer>,
    changed: Condvar,
    remote: Mutex<Remote>,
    refresh: Option<StreamRefresh>,
    refreshes: Mutex<usize>,
    cancelled: Arc<AtomicBool>,
    buffered: Arc<AtomicU32>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    fn stopped(&self) -> bool {
        self.cancelled.load(Ordering::Acquire) || lock(&self.buffer).closed
    }

    fn download(&self) {
        while !self.cancelled.load(Ordering::Acquire) {
            let (index, total) = {
                let mut buffer = lock(&self.buffer);
                if buffer.closed {
                    return;
                }
                if buffer
                    .failure
                    .as_ref()
                    .is_some_and(|failure| failure.at.elapsed() >= RETRY_PAUSE)
                {
                    buffer.failure = None;
                }
                let next = buffer
                    .failure
                    .is_none()
                    .then(|| buffer.next_missing())
                    .flatten();
                let Some(index) = next else {
                    drop(
                        self.changed
                            .wait_timeout(buffer, Duration::from_millis(250))
                            .unwrap_or_else(PoisonError::into_inner),
                    );
                    continue;
                };
                buffer.in_flight.insert(index);
                (index, buffer.total_len)
            };
            let result = self.fetch_chunk(index, total);
            let mut buffer = lock(&self.buffer);
            buffer.in_flight.remove(&index);
            match result {
                Ok(response) => buffer_response(&mut buffer, index, response),
                Err(message) => {
                    buffer.failure = Some(Failure {
                        chunk: index,
                        message,
                        at: Instant::now(),
                    });
                }
            }
            self.buffered
                .store(buffer.buffered_permille(), Ordering::Relaxed);
            drop(buffer);
            self.changed.notify_all();
        }
    }

    fn fetch_chunk(&self, index: u64, total: Option<u64>) -> Result<RangeResponse, String> {
        let start = chunk_start(index);
        let end = chunk_start(index + 1).min(total.unwrap_or(u64::MAX)) - 1;
        let started = Instant::now();
        let mut failures = 0_u32;
        loop {
            if self.stopped() {
                return Err("Stream cancelled".into());
            }
            let remote = lock(&self.remote).clone();
            let error = match self.request(&remote, start, end, total) {
                Ok(response) => return Ok(response),
                Err(error) => error,
            };
            failures += 1;
            let refused = matches!(error, FetchError::Refused(_));
            let renewed = (refused || failures.is_multiple_of(REQUEST_ATTEMPTS))
                && self.renew(remote.version);
            let give_up = if self.refresh.is_none() {
                refused || failures >= REQUEST_ATTEMPTS
            } else {
                started.elapsed() >= GIVE_UP_AFTER
            };
            if give_up {
                return Err(error.message());
            }
            if !renewed || failures > 1 {
                let pause = Duration::from_millis(150 * u64::from(failures.min(10)));
                std::thread::sleep(pause);
            }
        }
    }

    /// Replaces the URL once, however many workers saw the old one fail.
    fn renew(&self, failed_version: usize) -> bool {
        let Some(refresh) = &self.refresh else {
            return false;
        };
        let mut attempts = lock(&self.refreshes);
        if lock(&self.remote).version != failed_version {
            return true;
        }
        let attempt = *attempts;
        *attempts += 1;
        let Some(source) = (refresh.0)(attempt) else {
            return false;
        };
        let expected = lock(&self.buffer).total_len;
        let offered = source
            .content_length_hint
            .or_else(|| parse_url_clen(&source.url));
        if let (Some(expected), Some(offered)) = (expected, offered)
            && expected != offered
        {
            return false;
        }
        *lock(&self.remote) = Remote::new(&source, failed_version + 1);
        true
    }

    fn request(
        &self,
        remote: &Remote,
        start: u64,
        end: u64,
        total: Option<u64>,
    ) -> Result<RangeResponse, FetchError> {
        let network = |err: &dyn fmt::Display| FetchError::Network(err.to_string());
        let expected = end - start + 1;
        let use_query_range = is_googlevideo_playback(&remote.url);
        let request = if use_query_range {
            self.client
                .get(format!("{}&range={start}-{end}", remote.url))
                .headers(remote.headers.clone())
        } else {
            self.client
                .get(&remote.url)
                .headers(remote.headers.clone())
                .header(RANGE, format!("bytes={start}-{end}"))
        };
        // Errors must not carry the signed URL into logs or the interface.
        let response = request.send().map_err(|err| network(&err.without_url()))?;
        let status = response.status();
        let header = |name: &str| {
            response
                .headers()
                .get(name)
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned)
        };
        let content_type = header("content-type");
        let range_total = header("content-range")
            .as_deref()
            .and_then(parse_content_range_total);
        if status == StatusCode::RANGE_NOT_SATISFIABLE && !use_query_range {
            return Ok(RangeResponse {
                status,
                total: Some(range_total.unwrap_or(start)),
                content_type,
                bytes: Vec::new(),
            });
        }
        if !status.is_success() {
            let message = format!("HTTP {status}");
            return Err(
                if status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS {
                    FetchError::Network(message)
                } else {
                    FetchError::Refused(message)
                },
            );
        }
        let whole_file = status == StatusCode::OK && !use_query_range;
        let limit = if whole_file {
            MAX_FULL_BODY_BYTES
        } else {
            expected
        };
        let mut bytes = Vec::with_capacity(limit.min(CHUNK_SIZE) as usize);
        response
            .take(limit)
            .read_to_end(&mut bytes)
            .map_err(|err| network(&err))?;
        let received = bytes.len() as u64;
        let total = if whole_file {
            Some(received)
        } else {
            range_total
                .or(total)
                .or_else(|| (received < expected).then_some(start + received))
        };
        if !whole_file && received < expected.min(total.map_or(expected, |t| t - start.min(t))) {
            return Err(FetchError::Network("Incomplete response".into()));
        }
        Ok(RangeResponse {
            status,
            total,
            content_type,
            bytes,
        })
    }
}

fn buffer_response(buffer: &mut Buffer, index: u64, response: RangeResponse) {
    if buffer.content_type.is_none() {
        buffer.content_type = response.content_type;
    }
    if response.total.is_some() {
        buffer.total_len = response.total;
    }
    match response.status {
        StatusCode::RANGE_NOT_SATISFIABLE => {}
        StatusCode::OK if response.total == Some(response.bytes.len() as u64) => {
            buffer.full_body = Some(Arc::new(response.bytes));
            buffer.chunks.clear();
        }
        _ => {
            buffer.chunks.insert(index, Arc::new(response.bytes));
            buffer.evict();
        }
    }
}

/// A remote file that keeps downloading ahead of the decoder and heals its own URL.
pub struct HttpMediaSource {
    shared: Arc<Shared>,
    position: u64,
    seekable: Arc<AtomicBool>,
    buffering: Arc<AtomicBool>,
    current: Option<(u64, Arc<Vec<u8>>)>,
}

impl HttpMediaSource {
    pub fn open(
        source: &StreamSource,
        buffering: Arc<AtomicBool>,
        cancelled: Arc<AtomicBool>,
        buffered: Arc<AtomicU32>,
    ) -> Result<Self, String> {
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(6))
            .timeout(Duration::from_secs(12))
            .build()
            .map_err(|err| err.to_string())?;
        let total_len = source
            .content_length_hint
            .or_else(|| parse_url_clen(&source.url));
        let mut buffer = Buffer {
            total_len,
            content_type: source.mime_type.clone(),
            ..Default::default()
        };
        let expected = total_len.unwrap_or(u64::MAX).min(STREAM_PREFIX_BYTES);
        if expected > 0 && source.initial_bytes.len() as u64 == expected {
            buffer
                .chunks
                .insert(0, Arc::new(source.initial_bytes.clone()));
        }
        let shared = Arc::new(Shared {
            client,
            buffer: Mutex::new(buffer),
            changed: Condvar::new(),
            remote: Mutex::new(Remote::new(source, 0)),
            refresh: source.refresh.clone(),
            refreshes: Mutex::new(0),
            cancelled,
            buffered,
        });
        let mut media = Self {
            shared: Arc::clone(&shared),
            position: 0,
            seekable: Arc::new(AtomicBool::new(true)),
            buffering,
            current: None,
        };
        for worker in 0..DOWNLOAD_WORKERS {
            let shared = Arc::clone(&shared);
            std::thread::Builder::new()
                .name(format!("audio-buffer-{worker}"))
                .spawn(move || shared.download())
                .map_err(|err| err.to_string())?;
        }
        media.chunk(0).map_err(|err| err.to_string())?;
        Ok(media)
    }

    pub fn content_type(&self) -> Option<String> {
        lock(&self.shared.buffer).content_type.clone()
    }

    pub fn seekable_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.seekable)
    }

    pub fn set_seekable(&self, seekable: bool) {
        self.seekable.store(seekable, Ordering::Release);
    }

    /// The bytes from the start of chunk `index`, waiting for the download if needed.
    fn chunk(&mut self, index: u64) -> io::Result<Option<Arc<Vec<u8>>>> {
        let shared = Arc::clone(&self.shared);
        let mut buffer = lock(&shared.buffer);
        if buffer.reading != index {
            buffer.reading = index;
            shared
                .buffered
                .store(buffer.buffered_permille(), Ordering::Relaxed);
            shared.changed.notify_all();
        }
        let mut waiting = false;
        let result = loop {
            if shared.cancelled.load(Ordering::Acquire) {
                break Err(io::Error::new(
                    io::ErrorKind::ConnectionAborted,
                    "Stream cancelled",
                ));
            }
            if buffer.full_body.is_some() {
                break Ok(None);
            }
            if let Some(chunk) = buffer.chunks.get(&index) {
                break Ok(Some(Arc::clone(chunk)));
            }
            if buffer
                .total_len
                .is_some_and(|total| chunk_start(index) >= total)
            {
                break Ok(None);
            }
            if let Some(failure) = &buffer.failure
                && failure.chunk == index
            {
                break Err(io::Error::other(failure.message.clone()));
            }
            if !waiting {
                waiting = true;
                self.buffering.store(true, Ordering::Release);
            }
            buffer = shared
                .changed
                .wait_timeout(buffer, Duration::from_millis(20))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        };
        if waiting {
            self.buffering.store(false, Ordering::Release);
        }
        result
    }
}

impl Drop for HttpMediaSource {
    fn drop(&mut self) {
        lock(&self.shared.buffer).closed = true;
        self.shared.changed.notify_all();
    }
}

impl Read for HttpMediaSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let index = chunk_index(self.position);
        if self.current.as_ref().is_none_or(|(held, _)| *held != index) {
            self.current = self.chunk(index)?.map(|chunk| (index, chunk));
        }
        let (start, data) = match &self.current {
            Some((_, chunk)) => (chunk_start(index), Arc::clone(chunk)),
            None => match &lock(&self.shared.buffer).full_body {
                Some(body) => (0, Arc::clone(body)),
                None => return Ok(0),
            },
        };
        let offset = usize::try_from(self.position - start).unwrap_or(usize::MAX);
        let Some(available) = data.get(offset..) else {
            return Ok(0);
        };
        let count = buf.len().min(available.len());
        buf[..count].copy_from_slice(&available[..count]);
        self.position += count as u64;
        Ok(count)
    }
}

impl Seek for HttpMediaSource {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let next: i128 = match pos {
            SeekFrom::Start(offset) => offset as i128,
            SeekFrom::Current(delta) => self.position as i128 + delta as i128,
            SeekFrom::End(delta) => {
                let total = self.byte_len().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::Unsupported, "Unknown stream length")
                })?;
                total as i128 + delta as i128
            }
        };
        if next < 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Negative seek position",
            ));
        }
        self.position = next as u64;
        Ok(self.position)
    }
}

impl MediaSource for HttpMediaSource {
    fn is_seekable(&self) -> bool {
        self.seekable.load(Ordering::Acquire)
    }

    fn byte_len(&self) -> Option<u64> {
        lock(&self.shared.buffer).total_len
    }
}

/// Saves the whole stream, reporting progress in thousandths. The file appears only when complete.
pub fn download(
    source: &StreamSource,
    path: &std::path::Path,
    cancelled: Arc<AtomicBool>,
    mut progress: impl FnMut(u32),
) -> Result<u64, String> {
    let mut media = HttpMediaSource::open(
        source,
        Arc::new(AtomicBool::new(false)),
        cancelled,
        Arc::new(AtomicU32::new(0)),
    )?;
    let partial = path.with_extension("part");
    let mut save = || -> io::Result<u64> {
        let mut file = std::fs::File::create(&partial)?;
        let mut block = vec![0; 64 * 1024];
        let mut written = 0u64;
        loop {
            let count = media.read(&mut block)?;
            if count == 0 {
                break;
            }
            io::Write::write_all(&mut file, &block[..count])?;
            written += count as u64;
            if let Some(total) = media.byte_len().filter(|&total| total > 0) {
                progress((written.saturating_mul(1000) / total).min(1000) as u32);
            }
        }
        if written == 0 || media.byte_len().is_some_and(|total| written < total) {
            return Err(io::Error::other("The download was incomplete"));
        }
        file.sync_all()?;
        drop(file);
        std::fs::rename(&partial, path)?;
        Ok(written)
    };
    save().map_err(|err| {
        let _ = std::fs::remove_file(&partial);
        err.to_string()
    })
}

fn parse_content_range_total(header: &str) -> Option<u64> {
    let total = header.rsplit('/').next()?.trim();
    if total == "*" {
        return None;
    }
    total.parse::<u64>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_content_range_total() {
        assert_eq!(
            parse_content_range_total("bytes 0-524287/3456789"),
            Some(3456789)
        );
        assert_eq!(parse_content_range_total("bytes */1024"), Some(1024));
        assert_eq!(parse_content_range_total("bytes 0-10/*"), None);
    }

    #[test]
    fn guesses_extension_from_mime_and_url() {
        let webm = StreamSource::new("https://rr1---sn.googlevideo.com/videoplayback?itag=251")
            .with_mime_type("audio/webm; codecs=\"opus\"");
        assert_eq!(webm.guessed_extension(), Some("webm"));

        let mp4 = StreamSource::new("https://rr1---sn.googlevideo.com/videoplayback?itag=140")
            .with_mime_type("audio/mp4; codecs=\"mp4a.40.2\"");
        assert_eq!(mp4.guessed_extension(), Some("m4a"));

        let direct = StreamSource::new("https://cdn.example.com/track.flac?token=123");
        assert_eq!(direct.guessed_extension(), Some("flac"));
    }
}
