use super::*;
#[cfg(windows)]
use slint::winit_030::WinitWindowAccessor;
use std::sync::atomic::AtomicBool;
#[cfg(windows)]
use std::sync::atomic::Ordering;
pub static READY: AtomicBool = AtomicBool::new(false);
#[cfg(windows)]
mod win_tray {
use super::*;
type H = isize;
use crate::hotkeys::{GetMessageW, Msg};
#[repr(C)]
struct Icon {
    size: u32,
    hwnd: H,
    id: u32,
    flags: u32,
    event: u32,
    icon: H,
    tip: [u16; 128],
    state: u32,
    mask: u32,
    info: [u16; 256],
    timeout: u32,
    title: [u16; 64],
    info_flags: u32,
    guid: [u32; 4],
    balloon: H,
}
#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(p: H, own: i32, n: *const u16) -> H;
    fn GetLastError() -> u32;
    fn GetModuleHandleW(name: H) -> H;
}
#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(op: u32, data: *const Icon) -> i32;
}
#[link(name = "user32")]
extern "system" {
    fn CreateWindowExW(
        ex: u32,
        c: *const u16,
        n: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: H,
        menu: H,
        module: H,
        p: H,
    ) -> H;
    fn FindWindowW(c: *const u16, n: *const u16) -> H;
    fn PostMessageW(hwnd: H, id: u32, wp: usize, lp: H) -> i32;
    fn DispatchMessageW(m: *const Msg) -> H;
    fn LoadIconW(h: H, n: usize) -> H;
    fn RegisterWindowMessageW(n: *const u16) -> u32;
    fn CreatePopupMenu() -> H;
    fn AppendMenuW(m: H, f: u32, id: usize, t: *const u16) -> i32;
    fn DestroyMenu(m: H) -> i32;
    fn GetCursorPos(p: *mut [i32; 2]) -> i32;
    fn SetForegroundWindow(h: H) -> i32;
    fn TrackPopupMenu(m: H, f: u32, x: i32, y: i32, r: i32, h: H, p: H) -> i32;
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
const TRAY: u32 = 0x8007;
const SHOW: u32 = TRAY + 1;
const END: u32 = TRAY + 2;
fn title() -> Vec<u16> {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    bridge::base().hash(&mut hash);
    wide(&format!("NkShawa.Ripple.{:x}", hash.finish()))
}
pub fn first() -> bool {
    if cfg!(feature = "lab") {
        return true;
    }
    unsafe {
        // Keep the handle until process termination, including the final settings write.
        let h = CreateMutexW(0, 0, title().as_ptr());
        if h != 0 && GetLastError() == 183 {
            for _ in 0..40 {
                let target = FindWindowW(wide("STATIC").as_ptr(), title().as_ptr());
                if target != 0 {
                    PostMessageW(target, SHOW, 0, 0);
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            return false;
        }
    }
    true
}
pub struct Tray(H);
impl Drop for Tray {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                PostMessageW(self.0, END, 0, 0);
            }
        }
    }
}
pub fn start(w: &App) -> Tray {
    if cfg!(feature = "lab") {
        return Tray(0);
    }
    let app = w.as_weak();
    let labels = [
        "Show NkShawa",
        "Previous",
        "Play / pause",
        "Next",
        "Lyrics",
        "Queue",
        "Quit",
    ]
    .map(|s| wide(&language::text(w, s)));
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || unsafe {
        let module = GetModuleHandleW(0);
        let hwnd = CreateWindowExW(
            0,
            wide("STATIC").as_ptr(),
            title().as_ptr(),
            0x80000000,
            0,
            0,
            0,
            0,
            0,
            0,
            module,
            0,
        );
        if hwnd == 0 {
            return;
        }
        let mut data: Icon = std::mem::zeroed();
        data.size = std::mem::size_of::<Icon>() as u32;
        data.hwnd = hwnd;
        data.id = 1;
        data.flags = 7;
        data.event = TRAY;
        data.icon = LoadIconW(module, 1);
        if data.icon == 0 {
            data.icon = LoadIconW(0, 32512);
        }
        for (a, b) in data.tip.iter_mut().zip("NkShawa · Ripple".encode_utf16()) {
            *a = b;
        }
        let taskbar = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
        READY.store(Shell_NotifyIconW(0, &data) != 0, Ordering::Release);
        let _ = tx.send(hwnd);
        let mut m: Msg = std::mem::zeroed();
        while GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {
            let choice = match m.message {
                END => break,
                SHOW => 1,
                TRAY if m.l_param == 0x202 => 1,
                TRAY if m.l_param == 0x205 => {
                    let menu = CreatePopupMenu();
                    for (i, t) in labels.iter().enumerate() {
                        if i == 1 || i == 6 {
                            AppendMenuW(menu, 0x800, 0, std::ptr::null());
                        }
                        AppendMenuW(menu, 0, i + 1, t.as_ptr());
                    }
                    let mut pt = [0; 2];
                    GetCursorPos(&mut pt);
                    SetForegroundWindow(hwnd);
                    let result = TrackPopupMenu(menu, 0x102, pt[0], pt[1], 0, hwnd, 0);
                    DestroyMenu(menu);
                    PostMessageW(hwnd, 0, 0, 0);
                    result
                }
                id if id == taskbar && id != 0 => {
                    READY.store(Shell_NotifyIconW(0, &data) != 0, Ordering::Release);
                    1
                }
                _ => {
                    DispatchMessageW(&m);
                    continue;
                }
            };
            if choice > 0 {
                let _ = app.upgrade_in_event_loop(move |w| {
                    if choice == 7 {
                        let _ = slint::quit_event_loop();
                        return;
                    }
                    if matches!(choice, 1 | 5 | 6) {
                        w.window().with_winit_window(|v| {
                            v.set_visible(true);
                            v.set_minimized(false);
                            v.focus_window();
                        });
                    }
                    if (2..=6).contains(&choice) {
                        w.invoke_act(
                            ["", "", "prev", "play", "next", "lyrics", "queue"][choice as usize]
                                .into(),
                            0,
                        );
                    }
                });
            }
        }
        Shell_NotifyIconW(2, &data);
    });
    Tray(rx.recv().unwrap_or_default())
}
}
#[cfg(windows)]
pub use win_tray::{first,start};
#[cfg(not(windows))]
pub fn first() -> bool {
    if cfg!(feature = "lab") { return true; }
    static INSTANCE: std::sync::OnceLock<std::fs::File> = std::sync::OnceLock::new();
    let file = match std::fs::OpenOptions::new().create(true).truncate(false)
        .read(true).write(true).open(bridge::base().join("app.lock")) {
        Ok(file) => file,
        Err(err) => { eprintln!("NkShawa lock: {err}"); return false; }
    };
    if let Err(err) = file.try_lock() {
        #[cfg(target_os = "linux")]
        {
            let _ = crate::linux_desktop::runtime::notify_existing_instance(&bridge::base());
        }
        eprintln!("NkShawa: {err}");
        return false;
    }
    INSTANCE.set(file).is_ok()
}
#[cfg(not(windows))]
pub fn start(_: &App) {}
pub fn latin(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        let part = match c.to_lowercase().next().unwrap_or(c) {
            'а' => "a",
            'б' => "b",
            'в' => "v",
            'г' => "h",
            'ґ' => "g",
            'д' => "d",
            'е' => "e",
            'є' => "ye",
            'ё' => "yo",
            'ж' => "zh",
            'з' => "z",
            'и' => "y",
            'і' => "i",
            'ї' => "yi",
            'й' => "y",
            'к' => "k",
            'л' => "l",
            'м' => "m",
            'н' => "n",
            'о' => "o",
            'п' => "p",
            'р' => "r",
            'с' => "s",
            'т' => "t",
            'у' => "u",
            'ў' => "ŭ",
            'ф' => "f",
            'х' => "kh",
            'ц' => "ts",
            'ч' => "ch",
            'ш' => "sh",
            'щ' => "shch",
            'ю' => "yu",
            'я' => "ya",
            'ы' => "y",
            'ь' | 'ъ' => "",
            'э' => "e",
            'ђ' => "đ",
            'ј' => "j",
            'љ' => "lj",
            'њ' => "nj",
            'ћ' => "ć",
            'џ' => "dž",
            _ => {
                out.push(c);
                continue;
            }
        };
        if c.is_uppercase() && !part.is_empty() {
            let mut it = part.chars();
            out.extend(it.next().unwrap().to_uppercase());
            out.extend(it)
        } else {
            out.push_str(part)
        }
    }
    out
}
use crate::platform::CommandExt;
use std::{
    io::{Read, Write},
    path::PathBuf,
    process::{Child, Stdio},
    sync::{Arc, Mutex},
};
fn folder() -> PathBuf {
    bridge::base().join("Studio")
}
fn dirs() {
    for dir in ["Backgrounds", "Playlists", "Themes"] {
        let _ = fs::create_dir_all(folder().join(dir));
    }
}
pub fn apply_color(w: &App, hex: &str) -> bool {
    let h = hex.trim().trim_start_matches('#');
    if h.is_empty() {
        w.set_colored(false);
        w.set_hex_color("".into());
        return true;
    }
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return false;
    }
    let v = u32::from_str_radix(h, 16).unwrap();
    w.set_chosen(Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8));
    w.set_colored(true);
    w.set_hex_color(format!("#{h}").into());
    true
}
thread_local! {
 static PALETTE:RefCell<[u8;3]>=RefCell::new([193,168,246]);
 static VIDEO:RefCell<Option<Movie>>=RefCell::new(None);
}
pub fn cover(w: &App, img: &image::RgbaImage) {
    let mut sums = [0u64; 3];
    let mut total = 0;
    for p in img.pixels().step_by(7) {
        let [r, g, b, a] = p.0;
        if a < 128 {
            continue;
        }
        let weight = (r.max(g).max(b) - r.min(g).min(b)) as u64 + 1;
        total += weight;
        for (s, c) in sums.iter_mut().zip([r, g, b]) {
            *s += weight * c as u64;
        }
    }
    if total == 0 {
        return;
    }
    PALETTE.with(|v| *v.borrow_mut() = sums.map(|s| (s / total) as u8));
    if w.get_theme_sync() {
        theme(w);
    }
}
fn theme(w: &App) {
    dirs();
    let [r, g, b] = PALETTE.with(|v| *v.borrow());
    let [x, y, z] = [r, g, b].map(|v| v / 5 + 12);
    let css=format!("/**\n * @name NkShawa Ripple\n * @author NkShawa\n * @version 1.0.0\n * @description Album palette\n */\n.theme-dark, .theme-light {{ --background-primary: rgb({x},{y},{z}) !important; --background-base-low: rgb({x},{y},{z}) !important; --background-base-lower: rgb({},{},{}) !important; --brand-500: rgb({},{},{}) !important; }}\n",x-6,y-6,z-6,r/2+110,g/2+110,b/2+110);
    let mut paths = vec![folder().join("Themes")];
    if let Some(app) = std::env::var_os("APPDATA") {
        for name in ["Vencord", "vesktop", "BetterDiscord"] {
            let dir = PathBuf::from(&app).join(name).join("themes");
            if dir.is_dir() {
                paths.push(dir);
            }
        }
    }
    let mut written = 0;
    for dir in paths {
        let f = dir.join("NkShawa-Ripple.theme.css");
        if f.exists()
            && !fs::read_to_string(&f)
                .unwrap_or_default()
                .starts_with("/**\n * @name NkShawa Ripple\n * @author NkShawa\n")
        {
            continue;
        }
        if w.get_theme_sync() {
            if fs::write(f, &css).is_ok() {
                written += 1;
            }
        } else {
            let _ = fs::remove_file(f);
        }
    }
    if w.get_theme_sync() {
        status(
            w,
            if written > 0 {
                "Enable NkShawa Ripple in Discord themes"
            } else {
                "Could not write theme"
            },
        );
    }
}
struct Movie {
    key: i32,
    child: Option<Child>,
    latest: Arc<Mutex<Option<Vec<u8>>>>,
}
impl Drop for Movie {
    fn drop(&mut self) {
        if let Some(c) = self.child.as_mut() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}
pub fn stop_movie() {
    VIDEO.with(|v| {
        v.borrow_mut().take();
    });
}
fn start_video(w: &App) -> Movie {
    let mut m = Movie {
        key: w.get_track_id(),
        child: None,
        latest: Default::default(),
    };
    dirs();
    let mut paths = fs::read_dir(folder().join("Backgrounds"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && matches!(
                    p.extension()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase()
                        .as_str(),
                    "mp4" | "webm" | "mkv"
                )
        })
        .collect::<Vec<_>>();
    paths.sort();
    if paths.is_empty() {
        status(w, "Add MP4 or WebM files to Backgrounds");
        return m;
    }
    let song = w.get_song();
    let name = song.title.to_lowercase();
    let path = paths
        .iter()
        .find(|p| {
            p.file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase()
                == name
        })
        .unwrap_or(&paths[m.key as usize % paths.len()]);
    let mut cmd = Command::new(if cfg!(windows) {"ffmpeg.exe"} else {"ffmpeg"});
    if let Ok(mut c) = cmd
        .creation_flags(0x08000000)
        .args([
            "-nostdin",
            "-v",
            "error",
            "-stream_loop",
            "-1",
            "-re",
            "-protocol_whitelist",
            "file",
            "-threads",
            "2",
            "-i",
        ])
        .arg(path)
        .args([
            "-an",
            "-sn",
            "-dn",
            "-vf",
            "fps=15,scale=640:360:force_original_aspect_ratio=increase,crop=640:360",
            "-pix_fmt",
            "rgba",
            "-f",
            "rawvideo",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        let mut pipe = c.stdout.take().unwrap();
        let frames = m.latest.clone();
        std::thread::spawn(move || loop {
            let mut data = vec![0; 640 * 360 * 4];
            if pipe.read_exact(&mut data).is_err() {
                break;
            }
            *frames.lock().unwrap() = Some(data);
        });
        m.child = Some(c);
    } else {
        status(w, "FFmpeg not found");
    }
    m
}
pub fn movie(w: &App) {
    if !w.get_cinema() || !w.get_playing() || !w.get_motion() || w.get_mini() {
        stop_movie();
        if w.get_frame().size().width > 0 {
            w.set_frame(Default::default())
        }
        return;
    }
    VIDEO.with(|v| {
        let mut slot = v.borrow_mut();
        if slot.as_ref().is_none_or(|m| m.key != w.get_track_id()) {
            slot.take();
            w.set_frame(Default::default());
            *slot = Some(start_video(w));
        }
        let m = slot.as_mut().unwrap();
        if let Some(c) = m.child.as_mut() {
            if let Ok(Some(_)) = c.try_wait() {
                m.child = None;
                status(w, "Video could not be opened");
            }
        }
        let next = m.latest.lock().unwrap().take();
        if let Some(bytes) = next {
            w.set_frame(Image::from_rgba8(slint::SharedPixelBuffer::<
                slint::Rgba8Pixel,
            >::clone_from_slice(
                &bytes, 640, 360
            )));
        }
    });
}
fn status(w: &App, key: &str) {
    w.set_tool_status(language::text(w, key).into());
}
pub fn action(p: &mut Player, w: &App, k: &str, i: usize) -> bool {
    match k {
        "tray" => w.set_to_tray(!w.get_to_tray()),
        "theme-sync" => {
            w.set_theme_sync(!w.get_theme_sync());
            w.set_tool_status("".into());
            theme(w);
        }
        "cinema" => {
            if w.get_bg_mode()==3 {
                p.customization_action(w,"bg-mode",0);
            } else {
                w.set_cinema(!w.get_cinema());
            }
            w.set_tool_status("".into());
            if w.get_cinema() {
                dirs();
                status(w, "Add MP4 or WebM files to Backgrounds");
            }
        }
        "folder" => {
            dirs();
            let _ = Command::new(crate::platform::OPEN).arg(folder()).spawn();
        }
        "latin" => {
            w.set_latin(!w.get_latin());
            p.studio.refresh_lines(w);
        }
        "color" => {
            let input = w.get_hex_color();
            let value = [
                "dac8ff", "ffa679", "ff93bc", "79dbbd", "86caff", "ffcf65", "",
            ]
            .get(i)
            .copied()
            .unwrap_or(input.as_str());
            if !apply_color(w, value) {
                status(w, "Use #RRGGBB");
                return true;
            }
            p.cfg.color = value.to_string();
            w.set_peach(false);
            w.set_tool_status("".into());
        }
        "import-list" => {
            if w.get_working() {
                return true;
            }
            dirs();
            let req = json!({"op":k,"folder":folder()});
            w.set_working(true);
            status(w, "Working…");
            let tx = p.post.clone();
            std::thread::spawn(move || {
                let home = bridge::home();
                let run = || -> std::io::Result<Value> {
                    let mut child = crate::profiles::worker(home.join(crate::platform::PYTHON))
                        .creation_flags(0x08000000)
                        .args(["-I", "-B", "-X", "utf8"])
                        .arg(home.join("studio_tools.py"))
                        .current_dir(home)
                        .stdin(Stdio::piped())
                        .stdout(Stdio::piped())
                        .stderr(Stdio::null())
                        .spawn()?;
                    child
                        .stdin
                        .take()
                        .unwrap()
                        .write_all(req.to_string().as_bytes())?;
                    let out = child.wait_with_output()?;
                    Ok(serde_json::from_slice(&out.stdout)?)
                };
                let data = run().unwrap_or_else(|_| json!({"error":"Studio tool failed"}));
                let _ = tx.send(json!({"op":"studio-result","data":data,"id":req["id"]}));
            });
        }
        _ => return false,
    }
    p.save();
    true
}
pub fn result(p: &mut Player, w: &App, v: &Value) -> bool {
    if strval(v, "op") != "studio-result" {
        return false;
    }
    w.set_working(false);
    let data = &v["data"];
    if let Some(e) = data["error"].as_str() {
        status(w, e);
        return true;
    }
    if let Some(name) = data["name"].as_str() {
        let mut items =
            serde_json::from_value::<Vec<Item>>(data["rows"].clone()).unwrap_or_default();
        let count = items.len();
        if count == 0 {
            status(w, "No matching songs");
            return true;
        }
        let service = if data["service"] == "Apple Music" {
            "Apple Music"
        } else {
            "Spotify"
        };
        for item in &mut items {
            item.source = service.into();
        }
        let title = format!("{service} · {name}");
        let key = strval(data, "playlist_key");
        let fingerprint = strval(data, "fingerprint");
        let index = services::linked_index(p, service, key);
        if data["automatic"] == true {
            // A local edit, disconnect or newer refresh wins over an in-flight import.
            if index.is_none() || count != data["total"].as_u64().unwrap_or_default() as usize
                || p.cfg.import_links[service][key]["fingerprint"] != data["previous"] {
                return true;
            }
        }
        let mut label = title.clone();
        let mut n = 2;
        while p.cfg.playlists.iter().enumerate().any(|(i,(s, _))| Some(i)!=index && s == &label) {
            label = format!("{title} ({n})");
            n += 1;
        }
        if !key.is_empty() && !fingerprint.is_empty() {
            let ids: Vec<_> = items.iter().map(|row|row.id.as_str()).collect();
            p.cfg.import_links.entry(service.to_string()).or_default().insert(key.to_string(),
                json!({"label":label, "fingerprint":fingerprint, "ids":ids}));
        }
        if let Some(i) = index {
            p.cfg.playlists[i] = (label, items);
        } else {
            p.cfg.playlists.push((label, items));
        }
        p.update_lists(w);
        p.save();
        w.set_tool_status(format!("{} · {count} / {}", title, data["total"]).into());
    } else {
        status(w, "Studio tool failed")
    }
    true
}
