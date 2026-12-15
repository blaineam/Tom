//! lib/dsp.mjs: oscillators, envelopes, filters, reverb and the stereo mix bus. Signals are f32 like the JS
//! Float32Arrays, with f64 arithmetic in between, so audio matches the JS render to within rounding.
use crate::jsmath::round;
use crate::rng::Rng;
use std::f64::consts::{PI, SQRT_2};

pub const SR: f64 = 44100.0;
pub type Sig = Vec<f32>;
const TAU: f64 = PI * 2.0;

pub fn midi_hz(m: f64) -> f64 { 440.0 * 2f64.powf((m - 69.0) / 12.0) }
/// Whole samples in `secs` seconds.
pub fn samples(secs: f64) -> usize { round(secs * SR).max(0.0) as usize }

/// A frequency that is either fixed or given for every sample (vibrato, glides).
#[derive(Clone, Copy)]
pub enum Freq<'a> { Hz(f64), Per(&'a [f32]) }
impl<'a> From<f64> for Freq<'a> { fn from(f: f64) -> Self { Freq::Hz(f) } }
impl<'a> Freq<'a> {
    #[inline] fn dt(&self, i: usize) -> f64 { match self { Freq::Hz(f) => f / SR, Freq::Per(p) => p[i] as f64 / SR } }
}

pub fn saw<'a>(n: usize, freq: impl Into<Freq<'a>>, phase0: f64) -> Sig {
    let freq = freq.into();
    let mut out = vec![0f32; n];
    let mut ph = phase0;
    for i in 0..n {
        let dt = freq.dt(i);
        let mut v = 2.0 * ph - 1.0;
        if ph < dt { let t = ph / dt; v -= t + t - t * t - 1.0; }
        else if ph > 1.0 - dt { let t = (ph - 1.0) / dt; v -= t * t + t + t + 1.0; }
        out[i] = v as f32;
        ph += dt; if ph >= 1.0 { ph -= 1.0; }
    }
    out
}
pub fn square<'a>(n: usize, freq: impl Into<Freq<'a>>, duty: f64) -> Sig {
    let freq = freq.into();
    let mut out = vec![0f32; n];
    let mut ph = 0.0;
    for i in 0..n {
        let dt = freq.dt(i);
        let mut v = if ph < duty { 1.0 } else { -1.0 };
        if ph < dt { let t = ph / dt; v += t + t - t * t - 1.0; }
        else if ph > 1.0 - dt { let t = (ph - 1.0) / dt; v += t * t + t + t + 1.0; }
        let q = (ph + 1.0 - duty) % 1.0;
        if q < dt { let t = q / dt; v -= t + t - t * t - 1.0; }
        else if q > 1.0 - dt { let t = (q - 1.0) / dt; v -= t * t + t + t + 1.0; }
        out[i] = v as f32;
        ph += dt; if ph >= 1.0 { ph -= 1.0; }
    }
    out
}
pub fn sine<'a>(n: usize, freq: impl Into<Freq<'a>>, phase0: f64) -> Sig {
    let freq = freq.into();
    let mut out = vec![0f32; n];
    let mut ph = phase0;
    for i in 0..n { out[i] = (TAU * ph).sin() as f32; ph += freq.dt(i); if ph >= 1.0 { ph -= 1.0; } }
    out
}
pub fn tri<'a>(n: usize, freq: impl Into<Freq<'a>>) -> Sig {
    let freq = freq.into();
    let mut out = vec![0f32; n];
    let mut ph = 0.0;
    for i in 0..n { out[i] = (1.0 - 4.0 * (ph - 0.5f64).abs()) as f32; ph += freq.dt(i); if ph >= 1.0 { ph -= 1.0; } }
    out
}
pub fn noise(n: usize, r: &mut Rng) -> Sig { (0..n).map(|_| r.noise() as f32).collect() }

