//! Station artwork is keyed by icon source, not by its position in a search result.
use super::*;
use image::{imageops::FilterType, RgbaImage};
use resvg::{tiny_skia, usvg};
use std::io::Cursor;

const SIDE: u32 = 164;
const MAX_BYTES: usize = 1024 * 1024;

fn valid_key(key: &str) -> bool {
    key.len() == 36 && key.bytes().all(|b| b.is_ascii_hexdigit())
}

pub(super) fn load(key: &str) -> Option<RgbaImage> {
    if !valid_key(key) {
        return None;
    }
    let path = bridge::base().join("Covers").join(key);
    if path.metadata().ok()?.len() > MAX_BYTES as u64 {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    // A damaged third-party icon must not terminate the shared artwork worker.
    std::panic::catch_unwind(|| decode(&bytes)).ok().flatten()
}

fn decode(bytes: &[u8]) -> Option<RgbaImage> {
    if bytes.is_empty() || bytes.len() > MAX_BYTES {
        return None;
    }
    let result = if let Ok(format) = image::guess_format(bytes) {
        use image::ImageFormat::{Ico, Jpeg, Png, WebP};
        if !matches!(format, Ico | Jpeg | Png | WebP) {
            return None;
        }
        let mut reader = image::ImageReader::with_format(Cursor::new(bytes), format);
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(2048);
        limits.max_image_height = Some(2048);
        limits.max_alloc = Some(24 * 1024 * 1024);
        reader.limits(limits);
        reader
            .decode()
            .ok()?
            .resize(SIDE, SIDE, FilterType::Triangle)
            .to_rgba8()
    } else {
        svg(bytes)?
    };
    result.pixels().any(|p| p[3] > 12).then_some(result)
}

fn svg(bytes: &[u8]) -> Option<RgbaImage> {
    if bytes.len() > 128 * 1024 {
        return None;
    }
    let src = std::str::from_utf8(bytes).ok()?;
    let lower = src.to_ascii_lowercase();
    if !lower.contains("<svg")
        || [
            "<!doctype",
            "<!entity",
            "<image",
            "<script",
            "<filter",
            "<pattern",
            "<foreignobject",
            "<use",
            "href=",
            "data:",
        ]
        .iter()
        .any(|s| lower.contains(s))
    {
        return None;
    }
    let options = usvg::Options {
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..Default::default()
    };
    let tree = usvg::Tree::from_str(src, &options).ok()?;
    let size = tree.size();
    let k = SIDE as f32 / size.width().max(size.height());
    let width = (size.width() * k).round().clamp(1.0, SIDE as f32) as u32;
    let height = (size.height() * k).round().clamp(1.0, SIDE as f32) as u32;
    let mut pixmap = tiny_skia::Pixmap::new(width, height)?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(k, k),
        &mut pixmap.as_mut(),
    );
    let mut pixels = pixmap.take();
    for p in pixels.chunks_exact_mut(4) {
        let alpha = p[3] as u32;
        if alpha != 0 && alpha != 255 {
            for c in &mut p[..3] {
                *c = ((*c as u32 * 255 + alpha / 2) / alpha).min(255) as u8;
            }
        }
    }
    RgbaImage::from_raw(width, height, pixels)
}

impl Player {
    pub(super) fn logo_event(&mut self, w: &App, op: &str, v: &Value) {
        let id = strval(v, "id");
        if !valid_key(id) {
            return;
        }
        let key = format!("station:{id}");
        if op == "request_logo" {
            if let Some(img) = self.broadcast.logos.get(id) {
                apply(w, id, img);
            } else if self.net.is_some() && self.pending.insert(key) {
                self.send(w, json!({"op":"station_logo","id":id}));
            }
        } else if self.pending.contains(&key)
            && (v["ok"] != true || self.art.send((key.clone(), false)).is_err())
        {
            self.pending.remove(&key);
        }
    }
}

pub(super) fn apply(w: &App, key: &str, image: &Image) {
    for rows in [w.get_station_hits(), w.get_stations()] {
        for i in 0..rows.row_count() {
            if let Some(mut row) = rows.row_data(i) {
                if row.logo_key.as_str() == key && row.logo.size().width == 0 {
                    row.logo = image.clone();
                    rows.set_row_data(i, row);
                }
            }
        }
    }
    let mut on_air = w.get_live_station();
    if on_air.logo_key.as_str() == key && on_air.logo.size().width == 0 {
        on_air.logo = image.clone();
        w.set_live_station(on_air);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_images_and_non_cache_paths() {
        assert!(!valid_key("../../profile"));
        assert!(load("bad").is_none());
        assert!(decode(b"garbage").is_none());
        assert!(decode(&vec![0; MAX_BYTES + 1]).is_none());
        assert!(decode(
            br#"<svg xmlns="http://www.w3.org/2000/svg"><image href="file:///x"/></svg>"#
        )
        .is_none());
    }

    #[test]
    fn keeps_transparency_and_aspect_ratio() {
        let img = decode(br#"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40"><rect width="80" height="40" fill="red" opacity="0.5"/></svg>"#).unwrap();
        assert_eq!(img.dimensions(), (164, 82));
        assert_eq!(img.get_pixel(21, 21)[0], 255);
        assert!((126..=129).contains(&img.get_pixel(21, 21)[3]));
        assert!(decode(include_bytes!("../assets/icon.ico")).is_some());
        assert!(decode(include_bytes!("../assets/icon.png")).is_some());
    }
}

#[cfg(feature = "lab")]
pub(super) fn check(w: &App) -> slint::Timer {
    let timer = slint::Timer::default();
    let weak = w.as_weak();
    w.window().set_size(LogicalSize::new(1070., 700.));
    w.invoke_select_language("uk".into());
    let mut stage = 0;
    let started = Instant::now();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(600),
        move || {
            let Some(w) = weak.upgrade() else { return };
            if started.elapsed() > Duration::from_secs(23) {
                eprintln!("Station artwork test timed out at {stage}");
                let _ = slint::quit_event_loop();
                return;
            }
            let snap = |i| {
                if let Ok(b) = w.window().take_snapshot() {
                    let _ = image::save_buffer(
                        bridge::home().join(format!("setup-{i}.png")),
                        b.as_bytes(),
                        b.width(),
                        b.height(),
                        image::ColorType::Rgba8,
                    );
                }
            };
            match stage {
                0 => {
                    w.set_query("Радіо".into());
                    w.invoke_act("find".into(), 0);
                }
                1 if w
                    .get_station_hits()
                    .row_data(0)
                    .is_some_and(|r| r.logo.size().width > 0) => {}
                2 => {
                    snap(0);
                    w.set_search_scope(2);
                }
                3 if w
                    .get_station_hits()
                    .row_data(2)
                    .is_some_and(|r| r.logo.size().width > 0) => {}
                4 => {
                    snap(1);
                    w.invoke_act("stations".into(), 0);
                }
                5 if w
                    .get_stations()
                    .row_data(0)
                    .is_some_and(|r| r.logo.size().width > 0) =>
                {
                    snap(2);
                    // Populate the presentation model only. No radio player or stream is started.
                    w.set_live_station(w.get_stations().row_data(0).unwrap());
                }
                6 => {
                    snap(3);
                    w.set_radio_open(false);
                }
                7 => {
                    snap(4);
                    w.set_mini(true);
                    w.window().set_size(LogicalSize::new(390., 570.));
                }
                8 => {
                    snap(5);
                    eprintln!("Station logos OK");
                    let _ = slint::quit_event_loop();
                }
                _ => return,
            }
            stage += 1;
        },
    );
    timer
}
