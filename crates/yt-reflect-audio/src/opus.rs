use opus1::{Channels, OpusDecoder, SampleRate};
use symphonia::core::codecs::CodecParameters;

const OPUS_SAMPLE_RATE: u32 = 48_000;
const MAX_FRAME_SIZE: usize = 5760;

pub struct OpusTrackDecoder {
    decoder: OpusDecoder,
    channels: usize,
    pre_skip: usize,
    skip_remaining: usize,
    output_gain: f32,
    scratch: Vec<f32>,
    frames: Vec<[f32; 2]>,
    next_frame: usize,
}

impl OpusTrackDecoder {
    pub fn new(params: &CodecParameters) -> Result<Self, String> {
        let mut channels = params
            .channels
            .map(|c| c.count())
            .filter(|&c| c == 1 || c == 2)
            .unwrap_or(2);
        let mut pre_skip = params.delay.unwrap_or(0) as usize;
        let mut output_gain = 1.0_f32;

        if let Some(extra) = params.extra_data.as_deref()
            && extra.len() >= 18
            && &extra[..8] == b"OpusHead"
        {
            let head_channels = usize::from(extra[9]);
            if head_channels == 1 || head_channels == 2 {
                channels = head_channels;
            }
            let head_skip = u16::from_le_bytes([extra[10], extra[11]]) as usize;
            if head_skip > 0 {
                pre_skip = head_skip;
            }
            let gain_q8 = i16::from_le_bytes([extra[16], extra[17]]);
            if gain_q8 != 0 {
                output_gain = 10.0_f32.powf(f32::from(gain_q8) / (20.0 * 256.0));
            }
        }

        let layout = if channels == 1 {
            Channels::Mono
        } else {
            Channels::Stereo
        };
        let decoder = OpusDecoder::new(SampleRate::Hz48000, layout)
            .map_err(|err| format!("Opus init failed: {err}"))?;
        let scratch = vec![0.0_f32; MAX_FRAME_SIZE * channels];

        Ok(Self {
            decoder,
            channels,
            pre_skip,
            skip_remaining: pre_skip,
            output_gain,
            scratch,
            frames: Vec::with_capacity(MAX_FRAME_SIZE),
            next_frame: 0,
        })
    }

    pub fn sample_rate(&self) -> u32 {
        OPUS_SAMPLE_RATE
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    pub fn reset(&mut self, apply_pre_skip: bool) {
        self.decoder.reset_state();
        self.frames.clear();
        self.next_frame = 0;
        self.skip_remaining = if apply_pre_skip { self.pre_skip } else { 0 };
    }

    pub fn pop_frame(&mut self) -> Option<[f32; 2]> {
        if self.next_frame < self.frames.len() {
            let frame = self.frames[self.next_frame];
            self.next_frame += 1;
            Some(frame)
        } else {
            None
        }
    }

    pub fn decode_packet(&mut self, data: &[u8]) -> Result<(), String> {
        if data.is_empty() {
            return Ok(());
        }
        let samples_per_channel = self
            .decoder
            .decode(data, MAX_FRAME_SIZE, &mut self.scratch)
            .map_err(|err| format!("Opus decode error: {err}"))?;
        self.frames.clear();
        self.next_frame = 0;
        let gain = self.output_gain;
        let skip = self.skip_remaining.min(samples_per_channel);
        self.skip_remaining -= skip;
        if self.channels == 1 {
            for &sample in &self.scratch[skip..samples_per_channel] {
                let s = (sample * gain).clamp(-1.0, 1.0);
                self.frames.push([s, s]);
            }
        } else {
            let start = skip * 2;
            let end = samples_per_channel * 2;
            for pair in self.scratch[start..end].as_chunks::<2>().0 {
                self.frames.push([
                    (pair[0] * gain).clamp(-1.0, 1.0),
                    (pair[1] * gain).clamp(-1.0, 1.0),
                ]);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opus_decoder_initializes_from_opus_head() {
        let mut head = Vec::new();
        head.extend_from_slice(b"OpusHead");
        head.push(1);
        head.push(2);
        head.extend_from_slice(&312u16.to_le_bytes());
        head.extend_from_slice(&48000u32.to_le_bytes());
        head.extend_from_slice(&0i16.to_le_bytes());
        head.push(0);

        let mut params = CodecParameters::new();
        params.extra_data = Some(head.into_boxed_slice());

        let decoder = OpusTrackDecoder::new(&params).expect("opus init");
        assert_eq!(decoder.sample_rate(), 48_000);
        assert_eq!(decoder.channels(), 2);
    }
}
