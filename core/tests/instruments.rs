//! Every instrument against the JS engine: identical length, RMS within 1e-4 relative, samples within 2e-4.
use serde_json::Value;
use tom_core::instruments as i;
use tom_core::rng::rng;

fn f(v: &Value) -> f64 { v.as_f64().unwrap() }
fn nums(v: &Value) -> Vec<f64> { v.as_array().unwrap().iter().map(f).collect() }

fn call(name: &str, a: &[Value], r: &mut tom_core::rng::Rng) -> Vec<f32> {
    match name {
        "kick" => i::kick(r, f(&a[0])), "snare" => i::snare(r, f(&a[0]), f(&a[1]), f(&a[2])), "clap" => i::clap(r, f(&a[0])),
        "hat" => i::hat(r, f(&a[0]), a[1].as_bool().unwrap()), "shaker" => i::shaker(r, f(&a[0])), "crash" => i::crash(r, f(&a[0])),
        "riser" => i::riser(r, f(&a[0])), "pluck" => i::pluck(r, f(&a[0]), f(&a[1]), f(&a[2])),
        "supersaw" => i::supersaw(f(&a[0]), f(&a[1]), f(&a[2]), a[3].as_i64().unwrap()),
        "epiano" => i::epiano(f(&a[0]), f(&a[1])), "marimba" => i::marimba(f(&a[0]), f(&a[1])), "bell" => i::bell(f(&a[0]), f(&a[1])),
        "glass" => i::glass(f(&a[0]), f(&a[1])), "chip_bell" => i::chip_bell(f(&a[0]), f(&a[1])),
        "sqlead" => i::sqlead(f(&a[0]), f(&a[1]), f(&a[2])), "tribass" => i::tribass(f(&a[0]), f(&a[1])),
        "sawbass" => i::sawbass(f(&a[0]), f(&a[1]), f(&a[2])), "subbass" => i::subbass(f(&a[0]), f(&a[1])),
        "pad" => i::pad(&nums(&a[0]), f(&a[1]), f(&a[2])), "lead" => i::lead(f(&a[0]), f(&a[1])), "upright" => i::upright(f(&a[0]), f(&a[1])),
        "ride" => i::ride(r, f(&a[0])), "brush" => i::brush(r, f(&a[0])), "vibes" => i::vibes(f(&a[0]), f(&a[1])), "piano" => i::piano(f(&a[0]), f(&a[1])),
        "strings" => i::strings(&nums(&a[0]), f(&a[1]), f(&a[2])), "pizz" => i::pizz(f(&a[0]), f(&a[1])), "horn" => i::horn(f(&a[0]), f(&a[1])),
        "timpani" => i::timpani(r, f(&a[0]), f(&a[1])), "bassdrum" => i::bassdrum(r, f(&a[0])), "celesta" => i::celesta(f(&a[0]), f(&a[1])),
        "eight08" => i::eight08(f(&a[0]), f(&a[1])), "flute" => i::flute(r, f(&a[0]), f(&a[1])),
        "guitar" => i::guitar(&nums(&a[0]), f(&a[1]), a[2].as_bool().unwrap()), "lead_guitar" => i::lead_guitar(f(&a[0]), f(&a[1])),
        "tom_drum" => i::tom_drum(r, f(&a[0]), f(&a[1])), "rim" => i::rim(r, f(&a[0])), "melodica" => i::melodica(r, f(&a[0]), f(&a[1])),
        "organ" => i::organ(&nums(&a[0]), f(&a[1])), "chop" => i::chop(&nums(&a[0]), f(&a[1])), "dub_bass" => i::dub_bass(f(&a[0]), f(&a[1])),
        "saw_pluck" => i::saw_pluck(f(&a[0]), f(&a[1])),
        "strum" => i::strum(r, &nums(&a[0]), f(&a[1]), a[2].as_bool().unwrap(), f(&a[3])),
        "steel" => i::steel(f(&a[0]), f(&a[1])), "fiddle" => i::fiddle(f(&a[0]), f(&a[1])),
        "slap_bass" => i::slap_bass(f(&a[0]), f(&a[1]), a[2].as_bool().unwrap()), "clav" => i::clav(f(&a[0]), f(&a[1])), "brass" => i::brass(f(&a[0]), f(&a[1])),
        "scratch" => i::scratch(r, &nums(&a[0]), f(&a[1]), a[2].as_bool().unwrap()),
        "kalimba" => i::kalimba(f(&a[0]), f(&a[1])), "music_box" => i::music_box(f(&a[0]), f(&a[1])), "harp" => i::harp(r, f(&a[0]), f(&a[1])),
        "nylon" => i::nylon(r, f(&a[0]), f(&a[1])), "sax" => i::sax(r, f(&a[0]), f(&a[1])), "clarinet" => i::clarinet(f(&a[0]), f(&a[1])),
        "steel_pan" => i::steel_pan(f(&a[0]), f(&a[1])), "harmonica" => i::harmonica(f(&a[0]), f(&a[1])), "whistle" => i::whistle(r, f(&a[0]), f(&a[1])),
        "wurli" => i::wurli(f(&a[0]), f(&a[1])), "soft_synth" => i::soft_synth(f(&a[0]), f(&a[1])), "synth_brass" => i::synth_brass(f(&a[0]), f(&a[1])),
        "organ_lead" => i::organ_lead(f(&a[0]), f(&a[1])),
        other => panic!("no Rust call for {other}"),
    }
}

#[test]
fn every_instrument_matches_js() {
    let p = format!("{}/tests/vectors/instruments.json", env!("CARGO_MANIFEST_DIR"));
    let v: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    let mut names = std::collections::BTreeSet::new();
    for c in v.as_array().unwrap() {
        let name = c["name"].as_str().unwrap();
        names.insert(name.to_string());
        let mut r = rng(format!("inst:{name}"));
        let sig = call(name, c["args"].as_array().unwrap(), &mut r);
        let ctx = format!("{name} {}", c["args"]);
        assert_eq!(sig.len(), c["length"].as_u64().unwrap() as usize, "{ctx}: length");
        let rms = (sig.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / sig.len().max(1) as f64).sqrt();
        let want = f(&c["rms"]);
        assert!((rms - want).abs() <= 1e-4 * want.abs().max(1e-3), "{ctx}: rms {rms} vs {want}");
        for (k, w) in c["samples"].as_array().unwrap().iter().enumerate() {
            let g = sig[k * 53] as f64;
            assert!((g - f(w)).abs() <= 2e-4, "{ctx}: sample {} {g} vs {}", k * 53, f(w));
        }
    }
    assert_eq!(names.len(), 62 - 0, "instruments covered: {names:?}");
}
