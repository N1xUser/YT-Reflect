mod atmos;
mod decode;
mod eq;
mod opus;
mod live;
pub use live::ffmpeg;
mod stream;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use yt_reflect_domain::equalizer::DolbyAtmosMode;
use yt_reflect_domain::{crossfade_duration_ms, crossfade_gains};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, OutputCallbackInfo, SampleFormat, SizedSample};
use decode::{LocalDecoder, nanos};
use rtrb::{Consumer, Producer, RingBuffer};

pub use decode::{AudioCodec, TrackInfo};
pub use stream::StreamSource;

const CAPACITY: usize = 8192;
const VOID: u64 = u64::MAX;

pub enum Event {
    Loaded { request: u64, info: TrackInfo },
    Prepared { request: u64, info: TrackInfo },
    Failed { request: u64, message: String },
}

enum MediaInput {
    File(PathBuf),
    Url(StreamSource),
}

enum Command {
    Load {
        request: u64,
        source: MediaInput,
        position_ns: u64,
        play: bool,
        cancel: Arc<AtomicBool>,
    },
    Seek {
        request: u64,
        position_ns: u64,
    },
    Prepare {
        request: u64,
        from: u64,
        source: MediaInput,
        fade_ms: u64,
        cancel: Arc<AtomicBool>,
    },
    Equalizer([f32; 10]),
    DolbyAtmos(bool, DolbyAtmosMode),
    OutputDevice(Option<String>),
    Stop,
    Wake,
}

pub fn youtube_normalization_gain(loudness_db_x100: Option<i32>) -> f32 {
    let Some(db_x100) = loudness_db_x100 else {
        return 1.0;
    };
    let loudness_db = db_x100 as f32 / 100.0;
    if !loudness_db.is_finite() {
        return 1.0;
    }
    let gain_db = (-loudness_db).clamp(-14.0, 0.0);
    10.0_f32.powf(gain_db / 20.0)
}

pub fn perceptual_volume_gain(slider: f32) -> f32 {
    if !slider.is_finite() || slider <= 0.0 {
        return 0.0;
    }
    if slider >= 1.0 {
        return 1.0;
    }
    const DB_RANGE: f32 = 40.0;
    const KNEE: f32 = 0.05;
    if slider < KNEE {
        let knee_gain = 10.0_f32.powf(((KNEE - 1.0) * DB_RANGE) / 20.0);
        (slider / KNEE) * knee_gain
    } else {
        10.0_f32.powf(((slider - 1.0) * DB_RANGE) / 20.0)
    }
}

pub fn list_output_devices() -> Vec<String> {
    let host = cpal::default_host();
    let Ok(devices) = host.output_devices() else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for device in devices {
        if let Ok(name) = device.name()
            && !name.trim().is_empty()
            && !names.iter().any(|existing| existing == &name)
        {
            names.push(name);
        }
    }
    names
}

pub struct Audio {
    tx: Option<SyncSender<Command>>,
    worker: Option<JoinHandle<()>>,
    clock: Arc<Clock>,
    active_cancel: Mutex<Arc<AtomicBool>>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Snapshot {
    pub request: u64,
    pub duration_ns: Option<u64>,
    pub position_ns: u64,
    pub playing: bool,
    pub buffering: bool,
    pub ended: bool,
    pub muted: bool,
    pub volume: f32,
    pub codec: AudioCodec,
    pub bitrate_kbps: u32,
    pub sample_rate_hz: u32,
    pub underruns: u64,
}

impl Snapshot {
    pub fn sample_rate_khz(self) -> f32 {
        self.sample_rate_hz as f32 / 1000.0
    }

    pub fn format_badge(self) -> String {
        let mut parts = Vec::with_capacity(3);
        let codec_name = self.codec.as_str();
        if !codec_name.is_empty() {
            parts.push(codec_name.to_owned());
        }
        if self.bitrate_kbps > 0 {
            parts.push(format!("{}kbps", self.bitrate_kbps));
        }
        if self.sample_rate_hz > 0 {
            parts.push(format!("{:.1}kHz", self.sample_rate_khz()));
        }
        parts.join(" ")
    }
}

struct Clock {
    started: Instant,
    generation: AtomicU64,
    timeline_revision: AtomicU64,
    published_generation: AtomicU64,
    volume: AtomicU32,
    normalization_enabled: AtomicBool,
    normalization_gain: AtomicU32,
    muted: AtomicBool,
    stream_muted: AtomicBool,
    playing: AtomicBool,
    buffering: AtomicBool,
    io_buffering: Arc<AtomicBool>,
    duration: AtomicU64,
    fallback_request: AtomicU64,
    fallback_position: AtomicU64,
    fallback_codec: AtomicU8,
    fallback_bitrate: AtomicU32,
    fallback_sample_rate: AtomicU32,
    anchor_time: AtomicU64,
    anchor_position: AtomicU64,
    anchor_request: AtomicU64,
    anchor_duration: AtomicU64,
    anchor_codec: AtomicU8,
    anchor_bitrate: AtomicU32,
    anchor_sample_rate: AtomicU32,
    handoff_time: AtomicU64,
    previous_request: AtomicU64,
    previous_duration: AtomicU64,
    previous_position: AtomicU64,
    previous_codec: AtomicU8,
    previous_bitrate: AtomicU32,
    previous_sample_rate: AtomicU32,
    submitted_until: AtomicU64,
    end_time: AtomicU64,
    paused_time: AtomicU64,
    underruns: AtomicU64,
    device_lost: AtomicBool,
}

impl Clock {
    fn new() -> Self {
        Self {
            started: Instant::now(),
            generation: AtomicU64::new(0),
            timeline_revision: AtomicU64::new(0),
            published_generation: AtomicU64::new(VOID),
            volume: AtomicU32::new(0.8_f32.to_bits()),
            normalization_enabled: AtomicBool::new(false),
            normalization_gain: AtomicU32::new(1.0_f32.to_bits()),
            muted: AtomicBool::new(false),
            stream_muted: AtomicBool::new(false),
            playing: AtomicBool::new(false),
            buffering: AtomicBool::new(false),
            io_buffering: Arc::new(AtomicBool::new(false)),
            duration: AtomicU64::new(VOID),
            fallback_request: AtomicU64::new(0),
            fallback_position: AtomicU64::new(0),
            fallback_codec: AtomicU8::new(0),
            fallback_bitrate: AtomicU32::new(0),
            fallback_sample_rate: AtomicU32::new(0),
            anchor_time: AtomicU64::new(0),
            anchor_position: AtomicU64::new(0),
            anchor_request: AtomicU64::new(0),
            anchor_duration: AtomicU64::new(VOID),
            anchor_codec: AtomicU8::new(0),
            anchor_bitrate: AtomicU32::new(0),
            anchor_sample_rate: AtomicU32::new(0),
            handoff_time: AtomicU64::new(0),
            previous_request: AtomicU64::new(0),
            previous_duration: AtomicU64::new(VOID),
            previous_position: AtomicU64::new(0),
            previous_codec: AtomicU8::new(0),
            previous_bitrate: AtomicU32::new(0),
            previous_sample_rate: AtomicU32::new(0),
            submitted_until: AtomicU64::new(0),
            end_time: AtomicU64::new(VOID),
            paused_time: AtomicU64::new(VOID),
            underruns: AtomicU64::new(0),
            device_lost: AtomicBool::new(false),
        }
    }

