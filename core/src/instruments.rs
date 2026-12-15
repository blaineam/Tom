//! lib/instruments.mjs: every voice and drum, as mono f32 signals. Output LENGTHS match the JS exactly
//! (the arranger logs a note's duration as length / SR), and rng draws happen in the same order.
//! Every function takes all of the JS parameters, in JS order, with no defaults.
use crate::dsp::*;
use crate::jsmath::round;
use crate::rng::Rng;
use std::f64::consts::PI;

const TWO_PI: f64 = 2.0 * PI;
fn t_of(i: usize) -> f64 { i as f64 / SR }
fn clamp01(x: f64) -> f64 { x.max(0.0).min(1.0) }
fn per(v: &[f32]) -> Freq<'_> { Freq::Per(v) }
fn silent(n: usize) -> Sig { vec![0f32; n] }

// ─── Drums ────────────────────────────────────────────────────────────────────────────────────────────────

pub fn kick(r: &mut Rng, g: f64) -> Sig {
    let n = samples(0.35);
    let mut out = silent(n);
    let mut ph = 0.0;
    for i in 0..n { let t = t_of(i); ph += (45.0 + 110.0 * (-t / 0.04).exp()) / SR; out[i] = ((TWO_PI * ph).sin() * (-t / 0.12).exp()) as f32; }
    let click = mul(highpass(&noise(n, r), 3000.0), &expdec(n, 0.004));
    scale(add_into(out, &click, 0.3), g)
}

pub fn snare(r: &mut Rng, tone: f64, g: f64, tail: f64) -> Sig {
    let n = samples(0.3);
    let nz = mul(highpass(&noise(n, r), 1200.0), &expdec(n, tail));
    let body = mul(sine(n, tone, 0.0), &expdec(n, 0.05));
    scale(add_into(scale(nz, 0.6), &body, 0.5), g)
}

pub fn clap(r: &mut Rng, g: f64) -> Sig {
    let n = samples(0.3);
    let mut out = silent(n);
    for (k, off) in [0.0, 0.011, 0.022].iter().enumerate() {
        let i0 = samples(*off);
        let m = n - i0;
        let burst = mul(highpass(&noise(m, r), 900.0), &expdec(m, if k < 2 { 0.012 } else { 0.09 }));
        for i in 0..m { out[i0 + i] = (out[i0 + i] as f64 + burst[i] as f64) as f32; }
    }
    scale(lowpass(&out, 7000.0), 0.7 * g)
}

pub fn hat(r: &mut Rng, g: f64, open: bool) -> Sig {
    let n = samples(if open { 0.25 } else { 0.06 });
    scale(mul(highpass(&noise(n, r), 7000.0), &expdec(n, if open { 0.08 } else { 0.015 })), 0.35 * g)
}

pub fn shaker(r: &mut Rng, g: f64) -> Sig {
    let n = samples(0.09);
    let mut e = silent(n);
    for i in 0..n { let s = ((i as f64 / n as f64) * PI).sin(); e[i] = (s * s) as f32; }
    scale(mul(highpass(&noise(n, r), 5000.0), &e), 0.18 * g)
}

pub fn crash(r: &mut Rng, g: f64) -> Sig {
    let n = samples(2.2);
    scale(mul(highpass(&noise(n, r), 5000.0), &expdec(n, 0.7)), 0.25 * g)
}

/// Rising filtered-noise swell for builds.
pub fn riser(r: &mut Rng, dur: f64) -> Sig {
    let n = samples(dur);
    let mut out = silent(n);
    let seg = samples(0.05);
    let src = noise(n, r);
    let mut i = 0;
    while i < n {
        let a = i as f64 / n as f64;
        let fc = 400.0 + 7000.0 * (a * a);
        let end = (i + seg).min(n);
        let chunk = highpass(&lowpass(&src[i..end], fc * 1.6), fc);
        for k in 0..chunk.len() { let b = (i + k) as f64 / n as f64; out[i + k] = (chunk[k] as f64 * (b * b) * 0.35) as f32; }
        i += seg;
    }
    out
}

// ─── Pitched ──────────────────────────────────────────────────────────────────────────────────────────────

/// Karplus–Strong plucked string.
pub fn pluck(r: &mut Rng, m: f64, dur: f64, bright: f64) -> Sig {
    let n = samples(dur);
    let p = round(SR / midi_hz(m)).max(2.0) as usize;
    let mut buf: Vec<f32> = (0..p).map(|_| r.noise() as f32).collect();
    let mut out = silent(n);
    let k = 0.5 + 0.49 * bright;
    for i in 0..n {
        let v = buf[i % p] as f64;
        out[i] = v as f32;
        buf[i % p] = (if i >= p { k * v + (1.0 - k) * buf[(i + 1) % p] as f64 } else { v * 0.996 }) as f32;
    }
    scale(lowpass(&out, 6000.0), 0.8)
}