pub fn adsr(n: usize, a: f64, d: f64, s: f64, r: f64) -> Sig {
    let mut e = vec![0f32; n];
    let (an, dn) = (samples(a), samples(d));
    let rn = samples(r).min(n);
    let rel_start = n - rn;
    for i in 0..n {
        let mut v = if i < an { i as f64 / an as f64 } else if i < an + dn { 1.0 - (1.0 - s) * ((i - an) as f64 / dn as f64) } else { s };
        if i >= rel_start {
            let at = if rel_start == 0 { 1.0 } else if rel_start < an { rel_start as f64 / an as f64 } else if rel_start < an + dn { 1.0 - (1.0 - s) * ((rel_start - an) as f64 / dn as f64) } else { s };
            v = at * (1.0 - (i - rel_start) as f64 / (rn.max(1)) as f64);
        }
        e[i] = v as f32;
    }
    e
}
pub fn expdec(n: usize, tau: f64) -> Sig {
    let mut e = vec![0f32; n];
    let k = (-1.0 / (tau * SR)).exp();
    let mut v = 1.0f64;
    for x in e.iter_mut() { *x = v as f32; v *= k; }
    e
}
pub fn mul(mut a: Sig, b: &[f32]) -> Sig { let n = a.len().min(b.len()); for i in 0..n { a[i] = (a[i] as f64 * b[i] as f64) as f32; } a }
pub fn scale(mut a: Sig, g: f64) -> Sig { for x in a.iter_mut() { *x = (*x as f64 * g) as f32; } a }
pub fn add_into(mut a: Sig, b: &[f32], g: f64) -> Sig { let n = a.len().min(b.len()); for i in 0..n { a[i] = (a[i] as f64 + b[i] as f64 * g) as f32; } a }

