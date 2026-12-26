use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread;
use yt_reflect_audio::{StreamSource, inspect_url};
use yt_reflect_domain::catalog::STREAM_PREFIX_BYTES;

#[test]
fn reuses_prefix_and_decodes_contiguous_ranges() {
    let rate = 48_000u32;
    let bytes = 4 * rate;
    let mut prefix = Vec::from(*b"RIFF");
    prefix.extend((bytes + 36).to_le_bytes());
    prefix.extend(b"WAVEfmt ");
    prefix.extend(16u32.to_le_bytes());
    prefix.extend(1u16.to_le_bytes());
    prefix.extend(2u16.to_le_bytes());
    prefix.extend(rate.to_le_bytes());
    prefix.extend(bytes.to_le_bytes());
    prefix.extend(4u16.to_le_bytes());
    prefix.extend(16u16.to_le_bytes());
    prefix.extend(b"data");
    prefix.extend(bytes.to_le_bytes());
    prefix.resize(STREAM_PREFIX_BYTES as usize, 0);
    let total = u64::from(bytes) + 44;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut source = StreamSource::new(format!(
        "http://{}/audio.wav",
        listener.local_addr().unwrap()
    ))
    .with_content_length(total);
    source.initial_bytes = prefix;

    let server = thread::spawn(move || {
        let mut served = std::collections::BTreeMap::new();
        while served.values().sum::<u64>() < total - STREAM_PREFIX_BYTES {
            let (mut socket, _) = listener.accept().unwrap();
            let range = BufReader::new(&socket)
                .lines()
                .map(|line| line.unwrap().to_ascii_lowercase())
                .take_while(|line| !line.is_empty())
                .find_map(|line| line.strip_prefix("range: bytes=").map(str::to_owned))
                .unwrap();
            let (start, end) = range.split_once('-').unwrap();
            let start = start.parse::<u64>().unwrap();
            let end = end.parse::<u64>().unwrap();
            assert!(end >= start && end < total);
            let len = end - start + 1;
            write!(socket, "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{end}/{total}\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n").unwrap();
            socket.write_all(&vec![0; len as usize]).unwrap();
            assert!(served.insert(start, len).is_none(), "range fetched twice");
        }
        let mut next = STREAM_PREFIX_BYTES;
        for (start, len) in served {
            assert_eq!(start, next);
            next += len;
        }
    });

    let source = source.with_duration_ms(36_085_000);
    let (info, frames) = inspect_url(&source).unwrap();
    assert_eq!(info.duration_ns, Some(36_085_000_000_000));
    assert_eq!(frames, u64::from(rate));
    server.join().unwrap();
}

#[test]
fn switches_while_first_server_stalls() {
    use std::sync::mpsc;
    use std::time::{Duration, Instant};
    use yt_reflect_audio::{Audio, Event};

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let source = StreamSource::new(format!(
        "http://{}/stalled.wav",
        listener.local_addr().unwrap()
    ));
    let (accepted, connection) = mpsc::channel();
    let server = thread::spawn(move || {
        let (socket, _) = listener.accept().unwrap();
        accepted.send(socket).unwrap();
    });
    let (tx, rx) = mpsc::channel();
    let mut audio = Audio::new(move |event| {
        if let Event::Loaded { request, .. } = event {
            let _ = tx.send(request);
        }
    })
    .unwrap();
    audio.set_muted(true);
    assert!(audio.load_url(1, source, 0, true));
    let socket = connection.recv_timeout(Duration::from_secs(3)).unwrap();
    let mut replacement = StreamSource::new("http://127.0.0.1/replacement.wav")
        .with_content_length(STREAM_PREFIX_BYTES);
    let mut wav = Vec::from(*b"RIFF");
    wav.extend((STREAM_PREFIX_BYTES as u32 - 8).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(8000u32.to_le_bytes());
    wav.extend(32000u32.to_le_bytes());
    wav.extend(4u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend((STREAM_PREFIX_BYTES as u32 - 44).to_le_bytes());
    wav.resize(STREAM_PREFIX_BYTES as usize, 0);
    replacement.initial_bytes = wav;
    let start = Instant::now();
    audio.stop();
    assert!(audio.load_url(2, replacement, 0, true));
    assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), 2);
    while audio.snapshot().position_ns < 100_000_000 {
        assert!(start.elapsed() < Duration::from_secs(3));
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(audio.snapshot().request, 2);
    audio.shutdown();
    drop(socket);
    server.join().unwrap();
}
