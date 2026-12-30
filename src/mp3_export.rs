//! Save local library tracks and online YouTube Music / SoundCloud tracks as MP3
//! in the system Downloads\NkShawa folder (with ID3 metadata and cover artwork).
use super::*;
use crate::platform::CommandExt;
use std::{
    fs::{File, OpenOptions},
    io,
    path::PathBuf,
    process::Stdio,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    thread,
};

type FetchSlot = Arc<Mutex<Option<(u64, Sender<Result<PathBuf, String>>)>>>;

#[derive(Default)]
pub(super) struct Job {
    folder: PathBuf,
    stop: Arc<AtomicBool>,
    pending_fetch: FetchSlot,
    next_req: u64,
}

impl Job {
    pub(super) fn abort_pending_fetch(&self) {
        let mut slot = self.pending_fetch.lock().unwrap_or_else(|e| e.into_inner());
        *slot = None;
    }

    pub(super) fn on_fetch_reply(&self, v: &Value) {
        let Some(req) = v["req"].as_u64() else {
            return;
        };
        let tx = {
            let mut slot = self.pending_fetch.lock().unwrap_or_else(|e| e.into_inner());
            if slot.as_ref().is_some_and(|(id, _)| *id == req) {
                slot.take().map(|(_, tx)| tx)
            } else {
                None
            }
        };
        let Some(tx) = tx else {
            return;
        };
        let reply = if v["cancelled"].as_bool().unwrap_or(false) {
            Err("cancelled".into())
        } else if let Some(path) = v["path"].as_str().filter(|s| !s.is_empty()) {
            Ok(PathBuf::from(path))
        } else {
            Err(v["error"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or("Download failed")
                .to_owned())
        };
        let _ = tx.send(reply);
    }
}

pub(super) fn is_online_audio_id(id: &str) -> bool {
    if id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return true;
    }
    if let Some(rest) = id.strip_prefix("sc_") {
        return !rest.is_empty()
            && rest.len() <= 64
            && rest
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    }
    false
}

pub(super) fn is_downloadable_track(t: &Item) -> bool {
    t.kind == "song" && is_online_audio_id(&t.id)
}

#[derive(Clone)]
struct OnlineMeta {
    id: String,
    title: String,
    artist: String,
    album: String,
    art: String,
    url: String,
    track_num: usize,
    track_total: usize,
}

enum ExportSource {
    Local(PathBuf),
    Online(OnlineMeta),
}

#[cfg(windows)]
fn downloads() -> Option<PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, ptr};
    #[link(name = "shell32")]
    extern "system" {
        fn SHGetKnownFolderPath(
            id: *const u32,
            flags: u32,
            token: usize,
            path: *mut *mut u16,
        ) -> i32;
    }
    #[link(name = "ole32")]
    extern "system" {
        fn CoTaskMemFree(ptr: *mut u16);
    }
    // FOLDERID_Downloads, including directories redirected by the listener.
    const ID: [u32; 4] = [0x374de290, 0x4565123f, 0xc4396491, 0x7b465e92];
    let mut raw = ptr::null_mut();
    unsafe {
        let hr = SHGetKnownFolderPath(ID.as_ptr(), 0, 0, &mut raw);
        if raw.is_null() {
            return None;
        }
        let result = if hr == 0 {
            let mut len = 0;
            while *raw.add(len) != 0 {
                len += 1;
            }
            Some(PathBuf::from(OsString::from_wide(
                std::slice::from_raw_parts(raw, len),
            )))
        } else {
            None
        };
        CoTaskMemFree(raw);
        result
    }
}

#[cfg(not(windows))]
fn downloads() -> Option<PathBuf> {
    Command::new("xdg-user-dir")
        .arg("DOWNLOAD")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| PathBuf::from(s.trim_end()))
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join("Downloads")))
}

