//! What the output is playing right now, as the height of a few dozen frequency bands.

use std::f32::consts::PI;
use std::sync::atomic::{AtomicU32, Ordering};

pub const BANDS: usize = 48;
const WINDOW: usize = 2048;
const LOWEST_HZ: f32 = 45.0;
const HIGHEST_HZ: f32 = 14_000.0;

/// The last samples sent to the device. Written by the audio callback, so it never blocks. A torn
/// read only mixes two moments a few milliseconds apart, which nobody can see in a visualizer.
pub(crate) struct Scope {
    samples: Box<[AtomicU32]>,
    next: AtomicU32,
    rate: AtomicU32,
}

impl Scope {
    pub fn new() -> Self {
        Self {
            samples: (0..WINDOW).map(|_| AtomicU32::new(0)).collect(),
            next: AtomicU32::new(0),
            rate: AtomicU32::new(48_000),
        }
    }

    pub fn set_rate(&self, rate: u32) {
        self.rate.store(rate, Ordering::Relaxed);
    }

    pub fn push(&self, sample: f32) {
        let at = self.next.fetch_add(1, Ordering::Relaxed) as usize % WINDOW;
        self.samples[at].store(sample.to_bits(), Ordering::Relaxed);
    }

    pub fn bands(&self) -> [f32; BANDS] {
        let start = self.next.load(Ordering::Relaxed) as usize;
        let samples: Vec<f32> = (0..WINDOW)
            .map(|i| f32::from_bits(self.samples[(start + i) % WINDOW].load(Ordering::Relaxed)))
            .collect();
        bands(&samples, self.rate.load(Ordering::Relaxed) as f32)
    }
}

fn bands(samples: &[f32], rate: f32) -> [f32; BANDS] {
    let len = samples.len();
    let mut re: Vec<f32> = samples
        .iter()
        .enumerate()
        .map(|(i, sample)| sample * (0.5 - 0.5 * (2.0 * PI * i as f32 / len as f32).cos()))
        .collect();
    let mut im = vec![0.0; len];
    fft(&mut re, &mut im);

    let bin_hz = rate / len as f32;
    let edge = |band: usize| {
        LOWEST_HZ * (HIGHEST_HZ / LOWEST_HZ).powf(band as f32 / BANDS as f32) / bin_hz
    };
    std::array::from_fn(|band| {
        let first = (edge(band) as usize).clamp(1, len / 2 - 1);
        let last = (edge(band + 1).ceil() as usize).clamp(first + 1, len / 2);
        let peak = (first..last)
            .map(|i| re[i].hypot(im[i]))
            .fold(0.0_f32, f32::max);
        // A full-scale tone reaches a quarter of the window length through the Hann window.
        let level = 20.0 * (peak * 4.0 / len as f32).max(1.0e-6).log10();
        // Music has less energy the higher the frequency, so lift the treble to balance the bars.
        let tilt = 15.0 * band as f32 / BANDS as f32;
        ((level + tilt + 52.0) / 56.0).clamp(0.0, 1.0).powf(1.4)
    })
}

fn fft(re: &mut [f32], im: &mut [f32]) {
    let len = re.len();
    debug_assert!(len.is_power_of_two() && im.len() == len);
    let shift = usize::BITS - len.trailing_zeros();
    for i in 0..len {
        let j = i.reverse_bits() >> shift;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut size = 2;
    while size <= len {
        let half = size / 2;
        let (step_im, step_re) = (-2.0 * PI / size as f32).sin_cos();
        for start in (0..len).step_by(size) {
            let (mut turn_re, mut turn_im) = (1.0_f32, 0.0_f32);
            for a in start..start + half {
                let b = a + half;
                let odd_re = re[b] * turn_re - im[b] * turn_im;
                let odd_im = re[b] * turn_im + im[b] * turn_re;
                re[b] = re[a] - odd_re;
                im[b] = im[a] - odd_im;
                re[a] += odd_re;
                im[a] += odd_im;
                (turn_re, turn_im) = (
                    turn_re * step_re - turn_im * step_im,
                    turn_re * step_im + turn_im * step_re,
                );
            }
        }
        size *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loudest_band(hz: f32) -> usize {
        let scope = Scope::new();
        for i in 0..WINDOW + 700 {
            scope.push((2.0 * PI * hz * i as f32 / 48_000.0).sin() * 0.02);
        }
        let bands = scope.bands();
        (0..BANDS)
            .max_by(|&a, &b| bands[a].total_cmp(&bands[b]))
            .unwrap()
    }

    #[test]
    fn tones_light_up_their_own_band() {
        assert_eq!(Scope::new().bands(), [0.0; BANDS]);
        let (bass, middle, treble) = (
            loudest_band(80.0),
            loudest_band(1_000.0),
            loudest_band(9_000.0),
        );
        assert!(bass < 8, "{bass}");
        assert!((20..32).contains(&middle), "{middle}");
        assert!(treble > 40, "{treble}");
    }
}
