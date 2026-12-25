//! Damped motion in seconds. Reverse only the destination, preserving velocity.
#[derive(Default, Clone, Copy)]
pub struct Spring {
    pub p: f32,
    v: f32,
    goal: f32,
    delay: f32,
}
impl Spring {
    pub fn target(&mut self, open: bool, delay: f32, snap: bool) {
        let dest = if open { 1. } else { 0. };
        if snap {
            *self = Self {
                p: dest,
                goal: dest,
                ..Default::default()
            };
        } else if self.goal != dest {
            self.delay = if self.p == self.goal { delay } else { 0. };
            self.goal = dest;
        }
    }
    pub fn moving(&self) -> bool {
        self.p != self.goal || self.v != 0.
    }
    pub fn step(&mut self, dt: f32, panel: bool) {
        if !self.moving() {
            return;
        }
        let h = (dt - self.delay).max(0.) / 4.;
        self.delay = (self.delay - dt).max(0.);
        let (w, z) = if panel { (13., 0.73) } else { (14.5, 0.72) };
        for _ in 0..4 {
            self.v += h * (w * w * (self.goal - self.p) - 2. * z * w * self.v);
            self.p += h * self.v;
            if self.p < 0. || self.p > 1. {
                self.p = self.p.clamp(0., 1.);
                self.v = 0.;
            }
            // Slint clips the phase to [0,1]. A hidden overshoot would otherwise
            // revive a dismissed overlay when the spring crosses back into view.
            if (self.goal == 1. && self.p >= 1.) || (self.goal == 0. && self.p <= 0.) {
                self.p = self.goal;
                self.v = 0.;
                break;
            }
        }
        if (self.p - self.goal).abs() < 0.0005 && self.v.abs() < 0.01 {
            self.p = self.goal;
            self.v = 0.;
        }
    }
}
#[derive(Default)]
pub struct Neck {
    separated: bool,
    decay: f32,
    pub tip: Spring,
    pub source: Spring,
}
impl Neck {
    pub fn width(&mut self, gap: f32, dt: f32) -> f32 {
        if gap > 17. && !self.separated {
            self.separated = true;
            self.tip.v += 190.;
            self.source.v -= 150.;
        }
        if gap < 10. {
            self.separated = false
        }
        let (goal, rate) = if self.separated { (1., 28.) } else { (0., 18.) };
        for _ in 0..4 {
            let h = dt.min(0.033) / 4.;
            for (s, w, z) in [(&mut self.tip, 23., 0.17), (&mut self.source, 19., 0.2)] {
                s.v -= h * (w * w * s.p + 2. * w * z * s.v);
                s.p += h * s.v;
            }
            self.decay += (goal - self.decay) * (rate * dt / 4.).min(1.);
        }
        34. * (1. - self.decay)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeated_reverse_preserves_velocity() {
        let mut s = Spring::default();
        for i in 0..5 {
            let before = (s.p, s.v);
            s.target(i % 2 == 0, 0.045, false);
            assert_eq!(before, (s.p, s.v));
            for _ in 0..7 {
                s.step(0.016, false);
            }
            assert!(s.p > 0. && s.p < 1.);
        }
        for _ in 0..80 {
            s.step(0.016, false);
        }
        assert_eq!(s.p, 1.);
        assert!(!s.moving());
    }
    #[test]
    fn reverse_during_delay_cancels() {
        let mut s = Spring::default();
        s.target(true, 0.135, false);
        s.step(0.045, false);
        s.target(false, 0., false);
        assert!(!s.moving());
    }
    #[test]
    fn settled_surfaces_never_reappear() {
        for panel in [false, true] {
            for fps in [30., 60., 75., 144.] {
                let mut s = Spring::default();
                for open in [true, false] {
                    s.target(open, 0., false);
                    let mut last = s.p;
                    for _ in 0..fps as usize {
                        s.step(1. / fps, panel);
                        assert!((0.0..=1.0).contains(&s.p));
                        assert!(if open { s.p >= last } else { s.p <= last });
                        last = s.p;
                    }
                    assert!(!s.moving());
                }
            }
        }
    }
    #[test]
    fn rapid_reversal_stays_inside_and_settles() {
        for fps in [30., 60., 90., 144.] {
            let mut s = Spring::default();
            for frame in 0..120 {
                if frame % 7 == 0 {
                    let before = (s.p, s.v);
                    s.target(frame % 14 == 0, 0., false);
                    assert_eq!(before, (s.p, s.v));
                }
                s.step(1. / fps, true);
                assert!((0.0..=1.0).contains(&s.p));
            }
            s.target(false, 0., false);
            for _ in 0..fps as usize { s.step(1. / fps, true); }
            assert!(!s.moving());
        }
    }
    #[test]
    fn opposite_impulses_at_break() {
        let mut n = Neck::default();
        n.width(18., 0.013);
        assert!(n.tip.p > 0. && n.source.p < 0.);
        let initial = n.tip.p;
        for _ in 0..120 {
            n.width(14., 0.013);
        }
        assert!(n.tip.p.abs() < 0.05 * initial);
    }
    #[test]
    fn neck_hysteresis() {
        let mut n = Neck::default();
        assert_eq!(n.width(11., 1.), 34.);
        assert_eq!(n.width(18., 1.), 0.);
        assert_eq!(n.width(11., 1.), 0.);
        assert_eq!(n.width(8., 1.), 34.);
    }
}