fn destination() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    if std::env::var_os("NS_PREVIEW_SPACES").is_some() {
        return Some(std::env::temp_dir().join("Downloads/NkShawa"));
    }
    downloads()
        .filter(|p| p.is_absolute())
        .map(|p| p.join("NkShawa"))
}

fn sanitize_component(title: &str, max_chars: usize, fallback: &str) -> String {
    let clean: String = title
        .chars()
        .take(max_chars)
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let s = clean.trim_matches([' ', '.']);
    if s.is_empty() {
        return fallback.into();
    }
    let first = s.split('.').next().unwrap_or_default().to_ascii_uppercase();
    if matches!(first.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || first.starts_with("COM")
        || first.starts_with("LPT")
    {
        format!("_{s}")
    } else {
        s.to_owned()
    }
}

fn folder_component(title: &str) -> String {
    sanitize_component(title, 54, "Album")
}

fn track_filename(meta: &OnlineMeta) -> String {
    let artist = meta.artist.trim();
    let title = meta.title.trim();
    let raw = if !artist.is_empty() && !title.is_empty() {
        format!("{artist} - {title}")
    } else if !title.is_empty() {
        title.to_owned()
    } else {
        meta.id.clone()
    };
    sanitize_component(&raw, 100, "Track")
}

fn demuxer(file: &Path) -> Option<&'static str> {
    match file.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "ogg" | "opus" => Some("ogg"),
        "wav" => Some("wav"),
        "aac" => Some("aac"),
        "m4a" => Some("mov"),
        "flac" => Some("flac"),
        "mp3" => Some("mp3"),
        "webm" => Some("matroska"),
        _ => None,
    }
}

