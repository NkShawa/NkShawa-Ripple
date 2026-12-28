//! Built-in local video player for the user's own local video files.
//!
//! Strictly local-file only: rejects URLs/streams and enforces `-protocol_whitelist file`
//! when invoking FFmpeg. Supports play/pause, seek, playback rate, letterboxing, and
//! RGBA frame streaming for Slint `Image` rendering.

use crate::platform::CommandExt;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

pub const FRAME_WIDTH: u32 = 854;
pub const FRAME_HEIGHT: u32 = 480;
pub const FRAME_FPS: u32 = 24;

const ALLOWED_EXTENSIONS: &[&str] = &["mp4", "webm", "mkv", "mov", "avi", "m4v", "ogv"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LocalVideoInfo {
    pub title: String,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub extension: String,
    pub duration_secs: f32,
}

#[derive(Clone, Debug)]
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VideoSnapshot {
    pub active: bool,
    pub playing: bool,
    pub title: String,
    pub path: String,
    pub position: f32,
    pub duration: f32,
    pub rate: f32,
}

/// Check whether a path refers to a permitted local video file (no URLs/streams).
pub fn is_supported_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .is_some_and(|ext| ALLOWED_EXTENSIONS.contains(&ext.as_str()))
}

/// Reject network schemes and verify the file exists on disk with an allowed video extension.
pub fn validate_local_video(raw_path: &Path) -> Result<PathBuf, String> {
    let text = raw_path.to_string_lossy();
    let lower = text.trim().to_ascii_lowercase();
    for forbidden in ["http://", "https://", "rtmp://", "rtsp://", "ftp://", "file://", "pipe:"] {
        if lower.starts_with(forbidden) {
            return Err("Only local video files are supported".into());
        }
    }
    if !is_supported_extension(raw_path) {
        return Err("Unsupported local video format".into());
    }
    if !raw_path.is_file() {
        return Err("Local video file not found".into());
    }
    fs::canonicalize(raw_path).map_err(|e| format!("Cannot open local video: {e}"))
}

/// Scan a local directory for supported user video files, sorted deterministically by name.
pub fn scan_local_videos(dir: &Path) -> Vec<LocalVideoInfo> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() || !is_supported_extension(&path) {
            continue;
        }
        let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
        let extension = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Video")
            .to_string();
        out.push(LocalVideoInfo {
            title,
            path,
            size_bytes,
            extension,
            duration_secs: 0.0,
        });
    }
    out.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    out
}

/// Build the FFmpeg argument list for decoding a local video into letterboxed RGBA frames.
pub fn build_ffmpeg_args(
    path: &Path,
    start_secs: f32,
    rate: f32,
    width: u32,
    height: u32,
    fps: u32,
) -> Vec<String> {
    let clamped_start = start_secs.max(0.0);
    let clamped_rate = rate.clamp(0.5, 2.0);
    let pts_factor = 1.0 / clamped_rate;
    let vf = format!(
        "setpts={pts_factor:.4}*PTS,fps={fps},scale={width}:{height}:force_original_aspect_ratio=decrease,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2:black"
    );
    vec![
        "-nostdin".into(),
        "-v".into(),
        "error".into(),
        "-re".into(),
        "-protocol_whitelist".into(),
        "file".into(),
        "-ss".into(),
        format!("{clamped_start:.3}"),
        "-threads".into(),
        "2".into(),
        "-i".into(),
        path.to_string_lossy().to_string(),
        "-an".into(),
        "-sn".into(),
        "-dn".into(),
        "-vf".into(),
        vf,
        "-pix_fmt".into(),
        "rgba".into(),
        "-f".into(),
        "rawvideo".into(),
        "pipe:1".into(),
    ]
}

/// Build the FFmpeg argument list for decoding synchronized stereo f32le PCM audio.
pub fn build_ffmpeg_audio_args(path: &Path, start_secs: f32, rate: f32) -> Vec<String> {
    let clamped_start = start_secs.max(0.0);
    let clamped_rate = rate.clamp(0.5, 2.0);
    vec![
        "-nostdin".into(),
        "-v".into(),
        "error".into(),
        "-protocol_whitelist".into(),
        "file,pipe".into(),
        "-ss".into(),
        format!("{clamped_start:.3}"),
        "-i".into(),
        path.to_string_lossy().to_string(),
        "-map".into(),
        "0:a:0?".into(),
        "-vn".into(),
        "-sn".into(),
        "-dn".into(),
        "-af".into(),
        format!("atempo={clamped_rate:.4}"),
        "-ac".into(),
        "2".into(),
        "-ar".into(),
        "48000".into(),
        "-f".into(),
        "f32le".into(),
        "pipe:1".into(),
    ]
}

