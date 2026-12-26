use std::fs::File;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32};

use symphonia::core::audio::{Channels, SampleBuffer};
use symphonia::core::codecs::{
    CODEC_TYPE_AAC, CODEC_TYPE_ADPCM_G722, CODEC_TYPE_ADPCM_G726, CODEC_TYPE_ADPCM_IMA_QT,
    CODEC_TYPE_ADPCM_IMA_WAV, CODEC_TYPE_ADPCM_MS, CODEC_TYPE_ALAC, CODEC_TYPE_FLAC,
    CODEC_TYPE_MP1, CODEC_TYPE_MP2, CODEC_TYPE_MP3, CODEC_TYPE_NULL, CODEC_TYPE_OPUS,
    CODEC_TYPE_PCM_ALAW, CODEC_TYPE_PCM_F32BE, CODEC_TYPE_PCM_F32LE, CODEC_TYPE_PCM_F64BE,
    CODEC_TYPE_PCM_F64LE, CODEC_TYPE_PCM_MULAW, CODEC_TYPE_PCM_S8, CODEC_TYPE_PCM_S16BE,
    CODEC_TYPE_PCM_S16LE, CODEC_TYPE_PCM_S24BE, CODEC_TYPE_PCM_S24LE, CODEC_TYPE_PCM_S32BE,
    CODEC_TYPE_PCM_S32LE, CODEC_TYPE_PCM_U8, CODEC_TYPE_PCM_U16BE, CODEC_TYPE_PCM_U16LE,
    CODEC_TYPE_PCM_U24BE, CODEC_TYPE_PCM_U24LE, CODEC_TYPE_PCM_U32BE, CODEC_TYPE_PCM_U32LE,
    CODEC_TYPE_VORBIS, CodecType, Decoder, DecoderOptions,
};
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::{MediaSource, MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::{MetadataOptions, MetadataRevision, StandardTagKey};
use symphonia::core::probe::Hint;
use symphonia::core::units::{Time, TimeBase};

use crate::opus::OpusTrackDecoder;
use crate::stream::{HttpMediaSource, StreamSource};

const SECOND: u64 = 1_000_000_000;
const MAX_ARTWORK: usize = 4 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum AudioCodec {
    #[default]
    Unknown = 0,
    Opus = 1,
    Aac = 2,
    Flac = 3,
    Alac = 4,
    Mp3 = 5,
    Vorbis = 6,
    Pcm = 7,
}

impl AudioCodec {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "",
            Self::Opus => "OPUS",
            Self::Aac => "AAC",
            Self::Flac => "FLAC",
            Self::Alac => "ALAC",
            Self::Mp3 => "MP3",
            Self::Vorbis => "VORBIS",
            Self::Pcm => "PCM",
        }
    }

    pub fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::Opus,
            2 => Self::Aac,
            3 => Self::Flac,
            4 => Self::Alac,
            5 => Self::Mp3,
            6 => Self::Vorbis,
            7 => Self::Pcm,
            _ => Self::Unknown,
        }
    }

    pub fn from_name(name: &str) -> Self {
        let upper = name.trim().to_ascii_uppercase();
        if upper.contains("OPUS") {
            Self::Opus
        } else if upper.contains("AAC") || upper.contains("MP4A") || upper.contains("M4A") {
            Self::Aac
        } else if upper.contains("FLAC") {
            Self::Flac
        } else if upper.contains("ALAC") {
            Self::Alac
        } else if upper.contains("MP3") || upper.contains("MPEG") {
            Self::Mp3
        } else if upper.contains("VORBIS") {
            Self::Vorbis
        } else if upper.contains("PCM") || upper.contains("WAV") || upper.contains("AIFF") {
            Self::Pcm
        } else {
            Self::Unknown
        }
    }

    pub fn from_codec_type(codec: CodecType) -> Self {
        match codec {
            CODEC_TYPE_OPUS => Self::Opus,
            CODEC_TYPE_AAC => Self::Aac,
            CODEC_TYPE_FLAC => Self::Flac,
            CODEC_TYPE_ALAC => Self::Alac,
            CODEC_TYPE_MP1 | CODEC_TYPE_MP2 | CODEC_TYPE_MP3 => Self::Mp3,
            CODEC_TYPE_VORBIS => Self::Vorbis,
            CODEC_TYPE_PCM_S32LE
            | CODEC_TYPE_PCM_S32BE
            | CODEC_TYPE_PCM_S24LE
            | CODEC_TYPE_PCM_S24BE
            | CODEC_TYPE_PCM_S16LE
            | CODEC_TYPE_PCM_S16BE
            | CODEC_TYPE_PCM_S8
            | CODEC_TYPE_PCM_U32LE
            | CODEC_TYPE_PCM_U32BE
            | CODEC_TYPE_PCM_U24LE
            | CODEC_TYPE_PCM_U24BE
            | CODEC_TYPE_PCM_U16LE
            | CODEC_TYPE_PCM_U16BE
            | CODEC_TYPE_PCM_U8
            | CODEC_TYPE_PCM_F32LE
            | CODEC_TYPE_PCM_F32BE
            | CODEC_TYPE_PCM_F64LE
            | CODEC_TYPE_PCM_F64BE
            | CODEC_TYPE_PCM_ALAW
            | CODEC_TYPE_PCM_MULAW
            | CODEC_TYPE_ADPCM_G722
            | CODEC_TYPE_ADPCM_G726
            | CODEC_TYPE_ADPCM_MS
            | CODEC_TYPE_ADPCM_IMA_WAV
            | CODEC_TYPE_ADPCM_IMA_QT => Self::Pcm,
            _ => Self::Unknown,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct TrackInfo {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_ns: Option<u64>,
    pub artwork: Option<Box<[u8]>>,
    pub sample_rate: u32,
    pub channels: usize,
    pub codec: AudioCodec,
    pub bitrate_kbps: Option<u32>,
    pub bit_depth: Option<u32>,
}

enum PacketDecoder {
    Symphonia(Box<dyn Decoder>),
    Opus(Box<OpusTrackDecoder>),
}

pub struct LocalDecoder {
    format: Box<dyn FormatReader>,
    decoder: PacketDecoder,
    track_id: u32,
    time_base: Option<TimeBase>,
    samples: Option<SampleBuffer<f32>>,
    next_index: usize,
    channel_weights: Vec<[f32; 2]>,
    pub rate: u32,
}

impl LocalDecoder {
    pub fn open(path: &Path) -> Result<(Self, TrackInfo), String> {
        let file = File::open(path).map_err(|err| err.to_string())?;
        let byte_len = file.metadata().ok().map(|m| m.len());
        let mut hint = Hint::new();
        if let Some(extension) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(extension);
        }
        Self::open_media_source(Box::new(file), hint, byte_len, None, None, None, None, None)
    }

    pub fn open_url(
        source: &StreamSource,
        buffering: Arc<AtomicBool>,
        cancelled: Arc<AtomicBool>,
        buffered: Arc<AtomicU32>,
    ) -> Result<(Self, TrackInfo), String> {
        let http = HttpMediaSource::open(
            source,
            Arc::clone(&buffering),
            Arc::clone(&cancelled),
            Arc::clone(&buffered),
        )?;
        let byte_len = http.byte_len().or(source.content_length_hint);
        let mut hint = Hint::new();
        let guessed_ext = source.guessed_extension();
        let is_mp4 = matches!(guessed_ext, Some("m4a" | "mp4" | "mov"))
            || http
                .content_type()
                .is_some_and(|ct| ct.to_ascii_lowercase().contains("mp4"));
        if let Some(ext) = guessed_ext {
            hint.with_extension(ext);
        } else if let Some(ct) = http.content_type() {
            hint.mime_type(&ct);
        }
        let codec_hint = source
            .codec_hint
            .as_deref()
            .map(AudioCodec::from_name)
            .filter(|&c| c != AudioCodec::Unknown);
        let duration_ns_hint = source
            .duration_ms_hint
            .filter(|&ms| ms > 0)
            .map(|ms| ms.saturating_mul(1_000_000));
        if is_mp4 {
            let seekable_flag = http.seekable_flag();
            http.set_seekable(false);
            match Self::open_media_source(
                Box::new(http),
                hint.clone(),
                byte_len,
                codec_hint,
                source.bitrate_kbps_hint,
                source.sample_rate_hz_hint,
                duration_ns_hint,
                Some(seekable_flag),
            ) {
                Ok(opened) => return Ok(opened),
                Err(_) => {
                    let retry_http = HttpMediaSource::open(source, buffering, cancelled, buffered)?;
                    return Self::open_media_source(
                        Box::new(retry_http),
                        hint,
                        byte_len,
                        codec_hint,
                        source.bitrate_kbps_hint,
                        source.sample_rate_hz_hint,
                        duration_ns_hint,
                        None,
                    );
                }
            }
        }
        Self::open_media_source(
            Box::new(http),
            hint,
            byte_len,
            codec_hint,
            source.bitrate_kbps_hint,
            source.sample_rate_hz_hint,
            duration_ns_hint,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn open_media_source(
        media: Box<dyn MediaSource>,
        hint: Hint,
        byte_len: Option<u64>,
        codec_hint: Option<AudioCodec>,
        bitrate_hint: Option<u32>,
        sample_rate_hint: Option<u32>,
        duration_ns_hint: Option<u64>,
        seekable_after_probe: Option<Arc<AtomicBool>>,
    ) -> Result<(Self, TrackInfo), String> {
        let stream = MediaSourceStream::new(media, MediaSourceStreamOptions::default());
        let mut probed = symphonia::default::get_probe()
            .format(
                &hint,
                stream,
                &FormatOptions {
                    enable_gapless: true,
                    ..Default::default()
                },
                &MetadataOptions::default(),
            )
            .map_err(|err| err.to_string())?;
        if let Some(flag) = seekable_after_probe {
            flag.store(true, std::sync::atomic::Ordering::Release);
        }
        let mut format = probed.format;
        let track = format
            .default_track()
            .filter(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .or_else(|| {
                format
                    .tracks()
                    .iter()
                    .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            })
            .ok_or("No supported audio track")?;
        let (track_id, params) = (track.id, track.codec_params.clone());
        let time_base = params.time_base;

        let (decoder, rate, channels) = if params.codec == CODEC_TYPE_OPUS {
            let opus = OpusTrackDecoder::new(&params)?;
            let rate = opus.sample_rate();
            let channels = opus.channels();
            (PacketDecoder::Opus(Box::new(opus)), rate, channels)
        } else {
            let rate = params
                .sample_rate
                .filter(|&r| r != 0)
                .or(sample_rate_hint.filter(|&r| r != 0))
                .ok_or("Missing sample rate")?;
            let channels = params.channels.map(Channels::count).unwrap_or(2);
            let sym = symphonia::default::get_codecs()
                .make(&params, &DecoderOptions::default())
                .map_err(|err| err.to_string())?;
            (PacketDecoder::Symphonia(sym), rate, channels)
        };

        let duration_ns = duration_ns_hint.or_else(|| {
            params
                .n_frames
                .filter(|&n| n > 0)
                .map(|frame_count| {
                    if let Some(tb) = time_base {
                        let t = tb.calc_time(frame_count);
                        t.seconds
                            .saturating_mul(SECOND)
                            .saturating_add((t.frac * SECOND as f64) as u64)
                    } else {
                        nanos(frame_count, rate)
                    }
                })
                .filter(|&duration| duration > 0)
        });

        let mut codec = AudioCodec::from_codec_type(params.codec);
        if codec == AudioCodec::Unknown
            && let Some(hinted) = codec_hint
        {
            codec = hinted;
        }

        let bitrate_kbps = bitrate_hint.filter(|&b| b > 0).or_else(|| {
            let bytes = byte_len?;
            let dur_ns = duration_ns?;
            if dur_ns == 0 {
                return None;
            }
            let bits = (bytes as u128).saturating_mul(8);
            let kbps = (bits.saturating_mul(1_000_000) / (dur_ns as u128)) as u32;
            (kbps > 0).then_some(kbps)
        });

        let mut info = TrackInfo {
            duration_ns,
            sample_rate: rate,
            channels,
            codec,
            bitrate_kbps,
            bit_depth: params.bits_per_sample,
            ..Default::default()
        };
        if let Some(mut metadata) = probed.metadata.get()
            && let Some(metadata) = metadata.skip_to_latest()
        {
            apply_metadata(&mut info, metadata);
        }
        if let Some(metadata) = format.metadata().skip_to_latest() {
            apply_metadata(&mut info, metadata);
        }
        Ok((
            Self {
                format,
                decoder,
                track_id,
                time_base,
                samples: None,
                next_index: 0,
                channel_weights: Vec::new(),
                rate,
            },
            info,
        ))
    }

    pub fn seek(&mut self, position_ns: u64) -> Result<u64, String> {
        let seconds = position_ns / SECOND;
        let fraction = (position_ns % SECOND) as f64 / SECOND as f64;
        let time = Time::new(seconds, fraction);
        let seek = self
            .format
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time,
                    track_id: Some(self.track_id),
                },
            )
            .or_else(|_| {
                self.format.seek(
                    SeekMode::Coarse,
                    SeekTo::Time {
                        time,
                        track_id: Some(self.track_id),
                    },
                )
            })
            .map_err(|err| err.to_string())?;
        match &mut self.decoder {
            PacketDecoder::Symphonia(dec) => dec.reset(),
            PacketDecoder::Opus(opus) => opus.reset(position_ns == 0),
        }
        self.samples = None;
        self.next_index = 0;
        let actual = self.time_base.map_or_else(
            || nanos(seek.actual_ts, self.rate),
            |base| {
                let time = base.calc_time(seek.actual_ts);
                time.seconds
                    .saturating_mul(SECOND)
                    .saturating_add((time.frac * SECOND as f64) as u64)
            },
        );
        let discard = ((position_ns.saturating_sub(actual) as u128) * self.rate as u128)
            .div_ceil(SECOND as u128)
            .min((self.rate as u128).saturating_mul(10)) as u64;
        for _ in 0..discard {
            if self.next_frame()?.is_none() {
                break;
            }
        }
        Ok(actual.max(position_ns))
    }

    pub fn next_frame(&mut self) -> Result<Option<[f32; 2]>, String> {
        loop {
            match &mut self.decoder {
                PacketDecoder::Opus(opus) => {
                    if let Some(frame) = opus.pop_frame() {
                        return Ok(Some(frame));
                    }
                }
                PacketDecoder::Symphonia(_) => {
                    if let Some(samples) = &self.samples {
                        let channels = self.channel_weights.len();
                        if channels > 0
                            && let Some(frame) = samples
                                .samples()
                                .get(self.next_index..self.next_index.saturating_add(channels))
                        {
                            self.next_index += channels;
                            let mixed = frame
                                .iter()
                                .zip(&self.channel_weights)
                                .fold([0.0; 2], |s, (&v, w)| [s[0] + v * w[0], s[1] + v * w[1]]);
                            return Ok(Some(mixed));
                        }
                    }
                }
            }
            let packet = match self.format.next_packet() {
                Ok(packet) => packet,
                Err(Error::IoError(err)) if err.kind() == std::io::ErrorKind::UnexpectedEof => {
                    return Ok(None);
                }
                Err(err) => return Err(err.to_string()),
            };
            if packet.track_id() != self.track_id {
                continue;
            }
            match &mut self.decoder {
                PacketDecoder::Opus(opus) => {
                    if opus.decode_packet(packet.buf()).is_err() {
                        continue;
                    }
                }
                PacketDecoder::Symphonia(dec) => {
                    let decoded = match dec.decode(&packet) {
                        Ok(decoded) => decoded,
                        Err(Error::DecodeError(_)) => continue,
                        Err(err) => return Err(err.to_string()),
                    };
                    let spec = *decoded.spec();
                    let len = decoded.capacity() * spec.channels.count();
                    let previous_channels = self.channel_weights.len();
                    if previous_channels != spec.channels.count() || self.samples.is_none() {
                        self.channel_weights = channel_weights(spec.channels);
                    }
                    let buffer = self
                        .samples
                        .get_or_insert_with(|| SampleBuffer::new(decoded.capacity() as u64, spec));
                    if buffer.capacity() < len || previous_channels != spec.channels.count() {
                        *buffer = SampleBuffer::new(decoded.capacity() as u64, spec);
                    }
                    buffer.copy_interleaved_ref(decoded);
                    self.next_index = 0;
                }
            }
        }
    }
}

fn channel_weights(channels: Channels) -> Vec<[f32; 2]> {
    if channels.count() == 1 {
        return vec![[1.0, 1.0]];
    }
    let mut weights = Vec::with_capacity(channels.count());
    for channel in channels.iter() {
        let weight = match channel {
            Channels::FRONT_LEFT => [1.0, 0.0],
            Channels::FRONT_RIGHT => [0.0, 1.0],
            Channels::REAR_LEFT | Channels::SIDE_LEFT | Channels::FRONT_LEFT_CENTRE => [0.707, 0.0],
            Channels::REAR_RIGHT | Channels::SIDE_RIGHT | Channels::FRONT_RIGHT_CENTRE => {
                [0.0, 0.707]
            }
            Channels::LFE1 | Channels::LFE2 => [0.0, 0.0],
            _ => [0.707, 0.707],
        };
        weights.push(weight);
    }
    let normalization = weights
        .iter()
        .fold([0.0f32; 2], |s, w| [s[0] + w[0], s[1] + w[1]]);
    for w in &mut weights {
        w[0] /= normalization[0].max(1.0);
        w[1] /= normalization[1].max(1.0);
    }
    weights
}

pub fn nanos(frames: u64, rate: u32) -> u64 {
    ((frames as u128) * SECOND as u128 / rate as u128).min(u64::MAX as u128) as u64
}

fn apply_metadata(info: &mut TrackInfo, revision: &MetadataRevision) {
    for tag in revision.tags() {
        let slot = match tag.std_key {
            Some(StandardTagKey::TrackTitle) => &mut info.title,
            Some(StandardTagKey::Artist) => &mut info.artist,
            Some(StandardTagKey::Album) => &mut info.album,
            _ => continue,
        };
        let text: String = tag.value.to_string().chars().take(512).collect();
        if !text.trim().is_empty() {
            *slot = Some(text);
        }
    }
    if info.artwork.is_none() {
        info.artwork = revision
            .visuals()
            .iter()
            .find(|visual| visual.data.len() <= MAX_ARTWORK)
            .map(|visual| visual.data.clone());
    }
}
