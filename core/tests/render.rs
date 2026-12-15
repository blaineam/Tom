//! The arranger: every note event of a render, and the audio, against the JS engine.
use serde_json::Value;
use tom_core::arrange::{render, Event};
use tom_core::blueprint::Song;
use tom_core::jsmath::round;

fn load(name: &str) -> Value {
    let p = format!("{}/tests/vectors/{}", env!("CARGO_MANIFEST_DIR"), name);
    serde_json::from_str(&std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{p}: {e}"))).unwrap()
}
fn q6(x: f64) -> i64 { round(x * 1e6) as i64 }
fn line(e: &Event) -> String {
    let what = e.midi.map(|m| tom_core::jsmath::num_to_string(m)).or_else(|| e.drum.clone()).unwrap();
    format!("{}|{}|{}|{}|{}|{}|{}", e.track, e.voice, what, q6(e.t), q6(e.dur), q6(e.vel), if e.open { 1 } else { 0 })
}
fn fnv(s: &str) -> u32 { let mut h: u32 = 2166136261; for u in s.encode_utf16() { h ^= u as u32; h = h.wrapping_mul(16777619); } h }

#[test]
fn every_note_event_matches_the_js_render() {
    let mut cases = 0;
    for c in load("renders.json").as_array().unwrap() {
        let label = c["label"].as_str().unwrap();
        let song = Song::from_json(&tom_core::json::parse(&c["song"].to_string()).unwrap()).unwrap();
        let r = render(&song).unwrap();
        let lines: Vec<String> = r.events.iter().map(line).collect();
        if let Some(first) = c.get("events") {
            for (k, w) in first.as_array().unwrap().iter().enumerate() { assert_eq!(lines[k], w.as_str().unwrap(), "{label} event {k}"); }
        }
        assert_eq!(lines.len() as u64, c["count"].as_u64().unwrap(), "{label}: event count");
        assert_eq!(fnv(&lines.join(";")) as u64, c["hash"].as_u64().unwrap(), "{label}: events differ");
        assert_eq!(r.duration, c["duration"].as_f64().unwrap(), "{label}: duration");
        cases += 1;
    }
    assert!(cases >= 35, "{cases}");
}

#[test]
fn the_audio_matches_the_js_render() {
    let mut worst = 0f64;
    for c in load("renders.json").as_array().unwrap() {
        let label = c["label"].as_str().unwrap();
        let song = Song::from_json(&tom_core::json::parse(&c["song"].to_string()).unwrap()).unwrap();
        let r = render(&song).unwrap();
        let p = &c["pcm"];
        assert_eq!(r.l.len() as u64, p["n"].as_u64().unwrap(), "{label}: length");
        let peak = r.l.iter().fold(0f64, |a, x| a.max((*x as f64).abs()));
        let rms = (r.l.iter().map(|x| (*x as f64) * (*x as f64)).sum::<f64>() / r.l.len() as f64).sqrt();
        let (wp, wr) = (p["peak"].as_f64().unwrap(), p["rms"].as_f64().unwrap());
        assert!((peak - wp).abs() < 2e-3, "{label}: peak {peak} vs {wp}");
        assert!((rms - wr).abs() / wr < 5e-3, "{label}: rms {rms} vs {wr}");
        for (k, w) in p["stride"].as_array().unwrap().iter().enumerate() {
            let got = r.l[k * 9973] as f64;
            worst = worst.max((got - w.as_f64().unwrap()).abs());
            assert!((got - w.as_f64().unwrap()).abs() < 3e-3, "{label}: L[{}] {got} vs {w}", k * 9973);
        }
        for (k, w) in p["strideR"].as_array().unwrap().iter().enumerate() {
            let got = r.r[k * 9973] as f64;
            assert!((got - w.as_f64().unwrap()).abs() < 3e-3, "{label}: R[{}] {got} vs {w}", k * 9973);
        }
    }
    eprintln!("largest sampled difference from the JS audio: {worst:e}");
}

#[test]
fn midi_and_wav_files_match_byte_for_byte() {
    let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
    for c in load("files.json").as_array().unwrap() {
        let song = Song::from_json(&tom_core::json::parse(&c["song"].to_string()).unwrap()).unwrap();
        let r = render(&song).unwrap();
        let mid = tom_core::midi::to_midi(&r.events, r.bpm, &song.title);
        assert_eq!(hex(&mid), c["midi"].as_str().unwrap(), "{}", song.title);
        let wav = tom_core::wav::encode_wav(&r.l, &r.r, 44100);
        assert_eq!(wav.len() as u64, c["wavLen"].as_u64().unwrap());
        assert_eq!(hex(&wav[..44]), c["wavHead"].as_str().unwrap());
        assert_eq!(hex(&wav[44 + 4 * 50000..44 + 4 * 50050]), c["wavSampleHex"].as_str().unwrap(), "{}", song.title);
    }
}
