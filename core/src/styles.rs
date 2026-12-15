//! lib/styles.mjs hooks: how each style plays the layers the arranger asks for.
//! The plain data (names, keys, tempos, progressions, reverb sizes) is generated into data.rs.
use crate::arrange::{Ctx, Do};
use crate::dsp::{expdec, mul, samples, scale, Sig};
use crate::instruments as i;
use crate::rng::Rng;
use crate::sounds::Voice;

fn arp_of(ch: &[f64]) -> Vec<f64> { let mut v = ch.to_vec(); v.push(ch[0] + 12.0); v }
fn fold(mut m: f64, lo: f64, hi: f64) -> f64 { while m > hi { m -= 12.0; } while m < lo { m += 12.0; } m }
fn sorted(mut v: Vec<f64>) -> Vec<f64> { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v }
/// Open-position guitar chord: the triad spread over four strings.
fn open(ch: &[f64]) -> Vec<f64> { let r = fold(ch[0], 43.0, 54.0); sorted(vec![r, fold(ch[2], r + 1.0, r + 12.0), fold(ch[0], r + 8.0, r + 16.0), fold(ch[1], r + 12.0, r + 23.0)]) }
fn ch3(ch: &[f64]) -> f64 { ch.get(3).copied().unwrap_or(ch[2] + 3.0) }
fn funk_voicing(ch: &[f64]) -> Vec<f64> { sorted([ch[1], ch[2], ch3(ch), ch[0] + 14.0].iter().map(|m| fold(*m, 58.0, 74.0)).collect()) }
fn power(ch: &[f64]) -> Vec<f64> { let r = fold(ch[0], 40.0, 51.0); vec![r, r + 7.0, r + 12.0] }
fn low(mut m: f64) -> f64 { while m > 51.0 { m -= 12.0; } while m < 40.0 { m += 12.0; } m }
fn jazz_voicing(ch: &[f64]) -> Vec<f64> {
    sorted([ch[1], ch[2], ch3(ch), ch[0] + 14.0].iter().map(|m| { let mut m = *m; while m > 72.0 { m -= 12.0; } while m < 55.0 { m += 12.0; } m }).collect())
}
fn ms(t: f64) -> i64 { crate::jsmath::round(t * 1000.0) as i64 }
fn d(tone: f64, tail: f64) -> Do { Do { tone: Some(tone), tail: Some(tail), ..Default::default() } }

struct FourOpts { clap: bool, open_hat: bool, snare_tone: f64, snare_tail: f64 }
const FOUR: FourOpts = FourOpts { clap: false, open_hat: false, snare_tone: 200.0, snare_tail: 0.15 };
fn four_on_floor(c: &mut Ctx, t: f64, beat: f64, level: &str, o: FourOpts) {
    if level == "half" { c.drum("kick", t, 0.8, Do::default()); c.drum("hat", t + beat * 2.5, 0.25, Do::default()); return; }
    for q in 0..4 {
        let bt = t + q as f64 * beat;
        if level == "full" { c.drum("kick", bt, 0.85, Do::default()); } else if level == "light" && q % 2 == 0 { c.drum("kick", bt, 0.7, Do::default()); }
        if level == "full" && q % 2 == 1 {
            if o.clap { c.drum("clap", bt, 0.7, Do::default()); }
            else { c.drum("snare", bt, 0.7, Do { tone: Some(o.snare_tone), tail: Some(o.snare_tail), bus: Some("snare"), ..Default::default() }); }
        }
        c.drum("hat", bt + beat / 2.0, if level == "full" { 0.4 } else { 0.25 }, Do { open: Some(o.open_hat && q % 2 == 1), ..Default::default() });
    }
}

/// Snare roll that tightens and rises across a build block.
pub fn build_roll(c: &mut Ctx, t: f64, beat: f64, bar_in_block: i64, block_bars: i64) {
    if c.style_id() == "orchestral" {
        let m = low(c.root); let mut r = c.rng(&format!("roll:{}", ms(t)));
        for k in 0..16 {
            let frac = (bar_in_block * 16 + k) as f64 / (block_bars * 16) as f64;
            c.play("timpani", "timpani", &[m], t + k as f64 * beat / 4.0, i::timpani(&mut r, m, 0.4), 0.2 + 0.6 * frac, 0.0, "main");
        }
        return;
    }
    let steps = if (bar_in_block as f64) < block_bars as f64 / 2.0 { 8 } else { 16 };
    for k in 0..steps {
        let frac = (bar_in_block * 16) as f64 + k as f64 * (16.0 / steps as f64);
        let frac = frac / (block_bars * 16) as f64;
        c.drum("snare", t + k as f64 * (4.0 * beat) / steps as f64, 0.35 + 0.5 * frac, Do { tone: Some(200.0 + 120.0 * frac), tail: Some(0.08), bus: Some("snare"), ..Default::default() });
    }
}

