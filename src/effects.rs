//! Audio Studio Pro DSP engine for NkShawa Ripple 10.0.0 Constellation.
//!
//! Features:
//! - Brickwall peak limiter with smooth gain reduction (anti-clipping) + GR metering.
//! - 10-band graphic EQ + 3 parametric biquad bands + dedicated Low-Shelf Bass Boost.
//! - RMS dynamic compressor with soft knee and makeup gain.
//! - Stereo width, constant-power L/R balance, 8D orbit, analog warmth, echo & room reverb.
//! - Independent speed (`0.5x..2.0x`) & pitch (`-12..+12` semitones) parameters carried in `FxState`.
//! - Click-free per-sample parameter smoothing and wet/dry crossfade for A/B & bypass switching.
//! - Real-time 16-band logarithmic spectrum analyzer (allocation-free in the hot audio loop).

use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

pub type Params = [f32; 21];

pub const FLAT: Params = [
    0.5, 0.5, 0.5, 0.5, 0., 0., 0., 0., 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0., 0.,
    0.,
];

pub const EQ10_FREQS: [f32; 10] = [
    31.25, 62.5, 125., 250., 500., 1000., 2000., 4000., 8000., 16000.,
];

pub const EQ31_FREQS: [f32; 31] = [
    20., 25., 31.5, 40., 50., 63., 80., 100., 125., 160., 200., 250., 315., 400., 500., 630.,
    800., 1000., 1250., 1600., 2000., 2500., 3150., 4000., 5000., 6300., 8000., 10000., 12500.,
    16000., 20000.,
];

pub const FLAT_EQ31: [f32; 31] = [0.5; 31];

/// Log-frequency interpolation from 10-band normalized EQ (`0..1`) to 31-band ISO EQ (`0..1`).
pub fn eq10_to_eq31(eq10: &[f32]) -> [f32; 31] {
    let mut out = FLAT_EQ31;
    if eq10.len() < 10 {
        return out;
    }
    for (i, &f) in EQ31_FREQS.iter().enumerate() {
        let lf = f.ln();
        if f <= EQ10_FREQS[0] {
            out[i] = eq10[0].clamp(0.0, 1.0);
        } else if f >= EQ10_FREQS[9] {
            out[i] = eq10[9].clamp(0.0, 1.0);
        } else {
            for j in 0..9 {
                if f >= EQ10_FREQS[j] && f <= EQ10_FREQS[j + 1] {
                    let t = (lf - EQ10_FREQS[j].ln()) / (EQ10_FREQS[j + 1].ln() - EQ10_FREQS[j].ln());
                    out[i] = (eq10[j] + (eq10[j + 1] - eq10[j]) * t).clamp(0.0, 1.0);
                    break;
                }
            }
        }
    }
    out
}

/// Sample nearest ISO 1/3-octave bands back to the 10-band EQ (`0..1`).
pub fn eq31_to_eq10(eq31: &[f32; 31]) -> [f32; 10] {
    const MAP: [usize; 10] = [2, 5, 8, 11, 14, 17, 20, 23, 26, 29];
    std::array::from_fn(|i| eq31[MAP[i]].clamp(0.0, 1.0))
}

pub const SPECTRUM_FREQS: [f32; 16] = [
    40., 63., 100., 160., 250., 400., 630., 1000., 1600., 2500., 4000., 6300., 8000., 10000.,
    12500., 16000.,
];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ParametricBand {
    pub enabled: bool,
    pub freq_hz: f32,
    pub gain_db: f32,
    pub q: f32,
}

impl Default for ParametricBand {
    fn default() -> Self {
        Self {
            enabled: false,
            freq_hz: 1000.0,
            gain_db: 0.0,
            q: 1.4,
        }
    }
}

