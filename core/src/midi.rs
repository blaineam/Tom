//! lib/midi.mjs: a type 1 Standard MIDI File, one track per layer, General MIDI programs, drums on channel 10.
use crate::arrange::Event;
use crate::jsmath::round;
use crate::sounds::program;

const PPQ: i64 = 480;
struct T { name: &'static str, track: &'static str, program: u8, ch: u8 }
const TRACKS: [T; 8] = [
    T { name: "Lead", track: "lead", program: 81, ch: 0 }, T { name: "Counter", track: "counter", program: 80, ch: 1 },
    T { name: "Bells", track: "bells", program: 14, ch: 2 }, T { name: "Arp", track: "arp", program: 25, ch: 3 },
    T { name: "Chords", track: "pad", program: 89, ch: 4 }, T { name: "Bass", track: "bass", program: 38, ch: 5 },
    T { name: "Timpani", track: "timpani", program: 47, ch: 6 }, T { name: "Drums", track: "drums", program: 0, ch: 9 },
];
fn gm_drum(name: &str) -> u8 {
    match name { "kick" => 36, "snare" => 38, "clap" => 39, "hat" => 42, "openhat" => 46, "shaker" => 70, "crash" => 49, "ride" => 51, "brush" => 40, "bassdrum" => 35, "tom" => 47, "rim" => 37, _ => 38 }
}
fn vlq(mut n: u32) -> Vec<u8> {
    let mut out = vec![(n & 0x7f) as u8];
    loop { n >>= 7; if n == 0 { break; } out.insert(0, ((n & 0x7f) | 0x80) as u8); }
    out
}
fn chunk(kind: &str, data: &[u8]) -> Vec<u8> { let mut o = kind.as_bytes().to_vec(); o.extend_from_slice(&(data.len() as u32).to_be_bytes()); o.extend_from_slice(data); o }

struct N { t: f64, dur: f64, vel: f64, midi: u8 }

fn track_chunk(name: &str, program: u8, ch: u8, notes: &[N], sec_to_tick: &dyn Fn(f64) -> i64) -> Vec<u8> {
    let mut ev: Vec<(i64, u8, [u8; 3])> = vec![];
    for n in notes {
        let on = sec_to_tick(n.t);
        let off = (on + 1).max(sec_to_tick(n.t + n.dur));
        let vel = round(40.0 + 87.0 * n.vel).clamp(1.0, 127.0) as u8;
        ev.push((on, 1, [0x90 | ch, n.midi, vel]));
        ev.push((off, 0, [0x80 | ch, n.midi, 0]));
    }
    ev.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1))); // note-offs before note-ons at the same tick
    let mut data = vec![0, 0xff, 0x03];
    data.extend(vlq(name.len() as u32)); data.extend_from_slice(name.as_bytes());
    if ch != 9 { data.extend_from_slice(&[0, 0xc0 | ch, program]); }
    let mut last = 0;
    for (tick, _, bytes) in ev { data.extend(vlq((tick - last) as u32)); data.extend_from_slice(&bytes); last = tick; }
    data.extend_from_slice(&[0, 0xff, 0x2f, 0]);
    chunk("MTrk", &data)
}

/// Events from `arrange::render`.
pub fn to_midi(events: &[Event], bpm: f64, title: &str) -> Vec<u8> {
    let sec_to_tick = move |s: f64| round(s * bpm / 60.0 * PPQ as f64) as i64;
    let us = round(60e6 / bpm) as u32;
    let mut tempo = vec![0, 0xff, 0x03];
    tempo.extend(vlq(title.len() as u32)); tempo.extend_from_slice(title.as_bytes());
    tempo.extend_from_slice(&[0, 0xff, 0x51, 0x03, (us >> 16) as u8, (us >> 8) as u8, us as u8, 0, 0xff, 0x58, 0x04, 4, 2, 24, 8, 0, 0xff, 0x2f, 0]);
    let tempo = chunk("MTrk", &tempo);
    let mut tracks: Vec<Vec<u8>> = vec![];
    for t in &TRACKS {
        let notes: Vec<N> = events.iter().filter(|e| e.track == t.track).map(|e| {
            if t.track == "drums" { N { t: e.t, dur: 0.1, vel: e.vel, midi: gm_drum(if e.open { "openhat" } else { e.drum.as_deref().unwrap_or("") }) } }
            else { N { t: e.t, dur: e.dur, vel: e.vel, midi: e.midi.unwrap_or(0.0) as u8 } }
        }).collect();
        if notes.is_empty() { continue; }
        let first_voice = events.iter().find(|e| e.track == t.track).map(|e| e.voice.as_str());
        let prog = first_voice.and_then(program).unwrap_or(t.program);
        tracks.push(track_chunk(t.name, prog, t.ch, &notes, &sec_to_tick));
    }
    let mut out = chunk("MThd", &[0, 1, 0, (tracks.len() + 1) as u8, (PPQ >> 8) as u8, PPQ as u8]);
    out.extend(tempo);
    for t in tracks { out.extend(t); }
    out
}