// ── the style's own voices for lead, counter-line and bells ────────────────────────────────────────────────
pub fn lead_voice(style: &str, m: f64, dur: f64, r: &mut Rng) -> Sig {
    match style {
        "synthwave" => i::lead(m, dur),
        "pop" => i::pluck(r, m, dur.max(0.4), 0.7),
        "chip" => i::sqlead(m, dur, 0.5),
        "lofi" => i::epiano(m, dur.max(0.3)),
        "marimba" => i::marimba(m, dur.max(0.5)),
        "jazz" => i::vibes(m, dur),
        "orchestral" => i::horn(m - 12.0, dur.max(0.35)),
        "hiphop" => i::flute(r, m, dur),
        "rock" => i::lead_guitar(m, dur),
        "reggae" => i::melodica(r, m, dur),
        "edm" => i::supersaw(m, dur.max(0.15), 5200.0, 5),
        "country" => i::steel(m, dur),
        _ => i::brass(m, dur), // funk
    }
}
pub fn counter_voice(style: &str, m: f64, dur: f64, _r: &mut Rng) -> Sig {
    match style {
        "synthwave" => i::sqlead(m, dur, 0.25),
        "pop" => i::marimba(m, dur.max(0.3)),
        "chip" => i::sqlead(m, dur, 0.125),
        "lofi" => i::vibes(m, dur.max(0.6)),
        "marimba" => i::kalimba(m, dur.max(0.6)),
        "jazz" => i::piano(m, dur.max(0.3)),
        "orchestral" => i::strings(&[m], dur.max(0.4), 3400.0),
        "hiphop" => i::epiano(m, dur.max(0.3)),
        "rock" => i::lead_guitar(m - 12.0, dur),
        "reggae" => i::organ(&[m], dur.max(0.2)),
        "edm" => i::saw_pluck(m, dur.min(0.3)),
        "country" => i::fiddle(m, dur),
        _ => i::clav(m, dur.min(0.3)), // funk
    }
}
pub fn bell_voice(style: &str, m: f64, dur: f64, _r: &mut Rng) -> Sig {
    match style {
        "chip" => i::chip_bell(m + 12.0, dur),
        "lofi" => i::epiano(m + 12.0, dur),
        "marimba" => i::marimba(m + 12.0, dur),
        "jazz" => i::vibes(m + 12.0, dur),
        "orchestral" => i::celesta(m + 12.0, dur),
        "rock" => i::lead_guitar(m + 12.0, dur.min(0.5)),
        "reggae" => i::steel_pan(m + 12.0, dur),
        "edm" => i::saw_pluck(m + 12.0, dur.min(0.4)),
        "country" => i::fiddle(m + 12.0, dur.min(0.6)),
        "funk" => i::clav(m + 12.0, dur.min(0.3)),
        _ => i::glass(m + 12.0, dur), // synthwave, pop, hiphop
    }
}
pub fn lead_gain(style: &str) -> f64 { crate::blueprint::style_data(style).and_then(|s| s.lead_gain).unwrap_or(0.7) }
pub fn counter_gain(style: &str) -> f64 { crate::blueprint::style_data(style).and_then(|s| s.counter_gain).unwrap_or(0.4) }
pub fn bell_gain(style: &str) -> f64 { crate::blueprint::style_data(style).and_then(|s| s.bell_gain).unwrap_or(0.6) }
pub fn style_voice(style: &str, slot: &str) -> Voice {
    let st = style.to_string();
    match slot {
        "lead" => Voice { name: "lead".into(), gain: lead_gain(style), f: Box::new(move |m, dd, r| lead_voice(&st, m, dd, r)) },
        "counter" => Voice { name: "counter".into(), gain: counter_gain(style), f: Box::new(move |m, dd, r| counter_voice(&st, m, dd, r)) },
        _ => Voice { name: "bell".into(), gain: bell_gain(style), f: Box::new(move |m, dd, r| bell_voice(&st, m, dd, r)) },
    }
}