fn input_checked(file: &Path, allow_cache: bool) -> io::Result<PathBuf> {
    if !file.is_absolute() || demuxer(file).is_none() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let path = file.canonicalize()?;
    if !allow_cache {
        let private = path.components().any(|c| {
            c.as_os_str()
                .eq_ignore_ascii_case(std::ffi::OsStr::new("AudioCache"))
        }) || path.ancestors().any(|p| {
            p.file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case(std::ffi::OsStr::new("Offline")))
                && p.parent()
                    .and_then(Path::file_name)
                    .is_some_and(|n| n.eq_ignore_ascii_case(std::ffi::OsStr::new("Native8")))
        });
        if private {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    if !path.is_file() || demuxer(&path).is_none() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(path)
}

#[cfg(test)]
fn input(file: &Path) -> io::Result<PathBuf> {
    input_checked(file, false)
}

fn cached_online_audio(vid: &str) -> Option<PathBuf> {
    let base = bridge::base();
    for dir in [base.join("Offline"), base.join("AudioCache")] {
        for ext in ["m4a", "mp3", "ogg", "opus", "aac", "wav", "webm"] {
            let p = dir.join(format!("{vid}.{ext}"));
            if p.metadata().is_ok_and(|m| m.is_file() && m.len() > 4096) {
                return Some(p);
            }
        }
    }
    None
}

fn cover_path(art: &str) -> Option<PathBuf> {
    if art.is_empty() || art.contains('/') || art.contains('\\') || art.contains("..") {
        return None;
    }
    let p = bridge::base().join("Covers").join(art);
    if p.metadata().is_ok_and(|m| m.is_file() && m.len() > 128) {
        Some(p)
    } else {
        None
    }
}

struct Partial(PathBuf);
impl Drop for Partial {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

// Never replace an existing file, even when two library folders have the same names.
fn publish(part: &Path, folder: &Path, name: &str) -> io::Result<String> {
    for i in 1..=9999 {
        let filename = if i == 1 {
            format!("{name}.mp3")
        } else {
            format!("{name} ({i}).mp3")
        };
        let path = folder.join(&filename);
        match fs::hard_link(part, &path) {
            Ok(()) => return Ok(filename),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(_) => {
                // FAT/exFAT and cloud-backed folders may not support hard links.
                let mut dst = match File::create_new(&path) {
                    Ok(f) => f,
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(e) => return Err(e),
                };
                let result = File::open(part).and_then(|mut f| io::copy(&mut f, &mut dst));
                drop(dst);
                if let Err(e) = result {
                    let _ = fs::remove_file(path);
                    return Err(e);
                }
                return Ok(filename);
            }
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

fn find_ffmpeg() -> PathBuf {
    let exe_name = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    let home = bridge::home();
    for cand in [home.join(exe_name), home.join("runtime").join(exe_name)] {
        if cand.is_file() {
            return cand;
        }
    }
    PathBuf::from(exe_name)
}

fn run_ffmpeg(
    source: &Path,
    dest: &Path,
    forced_demuxer: Option<&str>,
    meta: Option<&OnlineMeta>,
    cover: Option<&Path>,
    copy_audio: bool,
    stop: &AtomicBool,
) -> io::Result<()> {
    let exe = find_ffmpeg();
    let mut cmd = Command::new(exe);
    cmd.creation_flags(0x08000000).args([
        "-nostdin",
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-xerror",
        "-protocol_whitelist",
        "file",
    ]);
    if let Some(fmt) = forced_demuxer {
        cmd.args(["-f", fmt]);
    }
    cmd.arg("-i").arg(source);
    if let Some(pic) = cover {
        cmd.args(["-protocol_whitelist", "file", "-i"]).arg(pic);
        cmd.args([
            "-map",
            "0:a:0",
            "-map",
            "1:v:0",
            "-c:v",
            "mjpeg",
            "-q:v",
            "3",
            "-metadata:s:v",
            "title=Album cover",
            "-metadata:s:v",
            "comment=Cover (front)",
        ]);
    } else {
        cmd.args(["-map", "0:a:0", "-vn"]);
    }
    if copy_audio {
        cmd.args(["-c:a", "copy"]);
    } else {
        cmd.args(["-c:a", "libmp3lame", "-q:a", "2"]);
    }
    cmd.args(["-map_metadata", "0", "-id3v2_version", "3"]);
    if let Some(m) = meta {
        if !m.title.trim().is_empty() {
            cmd.args(["-metadata", &format!("title={}", m.title.trim())]);
        }
        if !m.artist.trim().is_empty() {
            cmd.args(["-metadata", &format!("artist={}", m.artist.trim())]);
        }
        if !m.album.trim().is_empty() {
            cmd.args(["-metadata", &format!("album={}", m.album.trim())]);
        }
        if m.track_num > 0 {
            let track_tag = if m.track_total > 1 {
                format!("track={}/{}", m.track_num, m.track_total)
            } else {
                format!("track={}", m.track_num)
            };
            cmd.args(["-metadata", &track_tag]);
        }
    }
    cmd.args(["-f", "mp3"]).arg(dest);

    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                io::Error::from(io::ErrorKind::Unsupported)
            } else {
                e
            }
        })?;
    loop {
        if stop.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::ErrorKind::Interrupted.into());
        }
        if let Some(status) = child.try_wait()? {
            if !status.success() {
                return Err(io::ErrorKind::InvalidData.into());
            }
            break;
        }
        thread::sleep(Duration::from_millis(70));
    }
    Ok(())
}

fn export_file(file: &Path, folder: &Path, stop: &AtomicBool) -> io::Result<String> {
    let source = input_checked(file, false)?;
    let name = folder_component(&file.file_stem().unwrap_or_default().to_string_lossy());
    let format = demuxer(&source).ok_or(io::ErrorKind::InvalidInput)?;
    let path = folder.join(format!(".nk-{:016x}.part", rand::random::<u64>()));
    let mut dst = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    let part = Partial(path);
    if format == "mp3" {
        // Preserve MP3 data and embedded artwork without another lossy encode.
        io::copy(&mut File::open(&source)?, &mut dst)?;
        drop(dst);
    } else {
        drop(dst);
        run_ffmpeg(&source, &part.0, Some(format), None, None, false, stop)?;
    }
    if stop.load(Ordering::Relaxed) {
        return Err(io::ErrorKind::Interrupted.into());
    }
    if fs::metadata(&part.0)?.len() == 0 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    publish(&part.0, folder, &name)
}

