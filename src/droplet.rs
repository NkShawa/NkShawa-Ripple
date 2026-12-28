//! One continuous rounded distance field per moving surface. Native text stays sharp.
use super::{
    springs::{Neck, Spring},
    App, Lens,
};
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer, Timer, TimerMode};
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let a = x.abs() - w + r;
    let b = y.abs() - h + r;
    (a.max(0.).powi(2) + b.max(0.).powi(2)).sqrt() + a.max(b).min(0.) - r
}
fn union(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.);
    a.min(b) - h * h / (4. * k.max(0.001))
}
fn raster(l: Lens, ambient: Image, neck: &mut Neck, dt: f32) -> Image {
    let (w, h) = (l.w / 2., l.h / 2.);
    let ring = l.slot == 0;
    let sdf = |x, y| rounded(x, y, w, h, l.radius);
    let phase = l.phase.clamp(0., 1.);
    let give = (std::f32::consts::PI * (phase / if ring { 0.38 } else { 0.55 }).min(1.))
        .sin()
        .max(0.);
    let gap = if ring {
        sdf(l.dx, l.dy) - l.anchor
    } else {
        -l.dx * l.side - w
    };
    if phase < 0.02 || dt > 0.25 {
        *neck = Neck::default();
    }
    let k = neck.width(gap, dt.min(0.033));
    let ripple = neck.tip.p * (1. - phase).min(0.25) * 4. * (h / w.max(1.)).sqrt().min(1.);
    let pull = (if ring { 12. } else { 24. }) * give + neck.source.p;
    let len = (l.dx * l.dx + l.dy * l.dy).sqrt().max(1.);
    let (ux, uy) = if ring {
        (-l.dx / len, -l.dy / len)
    } else {
        (l.side, 0.)
    };
    // Stretch along the release axis and compress perpendicularly.
    // An affine deformation preserves convexity even for long, thin rows.
    let stretch = (ripple / w.max(1.)).clamp(-0.14, 0.14);
    let normal = 1. + stretch;
    let along_delta = 1. / normal - normal;
    let field = |x: f32, y: f32| {
        let shift = (x * ux + y * uy) * along_delta;
        let child = sdf(x * normal + shift * ux, y * normal + shift * uy);
        if gap > 58. {
            return child;
        }
        let (sx, sy) = (x - l.dx, y - l.dy);
        let src = if ring {
            let dist = (sx * sx + sy * sy).sqrt();
            let facing = ((sx * ux + sy * uy) / dist.max(1.)).max(0.);
            dist - l.anchor - pull * facing.powi(6)
        } else {
            let a = (1. - (sy / 49.).powi(2)).max(0.);
            sx * l.side - pull * a.powi(3)
        };
        // Fade the source contribution at the edge of the small moving buffer.
        let falloff = ((gap - 25.) / 33.).clamp(0., 1.);
        let src = src + falloff * 42.;
        if child > 40. {
            return child;
        }
        union(child, src, k)
    };
    let scale = ((l.w + 64.) * (l.h + 64.) / 135000.).sqrt().max(1.);
    let (nx, ny) = (
        ((l.w + 64.) / scale).ceil() as u32,
        ((l.h + 64.) / scale).ceil() as u32,
    );
    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(nx, ny);
    let bg = ambient
        .to_rgba8()
        .filter(|a| a.width() > 0 && a.height() > 0);
    for (j, row) in buf.make_mut_slice().chunks_mut(nx as usize).enumerate() {
        let y = (j as f32 + 0.5) * (l.h + 64.) / ny as f32 - h - 32.;
        for (i, px) in row.iter_mut().enumerate() {
            let x = (i as f32 + 0.5) * (l.w + 64.) / nx as f32 - w - 32.;
            let f = field(x, y);
            let edge = if ring {
                ((x - l.dx).powi(2) + (y - l.dy).powi(2)).sqrt() - l.anchor
            } else {
                (x - l.dx) * l.side
            };
            if f > 18. || edge < -6. {
                continue;
            }
            let e = (1. + f / 16.).clamp(0., 1.).powi(2);
            let (a, b) = if l.optics && e > 0. {
                let a = field(x + 0.5, y) - field(x - 0.5, y);
                let b = field(x, y + 0.5) - field(x, y - 0.5);
                let norm = (a * a + b * b).sqrt().max(0.001);
                (a / norm, b / norm)
            } else {
                (0., 0.)
            };
            let light = -0.6 * a - 0.8 * b;
            let hi = if l.optics {
                (1. + f / 3.).clamp(0., 1.) * (40. + 170. * light.max(0.) + 80. * (-light).max(0.))
                    + 40. * e * light.max(0.)
            } else {
                0.
            };
            let color = bg
                .as_ref()
                .map(|im| {
                    let sample = |p: f32, extent: f32, n: u32| {
                        ((p / extent.max(1.)).clamp(0., 0.99999) * n as f32) as usize
                    };
                    let u = sample(l.cx + x - 14. * e * a, l.screen_w, im.width());
                    let v = sample(l.cy + y - 14. * e * b, l.screen_h, im.height());
                    let c = im.as_slice()[v * im.width() as usize + u];
                    [c.r, c.g, c.b]
                })
                .unwrap_or([75, 65, 118]);
            let luma = 0.21 * color[0] as f32 + 0.72 * color[1] as f32 + 0.07 * color[2] as f32;
            let dim = 1. - 0.38 * ((-f - 3.) / 18.).clamp(0., 1.);
            let channel = |n: usize| {
                let base = 0.26 * color[n] as f32 + 0.74 * luma;
                (dim * (base + 56.) + hi * 0.65) as u8
            };
            px.r = channel(0);
            px.g = channel(1);
            px.b = channel(2);
            let glow = 0.055 * (1. - f.max(0.) / 18.).max(0.).powi(2);
            let alpha = (0.5 - f / scale).clamp(0., 1.).max(glow);
            // Fade the support plane into the artwork instead of showing the tile boundary.
            let mask = if ring {
                1.
            } else {
                let extent = ((h + 30. - y.abs()) / 14.).clamp(0., 1.);
                let plane = ((w + 30. - x.abs()) / 12.).clamp(0., 1.);
                extent * plane
            };
            px.a = ((136. + hi * 0.42) * mask * alpha * (1. + edge / 6.).clamp(0., 1.)) as u8;
        }
    }
    Image::from_rgba8(buf)
}
fn apply(w: &App, s: &[Spring; 5]) {
    w.set_sheet(s[0].p.clamp(0., 1.));
    w.set_buds(super::Buds {
        a: s[1].p,
        b: s[2].p,
        c: s[3].p,
        d: s[4].p,
    });
}
pub fn attach(w: &App) -> Rc<Timer> {
    let necks = RefCell::new(std::array::from_fn::<_, 5, _>(|_| {
        (Neck::default(), Instant::now())
    }));
    w.on_droplet(move |l, ambient| {
        let mut table = necks.borrow_mut();
        let (neck, last) = &mut table[l.slot as usize];
        let dt = last.elapsed().as_secs_f32();
        *last = Instant::now();
        raster(l, ambient, neck, dt)
    });
    let timer = Rc::new(Timer::default());
    let weak_timer = Rc::downgrade(&timer);
    let weak = w.as_weak();
    let springs = Rc::new(RefCell::new([Spring::default(); 5]));
    w.on_retarget(move || {
        let (Some(w), Some(timer)) = (weak.upgrade(), weak_timer.upgrade()) else {
            return;
        };
        let mut s = springs.borrow_mut();
        let snap = !w.get_motion() || w.get_mini();
        s[0].target(w.get_settings_open(), 0., snap);
        let open = w.get_rail_ready();
        for (i, row) in s[1..].iter_mut().enumerate() {
            row.target(
                open,
                (if open { 0.026 } else { 0.022 }) * (if open { i } else { 3 - i }) as f32,
                snap || w.get_page() != 0,
            );
        }
        apply(&w, &s);
        if timer.running() || !s.iter().any(Spring::moving) {
            return;
        }
        let (wt, win, states) = (weak_timer.clone(), weak.clone(), springs.clone());
        let last = std::cell::Cell::new(Instant::now());
        timer.start(TimerMode::Repeated, Duration::from_millis(crate::display::period_ms(&w)), move || {
            let Some(w) = win.upgrade() else { return };
            let dt = last
                .replace(Instant::now())
                .elapsed()
                .as_secs_f32()
                .min(0.05);
            let mut s = states.borrow_mut();
            for (i, row) in s.iter_mut().enumerate() {
                let dt=dt*w.get_anim_speed().clamp(0.5,1.8);
                row.step(if w.get_soft_motion() { dt / 1.22 } else { dt }, i == 0);
            }
            apply(&w, &s);
            if !s.iter().any(Spring::moving) {
                if let Some(t) = wt.upgrade() {
                    t.stop()
                }
            }
        });
    });
    w.invoke_retarget();
    timer
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detached_rows_are_visible_in_both_directions() {
        for side in [-1., 1.] {
            let lens = Lens {
                slot: 1,
                w: 60.,
                h: 28.,
                radius: 14.,
                side,
                dx: -90. * side,
                ..Default::default()
            };
            let image = raster(lens, Image::default(), &mut Neck::default(), 0.016);
            let buf = image.to_rgba8().unwrap();
            assert!(buf.as_slice()[46 * 124 + 62].a > 128);
        }
    }
    #[test]
    fn queue_slots_share_one_material() {
        let render = |slot| {
            let lens = Lens {
                slot,
                w: 220.,
                h: 50.,
                radius: 25.,
                dx: -220.,
                side: 1.,
                phase: 0.78,
                optics: true,
                ..Default::default()
            };
            raster(lens, Image::default(), &mut Neck::default(), 0.016)
                .to_rgba8()
                .unwrap()
        };
        let first = render(1);
        for slot in 2..=4 {
            assert_eq!(first.as_bytes(), render(slot).as_bytes());
        }
        let pixels = first.as_slice();
        let width = first.width() as usize;
        for y in 0..first.height() as usize {
            let row = &pixels[y * width..(y + 1) * width];
            if row[80].a > 100 && row[width - 80].a > 100 {
                assert!(row[width / 2].a > 100);
            }
        }
    }
    #[test]
    fn separation_threshold() {
        assert!(union(5., 5., 26.) < 0.);
        assert!(union(7., 7., 26.) > 0.);
        assert_eq!(union(0., 0., 0.), 0.);
        assert_eq!(rounded(0., -14., 26., 14., 14.), 0.);
    }
}