// ── layers ───────────────────────────────────────────────────────────────────────────────────────────────
pub fn pad(c: &mut Ctx, ch: &[f64], t: f64, dur: f64, fc: Option<f64>) {
    let beat = c.beat;
    match c.style_id() {
        "synthwave" => c.play("pad", "pad", ch, t, i::pad(ch, dur, fc.unwrap_or(2400.0)), 0.38, 0.0, "pads"),
        "pop" => {
            c.play("pad", "supersaw", &[ch[0]], t, i::supersaw(ch[0], dur, fc.unwrap_or(2600.0), 5), 0.22, -0.3, "pads");
            for m in &ch[1..] { c.play("pad", "supersaw", &[*m], t, i::supersaw(*m, dur, fc.unwrap_or(2600.0), 5), 0.18, 0.3, "pads"); }
        }
        "chip" => {}
        "lofi" => for (k, m) in ch.iter().enumerate() { c.play("pad", "epiano", &[*m], t + k as f64 * 0.012, i::epiano(*m, dur * 0.95), 0.35, (k as f64 - 1.5) * 0.25, "main"); },
        "marimba" => c.play("pad", "pad", ch, t, i::pad(ch, dur, fc.unwrap_or(1400.0)), 0.25, 0.0, "pads"),
        "jazz" => {
            let v = jazz_voicing(ch);
            let bars = crate::jsmath::round(dur / (4.0 * beat)).max(1.0) as i64;
            for b in 0..bars {
                let tb = t + b as f64 * 4.0 * beat;
                for (k, m) in v.iter().enumerate() { c.play("pad", "piano", &[*m], tb + k as f64 * 0.008, i::piano(*m, beat * 1.3), 0.28, (k as f64 - 1.5) * 0.2, "main"); }
                if dur >= 2.0 * beat { for (k, m) in v.iter().enumerate() { let sw = c.swing; c.play("pad", "piano", &[*m], tb + 1.5 * beat + sw + k as f64 * 0.008, i::piano(*m, beat * 0.45), 0.22, (k as f64 - 1.5) * 0.2, "main"); } }
            }
        }
        "orchestral" => { let n = [ch[0] - 12.0, ch[0], ch[1], ch[2]]; c.play("pad", "strings", &n, t, i::strings(&n, dur, fc.unwrap_or(2600.0)), 0.55, 0.0, "pads"); }
        "hiphop" => for (k, m) in ch.iter().enumerate() { c.play("pad", "epiano", &[*m], t + k as f64 * 0.01, i::epiano(*m, dur * 0.95), 0.3, (k as f64 - 1.5) * 0.25, "main"); },
        "rock" => {
            let pc = power(ch);
            if c.energy >= 0.8 {
                let mut b = 0.0;
                while b < dur - 1e-6 {
                    c.play("pad", "guitar", &pc, t + b, i::guitar(&pc, (1.5 * beat).min(dur - b), false), 0.5, -0.35, "main");
                    c.play("pad", "guitar", &pc, t + b + 1.5 * beat, i::guitar(&pc, (2.5 * beat).min(dur - b - 1.5 * beat), false), 0.5, 0.35, "main");
                    b += 4.0 * beat;
                }
            } else {
                let n = crate::jsmath::round(dur / (beat / 2.0)) as i64;
                for k in 0..n { c.play("pad", "guitar", &pc, t + k as f64 * beat / 2.0, i::guitar(&pc, beat / 2.0, true), 0.45, if k % 2 == 1 { 0.3 } else { -0.3 }, "main"); }
            }
        }
        "reggae" => {
            let v = sorted(ch.iter().map(|m| fold(*m, 60.0, 76.0)).collect());
            let n = crate::jsmath::round(dur / beat) as i64;
            for q in 0..n {
                let tq = t + q as f64 * beat;
                if q % 2 == 1 { c.play("pad", "chop", &v, tq, i::chop(&v, 0.12), 0.6, 0.35, "main"); }
                let sw = c.swing;
                c.play("pad", "organ", &v, tq + beat / 2.0 + sw, i::organ(&v, beat * 0.3), 0.35, -0.3, "main");
            }
        }
        "edm" => {
            let mut v = vec![ch[0] - 12.0]; v.extend_from_slice(ch);
            for (k, m) in v.iter().enumerate() { c.play("pad", "supersaw", &[*m], t, i::supersaw(*m, dur, fc.unwrap_or(3200.0), 5), 0.2, (k as f64 - 1.5) * 0.35, "pads"); }
        }
        "country" => {
            let v = open(ch);
            let mut r = c.rng(&format!("strum:{}", ms(t)));
            let n = crate::jsmath::round(dur / beat) as i64;
            for q in 0..n {
                if q % 2 == 1 { c.play("pad", "strum", &v, t + q as f64 * beat, i::strum(&mut r, &v, beat * 0.9, false, 0.012), 0.7, 0.25, "main"); }
                if q % 4 == 3 { c.play("pad", "strum", &v, t + (q as f64 + 0.5) * beat, i::strum(&mut r, &v[2..], beat * 0.4, true, 0.012), 0.45, 0.25, "main"); }
            }
        }
        _ => { // funk
            let v = funk_voicing(ch);
            if c.energy >= 0.8 {
                let mut b = 0.0;
                while b < dur - 1e-6 {
                    for (q, len) in [(0.0, 0.4), (1.75, 0.3), (2.5, 0.6)] {
                        if b + q * beat < dur { for (k, m) in v.iter().enumerate() { c.play("pad", "brass", &[*m], t + b + q * beat, i::brass(*m, len * beat), 0.3, (k as f64 - 1.5) * 0.3, "main"); } }
                    }
                    b += 4.0 * beat;
                }
            } else { for (k, m) in v.iter().enumerate() { c.play("pad", "epiano", &[*m], t, i::epiano(*m, dur * 0.95), 0.22, (k as f64 - 1.5) * 0.3, "main"); } }
        }
    }
}