pub fn supersaw(m: f64, dur: f64, fc: f64, voices: i64) -> Sig {
    let n = samples(dur);
    let mut s = silent(n);
    for v in 0..voices {
        s = add_into(s, &saw(n, midi_hz(m) * (1.0 + (v - (voices >> 1)) as f64 * 0.006), v as f64 / voices as f64), 1.0 / voices as f64);
    }
    mul(lowpass(&s, fc), &adsr(n, 0.03, 0.2, 0.8, 0.15))
}

/// Two-operator FM electric piano.
pub fn epiano(m: f64, dur: f64) -> Sig {
    let n = samples(dur);
    let f = midi_hz(m);
    let mut out = silent(n);
    for i in 0..n { let t = t_of(i); let idx = 1.8 * (-t / 0.35).exp(); out[i] = (TWO_PI * f * t + idx * (TWO_PI * f * t).sin()).sin() as f32; }
    scale(mul(out, &adsr(n, 0.004, 0.6, 0.35, 0.2)), 0.5)
}

pub fn marimba(m: f64, dur: f64) -> Sig {
    let n = samples(dur);
    let f = midi_hz(m);
    let mut out = silent(n);
    for i in 0..n {
        let t = t_of(i);
        out[i] = ((TWO_PI * f * t).sin() * (-t / 0.28).exp() + 0.35 * (TWO_PI * f * 4.0 * t).sin() * (-t / 0.05).exp() + 0.1 * (TWO_PI * f * 9.2 * t).sin() * (-t / 0.02).exp()) as f32;
    }
    scale(out, 0.6)
}

pub fn bell(m: f64, dur: f64) -> Sig {
    let n = samples(dur);
    let f = midi_hz(m);
    let mut out = silent(n);
    for i in 0..n { let t = t_of(i); out[i] = ((TWO_PI * f * t + 2.5 * (-t / 0.3).exp() * (TWO_PI * f * 3.5 * t).sin()).sin() * (-t / 0.45).exp()) as f32; }
    scale(out, 0.35)
}

/// A glassy FM chime with a harmonic 2:1 ratio.
pub fn glass(m: f64, dur: f64) -> Sig {
    let n = samples(dur);
    let f = midi_hz(m);
    let mut out = silent(n);
    for i in 0..n {
        let t = t_of(i);
        let idx = 1.1 * (-t / 0.09).exp();
        out[i] = (((TWO_PI * f * t + idx * (TWO_PI * f * 2.0 * t).sin()).sin() + 0.18 * (TWO_PI * f * 4.0 * t).sin() * (-t / 0.12).exp()) * (t / 0.003).min(1.0) * (-t / 0.32).exp()) as f32;
    }
    scale(out, 0.3)
}

/// An 8-bit "ding".
pub fn chip_bell(m: f64, dur: f64) -> Sig {
    let n = samples(dur);
    scale(mul(square(n, midi_hz(m), 0.125), &expdec(n, 0.16)), 0.2)
}

pub fn sqlead(m: f64, dur: f64, duty: f64) -> Sig {
    let n = samples(dur);
    scale(mul(lowpass(&square(n, midi_hz(m), duty), 5000.0), &adsr(n, 0.002, 0.05, 0.5, 0.03)), 0.25)
}

pub fn tribass(m: f64, dur: f64) -> Sig {
    let n = samples(dur);
    scale(mul(tri(n, midi_hz(m)), &adsr(n, 0.002, 0.05, 0.8, 0.02)), 0.5)
}

pub fn sawbass(m: f64, dur: f64, fc: f64) -> Sig {
    let n = samples(dur);
    let f = midi_hz(m);
    let s = add_into(saw(n, f, 0.0), &square(n, f / 2.0, 0.5), 0.5);
    scale(mul(lowpass(&s, fc), &adsr(n, 0.003, 0.1, 0.7, 0.04)), 0.4)
}

pub fn subbass(m: f64, dur: f64) -> Sig {
    let n = samples(dur);
    scale(mul(sine(n, midi_hz(m), 0.0), &adsr(n, 0.01, 0.1, 0.9, 0.06)), 0.55)
}