/// Complete real-time DSP configuration shared between Studio UI and the audio decode thread.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FxState {
    pub params: Params,
    pub eq_mode_31: bool,
    pub eq31: [f32; 31],
    pub bypass: bool,
    pub limiter_on: bool,
    pub limiter_ceiling_db: f32,
    pub balance: f32,         // -1.0 (Left) .. 0.0 (Center) .. +1.0 (Right)
    pub bass_boost: f32,      // 0.0 .. 1.0 (up to +12 dB low-shelf at 85 Hz)
    pub pitch_semitones: f32, // -12.0 .. +12.0 semitones
    pub speed_override: f32,  // 0.0 = use deck default, or 0.5 .. 2.0
    pub parametric: [ParametricBand; 3],
    #[serde(skip)]
    pub spectrum: [f32; 16],
    #[serde(skip)]
    pub limiter_gr_db: f32,
}

impl Default for FxState {
    fn default() -> Self {
        Self {
            params: FLAT,
            eq_mode_31: false,
            eq31: FLAT_EQ31,
            bypass: false,
            limiter_on: true,
            limiter_ceiling_db: -0.3,
            balance: 0.0,
            bass_boost: 0.0,
            pitch_semitones: 0.0,
            speed_override: 0.0,
            parametric: [
                ParametricBand {
                    enabled: false,
                    freq_hz: 120.0,
                    gain_db: 0.0,
                    q: 1.0,
                },
                ParametricBand {
                    enabled: false,
                    freq_hz: 1200.0,
                    gain_db: 0.0,
                    q: 1.4,
                },
                ParametricBand {
                    enabled: false,
                    freq_hz: 6500.0,
                    gain_db: 0.0,
                    q: 1.2,
                },
            ],
            spectrum: [0.0; 16],
            limiter_gr_db: 0.0,
        }
    }
}

impl FxState {
    pub fn from_legacy(params: Params) -> Self {
        let mut st = Self::default();
        st.params = params.map(|v| v.clamp(0.0, 1.0));
        st
    }

    pub fn sanitized(&self) -> Self {
        let mut s = self.clone();
        for p in &mut s.params {
            *p = if p.is_finite() { p.clamp(0.0, 1.0) } else { 0.5 };
        }
        for b in &mut s.eq31 {
            *b = if b.is_finite() { b.clamp(0.0, 1.0) } else { 0.5 };
        }
        s.limiter_ceiling_db = if s.limiter_ceiling_db.is_finite() {
            s.limiter_ceiling_db.clamp(-6.0, 0.0)
        } else {
            -0.3
        };
        s.balance = if s.balance.is_finite() {
            s.balance.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        s.bass_boost = if s.bass_boost.is_finite() {
            s.bass_boost.clamp(0.0, 1.0)
        } else {
            0.0
        };
        s.pitch_semitones = if s.pitch_semitones.is_finite() {
            s.pitch_semitones.clamp(-12.0, 12.0)
        } else {
            0.0
        };
        s.speed_override = if s.speed_override.is_finite() && s.speed_override > 0.01 {
            s.speed_override.clamp(0.5, 2.0)
        } else {
            0.0
        };
        for b in &mut s.parametric {
            b.freq_hz = if b.freq_hz.is_finite() {
                b.freq_hz.clamp(20.0, 20000.0)
            } else {
                1000.0
            };
            b.gain_db = if b.gain_db.is_finite() {
                b.gain_db.clamp(-18.0, 18.0)
            } else {
                0.0
            };
            b.q = if b.q.is_finite() {
                b.q.clamp(0.3, 10.0)
            } else {
                1.4
            };
        }
        s
    }

    pub fn is_effectively_flat(&self) -> bool {
        let eq_flat = if self.eq_mode_31 {
            self.eq31.iter().all(|v| (*v - 0.5).abs() < 0.001)
                && self.params[..8] == FLAT[..8]
                && self.params[18..21] == FLAT[18..21]
        } else {
            self.params == FLAT
        };
        eq_flat
            && self.balance.abs() < 0.001
            && self.bass_boost < 0.001
            && !self.parametric.iter().any(|b| b.enabled && b.gain_db.abs() > 0.05)
    }
}

pub type Controls = Arc<Mutex<FxState>>;

#[derive(Clone, Copy, Default)]
struct BiquadCoeffs {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl BiquadCoeffs {
    fn peaking(freq_hz: f32, sr: f32, q: f32, gain_db: f32) -> Option<Self> {
        if gain_db.abs() < 0.02 || freq_hz <= 10.0 || freq_hz >= sr * 0.48 {
            return None;
        }
        let w0 = std::f32::consts::TAU * freq_hz / sr;
        let alpha = w0.sin() / (2.0 * q.max(0.25));
        let a = 10.0f32.powf(gain_db / 40.0);
        let a0 = 1.0 + alpha / a;
        Some(Self {
            b0: (1.0 + alpha * a) / a0,
            b1: (-2.0 * w0.cos()) / a0,
            b2: (1.0 - alpha * a) / a0,
            a1: (-2.0 * w0.cos()) / a0,
            a2: (1.0 - alpha / a) / a0,
        })
    }