pub fn arp(c: &mut Ctx, ch: &[f64], t: f64, beats: f64, beat: f64) {
    match c.style_id() {
        "synthwave" => {
            let a = arp_of(ch);
            for k in 0..(beats * 4.0).ceil() as i64 {
                let m = a[(k % 4) as usize] + 12.0;
                c.play("arp", "sqlead", &[m], t + k as f64 * beat / 4.0, scale(i::sqlead(m, beat / 4.0 * 0.7, 0.5), 1.2), 0.33, if k % 2 == 1 { 0.25 } else { -0.25 }, "main");
            }
        }
        "pop" => {
            let a = arp_of(ch); let mut r = c.rng("arp");
            for k in 0..(beats * 2.0).ceil() as i64 {
                let m = *r.pick(&a) + 12.0;
                let sig = i::pluck(&mut r, m, 0.5, 0.6);
                let pan = r.float(-0.5, 0.5);
                c.play("arp", "pluck", &[m], t + k as f64 * beat / 2.0, sig, 0.5, pan, "main");
            }
        }
        "chip" => for k in 0..(beats * 4.0).ceil() as i64 {
            let m = ch[(k % 3) as usize] + 12.0;
            c.play("arp", "sqlead", &[m], t + k as f64 * beat / 4.0, i::sqlead(m, beat / 4.0 * 0.8, 0.125), 0.25, 0.3, "main");
        },
        "lofi" | "jazz" | "reggae" => {}
        "marimba" => for k in 0..(beats * 2.0).ceil() as i64 { let m = ch[(k % 3) as usize]; c.play("arp", "marimba", &[m], t + k as f64 * beat / 2.0, i::marimba(m, 0.5), 0.25, 0.4, "main"); },
        "orchestral" => {
            let up = [ch[0], ch[1], ch[2], ch[0] + 12.0, ch[2], ch[1]];
            for k in 0..(beats * 2.0).ceil() as i64 { let m = up[(k % 6) as usize] + 12.0; c.play("arp", "pizz", &[m], t + k as f64 * beat / 2.0, i::pizz(m, beat / 2.0), 0.42, if k % 2 == 1 { 0.3 } else { -0.3 }, "main"); }
        }
        "hiphop" => {
            let mut q = 0.0;
            while q < beats {
                let sw = c.swing;
                c.play("arp", "epiano", &[ch[2] + 12.0], t + (q + 1.5) * beat + sw, i::epiano(ch[2] + 12.0, beat * 0.4), 0.2, 0.3, "main");
                q += 2.0;
            }
        }
        "rock" => {
            let up = [ch[0], ch[2], ch[0] + 12.0, ch[2]];
            for k in 0..(beats * 2.0).ceil() as i64 {
                let m = fold(up[(k % 4) as usize], 52.0, 71.0);
                let mut r = c.rng("riff");
                c.play("arp", "pluck", &[m], t + k as f64 * beat / 2.0, i::pluck(&mut r, m, beat, 0.4), 0.3, 0.4, "main");
            }
        }
        "edm" => {
            let up = [ch[0], ch[1], ch[2], ch[0] + 12.0, ch[2], ch[1], ch[0] + 12.0, ch[1] + 12.0];
            for k in 0..(beats * 4.0).ceil() as i64 { let m = up[(k % 8) as usize] + 12.0; c.play("arp", "sawPluck", &[m], t + k as f64 * beat / 4.0, i::saw_pluck(m, beat / 4.0), 0.28, if k % 2 == 1 { 0.3 } else { -0.3 }, "pads"); }
        }
        "country" => {
            let roll = [fold(ch[0], 55.0, 66.0), fold(ch[1], 62.0, 73.0), fold(ch[2], 67.0, 78.0)];
            let mut r = c.rng(&format!("banjo:{}", ms(t)));
            for k in 0..(beats * 2.0).ceil() as i64 { let m = roll[(k % 3) as usize]; c.play("arp", "banjo", &[m], t + k as f64 * beat / 2.0, i::pluck(&mut r, m, beat * 0.6, 0.92), 0.32, -0.35, "main"); }
        }
        _ => { // funk: chicken scratch
            let v: Vec<f64> = funk_voicing(ch).iter().map(|m| fold(*m, 64.0, 79.0)).collect();
            let mut r = c.rng(&format!("scratch:{}", ms(t)));
            for s in 0..(beats * 4.0).ceil() as i64 {
                let accent = s % 4 == 1 || s % 4 == 3;
                let dead = !accent && s % 2 == 0 && s % 8 != 0;
                c.play("arp", "scratch", &v, t + s as f64 * beat / 4.0, i::scratch(&mut r, &v, beat / 4.0, dead), if accent { 0.55 } else { 0.3 }, 0.45, "main");
            }
        }
    }
}

