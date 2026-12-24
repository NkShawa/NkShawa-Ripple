use std::sync::{Arc, Mutex};
pub type Params = [f32; 21];
pub const FLAT: Params = [
    0.5, 0.5, 0.5, 0.5, 0., 0., 0., 0., 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0., 0.,
    0.,
];
pub type Controls = Arc<Mutex<Params>>;
pub struct Filter {
    eq: Vec<[[f32; 2]; 10]>,
    orbit: f32,
    room: Vec<f32>,
    room_idx: usize,
    lo: Vec<f32>,
    hi: Vec<f32>,
    delay: Vec<f32>,
    cursor: usize,
    gain: f32,
    prev: Params,
}
impl Filter {
    pub fn new(ch: usize, hz: usize) -> Self {
        Self {
            eq: vec![[[0.; 2]; 10]; ch],
            orbit: 0.,
            room: vec![0.; (hz * 43 / 1000).max(1) * ch],
            room_idx: 0,
            lo: vec![0.; ch],
            hi: vec![0.; ch],
            delay: vec![0.; (hz * 21 / 100).max(1) * ch],
            cursor: 0,
            gain: 1.,
            prev: FLAT,
        }
    }
    pub fn apply(&mut self, v: &mut [f32], hz: f32, p: Params) {
        if p == FLAT && self.prev == FLAT {
            return;
        }
        let count = v.len().max(1) as f32;
        let rms = (v.iter().map(|x| x * x).sum::<f32>() / count).sqrt();
        let end = if p[5] > 0. && rms > 0.003 {
            (0.15 / rms).clamp(0.45, 2.3)
        } else {
            1.
        };
        let ch = self.lo.len();
        let l = 1. - (-std::f32::consts::TAU * 180. / hz).exp();
        let h = 1. - (-std::f32::consts::TAU * 4200. / hz).exp();
        // Cascaded peaking filters, Q = 1.4. States are per channel.
        let mut bands = Vec::with_capacity(10);
        for (i, hz0) in [
            31.25, 62.5, 125., 250., 500., 1000., 2000., 4000., 8000., 16000.,
        ]
        .into_iter()
        .enumerate()
        {
            let db = (p[8 + i] - 0.5) * 24.;
            if db.abs() < 0.01 || hz0 > hz * 0.48 {
                for v in &mut self.eq {
                    v[i] = [0.; 2];
                }
                continue;
            }
            let angle = std::f32::consts::TAU * hz0 / hz;
            let alpha = angle.sin() / 2.8;
            let gain = 10f32.powf(db / 40.);
            let d = 1. + alpha / gain;
            bands.push((
                i,
                (1. + alpha * gain) / d,
                -2. * angle.cos() / d,
                (1. - alpha * gain) / d,
                (1. - alpha / gain) / d,
            ));
        }
        let mut par = self.prev;
        let delta: Params = std::array::from_fn(|i| (p[i] - par[i]) * ch as f32 / count);
        let step = (end - self.gain) / count;
        for frame in v.chunks_mut(ch) {
            for i in 0..21 {
                par[i] += delta[i]
            }
            if frame.len() == 2 {
                let mid = (frame[0] + frame[1]) * 0.5;
                let side = (frame[0] - frame[1]) * par[3];
                frame[0] = mid * (1. - par[6]) + side;
                frame[1] = mid * (1. - par[6]) - side;
            }
            if frame.len() == 2 && par[18] > 0. {
                let pan = par[18] * self.orbit.sin() * 0.85;
                self.orbit = (self.orbit + 0.8 / hz) % std::f32::consts::TAU;
                frame[0] *= (1. - pan).sqrt();
                frame[1] *= (1. + pan).sqrt();
            }
            for (i, s) in frame.iter_mut().enumerate() {
                self.lo[i] += l * (*s - self.lo[i]);
                self.hi[i] += h * (*s - self.hi[i]);
                let b = self.lo[i];
                let m = self.hi[i] - b;
                let t = *s - self.hi[i];
                let mut x = 2. * (b * par[0] + m * par[1] + t * par[2]);
                for &(band, b0, b1, b2, a2) in &bands {
                    let z = &mut self.eq[i][band];
                    let y = b0 * x + z[0];
                    z[0] = b1 * (x - y) + z[1];
                    z[1] = b2 * x - a2 * y;
                    x = y;
                }
                let space = self.room[self.room_idx];
                self.room[self.room_idx] = x + space * 0.63;
                self.room_idx = (self.room_idx + 1) % self.room.len();
                x += space * par[20] * 0.4;
                if par[19] > 0. {
                    let drive = par[19] * 2.;
                    x = x * (1. + drive) / (1. + drive * x.abs());
                }
                let echo = self.delay[self.cursor];
                self.delay[self.cursor] = x + echo * 0.35;
                self.cursor = (self.cursor + 1) % self.delay.len();
                x += echo * par[4] * 0.6;
                self.gain += step;
                x *= self.gain;
                if par[7] > 0. {
                    x /= 1. + par[7] * x.abs() * 1.5;
                }
                *s = if x.is_finite() { x.clamp(-1., 1.) } else { 0. };
            }
        }
        self.prev = p;
        self.gain = end;
        if p == FLAT {
            self.delay.fill(0.);
            self.room.fill(0.);
            self.lo.fill(0.);
            self.hi.fill(0.);
        }
    }
}
#[test]
fn limits() {
    let mut f = Filter::new(2, 44100);
    let mut v = vec![0.; 10000];
    v[0] = 2.;
    f.apply(&mut v, 44100., [1.; 21]);
    assert!(v.iter().all(|x| x.abs() <= 1.));
}