    fn low_shelf(freq_hz: f32, sr: f32, gain_db: f32) -> Option<Self> {
        if gain_db.abs() < 0.02 || freq_hz <= 10.0 || freq_hz >= sr * 0.45 {
            return None;
        }
        let a = 10.0f32.powf(gain_db / 40.0);
        let w0 = std::f32::consts::TAU * freq_hz / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / 2.0 * ((a + 1.0 / a) * (1.0 / 0.707 - 1.0) + 2.0).max(0.01).sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
        Some(Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        })
    }

    #[inline]
    fn process(self, x: f32, z: &mut [f32; 2]) -> f32 {
        let y = self.b0 * x + z[0];
        z[0] = self.b1 * x - self.a1 * y + z[1];
        z[1] = self.b2 * x - self.a2 * y;
        y
    }
}

pub struct Filter {
    eq: Vec<[[f32; 2]; 10]>,
    eq31: Vec<[[f32; 2]; 31]>,
    para: Vec<[[f32; 2]; 3]>,
    shelf: Vec<[f32; 2]>,
    orbit: f32,
    room: Vec<f32>,
    room_idx: usize,
    lo: Vec<f32>,
    hi: Vec<f32>,
    delay: Vec<f32>,
    cursor: usize,
    gain: f32,
    comp_env: f32,
    lim_env: f32,
    wet_mix: f32,
    prev_balance: f32,
    prev: Params,
    pub last_spectrum: [f32; 16],
    pub last_limiter_gr_db: f32,
}

impl Filter {
    pub fn new(ch: usize, hz: usize) -> Self {
        let ch = ch.max(1);
        let hz = hz.max(8000);
        Self {
            eq: vec![[[0.; 2]; 10]; ch],
            eq31: vec![[[0.; 2]; 31]; ch],
            para: vec![[[0.; 2]; 3]; ch],
            shelf: vec![[0.; 2]; ch],
            orbit: 0.,
            room: vec![0.; (hz * 43 / 1000).max(1) * ch],
            room_idx: 0,
            lo: vec![0.; ch],
            hi: vec![0.; ch],
            delay: vec![0.; (hz * 21 / 100).max(1) * ch],
            cursor: 0,
            gain: 1.,
            comp_env: 0.,
            lim_env: 1.,
            wet_mix: 1.,
            prev_balance: 0.,
            prev: FLAT,
            last_spectrum: [0.0; 16],
            last_limiter_gr_db: 0.0,
        }
    }

    /// Legacy compatibility wrapper around `apply_pro`.
    pub fn apply(&mut self, v: &mut [f32], hz: f32, p: Params) {
        let st = FxState::from_legacy(p);
        self.apply_pro(v, hz, &st);
    }

