use jocforge_domain::spatial::bed_source_points::{BedSourcePoint, selected_bed_source_points};
use yt_reflect_domain::equalizer::DolbyAtmosMode;

#[derive(Clone, Copy)]
struct ModeTuning {
    lfe: f32,
    front_direct: f32,
    front_width: f32,
    center_vocal: f32,
    side_diff: f32,
    side_width: f32,
    rear_diff: f32,
    height_air: f32,
    height_diff: f32,
    warm_blend: f32,
    output_trim: f32,
}

impl ModeTuning {
    fn for_mode(mode: DolbyAtmosMode) -> Self {
        match mode {
            DolbyAtmosMode::Dynamic => Self {
                lfe: 0.24,
                front_direct: 0.72,
                front_width: 0.16,
                center_vocal: 0.36,
                side_diff: 0.34,
                side_width: 0.20,
                rear_diff: 0.22,
                height_air: 0.30,
                height_diff: 0.14,
                warm_blend: 0.10,
                output_trim: 0.84,
            },
            DolbyAtmosMode::MusicBalanced => Self {
                lfe: 0.18,
                front_direct: 0.78,
                front_width: 0.12,
                center_vocal: 0.26,
                side_diff: 0.26,
                side_width: 0.14,
                rear_diff: 0.16,
                height_air: 0.24,
                height_diff: 0.10,
                warm_blend: 0.08,
                output_trim: 0.86,
            },
            DolbyAtmosMode::MusicWarm => Self {
                lfe: 0.34,
                front_direct: 0.74,
                front_width: 0.14,
                center_vocal: 0.28,
                side_diff: 0.28,
                side_width: 0.14,
                rear_diff: 0.18,
                height_air: 0.12,
                height_diff: 0.08,
                warm_blend: 0.26,
                output_trim: 0.83,
            },
            DolbyAtmosMode::MusicDetailed => Self {
                lfe: 0.16,
                front_direct: 0.74,
                front_width: 0.20,
                center_vocal: 0.32,
                side_diff: 0.32,
                side_width: 0.22,
                rear_diff: 0.20,
                height_air: 0.42,
                height_diff: 0.18,
                warm_blend: 0.03,
                output_trim: 0.84,
            },
            DolbyAtmosMode::Movie => Self {
                lfe: 0.36,
                front_direct: 0.68,
                front_width: 0.22,
                center_vocal: 0.44,
                side_diff: 0.42,
                side_width: 0.24,
                rear_diff: 0.30,
                height_air: 0.34,
                height_diff: 0.18,
                warm_blend: 0.12,
                output_trim: 0.80,
            },
            DolbyAtmosMode::Game => Self {
                lfe: 0.24,
                front_direct: 0.70,
                front_width: 0.26,
                center_vocal: 0.30,
                side_diff: 0.38,
                side_width: 0.28,
                rear_diff: 0.26,
                height_air: 0.40,
                height_diff: 0.20,
                warm_blend: 0.04,
                output_trim: 0.82,
            },
            DolbyAtmosMode::Voice => Self {
                lfe: 0.06,
                front_direct: 0.76,
                front_width: 0.06,
                center_vocal: 0.56,
                side_diff: 0.14,
                side_width: 0.06,
                rear_diff: 0.08,
                height_air: 0.16,
                height_diff: 0.04,
                warm_blend: 0.14,
                output_trim: 0.86,
            },
        }
    }
}

#[derive(Clone, Copy)]
struct OnePole {
    a: f32,
    z: f32,
}

impl OnePole {
    fn new(rate: u32, cutoff_hz: f32) -> Self {
        let fs = rate.max(8_000) as f32;
        let fc = cutoff_hz.clamp(20.0, fs * 0.45);
        let a = 1.0 - (-std::f32::consts::TAU * fc / fs).exp();
        Self { a, z: 0.0 }
    }

    fn lowpass(&mut self, x: f32) -> f32 {
        self.z += self.a * (x - self.z);
        self.z
    }

    fn clear(&mut self) {
        self.z = 0.0;
    }
}

struct DelayLine {
    buf: Vec<f32>,
    write: usize,
}

impl DelayLine {
    fn new(max_samples: usize) -> Self {
        Self {
            buf: vec![0.0; max_samples.max(4)],
            write: 0,
        }
    }

    fn push_read(&mut self, input: f32, delay_samples: usize) -> f32 {
        let len = self.buf.len();
        let d = delay_samples.min(len - 1);
        let read_idx = (self.write + len - d) % len;
        let out = self.buf[read_idx];
        self.buf[self.write] = input;
        self.write = (self.write + 1) % len;
        out
    }

    fn clear(&mut self) {
        self.buf.fill(0.0);
        self.write = 0;
    }
}

struct AllPass {
    delay: DelayLine,
    samples: usize,
    gain: f32,
}

impl AllPass {
    fn new(samples: usize, gain: f32) -> Self {
        Self {
            delay: DelayLine::new(samples + 2),
            samples: samples.max(1),
            gain,
        }
    }

