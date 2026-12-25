//! Small transparent signed-distance sprites. The artwork, controls and text stay native.
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
const STEPS: usize = 40;

fn union(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.);
    a.min(b) - h * h / (4. * k)
}

struct Field {
    ring: bool,
    cx: f32,
    cy: f32,
    r: f32,
    k: f32,
}
impl Field {
    fn new(ring: bool, p: f32) -> Self {
        let t = p * p * (3. - 2. * p);
        let kick = ((t - 0.67) * 10.).clamp(0., std::f32::consts::PI).sin();
        if ring {
            Self {
                ring,
                cx: 100. - 64. * t,
                cy: 24. + 48. * t,
                r: 12. + 9. * t + 2.1 * kick,
                k: 24. - 10. * t.powi(6),
            }
        } else {
            Self {
                ring,
                cx: 8. + 52. * t,
                cy: 30.,
                r: 9. + 12. * t + 1.7 * kick,
                k: 22. - 8. * t.powi(6),
            }
        }
    }
    fn distance(&self, x: f32, y: f32) -> f32 {
        let circle = |a: f32, b: f32| ((x - a).powi(2) + (y - b).powi(2)).sqrt();
        let b = circle(self.cx, self.cy) - self.r;
        if self.ring {
            let radial = circle(100., 24.);
            union(radial - 17., b, self.k).max(9. - radial)
        } else {
            union(x - 8., b, self.k)
        }
    }
    fn render(&self) -> Image {
        let (w, h) = if self.ring { (256, 208) } else { (180, 120) };
        let mut pixels = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);
        for (i, px) in pixels.make_mut_slice().iter_mut().enumerate() {
            let x = (i as u32 % w) as f32 * 0.5 + 0.25;
            let y = (i as u32 / w) as f32 * 0.5 + 0.25;
            let d = self.distance(x, y);
            if d > 0.5 {
                continue;
            }
            let edge = (1. - d.abs() / 1.45).max(0.);
            let bevel = (1. + d / 7.).clamp(0., 1.);
            let nx = self.distance(x + 0.5, y) - self.distance(x - 0.5, y);
            let ny = self.distance(x, y + 0.5) - self.distance(x, y - 0.5);
            let light = (-0.55 * nx - 0.83 * ny).clamp(-1., 1.);
            let spec = light.max(0.).powi(5) * bevel + 0.58 * (-light).max(0.).powi(4) * bevel;
            let warm = (0.5 + 0.5 * (ny - nx)).clamp(0., 1.);
            let fade = if self.ring {
                1.
            } else {
                ((x - 1.) / 10.).clamp(0., 1.) * ((29. - (y - 30.).abs()) / 10.).clamp(0., 1.)
            };
            let alpha = (0.5 - d).clamp(0., 1.) * fade;
            let highlight = 120. * spec + 46. * edge;
            px.r = (152. + 93. * warm + highlight) as u8;
            px.g = (154. + 28. * warm + highlight) as u8;
            px.b = (251. - 89. * warm + highlight) as u8;
            px.a = (alpha * (43. + 103. * edge + 134. * spec + 26. * bevel)) as u8;
        }
        Image::from_rgba8(pixels)
    }
}
pub fn attach(w: &super::App) {
    // A fixed frame table keeps the reverse path identical and bounds memory to 13 MiB.
    let cache = std::cell::RefCell::new(vec![None; 2 * (STEPS + 1)]);
    w.on_droplet(move |ring, phase| {
        let frame = (phase.clamp(0., 1.) * STEPS as f32).round() as usize;
        let i = frame + if ring { STEPS + 1 } else { 0 };
        cache.borrow_mut()[i]
            .get_or_insert_with(|| Field::new(ring, frame as f32 / STEPS as f32).render())
            .clone()
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_necks_split() {
        for ring in [true, false] {
            let mut detached = false;
            for i in 0..=STEPS {
                let field = Field::new(ring, i as f32 / STEPS as f32);
                let (x, y) = if ring { (100., 24.) } else { (8., 30.) };
                let gap = (0..=100).any(|j| {
                    let u = j as f32 / 100.;
                    let dx = (field.cx - x) * u;
                    let dy = (field.cy - y) * u;
                    (!ring || dx * dx + dy * dy > 100.) && field.distance(x + dx, y + dy) > 0.
                });
                assert!(!detached || gap);
                detached = gap;
                if ring {
                    assert!(field.distance(x, y) > 0.);
                }
            }
            assert!(detached);
        }
    }
}
