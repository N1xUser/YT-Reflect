use std::collections::HashMap;
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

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

const MAX_CACHED_CHUNKS: usize = 64;
const MAX_FULL_BODY_BYTES: u64 = 16 * 1024 * 1024;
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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StreamSource {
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

type RangeResponse = (
    StatusCode,
    Option<String>,
    Option<u64>,
    Option<String>,
    Vec<u8>,
);

struct CachedChunk {
    data: Vec<u8>,
    last_used: u64,
}

#[derive(Clone)]
struct RangeClient {
    client: Client,
    url: String,
    headers: HeaderMap,
    cancelled: Arc<AtomicBool>,
}

struct Prefetch {
    index: u64,
    task: std::thread::JoinHandle<io::Result<RangeResponse>>,
}

pub struct HttpMediaSource {
    remote: RangeClient,
    pending: Option<Prefetch>,
    position: u64,
    total_len: Option<u64>,
    seekable: Arc<AtomicBool>,
    chunks: HashMap<u64, CachedChunk>,
    use_counter: u64,
    full_body: Option<Vec<u8>>,
    buffering: Arc<AtomicBool>,
    content_type: Option<String>,
}

impl HttpMediaSource {
    pub fn open(
        source: &StreamSource,
        buffering: Arc<AtomicBool>,
        cancelled: Arc<AtomicBool>,
    ) -> Result<Self, String> {
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|err| err.to_string())?;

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

        let total_len = source
            .content_length_hint
            .or_else(|| parse_url_clen(&source.url));
        let mut media = Self {
            remote: RangeClient {
                client,
                url: source.url.clone(),
                headers,
                cancelled,
            },
            pending: None,
            position: 0,
            total_len,
            seekable: Arc::new(AtomicBool::new(true)),
            chunks: HashMap::new(),
            use_counter: 0,
            full_body: None,
            buffering,
            content_type: source.mime_type.clone(),
        };

        let expected = total_len.unwrap_or(u64::MAX).min(STREAM_PREFIX_BYTES);
        if expected > 0 && source.initial_bytes.len() as u64 == expected {
            media.chunks.insert(
                0,
                CachedChunk {
                    data: source.initial_bytes.clone(),
                    last_used: 0,
                },
            );
        } else {
            media.fetch_chunk(0).map_err(|err| err.to_string())?;
        }
        Ok(media)
    }

    pub fn content_type(&self) -> Option<&str> {
        self.content_type.as_deref()
    }

    pub fn seekable_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.seekable)
    }

    pub fn set_seekable(&self, seekable: bool) {
        self.seekable.store(seekable, Ordering::Release);
    }

    fn prefetch(&mut self, index: u64) {
        let start = chunk_start(index);
        if self.full_body.is_some()
            || self.chunks.contains_key(&index)
            || self.total_len.is_some_and(|total| start >= total)
            || self
                .pending
                .as_ref()
                .is_some_and(|p| p.index == index || !p.task.is_finished())
        {
            return;
        }
        let end = chunk_start(index + 1).min(self.total_len.unwrap_or(u64::MAX)) - 1;
        let remote = self.remote.clone();
        let use_query_range = is_googlevideo_playback(&remote.url);
        self.pending = std::thread::Builder::new()
            .name("audio-read-ahead".into())
            .spawn(move || remote.fetch_range_with_retry(start, end, use_query_range))
            .ok()
            .map(|task| Prefetch { index, task });
    }

    fn fetch_chunk(&mut self, chunk_index: u64) -> io::Result<()> {
        if self.remote.cancelled.load(Ordering::Acquire) {
            return Err(io::Error::new(
                io::ErrorKind::ConnectionAborted,
                "Stream cancelled",
            ));
        }
        if self.chunks.contains_key(&chunk_index) || self.full_body.is_some() {
            return Ok(());
        }
        let start = chunk_start(chunk_index);
        if let Some(total) = self.total_len
            && start >= total
        {
            return Ok(());
        }
        let end = chunk_start(chunk_index + 1).min(self.total_len.unwrap_or(u64::MAX)) - 1;
        let use_query_range = is_googlevideo_playback(&self.remote.url);
        let task = match self.pending.take() {
            Some(pending) if pending.index == chunk_index => pending.task,
            other => {
                self.pending = other;
                let remote = self.remote.clone();
                std::thread::Builder::new()
                    .name("audio-read".into())
                    .spawn(move || remote.fetch_range_with_retry(start, end, use_query_range))?
            }
        };
        self.buffering.store(true, Ordering::Release);
        while !task.is_finished() {
            if self.remote.cancelled.load(Ordering::Acquire) {
                self.buffering.store(false, Ordering::Release);
                return Err(io::Error::new(
                    io::ErrorKind::ConnectionAborted,
                    "Stream cancelled",
                ));
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let result = task
            .join()
            .unwrap_or_else(|_| Err(io::Error::other("Audio download worker stopped")));
        self.buffering.store(false, Ordering::Release);

        let (status, content_range, content_length, content_type, bytes) = result?;
        if self.content_type.is_none()
            && let Some(ct) = content_type
        {
            self.content_type = Some(ct);
        }

        if status == StatusCode::RANGE_NOT_SATISFIABLE {
            if let Some(total) = content_range.as_deref().and_then(parse_content_range_total) {
                self.total_len = Some(total);
            } else {
                self.total_len = Some(start);
            }
            return Ok(());
        }

        if status == StatusCode::OK && !use_query_range {
            self.total_len = Some(bytes.len() as u64);
            self.seekable.store(true, Ordering::Release);
            self.full_body = Some(bytes);
            self.chunks.clear();
            return Ok(());
        }

        if let Some(total) = content_range.as_deref().and_then(parse_content_range_total) {
            self.total_len = Some(total);
        } else if (bytes.len() as u64) < (end.saturating_sub(start).saturating_add(1)) {
            self.total_len = Some(start.saturating_add(bytes.len() as u64));
        } else if self.total_len.is_none()
            && let Some(len) = content_length
            && status == StatusCode::OK
            && !use_query_range
        {
            self.total_len = Some(len);
        }

        self.use_counter = self.use_counter.wrapping_add(1);
        if self.chunks.len() >= MAX_CACHED_CHUNKS
            && let Some((&evict_key, _)) = self.chunks.iter().min_by_key(|(_, c)| c.last_used)
        {
            self.chunks.remove(&evict_key);
        }
        self.chunks.insert(
            chunk_index,
            CachedChunk {
                data: bytes,
                last_used: self.use_counter,
            },
        );
        Ok(())
    }
}

impl RangeClient {
    fn fetch_range_with_retry(
        &self,
        start: u64,
        end: u64,
        use_query_range: bool,
    ) -> io::Result<RangeResponse> {
        let mut last_error = None;
        let expected_len = end.saturating_sub(start).saturating_add(1);
        for attempt in 0..3 {
            if self.cancelled.load(Ordering::Acquire) {
                return Err(io::Error::new(
                    io::ErrorKind::ConnectionAborted,
                    "Stream cancelled",
                ));
            }
            let req = if use_query_range {
                let ranged_url = format!("{}&range={start}-{end}", self.url);
                self.client.get(&ranged_url).headers(self.headers.clone())
            } else {
                let range_header = format!("bytes={start}-{end}");
                self.client
                    .get(&self.url)
                    .headers(self.headers.clone())
                    .header(RANGE, range_header)
            };
            match req.send() {
                Ok(response) => {
                    let status = response.status();
                    let content_range = response
                        .headers()
                        .get("content-range")
                        .and_then(|v| v.to_str().ok())
                        .map(str::to_owned);
                    let content_length = response
                        .headers()
                        .get("content-length")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|s| s.parse::<u64>().ok());
                    let content_type = response
                        .headers()
                        .get("content-type")
                        .and_then(|v| v.to_str().ok())
                        .map(str::to_owned);
                    if status == StatusCode::RANGE_NOT_SATISFIABLE {
                        return Ok((
                            status,
                            content_range,
                            content_length,
                            content_type,
                            Vec::new(),
                        ));
                    }
                    if status.is_success() {
                        let read_limit = if use_query_range {
                            expected_len.saturating_add(4096)
                        } else if status == StatusCode::OK {
                            MAX_FULL_BODY_BYTES
                        } else {
                            expected_len.saturating_add(4096)
                        };
                        let mut bytes = Vec::with_capacity(
                            content_length
                                .unwrap_or(expected_len)
                                .min(read_limit)
                                .min(4 * 1024 * 1024) as usize,
                        );
                        match response.take(read_limit).read_to_end(&mut bytes) {
                            Ok(_) => {
                                return Ok((
                                    status,
                                    content_range,
                                    content_length,
                                    content_type,
                                    bytes,
                                ));
                            }
                            Err(err) => {
                                last_error = Some(err);
                            }
                        }
                    } else if status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS {
                        last_error = Some(io::Error::other(format!("HTTP {status}")));
                    } else {
                        return Err(io::Error::other(format!("HTTP {status}")));
                    }
                }
                Err(err) => {
                    last_error = Some(io::Error::other(err.to_string()));
                }
            }
            if attempt < 2 {
                std::thread::sleep(Duration::from_millis(150 * (attempt + 1) as u64));
            }
        }
        Err(last_error.unwrap_or_else(|| io::Error::other("HTTP stream request failed")))
    }
}

