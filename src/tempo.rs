//! Streaming waveform-similarity overlap-add. Indices are sample frames.
//! Only the decode worker searches for a splice, never the audio callback.
#[derive(Default)]
pub struct Tempo {
    buf: Vec<f32>,
    tail: Vec<f32>,
    cursor: f64,
    exhausted: bool,
}
impl Tempo {
    pub fn read(
        &mut self,
        ch: usize,
        hz: usize,
        speed: f32,
        mut pull: impl FnMut(usize) -> Vec<f32>,
    ) -> Vec<f32> {
        let hop = (hz / 50).max(2);
        let overlap = hop / 2;
        let radius = hop / 3;
        if speed == 1. && self.buf.is_empty() && self.tail.is_empty() {
            return pull(5 * hop * ch);
        }
        let mut out = Vec::with_capacity(5 * hop * ch);
        for _ in 0..5 {
            let center = self.cursor.round() as usize;
            let need = (center + radius + hop + overlap) * ch;
            if !self.exhausted && self.buf.len() < need {
                let chunk = pull(need - self.buf.len());
                self.buf.extend(chunk);
                self.exhausted = self.buf.len() < need;
            }
            let frames = self.buf.len() / ch;
            if center >= frames {
                break;
            }
            let mut best = center;
            if !self.tail.is_empty() && frames >= center + hop + overlap {
                let mut score = f64::NEG_INFINITY;
                for at in
                    center.saturating_sub(radius)..=(center + radius).min(frames - hop - overlap)
                {
                    let mut ab = 0.;
                    let mut energy = 1e-15;
                    for j in (0..overlap).step_by(4) {
                        let a = self.tail[j * ch] as f64;
                        let b = self.buf[(at + j) * ch] as f64;
                        ab += a * b;
                        energy += a * a + b * b;
                    }
                    let value = 2. * ab / energy - 0.00001 * center.abs_diff(at) as f64;
                    if value > score {
                        best = at;
                        score = value;
                    }
                }
            }
            let n = hop
                .min(((frames - center) as f32 / speed).ceil() as usize)
                .min(frames - best);
            let old = out.len();
            out.extend_from_slice(&self.buf[best * ch..(best + n) * ch]);
            for (j, (x, &prev)) in out[old..].iter_mut().zip(&self.tail).enumerate() {
                *x = prev + (*x - prev) * (j / ch) as f32 / overlap as f32;
            }
            self.tail.clear();
            if frames >= best + n + overlap {
                self.tail
                    .extend_from_slice(&self.buf[(best + n) * ch..(best + n + overlap) * ch]);
            }
            self.cursor += n as f64 * speed as f64;
            let drop = (self.cursor as usize).saturating_sub(radius).min(frames);
            self.buf.drain(..drop * ch);
            self.cursor -= drop as f64;
        }
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pitch_and_length() {
        for speed in [0.75, 1., 1.25, 1.5] {
            let mut t = Tempo::default();
            let mut src = (0..48000)
                .flat_map(|i| [(std::f32::consts::TAU * 440. * i as f32 / 48000.).sin(); 2]);
            let mut out = Vec::new();
            loop {
                let v = t.read(2, 48000, speed, |n| src.by_ref().take(n).collect());
                if v.is_empty() {
                    break;
                }
                out.extend(v);
            }
            let seconds = out.len() as f32 / 96000.;
            assert!((seconds * speed - 1.).abs() < 0.002);
            let freq = out
                .windows(3)
                .step_by(2)
                .filter(|w| w[0] <= 0. && w[2] > 0.)
                .count() as f32
                / seconds;
            assert!((freq - 440.).abs() < 4., "{speed} {freq}");
        }
    }
}
