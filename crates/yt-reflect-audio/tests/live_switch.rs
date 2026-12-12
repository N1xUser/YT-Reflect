use std::time::{Duration, Instant};
use yt_reflect_audio::{Audio, Event, StreamSource};
use yt_reflect_domain::innertube::InnertubeClient;

#[test]
#[ignore = "requires YouTube, FFmpeg and an audio output device"]
fn live_switch() {
    let c = InnertubeClient::new().unwrap();
    let mut audio = Audio::new(|e| match e {
        Event::Failed { message, .. } => eprintln!("Failed {message}"),
        Event::Loaded { request, .. } => eprintln!("loaded {request}"),
        _ => {}
    })
    .unwrap();
    audio.set_muted(true);
    for (i, id) in [
        "QmAbRBjcbY4",
        "ASO_zypdnsQ",
        "L_LUpnjgPso",
        "QmAbRBjcbY4",
        "ASO_zypdnsQ",
    ]
    .iter()
    .enumerate()
    {
        let start = Instant::now();
        let s = c
            .resolve_audio_stream_with_quality(id, if i == 2 { 1 } else { 0 })
            .unwrap();
        eprintln!(
            "{} {} {} {:?}",
            id,
            s.mime_type,
            s.client_name,
            start.elapsed()
        );
        audio.stop();
        assert!(audio.load_url(i as u64 + 1, StreamSource::from(&s), 0, true));
        for _ in 0..12 {
            std::thread::sleep(Duration::from_secs(1));
            let snap = audio.snapshot();
            eprintln!(
                "{} {} playing={} buffering={} underruns={}",
                snap.request,
                snap.position_ns / 1_000_000,
                snap.playing,
                snap.buffering,
                snap.underruns
            );
        }
        assert_eq!(audio.snapshot().request, i as u64 + 1);
        assert!(audio.snapshot().position_ns > 5_000_000_000);
    }
    audio.shutdown();
}