    fn run(&mut self, input: f32) -> f32 {
        let delayed = self.delay.buf[(self.delay.write + self.delay.buf.len() - self.samples) % self.delay.buf.len()];
        let v = input + delayed * self.gain;
        let _ = self.delay.push_read(v, self.samples);
        delayed - v * self.gain
    }

    fn clear(&mut self) {
        self.delay.clear();
    }
}

#[derive(Clone, Copy)]
struct BedProjection {
    bed_id: u8,
    pan_l: f32,
    pan_r: f32,
    itd_l_samples: usize,
    itd_r_samples: usize,
    elevation: f32,
    depth: f32,
}

impl BedProjection {
    fn from_point(point: BedSourcePoint, rate: u32) -> Self {
        let [xw, yw, zw] = point.xyz_words();
        let x = f32::from_bits(xw).clamp(0.0, 1.0);
        let y = f32::from_bits(yw).clamp(0.0, 1.0);
        let z = f32::from_bits(zw).clamp(0.0, 1.0);

        let azimuth = (x - 0.5) * 2.0;
        let angle = (x * std::f32::consts::FRAC_PI_2).clamp(0.0, std::f32::consts::FRAC_PI_2);
        let pan_l = angle.cos();
        let pan_r = angle.sin();

        let max_itd = (0.000_55 * rate as f32).round() as usize;
        let itd_offset = (azimuth.abs() * max_itd as f32).round() as usize;
        let (itd_l_samples, itd_r_samples) = if azimuth < 0.0 {
            (0, itd_offset)
        } else {
            (itd_offset, 0)
        };

        Self {
            bed_id: point.bed_id(),
            pan_l,
            pan_r,
            itd_l_samples,
            itd_r_samples,
            elevation: z,
            depth: y,
        }
    }
}

pub struct DolbyAtmosEngine {
    rate: u32,
    enabled: bool,
    mode: DolbyAtmosMode,
    mix: f32,
    mix_step: f32,
    beds: [BedProjection; 9],
    bed_delays_l: [DelayLine; 9],
    bed_delays_r: [DelayLine; 9],
    lfe_lp: OnePole,
    vocal_hp: OnePole,
    vocal_lp: OnePole,
    height_hp_l: OnePole,
    height_hp_r: OnePole,
    presence_lp_l: OnePole,
    presence_lp_r: OnePole,
    diff_l: [AllPass; 2],
    diff_r: [AllPass; 2],
}

impl Default for DolbyAtmosEngine {
    fn default() -> Self {
        let mut engine = Self {
            rate: 0,
            enabled: false,
            mode: DolbyAtmosMode::Dynamic,
            mix: 0.0,
            mix_step: 1.0 / 960.0,
            beds: build_beds(48_000),
            bed_delays_l: std::array::from_fn(|_| DelayLine::new(64)),
            bed_delays_r: std::array::from_fn(|_| DelayLine::new(64)),
            lfe_lp: OnePole::new(48_000, 95.0),
            vocal_hp: OnePole::new(48_000, 260.0),
            vocal_lp: OnePole::new(48_000, 3_600.0),
            height_hp_l: OnePole::new(48_000, 4_200.0),
            height_hp_r: OnePole::new(48_000, 4_200.0),
            presence_lp_l: OnePole::new(48_000, 8_500.0),
            presence_lp_r: OnePole::new(48_000, 8_500.0),
            diff_l: [AllPass::new(149, 0.32), AllPass::new(331, 0.24)],
            diff_r: [AllPass::new(173, 0.32), AllPass::new(367, 0.24)],
        };
        engine.configure(48_000, false, DolbyAtmosMode::Dynamic);
        engine
    }
}

fn build_beds(rate: u32) -> [BedProjection; 9] {
    let points = selected_bed_source_points();
    std::array::from_fn(|i| BedProjection::from_point(points[i], rate))
}

impl DolbyAtmosEngine {
    pub fn configure(&mut self, rate: u32, enabled: bool, mode: DolbyAtmosMode) {
        let rate = rate.max(8_000);
        if self.rate != rate {
            self.rate = rate;
            self.beds = build_beds(rate);
            let max_delay = ((0.002 * rate as f32).ceil() as usize).max(64);
            self.bed_delays_l = std::array::from_fn(|_| DelayLine::new(max_delay));
            self.bed_delays_r = std::array::from_fn(|_| DelayLine::new(max_delay));
            self.lfe_lp = OnePole::new(rate, 95.0);
            self.vocal_hp = OnePole::new(rate, 260.0);
            self.vocal_lp = OnePole::new(rate, 3_600.0);
            self.height_hp_l = OnePole::new(rate, 4_200.0);
            self.height_hp_r = OnePole::new(rate, 4_200.0);
            self.presence_lp_l = OnePole::new(rate, 8_500.0);
            self.presence_lp_r = OnePole::new(rate, 8_500.0);
            let scale = rate as f32 / 48_000.0;
            self.diff_l = [
                AllPass::new((149.0 * scale).round() as usize, 0.32),
                AllPass::new((331.0 * scale).round() as usize, 0.24),
            ];
            self.diff_r = [
                AllPass::new((173.0 * scale).round() as usize, 0.32),
                AllPass::new((367.0 * scale).round() as usize, 0.24),
            ];
            self.mix_step = 1.0 / (0.025 * rate as f32).max(1.0);
        }
        self.enabled = enabled;
        self.mode = mode;
    }

