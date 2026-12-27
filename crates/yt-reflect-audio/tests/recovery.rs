use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use yt_reflect_audio::{Audio, Event, StreamRefresh, StreamSource, download, inspect_url};

const GATE: usize = 1024 * 1024;

fn wav(rate: u32, seconds: u32) -> Vec<u8> {
    let data = rate * seconds * 4;
    let mut wav = Vec::from(*b"RIFF");
    wav.extend((data + 36).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(rate.to_le_bytes());
    wav.extend((rate * 4).to_le_bytes());
    wav.extend(4u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(data.to_le_bytes());
    wav.extend((0..data).map(|i| (i.wrapping_mul(31) >> 7) as u8));
    wav
}

fn answer(mut socket: TcpStream, file: &[u8], refused: &AtomicUsize) {
    let lines: Vec<String> = BufReader::new(&socket)
        .lines()
        .map_while(Result::ok)
        .take_while(|line| !line.is_empty())
        .collect();
    let Some(request) = lines.first() else {
        return;
    };
    let gated = request.contains("/gated");
    let range = lines
        .iter()
        .find_map(|line| {
            line.to_ascii_lowercase()
                .strip_prefix("range: bytes=")
                .map(str::to_owned)
        })
        .unwrap();
    let (start, end) = range.split_once('-').unwrap();
    let (start, end): (usize, usize) = (start.parse().unwrap(), end.parse().unwrap());
    if gated && end >= GATE {
        refused.fetch_add(1, Ordering::Relaxed);
        let _ = write!(
            socket,
            "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        return;
    }
    let body = &file[start..=end];
    let _ = write!(
        socket,
        "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{end}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        file.len(),
        body.len()
    );
    let _ = socket.write_all(body);
}

/// A server whose "/gated" URL answers 403 past the first megabyte, as googlevideo does.
fn serve(file: Arc<Vec<u8>>) -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let host = format!("http://{}", listener.local_addr().unwrap());
    let refused = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&refused);
    thread::spawn(move || {
        for socket in listener.incoming().map_while(Result::ok) {
            let (file, count) = (Arc::clone(&file), Arc::clone(&count));
            thread::spawn(move || answer(socket, &file, &count));
        }
    });
    (host, refused)
}

fn source(host: &str, path: &str, len: usize) -> StreamSource {
    StreamSource::new(format!("{host}/{path}.wav")).with_content_length(len as u64)
}

#[test]
fn a_refused_url_is_replaced_without_losing_a_byte() {
    let file = Arc::new(wav(48_000, 20));
    let (host, refused) = serve(Arc::clone(&file));
    let renewed = Arc::new(AtomicUsize::new(0));
    let (fresh, count) = (source(&host, "open", file.len()), Arc::clone(&renewed));
    let gated = source(&host, "gated", file.len()).with_refresh(StreamRefresh::new(move |_| {
        count.fetch_add(1, Ordering::Relaxed);
        Some(fresh.clone())
    }));

    let path = std::env::temp_dir().join(format!("yt-reflect-recovery-{}.wav", std::process::id()));
    let mut last = 0;
    let written = download(
        &gated,
        &path,
        Arc::new(AtomicBool::new(false)),
        |permille| {
            assert!(permille >= last);
            last = permille;
        },
    )
    .unwrap();
    let saved = std::fs::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(written as usize, file.len());
    assert_eq!(last, 1000);
    assert!(saved == *file);
    assert!(refused.load(Ordering::Relaxed) >= 1);
    assert_eq!(renewed.load(Ordering::Relaxed), 1);
}

#[test]
fn a_different_file_is_never_spliced_in() {
    let file = Arc::new(wav(48_000, 20));
    let (host, _) = serve(Arc::clone(&file));
    let (other, right) = (
        source(&host, "open", file.len() - 4),
        source(&host, "open", file.len()),
    );
    let gated =
        source(&host, "gated", file.len()).with_refresh(StreamRefresh::new(move |attempt| {
            Some(if attempt == 0 { &other } else { &right }.clone())
        }));
    let (_, frames) = inspect_url(&gated).unwrap();
    assert_eq!(frames, 48_000 * 20);
}

#[test]
fn without_a_replacement_the_refusal_is_reported() {
    let file = Arc::new(wav(48_000, 20));
    let (host, _) = serve(Arc::clone(&file));
    let error = inspect_url(&source(&host, "gated", file.len())).unwrap_err();
    assert!(error.contains("403"), "{error}");
}

#[test]
fn seeking_reports_the_target_immediately_and_never_steps_back() {
    let file = Arc::new(wav(48_000, 60));
    let (host, _) = serve(Arc::clone(&file));
    let (tx, rx) = mpsc::channel();
    let mut audio = Audio::new(move |event| {
        let _ = tx.send(matches!(event, Event::Loaded { .. }));
    })
    .unwrap();
    audio.set_muted(true);
    assert!(audio.load_url(7, source(&host, "open", file.len()), 0, true));
    if !rx.recv_timeout(Duration::from_secs(5)).unwrap() {
        eprintln!("no audio device");
        return;
    }
    let wait_for = |ns: u64| {
        let start = Instant::now();
        while audio.snapshot().position_ns < ns {
            assert!(start.elapsed() < Duration::from_secs(5));
            thread::sleep(Duration::from_millis(5));
        }
    };
    wait_for(300_000_000);
    for target in [40_000_000_000_u64, 10_000_000_000, 25_000_000_000] {
        assert!(audio.seek(7, target));
        let start = Instant::now();
        let mut previous = audio.snapshot().position_ns;
        assert_eq!(previous, target);
        while start.elapsed() < Duration::from_millis(500) {
            let position = audio.snapshot().position_ns;
            // The device may start a few milliseconds behind the anchor.
            assert!(
                position + 40_000_000 >= previous,
                "{previous} -> {position}"
            );
            assert!(position < target + 700_000_000);
            previous = position;
            thread::sleep(Duration::from_millis(1));
        }
        assert!(previous > target + 100_000_000);
    }
    assert!(audio.snapshot().buffered > 0.99);
    audio.shutdown();
}

#[test]
fn a_prepared_track_starts_the_moment_it_is_asked_for() {
    let directory = std::env::temp_dir().join(format!("yt-reflect-skip-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let (first, second) = (directory.join("a.wav"), directory.join("b.wav"));
    std::fs::write(&first, wav(48_000, 30)).unwrap();
    std::fs::write(&second, wav(48_000, 20)).unwrap();

    let (tx, rx) = std::sync::mpsc::channel();
    let audio = Audio::new(move |event| {
        let _ = tx.send(event);
    })
    .unwrap();
    audio.volume(0.0);
    let wait = Duration::from_secs(10);
    assert!(audio.load(1, first, 0, true));
    match rx.recv_timeout(wait).unwrap() {
        Event::Loaded { request: 1, .. } => {}
        Event::Failed { message, .. } => {
            eprintln!("No audio output here: {message}");
            return;
        }
        _ => panic!("the first track did not load"),
    }
    for request in [2, 3] {
        assert!(audio.prepare(1, request, second.clone(), 0));
        assert!(matches!(
            rx.recv_timeout(wait).unwrap(),
            Event::Prepared { request: ready, .. } if ready == request
        ));
        if request == 2 {
            assert!(audio.drop_prepared(2));
        }
    }
    assert!(audio.play_prepared(2), "a dropped track is ignored");
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(audio.snapshot().request, 1);

    assert!(audio.play_prepared(3));
    let started = Instant::now();
    while audio.snapshot().request != 3 {
        assert!(started.elapsed() < Duration::from_millis(500));
        std::thread::sleep(Duration::from_millis(2));
    }
    std::thread::sleep(Duration::from_millis(400));
    let snapshot = audio.snapshot();
    assert!(snapshot.playing && !snapshot.ended);
    assert_eq!(snapshot.duration_ns, Some(20_000_000_000));
    assert!((100_000_000..1_000_000_000).contains(&snapshot.position_ns));
    drop(audio);
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
#[ignore = "downloads whole songs from YouTube"]
fn live_songs_download_whole_and_renewed_urls_serve_the_same_file() {
    let client = yt_reflect_domain::innertube::InnertubeClient::new().unwrap();
    let ids = std::env::var("YT_REFLECT_IDS").unwrap_or_else(|_| "dQw4w9WgXcQ,5NV6Rdv1a3I".into());
    let temp =
        |name: &str| std::env::temp_dir().join(format!("yt-reflect-{name}-{}", std::process::id()));
    for id in ids.split(',') {
        for quality in [0, 1] {
            let start = Instant::now();
            let first = client
                .resolve_audio_stream_with_quality(id, quality)
                .unwrap();
            let resolved_in = start.elapsed();
            let save = |stream: &yt_reflect_domain::catalog::ResolvedAudioStream, name: &str| {
                let path = temp(name);
                let source = StreamSource::from(stream);
                download(&source, &path, Arc::new(AtomicBool::new(false)), |_| {}).unwrap();
                let bytes = std::fs::read(&path).unwrap();
                std::fs::remove_file(&path).unwrap();
                bytes
            };
            let whole = save(&first, "first");
            eprintln!(
                "{id} q{quality} {} itag {} {} loudness {:?} resolved in {resolved_in:?}, {} bytes in {:?}",
                first.client_name,
                first.itag,
                first.codec.label(),
                first.loudness_db_x100,
                whole.len(),
                start.elapsed()
            );
            for offset in 0..3 {
                let start = Instant::now();
                match client.refresh_audio_stream(id, first.itag, first.content_length, offset) {
                    Ok(again) => {
                        eprintln!(
                            "  offset {offset}: {} itag {} loudness {:?} in {:?}",
                            again.client_name,
                            again.itag,
                            again.loudness_db_x100,
                            start.elapsed()
                        );
                        assert_eq!(again.loudness_db_x100, first.loudness_db_x100);
                        assert!(save(&again, "again") == whole);
                    }
                    Err(error) => eprintln!("  offset {offset}: {error}"),
                }
            }
        }
    }
}
