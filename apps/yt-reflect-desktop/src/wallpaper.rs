use crate::Event;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Cursor, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};
use winit::event_loop::EventLoopProxy;
use yt_reflect_audio::ffmpeg;
use yt_reflect_ui::{ArtworkPixels, BackgroundPlayback, BackgroundVideoQuality};

pub const EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "bmp", "webp", "mp4", "mov", "mkv", "webm", "avi", "m4v",
];
pub const BALANCED_WIDTH: u32 = 1366;
pub const BALANCED_HEIGHT: u32 = 768;
const PERFORMANCE_WIDTH: u32 = 960;
const PERFORMANCE_HEIGHT: u32 = 540;
const MAX_VIDEO_FRAME_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VideoProbe {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
}

impl VideoProbe {
    pub fn exceeds_balanced(self) -> bool {
        self.width > BALANCED_WIDTH || self.height > BALANCED_HEIGHT
    }
}

pub fn is_video(path: &Path) -> bool {
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    matches!(ext.as_str(), "mp4" | "mov" | "mkv" | "webm" | "avi" | "m4v")
}

pub fn default_fps(quality: BackgroundVideoQuality) -> f64 {
    match quality {
        BackgroundVideoQuality::Performance => 30.0,
        BackgroundVideoQuality::Balanced | BackgroundVideoQuality::Original => 60.0,
    }
}

fn sanitize_fps(fps: f64) -> f64 {
    if fps.is_finite() && fps > 0.0 {
        fps.clamp(1.0, 240.0)
    } else {
        60.0
    }
}

fn ffmpeg_command() -> Command {
    let mut cmd = Command::new(ffmpeg());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd
}

fn parse_ratio(token: &str) -> Option<f64> {
    let token = token.trim().trim_end_matches(',');
    if let Some((num, den)) = token.split_once('/') {
        let n = num.trim().parse::<f64>().ok()?;
        let d = den.trim().parse::<f64>().ok()?;
        if n > 0.0 && d > 0.0 {
            return Some(n / d);
        }
        return None;
    }
    let val = token.parse::<f64>().ok()?;
    (val > 0.0 && val.is_finite()).then_some(val)
}

fn parse_dimensions(token: &str) -> Option<(u32, u32)> {
    let (w, h) = token.trim().split_once('x')?;
    let width = w.parse::<u32>().ok()?;
    let height = h.parse::<u32>().ok()?;
    (width > 0 && height > 0).then_some((width, height))
}

fn parse_probe_stderr(stderr: &str) -> Option<VideoProbe> {
    let mut width = 0u32;
    let mut height = 0u32;
    let mut fps = None;

    for line in stderr.lines() {
        if line.contains("showinfo") {
            if let Some(rest) = line.split("frame_rate:").nth(1) {
                let token = rest.split_whitespace().next().unwrap_or("");
                if let Some(rate) = parse_ratio(token) {
                    fps = Some(rate);
                }
            }
            if width == 0
                && let Some(rest) = line.split(" s:").nth(1)
            {
                let token = rest.split_whitespace().next().unwrap_or("");
                if let Some((w, h)) = parse_dimensions(token) {
                    width = w;
                    height = h;
                }
            }
        }
    }

    if fps.is_none() {
        for line in stderr.lines() {
            if !line.contains("Video:") {
                continue;
            }
            for part in line.split(',') {
                let part = part.trim();
                if let Some(val) = part.strip_suffix(" fps")
                    && let Some(rate) = parse_ratio(val)
                {
                    fps = Some(rate);
                    break;
                }
            }
            if fps.is_some() {
                break;
            }
            for part in line.split(',') {
                let part = part.trim();
                if let Some(val) = part.strip_suffix(" tbr")
                    && let Some(rate) = parse_ratio(val)
                {
                    fps = Some(rate);
                    break;
                }
            }
            if fps.is_some() {
                break;
            }
        }
    }

    if width == 0 || height == 0 {
        return None;
    }

    Some(VideoProbe {
        width,
        height,
        fps: sanitize_fps(fps.unwrap_or(60.0)),
    })
}

