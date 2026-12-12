pub mod catalog;
pub mod equalizer;
pub mod innertube;
pub mod lyrics;
pub mod queue;

pub fn crossfade_gains(progress: f32) -> (f32, f32) {
    let progress = if progress.is_nan() {
        0.0
    } else {
        progress.clamp(0.0, 1.0)
    };
    let (incoming, outgoing) = (progress * std::f32::consts::FRAC_PI_2).sin_cos();
    (outgoing.max(0.0), incoming)
}

pub fn crossfade_duration_ms(configured: u64, track: Option<u64>) -> u64 {
    match track.filter(|&duration| duration != 0) {
        Some(duration) => configured.min(duration / 3),
        None => configured,
    }
}