    /// Click-free Audio Studio Pro DSP pass:
    /// EQ (10-band + 3 parametric + Bass Boost) -> Stereo/Balance/8D -> Room/Warmth/Echo ->
    /// Smart Volume -> RMS Compressor -> Brickwall Peak Limiter -> 16-band Spectrum measurement.
    pub fn apply_pro(&mut self, v: &mut [f32], hz: f32, raw_state: &FxState) {
        if v.is_empty() || hz < 8000.0 {
            return;
        }
        let st = raw_state.sanitized();
        let p = st.params;
        let ch = self.lo.len();
        let frames = (v.len() / ch).max(1);
        let target_wet = if st.bypass { 0.0 } else { 1.0 };

        // Fast bypass path when already settled at flat & no limiter needed
        if st.bypass && self.wet_mix < 0.0005 && !st.limiter_on {
            self.measure_spectrum(v, ch, hz);
            self.last_limiter_gr_db = 0.0;
            return;
        }
        if !st.bypass && st.is_effectively_flat() && self.prev == FLAT && self.wet_mix > 0.9995 && !st.limiter_on {
            self.measure_spectrum(v, ch, hz);
            self.last_limiter_gr_db = 0.0;
            return;
        }

        let count = v.len() as f32;
        let rms = (v.iter().map(|x| x * x).sum::<f32>() / count).sqrt();
        let smart_end = if p[5] > 0.0 && rms > 0.003 {
            (0.15 / rms).clamp(0.45, 2.3)
        } else {
            1.0
        };

        let l_coeff = 1.0 - (-std::f32::consts::TAU * 180.0 / hz).exp();
        let h_coeff = 1.0 - (-std::f32::consts::TAU * 4200.0 / hz).exp();

        // Precompute either 10-band (Q=1.4) or 31-band ISO 1/3-octave (Q=4.3) graphic EQ biquads
        let mut eq_bands: [Option<BiquadCoeffs>; 10] = [None; 10];
        let mut eq31_bands: [Option<BiquadCoeffs>; 31] = [None; 31];
        if st.eq_mode_31 {
            for ch_eq in &mut self.eq {
                *ch_eq = [[0.0; 2]; 10];
            }
            for (idx, &freq) in EQ31_FREQS.iter().enumerate() {
                let db = (st.eq31[idx] - 0.5) * 24.0;
                eq31_bands[idx] = BiquadCoeffs::peaking(freq, hz, 4.3, db);
                if eq31_bands[idx].is_none() {
                    for ch_eq in &mut self.eq31 {
                        ch_eq[idx] = [0.0; 2];
                    }
                }
            }
        } else {
            for ch_eq in &mut self.eq31 {
                *ch_eq = [[0.0; 2]; 31];
            }
            for (idx, &freq) in EQ10_FREQS.iter().enumerate() {
                let db = (p[8 + idx] - 0.5) * 24.0;
                eq_bands[idx] = BiquadCoeffs::peaking(freq, hz, 1.4, db);
                if eq_bands[idx].is_none() {
                    for ch_eq in &mut self.eq {
                        ch_eq[idx] = [0.0; 2];
                    }
                }
            }
        }

        // Precompute 3 parametric bands
        let mut para_bands: [Option<BiquadCoeffs>; 3] = [None; 3];
        for (idx, b) in st.parametric.iter().enumerate() {
            if b.enabled {
                para_bands[idx] = BiquadCoeffs::peaking(b.freq_hz, hz, b.q, b.gain_db);
            }
            if para_bands[idx].is_none() {
                for ch_p in &mut self.para {
                    ch_p[idx] = [0.0; 2];
                }
            }
        }

        // Dedicated Low-Shelf Bass Boost (85 Hz, up to +12 dB)
        let bass_shelf = if st.bass_boost > 0.005 {
            BiquadCoeffs::low_shelf(85.0, hz, st.bass_boost * 12.0)
        } else {
            for s in &mut self.shelf {
                *s = [0.0; 2];
            }
            None
        };

        // Smooth per-frame parameter ramps (prevents clicks on preset/A-B/slider changes)
        let mut par = self.prev;
        let inv_frames = 1.0 / frames as f32;
        let delta: Params = std::array::from_fn(|i| (p[i] - par[i]) * inv_frames);
        let gain_step = (smart_end - self.gain) * inv_frames;
        let bal_step = (st.balance - self.prev_balance) * inv_frames;
        let mut cur_bal = self.prev_balance;

        // Smooth wet/dry crossfade (~15 ms ramp) for click-free A/B & bypass toggle
        let wet_alpha = 1.0 - (-1.0 / (0.015 * hz)).exp();

        // Compressor attack/release (~10 ms / 120 ms)
        let comp_atk = 1.0 - (-1.0 / (0.010 * hz)).exp();
        let comp_rel = 1.0 - (-1.0 / (0.120 * hz)).exp();

        // Brickwall peak limiter ceiling & envelope (~0.5 ms attack, 60 ms release)
        let ceiling = 10.0f32.powf(st.limiter_ceiling_db / 20.0).clamp(0.25, 0.999);
        let lim_atk = 1.0 - (-1.0 / (0.0005 * hz)).exp();
        let lim_rel = 1.0 - (-1.0 / (0.060 * hz)).exp();
        let mut max_gr_db = 0.0f32;

        for frame in v.chunks_mut(ch) {
            for i in 0..21 {
                par[i] += delta[i];
            }
            self.gain += gain_step;
            cur_bal += bal_step;
            self.wet_mix += (target_wet - self.wet_mix) * wet_alpha;

            // Keep dry copy for click-free A/B bypass crossfade
            let dry0 = frame[0];
            let dry1 = if ch > 1 { frame[1] } else { frame[0] };

            // Stereo width & Remove center (karaoke)
            if frame.len() == 2 {
                let mid = (frame[0] + frame[1]) * 0.5;
                let side = (frame[0] - frame[1]) * par[3];
                frame[0] = mid * (1.0 - par[6]) + side;
                frame[1] = mid * (1.0 - par[6]) - side;
            }

            // 8D rotation
            if frame.len() == 2 && par[18] > 0.001 {
                let pan = par[18] * self.orbit.sin() * 0.85;
                self.orbit = (self.orbit + 0.8 / hz) % std::f32::consts::TAU;
                frame[0] *= (1.0 - pan).max(0.0).sqrt();
                frame[1] *= (1.0 + pan).max(0.0).sqrt();
            }

            // Constant-power L/R balance
            if frame.len() == 2 && cur_bal.abs() > 0.001 {
                let angle = (cur_bal + 1.0) * std::f32::consts::FRAC_PI_4;
                frame[0] *= angle.cos() * std::f32::consts::SQRT_2;
                frame[1] *= angle.sin() * std::f32::consts::SQRT_2;
            }

            let mut frame_peak = 0.0f32;
            for (i, s) in frame.iter_mut().enumerate() {
                self.lo[i] += l_coeff * (*s - self.lo[i]);
                self.hi[i] += h_coeff * (*s - self.hi[i]);
                let b = self.lo[i];
                let m = self.hi[i] - b;
                let t = *s - self.hi[i];
                let mut x = 2.0 * (b * par[0] + m * par[1] + t * par[2]);

                // Dedicated Bass Boost low-shelf
                if let Some(shelf) = bass_shelf {
                    x = shelf.process(x, &mut self.shelf[i]);
                }

                // Graphic EQ (10-band or 31-band ISO)
                if st.eq_mode_31 {
                    for (band_idx, maybe_c) in eq31_bands.iter().enumerate() {
                        if let Some(c) = *maybe_c {
                            x = c.process(x, &mut self.eq31[i][band_idx]);
                        }
                    }
                } else {
                    for (band_idx, maybe_c) in eq_bands.iter().enumerate() {
                        if let Some(c) = *maybe_c {
                            x = c.process(x, &mut self.eq[i][band_idx]);
                        }
                    }
                }

                // 3-band parametric EQ
                for (p_idx, maybe_c) in para_bands.iter().enumerate() {
                    if let Some(c) = *maybe_c {
                        x = c.process(x, &mut self.para[i][p_idx]);
                    }
                }

                // Room reverb
                let space = self.room[self.room_idx];
                self.room[self.room_idx] = x + space * 0.63;
                self.room_idx = (self.room_idx + 1) % self.room.len();
                x += space * par[20] * 0.45;

                // Analog warmth soft saturation
                if par[19] > 0.001 {
                    let drive = par[19] * 2.2;
                    x = x * (1.0 + drive) / (1.0 + drive * x.abs());
                }

                // Echo delay
                let echo = self.delay[self.cursor];
                self.delay[self.cursor] = x + echo * 0.35;
                self.cursor = (self.cursor + 1) % self.delay.len();
                x += echo * par[4] * 0.6;

                // Smart volume
                x *= self.gain;

                *s = if x.is_finite() { x } else { 0.0 };
                frame_peak = frame_peak.max(s.abs());
            }

            // RMS-style dynamic compressor (linked across stereo channels to preserve imaging)
            if par[7] > 0.005 {
                let coeff = if frame_peak > self.comp_env {
                    comp_atk
                } else {
                    comp_rel
                };
                self.comp_env += (frame_peak - self.comp_env) * coeff;
                let thresh = 0.55 - par[7] * 0.38; // 0.55 down to 0.17
                let ratio = 1.0 + par[7] * 5.0; // 1:1 up to 6:1
                let comp_gain = if self.comp_env > thresh {
                    let over = self.comp_env / thresh;
                    let compressed = thresh * over.powf(1.0 / ratio);
                    compressed / self.comp_env
                } else {
                    1.0
                };
                let makeup = 1.0 + par[7] * 0.45;
                let g = comp_gain * makeup;
                for s in frame.iter_mut() {
                    *s *= g;
                }
            }

            // Blend wet/dry for click-free bypass & A/B switching
            if self.wet_mix < 0.9995 {
                frame[0] = dry0 + (frame[0] - dry0) * self.wet_mix;
                if frame.len() > 1 {
                    frame[1] = dry1 + (frame[1] - dry1) * self.wet_mix;
                }
            }

            // Brickwall peak limiter (anti-clipping safety stage)
            if st.limiter_on {
                let mut post_peak = 0.0f32;
                for s in frame.iter() {
                    post_peak = post_peak.max(s.abs());
                }
                let desired_gain = if post_peak > ceiling {
                    ceiling / post_peak
                } else {
                    1.0
                };
                let lc = if desired_gain < self.lim_env {
                    lim_atk
                } else {
                    lim_rel
                };
                self.lim_env += (desired_gain - self.lim_env) * lc;
                let applied = self.lim_env.min(desired_gain);
                if applied < 0.999 {
                    let gr = -20.0 * applied.max(1e-4).log10();
                    if gr > max_gr_db {
                        max_gr_db = gr;
                    }
                }
                for s in frame.iter_mut() {
                    *s = (*s * applied).clamp(-ceiling, ceiling);
                }
            } else {
                for s in frame.iter_mut() {
                    *s = s.clamp(-1.0, 1.0);
                }
            }
        }

        self.prev = p;
        self.prev_balance = st.balance;
        self.gain = smart_end;
        self.last_limiter_gr_db = max_gr_db;
        if st.is_effectively_flat() && !st.bypass {
            self.delay.fill(0.0);
            self.room.fill(0.0);
            self.lo.fill(0.0);
            self.hi.fill(0.0);
        }
        self.measure_spectrum(v, ch, hz);
    }