    fn now(&self) -> u64 {
        self.started.elapsed().as_nanos().min(u64::MAX as u128) as u64
    }

    fn restart(&self, position: u64, request: u64) -> u64 {
        self.fallback_position.store(position, Ordering::Relaxed);
        self.fallback_request.store(request, Ordering::Relaxed);
        self.previous_request.store(0, Ordering::Relaxed);
        self.handoff_time.store(0, Ordering::Relaxed);
        self.paused_time.store(VOID, Ordering::Relaxed);
        self.end_time.store(VOID, Ordering::Relaxed);
        self.buffering.store(false, Ordering::Relaxed);
        self.generation.fetch_add(1, Ordering::AcqRel) + 1
    }

    fn set_fallback_telemetry(&self, codec: AudioCodec, bitrate_kbps: u32, sample_rate_hz: u32) {
        self.fallback_codec.store(codec as u8, Ordering::Relaxed);
        self.fallback_bitrate.store(bitrate_kbps, Ordering::Relaxed);
        self.fallback_sample_rate
            .store(sample_rate_hz, Ordering::Relaxed);
    }

    fn snapshot(&self) -> Snapshot {
        let generation = self.generation.load(Ordering::Acquire);
        let playing = self.playing.load(Ordering::Acquire);
        let muted = self.muted.load(Ordering::Relaxed);
        let volume = f32::from_bits(self.volume.load(Ordering::Relaxed));
        let mut duration = self.duration.load(Ordering::Relaxed);
        let mut request = self.fallback_request.load(Ordering::Relaxed);
        let mut codec = AudioCodec::from_u8(self.fallback_codec.load(Ordering::Relaxed));
        let mut bitrate_kbps = self.fallback_bitrate.load(Ordering::Relaxed);
        let mut sample_rate_hz = self.fallback_sample_rate.load(Ordering::Relaxed);
        let at = self.now().min(self.paused_time.load(Ordering::Relaxed));
        let mut position = self.fallback_position.load(Ordering::Relaxed);
        let mut ended = false;
        for _ in 0..3 {
            let before = self.timeline_revision.load(Ordering::Acquire);
            if !before.is_multiple_of(2) {
                continue;
            }
            let published = self.published_generation.load(Ordering::Relaxed);
            let anchor = self.anchor_time.load(Ordering::Relaxed);
            let media = self.anchor_position.load(Ordering::Relaxed);
            let active_request = self.anchor_request.load(Ordering::Relaxed);
            let active_duration = self.anchor_duration.load(Ordering::Relaxed);
            let active_codec = self.anchor_codec.load(Ordering::Relaxed);
            let active_bitrate = self.anchor_bitrate.load(Ordering::Relaxed);
            let active_rate = self.anchor_sample_rate.load(Ordering::Relaxed);
            let handoff = self.handoff_time.load(Ordering::Relaxed);
            let previous_request = self.previous_request.load(Ordering::Relaxed);
            let previous_duration = self.previous_duration.load(Ordering::Relaxed);
            let previous_position = self.previous_position.load(Ordering::Relaxed);
            let previous_codec = self.previous_codec.load(Ordering::Relaxed);
            let previous_bitrate = self.previous_bitrate.load(Ordering::Relaxed);
            let previous_rate = self.previous_sample_rate.load(Ordering::Relaxed);
            let limit = self.submitted_until.load(Ordering::Relaxed);
            let end = self.end_time.load(Ordering::Relaxed);
            if self.timeline_revision.load(Ordering::Acquire) != before {
                continue;
            }
            if published == generation {
                if previous_request != 0 && at < handoff {
                    request = previous_request;
                    duration = previous_duration;
                    codec = AudioCodec::from_u8(previous_codec);
                    bitrate_kbps = previous_bitrate;
                    sample_rate_hz = previous_rate;
                    position = previous_position.saturating_sub(handoff - at);
                } else {
                    request = active_request;
                    duration = active_duration;
                    codec = AudioCodec::from_u8(active_codec);
                    bitrate_kbps = active_bitrate;
                    sample_rate_hz = active_rate;
                    position = if at < anchor {
                        media.saturating_sub(anchor - at)
                    } else {
                        media.saturating_add(at - anchor).min(limit)
                    };
                    ended = at >= end;
                }
            }
            break;
        }
        let starting = self.published_generation.load(Ordering::Acquire) != generation;
        let buffering = self.buffering.load(Ordering::Acquire)
            || (starting && self.io_buffering.load(Ordering::Acquire));
        Snapshot {
            request,
            duration_ns: (duration != VOID).then_some(duration),
            position_ns: position.min(duration),
            playing: playing && !ended,
            buffering: buffering && !ended,
            ended,
            muted,
            volume,
            codec,
            bitrate_kbps,
            sample_rate_hz,
            underruns: self.underruns.load(Ordering::Relaxed),
        }
    }
}

impl Audio {
    pub fn new(publish: impl Fn(Event) + Send + 'static) -> std::io::Result<Self> {
        let (tx, rx) = mpsc::sync_channel(32);
        let clock = Arc::new(Clock::new());
        let worker_clock = Arc::clone(&clock);
        let worker = thread::Builder::new()
            .name("yt-reflect-decoder".into())
            .spawn(move || worker(rx, worker_clock, publish))?;
        Ok(Self {
            tx: Some(tx),
            worker: Some(worker),
            clock,
            active_cancel: Mutex::new(Arc::new(AtomicBool::new(false))),
        })
    }