pub fn pad(notes: &[f64], dur: f64, fc: f64) -> Sig {
    let n = samples(dur);
    let mut s = silent(n);
    for &m in notes { for dt in [-0.004f64, 0.0, 0.005] { s = add_into(s, &saw(n, midi_hz(m) * (1.0 + dt), dt.abs() * 50.0), 1.0); } }
    scale(mul(lowpass(&s, fc), &adsr(n, 0.3, 0.3, 0.8, 0.4)), 1.0 / (3.0 * notes.len() as f64))
}

/// Detuned saw lead with delayed vibrato: the synthwave hook voice.
pub fn lead(m: f64, dur: f64) -> Sig {
    let n = samples(dur);
    let f0 = midi_hz(m);
    let mut freq = silent(n);
    for i in 0..n { let t = t_of(i); let depth = clamp01((t - 0.18) / 0.25) * 0.004; freq[i] = (f0 * (1.0 + depth * (TWO_PI * 5.5 * t).sin())) as f32; }
    let mut s = silent(n);
    for d in [-0.005f64, 0.0, 0.006] {
        let fd: Vec<f32> = freq.iter().map(|v| (*v as f64 * (1.0 + d)) as f32).collect();
        s = add_into(s, &saw(n, per(&fd), 0.0), 1.0 / 3.0);
    }
    scale(mul(lowpass(&s, 3800.0), &adsr(n, 0.01, 0.15, 0.75, 0.08)), 0.3)
}

// ─── Jazz ─────────────────────────────────────────────────────────────────────────────────────────────────

pub fn upright(m: f64, dur: f64) -> Sig {
    let n = samples(dur.max(0.25));
    let f = midi_hz(m);
    let mut out = silent(n);
    for i in 0..n { let t = t_of(i); out[i] = (((TWO_PI * f * t).sin() + 0.45 * (4.0 * PI * f * t).sin() * (-t / 0.08).exp()) * (-t / 0.55).exp()) as f32; }
    scale(mul(lowpass(&out, 900.0), &adsr(n, 0.004, 0.05, 1.0, 0.06)), 0.7)
}

pub fn ride(r: &mut Rng, g: f64) -> Sig {
    let n = samples(1.1);
    let mut out = silent(n);
    for f in [320.0, 481.0, 562.0, 757.0, 919.0, 1147.0] { out = add_into(out, &square(n, f, 0.5), 1.0 / 6.0); }
    let ping = mul(highpass(&lowpass(&out, 11000.0), 5200.0), &expdec(n, 0.45));
    let wash = mul(highpass(&noise(n, r), 7000.0), &expdec(n, 0.25));
    scale(add_into(ping, &wash, 0.25), 0.22 * g)
}

pub fn brush(r: &mut Rng, g: f64) -> Sig {
    let n = samples(0.28);
    let mut e = silent(n);
    for i in 0..n { let t = i as f64 / n as f64; e[i] = ((t * 12.0).min(1.0) * (-t * 5.0).exp()) as f32; }
    scale(mul(lowpass(&highpass(&noise(n, r), 1800.0), 6500.0), &e), 0.32 * g)
}

pub fn vibes(m: f64, dur: f64) -> Sig {
    let n = samples(dur.max(0.6) + 0.4);
    let f = midi_hz(m);
    let mut out = silent(n);
    for i in 0..n {
        let t = t_of(i);
        let trem = 0.82 + 0.18 * (TWO_PI * 5.2 * t).sin();
        out[i] = (((TWO_PI * f * t).sin() + 0.22 * (TWO_PI * f * 4.0 * t).sin() * (-t / 0.15).exp()) * (-t / 0.9).exp() * trem) as f32;
    }
    scale(out, 0.42)
}

pub fn piano(m: f64, dur: f64) -> Sig {
    let n = samples(dur);
    let f = midi_hz(m);
    let mut out = silent(n);
    for i in 0..n { let t = t_of(i); let idx = 0.9 * (-t / 0.25).exp(); out[i] = ((TWO_PI * f * t + idx * (TWO_PI * f * 2.0 * t).sin()).sin() * (-t / 1.2).exp()) as f32; }
    scale(mul(lowpass(&out, 3200.0), &adsr(n, 0.003, 0.3, 0.7, 0.12)), 0.42)
}

// ─── Orchestral ───────────────────────────────────────────────────────────────────────────────────────────