pub fn probe_video(source: &Path) -> io::Result<VideoProbe> {
    let output = ffmpeg_command()
        .args([
            "-nostdin",
            "-loglevel",
            "info",
            "-protocol_whitelist",
            "file",
            "-i",
        ])
        .arg(source)
        .args([
            "-map",
            "0:V:0",
            "-an",
            "-sn",
            "-dn",
            "-frames:v",
            "1",
            "-vf",
            "scale=w='ceil(iw*sar/2)*2':h='ceil(ih/2)*2',setsar=1,showinfo",
            "-f",
            "null",
            "-",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| io::Error::other(format!("Cannot start FFmpeg ({e})")))?;

    let stderr = String::from_utf8_lossy(&output.stderr);
    parse_probe_stderr(&stderr)
        .ok_or_else(|| io::Error::other("Could not read video dimensions."))
}

fn video_filter_and_quality(
    quality: BackgroundVideoQuality,
    source_fps: f64,
) -> (String, &'static str, f64) {
    match quality {
        BackgroundVideoQuality::Original => {
            let fps = sanitize_fps(source_fps);
            let vf = format!(
                "scale=w='ceil(iw*sar/2)*2':h='ceil(ih/2)*2',setsar=1,fps={fps:.6}"
            );
            (vf, "2", fps)
        }
        BackgroundVideoQuality::Balanced => {
            let vf = format!(
                "scale=w='min({w},ceil(min(iw*sar,min({w},{h}*dar))/2)*2)':h='min({h},ceil(min(ih,min({h},{w}/dar))/2)*2)',setsar=1,fps=60",
                w = BALANCED_WIDTH,
                h = BALANCED_HEIGHT
            );
            (vf, "5", 60.0)
        }
        BackgroundVideoQuality::Performance => {
            let vf = format!(
                "scale=w='min({w},ceil(min(iw*sar,min({w},{h}*dar))/2)*2)':h='min({h},ceil(min(ih,min({h},{w}/dar))/2)*2)',setsar=1,fps=30",
                w = PERFORMANCE_WIDTH,
                h = PERFORMANCE_HEIGHT
            );
            (vf, "5", 30.0)
        }
    }
}

fn convert_video(
    source: &Path,
    output: File,
    quality: BackgroundVideoQuality,
    source_fps: f64,
) -> io::Result<f64> {
    let (vf, qscale, target_fps) = video_filter_and_quality(quality, source_fps);
    let status = ffmpeg_command()
        .args(["-nostdin", "-loglevel", "error", "-protocol_whitelist", "file", "-i"])
        .arg(source)
        .args([
            "-map",
            "0:V:0",
            "-an",
            "-sn",
            "-dn",
            "-vf",
            &vf,
            "-c:v",
            "mjpeg",
            "-q:v",
            qscale,
            "-pix_fmt",
            "yuvj420p",
            "-f",
            "mpjpeg",
            "pipe:1",
        ])
        .stdout(output)
        .stderr(Stdio::null())
        .status()
        .map_err(|e| io::Error::other(format!("Cannot start FFmpeg ({e})")))?;
    if !status.success() {
        return Err(io::Error::other(
            "Video conversion failed. Check the file and free disk space.",
        ));
    }
    Ok(target_fps)
}

fn copy_image(source: &Path, mut file: File) -> io::Result<ArtworkPixels> {
    let first = decode_image(source)?;
    first
        .rgba
        .write_to(&mut file, image::ImageFormat::Png)
        .map_err(io::Error::other)?;
    file.sync_all()?;
    Ok(first)
}

fn decode_image(path: &Path) -> io::Result<ArtworkPixels> {
    let mut reader = image::ImageReader::open(path)?.with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(512 * 1024 * 1024);
    limits.max_image_width = Some(32768);
    limits.max_image_height = Some(32768);
    reader.limits(limits);
    let img = reader.decode().map_err(io::Error::other)?;
    let rgba = if img.width() > BALANCED_WIDTH || img.height() > BALANCED_HEIGHT {
        img.thumbnail(BALANCED_WIDTH, BALANCED_HEIGHT).into_rgba8()
    } else {
        img.into_rgba8()
    };
    Ok(ArtworkPixels { rgba })
}

fn decode_video_frame(data: &[u8]) -> io::Result<ArtworkPixels> {
    let mut reader = image::ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .map_err(io::Error::other)?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let img = reader
        .decode()
        .map_err(|_| io::Error::other("Invalid video frame"))?;
    Ok(ArtworkPixels {
        rgba: img.into_rgba8(),
    })
}

pub struct Asset {
    pub path: PathBuf,
    pub original: Option<PathBuf>,
    pub fps: Option<f64>,
    pub quality: BackgroundVideoQuality,
    pub first: ArtworkPixels,
    pub video: Option<Player>,
}

pub fn import(
    source: &Path,
    folder: &Path,
    quality: BackgroundVideoQuality,
    id: u64,
    proxy: EventLoopProxy<Event>,
) -> io::Result<Asset> {
    fs::create_dir_all(folder)?;
    let ext = source
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let video = is_video(source);
    let key = getrandom::u64().map_err(|_| io::Error::other("Cannot create background name"))?;
    let suffix = if video { "mpjpeg" } else { "png" };
    let path = folder.join(format!("wallpaper-{key:016x}.{suffix}"));
    let orig_path = if video {
        let orig_ext = if ext.is_empty() { "bin" } else { ext.as_str() };
        Some(folder.join(format!("wallpaper-orig-{key:016x}.{orig_ext}")))
    } else {
        None
    };

    let result = (|| {
        if video {
            let source_fps = probe_video(source).map(|p| p.fps).unwrap_or(60.0);
            let copied = orig_path.as_ref().expect("video original path");
            fs::copy(source, copied)?;
            let file = File::create_new(&path)?;
            let actual_fps = convert_video(copied, file, quality, source_fps)?;
            load(
                path.clone(),
                orig_path.clone(),
                Some(actual_fps),
                quality,
                id,
                proxy,
            )
        } else {
            let file = File::create_new(&path)?;
            let first = copy_image(source, file)?;
            Ok(Asset {
                path: path.clone(),
                original: None,
                fps: None,
                quality,
                first,
                video: None,
            })
        }
    })();
    if result.is_err() {
        let _ = fs::remove_file(&path);
        if let Some(orig) = orig_path {
            let _ = fs::remove_file(orig);
        }
    }
    result
}

pub fn transcode(
    source: &Path,
    folder: &Path,
    quality: BackgroundVideoQuality,
    original: Option<PathBuf>,
    id: u64,
    proxy: EventLoopProxy<Event>,
) -> io::Result<Asset> {
    fs::create_dir_all(folder)?;
    let key = getrandom::u64().map_err(|_| io::Error::other("Cannot create background name"))?;
    let path = folder.join(format!("wallpaper-{key:016x}.mpjpeg"));
    let result = (|| {
        let source_fps = if quality == BackgroundVideoQuality::Original {
            probe_video(source).map(|p| p.fps).unwrap_or(60.0)
        } else {
            60.0
        };
        let file = File::create_new(&path)?;
        let actual_fps = convert_video(source, file, quality, source_fps)?;
        load(path.clone(), original, Some(actual_fps), quality, id, proxy)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&path);
    }
    result
}

struct Clip {
    reader: BufReader<File>,
    frames: Vec<(u64, usize)>,
}

impl Clip {
    fn open(path: &Path) -> io::Result<Self> {
        let file = File::open(path)?;
        let size = file.metadata()?.len();
        let mut reader = BufReader::new(file);
        let mut frames = Vec::new();
        let mut line = String::new();
        while reader.stream_position()? < size {
            line.clear();
            if (&mut reader).take(128).read_line(&mut line)? == 0 {
                break;
            }
            if let Some(length) = line.strip_prefix("Content-length: ") {
                let len = length.trim().parse::<usize>().map_err(io::Error::other)?;
                let mut blank = [0; 2];
                reader.read_exact(&mut blank)?;
                let pos = reader.stream_position()?;
                if blank != *b"\r\n"
                    || len == 0
                    || len > MAX_VIDEO_FRAME_BYTES
                    || pos + len as u64 > size
                {
                    return Err(io::Error::other("Invalid wallpaper frame"));
                }
                frames.push((pos, len));
                reader.seek_relative(len as i64)?;
            }
        }
        if frames.is_empty() {
            return Err(io::Error::other("Video has no frames"));
        }
        Ok(Self { reader, frames })
    }

    fn frame(&mut self, index: usize) -> io::Result<ArtworkPixels> {
        let (pos, len) = self.frames[index];
        self.reader.seek(SeekFrom::Start(pos))?;
        let mut data = vec![0; len];
        self.reader.read_exact(&mut data)?;
        decode_video_frame(&data)
    }
}

fn frame_index(tick: usize, count: usize, mode: BackgroundPlayback) -> usize {
    match mode {
        BackgroundPlayback::Loop => tick % count,
        BackgroundPlayback::Reverse => count - 1 - tick % count,
        BackgroundPlayback::PingPong if count > 1 => {
            let last = count - 1;
            last - (tick % (2 * last)).abs_diff(last)
        }
        BackgroundPlayback::PingPong => 0,
    }
}

pub struct Player {
    pub id: u64,
    pub pending: bool,
    start: Instant,
    last: usize,
    count: usize,
    fps: f64,
    tx: Sender<usize>,
}

impl Player {
    pub fn update(&mut self, mode: BackgroundPlayback) -> Option<Instant> {
        if self.count <= 1 || self.pending {
            return None;
        }
        let tick = (self.start.elapsed().as_secs_f64() * self.fps) as usize;
        let next = frame_index(tick, self.count, mode);
        if next != self.last {
            self.pending = self.tx.send(next).is_ok();
            self.last = next;
            return None;
        }
        Some(self.start + Duration::from_secs_f64((tick + 1) as f64 / self.fps))
    }
}

pub fn load(
    path: PathBuf,
    original: Option<PathBuf>,
    fps: Option<f64>,
    quality: BackgroundVideoQuality,
    id: u64,
    proxy: EventLoopProxy<Event>,
) -> io::Result<Asset> {
    if !path.extension().is_some_and(|e| e == "mpjpeg") {
        return Ok(Asset {
            first: decode_image(&path)?,
            path,
            original: None,
            fps: None,
            quality,
            video: None,
        });
    }
    let playback_fps = sanitize_fps(fps.unwrap_or_else(|| default_fps(quality)));
    let mut clip = Clip::open(&path)?;
    let first = clip.frame(0)?;
    let count = clip.frames.len();
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("wallpaper-video".into())
        .spawn(move || {
            while let Ok(index) = rx.recv() {
                let frame = clip.frame(index);
                if proxy.send_event(Event::WallpaperFrame(id, frame)).is_err() {
                    break;
                }
            }
        })?;
    let video = Some(Player {
        id,
        pending: false,
        start: Instant::now(),
        last: 0,
        count,
        fps: playback_fps,
        tx,
    });
    Ok(Asset {
        path,
        original,
        fps: Some(playback_fps),
        quality,
        first,
        video,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playback_orders_and_single_frame() {
        let sequence = |mode| (0..7).map(|t| frame_index(t, 3, mode)).collect::<Vec<_>>();
        assert_eq!(sequence(BackgroundPlayback::Loop), [0, 1, 2, 0, 1, 2, 0]);
        assert_eq!(sequence(BackgroundPlayback::Reverse), [2, 1, 0, 2, 1, 0, 2]);
        assert_eq!(
            sequence(BackgroundPlayback::PingPong),
            [0, 1, 2, 1, 0, 1, 2]
        );
        assert_eq!(frame_index(100, 1, BackgroundPlayback::PingPong), 0);
    }

    #[test]
    fn parse_probe_stderr_extracts_effective_size_and_fps() {
        let sample = "\
  Stream #0:0: Video: h264, yuv420p, 1920x1080 [SAR 1:1 DAR 16:9], 30 fps, 30 tbr
[Parsed_showinfo_2 @ 0000] config in time_base: 1/30000, frame_rate: 30000/1001
[Parsed_showinfo_2 @ 0000] n: 0 pts: 0 fmt:yuv420p sar:1/1 s:1920x1080 i:P";
        let probe = parse_probe_stderr(sample).expect("probe");
        assert_eq!((probe.width, probe.height), (1920, 1080));
        assert!((probe.fps - (30000.0 / 1001.0)).abs() < 0.01);
        assert!(probe.exceeds_balanced());
    }

    #[test]
    fn persisted_image_survives_source_removal() {
        use crate::prefs::Preferences;
        use yt_reflect_ui::AppBackgroundMode;
        let folder = std::env::temp_dir().join(format!("yt-wall-{}", getrandom::u64().unwrap()));
        fs::create_dir(&folder).unwrap();
        let source = folder.join("source.png");
        let copy = folder.join("copy.png");
        let settings = folder.join("settings.json");
        image::RgbImage::new(2000, 1000).save(&source).unwrap();
        let image = copy_image(&source, File::create(&copy).unwrap()).unwrap();
        assert_eq!(image.rgba.dimensions(), (1366, 683));
        let mut prefs = Preferences {
            custom_bg_path: Some(copy),
            ..Default::default()
        };
        prefs.background_config.mode = AppBackgroundMode::CustomImage;
        prefs.background_config.playback = BackgroundPlayback::PingPong;
        prefs.background_config.vignette = 0.7;
        prefs.save(&settings).unwrap();
        fs::remove_file(source).unwrap();
        let restored = Preferences::load(&settings).unwrap();
        assert_eq!(restored.background_config, prefs.background_config);
        assert_eq!(
            decode_image(restored.custom_bg_path.as_ref().unwrap())
                .unwrap()
                .rgba,
            image.rgba
        );
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    #[ignore = "requires FFmpeg"]
    fn video_profiles_preserve_original_scale_down_and_do_not_upscale() {
        let folder = std::env::temp_dir().join(format!("yt-wall-{}", getrandom::u64().unwrap()));
        fs::create_dir(&folder).unwrap();

        let source_1080 = folder.join("test_1080.mp4");
        assert!(
            ffmpeg_command()
                .args([
                    "-loglevel",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc2=size=1920x1080:rate=24",
                    "-t",
                    "0.25",
                    "-c:v",
                    "mpeg4"
                ])
                .arg(&source_1080)
                .status()
                .unwrap()
                .success()
        );

        let probe = probe_video(&source_1080).unwrap();
        assert_eq!((probe.width, probe.height), (1920, 1080));
        assert!((probe.fps - 24.0).abs() < 0.1);
        assert!(probe.exceeds_balanced());

        let orig_clip_path = folder.join("orig.mpjpeg");
        let orig_fps = convert_video(
            &source_1080,
            File::create(&orig_clip_path).unwrap(),
            BackgroundVideoQuality::Original,
            probe.fps,
        )
        .unwrap();
        assert!((orig_fps - 24.0).abs() < 0.1);
        let mut orig_clip = Clip::open(&orig_clip_path).unwrap();
        assert_eq!(orig_clip.frames.len(), 6);
        assert_eq!(orig_clip.frame(0).unwrap().rgba.dimensions(), (1920, 1080));
        drop(orig_clip);

        let bal_clip_path = folder.join("bal.mpjpeg");
        let bal_fps = convert_video(
            &source_1080,
            File::create(&bal_clip_path).unwrap(),
            BackgroundVideoQuality::Balanced,
            probe.fps,
        )
        .unwrap();
        assert_eq!(bal_fps, 60.0);
        let mut bal_clip = Clip::open(&bal_clip_path).unwrap();
        assert_eq!(bal_clip.frames.len(), 15);
        assert_eq!(bal_clip.frame(0).unwrap().rgba.dimensions(), (1366, 768));
        drop(bal_clip);

        let perf_clip_path = folder.join("perf.mpjpeg");
        let perf_fps = convert_video(
            &source_1080,
            File::create(&perf_clip_path).unwrap(),
            BackgroundVideoQuality::Performance,
            probe.fps,
        )
        .unwrap();
        assert_eq!(perf_fps, 30.0);
        let mut perf_clip = Clip::open(&perf_clip_path).unwrap();
        assert_eq!(perf_clip.frames.len(), 8);
        assert_eq!(perf_clip.frame(0).unwrap().rgba.dimensions(), (960, 540));
        drop(perf_clip);

        let source_small = folder.join("test_small.mp4");
        assert!(
            ffmpeg_command()
                .args([
                    "-loglevel",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc2=size=640x360:rate=30",
                    "-t",
                    "0.2",
                    "-c:v",
                    "mpeg4"
                ])
                .arg(&source_small)
                .status()
                .unwrap()
                .success()
        );
        let small_probe = probe_video(&source_small).unwrap();
        assert!(!small_probe.exceeds_balanced());
        let small_clip_path = folder.join("small_bal.mpjpeg");
        convert_video(
            &source_small,
            File::create(&small_clip_path).unwrap(),
            BackgroundVideoQuality::Balanced,
            small_probe.fps,
        )
        .unwrap();
        let mut small_clip = Clip::open(&small_clip_path).unwrap();
        assert_eq!(small_clip.frame(0).unwrap().rgba.dimensions(), (640, 360));
        drop(small_clip);

        fs::remove_dir_all(folder).unwrap();
    }
}