pub fn bass(c: &mut Ctx, ch: &[f64], t: f64, beats: f64, beat: f64, energy: f64, next: &[f64]) {
    match c.style_id() {
        "synthwave" => for k in 0..(beats * 2.0).ceil() as i64 {
            let fc = 600.0 + 400.0 * (k % 2) as f64 + 500.0 * energy;
            c.play("bass", "sawbass", &[ch[0] - 24.0], t + k as f64 * beat / 2.0, i::sawbass(ch[0] - 24.0, beat / 2.0 * 0.85, fc), 0.75, 0.0, "main");
        },
        "pop" => for k in 0..(beats * 2.0).ceil() as i64 { c.play("bass", "sawbass", &[ch[0] - 24.0], t + k as f64 * beat / 2.0, i::sawbass(ch[0] - 24.0, beat / 2.0 * 0.9, 700.0), 0.8, 0.0, "main"); },
        "chip" => for k in 0..(beats * 2.0).ceil() as i64 { let m = if k % 2 == 1 { ch[0] } else { ch[0] - 12.0 }; c.play("bass", "tribass", &[m], t + k as f64 * beat / 2.0, i::tribass(m, beat / 2.0 * 0.9), 0.7, 0.0, "main"); },
        "lofi" => {
            c.play("bass", "subbass", &[ch[0] - 24.0], t, i::subbass(ch[0] - 24.0, beat * 1.5), 0.8, 0.0, "main");
            if beats > 2.0 { let sw = c.swing; c.play("bass", "subbass", &[ch[0] - 24.0], t + beat * 2.5 + sw, i::subbass(ch[0] - 24.0, beat * 0.9), 0.6, 0.0, "main"); }
        }
        "marimba" => c.play("bass", "subbass", &[ch[0] - 24.0], t, i::subbass(ch[0] - 24.0, beats * beat * 0.95), 0.5, 0.0, "main"),
        "jazz" => {
            let mut r = c.rng(&format!("walk:{}", ms(t)));
            let (root, target) = (low(ch[0]), low(next[0]));
            let mut m = root;
            let nb = beats.ceil() as i64;
            for q in 0..nb {
                if q == 0 { m = root; }
                else if q as f64 == beats - 1.0 { m = target + if m > target { 1.0 } else { -1.0 }; }
                else { m = low(*r.pick(&[ch[1], ch[2], ch.get(3).copied().unwrap_or(ch[2]), ch[0] + 12.0])); }
                c.play("bass", "upright", &[m], t + q as f64 * beat, i::upright(m, beat * 0.95), 0.85, 0.0, "main");
            }
        }
        "orchestral" => c.play("bass", "strings", &[ch[0] - 24.0], t, i::strings(&[ch[0] - 24.0], beats * beat, 900.0), 0.7, 0.0, "main"),
        "hiphop" => {
            let m = fold(ch[0], 28.0, 39.0);
            let hits = [0.0, 1.75, 2.5];
            let mut b = 0.0;
            while b < beats {
                let live: Vec<f64> = hits.iter().copied().filter(|h| b + h < beats).collect();
                for (k, h) in live.iter().enumerate() {
                    let end = if k + 1 < live.len() { live[k + 1] } else { 4f64.min(beats - b) };
                    c.play("bass", "eight08", &[m], t + (b + h) * beat, i::eight08(m, (end - h) * beat * 0.95), 0.8, 0.0, "main");
                }
                b += 4.0;
            }
        }
        "rock" => { let m = fold(ch[0], 28.0, 40.0); for k in 0..(beats * 2.0).ceil() as i64 { c.play("bass", "sawbass", &[m], t + k as f64 * beat / 2.0, i::sawbass(m, beat / 2.0 * 0.85, 1200.0), 0.75, 0.0, "main"); } }
        "reggae" => {
            let root = fold(ch[0], 36.0, 47.0); let (fifth, oct) = (root + 7.0, root + 12.0);
            let bars: [&[(f64, f64, f64)]; 2] = [&[(0.0, root, 1.4), (1.5, fifth, 0.45), (2.0, root, 0.9), (3.0, oct, 0.45), (3.5, fifth, 0.45)], &[(0.5, root, 0.9), (1.5, root, 0.45), (2.0, fifth, 0.9), (3.0, root, 0.9)]];
            let mut b = 0.0;
            while b < beats {
                let pat = bars[(crate::jsmath::round(t / (4.0 * beat) + b / 4.0) as i64 % 2) as usize];
                for (q, m, len) in pat { if b + q < beats { c.play("bass", "dubBass", &[*m], t + (b + q) * beat, i::dub_bass(*m, len * beat), 0.85, 0.0, "main"); } }
                b += 4.0;
            }
        }
        "edm" => { let m = fold(ch[0], 33.0, 44.0); for q in 0..beats.ceil() as i64 { c.play("bass", "sawbass", &[m], t + (q as f64 + 0.5) * beat, i::sawbass(m, beat * 0.45, 900.0), 0.85, 0.0, "main"); } }
        "country" => {
            let root = fold(ch[0], 36.0, 47.0); let fifth = if root + 7.0 > 50.0 { root - 5.0 } else { root + 7.0 };
            let mut q = 0.0;
            while q < beats { let m = if ((q / 2.0) as i64) % 2 == 0 { root } else { fifth }; c.play("bass", "sawbass", &[m], t + q * beat, i::sawbass(m, beat * 0.9, 900.0), 0.8, 0.0, "main"); q += 2.0; }
            if next[0] != ch[0] && beats >= 4.0 {
                let to = fold(next[0], 36.0, 47.0); let step = if to > root { 1.0 } else { -1.0 };
                c.play("bass", "sawbass", &[to - step * 2.0], t + (beats - 1.0) * beat, i::sawbass(to - step * 2.0, beat * 0.45, 900.0), 0.6, 0.0, "main");
                c.play("bass", "sawbass", &[to - step], t + (beats - 0.5) * beat, i::sawbass(to - step, beat * 0.45, 900.0), 0.6, 0.0, "main");
            }
        }
        _ => { // funk: slap
            let root = fold(ch[0], 28.0, 39.0); let (oct, b7, fifth) = (root + 12.0, root + 10.0, root + 7.0);
            let bar: [(f64, f64, f64, bool); 8] = [(0.0, root, 0.3, false), (0.75, root, 0.15, false), (1.5, oct, 0.12, true), (1.75, root, 0.2, false), (2.5, b7, 0.25, false), (3.0, fifth, 0.15, false), (3.5, oct, 0.12, true), (3.75, b7, 0.15, false)];
            let mut b = 0.0;
            while b < beats { for (q, m, len, pop) in bar { if b + q < beats { c.play("bass", "slapBass", &[m], t + (b + q) * beat, i::slap_bass(m, len * beat * 2.0, pop), 0.85, 0.0, "main"); } } b += 4.0; }
        }
    }
}

