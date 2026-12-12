use yt_reflect_domain::equalizer::CENTER_HZ;

#[derive(Clone, Copy)]
struct Filter {
    b: [f64; 3],
    a: [f64; 2],
    z: [[f64; 2]; 2],
}

impl Filter {
    fn peaking(rate: u32, freq: f32, db: f32) -> Self {
        let freq = f64::from(freq.min(rate as f32 * 0.475));
        let (sin, cos) = (std::f64::consts::TAU * freq / f64::from(rate)).sin_cos();
        let alpha = sin / (2.0 * std::f64::consts::FRAC_1_SQRT_2);
        let level = 10.0_f64.powf(f64::from(db) / 40.0);
        let norm = 1.0 + alpha / level;
        Self {
            b: [
                (1.0 + alpha * level) / norm,
                -2.0 * cos / norm,
                (1.0 - alpha * level) / norm,
            ],
            a: [-2.0 * cos / norm, (1.0 - alpha / level) / norm],
            z: [[0.0; 2]; 2],
        }
    }

    fn run(&mut self, samples: &mut [f64; 2]) {
        for (sample, z) in samples.iter_mut().zip(&mut self.z) {
            let input = *sample;
            let output = self.b[0] * input + z[0];
            z[0] = self.b[1] * input - self.a[0] * output + z[1];
            z[1] = self.b[2] * input - self.a[1] * output;
            *sample = output;
        }
    }
}

#[derive(Default)]
pub struct Bank {
    filters: [Option<Filter>; 10],
    gains: [f32; 10],
    rate: u32,
}

impl Bank {
    pub fn update(&mut self, rate: u32, gains: [f32; 10]) {
        if self.rate == rate && self.gains == gains {
            return;
        }
        self.filters = std::array::from_fn(|i| {
            (gains[i] != 0.0 && CENTER_HZ[i] < rate as f32 * 0.49)
                .then(|| Filter::peaking(rate, CENTER_HZ[i], gains[i]))
        });
        self.gains = gains;
        self.rate = rate;
    }

    pub fn clear_history(&mut self) {
        for filter in self.filters.iter_mut().flatten() {
            filter.z = [[0.0; 2]; 2];
        }
    }

    pub fn run(&mut self, frame: [f32; 2]) -> [f32; 2] {
        let mut frame = frame.map(f64::from);
        for filter in self.filters.iter_mut().flatten() {
            filter.run(&mut frame);
        }
        frame.map(|sample| sample as f32)
    }
}

#[derive(Default)]
pub struct Equalizer {
    live: Bank,
    previous: Option<Bank>,
    mix: f32,
    step: f32,
}

impl Equalizer {
    pub fn update(&mut self, rate: u32, gains: [f32; 10]) {
        if self.live.rate == rate && self.live.gains == gains {
            return;
        }
        let mut bank = Bank::default();
        bank.update(rate, gains);
        self.previous = (self.live.rate == rate)
            .then(|| std::mem::replace(&mut self.live, std::mem::take(&mut bank)));
        if self.previous.is_none() {
            self.live = bank;
        }
        self.mix = 0.0;
        self.step = 200.0 / rate as f32;
    }

    pub fn clear_history(&mut self) {
        self.live.clear_history();
        self.previous = None;
    }

    pub fn run(&mut self, in_sample: [f32; 2]) -> [f32; 2] {
        let live = self.live.run(in_sample);
        if let Some(old) = &mut self.previous {
            let old = old.run(in_sample);
            let mixed = [
                old[0] + (live[0] - old[0]) * self.mix,
                old[1] + (live[1] - old[1]) * self.mix,
            ];
            self.mix += self.step;
            if self.mix >= 1.0 {
                self.previous = None;
            }
            mixed
        } else {
            live
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peaking_filter_boosts_center_frequency_and_keeps_channels_independent() {
        let mut equalizer = Equalizer::default();
        let mut gains = [0.0; 10];
        gains[5] = 6.0;
        equalizer.update(48_000, gains);
        let mut peak = 0.0_f32;
        for i in 0..4800 {
            let input = (i as f32 * std::f32::consts::TAU / 48.0).sin() * 0.25;
            let [left, right] = equalizer.run([input, 0.0]);
            assert_eq!(right, 0.0);
            if i > 2400 {
                peak = peak.max(left.abs());
            }
        }
        assert!((peak - 0.25 * 10.0_f32.powf(6.0 / 20.0)).abs() < 0.001);
    }
}