pub fn strings(notes: &[f64], dur: f64, fc: f64) -> Sig {
    let n = samples(dur);
    let mut s = silent(n);
    for &m in notes {
        let f0 = midi_hz(m);
        for (k, d) in [(0.0f64, -0.006f64), (1.0, -0.002), (2.0, 0.003), (3.0, 0.007)] {
            let mut freq = silent(n);
            for i in 0..n { freq[i] = (f0 * (1.0 + d) * (1.0 + 0.0035 * (TWO_PI * (5.0 + k * 0.3) * t_of(i) + k).sin())) as f32; }
            s = add_into(s, &saw(n, per(&freq), k * 0.21), 1.0);
        }
    }
    scale(mul(lowpass(&lowpass(&s, fc), fc * 1.4), &adsr(n, 0.45, 0.3, 0.85, 0.5)), 0.9 / (4.0 * notes.len() as f64))
}

pub fn pizz(m: f64, dur: f64) -> Sig {
    let n = samples(0.25f64.max(dur));
    let f = midi_hz(m);
    let mut out = silent(n);
    for i in 0..n { let t = t_of(i); out[i] = (((TWO_PI * f * t).sin() + 0.3 * (4.0 * PI * f * t).sin() + 0.1 * (6.0 * PI * f * t).sin()) * (-t / 0.13).exp()) as f32; }
    scale(mul(lowpass(&out, 2600.0), &adsr(n, 0.003, 0.05, 1.0, 0.03)), 0.5)
}

pub fn horn(m: f64, dur: f64) -> Sig {
    let n = samples(dur);
    let f0 = midi_hz(m);
    let mut freq = silent(n);
    for i in 0..n { let t = t_of(i); let depth = clamp01((t - 0.25) / 0.3) * 0.0045; freq[i] = (f0 * (1.0 + depth * (TWO_PI * 5.0 * t).sin())) as f32; }
    let s = add_into(saw(n, per(&freq), 0.0), &square(n, per(&freq), 0.5), 0.35);
    scale(mul(lowpass(&lowpass(&s, 1500.0), 1900.0), &adsr(n, 0.08, 0.2, 0.85, 0.12)), 0.6)
}

pub fn timpani(r: &mut Rng, m: f64, g: f64) -> Sig {
    let n = samples(1.6);
    let f0 = midi_hz(m);
    let mut out = silent(n);
    let mut ph = 0.0;
    for i in 0..n {
        let t = t_of(i);
        ph += f0 * (1.0 + 0.08 * (-t / 0.05).exp()) / SR;
        out[i] = (((TWO_PI * ph).sin() + 0.35 * (TWO_PI * ph * 1.5).sin() * (-t / 0.3).exp()) * (-t / 0.7).exp()) as f32;
    }
    let thud = mul(lowpass(&noise(n, r), 400.0), &expdec(n, 0.03));
    scale(add_into(out, &thud, 0.6), 0.6 * g)
}

pub fn bassdrum(r: &mut Rng, g: f64) -> Sig {
    let n = samples(1.4);
    let mut out = silent(n);
    let mut ph = 0.0;
    for i in 0..n { let t = t_of(i); ph += (48.0 + 30.0 * (-t / 0.06).exp()) / SR; out[i] = ((TWO_PI * ph).sin() * (-t / 0.5).exp()) as f32; }
    let thud = mul(lowpass(&noise(n, r), 250.0), &expdec(n, 0.08));
    scale(add_into(out, &thud, 0.4), 0.8 * g)
}

pub fn celesta(m: f64, dur: f64) -> Sig {
    let n = samples(dur.max(0.8));
    let f = midi_hz(m);
    let mut out = silent(n);
    for i in 0..n { let t = t_of(i); out[i] = (((TWO_PI * f * t).sin() + 0.3 * (TWO_PI * f * 3.0 * t).sin() * (-t / 0.2).exp()) * (-t / 0.6).exp()) as f32; }
    scale(out, 0.35)
}

// ─── Hip-hop ──────────────────────────────────────────────────────────────────────────────────────────────

pub fn eight08(m: f64, dur: f64) -> Sig {
    let n = samples(dur.max(0.2));
    let f = midi_hz(m);
    let mut out = silent(n);
    let mut ph = 0.0;
    for i in 0..n { let t = t_of(i); ph += f * (1.0 + 0.5 * (-t / 0.03).exp()) / SR; out[i] = ((1.8 * (TWO_PI * ph).sin()).tanh() * (-t / 1.1).exp()) as f32; }
    scale(mul(out, &adsr(n, 0.002, 0.05, 1.0, 0.05)), 0.75)
}