pub fn drums(c: &mut Ctx, t: f64, beat: f64, level: &str) {
    let dd = Do::default;
    match c.style_id() {
        "synthwave" => four_on_floor(c, t, beat, level, FourOpts { open_hat: true, ..FOUR }),
        "pop" => four_on_floor(c, t, beat, level, FourOpts { clap: true, ..FOUR }),
        "chip" => {
            if level == "half" { c.drum("kick", t, 0.7, dd()); return; }
            for q in 0..4 {
                let bt = t + q as f64 * beat;
                if (level != "light" || q == 0) && q % 2 == 0 { c.drum("kick", bt, 0.8, dd()); }
                if level == "full" && q % 2 == 1 { c.drum("snare", bt, 0.6, d(250.0, 0.06)); }
                c.drum("hat", bt + beat / 2.0, 0.45, dd());
            }
        }
        "lofi" => {
            let sw = c.swing;
            if level == "half" { c.drum("kick", t, 0.6, dd()); return; }
            c.drum("kick", t, 0.8, dd());
            if level == "full" {
                c.drum("kick", t + beat * 2.5 + sw, 0.6, dd());
                let o = Do { tone: Some(180.0), tail: Some(0.1), lp: Some(5000.0), ..Default::default() };
                c.drum("snare", t + beat, 0.5, o.clone()); c.drum("snare", t + beat * 3.0, 0.5, o);
            }
            for q in 0..4 { c.drum("hat", t + q as f64 * beat, 0.25, dd()); c.drum("hat", t + (q as f64 + 0.5) * beat + sw, 0.2, dd()); }
        }
        "marimba" => {
            if level == "full" || level == "light" { c.drum("kick", t, 0.6, dd()); c.drum("kick", t + 2.0 * beat, 0.6, dd()); }
            if level == "half" { c.drum("kick", t, 0.5, dd()); }
            for s in 0..16 { c.drum("shaker", t + s as f64 * beat / 4.0, if s % 2 == 1 { 0.6 } else { 0.35 }, dd()); }
        }
        "jazz" => {
            let sw = c.swing;
            let ride: &[f64] = if level == "half" { &[0.0, 2.0] } else { &[0.0, 1.0, 1.5, 2.0, 3.0, 3.5] };
            for q in ride { let off = q % 1.0 != 0.0; c.drum("ride", t + q * beat + if off { sw } else { 0.0 }, if off { 0.55 } else { 0.8 }, dd()); }
            if level != "none" { c.drum("hat", t + beat, 0.35, dd()); c.drum("hat", t + 3.0 * beat, 0.35, dd()); }
            if level == "full" {
                for q in 0..4 { c.drum("kick", t + q as f64 * beat, 0.22, dd()); }
                let mut r = c.rng(&format!("comp:{}", ms(t)));
                for q in [0.5, 1.5, 2.5, 3.5] { if r.chance(0.3) { c.drum("brush", t + q * beat + sw, 0.6, dd()); } }
                c.drum("brush", t + beat, 0.45, dd()); c.drum("brush", t + 3.0 * beat, 0.45, dd());
            }
        }
        "orchestral" => {
            let root = c.root;
            let m = if low(root) - 12.0 >= 36.0 { low(root) - 12.0 } else { low(root) };
            let mut r = c.rng(&format!("timp:{}", ms(t)));
            if level == "full" {
                c.drum("bassdrum", t, 0.5, dd());
                c.play("timpani", "timpani", &[m], t, i::timpani(&mut r, m, 1.0), 0.7, 0.0, "main");
                c.play("timpani", "timpani", &[m + 7.0], t + 2.0 * beat, i::timpani(&mut r, m + 7.0, 1.0), 0.55, 0.0, "main");
            } else if level == "light" { c.play("timpani", "timpani", &[m], t, i::timpani(&mut r, m, 0.7), 0.5, 0.0, "main"); }
            else if level == "half" { c.drum("bassdrum", t, 0.35, dd()); }
        }
        "hiphop" => {
            let sw = c.swing;
            let at = |q: f64| t + q * beat;
            if level == "full" {
                for q in [0.0, 1.75, 2.5] { c.drum("kick", at(q), 0.95, dd()); }
                for q in [1.0, 3.0] { c.drum("snare", at(q), 0.75, d(200.0, 0.14)); c.drum("clap", at(q), 0.45, dd()); }
                for e in 0..8 { c.drum("hat", at(e as f64 / 2.0) + if e % 2 == 1 { sw } else { 0.0 }, if e % 2 == 1 { 0.28 } else { 0.4 }, dd()); }
                c.drum("hat", at(3.75) + sw / 2.0, 0.18, dd());
            } else if level == "light" {
                for q in [0.0, 2.5] { c.drum("kick", at(q), 0.8, dd()); }
                for q in [1.0, 3.0] { c.drum("snare", at(q), 0.5, d(200.0, 0.14)); }
                for q in 0..4 { c.drum("hat", at(q as f64), 0.3, dd()); }
            } else if level == "half" {
                c.drum("kick", at(0.0), 0.8, dd()); c.drum("snare", at(2.0), 0.55, d(200.0, 0.14));
                for q in 0..4 { c.drum("hat", at(q as f64), 0.25, dd()); }
            }
        }
        "rock" => {
            let at = |q: f64| t + q * beat;
            let fill_bar = level == "full" && c.bar % 4 == 3;
            if level == "full" {
                let ks: &[f64] = if fill_bar { &[0.0, 1.0] } else { &[0.0, 2.0, 2.5] };
                for q in ks { c.drum("kick", at(*q), 0.95, dd()); }
                c.drum("snare", at(1.0), 0.85, d(180.0, 0.2));
                if !fill_bar { c.drum("snare", at(3.0), 0.85, d(180.0, 0.2)); }
                let energy = c.energy;
                for e in 0..(if fill_bar { 4 } else { 8 }) {
                    c.drum("hat", at(e as f64 / 2.0), if e % 2 == 1 { 0.3 } else { 0.45 }, Do { open: Some(energy >= 0.8 && e % 4 == 2), ..Default::default() });
                }
                if fill_bar {
                    let toms = [220.0, 220.0, 180.0, 180.0, 150.0, 150.0, 120.0, 120.0];
                    for (k, tone) in toms.iter().enumerate() { c.drum("tom", at(2.0 + k as f64 / 4.0), 0.7 + k as f64 * 0.03, Do { tone: Some(*tone), ..Default::default() }); }
                }
            } else if level == "light" {
                c.drum("kick", at(0.0), 0.8, dd()); c.drum("kick", at(2.0), 0.7, dd());
                for q in [1.0, 3.0] { c.drum("snare", at(q), 0.55, d(180.0, 0.2)); }
                for q in 0..4 { c.drum("hat", at(q as f64), 0.35, dd()); }
            } else if level == "half" {
                c.drum("kick", at(0.0), 0.8, dd()); c.drum("snare", at(2.0), 0.7, d(180.0, 0.2));
                for q in 0..4 { c.drum("hat", at(q as f64), 0.3, dd()); }
            }
        }
        "reggae" => {
            let at = |q: f64| t + q * beat; let sw = c.swing;
            if level == "full" || level == "light" {
                let full = level == "full";
                c.drum("kick", at(2.0), if full { 0.9 } else { 0.7 }, dd());
                c.drum("rim", at(2.0), if full { 0.8 } else { 0.6 }, dd());
                for e in 0..8 { c.drum("hat", at(e as f64 / 2.0) + if e % 2 == 1 { sw } else { 0.0 }, if e % 2 == 1 { 0.22 } else { 0.32 }, dd()); }
                if full && c.bar % 4 == 3 { c.drum("snare", at(3.5), 0.5, d(210.0, 0.1)); }
            } else if level == "half" {
                c.drum("rim", at(2.0), 0.5, dd());
                for q in 0..4 { c.drum("hat", at(q as f64 + 0.5) + sw, 0.2, dd()); }
            }
        }
        "edm" => {
            let at = |q: f64| t + q * beat;
            if level == "full" {
                for q in 0..4 { c.drum("kick", at(q as f64), 1.0, dd()); c.drum("hat", at(q as f64 + 0.5), 0.45, Do { open: Some(true), ..Default::default() }); }
                for q in [1.0, 3.0] { c.drum("clap", at(q), 0.8, dd()); }
                for s in 0..16 { c.drum("shaker", at(s as f64 / 4.0), if s % 2 == 1 { 0.5 } else { 0.3 }, dd()); }
            } else if level == "light" {
                for q in 0..4 { c.drum("kick", at(q as f64), 0.85, dd()); }
                for q in 0..4 { c.drum("hat", at(q as f64 + 0.5), 0.3, dd()); }
            } else if level == "half" { c.drum("kick", at(0.0), 0.8, dd()); c.drum("clap", at(2.0), 0.6, dd()); }
        }
        "country" => {
            let at = |q: f64| t + q * beat;
            if level == "full" || level == "light" {
                let full = level == "full";
                c.drum("kick", at(0.0), if full { 0.85 } else { 0.65 }, dd()); c.drum("kick", at(2.0), if full { 0.8 } else { 0.6 }, dd());
                for q in [1.0, 3.0] { c.drum("snare", at(q), if full { 0.6 } else { 0.4 }, d(200.0, 0.1)); }
                for e in 0..8 { c.drum("brush", at(e as f64 / 2.0), if e % 2 == 1 { 0.35 } else { 0.5 }, dd()); }
            } else if level == "half" {
                c.drum("kick", at(0.0), 0.6, dd());
                for q in 0..4 { c.drum("brush", at(q as f64), 0.4, dd()); }
            }
        }
        _ => { // funk
            let at = |q: f64| t + q * beat;
            if level == "full" {
                for q in [0.0, 0.75, 2.5, 3.25] { c.drum("kick", at(q), if q == 0.0 { 1.0 } else { 0.8 }, dd()); }
                for q in [1.0, 3.0] { c.drum("snare", at(q), 0.9, d(220.0, 0.1)); }
                for q in [0.5, 1.75, 2.25, 3.75] { c.drum("snare", at(q), 0.18, d(220.0, 0.1)); }
                for s in 0..16 { if s != 14 { c.drum("hat", at(s as f64 / 4.0), if s % 2 == 1 { 0.2 } else { 0.38 }, dd()); } }
                c.drum("hat", at(3.5), 0.4, Do { open: Some(true), ..Default::default() });
            } else if level == "light" {
                c.drum("kick", at(0.0), 0.8, dd()); c.drum("kick", at(2.5), 0.6, dd());
                for q in [1.0, 3.0] { c.drum("snare", at(q), 0.6, d(220.0, 0.1)); }
                for e in 0..8 { c.drum("hat", at(e as f64 / 2.0), 0.3, dd()); }
            } else if level == "half" {
                c.drum("kick", at(0.0), 0.7, dd()); c.drum("snare", at(2.0), 0.6, d(220.0, 0.1));
                for e in 0..8 { c.drum("hat", at(e as f64 / 2.0), 0.25, dd()); }
            }
        }
    }
}

