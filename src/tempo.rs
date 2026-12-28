//! Streaming waveform-similarity overlap-add (WSOLA) with independent speed & pitch control.
//! Indices are sample frames. Only the decode worker searches for a splice, never the audio callback.

#[derive(Default)]
pub struct Tempo {
    buf: Vec<f32>,
    tail: Vec<f32>,
    cursor: f64,
    exhausted: bool,
    resample_buf: Vec<f32>,
    resample_pos: f64,
}

impl Tempo {
    /// Legacy speed-only time-stretch (preserves pitch).
    pub fn read(
        &mut self,
        ch: usize,
        hz: usize,
        speed: f32,
        pull: impl FnMut(usize) -> Vec<f32>,
    ) -> Vec<f32> {
        self.read_wsola(ch, hz, speed.clamp(0.5, 2.0), pull)
    }

    /// Independent speed (`0.5x..2.0x`) and pitch (`-12..+12` semitones) processing.
    /// When `pitch_semitones == 0`, runs pure WSOLA with zero resampling overhead.
    pub fn read_pro(
        &mut self,
        ch: usize,
        hz: usize,
        speed: f32,
        pitch_semitones: f32,
        mut pull: impl FnMut(usize) -> Vec<f32>,
    ) -> Vec<f32> {
        let clamped_speed = speed.clamp(0.5, 2.0);
        let clamped_pitch = pitch_semitones.clamp(-12.0, 12.0);
        if clamped_pitch.abs() < 0.01 {
            self.resample_buf.clear();
            self.resample_pos = 0.0;
            return self.read_wsola(ch, hz, clamped_speed, pull);
        }

        // To achieve independent speed `S` and pitch ratio `P = 2^(semitones/12)`:
        // 1. Time-stretch source by `S / P` via WSOLA (changes duration without changing pitch).
        // 2. Resample WSOLA output with step `P` (shifts pitch by `P` and scales duration by `1/P`,
        //    so final duration ratio is `(S / P) * P = S` and final pitch is `P`!).
        let pitch_ratio = 2.0f64.powf(clamped_pitch as f64 / 12.0);
        let wsola_rate = (clamped_speed as f64 / pitch_ratio).clamp(0.25, 4.0) as f32;
        let hop = (hz / 50).max(2);
        let target_frames = 5 * hop;

        let mut out = Vec::with_capacity(target_frames * ch);
        while out.len() / ch < target_frames {
            let avail_frames = self.resample_buf.len() / ch;
            let needed = (self.resample_pos.ceil() as usize) + 2;
            if avail_frames < needed {
                let more = self.read_wsola(ch, hz, wsola_rate, &mut pull);
                if more.is_empty() {
                    break;
                }
                self.resample_buf.extend_from_slice(&more);
            }
            let avail_frames = self.resample_buf.len() / ch;
            if avail_frames < 2 {
                break;
            }
            while (self.resample_pos as usize) + 1 < avail_frames && out.len() / ch < target_frames {
                let i0 = self.resample_pos as usize;
                let frac = (self.resample_pos - i0 as f64) as f32;
                let base0 = i0 * ch;
                let base1 = (i0 + 1) * ch;
                for c in 0..ch {
                    let a = self.resample_buf[base0 + c];
                    let b = self.resample_buf[base1 + c];
                    out.push(a + (b - a) * frac);
                }
                self.resample_pos += pitch_ratio;
            }
            let consumed = (self.resample_pos as usize).min(avail_frames.saturating_sub(1));
            if consumed > 0 {
                self.resample_buf.drain(..consumed * ch);
                self.resample_pos -= consumed as f64;
            }
        }
        out
    }

    fn read_wsola(
        &mut self,
        ch: usize,
        hz: usize,
        speed: f32,
        mut pull: impl FnMut(usize) -> Vec<f32>,
    ) -> Vec<f32> {
        let hop = (hz / 50).max(2);
        let overlap = hop / 2;
        let radius = hop / 3;
        if (speed - 1.0).abs() < 1e-4 && self.buf.is_empty() && self.tail.is_empty() {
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
        for speed in [0.5, 0.75, 1., 1.25, 1.5, 2.0] {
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
            assert!((seconds * speed - 1.).abs() < 0.015, "speed={speed} sec={seconds}");
            let freq = out
                .windows(3)
                .step_by(2)
                .filter(|w| w[0] <= 0. && w[2] > 0.)
                .count() as f32
                / seconds;
            assert!((freq - 440.).abs() < 8., "{speed} {freq}");
        }
    }

    #[test]
    fn independent_pitch_shift_preserves_duration() {
        for (semitones, expected_hz) in [(12.0f32, 880.0f32), (-12.0f32, 220.0f32)] {
            let mut t = Tempo::default();
            let mut src = (0..48000)
                .flat_map(|i| [(std::f32::consts::TAU * 440. * i as f32 / 48000.).sin(); 2]);
            let mut out = Vec::new();
            loop {
                let v = t.read_pro(2, 48000, 1.0, semitones, |n| src.by_ref().take(n).collect());
                if v.is_empty() {
                    break;
                }
                out.extend(v);
            }
            let seconds = out.len() as f32 / 96000.;
            assert!(
                (seconds - 1.0).abs() < 0.06,
                "semitones={semitones} duration={seconds}"
            );
            let freq = out
                .windows(3)
                .step_by(2)
                .filter(|w| w[0] <= 0. && w[2] > 0.)
                .count() as f32
                / seconds;
            assert!(
                (freq - expected_hz).abs() < 18.0,
                "semitones={semitones} got {freq} Hz expected {expected_hz} Hz"
            );
        }
    }
}