/// Probe local video duration via `ffprobe` (optional; returns 0.0 if ffprobe is absent).
pub fn probe_duration_secs(path: &Path) -> f32 {
    let bin = if cfg!(windows) { "ffprobe.exe" } else { "ffprobe" };
    let Ok(out) = Command::new(bin)
        .creation_flags(0x08000000)
        .args([
            "-v",
            "error",
            "-protocol_whitelist",
            "file",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(path)
        .output()
    else {
        return 0.0;
    };
    if !out.status.success() {
        return 0.0;
    }
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(0.0)
}

#[derive(Default)]
pub struct LocalVideoPlayer {
    path: Option<PathBuf>,
    title: String,
    duration: f32,
    position_base: f32,
    started_at: Option<Instant>,
    playing: bool,
    rate: f32,
    volume: f32,
    child: Option<Child>,
    audio_child: Option<Child>,
    audio_stream: Option<rodio::OutputStream>,
    audio_sink: Option<Arc<rodio::Sink>>,
    audio_dead: Option<Arc<AtomicBool>>,
    latest: Arc<Mutex<Option<Vec<u8>>>>,
    last_error: Option<String>,
}

impl Drop for LocalVideoPlayer {
    fn drop(&mut self) {
        self.kill_decoder();
    }
}

impl LocalVideoPlayer {
    pub fn new() -> Self {
        let mut s = Self::default();
        s.rate = 1.0;
        s.volume = 0.65;
        s
    }

    pub fn set_volume(&mut self, v: f32) {
        let clamped = v.clamp(0.0, 1.0);
        self.volume = clamped;
        if let Some(sink) = &self.audio_sink {
            sink.set_volume(clamped);
        }
    }

    fn kill_decoder(&mut self) {
        if let Some(flag) = self.audio_dead.take() {
            flag.store(true, Ordering::Relaxed);
        }
        if let Some(sink) = self.audio_sink.take() {
            sink.stop();
        }
        if let Some(mut ac) = self.audio_child.take() {
            let _ = ac.kill();
            let _ = ac.wait();
        }
        self.audio_stream = None;
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        if let Ok(mut g) = self.latest.lock() {
            *g = None;
        }
    }

    fn spawn_decoder(&mut self) -> Result<(), String> {
        self.kill_decoder();
        let Some(path) = self.path.clone() else {
            return Err("No local video loaded".into());
        };
        let bin = if cfg!(windows) { crate::bridge::home().join("ffmpeg.exe") } else { "ffmpeg".into() };
        let args = build_ffmpeg_args(
            &path,
            self.position_base,
            self.rate,
            FRAME_WIDTH,
            FRAME_HEIGHT,
            FRAME_FPS,
        );
        let mut child = Command::new(&bin)
            .creation_flags(0x08000000)
            .args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "FFmpeg not found for local video playback".to_string())?;
        let mut pipe = child.stdout.take().ok_or("Missing video stdout pipe")?;
        let slot = self.latest.clone();
        let frame_bytes = (FRAME_WIDTH * FRAME_HEIGHT * 4) as usize;
        std::thread::spawn(move || loop {
            let mut buf = vec![0u8; frame_bytes];
            if pipe.read_exact(&mut buf).is_err() {
                break;
            }
            if let Ok(mut g) = slot.lock() {
                *g = Some(buf);
            }
        });

        // Synchronized local PCM audio decode via rodio (optional if video has no audio track or no device).
        if let Some(stream) = crate::output::open("") {
            let audio_args = build_ffmpeg_audio_args(&path, self.position_base, self.rate);
            if let Ok(mut achild) = Command::new(&bin)
                .creation_flags(0x08000000)
                .args(&audio_args)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
            {
                if let Some(mut apipe) = achild.stdout.take() {
                    let sink = Arc::new(rodio::Sink::connect_new(stream.mixer()));
                    sink.set_volume(self.volume);
                    let dead = Arc::new(AtomicBool::new(false));
                    let sink_reader = sink.clone();
                    let dead_reader = dead.clone();
                    std::thread::spawn(move || {
                        let mut raw = vec![0u8; 4800 * 4]; // 50 ms of 48kHz stereo f32le
                        while !dead_reader.load(Ordering::Relaxed) {
                            if sink_reader.len() >= 8 {
                                std::thread::sleep(Duration::from_millis(16));
                                continue;
                            }
                            let mut filled = 0usize;
                            while filled < raw.len() {
                                match apipe.read(&mut raw[filled..]) {
                                    Ok(0) | Err(_) => break,
                                    Ok(n) => filled += n,
                                }
                            }
                            let aligned = filled - (filled % 8);
                            if aligned == 0 {
                                break;
                            }
                            let samples: Vec<f32> = raw[..aligned]
                                .chunks_exact(4)
                                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                                .collect();
                            if !dead_reader.load(Ordering::Relaxed) {
                                sink_reader.append(rodio::buffer::SamplesBuffer::new(2, 48000, samples));
                            }
                            if filled < raw.len() {
                                break;
                            }
                        }
                    });
                    self.audio_sink = Some(sink);
                    self.audio_dead = Some(dead);
                    self.audio_child = Some(achild);
                    self.audio_stream = Some(stream);
                } else {
                    let _ = achild.kill();
                    let _ = achild.wait();
                }
            }
        }

        self.child = Some(child);
        self.started_at = Some(Instant::now());
        self.playing = true;
        self.last_error = None;
        Ok(())
    }

    /// Open a user-selected local video file and begin playback.
    pub fn open(&mut self, raw_path: &Path) -> Result<VideoSnapshot, String> {
        let canonical = validate_local_video(raw_path)?;
        self.stop();
        self.title = canonical
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Video")
            .to_string();
        self.duration = probe_duration_secs(&canonical);
        self.path = Some(canonical);
        self.position_base = 0.0;
        if self.rate <= 0.0 {
            self.rate = 1.0;
        }
        self.spawn_decoder()?;
        Ok(self.snapshot())
    }

    /// Current playback position in seconds, clamped to duration if known.
    pub fn position(&self) -> f32 {
        let elapsed = if self.playing {
            self.started_at
                .map(|t| t.elapsed().as_secs_f32() * self.rate)
                .unwrap_or(0.0)
        } else {
            0.0
        };
        let raw = (self.position_base + elapsed).max(0.0);
        if self.duration > 0.0 {
            raw.min(self.duration)
        } else {
            raw
        }
    }

    pub fn pause(&mut self) {
        if !self.playing {
            return;
        }
        self.position_base = self.position();
        self.playing = false;
        self.started_at = None;
        self.kill_decoder();
    }

    pub fn resume(&mut self) -> Result<(), String> {
        if self.path.is_none() {
            return Err("No local video loaded".into());
        }
        if self.playing {
            return Ok(());
        }
        self.spawn_decoder()
    }

    pub fn toggle_play(&mut self) -> Result<bool, String> {
        if self.playing {
            self.pause();
            Ok(false)
        } else {
            self.resume()?;
            Ok(true)
        }
    }

    pub fn seek(&mut self, target_secs: f32) -> Result<(), String> {
        if self.path.is_none() {
            return Err("No local video loaded".into());
        }
        let clamped = if self.duration > 0.0 {
            target_secs.clamp(0.0, self.duration)
        } else {
            target_secs.max(0.0)
        };
        self.position_base = clamped;
        if self.playing {
            self.spawn_decoder()?;
        }
        Ok(())
    }

    pub fn set_rate(&mut self, rate: f32) -> Result<(), String> {
        let clamped = rate.clamp(0.5, 2.0);
        if (self.rate - clamped).abs() < 0.01 {
            return Ok(());
        }
        self.position_base = self.position();
        self.rate = clamped;
        if self.playing {
            self.spawn_decoder()?;
        }
        Ok(())
    }

    pub fn stop(&mut self) {
        self.kill_decoder();
        self.path = None;
        self.title.clear();
        self.duration = 0.0;
        self.position_base = 0.0;
        self.started_at = None;
        self.playing = false;
    }

    pub fn is_active(&self) -> bool {
        self.path.is_some()
    }

    /// Take the newest decoded RGBA frame if available.
    pub fn take_frame(&mut self) -> Option<VideoFrame> {
        if let Some(c) = self.child.as_mut() {
            if let Ok(Some(_)) = c.try_wait() {
                self.position_base = self.position();
                self.playing = false;
                self.started_at = None;
                self.child = None;
            }
        }
        let rgba = self.latest.lock().ok()?.take()?;
        Some(VideoFrame {
            width: FRAME_WIDTH,
            height: FRAME_HEIGHT,
            rgba,
        })
    }

    pub fn snapshot(&self) -> VideoSnapshot {
        VideoSnapshot {
            active: self.path.is_some(),
            playing: self.playing,
            title: self.title.clone(),
            path: self
                .path
                .as_ref()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default(),
            position: self.position(),
            duration: self.duration,
            rate: self.rate,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_urls_and_unsupported_extensions() {
        assert!(validate_local_video(Path::new("https://example.com/v.mp4")).is_err());
        assert!(validate_local_video(Path::new("http://127.0.0.1/a.webm")).is_err());
        assert!(validate_local_video(Path::new("rtsp://host/stream.mkv")).is_err());
        assert!(validate_local_video(Path::new("file:///tmp/a.mp4")).is_err());
        assert!(!is_supported_extension(Path::new("track.mp3")));
        assert!(!is_supported_extension(Path::new("script.sh")));
        assert!(is_supported_extension(Path::new("clip.MP4")));
        assert!(is_supported_extension(Path::new("movie.mkv")));
        assert!(is_supported_extension(Path::new("demo.webm")));
    }

    #[test]
    fn scans_only_local_videos_in_directory() {
        let dir = std::env::temp_dir().join(format!("nkshawa_vid_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("beta.mp4"), b"1234").unwrap();
        fs::write(dir.join("alpha.webm"), b"12").unwrap();
        fs::write(dir.join("notes.txt"), b"ignore").unwrap();

        let list = scan_local_videos(&dir);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].title, "alpha");
        assert_eq!(list[0].extension, "webm");
        assert_eq!(list[1].title, "beta");
        assert_eq!(list[1].size_bytes, 4);

        assert!(validate_local_video(&dir.join("beta.mp4")).is_ok());
        assert!(validate_local_video(&dir.join("notes.txt")).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn builds_file_only_ffmpeg_args_with_rate_and_seek() {
        let args = build_ffmpeg_args(Path::new("clip.mp4"), 12.5, 1.5, 854, 480, 24);
        let joined = args.join(" ");
        assert!(joined.contains("-protocol_whitelist file"));
        assert!(joined.contains("-ss 12.500"));
        assert!(joined.contains("setpts=0.6667*PTS"));
        assert!(joined.contains("scale=854:480"));
        assert!(joined.contains("-pix_fmt rgba"));
    }

    #[test]
    fn builds_synced_audio_ffmpeg_args_with_atempo() {
        let args = build_ffmpeg_audio_args(Path::new("clip.mp4"), 7.25, 1.25);
        let joined = args.join(" ");
        assert!(joined.contains("-protocol_whitelist file,pipe"));
        assert!(joined.contains("-ss 7.250"));
        assert!(joined.contains("-map 0:a:0?"));
        assert!(joined.contains("atempo=1.2500"));
        assert!(joined.contains("-ac 2 -ar 48000 -f f32le pipe:1"));
    }

    #[test]
    fn seek_and_rate_clamp_without_active_process() {
        let mut p = LocalVideoPlayer::new();
        p.path = Some(PathBuf::from("dummy.mp4"));
        p.duration = 90.0;
        p.seek(120.0).unwrap();
        assert_eq!(p.position(), 90.0);
        p.seek(-5.0).unwrap();
        assert_eq!(p.position(), 0.0);
        p.set_rate(5.0).unwrap();
        assert_eq!(p.snapshot().rate, 2.0);
        p.stop();
        assert!(!p.is_active());
    }
}