fn export_online_file(
    file: &Path,
    folder: &Path,
    meta: &OnlineMeta,
    stop: &AtomicBool,
) -> io::Result<String> {
    let source = input_checked(file, true)?;
    let name = track_filename(meta);
    let is_mp3 = demuxer(&source) == Some("mp3");
    let pic = cover_path(&meta.art);
    let path = folder.join(format!(".nk-{:016x}.part", rand::random::<u64>()));
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    let part = Partial(path);

    // Let FFmpeg auto-detect container format because yt-dlp streams can be m4a/webm/opus/mp3.
    let mut res = run_ffmpeg(
        &source,
        &part.0,
        None,
        Some(meta),
        pic.as_deref(),
        is_mp3,
        stop,
    );
    if res.is_err() && is_mp3 && !stop.load(Ordering::Relaxed) {
        // Some SoundCloud MP3 streams have quirky headers that fail `-c:a copy`; re-encode cleanly.
        res = run_ffmpeg(
            &source,
            &part.0,
            None,
            Some(meta),
            pic.as_deref(),
            false,
            stop,
        );
    }
    if res.is_err() && pic.is_some() && !stop.load(Ordering::Relaxed) {
        // Retry without cover artwork in case the cached thumbnail is corrupt or unsupported.
        res = run_ffmpeg(&source, &part.0, None, Some(meta), None, false, stop);
    }
    if let Err(e) = res {
        if is_mp3 && e.kind() == io::ErrorKind::Unsupported {
            // If FFmpeg is missing and the downloaded stream is already MP3, save raw MP3.
            let mut dst = OpenOptions::new().write(true).truncate(true).open(&part.0)?;
            io::copy(&mut File::open(&source)?, &mut dst)?;
        } else {
            return Err(e);
        }
    }
    if stop.load(Ordering::Relaxed) {
        return Err(io::ErrorKind::Interrupted.into());
    }
    if fs::metadata(&part.0)?.len() == 0 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    publish(&part.0, folder, &name)
}

fn fetch_online_audio(
    vid: &str,
    art_url: &str,
    req_id: u64,
    bridge_tx: Option<&Sender<Value>>,
    pending_fetch: &FetchSlot,
    stop: &AtomicBool,
) -> io::Result<PathBuf> {
    if let Some(hit) = cached_online_audio(vid) {
        return Ok(hit);
    }
    let Some(tx) = bridge_tx else {
        return Err(io::Error::new(
            io::ErrorKind::NotConnected,
            "Background worker is offline",
        ));
    };
    let (reply_tx, reply_rx) = channel();
    {
        let mut slot = pending_fetch.lock().unwrap_or_else(|e| e.into_inner());
        *slot = Some((req_id, reply_tx));
    }
    if tx
        .send(json!({"op": "export_fetch", "id": vid, "req": req_id, "art_url": art_url}))
        .is_err()
    {
        let mut slot = pending_fetch.lock().unwrap_or_else(|e| e.into_inner());
        *slot = None;
        return Err(io::ErrorKind::BrokenPipe.into());
    }
    let started = std::time::Instant::now();
    const FETCH_TIMEOUT: Duration = Duration::from_secs(180);
    loop {
        if stop.load(Ordering::Relaxed) {
            let _ = tx.send(json!({"op": "export_cancel"}));
            let mut slot = pending_fetch.lock().unwrap_or_else(|e| e.into_inner());
            *slot = None;
            return Err(io::ErrorKind::Interrupted.into());
        }
        if started.elapsed() >= FETCH_TIMEOUT {
            let _ = tx.send(json!({"op": "export_cancel"}));
            let mut slot = pending_fetch.lock().unwrap_or_else(|e| e.into_inner());
            if slot.as_ref().is_some_and(|(id, _)| *id == req_id) {
                *slot = None;
            }
            return Err(io::ErrorKind::TimedOut.into());
        }
        match reply_rx.recv_timeout(Duration::from_millis(60)) {
            Ok(Ok(path)) => return Ok(path),
            Ok(Err(msg)) if msg == "cancelled" => {
                return Err(io::ErrorKind::Interrupted.into());
            }
            Ok(Err(msg)) => return Err(io::Error::new(io::ErrorKind::Other, msg)),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                return Err(io::ErrorKind::BrokenPipe.into());
            }
        }
    }
}

