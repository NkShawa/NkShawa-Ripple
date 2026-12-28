use crate::App;
use image::{AnimationDecoder, ImageFormat, RgbaImage};
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};
use std::{cell::RefCell, fs, io::Cursor, path::Path, time::Instant};
const NAMES: [&str; 3] = ["avatar.png", "banner.png", "buttons.png"];
const SIZE: [(u32, u32); 3] = [(240, 240), (608, 302), (480, 144)];
const LIMIT: u64 = 16 * 1024 * 1024;
type Clip = Vec<(RgbaImage, u32)>;
#[derive(serde::Serialize, serde::Deserialize, Copy, Clone)]
struct Crop {
    zoom: f32,
    x: f32,
    y: f32,
}
impl Default for Crop {
    fn default() -> Self {
        Self {
            zoom: 1.,
            x: 0.5,
            y: 0.5,
        }
    }
}
fn pixels(v: &RgbaImage) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        v.as_raw(),
        v.width(),
        v.height(),
    ))
}
fn crop(v: &RgbaImage, i: usize, c: Crop) -> RgbaImage {
    let (w, h) = SIZE[i];
    let scale =
        (v.width() as f32 / w as f32).min(v.height() as f32 / h as f32) / c.zoom.clamp(1., 4.);
    let cw = ((w as f32 * scale).round() as u32).clamp(1, v.width());
    let ch = ((h as f32 * scale).round() as u32).clamp(1, v.height());
    let x = ((v.width() - cw) as f32 * c.x.clamp(0., 1.)).round() as u32;
    let y = ((v.height() - ch) as f32 * c.y.clamp(0., 1.)).round() as u32;
    let region = image::imageops::crop_imm(v, x, y, cw, ch).to_image();
    image::imageops::resize(&region, w, h, image::imageops::FilterType::Triangle)
}
fn decode(bytes: &[u8], index: usize) -> Option<Clip> {
    let mut r = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut lim = image::Limits::default();
    lim.max_image_width = Some(8192);
    lim.max_image_height = Some(8192);
    lim.max_alloc = Some(128 << 20);
    let format = r.format()?;
    r.limits(lim);
    if format == ImageFormat::Gif {
        let decoder = image::codecs::gif::GifDecoder::new(Cursor::new(bytes)).ok()?;
        use image::ImageDecoder;
        let (w, h) = decoder.dimensions();
        if u64::from(w) * u64::from(h) > 4_000_000 {
            return None;
        }
        let mut result = vec![];
        let mut count = 0u64;
        let mut mem = 0;
        for f in decoder.into_frames() {
            let f = f.ok()?;
            count += u64::from(w) * u64::from(h);
            if result.len() >= 180 || count > 72_000_000 {
                return None;
            }
            let (a, b) = f.delay().numer_denom_ms();
            let p = f.into_buffer();
            mem += p.as_raw().len();
            if mem > 84 * 1024 * 1024 {
                return None;
            }
            result.push((p, (a / b.max(1)).clamp(30, 10000)));
            if index == 2 {
                break;
            }
        }
        return (!result.is_empty()).then_some(result);
    }
    let im = r.decode().ok()?;
    let im = if im.width().max(im.height()) > 2400 {
        im.thumbnail(2400, 2400)
    } else {
        im
    };
    Some(vec![(im.into_rgba8(), 0)])
}
fn source(path: &Path, i: usize) -> Option<(Vec<u8>, Crop)> {
    if fs::metadata(path).ok()?.len() > LIMIT + 256 {
        return None;
    }
    let b = fs::read(path).ok()?;
    if b.starts_with(b"NSC1") {
        let n = b.iter().take(256).position(|x| *x == b'\n')?;
        let c = serde_json::from_slice(&b[4..n]).ok()?;
        return Some((b[n + 1..].to_vec(), c));
    }
    let _ = i;
    Some((b, Crop::default()))
}
struct Pending {
    bytes: Vec<u8>,
    frames: Clip,
    index: usize,
}
struct Motion {
    frames: Vec<(Image, u32)>,
    at: Instant,
    k: usize,
}
thread_local! {
 static EDIT:RefCell<Option<Pending>>=const{RefCell::new(None)};
 static MOTION:RefCell<[Option<Motion>;2]>=const{RefCell::new([None,None])};
}
fn display(w: &App, i: usize, p: Image) {
    match i {
        0 => w.set_profile_photo(p),
        1 => w.set_banner_art(p),
        _ => w.set_key_art(p),
    }
}
fn mount(w: &App, i: usize, clip: Clip) {
    let frames: Vec<_> = clip.iter().map(|(p, delay)| (pixels(p), *delay)).collect();
    display(
        w,
        i,
        frames.first().map(|p| p.0.clone()).unwrap_or_default(),
    );
    if i < 2 {
        MOTION.with(|m| {
            let mut m = m.borrow_mut();
            m[i] = (frames.len() > 1).then_some(Motion {
                frames,
                at: Instant::now(),
                k: 0,
            });
            w.set_art_animated(m.iter().any(Option::is_some));
        })
    }
}
fn render(frames: Clip, i: usize, c: Crop) -> Clip {
    frames
        .into_iter()
        .map(|(v, d)| (crop(&v, i, c), d))
        .collect()
}
fn path(dir: &Path, i: usize) -> std::path::PathBuf {
    dir.join(NAMES[i]).with_extension("nsc")
}
fn existing(dir: &Path, i: usize) -> std::path::PathBuf {
    let p = path(dir, i);
    if p.exists() {
        p
    } else {
        dir.join(NAMES[i])
    }
}
fn editor(w: &App, i: usize, bytes: Vec<u8>, frames: Clip, c: Crop) {
    w.set_crop_image(pixels(&frames[0].0));
    w.set_crop_kind(i as i32);
    w.set_crop_x(c.x);
    w.set_crop_y(c.y);
    w.set_crop_zoom(c.zoom);
    EDIT.with(|e| {
        *e.borrow_mut() = Some(Pending {
            bytes,
            frames,
            index: i,
        })
    });
    w.set_crop_open(true);
}
fn fail(w: &App) {
    w.set_space_notice(
        if w.get_space_uk() {
            "Перевір зображення (16 МБ), тривалість GIF або доступ до папки"
        } else {
            "Check file (16 MB), GIF length or folder access"
        }
        .into(),
    );
}
pub fn init(w: &App, dir: &Path) {
    if crate::profiles::guest() {
        return;
    }
    let weak = w.as_weak();
    w.on_art_tick(move || {
        if let Some(w) = weak.upgrade() {
            MOTION.with(|m| {
                for (i, f) in m.borrow_mut().iter_mut().enumerate() {
                    if let Some(f) = f {
                        if f.at.elapsed().as_millis() >= f.frames[f.k].1 as u128 {
                            f.k = (f.k + 1) % f.frames.len();
                            f.at = Instant::now();
                            display(&w, i, f.frames[f.k].0.clone());
                        }
                    }
                }
            })
        }
    });
    for i in 0..3 {
        let p = existing(dir, i);
        if !p.exists() {
            continue;
        }
        let weak = w.as_weak();
        std::thread::spawn(move || {
            if let Some((b, c)) = source(&p, i) {
                if let Some(v) = decode(&b, i) {
                    let v = render(v, i, c);
                    let _ = weak.upgrade_in_event_loop(move |w| {
                        if w.get_art_version() & (1 << i) == 0 {
                            mount(&w, i, v)
                        }
                    });
                }
            }
        });
    }
    w.set_profile_status(
        fs::read_to_string(dir.join("profile-status.txt"))
            .unwrap_or_default()
            .chars()
            .take(80)
            .collect::<String>()
            .into(),
    );
    if let Ok(bytes) = fs::read(dir.join("decoration.json")) {
        if let Ok([a, b]) = serde_json::from_slice::<[i32; 2]>(&bytes) {
            w.set_frame_kind(a.clamp(0, 3));
            w.set_effect_kind(b.clamp(0, 3));
        }
    }
}
pub fn decoration(w: &App, dir: &Path) {
    if fs::write(
        dir.join("decoration.json"),
        serde_json::to_vec(&[w.get_frame_kind(), w.get_effect_kind()]).unwrap(),
    )
    .is_err()
    {
        fail(w)
    }
}
pub fn save(w: &App, dir: &Path) {
    if w.get_art_busy() {
        return;
    }
    let Some(p) = EDIT.with(|e| e.borrow_mut().take()) else {
        return;
    };
    let c = Crop {
        zoom: w.get_crop_zoom(),
        x: w.get_crop_x(),
        y: w.get_crop_y(),
    };
    let i = p.index;
    let dest = path(dir, i);
    w.set_crop_open(false);
    w.set_art_busy(true);
    w.set_crop_image(Image::default());
    let weak = w.as_weak();
    std::thread::spawn(move || {
        let clip = render(p.frames, i, c);
        let mut data = b"NSC1".to_vec();
        data.extend(serde_json::to_vec(&c).unwrap());
        data.push(b'\n');
        data.extend(p.bytes);
        let tmp = dest.with_extension("nsc.tmp");
        let ok = fs::write(&tmp, data)
            .and_then(|_| fs::rename(tmp, dest))
            .is_ok();
        let _ = weak.upgrade_in_event_loop(move |w| {
            w.set_art_busy(false);
            if ok {
                w.set_art_version(w.get_art_version() | (1 << i));
                mount(&w, i, clip)
            } else {
                fail(&w)
            }
        });
    });
}
pub fn cancel(w: &App) {
    EDIT.with(|e| e.borrow_mut().take());
    w.set_crop_open(false);
    w.set_crop_image(Image::default())
}
pub fn choose(w: &App, dir: &Path, index: i32, action: &str) {
    let i = index as usize;
    if i >= 3 || w.get_art_busy() {
        return;
    }
    if action == "clear-picture" {
        for f in [path(dir, i), dir.join(NAMES[i])] {
            if f.exists() && fs::remove_file(f).is_err() {
                fail(w);
                return;
            }
        }
        w.set_art_version(w.get_art_version() | (1 << i));
        mount(w, i, vec![]);
        return;
    }
    let edit = action == "recrop";
    let saved = existing(dir, i);
    let (tx, rx) = std::sync::mpsc::channel();
    if !edit {
        crate::bridge::choose(
            "profile-art".into(),
            tx,
            "PNG, JPEG, WebP, GIF".into(),
            "Profile".into(),
        );
    }
    w.set_art_busy(true);
    let weak = w.as_weak();
    std::thread::spawn(move || {
        let f = if edit {
            saved
        } else {
            let raw = rx
                .recv()
                .ok()
                .and_then(|v| v["path"].as_str().map(str::to_owned))
                .unwrap_or_default();
            std::path::PathBuf::from(raw)
        };
        let picked = source(&f, i).and_then(|(b, c)| decode(&b, i).map(|clip| (b, c, clip)));
        let _ = weak.upgrade_in_event_loop(move |w| {
            w.set_art_busy(false);
            if !w.get_space_open() {
                return;
            }
            if let Some((b, c, clip)) = picked {
                editor(&w, i, b, clip, c)
            } else if !f.as_os_str().is_empty() {
                fail(&w)
            }
        });
    });
}

#[cfg(debug_assertions)]
pub fn demo(w: &App) {
    let mut b = vec![];
    {
        let mut enc = image::codecs::gif::GifEncoder::new_with_speed(&mut b, 10);
        for n in 0..2u8 {
            let v = RgbaImage::from_fn(160, 120, |x, y| {
                let dx = x as i32 - 80;
                let dy = y as i32 - 60;
                let r = dx * dx + dy * dy;
                let c = if r < 600 {
                    [246, 217, 168, 255]
                } else if r < 1350 {
                    [52, 33, 99, 255]
                } else if n == 0 {
                    [109, 181, 232, 255]
                } else {
                    [245, 146, 165, 255]
                };
                image::Rgba(c)
            });
            enc.encode_frame(image::Frame::from_parts(
                v,
                0,
                0,
                image::Delay::from_numer_denom_ms(500, 1),
            ))
            .unwrap()
        }
    }
    let frames = decode(&b, 0).unwrap();
    assert_eq!(frames.len(), 2);
    editor(
        w,
        0,
        b,
        frames,
        Crop {
            zoom: 1.12,
            x: 0.46,
            y: 0.5,
        },
    );
}
