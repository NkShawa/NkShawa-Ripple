use image::{imageops::FilterType::Triangle, RgbaImage};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::{
    io::Cursor,
    sync::mpsc::{channel, Receiver, Sender},
    thread,
};
#[path="optics.rs"]
mod optics;
pub(super) type Hero = (RgbaImage, RgbaImage, Palette, optics::Rims, RgbaImage, RgbaImage);
pub struct Art {
    pub key: String,
    pub thumb: RgbaImage,
    pub large: Option<Hero>,
    pub grayscale: Option<RgbaImage>,
}
pub fn img(i: &RgbaImage) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        i.as_raw(),
        i.width(),
        i.height(),
    ))
}
fn monochrome(src: &RgbaImage) -> RgbaImage {
    let mut out = src.clone();
    for p in out.pixels_mut() {
        let y = ((54*p[0] as u32 + 183*p[1] as u32 + 19*p[2] as u32) >> 8) as u8;
        p[0] = y;
        p[1] = y;
        p[2] = y;
    }
    out
}

impl Art {
    pub fn apply(&self, w: &super::App) {
        if let Some((a, c, tones, lens, frost, aurora)) = &self.large {
            let cover = if w.get_mono() { self.grayscale.as_ref().unwrap_or(a) } else { a };
            w.set_carved(img(cover));

            let ink = |[r, g, b]: [u8; 3]| slint::Color::from_rgb_u8(r, g, b);
            w.set_album_light(ink(tones[0]));
            w.set_album_shadow(ink(tones[1]));
            w.set_ambient(img(c));
            w.set_last_wash(w.get_wash());
            w.set_wash(img(&lens.wash));
            w.set_lens_art(img(frost));
            w.set_aurora_art(img(aurora));
            w.set_bar_map(img(&lens.bar));
            w.set_rail_map(img(&lens.rail));
            w.set_sheet_map(img(&lens.sheet));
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
    read_at(key,&super::bridge::base())
}
pub(super) fn read_at(key:&str,base:&std::path::Path) -> Option<image::DynamicImage> {
    if let Some(ident) = key.strip_prefix('!') {
        return Some(image::DynamicImage::ImageRgba8(generated(seed(ident))));
    }
    if key.len() != 36 || !key.bytes().all(|v| v.is_ascii_hexdigit()) {
        return None;
    }
    let bytes = std::fs::read(base.join("Covers").join(key)).ok()?;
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
type Palette = [[u8; 3]; 2];

// Sample once per hero on the artwork worker. Group hues before ranking so
// near-identical shades cannot crowd the second light out of the palette.
fn palette(sample: &RgbaImage) -> Palette {
    let mut bins = [[0f32; 4]; 24];
    for p in sample.pixels() {
        let [r, g, b, alpha] = p.0.map(f32::from);
        let hi = r.max(g).max(b);
        let lo = r.min(g).min(b);
        let chroma = hi - lo;
        if alpha < 96. || hi < 42. || chroma < 18. { continue; }
        let h = if hi == r { (g-b)/chroma }
            else if hi == g { 2. + (b-r)/chroma }
            else { 4. + (r-g)/chroma };
        let bin = &mut bins[(h*4.).round().rem_euclid(24.) as usize];
        let weight = chroma * alpha;
        bin[0] += weight;
        for (k, c) in [r,g,b].into_iter().enumerate() {
            bin[k+1] += weight * (36. + 192. * (c-lo)/chroma);
        }
    }
    let best = |exclude: Option<usize>| (0..24usize)
        .filter(|&i| exclude.is_none_or(|j| (4..=20).contains(&i.abs_diff(j))))
        .max_by(|&i,&j| bins[i][0].total_cmp(&bins[j][0])).unwrap();
    let first = best(None);
    let second = best(Some(first));
    let tone = |i: usize| std::array::from_fn(|k| (bins[i][k+1]/bins[i][0]) as u8);
    if bins[first][0] == 0. { return [[137,164,195],[91,108,148]]; }
    let main = tone(first);
    let fill = if bins[second][0] > bins[first][0]*0.04 { tone(second) }
        else { main.map(|c| (c as f32 * 0.52 + 78.) as u8) };
    [main, fill]
}

pub(super) fn carve(art: &image::DynamicImage) -> Hero {
    let sample=art.resize_exact(96,60,Triangle).to_rgba8();
    let tones=palette(&sample);
    let bg = RgbaImage::from_fn(192, 120, |x,y| {
        let x = x as f32 / 192.;
        let y = y as f32 / 120.;
        let light = |cx:f32,cy:f32| (-4.6*(x-cx).powi(2)-3.4*(y-cy).powi(2)).exp();
        let a = light(0.18,0.08)*0.74 + light(0.91,1.02)*0.36;
        let b = light(0.86,0.22)*0.66 + light(0.1,0.92)*0.26;
        let mut rgb = [10u8,14,30,255];
        for k in 0..3 {
            rgb[k] = (rgb[k] as f32 + tones[0][k] as f32*a + tones[1][k] as f32*b).min(242.) as u8;
        }
        image::Rgba(rgb)
    });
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
    let lens=optics::Rims::new(&bg);
    // Filter the thumbnail once on the artwork worker. Feed the lens actual
    // album pixels, retaining the dark reading gradient from the fallback.
    let soft=image::imageops::blur(&sample,3.2);
    let frost=RgbaImage::from_fn(192,120,|x,y|{
        let mut p=*lens.wash.get_pixel(x,y);
        let q=soft.get_pixel(x*96/192,y*60/120);
        let amount=0.34-0.18*y as f32/120.;
        for k in 0..3 { p[k]=(p[k] as f32*(1.-amount)+q[k] as f32*amount) as u8; }
        p
    });
    let aurora=optics::aurora(&frost);
    (open, bg, tones, lens, frost, aurora)
}
fn is_hero_job(key: &str, hero: bool) -> bool {
    hero
        && !key.starts_with("station:")
        && !key.starts_with("banner:")
        && !key.starts_with("gallery:")
}
fn enqueue_job(jobs: &mut std::collections::VecDeque<(String, bool)>, job: (String, bool)) {
    if is_hero_job(&job.0, job.1) {
        jobs.retain(|(k, h)| !is_hero_job(k, *h));
        jobs.push_front(job);
    } else if job.1 {
        jobs.push_front(job);
    } else {
        jobs.push_back(job);
    }
}
fn has_newer_hero(jobs: &std::collections::VecDeque<(String, bool)>, current_key: &str) -> bool {
    jobs.iter().any(|(k, h)| is_hero_job(k, *h) && k != current_key)
}
pub fn worker(mono: std::sync::Arc<std::sync::atomic::AtomicBool>) -> (Sender<(String, bool)>, Receiver<Art>) {
    let (tx, queue) = channel::<(String, bool)>();
    let (out, rx) = channel();
    thread::spawn(move || {
        let mut jobs = std::collections::VecDeque::new();
        loop {
            if jobs.is_empty() {
                let Ok(first) = queue.recv() else { break };
                enqueue_job(&mut jobs, first);
            }
            for j in queue.try_iter() {
                enqueue_job(&mut jobs, j);
            }
            let Some((key, hero)) = jobs.pop_front() else {
                continue;
            };
            let mut a = Art {
                key: key.clone(),
                thumb: RgbaImage::new(0, 0),
                large: None,
                grayscale: None,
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
                    for j in queue.try_iter() {
                        enqueue_job(&mut jobs, j);
                    }
                    if !has_newer_hero(&jobs, &key) {
                        let large = carve(&pic);
                        if mono.load(std::sync::atomic::Ordering::Relaxed) {
                            a.grayscale = Some(monochrome(&large.0));
                        }
                        a.large = Some(large);
                    }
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

#[cfg(test)]
mod palette_tests {
    use super::*;
    #[test]
    fn two_lights_ignore_transparent_pixels() {
        let sample = RgbaImage::from_fn(10, 10, |x,_| image::Rgba(match x {
            0..=2 => [205,25,34,255], 3..=4 => [12,48,201,255], _ => [0,255,0,0],
        }));
        let [a,b] = palette(&sample);
        assert!(a[0] > 200 && b[2] > 200 && b[1] < 100);
    }
    #[test]
    fn neutral_cover_keeps_cool_fill() {
        let [a,b] = palette(&RgbaImage::from_pixel(6,6,image::Rgba([90,90,90,255])));
        assert!(a[2] > a[0] && a != b);
    }
    #[test]
    fn enqueue_drops_stale_hero_but_preserves_thumbs_and_special_jobs() {
        let mut jobs = std::collections::VecDeque::new();
        enqueue_job(&mut jobs, ("thumb-1".into(), false));
        enqueue_job(&mut jobs, ("hero-1".into(), true));
        enqueue_job(&mut jobs, ("banner:art-1".into(), true));
        enqueue_job(&mut jobs, ("gallery:art-2".into(), true));
        enqueue_job(&mut jobs, ("station:st-1".into(), false));
        enqueue_job(&mut jobs, ("hero-2".into(), true));
        enqueue_job(&mut jobs, ("hero-3".into(), true));
        enqueue_job(&mut jobs, ("thumb-2".into(), false));

        let items: Vec<(String, bool)> = jobs.into_iter().collect();
        assert_eq!(
            items,
            vec![
                ("hero-3".into(), true),
                ("gallery:art-2".into(), true),
                ("banner:art-1".into(), true),
                ("thumb-1".into(), false),
                ("station:st-1".into(), false),
                ("thumb-2".into(), false),
            ]
        );
    }
    #[test]
    fn has_newer_hero_ignores_same_key_and_non_hero_jobs() {
        let mut jobs = std::collections::VecDeque::new();
        enqueue_job(&mut jobs, ("hero-1".into(), true));
        enqueue_job(&mut jobs, ("banner:art-1".into(), true));
        enqueue_job(&mut jobs, ("gallery:art-2".into(), true));
        enqueue_job(&mut jobs, ("thumb-1".into(), false));
        assert!(!has_newer_hero(&jobs, "hero-1"));

        enqueue_job(&mut jobs, ("hero-2".into(), true));
        assert!(has_newer_hero(&jobs, "hero-1"));
        assert!(!has_newer_hero(&jobs, "hero-2"));
    }
    #[test]
    fn worker_keeps_latest_hero_and_thumbnails() {
        let (tx, rx) = worker(std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)));
        tx.send(("!fast-1".into(), true)).unwrap();
        tx.send(("!fast-2".into(), true)).unwrap();
        tx.send(("!fast-3".into(), true)).unwrap();
        tx.send(("!thumb-a".into(), false)).unwrap();
        tx.send(("!thumb-b".into(), false)).unwrap();
        drop(tx);

        let results: Vec<Art> = rx.iter().collect();
        let latest = results.iter().find(|a| a.key == "!fast-3").expect("latest hero");
        assert_eq!(latest.grayscale.as_ref(), Some(&monochrome(&latest.large.as_ref().unwrap().0)));
        assert_eq!(latest.thumb.dimensions(), (212, 212));
        for k in ["!thumb-a", "!thumb-b"] {
            let thumb = results.iter().find(|a| a.key == k).expect("thumbnail");
            assert!(thumb.large.is_none());
            assert_eq!(thumb.thumb.dimensions(), (212, 212));
        }
    }
}