// ── filters ────────────────────────────────────────────────────────────────────────────────────────────────
fn biquad(x: &[f32], b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Sig {
    let (b0, b1, b2, a1, a2) = (b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0);
    let mut y = vec![0f32; x.len()];
    let (mut x1, mut x2, mut y1, mut y2) = (0f64, 0f64, 0f64, 0f64);
    for i in 0..x.len() {
        let xi = x[i] as f64;
        let v = b0 * xi + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
        x2 = x1; x1 = xi; y2 = y1; y1 = v; y[i] = v as f32;
    }
    y
}
fn coeffs(fc: f64, q: f64) -> (f64, f64) { let w = TAU * fc.min(SR / 2.0 - 200.0) / SR; (w.cos(), w.sin() / (2.0 * q)) }
pub const Q: f64 = std::f64::consts::FRAC_1_SQRT_2;
pub fn lowpass(x: &[f32], fc: f64) -> Sig { lowpass_q(x, fc, Q) }
pub fn lowpass_q(x: &[f32], fc: f64, q: f64) -> Sig { let (cw, al) = coeffs(fc, q); biquad(x, (1.0 - cw) / 2.0, 1.0 - cw, (1.0 - cw) / 2.0, 1.0 + al, -2.0 * cw, 1.0 - al) }
pub fn highpass(x: &[f32], fc: f64) -> Sig { highpass_q(x, fc, Q) }
pub fn highpass_q(x: &[f32], fc: f64, q: f64) -> Sig { let (cw, al) = coeffs(fc, q); biquad(x, (1.0 + cw) / 2.0, -(1.0 + cw), (1.0 + cw) / 2.0, 1.0 + al, -2.0 * cw, 1.0 - al) }

// ── reverb and echo ─────────────────────────────────────────────────────────────────────────────────────────
const COMBS: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
const ALLPASSES: [usize; 4] = [556, 441, 341, 225];

/// Freeverb on one channel, mixed back into `x` (the wet sample is rounded to f32 first, as JS does).
pub fn reverb_channel_in_place(x: &mut [f32], spread: usize, size: f64, damp: f64, mix: f64) {
    let fb = 0.7 + size * 0.28;
    let (d1, dry) = (damp * 0.4, 1.0 - mix);
    let d2 = 1.0 - d1;
    let mut combs: Vec<Vec<f32>> = COMBS.iter().map(|c| vec![0f32; c + spread]).collect();
    let mut ci = [0usize; 8];
    let mut cs = [0f64; 8];
    let mut aps: Vec<Vec<f32>> = ALLPASSES.iter().map(|c| vec![0f32; c + spread]).collect();
    let mut ai = [0usize; 4];
    for n in 0..x.len() {
        let input = x[n] as f64 * 0.015;
        let mut acc = 0f64;
        for k in 0..8 {
            let y = combs[k][ci[k]] as f64;
            cs[k] = y * d2 + cs[k] * d1;
            combs[k][ci[k]] = (input + cs[k] * fb) as f32;
            ci[k] += 1; if ci[k] >= combs[k].len() { ci[k] = 0; }
            acc += y;
        }
        for k in 0..4 {
            let b = aps[k][ai[k]] as f64;
            aps[k][ai[k]] = (acc + b * 0.5) as f32;
            ai[k] += 1; if ai[k] >= aps[k].len() { ai[k] = 0; }
            acc = b - acc;
        }
        x[n] = (x[n] as f64 * dry + (acc as f32) as f64 * mix * 3.0) as f32;
    }
}

/// Echo in place; walks backwards so every tap still reads the dry signal.
pub fn echo_in_place(x: &mut [f32], secs: f64, feedback: f64, mix: f64) {
    let d = samples(secs);
    let g: Vec<f64> = (1..=5).map(|k| mix * feedback.powi(k - 1)).collect();
    for i in (0..x.len()).rev() {
        let mut v = x[i];
        let mut k = 1;
        while k <= 5 && i >= d * k { v = (v as f64 + x[i - d * k] as f64 * g[k - 1]) as f32; k += 1; }
        x[i] = v;
    }
}

// ── mix bus ───────────────────────────────────────────────────────────────────────────────────────────────
pub struct Bus { pub n: usize, pub l: Sig, pub r: Sig }
impl Bus {
    pub fn new(secs: f64) -> Bus { let n = samples(secs); Bus { n, l: vec![0.0; n], r: vec![0.0; n] } }
    /// Mix a mono signal in at `at` seconds with gain and pan (-1..1).
    pub fn add(&mut self, sig: &[f32], at: f64, gain: f64, pan: f64) {
        let i0 = samples(at);
        if i0 >= self.n { return; }
        let th = (pan + 1.0) * PI / 4.0;
        let (gl, gr) = (th.cos() * SQRT_2 * gain, th.sin() * SQRT_2 * gain);
        let m = sig.len().min(self.n - i0);
        for i in 0..m { let s = sig[i] as f64; self.l[i0 + i] = (self.l[i0 + i] as f64 + s * gl) as f32; self.r[i0 + i] = (self.r[i0 + i] as f64 + s * gr) as f32; }
    }
    pub fn mix_in(&mut self, other: &Bus, curve: Option<&[f32]>, g: f64) {
        for i in 0..self.n {
            let k = curve.map_or(1.0, |c| c[i] as f64) * g;
            self.l[i] = (self.l[i] as f64 + other.l[i] as f64 * k) as f32;
            self.r[i] = (self.r[i] as f64 + other.r[i] as f64 * k) as f32;
        }
    }
}

/// Kick-driven ducking curve: 1 everywhere, dipping after each kick time.
pub fn sidechain(n: usize, kicks: &[f64], beat: f64, depth: f64) -> Sig {
    let mut g = vec![1f32; n];
    let tau = beat * 0.25 * SR;
    let len = round(beat * 0.9 * SR) as usize;
    for &t in kicks {
        let i0 = samples(t);
        let mut i = 0;
        while i < len && i0 + i < n {
            let v = 1.0 - depth * (-(i as f64) / tau).exp();
            if v < g[i0 + i] as f64 { g[i0 + i] = v as f32; }
            i += 1;
        }
    }
    g
}

/// Final polish: fade in/out, normalise, gentle tanh saturation.
pub fn master(l: &mut [f32], r: &mut [f32], fade_in: f64, fade_out: f64, drive: f64, ceiling: f64) {
    let n = l.len();
    let (fi, fo) = (samples(fade_in), samples(fade_out));
    let mut peak = 1e-9f64;
    for i in 0..n {
        let mut f = 1.0f64;
        if i < fi { f *= i as f64 / fi as f64; }
        if i as i64 > n as i64 - fo as i64 { f *= (((n - i) as f64) / fo as f64).powf(1.5); }
        l[i] = (l[i] as f64 * f) as f32; r[i] = (r[i] as f64 * f) as f32;
        peak = peak.max((l[i] as f64).abs()).max((r[i] as f64).abs());
    }
    let norm = drive.tanh();
    for i in 0..n {
        l[i] = ((l[i] as f64 / peak * drive).tanh() / norm * ceiling) as f32;
        r[i] = ((r[i] as f64 / peak * drive).tanh() / norm * ceiling) as f32;
    }
}
