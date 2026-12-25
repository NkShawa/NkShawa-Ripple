use image::{imageops::FilterType::Triangle, RgbaImage};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::{
    io::Cursor,
    sync::mpsc::{channel, Receiver, Sender},
    thread,
};
pub struct Art {
    pub key: String,
    pub thumb: RgbaImage,
    pub large: Option<(RgbaImage, RgbaImage)>,
}
pub fn img(i: &RgbaImage) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        i.as_raw(),
        i.width(),
        i.height(),
    ))
}
impl Art {
    pub fn apply(&self, w: &super::App) {
        if let Some((a, c)) = &self.large {
            if w.get_mono(){
                let mut mono=a.clone();
                for p in mono.pixels_mut(){
                    let y=((54*p[0] as u32 + 183*p[1] as u32 + 19*p[2] as u32)>>8) as u8;
                    p[0]=y;p[1]=y;p[2]=y;
                }
                w.set_carved(img(&mono));
            }else{w.set_carved(img(a));}

            w.set_ambient(img(c));
        }
    }
}
pub fn pair(seed: u32) -> ([u8; 3], [u8; 3]) {
    let opts = [
        ([230, 94, 110], [58, 21, 65]),
        ([98, 150, 234], [44, 20, 89]),
        ([153, 115, 245], [64, 28, 111]),
        ([243, 168, 96], [134, 37, 81]),
        ([59, 177, 170], [27, 46, 92]),
        ([225, 114, 167], [55, 28, 73]),
    ];
    opts[seed as usize % opts.len()]
}
pub fn seed(s: &str) -> u32 {
    s.bytes()
        .fold(72u32, |v, b| v.wrapping_mul(31).wrapping_add(b as u32))
}
fn smooth(u: f32) -> f32 {
    let a = u.clamp(0., 1.);
    a * a * (3. - 2. * a)
}
fn generated(seed: u32) -> RgbaImage {
    let (a, b) = pair(seed);
    let alpha = seed as f32 / 10000000.;
    RgbaImage::from_fn(224, 224, |x, y| {
        let x = x as f32 / 224.;
        let y = y as f32 / 224.;
        let wave = (y * 7. + x * 2. + alpha).sin() * 0.16 + (x * 3.8 + alpha).sin() * 0.21 + y;
        let bright = 0.73 + 0.19 * (wave * 9.).cos() + 0.09 * (wave * 13.).sin();
        let mut rgb = [255; 4];
        for k in 0..3 {
            rgb[k] = ((a[k] as f32 * (1. - x) + b[k] as f32 * x) * bright
                + if (wave * 13.).sin() > 0.991 { 60. } else { 0. }) as u8
        }
        image::Rgba(rgb)
    })
}
fn read(key: &str) -> Option<image::DynamicImage> {
    if let Some(ident) = key.strip_prefix('!') {
        return Some(image::DynamicImage::ImageRgba8(generated(seed(ident))));
    }
    if key.len() != 36 || !key.bytes().all(|v| v.is_ascii_hexdigit()) {
        return None;
    }
    let bytes = std::fs::read(super::bridge::base().join("Covers").join(key)).ok()?;
    let mut reader = image::ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4500);
    limits.max_image_height = Some(4500);
    limits.max_alloc = Some(100 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().ok()
}
fn carve(art: &image::DynamicImage) -> (RgbaImage, RgbaImage) {
    let mut bg = art.resize_exact(56, 36, Triangle).blur(6.).to_rgba8();
    for p in bg.pixels_mut() {
        let m = (p[0] as f32 + p[1] as f32 + p[2] as f32) / 3.;
        for i in 0..3 {
            p[i] = (m * 0.86 + 1.6 * (p[i] as f32 - m) + [34., 18., 43.][i]) as u8;
        }
    }
    const N: u32 = 680;
    let mut open = art.resize_to_fill(N, N, Triangle).to_rgba8();

    for (ix, iy, p) in open.enumerate_pixels_mut() {
        let x = (ix as f32 + 0.5) / N as f32;
        let y = (iy as f32 + 0.5) / N as f32;
        let dx = ((x - 0.5).abs() - 0.372).max(0.);
        let dy = ((y - 0.5).abs() - 0.372).max(0.);
        let d = 0.128 - (dx * dx + dy * dy).sqrt();
        let fade = 1.
            - 0.69 * (1. - smooth((y - 0.15) / 0.45)) * (1. - 0.42 * x)
            - 0.25 * smooth((y - 0.68) / 0.32);
        for i in 0..3 {
            p[i] = (p[i] as f32 * fade) as u8
        }
        let alpha = |z: f32| (255. * (z * N as f32 + 0.5).clamp(0., 1.)) as u8;
        p[3] = alpha(d);
    }
    (open, bg)
}
pub fn worker() -> (Sender<(String, bool)>, Receiver<Art>) {
    let (tx, queue) = channel::<(String, bool)>();
    let (out, rx) = channel();
    thread::spawn(move || {
        let mut jobs = std::collections::VecDeque::new();
        loop {
            if jobs.is_empty() {
                let Ok(first) = queue.recv() else { break };
                jobs.push_back(first)
            }
            for j in queue.try_iter() {
                if j.1 {
                    jobs.push_front(j)
                } else {
                    jobs.push_back(j)
                }
            }
            let (key, hero) = jobs.pop_front().unwrap();
            let mut a = Art {
                key: key.clone(),
                thumb: RgbaImage::new(0, 0),
                large: None,
            };
            if let Some(id) = key.strip_prefix("station:") {
                if let Some(pic) = super::station_logo::load(id) {
                    a.thumb = pic;
                }
            } else if let Some(id) = key.strip_prefix("banner:") {
                if let Some(pic) = read(id) {
                    a.thumb = pic.thumbnail(1600, 850).to_rgba8();
                }
            } else if let Some(id) = key.strip_prefix("gallery:") {
                if let Some(pic)=read(id){
                    let side=pic.width().min(pic.height()).min(900);
                    if side>212{a.thumb=pic.resize_to_fill(side,side,Triangle).to_rgba8();}
                }
            } else if let Some(pic) = read(&key) {
                if hero {
                    a.large = Some(carve(&pic))
                }
                a.thumb = pic.resize_to_fill(212, 212, Triangle).to_rgba8();
            }
            if out.send(a).is_err() {
                break;
            }
        }
    });
    (tx, rx)
}