    fn replace_cancel(&self) -> Arc<AtomicBool> {
        let next = Arc::new(AtomicBool::new(false));
        if let Ok(mut guard) = self.active_cancel.lock() {
            guard.store(true, Ordering::Release);
            *guard = Arc::clone(&next);
        }
        next
    }

    fn current_cancel(&self) -> Arc<AtomicBool> {
        self.active_cancel
            .lock()
            .map(|guard| Arc::clone(&guard))
            .unwrap_or_else(|_| Arc::new(AtomicBool::new(false)))
    }

    pub fn load(&self, request: u64, path: PathBuf, position_ns: u64, play: bool) -> bool {
        let cancel = self.replace_cancel();
        self.send(Command::Load {
            request,
            source: MediaInput::File(path),
            position_ns,
            play,
            cancel,
        })
    }

    pub fn load_url(
        &self,
        request: u64,
        source: StreamSource,
        position_ns: u64,
        play: bool,
    ) -> bool {
        let cancel = self.replace_cancel();
        self.send(Command::Load {
            request,
            source: MediaInput::Url(source),
            position_ns,
            play,
            cancel,
        })
    }

    pub fn seek(&self, request: u64, position_ns: u64) -> bool {
        self.send(Command::Seek {
            request,
            position_ns,
        })
    }

    pub fn prepare(&self, from: u64, request: u64, path: PathBuf, fade_ms: u64) -> bool {
        let cancel = self.current_cancel();
        self.send(Command::Prepare {
            request,
            from,
            source: MediaInput::File(path),
            fade_ms,
            cancel,
        })
    }

    pub fn prepare_url(&self, from: u64, request: u64, source: StreamSource, fade_ms: u64) -> bool {
        let cancel = self.current_cancel();
        self.send(Command::Prepare {
            request,
            from,
            source: MediaInput::Url(source),
            fade_ms,
            cancel,
        })
    }

    pub fn set_playing(&self, playing: bool) {
        if !playing {
            self.clock
                .paused_time
                .store(self.clock.now(), Ordering::Relaxed);
        } else {
            self.clock.paused_time.store(VOID, Ordering::Relaxed);
        }
        self.clock.playing.store(playing, Ordering::Release);
        self.send(Command::Wake);
    }

    pub fn pause(&self) {
        self.set_playing(false);
    }

    pub fn resume(&self) {
        self.set_playing(true);
    }

