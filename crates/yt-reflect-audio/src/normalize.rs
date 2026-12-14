#[derive(Clone, Copy)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [[f64; 2]; 2],
}

impl Biquad {
    fn high_shelf(rate: u32, freq_hz: f64, gain_db: f64, q: f64) -> Self {
        let fs = f64::from(rate.max(8_000));
        let f0 = freq_hz.min(fs * 0.45);
        let a_lin = 10.0_f64.powf(gain_db / 40.0);
        let w0 = std::f64::consts::TAU * f0 / fs;
        let (sin_w0, cos_w0) = w0.sin_cos();
        let alpha = sin_w0 / (2.0 * q);
        let two_sqrt_a_alpha = 2.0 * a_lin.sqrt() * alpha;
        let a0 = (a_lin + 1.0) - (a_lin - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let b0 = a_lin * ((a_lin + 1.0) + (a_lin - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = -2.0 * a_lin * ((a_lin - 1.0) + (a_lin + 1.0) * cos_w0);
        let b2 = a_lin * ((a_lin + 1.0) + (a_lin - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a1 = 2.0 * ((a_lin - 1.0) - (a_lin + 1.0) * cos_w0);
        let a2 = (a_lin + 1.0) - (a_lin - 1.0) * cos_w0 - two_sqrt_a_alpha;
        Self {
            b: [b0 / a0, b1 / a0, b2 / a0],
            a: [a1 / a0, a2 / a0],
            z: [[0.0; 2]; 2],
        }
    }

    fn high_pass(rate: u32, freq_hz: f64, q: f64) -> Self {
        let fs = f64::from(rate.max(8_000));
        let f0 = freq_hz.min(fs * 0.45);
        let w0 = std::f64::consts::TAU * f0 / fs;
        let (sin_w0, cos_w0) = w0.sin_cos();
        let alpha = sin_w0 / (2.0 * q);
        let a0 = 1.0 + alpha;
        let b0 = (1.0 + cos_w0) * 0.5;
        let b1 = -(1.0 + cos_w0);
        let b2 = (1.0 + cos_w0) * 0.5;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;
        Self {
            b: [b0 / a0, b1 / a0, b2 / a0],
            a: [a1 / a0, a2 / a0],
            z: [[0.0; 2]; 2],
        }
    }

    fn process(&mut self, samples: [f64; 2]) -> [f64; 2] {
        let mut out = [0.0; 2];
        for (i, (&input, z)) in samples.iter().zip(&mut self.z).enumerate() {
            let y = self.b[0] * input + z[0];
            z[0] = self.b[1] * input - self.a[0] * y + z[1];
            z[1] = self.b[2] * input - self.a[1] * y;
            out[i] = y;
        }
        out
    }

    fn clear(&mut self) {
        self.z = [[0.0; 2]; 2];
    }
}

const TARGET_LUFS: f64 = -14.0;
const GATE_LUFS: f64 = -60.0;
const MIN_GAIN_DB: f64 = -12.0;
const MAX_GAIN_DB: f64 = 9.0;
const CEILING_LINEAR: f32 = 0.891_250_9;

pub struct LoudnessNormalizer {
    rate: u32,
    enabled: bool,
    pre_shelf: Biquad,
    rlb_hp: Biquad,
    mean_square: f64,
    gain_linear: f64,
    mix: f32,
    mix_step: f32,
    energy_alpha: f64,
    attack_alpha: f64,
    release_alpha: f64,
}

impl Default for LoudnessNormalizer {
    fn default() -> Self {
        let mut norm = Self {
            rate: 0,
            enabled: false,
            pre_shelf: Biquad::high_shelf(48_000, 1681.974, 4.0, 0.707_175),
            rlb_hp: Biquad::high_pass(48_000, 38.135, 0.500_327),
            mean_square: 1e-4,
            gain_linear: 1.0,
            mix: 0.0,
            mix_step: 1.0 / 960.0,
            energy_alpha: 0.0001,
            attack_alpha: 0.001,
            release_alpha: 0.00005,
        };
        norm.configure(48_000, false);
        norm
    }
}

impl LoudnessNormalizer {
    pub fn configure(&mut self, rate: u32, enabled: bool) {
        let rate = rate.max(8_000);
        if self.rate != rate {
            self.rate = rate;
            self.pre_shelf = Biquad::high_shelf(rate, 1681.974, 4.0, 0.707_175);
            self.rlb_hp = Biquad::high_pass(rate, 38.135, 0.500_327);
            let fs = f64::from(rate);
            self.energy_alpha = 1.0 - (-1.0 / (0.40 * fs)).exp();
            self.attack_alpha = 1.0 - (-1.0 / (0.045 * fs)).exp();
            self.release_alpha = 1.0 - (-1.0 / (0.65 * fs)).exp();
            self.mix_step = 1.0 / (0.02 * rate as f32).max(1.0);
        }
        self.enabled = enabled;
    }

    pub fn reset(&mut self) {
        self.pre_shelf.clear();
        self.rlb_hp.clear();
        self.mean_square = 1e-4;
        self.gain_linear = 1.0;
    }

    pub fn run(&mut self, input: [f32; 2]) -> [f32; 2] {
        let target_mix = if self.enabled { 1.0 } else { 0.0 };
        if (self.mix - target_mix).abs() <= self.mix_step {
            self.mix = target_mix;
        } else if self.mix < target_mix {
            self.mix += self.mix_step;
        } else {
            self.mix -= self.mix_step;
        }

        if self.mix <= 0.0 && !self.enabled {
            return input;
        }

        let d = [f64::from(input[0]), f64::from(input[1])];
        let k = self.rlb_hp.process(self.pre_shelf.process(d));
        let inst_power = k[0] * k[0] + k[1] * k[1];
        self.mean_square += self.energy_alpha * (inst_power - self.mean_square);

        let lufs = -0.691 + 10.0 * self.mean_square.max(1e-12).log10();
        let target_gain = if lufs > GATE_LUFS {
            let delta_db = (TARGET_LUFS - lufs).clamp(MIN_GAIN_DB, MAX_GAIN_DB);
            10.0_f64.powf(delta_db / 20.0)
        } else {
            self.gain_linear
        };

        let alpha = if target_gain < self.gain_linear {
            self.attack_alpha
        } else {
            self.release_alpha
        };
        self.gain_linear += alpha * (target_gain - self.gain_linear);

        let g = self.gain_linear as f32;
        let wet = [
            soft_limit(input[0] * g),
            soft_limit(input[1] * g),
        ];

        if self.mix >= 1.0 {
            wet
        } else {
            let m = self.mix;
            [
                input[0] + (wet[0] - input[0]) * m,
                input[1] + (wet[1] - input[1]) * m,
            ]
        }
    }
}

fn soft_limit(sample: f32) -> f32 {
    let abs = sample.abs();
    if abs <= CEILING_LINEAR {
        sample
    } else {
        let knee = 1.0 - CEILING_LINEAR;
        let excess = (abs - CEILING_LINEAR) / knee;
        let limited = CEILING_LINEAR + knee * excess.tanh();
        limited.copysign(sample)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measure_rms(samples: &[[f32; 2]]) -> f32 {
        let sum: f64 = samples
            .iter()
            .map(|&[l, r]| f64::from(l) * f64::from(l) + f64::from(r) * f64::from(r))
            .sum();
        ((sum / (samples.len() as f64 * 2.0)).sqrt()) as f32
    }

    #[test]
    fn normalizer_brings_quiet_and_loud_tracks_closer_without_clipping() {
        let rate = 48_000;
        let frames = rate * 2;

        let mut quiet_norm = LoudnessNormalizer::default();
        quiet_norm.configure(rate, true);
        let mut quiet_out = Vec::with_capacity(frames as usize);
        let mut loud_norm = LoudnessNormalizer::default();
        loud_norm.configure(rate, true);
        let mut loud_out = Vec::with_capacity(frames as usize);

        for i in 0..frames {
            let s = (i as f32 * std::f32::consts::TAU * 1000.0 / rate as f32).sin();
            let q = quiet_norm.run([s * 0.08, s * 0.08]);
            let l = loud_norm.run([s * 0.85, s * 0.85]);
            assert!(q[0].abs() <= 1.0 && q[1].abs() <= 1.0);
            assert!(l[0].abs() <= 1.0 && l[1].abs() <= 1.0);
            if i >= rate {
                quiet_out.push(q);
                loud_out.push(l);
            }
        }

        let q_rms = measure_rms(&quiet_out);
        let l_rms = measure_rms(&loud_out);
        assert!(q_rms > 0.10, "quiet track should be boosted: {q_rms}");
        assert!(l_rms < 0.45, "loud track should be attenuated: {l_rms}");
        let ratio = (q_rms / l_rms).max(l_rms / q_rms);
        assert!(ratio < 1.6, "normalized tracks should converge, ratio={ratio}");
    }
}
