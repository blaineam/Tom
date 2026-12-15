//! Export renders for the optional paid features: a song fitted to an exact length, a seamless loop, and 24-bit WAV.
use crate::arrange::{render, Event, Rendered};
use crate::blueprint::{style_data, timeline, validate, Song, DEFAULT_TAIL};
use crate::dsp::SR;
use crate::jsmath::round;

fn resolved_bpm(song: &Song) -> f64 { if song.bpm != 0.0 { song.bpm } else { style_data(&song.style).map(|s| s.bpm).unwrap_or(100.0) } }

/// The song's tail (the ending's ring-out) and the musical part before it.
fn split(song: &Song) -> (f64, f64) {
    let total = timeline(song).1;
    let tail = song.blocks.iter().rev().find(|b| b.kind == "hit").map(|b| b.tail.or(song.tail).unwrap_or(DEFAULT_TAIL)).unwrap_or(0.0);
    (total - tail, tail)
}

/// Render the song fitted to exactly `seconds`: the tempo is solved so the music plus its ending ring-out lands on the
/// mark, then the audio is trimmed or padded to the exact sample. Fails if that would need a silly tempo.
pub fn render_exact(song: &Song, seconds: f64) -> Result<Rendered, String> {
    validate(song)?;
    if !(5.0..=1800.0).contains(&seconds) { return Err("Pick a length between 5 seconds and 30 minutes.".into()); }
    let (music, tail) = split(song);
    let want_music = seconds - tail;
    if want_music < 2.0 { return Err("That is too short for this song's ending.".into()); }
    let bpm = resolved_bpm(song) * music / want_music;
    if !(40.0..=220.0).contains(&bpm) { return Err(format!("This song would need {} bpm to fit that length. Try a nearer length, or add or remove a section.", round(bpm))); }
    let mut s = song.clone();
    s.bpm = bpm;
    let mut r = render(&s)?;
    let n = round(seconds * SR) as usize;
    r.l.resize(n, 0.0); r.r.resize(n, 0.0);
    r.duration = seconds;
    r.events.retain(|e| e.t < seconds);
    Ok(r)
}

/// Render one pass of the song that loops without a seam: the reverb and echo tails of the last bar run into the
/// first, and the ending hit is left out.
pub fn render_loop(song: &Song) -> Result<Rendered, String> {
    validate(song)?;
    let body: Vec<_> = song.blocks.iter().filter(|b| b.kind != "hit").cloned().collect();
    if body.is_empty() { return Err("A loop needs at least one section.".into()); }
    let mut s = song.clone();
    s.blocks = body.clone();
    let one = timeline(&s).1;
    // Three passes: the middle one has the tail of the one before it at its start and is clear of the final fade-out.
    let mut triple = body.clone();
    for _ in 0..2 { triple.extend(body.iter().cloned()); }
    s.blocks = triple;
    let r = render(&s)?;
    let (a, b) = (round(one * SR) as usize, round(2.0 * one * SR) as usize);
    let (b, a) = (b.min(r.l.len()), a.min(r.l.len()));
    let events: Vec<Event> = r.events.iter().filter(|e| e.t >= one - 1e-9 && e.t < 2.0 * one - 1e-9).map(|e| Event { t: e.t - one, ..e.clone() }).collect();
    Ok(Rendered { l: r.l[a..b].to_vec(), r: r.r[a..b].to_vec(), duration: one, bpm: r.bpm, events })
}

/// 24-bit stereo PCM WAV with triangular dither before rounding.
pub fn encode_wav24(l: &[f32], r: &[f32], sample_rate: u32) -> Vec<u8> {
    let n = l.len();
    let bytes = 44 + n * 6;
    let mut o = Vec::with_capacity(bytes);
    o.extend_from_slice(b"RIFF"); o.extend_from_slice(&((bytes - 8) as u32).to_le_bytes()); o.extend_from_slice(b"WAVE");
    o.extend_from_slice(b"fmt "); o.extend_from_slice(&16u32.to_le_bytes()); o.extend_from_slice(&1u16.to_le_bytes()); o.extend_from_slice(&2u16.to_le_bytes());
    o.extend_from_slice(&sample_rate.to_le_bytes()); o.extend_from_slice(&(sample_rate * 6).to_le_bytes()); o.extend_from_slice(&6u16.to_le_bytes()); o.extend_from_slice(&24u16.to_le_bytes());
    o.extend_from_slice(b"data"); o.extend_from_slice(&((n * 6) as u32).to_le_bytes());
    let mut seed: u32 = 0x9e3779b9;
    let mut rnd = || { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; (seed as f64 / u32::MAX as f64) - 0.5 };
    let mut put = |x: f32| {
        let v = ((x as f64).clamp(-1.0, 1.0) * 8388607.0 + rnd() + rnd()).round().clamp(-8388608.0, 8388607.0) as i32;
        o.extend_from_slice(&v.to_le_bytes()[..3]);
    };
    for i in 0..n { put(l[i]); put(r[i]); }
    o
}