/// The signature ending chord of each style.
pub fn hit_voice(c: &mut Ctx, ch: &[f64], t: f64, dur: f64) {
    match c.style_id() {
        "synthwave" => c.play("pad", "pad", ch, t, scale(i::pad(ch, dur, 2400.0), 1.5), 0.5, 0.0, "main"),
        "pop" => for (k, m) in ch.iter().enumerate() { c.play("pad", "supersaw", &[*m], t, scale(i::supersaw(*m, dur, 2600.0, 5), 0.6), 0.5, (k as f64 - 1.0) * 0.4, "main"); },
        "chip" => for m in ch { c.play("lead", "sqlead", &[*m + 12.0], t, mul(i::sqlead(*m + 12.0, dur, 0.5), &expdec(samples(dur), 0.6)), 0.5, 0.0, "main"); },
        "lofi" => for (k, m) in ch.iter().enumerate() { c.play("pad", "epiano", &[*m], t, scale(i::epiano(*m, dur), 1.4), 0.5, (k as f64 - 1.0) * 0.4, "main"); },
        "marimba" => for (k, m) in ch.iter().enumerate() { c.play("lead", "marimba", &[*m], t, scale(i::marimba(*m, dur), 1.2), 0.5, (k as f64 - 1.0) * 0.4, "main"); },
        "jazz" => {
            let mut v = ch.to_vec(); v.push(ch[0] + 11.0);
            for (k, m) in jazz_voicing(&v).iter().enumerate() { c.play("pad", "piano", &[*m], t + k as f64 * 0.03, i::piano(*m, dur), 0.4, (k as f64 - 1.5) * 0.25, "main"); }
            c.play("lead", "vibes", &[ch[0] + 12.0], t + 0.1, i::vibes(ch[0] + 12.0, dur), 0.5, 0.0, "main");
        }
        "orchestral" => {
            let mut n = vec![ch[0] - 12.0]; n.extend_from_slice(ch); n.push(ch[0] + 12.0);
            c.play("pad", "strings", &n, t, i::strings(&n, dur, 3000.0), 0.75, 0.0, "pads");
            c.play("lead", "horn", &[ch[0]], t, i::horn(ch[0], dur), 0.55, 0.0, "main");
            let mut r = c.rng("hit");
            c.play("timpani", "timpani", &[low(ch[0])], t, i::timpani(&mut r, low(ch[0]), 1.0), 0.8, 0.0, "main");
        }
        "hiphop" => {
            for (k, m) in ch.iter().enumerate() { c.play("pad", "epiano", &[*m], t + k as f64 * 0.02, scale(i::epiano(*m, dur), 1.3), 0.45, (k as f64 - 1.5) * 0.3, "main"); }
            let m = fold(ch[0], 28.0, 39.0);
            c.play("bass", "eight08", &[m], t, i::eight08(m, dur), 0.8, 0.0, "main");
        }
        "rock" => {
            let pc = power(ch);
            c.play("pad", "guitar", &pc, t, i::guitar(&pc, dur, false), 0.55, -0.3, "main");
            c.play("pad", "guitar", &pc, t + 0.01, i::guitar(&pc, dur, false), 0.55, 0.3, "main");
            let m = fold(ch[0], 28.0, 40.0);
            c.play("bass", "sawbass", &[m], t, i::sawbass(m, dur, 1200.0), 0.7, 0.0, "main");
        }
        "reggae" => {
            let v = sorted(ch.iter().map(|m| fold(*m, 60.0, 76.0)).collect());
            c.play("pad", "organ", &v, t, i::organ(&v, dur), 0.5, 0.0, "main");
            let m = fold(ch[0], 36.0, 47.0);
            c.play("bass", "dubBass", &[m], t, i::dub_bass(m, dur), 0.8, 0.0, "main");
        }
        "edm" => {
            let mut v = vec![ch[0] - 12.0]; v.extend_from_slice(ch); v.push(ch[0] + 12.0);
            for (k, m) in v.iter().enumerate() { c.play("pad", "supersaw", &[*m], t, i::supersaw(*m, dur, 4000.0, 5), 0.28, (k as f64 - 2.0) * 0.3, "pads"); }
            let m = fold(ch[0], 33.0, 44.0);
            c.play("bass", "sawbass", &[m], t, i::sawbass(m, dur, 900.0), 0.8, 0.0, "main");
        }
        "country" => {
            let v = open(ch);
            let mut r = c.rng("hit");
            c.play("pad", "strum", &v, t, i::strum(&mut r, &v, dur, false, 0.012), 0.8, 0.0, "main");
            c.play("lead", "steel", &[ch[0] + 12.0], t + 0.05, i::steel(ch[0] + 12.0, dur), 0.5, 0.0, "main");
            let m = fold(ch[0], 36.0, 47.0);
            c.play("bass", "sawbass", &[m], t, i::sawbass(m, dur, 900.0), 0.7, 0.0, "main");
        }
        _ => {
            for (k, m) in funk_voicing(ch).iter().enumerate() { c.play("pad", "brass", &[*m], t, i::brass(*m, dur), 0.35, (k as f64 - 1.5) * 0.3, "main"); }
            let m = fold(ch[0], 28.0, 39.0);
            c.play("bass", "slapBass", &[m], t, i::slap_bass(m, dur, false), 0.8, 0.0, "main");
        }
    }
}