pub fn flute(r: &mut Rng, m: f64, dur: f64) -> Sig {
    let n = samples(dur.max(0.2));
    let f0 = midi_hz(m);
    let mut out = silent(n);
    let mut ph = 0.0;
    for i in 0..n {
        let t = t_of(i);
        let vib = 1.0 + clamp01((t - 0.2) / 0.3) * 0.005 * (TWO_PI * 5.0 * t).sin();
        ph += f0 * vib / SR;
        out[i] = ((TWO_PI * ph).sin() + 0.12 * (4.0 * PI * ph).sin()) as f32;
    }
    let breath = mul(highpass(&lowpass(&noise(n, r), f0 * 3.0), f0 * 0.8), &expdec(n, 0.25));
    scale(mul(add_into(out, &breath, 0.25), &adsr(n, 0.05, 0.1, 0.85, 0.08)), 0.3)
}

// ─── Rock ─────────────────────────────────────────────────────────────────────────────────────────────────

pub fn guitar(notes: &[f64], dur: f64, mute: bool) -> Sig {
    let n = samples(dur);
    let mut s = silent(n);
    for &m in notes { for d in [-0.004f64, 0.004] { s = add_into(s, &saw(n, midi_hz(m) * (1.0 + d), d.abs() * 90.0), 0.5); } }
    let env = if mute { expdec(n, 0.09) } else { adsr(n, 0.004, 0.4, 0.7, 0.08) };
    let mut s = mul(s, &env);
    for x in s.iter_mut() { *x = (*x as f64 * 5.0).tanh() as f32; }
    scale(highpass(&lowpass(&lowpass(&s, if mute { 1500.0 } else { 3400.0 }), if mute { 2200.0 } else { 4800.0 }), 90.0), if mute { 0.4 } else { 0.32 })
}

pub fn lead_guitar(m: f64, dur: f64) -> Sig {
    let n = samples(dur.max(0.15));
    let f0 = midi_hz(m);
    let mut freq = silent(n);
    for i in 0..n { let t = t_of(i); let depth = clamp01((t - 0.15) / 0.2) * 0.006; freq[i] = (f0 * (1.0 + depth * (TWO_PI * 5.8 * t).sin())) as f32; }
    let mut s = mul(saw(n, per(&freq), 0.0), &adsr(n, 0.006, 0.2, 0.85, 0.08));
    for x in s.iter_mut() { *x = (*x as f64 * 7.0).tanh() as f32; }
    scale(highpass(&lowpass(&lowpass(&s, 3000.0), 4200.0), 200.0), 0.22)
}

pub fn tom_drum(r: &mut Rng, tone: f64, g: f64) -> Sig {
    let n = samples(0.45);
    let mut out = silent(n);
    let mut ph = 0.0;
    for i in 0..n { let t = t_of(i); ph += tone * (1.0 + 0.6 * (-t / 0.04).exp()) / SR; out[i] = ((TWO_PI * ph).sin() * (-t / 0.28).exp()) as f32; }
    scale(add_into(out, &mul(lowpass(&noise(n, r), 3000.0), &expdec(n, 0.01)), 0.3), 0.7 * g)
}

// ─── Reggae ───────────────────────────────────────────────────────────────────────────────────────────────

pub fn rim(r: &mut Rng, g: f64) -> Sig {
    let n = samples(0.12);
    let out = mul(sine(n, 820.0, 0.0), &expdec(n, 0.018));
    scale(add_into(out, &mul(highpass(&noise(n, r), 2500.0), &expdec(n, 0.008)), 0.6), 0.55 * g)
}

pub fn melodica(r: &mut Rng, m: f64, dur: f64) -> Sig {
    let n = samples(dur.max(0.15));
    let f0 = midi_hz(m);
    let mut freq = silent(n);
    for i in 0..n { freq[i] = (f0 * (1.0 + 0.003 * (TWO_PI * 4.5 * t_of(i)).sin())) as f32; }
    let reed = add_into(square(n, per(&freq), 0.38), &saw(n, per(&freq), 0.0), 0.4);
    let breath = mul(highpass(&noise(n, r), 2000.0), &expdec(n, 0.12));
    scale(mul(lowpass(&add_into(reed, &breath, 0.15), 2400.0), &adsr(n, 0.03, 0.1, 0.85, 0.07)), 0.28)
}

pub fn organ(notes: &[f64], dur: f64) -> Sig {
    let n = samples(dur);
    let mut s = silent(n);
    for &m in notes { let f = midi_hz(m); for (h, g) in [(1.0, 1.0), (2.0, 0.5), (3.0, 0.3)] { s = add_into(s, &sine(n, f * h, 0.0), g); } }
    scale(mul(s, &adsr(n, 0.004, 0.05, 0.8, 0.03)), 0.35 / notes.len() as f64)
}

