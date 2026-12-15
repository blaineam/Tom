//! lib/theory.mjs: scales, chords, progressions and the melody generator.
use crate::jsmath::{round, sign, sin};
use crate::rng::Rng;
use std::f64::consts::PI;

pub const SCALE_NAMES: [&str; 6] = ["major", "minor", "dorian", "mixolydian", "pentatonic", "minor-pentatonic"];
pub fn scale(name: &str) -> Option<&'static [i64]> {
    Some(match name {
        "major" => &[0, 2, 4, 5, 7, 9, 11],
        "minor" => &[0, 2, 3, 5, 7, 8, 10],
        "dorian" => &[0, 2, 3, 5, 7, 9, 10],
        "mixolydian" => &[0, 2, 4, 5, 7, 9, 10],
        "pentatonic" => &[0, 2, 4, 7, 9],
        "minor-pentatonic" => &[0, 3, 5, 7, 10],
        _ => return None,
    })
}

fn note_pc(n: &str) -> Option<i64> {
    Some(match n { "c" => 0, "c#" | "db" => 1, "d" => 2, "d#" | "eb" => 3, "e" => 4, "f" => 5, "f#" | "gb" => 6, "g" => 7, "g#" | "ab" => 8, "a" => 9, "a#" | "bb" => 10, "b" => 11, _ => return None })
}

/// "A" -> 57, "C4" -> 60, "62" -> 62.
pub fn parse_key(k: &str) -> Result<i64, String> {
    let t = k.trim();
    if !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()) { return Ok(t.parse().map_err(|_| format!("Bad key \"{k}\""))?); }
    let err = || format!("Bad key \"{k}\" — use a note name like A, F#, Eb or C4");
    let lower = t.to_ascii_lowercase();
    let b = lower.as_bytes();
    if b.is_empty() || !(b'a'..=b'g').contains(&b[0]) { return Err(err()); }
    let mut i = 1;
    if i < b.len() && (b[i] == b'#' || b[i] == b'b') { i += 1; }
    let pc = note_pc(&lower[..i]).ok_or_else(err)?;
    let rest = &lower[i..];
    let oct = if rest.is_empty() { if pc >= 5 { 3 } else { 4 } } else {
        let digits = rest.strip_prefix('-').unwrap_or(rest);
        if digits.len() != 1 || !digits.bytes().all(|c| c.is_ascii_digit()) { return Err(err()); }
        rest.parse::<i64>().map_err(|_| err())?
    };
    Ok(12 * (oct + 1) + pc)
}

fn pc_of(m: i64) -> i64 { m.rem_euclid(12) }

/// MIDI note for a (0-based, possibly negative or beyond 7) scale-degree index.
pub fn degree_note(root: i64, scale: &[i64], idx: i64) -> i64 {
    let l = scale.len() as i64;
    root + scale[idx.rem_euclid(l) as usize] + 12 * idx.div_euclid(l)
}

pub fn chord(root: i64, scale: &[i64], degree: i64, sevenths: bool) -> Vec<i64> {
    let i = degree - 1;
    let mut idx = vec![i, i + 2, i + 4];
    if sevenths { idx.push(i + 6); }
    idx.into_iter().map(|k| degree_note(root, scale, k)).collect()
}

pub const QUALITIES: [&str; 11] = ["maj7", "m7", "add9", "sus2", "sus4", "dim", "7", "9", "6", "m", "M"];

/// One chord token: bare degree, or degree with colour, borrowed root or secondary target.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ChordSpec { pub degree: i64, pub flat: bool, pub sharp: bool, pub quality: Option<&'static str>, pub of: Option<i64> }

#[derive(Clone, Debug, PartialEq)]
pub struct ProgChord { pub spec: ChordSpec, pub beats: f64 }