impl Read for HttpMediaSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        if self.remote.cancelled.load(Ordering::Acquire) {
            return Err(io::Error::new(
                io::ErrorKind::ConnectionAborted,
                "Stream cancelled",
            ));
        }
        if let Some(full) = &self.full_body {
            let pos = self.position as usize;
            if pos >= full.len() {
                return Ok(0);
            }
            let available = full.len() - pos;
            let count = buf.len().min(available);
            buf[..count].copy_from_slice(&full[pos..pos + count]);
            self.position += count as u64;
            return Ok(count);
        }
        if let Some(total) = self.total_len
            && self.position >= total
        {
            return Ok(0);
        }
        let chunk_index = chunk_index(self.position);
        let chunk_offset = (self.position - chunk_start(chunk_index)) as usize;
        if !self.chunks.contains_key(&chunk_index) {
            self.fetch_chunk(chunk_index)?;
        }
        if let Some(full) = &self.full_body {
            let pos = self.position as usize;
            if pos >= full.len() {
                return Ok(0);
            }
            let count = buf.len().min(full.len() - pos);
            buf[..count].copy_from_slice(&full[pos..pos + count]);
            self.position += count as u64;
            return Ok(count);
        }
        self.prefetch(chunk_index + 1);
        self.use_counter = self.use_counter.wrapping_add(1);
        let Some(chunk) = self.chunks.get_mut(&chunk_index) else {
            return Ok(0);
        };
        chunk.last_used = self.use_counter;
        if chunk_offset >= chunk.data.len() {
            return Ok(0);
        }
        let count = buf.len().min(chunk.data.len() - chunk_offset);
        buf[..count].copy_from_slice(&chunk.data[chunk_offset..chunk_offset + count]);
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
                let total = self.total_len.ok_or_else(|| {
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
        self.total_len
    }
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