pub fn chop(notes: &[f64], dur: f64) -> Sig {
    let n = samples(dur);
    let mut s = silent(n);
    for &m in notes { s = add_into(s, &saw(n, midi_hz(m), 0.0), 1.0); }
    scale(mul(highpass(&lowpass(&s, 4200.0), 900.0), &expdec(n, 0.045)), 0.5 / notes.len() as f64)
}

pub fn dub_bass(m: f64, dur: f64) -> Sig {
    let n = samples(dur.max(0.1));
    let f = midi_hz(m);
    let mut out = silent(n);
    for i in 0..n { let t = t_of(i); out[i] = ((TWO_PI * f * t).sin() + 0.25 * (4.0 * PI * f * t).sin()) as f32; }
    scale(mul(lowpass(&out, 380.0), &adsr(n, 0.01, 0.1, 0.9, 0.06)), 0.8)
}

// ─── EDM ──────────────────────────────────────────────────────────────────────────────────────────────────

pub fn saw_pluck(m: f64, dur: f64) -> Sig {
    let n = samples(dur.max(0.12));
    let s = add_into(saw(n, midi_hz(m), 0.0), &saw(n, midi_hz(m) * 1.007, 0.0), 1.0);
    let bright = mul(lowpass(&s, 5000.0), &expdec(n, 0.03));
    let body = mul(lowpass(&s, 1400.0), &expdec(n, 0.12));
    scale(add_into(bright, &body, 0.8), 0.28)
}

// ─── Country ──────────────────────────────────────────────────────────────────────────────────────────────

pub fn strum(r: &mut Rng, notes: &[f64], dur: f64, up: bool, spread: f64) -> Sig {
    let mut ns = notes.to_vec();
    ns.sort_by(|a, b| if up { b.partial_cmp(a).unwrap() } else { a.partial_cmp(b).unwrap() });
    let n = samples(dur + spread * ns.len() as f64);
    let mut out = silent(n);
    for (k, &m) in ns.iter().enumerate() {
        let s = pluck(r, m, dur, 0.75);
        let i0 = samples(k as f64 * spread);
        let mut i = 0;
        while i < s.len() && i0 + i < n { out[i0 + i] = (out[i0 + i] as f64 + s[i] as f64 * (1.0 - k as f64 * 0.06)) as f32; i += 1; }
    }
    scale(highpass(&out, 120.0), 0.9 / ns.len() as f64)
}

pub fn steel(m: f64, dur: f64) -> Sig {
    let n = samples(dur.max(0.2));
    let f1 = midi_hz(m);
    let f0 = midi_hz(m - if dur > 0.35 { 2.0 } else { 1.0 });
    let mut freq = silent(n);
    let glide = 0.09f64.min(dur * 0.3);
    for i in 0..n {
        let t = t_of(i);
        let g = (t / glide).min(1.0);
        let vib = 1.0 + clamp01((t - 0.3) / 0.3) * 0.003 * (TWO_PI * 4.5 * t).sin();
        freq[i] = ((f0 + (f1 - f0) * (g * g * (3.0 - 2.0 * g))) * vib) as f32;
    }
    let tone = add_into(lowpass(&saw(n, per(&freq), 0.0), 2200.0), &sine(n, per(&freq), 0.0), 0.8);
    scale(mul(tone, &adsr(n, 0.09, 0.3, 0.8, 0.15)), 0.28)
}

pub fn fiddle(m: f64, dur: f64) -> Sig {
    let n = samples(dur.max(0.15));
    let f0 = midi_hz(m);
    let mut freq = silent(n);
    for i in 0..n { let t = t_of(i); freq[i] = (f0 * (1.0 + (t / 0.25).min(1.0) * 0.005 * (TWO_PI * 6.0 * t).sin())) as f32; }
    let s = highpass(&lowpass(&saw(n, per(&freq), 0.0), 3500.0), 400.0);
    scale(mul(s, &adsr(n, 0.05, 0.1, 0.85, 0.08)), 0.3)
}

// ─── Funk ─────────────────────────────────────────────────────────────────────────────────────────────────

pub fn slap_bass(m: f64, dur: f64, pop: bool) -> Sig {
    let n = samples(dur.max(0.08));
    let f = midi_hz(m);
    let s = add_into(saw(n, f, 0.0), &square(n, f, 0.5), 0.5);
    let bright = mul(lowpass(&s, if pop { 4000.0 } else { 2600.0 }), &expdec(n, if pop { 0.03 } else { 0.02 }));
    let body = mul(lowpass(&s, 700.0), &expdec(n, 0.25));
    scale(mul(add_into(body, &bright, if pop { 1.2 } else { 0.8 }), &adsr(n, 0.002, 0.05, 1.0, 0.02)), 0.45)
}