    pub fn volume(&self, volume: f32) {
        self.clock
            .volume
            .store(volume.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn set_muted(&self, muted: bool) {
        self.clock.muted.store(muted, Ordering::Release);
    }

    pub fn set_stream_muted(&self, muted: bool) {
        self.clock.stream_muted.store(muted, Ordering::Release);
    }

    pub fn is_stream_muted(&self) -> bool {
        self.clock.stream_muted.load(Ordering::Acquire)
    }

    pub fn is_muted(&self) -> bool {
        self.clock.muted.load(Ordering::Acquire)
    }

    pub fn toggle_mute(&self) -> bool {
        let prev = self.clock.muted.fetch_xor(true, Ordering::AcqRel);
        !prev
    }

    pub fn stop(&self) {
        let _ = self.replace_cancel();
        self.clock.playing.store(false, Ordering::Release);
        self.clock.paused_time.store(VOID, Ordering::Relaxed);
        self.send(Command::Stop);
    }

    pub fn equalizer(&self, gain_db: [f32; 10]) -> bool {
        let gains = gain_db.map(|gain| {
            if gain.is_finite() {
                gain.clamp(-15.0, 15.0)
            } else {
                0.0
            }
        });
        self.send(Command::Equalizer(gains))
    }

    pub fn set_normalization(&self, enabled: bool) -> bool {
        self.clock
            .normalization_enabled
            .store(enabled, Ordering::Release);
        true
    }

    pub fn set_dolby_atmos(&self, enabled: bool, mode: DolbyAtmosMode) -> bool {
        self.send(Command::DolbyAtmos(enabled, mode))
    }

    pub fn set_output_device(&self, device_name: Option<String>) -> bool {
        self.send(Command::OutputDevice(device_name))
    }

    pub fn snapshot(&self) -> Snapshot {
        self.clock.snapshot()
    }

    pub fn shutdown(&mut self) {
        let _ = self.replace_cancel();
        self.tx.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }

    fn send(&self, command: Command) -> bool {
        self.tx
            .as_ref()
            .is_some_and(|tx| tx.try_send(command).is_ok())
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct OutputFrame {
    generation: u64,
    track: TrackStamp,
    position_ns: u64,
    stereo: Option<[f32; 2]>,
}

#[derive(Clone, Copy)]
struct TrackStamp {
    request: u64,
    duration: u64,
    codec: AudioCodec,
    bitrate_kbps: u32,
    sample_rate_hz: u32,
    normalization_gain: f32,
}

struct Output {
    producer: Producer<OutputFrame>,
    rate: u32,
    stream: cpal::Stream,
    started: bool,
}

enum PlaybackDecoder {
    File(LocalDecoder),
    Live(live::LiveAudio),
}

impl PlaybackDecoder {
    fn rate(&self) -> u32 {
        match self {
            Self::File(d) => d.rate,
            Self::Live(_) => live::RATE,
        }
    }

    fn next_frame(&mut self) -> Result<Option<[f32; 2]>, String> {
        match self {
            Self::File(d) => d.next_frame(),
            Self::Live(d) => d.next_frame().map(Some),
        }
    }

    fn seek(&mut self, position: u64) -> Result<u64, String> {
        match self {
            Self::File(d) => d.seek(position),
            Self::Live(_) => Ok(0),
        }
    }
}

struct Deck {
    decoder: PlaybackDecoder,
    track: TrackStamp,
    base_ns: u64,
    frames: u64,
    phase: u64,
    left: Option<[f32; 2]>,
    right: Option<[f32; 2]>,
    initialized: bool,
    done: bool,
    generation: u64,
}

impl Deck {
    fn new(decoder: PlaybackDecoder, base_ns: u64, generation: u64, track: TrackStamp) -> Self {
        Self {
            decoder,
            track,
            base_ns,
            frames: 0,
            phase: 0,
            left: None,
            right: None,
            initialized: false,
            done: false,
            generation,
        }
    }

    fn reset(&mut self, position: u64, generation: u64) {
        self.base_ns = position;
        self.generation = generation;
        self.frames = 0;
        self.phase = 0;
        self.left = None;
        self.right = None;
        self.initialized = false;
        self.done = false;
    }

    fn next(&mut self, output_rate: u32) -> Result<OutputFrame, String> {
        if !self.initialized {
            self.left = self.decoder.next_frame()?;
            self.right = self.decoder.next_frame()?;
            self.initialized = true;
        }
        let position_ns = self.base_ns.saturating_add(nanos(self.frames, output_rate));
        let stereo = self.left.map(|left| {
            let right = self.right.unwrap_or(left);
            let frac = self.phase as f32 / output_rate as f32;
            [
                left[0] + (right[0] - left[0]) * frac,
                left[1] + (right[1] - left[1]) * frac,
            ]
        });
        if stereo.is_some() {
            self.frames += 1;
            self.phase += self.decoder.rate() as u64;
            while self.phase >= output_rate as u64 && self.left.is_some() {
                self.phase -= output_rate as u64;
                self.left = self.right.take();
                self.right = if self.left.is_some() {
                    self.decoder.next_frame()?
                } else {
                    None
                };
            }
        } else {
            self.done = true;
        }
        Ok(OutputFrame {
            generation: self.generation,
            track: self.track,
            position_ns,
            stereo,
        })
    }
}

struct Upcoming {
    deck: Deck,
    fade_ns: u64,
}

fn next_mixed(
    active: &mut Deck,
    standby: &mut Option<Upcoming>,
    rate: u32,
) -> Result<OutputFrame, String> {
    let mut frame = active.next(rate)?;
    if frame.stereo.is_none() {
        if let Some(next) = standby.take() {
            *active = next.deck;
            return active.next(rate);
        }
        return Ok(frame);
    }
    let Some(next) = standby.as_mut() else {
        return Ok(frame);
    };
    if next.fade_ns == 0 || active.track.duration == VOID {
        return Ok(frame);
    }
    let fade_start = active.track.duration.saturating_sub(next.fade_ns);
    if frame.position_ns < fade_start {
        return Ok(frame);
    }
    match next.deck.next(rate) {
        Ok(OutputFrame {
            stereo: Some(incoming),
            ..
        }) => {
            let progress = (frame.position_ns - fade_start) as f32 / next.fade_ns as f32;
            let (a, b) = crossfade_gains(progress);
            frame.stereo = frame.stereo.map(|outgoing| {
                [
                    outgoing[0] * a + incoming[0] * b,
                    outgoing[1] * a + incoming[1] * b,
                ]
            });
        }
        _ => *standby = None,
    }
    Ok(frame)
}

fn open_input(
    source: &MediaInput,
    buffering: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
) -> Result<(PlaybackDecoder, TrackInfo), String> {
    let (decoder, info) = match source {
        MediaInput::File(path) => LocalDecoder::open(path),
        MediaInput::Url(stream) if stream.mime_type.as_deref() == Some("application/vnd.apple.mpegurl") => {
            let decoder = live::LiveAudio::open(stream, cancel)?;
            return Ok((PlaybackDecoder::Live(decoder), TrackInfo {
                sample_rate: live::RATE,
                channels: 2,
                codec: AudioCodec::Aac,
                ..Default::default()
            }));
        }
        MediaInput::Url(stream) => LocalDecoder::open_url(stream, buffering, cancel),
    }?;
    Ok((PlaybackDecoder::File(decoder), info))
}

fn worker(rx: Receiver<Command>, clock: Arc<Clock>, publish: impl Fn(Event)) {
    use mpsc::RecvTimeoutError;
    let mut output = None;
    let mut deck: Option<Deck> = None;
    let mut standby: Option<Upcoming> = None;
    let mut request = 0;
    let mut equalizer = eq::Equalizer::default();
    let mut gains = [0.0; 10];
    let mut atmos = atmos::DolbyAtmosEngine::default();
    let mut atmos_enabled = false;
    let mut atmos_mode = DolbyAtmosMode::Dynamic;
    let mut preferred_device: Option<String> = None;
    loop {
        let event = if output.is_some() {
            let interval = if clock.playing.load(Ordering::Acquire) {
                12
            } else {
                120
            };
            match rx.recv_timeout(Duration::from_millis(interval)) {
                Ok(command) => Some(command),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match rx.recv() {
                Ok(command) => Some(command),
                Err(_) => break,
            }
        };
        if let Some(event) = event {
            match event {
                Command::Load {
                    request: id,
                    source,
                    position_ns,
                    play,
                    cancel,
                } => {
                    if cancel.load(Ordering::Acquire) {
                        continue;
                    }
                    request = id;
                    deck = None;
                    standby = None;
                    clock.playing.store(false, Ordering::Release);
                    let generation = clock.restart(0, request);
                    clock.set_fallback_telemetry(AudioCodec::Unknown, 0, 0);
                    equalizer.clear_history();
                    atmos.reset();
                    let track_norm_gain = match &source {
                        MediaInput::Url(stream) => youtube_normalization_gain(stream.loudness_db_x100),
                        MediaInput::File(_) => 1.0,
                    };
                    let result = open_input(&source, Arc::clone(&clock.io_buffering), cancel)
                        .and_then(|(mut decoder, info)| {
                            let clamped = position_ns.min(info.duration_ns.unwrap_or(VOID));
                            let position = if clamped > 0 {
                                decoder.seek(clamped).unwrap_or(0)
                            } else {
                                0
                            };
                            if output.is_none() {
                                output = Some(open_output(
                                    Arc::clone(&clock),
                                    preferred_device.as_deref(),
                                )?);
                            }
                            let bitrate = info.bitrate_kbps.unwrap_or(0);
                            clock
                                .duration
                                .store(info.duration_ns.unwrap_or(VOID), Ordering::Release);
                            clock.fallback_position.store(position, Ordering::Release);
                            clock.set_fallback_telemetry(info.codec, bitrate, info.sample_rate);
                            clock
                                .normalization_gain
                                .store(track_norm_gain.to_bits(), Ordering::Release);
                            deck = Some(Deck::new(
                                decoder,
                                position,
                                generation,
                                TrackStamp {
                                    request,
                                    duration: info.duration_ns.unwrap_or(VOID),
                                    codec: info.codec,
                                    bitrate_kbps: bitrate,
                                    sample_rate_hz: info.sample_rate,
                                    normalization_gain: track_norm_gain,
                                },
                            ));
                            clock.playing.store(play, Ordering::Release);
                            Ok(info)
                        });
                    match result {
                        Ok(info) => publish(Event::Loaded { request, info }),
                        Err(message) => {
                            clock.duration.store(VOID, Ordering::Release);
                            clock.io_buffering.store(false, Ordering::Release);
                            publish(Event::Failed { request, message });
                        }
                    }
                }
                Command::Prepare {
                    request,
                    from,
                    source,
                    fade_ms,
                    cancel,
                } => {
                    if let Some(current) = &deck
                        && current.track.request == from
                        && !current.done
                        && standby.as_ref().is_none_or(|next| next.deck.frames == 0)
                    {
                        let bg_buffering = Arc::new(AtomicBool::new(false));
                        match open_input(&source, bg_buffering, cancel) {
                            Ok((decoder, info)) => {
                                let outgoing = (current.track.duration != VOID)
                                    .then_some(current.track.duration / 1_000_000);
                                let limited = crossfade_duration_ms(fade_ms, outgoing)
                                    .min(info.duration_ns.map_or(VOID, |ns| ns / 3_000_000));
                                let track_norm_gain = match &source {
                                    MediaInput::Url(stream) => {
                                        youtube_normalization_gain(stream.loudness_db_x100)
                                    }
                                    MediaInput::File(_) => 1.0,
                                };
                                let track = TrackStamp {
                                    request,
                                    duration: info.duration_ns.unwrap_or(VOID),
                                    codec: info.codec,
                                    bitrate_kbps: info.bitrate_kbps.unwrap_or(0),
                                    sample_rate_hz: info.sample_rate,
                                    normalization_gain: track_norm_gain,
                                };
                                standby = Some(Upcoming {
                                    deck: Deck::new(decoder, 0, current.generation, track),
                                    fade_ns: limited.saturating_mul(1_000_000),
                                });
                                publish(Event::Prepared { request, info });
                            }
                            Err(message) => publish(Event::Failed { request, message }),
                        }
                    } else {
                        publish(Event::Failed {
                            request,
                            message: "The active track already changed".into(),
                        });
                    }
                }
                Command::Seek {
                    request,
                    position_ns,
                } => {
                    if let Some(deck) = &mut deck
                        && deck.track.request == request
                    {
                        let position = position_ns.min(deck.track.duration);
                        match deck.decoder.seek(position) {
                            Ok(actual) => {
                                let generation = clock.restart(actual, request);
                                deck.reset(actual, generation);
                                equalizer.clear_history();
                                atmos.reset();
                                if let Some(next) = &mut standby {
                                    if next.deck.frames == 0 || next.deck.decoder.seek(0).is_ok() {
                                        next.deck.reset(0, generation);
                                    } else {
                                        standby = None;
                                    }
                                }
                            }
                            Err(message) => publish(Event::Failed { request, message }),
                        }
                    }
                }
                Command::Stop => {
                    deck = None;
                    standby = None;
                    clock.playing.store(false, Ordering::Release);
                    clock.duration.store(VOID, Ordering::Release);
                    clock.set_fallback_telemetry(AudioCodec::Unknown, 0, 0);
                    clock.restart(0, 0);
                    equalizer.clear_history();
                    atmos.reset();
                }
                Command::Equalizer(value) => gains = value,
                Command::DolbyAtmos(enabled, mode) => {
                    atmos_enabled = enabled;
                    atmos_mode = mode;
                }
                Command::OutputDevice(device_name) => {
                    if preferred_device != device_name {
                        preferred_device = device_name;
                        if output.is_some() {
                            clock.device_lost.store(true, Ordering::Release);
                        }
                    }
                }
                Command::Wake => {}
            }
        }
        if clock.device_lost.swap(false, Ordering::AcqRel) {
            let snapshot = clock.snapshot();
            output = None;
            if let Some(current) = &mut deck {
                let result = open_output(Arc::clone(&clock), preferred_device.as_deref()).and_then(
                    |opened| {
                        let position = snapshot.position_ns;
                        let generation = clock.restart(position, current.track.request);
                        current.reset(position, generation);
                        if let Some(next) = &mut standby {
                            next.deck.generation = generation;
                        }
                        output = Some(opened);
                        Ok(())
                    },
                );
                if let Err(message) = result {
                    deck = None;
                    clock.playing.store(false, Ordering::Release);
                    publish(Event::Failed { request, message });
                }
            }
        }
        if let (Some(output), Some(deck)) = (&mut output, &mut deck) {
            equalizer.update(output.rate, gains);
            atmos.configure(output.rate, atmos_enabled, atmos_mode);
            let frames = output.producer.slots();
            for _ in 0..frames {
                if deck.done {
                    break;
                }
                match next_mixed(deck, &mut standby, output.rate) {
                    Ok(mut frame) => {
                        frame.stereo = frame.stereo.map(|pcm| {
                            let eqed = equalizer.run(pcm);
                            atmos.run(eqed)
                        });
                        if output.producer.push(frame).is_err() {
                            break;
                        }
                    }
                    Err(message) => {
                        deck.done = true;
                        clock.playing.store(false, Ordering::Release);
                        publish(Event::Failed {
                            request: deck.track.request,
                            message,
                        });
                    }
                }
            }
            if !output.started
                && clock.playing.load(Ordering::Acquire)
                && output.producer.slots() < CAPACITY
            {
                match output.stream.play() {
                    Ok(()) => output.started = true,
                    Err(error) => {
                        deck.done = true;
                        clock.playing.store(false, Ordering::Release);
                        publish(Event::Failed {
                            request: deck.track.request,
                            message: error.to_string(),
                        });
                    }
                }
            }
        }
    }
}

fn open_output(clock: Arc<Clock>, preferred_device: Option<&str>) -> Result<Output, String> {
    let host = cpal::default_host();
    let device = preferred_device
        .and_then(|target| {
            host.output_devices().ok().and_then(|mut list| {
                list.find(|dev| dev.name().ok().as_deref() == Some(target))
            })
        })
        .or_else(|| host.default_output_device())
        .ok_or("No default audio device")?;
    let config = device
        .default_output_config()
        .map_err(|err| err.to_string())?;
    let format = config.sample_format();
    let config = config.config();
    let (producer, consumer) = RingBuffer::new(CAPACITY);
    let rate = config.sample_rate.0;
    let stream = match format {
        SampleFormat::F32 => stream::<f32>(&device, &config, consumer, clock),
        SampleFormat::F64 => stream::<f64>(&device, &config, consumer, clock),
        SampleFormat::I16 => stream::<i16>(&device, &config, consumer, clock),
        SampleFormat::U16 => stream::<u16>(&device, &config, consumer, clock),
        SampleFormat::I32 => stream::<i32>(&device, &config, consumer, clock),
        SampleFormat::U32 => stream::<u32>(&device, &config, consumer, clock),
        SampleFormat::I24 => stream::<cpal::I24>(&device, &config, consumer, clock),
        _ => Err(format!("Unsupported output format {format}")),
    }?;
    Ok(Output {
        producer,
        rate,
        stream,
        started: false,
    })
}

fn stream<S: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mut consumer: Consumer<OutputFrame>,
    clock: Arc<Clock>,
) -> Result<cpal::Stream, String> {
    let channels = usize::from(config.channels);
    let rate = config.sample_rate.0;
    let on_error = Arc::clone(&clock);
    let mut gain = 0.0_f32;
    let mut finished_generation = VOID;
    device
        .build_output_stream(
            config,
            move |data: &mut [S], info: &OutputCallbackInfo| {
                let generation = clock.generation.load(Ordering::Acquire);
                let playing = clock.playing.load(Ordering::Acquire);
                let muted = clock.muted.load(Ordering::Relaxed)
                    || clock.stream_muted.load(Ordering::Relaxed);
                let time = info.timestamp();
                let delay = time
                    .playback
                    .duration_since(&time.callback)
                    .unwrap_or_default()
                    .as_nanos() as u64;
                let wall = clock.now().saturating_add(delay);
                let norm_enabled = clock.normalization_enabled.load(Ordering::Relaxed);
                let norm_gain = if norm_enabled {
                    f32::from_bits(clock.normalization_gain.load(Ordering::Relaxed))
                } else {
                    1.0
                };
                let target = if muted {
                    0.0
                } else {
                    perceptual_volume_gain(f32::from_bits(clock.volume.load(Ordering::Relaxed)))
                        * norm_gain
                };
                let mut first = None;
                let mut last = None;
                let same_epoch = clock.published_generation.load(Ordering::Relaxed) == generation;
                let mut track = TrackStamp {
                    request: if same_epoch {
                        clock.anchor_request.load(Ordering::Relaxed)
                    } else {
                        0
                    },
                    duration: clock.anchor_duration.load(Ordering::Relaxed),
                    codec: AudioCodec::from_u8(clock.anchor_codec.load(Ordering::Relaxed)),
                    bitrate_kbps: clock.anchor_bitrate.load(Ordering::Relaxed),
                    sample_rate_hz: clock.anchor_sample_rate.load(Ordering::Relaxed),
                    normalization_gain: f32::from_bits(
                        clock.normalization_gain.load(Ordering::Relaxed),
                    ),
                };
                let mut prior_end = clock.submitted_until.load(Ordering::Relaxed);
                let mut handoff = None;
                let mut ended_at = None;
                let mut underflow = false;
                let mut purge_budget = 1024;
                for (index, frame) in data.chunks_mut(channels).enumerate() {
                    while purge_budget > 0
                        && consumer.peek().is_ok_and(|p| p.generation != generation)
                    {
                        let _ = consumer.pop();
                        purge_budget -= 1;
                    }
                    let mut stereo = [0.0; 2];
                    if playing
                        && finished_generation != generation
                        && consumer.peek().is_ok_and(|p| p.generation == generation)
                    {
                        if let Ok(packet) = consumer.pop() {
                            let audible_at = wall.saturating_add(nanos(index as u64, rate));
                            if track.request != packet.track.request {
                                handoff = Some((track, prior_end, audible_at));
                                track = packet.track;
                                clock.normalization_gain.store(
                                    track.normalization_gain.to_bits(),
                                    Ordering::Relaxed,
                                );
                                first = None;
                            }
                            match packet.stereo {
                                Some(samples) => {
                                    first.get_or_insert((audible_at, packet.position_ns));
                                    prior_end = packet.position_ns.saturating_add(nanos(1, rate));
                                    last = Some(prior_end);
                                    stereo = samples;
                                }
                                None => {
                                    first.get_or_insert((audible_at, packet.position_ns));
                                    last = Some(packet.position_ns);
                                    prior_end = packet.position_ns;
                                    ended_at = Some(audible_at);
                                    finished_generation = generation;
                                }
                            }
                        }
                    } else if playing && finished_generation != generation {
                        underflow = true;
                    }
                    gain += (target - gain) * 0.022;
                    if frame.len() == 1 {
                        frame[0] = S::from_sample((stereo[0] + stereo[1]) * gain * 0.5);
                    } else {
                        for (i, channel) in frame.iter_mut().enumerate() {
                            let value = stereo.get(i).copied().unwrap_or(0.0) * gain;
                            *channel = S::from_sample(value.clamp(-1.0, 1.0));
                        }
                    }
                }
                if underflow {
                    clock.underruns.fetch_add(1, Ordering::Relaxed);
                    clock.buffering.store(true, Ordering::Release);
                } else if first.is_some() {
                    clock.buffering.store(false, Ordering::Release);
                }
                if let (Some((time, pos)), Some(last)) = (first, last) {
                    clock.timeline_revision.fetch_add(1, Ordering::AcqRel);
                    if clock.published_generation.load(Ordering::Relaxed) != generation {
                        clock.end_time.store(VOID, Ordering::Relaxed);
                    }
                    clock.anchor_time.store(time, Ordering::Relaxed);
                    clock.anchor_position.store(pos, Ordering::Relaxed);
                    clock.anchor_request.store(track.request, Ordering::Relaxed);
                    clock
                        .anchor_duration
                        .store(track.duration, Ordering::Relaxed);
                    clock
                        .anchor_codec
                        .store(track.codec as u8, Ordering::Relaxed);
                    clock
                        .anchor_bitrate
                        .store(track.bitrate_kbps, Ordering::Relaxed);
                    clock
                        .anchor_sample_rate
                        .store(track.sample_rate_hz, Ordering::Relaxed);
                    if let Some((old, position, at)) = handoff {
                        clock.previous_request.store(old.request, Ordering::Relaxed);
                        clock
                            .previous_duration
                            .store(old.duration, Ordering::Relaxed);
                        clock.previous_position.store(position, Ordering::Relaxed);
                        clock
                            .previous_codec
                            .store(old.codec as u8, Ordering::Relaxed);
                        clock
                            .previous_bitrate
                            .store(old.bitrate_kbps, Ordering::Relaxed);
                        clock
                            .previous_sample_rate
                            .store(old.sample_rate_hz, Ordering::Relaxed);
                        clock.handoff_time.store(at, Ordering::Relaxed);
                    }
                    clock.submitted_until.store(last, Ordering::Relaxed);
                    clock
                        .published_generation
                        .store(generation, Ordering::Relaxed);
                    if let Some(at) = ended_at {
                        clock.end_time.store(at, Ordering::Relaxed);
                    }
                    clock.timeline_revision.fetch_add(1, Ordering::Release);
                }
            },
            move |_| {
                on_error.device_lost.store(true, Ordering::Release);
            },
            None,
        )
        .map_err(|err| err.to_string())
}

pub fn inspect(path: &Path) -> Result<(TrackInfo, u64), String> {
    let (mut decoder, info) = LocalDecoder::open(path)?;
    let mut frames = 0;
    while decoder.next_frame()?.is_some() {
        frames += 1;
    }
    Ok((info, frames))
}

pub fn inspect_url(source: &StreamSource) -> Result<(TrackInfo, u64), String> {
    let buffering = Arc::new(AtomicBool::new(false));
    let cancel = Arc::new(AtomicBool::new(false));
    let (mut decoder, info) = LocalDecoder::open_url(source, buffering, cancel)?;
    let mut frames = 0;
    while decoder.next_frame()?.is_some() {
        frames += 1;
    }
    Ok((info, frames))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn build_sine_wav(sample_rate: u32, num_frames: usize) -> Vec<u8> {
        let channels = 2u16;
        let bits_per_sample = 16u16;
        let byte_rate = sample_rate * u32::from(channels) * u32::from(bits_per_sample) / 8;
        let block_align = channels * bits_per_sample / 8;
        let data_size = (num_frames * usize::from(block_align)) as u32;
        let riff_size = 36 + data_size;

        let mut wav = Vec::with_capacity(44 + data_size as usize);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&riff_size.to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&channels.to_le_bytes());
        wav.extend_from_slice(&sample_rate.to_le_bytes());
        wav.extend_from_slice(&byte_rate.to_le_bytes());
        wav.extend_from_slice(&block_align.to_le_bytes());
        wav.extend_from_slice(&bits_per_sample.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_size.to_le_bytes());

        for i in 0..num_frames {
            let phase = (i as f32) * std::f32::consts::TAU * 440.0 / (sample_rate as f32);
            let sample = (phase.sin() * 12000.0) as i16;
            wav.extend_from_slice(&sample.to_le_bytes());
            wav.extend_from_slice(&sample.to_le_bytes());
        }
        wav
    }

    #[test]
    fn snapshot_formats_liquid_glass_badge() {
        let opus = Snapshot {
            codec: AudioCodec::Opus,
            bitrate_kbps: 146,
            sample_rate_hz: 48_000,
            ..Default::default()
        };
        assert_eq!(opus.format_badge(), "OPUS 146kbps 48.0kHz");
        assert!((opus.sample_rate_khz() - 48.0).abs() < 0.001);

        let flac = Snapshot {
            codec: AudioCodec::Flac,
            bitrate_kbps: 0,
            sample_rate_hz: 44_100,
            ..Default::default()
        };
        assert_eq!(flac.format_badge(), "FLAC 44.1kHz");
    }

    #[test]
    fn youtube_normalization_gain_attenuates_loud_tracks_and_never_clips() {
        assert_eq!(youtube_normalization_gain(None), 1.0);
        assert_eq!(youtube_normalization_gain(Some(-450)), 1.0);
        let loud = youtube_normalization_gain(Some(600));
        assert!((loud - 0.501_187).abs() < 0.005);
        let very_loud = youtube_normalization_gain(Some(2000));
        assert!((very_loud - 10.0_f32.powf(-14.0 / 20.0)).abs() < 0.002);
    }

    #[test]
    fn perceptual_volume_curve_is_monotonic_and_logarithmic() {
        assert_eq!(perceptual_volume_gain(0.0), 0.0);
        assert_eq!(perceptual_volume_gain(1.0), 1.0);
        let g25 = perceptual_volume_gain(0.25);
        let g50 = perceptual_volume_gain(0.50);
        let g75 = perceptual_volume_gain(0.75);
        assert!(g25 > 0.01 && g25 < 0.06);
        assert!((g50 - 0.10).abs() < 0.01);
        assert!((g75 - 0.316).abs() < 0.02);
        assert!(g25 < g50 && g50 < g75 && g75 < 1.0);
    }

    #[test]
    fn audio_mute_and_volume_controls_update_snapshot() {
        let mut audio = Audio::new(|_| {}).expect("audio init");
        audio.volume(0.65);
        assert!(!audio.is_muted());
        let snap = audio.snapshot();
        assert!((snap.volume - 0.65).abs() < 0.001);
        assert!(!snap.muted);

        assert!(audio.toggle_mute());
        assert!(audio.is_muted());
        assert!(audio.snapshot().muted);

        audio.set_muted(false);
        assert!(!audio.is_muted());
        audio.stop();
        audio.shutdown();
    }

    #[test]
    fn streams_and_seeks_over_ranged_http() {
        let payload = Arc::new(build_sine_wav(48_000, 4800));
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("local addr");
        let server_payload = Arc::clone(&payload);

        let server = thread::spawn(move || {
            for _ in 0..8 {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let mut req_buf = [0u8; 2048];
                let n = stream.read(&mut req_buf).unwrap_or(0);
                if n == 0 {
                    continue;
                }
                let req = String::from_utf8_lossy(&req_buf[..n]);
                let total = server_payload.len();
                let mut range_start = 0usize;
                let mut range_end = total.saturating_sub(1);
                let mut ranged = false;
                for line in req.lines() {
                    if let Some(rest) = line.to_ascii_lowercase().strip_prefix("range: bytes=") {
                        let mut parts = rest.trim().split('-');
                        if let Some(s) = parts.next().and_then(|v| v.parse::<usize>().ok()) {
                            range_start = s;
                            range_end = parts
                                .next()
                                .and_then(|v| v.parse::<usize>().ok())
                                .unwrap_or(total.saturating_sub(1))
                                .min(total.saturating_sub(1));
                            ranged = true;
                        }
                    }
                }
                if ranged && range_start < total {
                    let slice = &server_payload[range_start..=range_end];
                    let header = format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Type: audio/wav\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nConnection: close\r\n\r\n",
                        slice.len(),
                        range_start,
                        range_end,
                        total
                    );
                    let _ = stream.write_all(header.as_bytes());
                    let _ = stream.write_all(slice);
                } else {
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: audio/wav\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        total
                    );
                    let _ = stream.write_all(header.as_bytes());
                    let _ = stream.write_all(&server_payload);
                }
            }
        });

        let source = StreamSource::new(format!("http://{addr}/test.wav"))
            .with_user_agent("YT-ReflectTest/1.0")
            .with_mime_type("audio/wav");

        let (info, frames) = inspect_url(&source).expect("http stream inspect");
        assert_eq!(info.sample_rate, 48_000);
        assert_eq!(info.channels, 2);
        assert_eq!(info.codec, AudioCodec::Pcm);
        assert_eq!(frames, 4800);

        let buffering = Arc::new(AtomicBool::new(false));
        let cancel = Arc::new(AtomicBool::new(false));
        let (mut decoder, _) =
            LocalDecoder::open_url(&source, buffering, cancel).expect("open for seek");
        let actual = decoder.seek(50_000_000).expect("seek to 50ms");
        assert!(actual >= 50_000_000);
        let mut remaining = 0u64;
        while decoder.next_frame().expect("decode").is_some() {
            remaining += 1;
        }
        assert!(remaining > 2000 && remaining <= 2500);

        drop(server);
    }

    #[test]
    #[ignore = "requires a long YouTube video and network access"]
    fn starts_long_youtube_stream() {
        let client = yt_reflect_domain::innertube::InnertubeClient::new().unwrap();
        let id = std::env::var("YT_REFLECT_LONG_VIDEO").unwrap_or_else(|_| "n61ULEU7CO0".into());
        let start = std::time::Instant::now();
        let resolved = client.resolve_audio_stream(&id).unwrap();
        let source = StreamSource::from(&resolved);
        eprintln!(
            "Resolved {:?} ms, {} in {:?}, prefix {} bytes",
            source.duration_ms_hint,
            resolved.mime_type,
            start.elapsed(),
            source.initial_bytes.len()
        );
        assert!(source.duration_ms_hint.unwrap_or_default() >= 3_600_000);
        let (mut decoder, _) = LocalDecoder::open_url(
            &source,
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
        )
        .unwrap();
        assert!(decoder.next_frame().unwrap().is_some());
        eprintln!("First decoded sample in {:?}", start.elapsed());
        for _ in 0..decoder.rate * 5 {
            assert!(decoder.next_frame().unwrap().is_some());
        }
        eprintln!("Five seconds decoded in {:?}", start.elapsed());
    }

    #[test]
    fn streams_and_decodes_live_youtube_audio() {
        let client = yt_reflect_domain::innertube::InnertubeClient::new().expect("innertube client");
        let resolved = client
            .resolve_audio_stream("dQw4w9WgXcQ")
            .expect("resolve live youtube stream");
        let source = StreamSource::from(&resolved);
        let buffering = Arc::new(AtomicBool::new(false));
        let cancel = Arc::new(AtomicBool::new(false));
        let (mut decoder, info) =
            LocalDecoder::open_url(&source, buffering, cancel).expect("open live youtube url");

        assert!(info.sample_rate >= 44_100);
        assert!(info.channels >= 1);
        assert_ne!(info.codec, AudioCodec::Unknown);

        let mut decoded_frames = 0u64;
        let mut peak = 0.0_f32;
        while decoded_frames < 24_000 {
            let Some([l, r]) = decoder.next_frame().expect("decode live frame") else {
                break;
            };
            peak = peak.max(l.abs()).max(r.abs());
            decoded_frames += 1;
        }
        assert_eq!(decoded_frames, 24_000);
        assert!(
            peak > 0.001,
            "expected audible PCM samples from live stream"
        );

        let sought = decoder
            .seek(15_000_000_000)
            .expect("seek live youtube stream");
        assert!(sought >= 14_000_000_000);
        let after_seek = decoder.next_frame().expect("decode after seek");
        assert!(after_seek.is_some());
    }
}