impl Player {
    pub(super) fn mp3_control(&mut self, k: &str) {
        match k {
            "mp3-stop" => {
                self.export.stop.store(true, Ordering::Relaxed);
                if let Some(b) = &self.net {
                    b.send(json!({"op": "export_cancel"}));
                }
            }
            "mp3-folder" if self.export.folder.is_dir() => {
                let _ = Command::new(crate::platform::OPEN)
                    .arg(&self.export.folder)
                    .spawn();
            }
            _ => {}
        }
    }

    pub(super) fn mp3_start(&mut self, w: &App, rows: &[Item], group: Option<&str>) {
        if w.get_mp3_busy() {
            w.invoke_show_transfers();
            return;
        }
        let uk = w.global::<Words>().get_code() == "uk";
        let Some(mut folder) = destination() else {
            self.note(
                w,
                if uk {
                    "Тека завантажень недоступна"
                } else {
                    "Downloads folder unavailable"
                },
            );
            return;
        };
        let group_title = group.map(str::to_owned);
        if let Some(title) = group {
            folder.push(folder_component(title));
        }
        let mut seen_local = HashSet::new();
        let mut seen_online = HashSet::new();
        let total = rows.iter().filter(|t| t.track()).count();
        let mut sources: Vec<ExportSource> = Vec::new();
        for t in rows.iter().filter(|t| t.track()) {
            if let Some(local) = self.local_audio(t) {
                if seen_local.insert(local.clone()) {
                    sources.push(ExportSource::Local(PathBuf::from(local)));
                }
            } else if is_downloadable_track(t) && seen_online.insert(t.id.clone()) {
                let track_num = sources.len() + 1;
                sources.push(ExportSource::Online(OnlineMeta {
                    id: t.id.clone(),
                    title: t.title.clone(),
                    artist: t.artist.clone(),
                    album: if !t.album.trim().is_empty() {
                        t.album.clone()
                    } else {
                        group_title.clone().unwrap_or_default()
                    },
                    art: t.art.clone(),
                    url: t.url.clone(),
                    track_num,
                    track_total: total,
                }));
            }
        }
        let choose = group.is_none() && sources.is_empty();
        if sources.is_empty() && !choose {
            self.note(
                w,
                if uk {
                    "У цьому списку немає доступних треків для експорту"
                } else {
                    "No downloadable tracks in this list"
                },
            );
            return;
        }
        let picker = if choose {
            let (tx, rx) = channel();
            bridge::choose(
                "mp3-source".into(),
                tx,
                if uk {
                    "Аудіофайли"
                } else {
                    "Audio files"
                }
                .into(),
                if uk {
                    "Вибери свій файл для збереження у MP3"
                } else {
                    "Select your audio file to save as MP3"
                }
                .into(),
            );
            Some(rx)
        } else {
            None
        };
        let stop = Arc::new(AtomicBool::new(false));
        let pending_fetch = self.export.pending_fetch.clone();
        self.export.next_req = self.export.next_req.wrapping_add(1).max(1);
        let req_base = self.export.next_req * 100_000;
        self.export.folder = folder.clone();
        self.export.stop = stop.clone();
        let bridge_tx = self.net.as_ref().map(bridge::Bridge::sender);
        w.set_mp3_busy(true);
        w.set_mp3_ready(false);
        w.set_mp3_progress(0.);
        w.set_mp3_status(
            if choose {
                if uk {
                    "Вибір файлу…"
                } else {
                    "Choosing a file…"
                }
            } else if uk {
                "Підготовка завантаження…"
            } else {
                "Preparing download…"
            }
            .into(),
        );
        if !choose {
            w.invoke_show_transfers();
        }
        let weak = w.as_weak();
        thread::spawn(move || {
            if let Some(rx) = picker {
                let selected = rx
                    .recv()
                    .ok()
                    .and_then(|v| v["path"].as_str().map(PathBuf::from));
                let Some(path) = selected.filter(|p| p.is_absolute()) else {
                    let _ = weak.upgrade_in_event_loop(|w| {
                        w.set_mp3_busy(false);
                        w.set_mp3_status("".into());
                    });
                    return;
                };
                sources.push(ExportSource::Local(path));
                let _ = weak.upgrade_in_event_loop(|w| w.invoke_show_transfers());
            }
            let mut saved = 0;
            let mut failed = 0;
            let mut missing_encoder = false;
            let mut last_err = String::new();
            let mut exported_entries: Vec<(String, String)> = Vec::new();
            let mut folder_cover_written = false;
            let count = sources.len().max(1);
            for (index, item) in sources.into_iter().enumerate() {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let (display_label, art_key, result) = match item {
                    ExportSource::Local(path) => {
                        let label = path
                            .file_stem()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned();
                        let status = if uk {
                            format!("Експорт {} / {count} · {label}", index + 1)
                        } else {
                            format!("Exporting {} / {count} · {label}", index + 1)
                        };
                        let _ = weak.upgrade_in_event_loop(move |w| {
                            w.set_mp3_status(status.into());
                        });
                        let res = fs::create_dir_all(&folder)
                            .and_then(|_| export_file(&path, &folder, &stop));
                        (label, String::new(), res)
                    }
                    ExportSource::Online(meta) => {
                        let label = track_filename(&meta);
                        let dl_status = if uk {
                            format!("Завантаження {} / {count} · {label}", index + 1)
                        } else {
                            format!("Downloading {} / {count} · {label}", index + 1)
                        };
                        let _ = weak.upgrade_in_event_loop(move |w| {
                            w.set_mp3_status(dl_status.into());
                        });
                        let req_id = req_base + index as u64;
                        let res = match fetch_online_audio(
                            &meta.id,
                            &meta.url,
                            req_id,
                            bridge_tx.as_ref(),
                            &pending_fetch,
                            &stop,
                        ) {
                            Ok(audio_path) => {
                                let conv_status = if uk {
                                    format!("Конвертація у MP3 {} / {count} · {label}", index + 1)
                                } else {
                                    format!("Converting to MP3 {} / {count} · {label}", index + 1)
                                };
                                let _ = weak.upgrade_in_event_loop(move |w| {
                                    w.set_mp3_status(conv_status.into());
                                });
                                fs::create_dir_all(&folder)
                                    .and_then(|_| export_online_file(&audio_path, &folder, &meta, &stop))
                            }
                            Err(e) => Err(e),
                        };
                        (label, meta.art, res)
                    }
                };
                match result {
                    Ok(filename) => {
                        saved += 1;
                        exported_entries.push((display_label, filename));
                        if group_title.is_some() && !folder_cover_written {
                            if let Some(pic) = cover_path(&art_key) {
                                let cover_dest = folder.join("cover.jpg");
                                if !cover_dest.exists() && fs::copy(&pic, &cover_dest).is_ok() {
                                    folder_cover_written = true;
                                }
                            }
                        }
                    }
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => break,
                    Err(e) => {
                        missing_encoder |= e.kind() == io::ErrorKind::Unsupported;
                        let msg = e.to_string();
                        if !msg.is_empty() {
                            last_err = msg;
                        }
                        failed += 1;
                    }
                }
                let _ = weak.upgrade_in_event_loop(move |w| {
                    w.set_mp3_progress((index + 1) as f32 / count as f32);
                    w.set_mp3_status(format!("{} / {count}", index + 1).into());
                });
            }
            if let Some(title) = group_title.as_deref() {
                if !exported_entries.is_empty() {
                    let mut m3u = String::from("#EXTM3U\n");
                    for (label, filename) in &exported_entries {
                        m3u.push_str(&format!("#EXTINF:-1,{label}\n{filename}\n"));
                    }
                    let m3u_path = folder.join(format!("{}.m3u8", folder_component(title)));
                    let _ = fs::write(m3u_path, m3u.as_bytes());
                }
            }
            let denom = total.max(saved + failed);
            let short_err: String = last_err.chars().take(72).collect();
            let text = if missing_encoder {
                if uk {
                    format!("Потрібен FFmpeg · Збережено {saved}/{denom}")
                } else {
                    format!("FFmpeg required · Saved {saved}/{denom}")
                }
            } else if stop.load(Ordering::Relaxed) {
                if uk {
                    format!("Зупинено · Збережено {saved}/{denom}")
                } else {
                    format!("Stopped · Saved {saved}/{denom}")
                }
            } else if failed > 0 && saved == 0 && !short_err.is_empty() {
                if uk {
                    format!("Помилка експорту: {short_err}")
                } else {
                    format!("Export failed: {short_err}")
                }
            } else if failed > 0 {
                if uk {
                    format!("Збережено {saved}/{denom} · Помилок — {failed}")
                } else {
                    format!("Saved {saved}/{denom} · Failed {failed}")
                }
            } else if uk {
                format!("Збережено {saved}/{denom} · Завантаження › NkShawa")
            } else {
                format!("Saved {saved}/{denom} · Downloads › NkShawa")
            };
            let _ = weak.upgrade_in_event_loop(move |w| {
                w.set_mp3_status(text.into());
                w.set_mp3_ready(saved > 0);
                w.set_mp3_busy(false);
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn safe_folder_names() {
        assert_eq!(folder_component(".."), "Album");
        assert_eq!(folder_component("CON"), "_CON");
        assert_eq!(folder_component("Live / session"), "Live _ session");
        assert!(input(Path::new("https://example.invalid/audio.wav")).is_err());
    }

    #[test]
    fn online_id_and_track_names() {
        assert!(is_online_audio_id("dQw4w9WgXcQ"));
        assert!(is_online_audio_id("sc_1a2b3c4d"));
        assert!(!is_online_audio_id("bad"));
        assert!(!is_online_audio_id("sc_"));
        assert!(!is_online_audio_id("https://evil.test/track"));
        let meta = OnlineMeta {
            id: "dQw4w9WgXcQ".into(),
            title: "Never / Gonna".into(),
            artist: "Rick:Astley".into(),
            album: "".into(),
            art: "".into(),
            url: "".into(),
            track_num: 1,
            track_total: 1,
        };
        assert_eq!(track_filename(&meta), "Rick_Astley - Never _ Gonna");
    }

    #[test]
    fn copy_preserves_bytes_existing_files_and_cancel() {
        let dir = std::env::temp_dir().join(format!("nk-export-{}", rand::random::<u64>()));
        fs::create_dir(&dir).unwrap();
        let song = dir.join("track.mp3");
        fs::write(&song, b"ID3test").unwrap();
        export_file(&song, &dir, &AtomicBool::new(false)).unwrap();
        let copy = dir.join("track (2).mp3");
        assert_eq!(fs::read(&copy).unwrap(), b"ID3test");
        assert!(export_file(&song, &dir, &AtomicBool::new(true)).is_err());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        fs::remove_file(copy).unwrap();
        fs::remove_file(song).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