pub fn clav(m: f64, dur: f64) -> Sig {
    let n = samples(dur.max(0.08));
    let s = highpass(&lowpass(&square(n, midi_hz(m), 0.2), 3800.0), 300.0);
    scale(mul(s, &expdec(n, 0.12)), 0.3)
}

pub fn brass(m: f64, dur: f64) -> Sig {
    let n = samples(dur.max(0.1));
    let f = midi_hz(m);
    let s = add_into(saw(n, f, 0.0), &saw(n, f * 1.004, 0.3), 0.8);
    let bright = mul(lowpass(&s, 3200.0), &expdec(n, 0.18));
    let dark = lowpass(&s, 1200.0);
    scale(mul(add_into(dark, &bright, 0.9), &adsr(n, 0.025, 0.12, 0.75, 0.06)), 0.22)
}

pub fn scratch(r: &mut Rng, notes: &[f64], dur: f64, dead: bool) -> Sig {
    let n = samples(dur);
    let mut s = silent(n);
    if !dead { for &m in notes { s = add_into(s, &saw(n, midi_hz(m), 0.0), 1.0 / notes.len() as f64); } }
    s = add_into(s, &highpass(&noise(n, r), 2000.0), if dead { 0.6 } else { 0.15 });
    scale(mul(highpass(&lowpass(&s, 4500.0), 700.0), &expdec(n, if dead { 0.015 } else { 0.035 })), 0.55)
}

// ─── The song-by-song sound pool ──────────────────────────────────────────────────────────────────────────

pub fn kalimba(m: f64, dur: f64) -> Sig {
    let n = samples(dur.max(0.7));
    let f = midi_hz(m);
    let mut out = silent(n);
    for i in 0..n {
        let t = t_of(i);
        out[i] = (((TWO_PI * f * t).sin() + 0.25 * (TWO_PI * f * 5.4 * t).sin() * (-t / 0.04).exp() + 0.12 * (TWO_PI * f * 2.0 * t).sin() * (-t / 0.2).exp()) * (t / 0.002).min(1.0) * (-t / 0.5).exp()) as f32;
    }
    scale(out, 0.42)
}

pub fn music_box(m: f64, dur: f64) -> Sig {
    let n = samples(dur.max(0.9));
    let f = midi_hz(m);
    let mut out = silent(n);
    for i in 0..n {
        let t = t_of(i);
        out[i] = (((TWO_PI * f * t).sin() + 0.4 * (TWO_PI * f * 3.0 * t).sin() * (-t / 0.08).exp() + 0.15 * (TWO_PI * f * 6.0 * t).sin() * (-t / 0.03).exp()) * (t / 0.001).min(1.0) * (-t / 0.7).exp()) as f32;
    }
    scale(out, 0.3)
}

pub fn harp(r: &mut Rng, m: f64, dur: f64) -> Sig { let s = pluck(r, m, dur.max(0.9), 0.97); scale(lowpass(&s, 4200.0), 0.8) }

pub fn nylon(r: &mut Rng, m: f64, dur: f64) -> Sig { scale(lowpass(&pluck(r, m, dur.max(0.5), 0.88), 2400.0), 1.0) }

pub fn sax(r: &mut Rng, m: f64, dur: f64) -> Sig {
    let n = samples(dur.max(0.12));
    let f0 = midi_hz(m);
    let mut freq = silent(n);
    for i in 0..n { let t = t_of(i); freq[i] = (f0 * (1.0 + clamp01((t - 0.2) / 0.25) * 0.006 * (TWO_PI * 5.3 * t).sin())) as f32; }
    let body = add_into(square(n, per(&freq), 0.42), &saw(n, per(&freq), 0.0), 0.6);
    let breath = mul(highpass(&noise(n, r), 1800.0), &adsr(n, 0.02, 0.1, 0.4, 0.05));
    scale(mul(lowpass(&lowpass(&add_into(body, &breath, 0.12), 2600.0), 3400.0), &adsr(n, 0.035, 0.12, 0.8, 0.07)), 0.24)
}

pub fn clarinet(m: f64, dur: f64) -> Sig {
    let n = samples(dur.max(0.12));
    let f0 = midi_hz(m);
    let mut freq = silent(n);
    for i in 0..n { freq[i] = (f0 * (1.0 + 0.002 * (TWO_PI * 4.8 * t_of(i)).sin())) as f32; }
    scale(mul(lowpass(&square(n, per(&freq), 0.5), 2000.0), &adsr(n, 0.05, 0.1, 0.85, 0.08)), 0.22)
}