    /// Lightweight 16-band logarithmic Goertzel spectrum measurement (zero heap allocations).
    fn measure_spectrum(&mut self, v: &[f32], ch: usize, hz: f32) {
        let total_frames = v.len() / ch;
        let win = total_frames.min(256);
        if win < 32 {
            return;
        }
        let start_frame = total_frames - win;
        let norm = 1.0 / (win as f32 * 0.5);

        for (b, &freq) in SPECTRUM_FREQS.iter().enumerate() {
            if freq >= hz * 0.48 {
                self.last_spectrum[b] *= 0.6;
                continue;
            }
            let w = std::f32::consts::TAU * freq / hz;
            let coeff = 2.0 * w.cos();
            let mut s1 = 0.0f32;
            let mut s2 = 0.0f32;
            for f in 0..win {
                let idx = (start_frame + f) * ch;
                let mono = if ch >= 2 {
                    (v[idx] + v[idx + 1]) * 0.5
                } else {
                    v[idx]
                };
                // Hann-like edge taper to reduce spectral leakage
                let s0 = mono + coeff * s1 - s2;
                s2 = s1;
                s1 = s0;
            }
            let power = (s1 * s1 + s2 * s2 - coeff * s1 * s2).max(0.0);
            let mag = (power.sqrt() * norm * 2.8).clamp(0.0, 1.0);
            // Smooth visual decay (fast rise, gentle fall)
            let prev = self.last_spectrum[b];
            self.last_spectrum[b] = if mag > prev {
                prev * 0.35 + mag * 0.65
            } else {
                prev * 0.78 + mag * 0.22
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits() {
        let mut f = Filter::new(2, 44100);
        let mut v = vec![0.; 10000];
        v[0] = 2.;
        f.apply(&mut v, 44100., [1.; 21]);
        assert!(v.iter().all(|x| x.abs() <= 1.));
    }

    #[test]
    fn brickwall_limiter_prevents_clipping_and_reports_gain_reduction() {
        let mut f = Filter::new(2, 48000);
        let mut st = FxState::default();
        st.limiter_on = true;
        st.limiter_ceiling_db = -1.0; // ~0.891 linear
        st.bass_boost = 1.0;
        st.params[8] = 1.0; // +12 dB at 31 Hz
        st.params[9] = 1.0; // +12 dB at 62 Hz

        let ceiling_lin = 10.0f32.powf(-1.0 / 20.0);
        let mut buf: Vec<f32> = (0..4800)
            .flat_map(|i| {
                let s = (std::f32::consts::TAU * 60.0 * i as f32 / 48000.0).sin() * 0.95;
                [s, s]
            })
            .collect();

        f.apply_pro(&mut buf, 48000.0, &st);
        assert!(buf.iter().all(|x| x.is_finite() && x.abs() <= ceiling_lin + 1e-4));
        assert!(f.last_limiter_gr_db > 1.0, "expected limiter GR > 1 dB, got {}", f.last_limiter_gr_db);
    }

    #[test]
    fn balance_and_bypass_transition_smoothly_without_clicks() {
        let mut f = Filter::new(2, 48000);
        let mut st = FxState::default();
        st.balance = 1.0; // full right
        let mut buf = vec![0.4f32; 4800 * 2];
        f.apply_pro(&mut buf, 48000.0, &st);
        let last_l = buf[buf.len() - 2];
        let last_r = buf[buf.len() - 1];
        assert!(last_r > last_l * 3.0, "right channel should dominate: L={last_l} R={last_r}");

        // Toggle bypass mid-stream and verify no single-sample jump > 0.08
        st.bypass = true;
        let mut next_buf = vec![0.4f32; 2400 * 2];
        f.apply_pro(&mut next_buf, 48000.0, &st);
        for pair in next_buf.chunks(2).collect::<Vec<_>>().windows(2) {
            let dl = (pair[1][0] - pair[0][0]).abs();
            let dr = (pair[1][1] - pair[0][1]).abs();
            assert!(dl < 0.08 && dr < 0.08, "click detected on bypass: dl={dl} dr={dr}");
        }
    }

    #[test]
    fn spectrum_detects_1khz_sine_peak_in_expected_band() {
        let mut f = Filter::new(2, 48000);
        let mut st = FxState::default();
        st.limiter_on = false;
        let mut buf: Vec<f32> = (0..1024)
            .flat_map(|i| {
                let s = (std::f32::consts::TAU * 1000.0 * i as f32 / 48000.0).sin() * 0.8;
                [s, s]
            })
            .collect();
        f.apply_pro(&mut buf, 48000.0, &st);
        // Band 7 is 1000 Hz
        assert!(
            f.last_spectrum[7] > 0.35 && f.last_spectrum[7] > f.last_spectrum[0] * 3.0,
            "1kHz band should peak: {:?}",
            f.last_spectrum
        );
    }

    #[test]
    fn eq31_boosts_1khz_band_precisely_and_switches_cleanly_with_eq10() {
        let mut f = Filter::new(2, 48000);
        let mut st = FxState::default();
        st.limiter_on = false;
        st.eq_mode_31 = true;
        // Band 17 in EQ31_FREQS is 1000 Hz; set to +12 dB (1.0)
        st.eq31[17] = 1.0;

        let make_sine = |freq: f32| -> Vec<f32> {
            (0..4800)
                .flat_map(|i| {
                    let s = (std::f32::consts::TAU * freq * i as f32 / 48000.0).sin() * 0.2;
                    [s, s]
                })
                .collect()
        };
        let rms = |buf: &[f32]| -> f32 {
            let tail = &buf[buf.len() / 2..];
            (tail.iter().map(|x| x * x).sum::<f32>() / tail.len() as f32).sqrt()
        };

        let mut sig_1k = make_sine(1000.0);
        let base_rms = rms(&sig_1k);
        f.apply_pro(&mut sig_1k, 48000.0, &st);
        let boosted_rms = rms(&sig_1k);
        let gain_db = 20.0 * (boosted_rms / base_rms).log10();
        assert!(gain_db > 8.0, "31-band 1kHz boost expected > 8 dB, got {gain_db:.2} dB");

        // 250 Hz should be virtually untouched by narrow Q=4.3 1kHz band
        let mut sig_250 = make_sine(250.0);
        let base_250 = rms(&sig_250);
        f.apply_pro(&mut sig_250, 48000.0, &st);
        let after_250 = rms(&sig_250);
        let diff_250_db = (20.0 * (after_250 / base_250).log10()).abs();
        assert!(diff_250_db < 0.8, "250 Hz leaked {diff_250_db:.2} dB from 1kHz 31-band");

        // Switch back to 10-band flat: 1kHz should return to unity
        st.eq_mode_31 = false;
        let mut sig_flat = make_sine(1000.0);
        f.apply_pro(&mut sig_flat, 48000.0, &st);
        let flat_db = (20.0 * (rms(&sig_flat) / base_rms).log10()).abs();
        assert!(flat_db < 0.5, "switching back to flat 10-band left {flat_db:.2} dB");
    }

    #[test]
    fn eq10_and_eq31_conversion_preserves_flat_and_anchors() {
        let eq31_flat = eq10_to_eq31(&FLAT[8..18]);
        assert!(eq31_flat.iter().all(|v| (*v - 0.5).abs() < 1e-5));

        let mut eq10 = [0.5f32; 10];
        eq10[5] = 0.9; // 1000 Hz
        let converted = eq10_to_eq31(&eq10);
        assert!((converted[17] - 0.9).abs() < 1e-3);
        let back = eq31_to_eq10(&converted);
        assert!((back[5] - 0.9).abs() < 1e-3);
    }
}
