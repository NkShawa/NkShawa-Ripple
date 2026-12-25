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
    let gap = if ring {
        sdf(l.dx, l.dy) - 16.
    } else {
        -l.dx * l.side - w
    };
    let k = neck.width(gap, dt);
    let field = |x: f32, y: f32| {
        let box_d = sdf(x, y);
        if gap >= 26. || k < 0.01 {
            return box_d;
        }
        let src = if ring {
            ((x - l.dx).powi(2) + (y - l.dy).powi(2)).sqrt() - 16.
        } else {
            (x - l.dx) * l.side
        };
        if box_d > k && src >= 0. {
            return box_d;
        }
        let joined = union(box_d, src, k);
        if ring {
            joined.max(-src - 1.)
        } else {
            joined.max(-src)
        }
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
            if f > scale || (!ring && (x - l.dx) * l.side <= 0.) {
                continue;
            }
            let e = (1. + f / 16.).clamp(0., 1.).powi(2);
            let (a, b) = if e > 0. {
                let a = field(x + 0.5, y) - field(x - 0.5, y);
                let b = field(x, y + 0.5) - field(x, y - 0.5);
                let norm = (a * a + b * b).sqrt().max(0.001);
                (a / norm, b / norm)
            } else {
                (0., 0.)
            };
            let light = -0.6 * a - 0.8 * b;
            let hi = (1. + f / 2.5).clamp(0., 1.)
                * (40. + 170. * light.max(0.) + 80. * (-light).max(0.))
                + 40. * e * light.max(0.);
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
            px.r = (0.78 * color[0] as f32 + 22. + hi) as u8;
            px.g = (0.78 * color[1] as f32 + 23. + hi) as u8;
            px.b = (0.78 * color[2] as f32 + 30. + hi) as u8;
            px.a = ((0.5 - f / scale).clamp(0., 1.) * (182. + hi).min(255.)) as u8;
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
        let open = w.get_page() == 0 && w.get_queue_visible();
        for (i, row) in s[1..].iter_mut().enumerate() {
            row.target(
                open,
                0.045 * (if open { i } else { 3 - i }) as f32,
                snap || w.get_page() != 0,
            );
        }
        apply(&w, &s);
        if timer.running() || !s.iter().any(Spring::moving) {
            return;
        }
        let (wt, win, states) = (weak_timer.clone(), weak.clone(), springs.clone());
        let last = std::cell::Cell::new(Instant::now());
        timer.start(TimerMode::Repeated, Duration::from_millis(12), move || {
            let Some(w) = win.upgrade() else { return };
            let dt = last
                .replace(Instant::now())
                .elapsed()
                .as_secs_f32()
                .min(0.05);
            let mut s = states.borrow_mut();
            for (i, row) in s.iter_mut().enumerate() {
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
    fn separation_threshold() {
        assert!(union(5., 5., 26.) < 0.);
        assert!(union(7., 7., 26.) > 0.);
        assert_eq!(union(0., 0., 0.), 0.);
        assert_eq!(rounded(0., -14., 26., 14., 14.), 0.);
    }
}