    pub fn reset(&mut self) {
        for d in &mut self.bed_delays_l {
            d.clear();
        }
        for d in &mut self.bed_delays_r {
            d.clear();
        }
        self.lfe_lp.clear();
        self.vocal_hp.clear();
        self.vocal_lp.clear();
        self.height_hp_l.clear();
        self.height_hp_r.clear();
        self.presence_lp_l.clear();
        self.presence_lp_r.clear();
        for ap in &mut self.diff_l {
            ap.clear();
        }
        for ap in &mut self.diff_r {
            ap.clear();
        }
    }

    pub fn run(&mut self, input: [f32; 2]) -> [f32; 2] {
        let target = if self.enabled { 1.0 } else { 0.0 };
        if (self.mix - target).abs() <= self.mix_step {
            self.mix = target;
        } else if self.mix < target {
            self.mix += self.mix_step;
        } else {
            self.mix -= self.mix_step;
        }

        if self.mix <= 0.0 && !self.enabled {
            return input;
        }

        let l = input[0];
        let r = input[1];
        let mid = (l + r) * 0.5;
        let side = (l - r) * 0.5;

        let lfe = self.lfe_lp.lowpass(mid);
        let center_band = self.vocal_lp.lowpass(mid - self.vocal_hp.lowpass(mid));
        let air_l = l - self.height_hp_l.lowpass(l);
        let air_r = r - self.height_hp_r.lowpass(r);

        let mut diff_l = side;
        for ap in &mut self.diff_l {
            diff_l = ap.run(diff_l);
        }
        let mut diff_r = -side;
        for ap in &mut self.diff_r {
            diff_r = ap.run(diff_r);
        }

        let tuning = ModeTuning::for_mode(self.mode);

        let mut out_l = lfe * tuning.lfe;
        let mut out_r = lfe * tuning.lfe;

        for (i, bed) in self.beds.iter().enumerate() {
            let bed_signal = match bed.bed_id {
                0 => l * tuning.front_direct + side * tuning.front_width,
                1 => r * tuning.front_direct - side * tuning.front_width,
                2 => center_band * tuning.center_vocal,
                4 => diff_l * tuning.side_diff + side * tuning.side_width,
                5 => diff_r * tuning.side_diff - side * tuning.side_width,
                6 => diff_l * tuning.rear_diff,
                7 => diff_r * tuning.rear_diff,
                8 => air_l * tuning.height_air + diff_l * tuning.height_diff,
                9 => air_r * tuning.height_air + diff_r * tuning.height_diff,
                _ => 0.0,
            };

            let dl = self.bed_delays_l[i].push_read(bed_signal, bed.itd_l_samples);
            let dr = self.bed_delays_r[i].push_read(bed_signal, bed.itd_r_samples);

            let elev_boost = 1.0 + bed.elevation * 0.15;
            let depth_atten = 1.0 - bed.depth * 0.12;
            let weight = elev_boost * depth_atten;

            out_l += dl * bed.pan_l * weight;
            out_r += dr * bed.pan_r * weight;
        }

        let smooth_l = self.presence_lp_l.lowpass(out_l);
        let smooth_r = self.presence_lp_r.lowpass(out_r);
        let dry_w = 1.0 - tuning.warm_blend;
        out_l = (out_l * dry_w + smooth_l * tuning.warm_blend) * tuning.output_trim;
        out_r = (out_r * dry_w + smooth_r * tuning.warm_blend) * tuning.output_trim;

        let wet = [soft_clip(out_l), soft_clip(out_r)];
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

fn soft_clip(x: f32) -> f32 {
    if x.abs() <= 0.92 {
        x
    } else {
        let sign = x.signum();
        let excess = (x.abs() - 0.92) / 0.08;
        sign * (0.92 + 0.08 * excess.tanh())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atmos_engine_uses_jocforge_beds_and_stays_finite() {
        for mode in DolbyAtmosMode::ALL {
            let mut engine = DolbyAtmosEngine::default();
            engine.configure(48_000, true, mode);
            let mut diff_energy = 0.0_f64;
            for i in 0..4800 {
                let t = i as f32 / 48_000.0;
                let l = (t * std::f32::consts::TAU * 440.0).sin() * 0.4;
                let r = (t * std::f32::consts::TAU * 880.0).sin() * 0.4;
                let out = engine.run([l, r]);
                assert!(out[0].is_finite() && out[1].is_finite());
                assert!(out[0].abs() <= 1.0 && out[1].abs() <= 1.0);
                diff_energy += f64::from((out[0] - out[1]).abs());
            }
            assert!(diff_energy > 10.0);
        }
    }

    #[test]
    fn atmos_bypass_is_bit_exact_when_disabled() {
        let mut engine = DolbyAtmosEngine::default();
        engine.configure(48_000, false, DolbyAtmosMode::Dynamic);
        let sample = [0.25, -0.35];
        assert_eq!(engine.run(sample), sample);
    }
}