fn degree_of(d: &str) -> Option<i64> {
    if d.len() == 1 && d.as_bytes()[0].is_ascii_digit() { return Some((d.as_bytes()[0] - b'0') as i64); }
    Some(match d.to_ascii_lowercase().as_str() { "i" => 1, "ii" => 2, "iii" => 3, "iv" => 4, "v" => 5, "vi" => 6, "vii" => 7, _ => return None })
}
fn is_roman(s: &str) -> bool { !s.is_empty() && s.bytes().all(|b| matches!(b.to_ascii_lowercase(), b'i' | b'v')) }

/// The `TOKEN` regex: ^(b|#)?(\d|[iv]+)(quality)?(?:/(\d|[iv]+))?$ with the i flag, including its backtracking.
fn parse_token(d: &str) -> Option<(ChordSpec, bool)> {
    let (flat, sharp, rest) = if let Some(r) = d.strip_prefix(|c| c == 'b' || c == 'B') { (true, false, r) } else if let Some(r) = d.strip_prefix('#') { (false, true, r) } else { (false, false, d) };
    // the optional (b|#) is greedy; if matching fails with it, JS retries without it
    let attempt = |flat: bool, sharp: bool, rest: &str| -> Option<(ChordSpec, bool)> {
        let b = rest.as_bytes();
        let mut cands: Vec<usize> = vec![];
        if !b.is_empty() && b[0].is_ascii_digit() { cands.push(1); }
        let mut n = 0;
        while n < b.len() && matches!(b[n].to_ascii_lowercase(), b'i' | b'v') { n += 1; }
        for l in (1..=n).rev() { cands.push(l); }
        // \d comes first in the alternation, [iv]+ then tries longest to shortest
        for l in cands {
            let (deg, tail) = (&rest[..l], &rest[l..]);
            let mut options: Vec<(Option<&'static str>, &str)> = vec![];
            for q in QUALITIES { if tail.len() >= q.len() && tail.is_char_boundary(q.len()) && tail[..q.len()].eq_ignore_ascii_case(q) { options.push((Some(q), &tail[q.len()..])); } }
            options.push((None, tail));
            for (q, after) in options {
                let of = if after.is_empty() { None } else if let Some(o) = after.strip_prefix('/') {
                    if o.len() == 1 && o.as_bytes()[0].is_ascii_digit() || is_roman(o) { Some(o) } else { continue }
                } else { continue };
                let degree = degree_of(deg)?;
                let of_val = of.and_then(degree_of);
                let quality = q.and_then(|q| { let tok = &tail[..q.len()]; QUALITIES.iter().copied().find(|x| *x == tok).or_else(|| QUALITIES.iter().copied().find(|x| x.eq_ignore_ascii_case(tok))) });
                if degree < 1 || degree > 7 { return None; }
                if of.is_some() && !matches!(of_val, Some(1..=7)) { return None; }
                return Some((ChordSpec { degree, flat, sharp, quality, of: of_val }, of.is_some()));
            }
        }
        None
    };
    if flat || sharp { if let Some(r) = attempt(flat, sharp, rest) { return Some(r); } }
    if flat { return attempt(false, false, d); }
    attempt(false, false, d)
}

/// "1-5-6-4", "vi-IV-I-V", "6:4,7:4,1:8": see lib/theory.mjs for the grammar.
pub fn parse_progression(spec: &str) -> Result<Vec<ProgChord>, String> {
    let mut out = vec![];
    for tok in spec.split(|c: char| c.is_whitespace() || c == ',' || c == '-').filter(|t| !t.is_empty()) {
        let mut it = tok.split(':');
        let d = it.next().unwrap_or("");
        let beats = match it.next() { Some(b) if !b.is_empty() => b.parse::<f64>().map_err(|_| format!("Bad chord \"{tok}\" in progression \"{spec}\""))?, _ => 4.0 };
        let bad = || format!("Bad chord \"{tok}\" in progression \"{spec}\"");
        if (d.len() == 1 && d.as_bytes()[0].is_ascii_digit()) || is_roman(d) {
            let degree = degree_of(d).filter(|x| *x != 0).ok_or_else(bad)?;
            out.push(ProgChord { spec: ChordSpec { degree, ..Default::default() }, beats });
            continue;
        }
        let (cs, _) = parse_token(d).ok_or_else(bad)?;
        out.push(ProgChord { spec: cs, beats });
    }
    Ok(out)
}

const MAJOR: [i64; 7] = [0, 2, 4, 5, 7, 9, 11];

struct Ext { seventh: i64, ninth: i64, sixth: i64, second: i64, fourth: i64, sevenths: bool, dominant: bool }

fn colour(r: i64, tones: Vec<i64>, q: Option<&str>, e: Ext) -> Vec<i64> {
    let mut t = tones;
    match q {
        Some("m") => t = vec![0, 3, 7],
        Some("M") => t = vec![0, 4, 7],
        Some("dim") => t = vec![0, 3, 6],
        Some("sus2") => t = vec![0, e.second, 7],
        Some("sus4") => t = vec![0, e.fourth, 7],
        Some("maj7") => t = vec![0, 4, 7, 11],
        Some("m7") => t = vec![0, 3, 7, 10],
        Some("7") => { if e.dominant { t = vec![0, 4, 7, 10]; } else { t.push(e.seventh); } }
        Some("9") => { if e.dominant { t = vec![0, 4, 7, 10]; } else { t.push(e.seventh); } t.push(e.ninth); }
        Some("add9") => t.push(e.ninth),
        Some("6") => t.push(e.sixth),
        _ => {}
    }
    if e.sevenths && t.len() == 3 {
        let add = if t[1] == 3 && t[2] == 6 { 9 } else if t[1] == 4 && !e.dominant { if e.seventh == 11 { 11 } else { 10 } } else { 10 };
        t.push(add);
    }
    t.into_iter().map(|x| r + x).collect()
}

/// The notes of one chord in the key. A bare degree is exactly `chord(...)`.
pub fn chord_of(root: i64, scale: &[i64], spec: &ChordSpec, sevenths: bool) -> Vec<i64> {
    let ChordSpec { degree, flat, sharp, quality, of } = spec;
    if !flat && !sharp && quality.is_none() && of.is_none() { return chord(root, scale, *degree, sevenths); }
    let i = degree - 1;
    if *flat || *sharp || of.is_some() {
        let mut r = match of { Some(o) => degree_note(root, scale, o - 1) + MAJOR[i as usize], None => root + MAJOR[i as usize] + if *flat { -1 } else { 1 } };
        if of.is_some() && r >= root + 12 { r -= 12; }
        let mut tones: Vec<i64> = if *flat || [0, 3, 4].contains(&i) { vec![0, 4, 7] } else if i == 6 { vec![0, 3, 6] } else { vec![0, 3, 7] };
        if of.is_some() && i == 4 { tones = vec![0, 4, 7]; }
        let sev = if tones[1] == 4 && i != 0 && i != 3 { 10 } else if tones[1] == 4 { 11 } else { 10 };
        return colour(r, tones, *quality, Ext { seventh: sev, ninth: 14, sixth: 9, second: 2, fourth: 5, sevenths, dominant: of.is_some() && i == 4 });
    }
    let d = |k: i64| degree_note(root, scale, i + k);
    let r = d(0);
    colour(r, vec![0, d(2) - r, d(4) - r], *quality, Ext { seventh: d(6) - r, ninth: d(8) - r, sixth: d(5) - r, second: d(1) - r, fourth: d(3) - r, sevenths, dominant: *degree == 5 })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Span { pub spec: ChordSpec, pub start: f64, pub beats: f64 }

/// Expand a progression to cover `bars` bars of 4/4, cycling as needed.
pub fn layout_chords(prog: &[ProgChord], bars: i64) -> Vec<Span> {
    let mut spans = vec![];
    let (mut beat, mut k) = (0.0, 0usize);
    let total = (bars * 4) as f64;
    while beat < total {
        let c = &prog[k % prog.len()];
        let len = c.beats.min(total - beat);
        spans.push(Span { spec: c.spec.clone(), start: beat, beats: len });
        beat += len; k += 1;
    }
    spans
}
pub fn chord_at(spans: &[Span], beat: f64) -> &Span {
    spans.iter().find(|s| beat >= s.start && beat < s.start + s.beats).unwrap_or(&spans[spans.len() - 1])
}

// ── melody ───────────────────────────────────────────────────────────────────────────────────────────────

pub const CONTOUR_NAMES: [&str; 5] = ["arch", "rise", "fall", "wave", "flat"];
fn shape(name: &str, x: f64) -> f64 {
    match name {
        "rise" => x,
        "fall" => 1.0 - x,
        "wave" => 0.5 + 0.5 * sin(2.0 * PI * x),
        "flat" => 0.5,
        _ => sin(PI * x), // arch, and the default for unknown names
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MelodyNote { pub beat: f64, pub beats: f64, pub midi: i64 }

struct Beat { dur: i64, rest: bool }
fn rhythm_motif(r: &mut Rng, density: f64, syncopation: f64) -> Vec<Beat> {
    let w = [(1i64, 0.3 + 1.6 * density), (2, 1.2), (3, 0.4 + 0.8 * syncopation), (4, 1.2 - density)];
    let mut out: Vec<Beat> = vec![];
    let mut left = 8i64;
    if r.chance(syncopation * 0.35) { out.push(Beat { dur: 1, rest: true }); left -= 1; }
    while left > 0 {
        let pool: Vec<(i64, f64)> = w.iter().copied().filter(|(v, _)| *v <= left).collect();
        let d = left.min(r.weighted(&pool));
        let rest = !out.is_empty() && r.chance(0.08);
        out.push(Beat { dur: d, rest });
        left -= d;
    }
    out
}

pub struct MelodyOpts<'a> {
    pub root: i64, pub scale: &'a [i64], pub spans: &'a [Span], pub bars: i64,
    pub register: Option<(i64, i64)>, pub density: f64, pub syncopation: f64,
    pub form: &'a str, pub contour: &'a str, pub phrase_bars: usize,
}

fn step_scale(m: i64, dir: f64, s: &[i64], root: i64) -> i64 {
    if dir == 0.0 { return m; }
    let d = dir as i64;
    let mut c = m + d;
    while !s.contains(&(c - root).rem_euclid(12)) { c += d; }
    c
}
fn nearest_to(m: i64, root: i64) -> i64 {
    let pc = root.rem_euclid(12);
    for d in 0..12 {
        if (m - d).rem_euclid(12) == pc { return m - d; }
        if (m + d).rem_euclid(12) == pc { return m + d; }
    }
    m
}

/// Generate a melody over chord spans.
pub fn generate_melody(r: &mut Rng, o: &MelodyOpts) -> Vec<MelodyNote> {
    let (root, s, spans, bars) = (o.root, o.scale, o.spans, o.bars);
    let (lo, hi) = o.register.unwrap_or((root + 12, root + 24));
    let form: Vec<char> = o.form.chars().collect();
    let mut motifs: Vec<(char, Vec<Beat>, Vec<i64>)> = vec![];
    let mut notes: Vec<MelodyNote> = vec![];
    let mut prev = round(((lo + hi) as f64) / 2.0) as i64;

    let nearest_scale = |m: i64| -> i64 {
        for d in 0..12 { for c in [m - d, m + d] { if s.contains(&(c - root).rem_euclid(12)) { return c; } } }
        m
    };
    let nearest_chord_tone = |m: i64, beat: f64| -> i64 {
        let pcs: Vec<i64> = chord_of(root, s, &chord_at(spans, beat).spec, false).into_iter().take(3).map(pc_of).collect();
        for d in 0..12 { for c in [m - d, m + d] { if pcs.contains(&c.rem_euclid(12)) { return c; } } }
        m
    };
    let fold = |mut m: i64| -> i64 { while m < lo { m += 12; } while m > hi { m -= 12; } m };

    for bar in 0..bars {
        let phrase = o.phrase_bars.min(form.len()).max(1);
        let letter = form.get(bar as usize % phrase).copied().unwrap_or('A');
        let x = if bars <= 1 { 0.5 } else { bar as f64 / (bars - 1) as f64 };
        let target = lo as f64 + ((hi - lo) as f64) * (0.25 + 0.6 * shape(o.contour, x));
        let idx = match motifs.iter().position(|(l, _, _)| *l == letter) {
            Some(i) => i,
            None => {
                let rhythm = rhythm_motif(r, o.density, o.syncopation);
                let mut steps: Vec<i64> = vec![];
                for k in 0..rhythm.len() {
                    let prev_step = if k > 0 { steps[k - 1] } else { 0 };
                    let st = if prev_step.abs() >= 3 { -prev_step.signum() } else {
                        r.weighted(&[(0i64, 0.8), (1, 3.0), (-1, 3.0), (2, 1.4), (-2, 1.4), (3, 0.45), (-3, 0.45), (4, 0.15), (-4, 0.1)])
                    };
                    steps.push(st);
                }
                motifs.push((letter, rhythm, steps));
                motifs.len() - 1
            }
        };
        let (_, rhythm, steps) = &motifs[idx];
        let mut eighth = 0i64;
        let mut m = nearest_chord_tone(fold(round(prev as f64 * 0.6 + target * 0.4) as i64), (bar * 4) as f64);
        for (k, ev) in rhythm.iter().enumerate() {
            let beat = (bar * 4) as f64 + eighth as f64 / 2.0;
            if k > 0 {
                let dir = steps[k].signum() as f64;
                let size = steps[k].abs();
                let walk = |d: f64| { let mut c = nearest_scale(m); for _ in 0..size { c = step_scale(c, d, s, root); } c };
                let mut cand = walk(dir);
                if cand > hi || cand < lo { cand = walk(-dir); }
                if ((cand as f64) - target).abs() > 7.0 { cand = step_scale(cand, sign(target - cand as f64), s, root); }
                if (cand - m).abs() == 6 { cand = step_scale(cand, (cand - m).signum() as f64, s, root); }
                m = cand.max(lo).min(hi);
            }
            if eighth % 4 == 0 { let c = nearest_chord_tone(m, beat); m = if c > hi || c < lo { fold(c) } else { c }; }
            if !ev.rest { notes.push(MelodyNote { beat, beats: ev.dur as f64 / 2.0 * 0.95, midi: m }); }
            eighth += ev.dur;
        }
        prev = m;
    }
    if let Some(last) = notes.last_mut() {
        let tonic = fold(nearest_to(last.midi, root));
        let end_beat = (bars * 4) as f64;
        last.midi = tonic;
        last.beats = last.beats.max(end_beat - last.beat - 0.05);
    }
    for i in 1..notes.len() {
        let is_last = i == notes.len() - 1;
        let (a_midi, b_midi) = (notes[i - 1].midi, notes[i].midi);
        let mut d = b_midi - a_midi;
        if d.abs() > 12 {
            if is_last { notes[i - 1].midi += 12 * d.signum(); } else { notes[i].midi -= 12 * d.signum(); }
            d = notes[i].midi - notes[i - 1].midi;
        }
        if d.abs() == 6 {
            if is_last { notes[i - 1].midi = step_scale(notes[i - 1].midi, d.signum() as f64, s, root); }
            else { notes[i].midi = step_scale(notes[i].midi, -d.signum() as f64, s, root); }
        }
    }
    notes
}