pub fn steel_pan(m: f64, dur: f64) -> Sig {
    let n = samples(dur.max(0.6));
    let f = midi_hz(m);
    let mut out = silent(n);
    for i in 0..n {
        let t = t_of(i);
        out[i] = (((TWO_PI * f * t).sin() + 0.5 * (TWO_PI * f * 2.0 * t).sin() * (-t / 0.25).exp() + 0.3 * (TWO_PI * f * 3.01 * t).sin() * (-t / 0.12).exp()) * (t / 0.004).min(1.0) * (-t / 0.45).exp()) as f32;
    }
    scale(out, 0.3)
}

pub fn harmonica(m: f64, dur: f64) -> Sig {
    let n = samples(dur.max(0.12));
    let f1 = midi_hz(m);
    let mut freq = silent(n);
    for i in 0..n { let t = t_of(i); let g = (t / 0.05).min(1.0); freq[i] = (f1 * (0.97 + 0.03 * g) * (1.0 + 0.004 * (TWO_PI * 6.0 * t).sin())) as f32; }
    let s = add_into(square(n, per(&freq), 0.3), &saw(n, per(&freq), 0.0), 0.5);
    scale(mul(highpass(&lowpass(&s, 3000.0), 350.0), &adsr(n, 0.03, 0.1, 0.8, 0.06)), 0.22)
}

pub fn whistle(r: &mut Rng, m: f64, dur: f64) -> Sig {
    let n = samples(dur.max(0.12));
    let f0 = midi_hz(m);
    let mut out = silent(n);
    let mut ph = 0.0;
    for i in 0..n { let t = t_of(i); ph += f0 * (1.0 + (t / 0.3).min(1.0) * 0.007 * (TWO_PI * 5.5 * t).sin()) / SR; out[i] = (TWO_PI * ph).sin() as f32; }
    let air = mul(highpass(&lowpass(&noise(n, r), f0 * 2.0), f0 * 0.7), &expdec(n, 0.3));
    scale(mul(add_into(out, &air, 0.15), &adsr(n, 0.04, 0.1, 0.85, 0.07)), 0.26)
}

pub fn wurli(m: f64, dur: f64) -> Sig {
    let n = samples(dur.max(0.2));
    let f = midi_hz(m);
    let mut out = silent(n);
    for i in 0..n {
        let t = t_of(i);
        let idx = 2.6 * (-t / 0.12).exp();
        out[i] = ((1.6 * (TWO_PI * f * t + idx * (TWO_PI * f * t).sin()).sin()).tanh() * (0.9 + 0.1 * (TWO_PI * 5.5 * t).sin())) as f32;
    }
    scale(mul(lowpass(&out, 3200.0), &adsr(n, 0.004, 0.5, 0.45, 0.15)), 0.36)
}

pub fn soft_synth(m: f64, dur: f64) -> Sig {
    let n = samples(dur.max(0.12));
    let f = midi_hz(m);
    scale(mul(add_into(sine(n, f, 0.0), &tri(n, f * 2.0), 0.2), &adsr(n, 0.03, 0.2, 0.7, 0.12)), 0.3)
}

pub fn synth_brass(m: f64, dur: f64) -> Sig {
    let n = samples(dur.max(0.12));
    let f = midi_hz(m);
    let s = add_into(saw(n, f * 0.997, 0.0), &saw(n, f * 1.004, 0.4), 1.0);
    let bright = mul(lowpass(&s, 3600.0), &expdec(n, 0.12));
    let dark = lowpass(&s, 1300.0);
    scale(mul(add_into(dark, &bright, 1.1), &adsr(n, 0.04, 0.2, 0.7, 0.1)), 0.18)
}

pub fn organ_lead(m: f64, dur: f64) -> Sig {
    let n = samples(dur.max(0.1));
    let f = midi_hz(m);
    let mut out = silent(n);
    for i in 0..n {
        let t = t_of(i);
        let w = 1.0 + 0.003 * (TWO_PI * 6.5 * t).sin();
        out[i] = (((TWO_PI * f * w * t).sin() + 0.5 * (4.0 * PI * f * w * t).sin() + 0.3 * (6.0 * PI * f * w * t).sin()) * (0.85 + 0.15 * (TWO_PI * 6.5 * t).sin())) as f32;
    }
    scale(mul(out, &adsr(n, 0.006, 0.05, 0.9, 0.05)), 0.2)
}
