//! The JS engine is the reference. Every test here replays a vector written by scripts/export-vectors.mjs.
use serde_json::Value;
use tom_core::jsmath;
use tom_core::rng::{rng, seed_of, Seed};
use tom_core::share::{melody_from_tag, prepare_tag_input, tag_of_normalized};
use tom_core::theory::*;
use unicode_normalization::UnicodeNormalization;

fn load(name: &str) -> Value {
    let p = format!("{}/tests/vectors/{}", env!("CARGO_MANIFEST_DIR"), name);
    serde_json::from_str(&std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{p}: {e}"))).unwrap()
}
fn seed_from(v: &Value) -> Seed { match v { Value::String(s) => Seed::text(s), n => Seed::Num(n.as_f64().unwrap()) } }
fn f(v: &Value) -> f64 { v.as_f64().unwrap() }

/// What the Swift and Kotlin wrappers do before calling the core.
fn tag_of_text(raw: &str) -> Seed {
    let t = prepare_tag_input(raw);
    let body = t.strip_prefix('#').unwrap_or(&t);
    tag_of_normalized(&body.to_lowercase().nfkd().collect::<String>())
}

#[test]
fn rng_streams_match_js_bit_for_bit() {
    for c in load("rng.json").as_array().unwrap() {
        let seed = seed_from(&c["seed"]);
        assert_eq!(seed_of(&seed) as u64, c["seedOf"].as_u64().unwrap(), "seedOf {:?}", seed);
        let mut r = rng(seed.clone());
        for (i, want) in c["next"].as_array().unwrap().iter().enumerate() { assert_eq!(r.next(), f(want), "{:?} next[{i}]", seed); }
        let mut k = rng(seed.clone()).fork("lead");
        for (i, want) in c["fork"].as_array().unwrap().iter().enumerate() { assert_eq!(k.next(), f(want), "{:?} fork[{i}]", seed); }
        let mut q = rng(seed.clone());
        for want in c["ints"].as_array().unwrap() { assert_eq!(q.int(-3, 9), want.as_i64().unwrap()); }
        for want in c["chances"].as_array().unwrap() { assert_eq!(q.chance(0.37), want.as_bool().unwrap()); }
        for want in c["weighted"].as_array().unwrap() { assert_eq!(q.weighted(&[("a", 1.0), ("b", 2.5), ("c", 0.25)]), want.as_str().unwrap()); }
    }
}

#[test]
fn tags_normalise_like_the_web_app() {
    for c in load("tags.json").as_array().unwrap() {
        let got = tag_of_text(c["input"].as_str().unwrap());
        match &c["tag"] {
            Value::String(want) => assert_eq!(got.units(), want.encode_utf16().collect::<Vec<_>>(), "{:?}", c["input"]),
            n => assert_eq!(got, Seed::Num(f(n)), "{:?}", c["input"]),
        }
    }
}

#[test]
fn a_tag_alone_gives_the_same_recipe() {
    for c in load("melody-from-tag.json").as_array().unwrap() {
        let tag = match &c["tag"] { Value::String(t) => tag_of_text(t), n => Seed::Num(f(n)) };
        let got = melody_from_tag(&tag);
        let w = &c["recipe"];
        let ctx = format!("{:?}", c["tag"]);
        assert_eq!(got.style, w["style"].as_str().unwrap(), "{ctx}");
        assert_eq!(got.key, w["key"].as_str().unwrap(), "{ctx}");
        assert_eq!(got.mode, w["mode"].as_str().unwrap(), "{ctx}");
        assert_eq!(got.bpm, w["bpm"].as_i64().unwrap(), "{ctx}");
        assert_eq!(got.density, f(&w["density"]), "{ctx}");
        assert_eq!(got.syncopation, f(&w["syncopation"]), "{ctx}");
        assert_eq!(got.contour, w["contour"].as_str().unwrap(), "{ctx}");
        assert_eq!(got.form, w["form"].as_str().unwrap(), "{ctx}");
    }
}

fn spec_json(s: &ChordSpec) -> Value {
    let mut m = serde_json::Map::new();
    m.insert("degree".into(), s.degree.into());
    if s.flat { m.insert("flat".into(), true.into()); }
    if s.sharp { m.insert("sharp".into(), true.into()); }
    if let Some(q) = s.quality { m.insert("quality".into(), q.into()); }
    if let Some(o) = s.of { m.insert("of".into(), o.into()); }
    Value::Object(m)
}

#[test]
fn progressions_and_chords_spell_the_same() {
    for c in load("progressions.json").as_array().unwrap() {
        let spec = c["spec"].as_str().unwrap();
        let prog = parse_progression(spec).unwrap();
        let want = c["parsed"].as_array().unwrap();
        assert_eq!(prog.len(), want.len(), "{spec}");
        for (p, w) in prog.iter().zip(want) {
            let got = spec_json(&p.spec);
            let mut want_spec = w.clone();
            let beats = want_spec.as_object_mut().unwrap().remove("beats").unwrap();
            assert_eq!(got, want_spec, "{spec}");
            assert_eq!(p.beats, f(&beats), "{spec} beats");
        }
        for m in c["chords"].as_array().unwrap() {
            let sc = scale(m["mode"].as_str().unwrap()).unwrap();
            let notes: Vec<Vec<i64>> = prog.iter().map(|p| chord_of(57, sc, &p.spec, false)).collect();
            let sev: Vec<Vec<i64>> = prog.iter().map(|p| chord_of(48, sc, &p.spec, true)).collect();
            assert_eq!(serde_json::to_value(&notes).unwrap(), m["notes"], "{spec} {}", m["mode"]);
            assert_eq!(serde_json::to_value(&sev).unwrap(), m["sevenths"], "{spec} {} sevenths", m["mode"]);
        }
        let layout = layout_chords(&prog, 8);
        let want_layout = c["layout"].as_array().unwrap();
        assert_eq!(layout.len(), want_layout.len(), "{spec} layout");
        for (s, w) in layout.iter().zip(want_layout) {
            assert_eq!((s.start, s.beats), (f(&w["start"]), f(&w["beats"])), "{spec}");
            assert_eq!(w["degree"].as_i64().unwrap(), s.spec.degree);
        }
    }
}

#[test]
fn bad_progressions_are_refused() {
    for bad in ["0", "x", "Imaj", "V/9", "I:x"] { assert!(parse_progression(bad).is_err(), "{bad}"); }
}

#[test]
fn key_names_parse() {
    for c in load("keys.json").as_array().unwrap() {
        let k = match &c["key"] { Value::String(s) => s.clone(), n => n.to_string() };
        assert_eq!(parse_key(&k).unwrap(), c["midi"].as_i64().unwrap(), "{k}");
    }
    assert!(parse_key("H").is_err());
}

/// Distance in representable doubles.
fn ulps(a: f64, b: f64) -> u64 { (a.to_bits() as i64 - b.to_bits() as i64).unsigned_abs() }

#[test]
fn sin_stays_within_one_ulp_of_node() {
    // V8 on arm64 is built with fused multiply-add, so Node itself differs from Node on x86 by an ulp here (the repo's
    // golden tests note the same for sin/exp). The core does not fuse, so it gives one answer on every CPU, and is
    // never more than an ulp from either. The melody test below shows no note ever lands on that difference.
    let v = load("sin.json");
    let (mut exact, mut total) = (0, 0);
    for (i, p) in v.as_array().unwrap().iter().enumerate() {
        let x = f(&p[0]);
        let (a, b) = if i <= 4000 { (jsmath::sin(std::f64::consts::PI * x), jsmath::sin(2.0 * std::f64::consts::PI * x)) } else { (jsmath::sin(x), jsmath::sin(2.0 * x)) };
        for (got, want) in [(a, f(&p[1])), (b, f(&p[2]))] {
            assert!(ulps(got, want) <= 1, "x = {x}: {got} vs {want}");
            total += 1; if got == want { exact += 1; }
        }
    }
    assert!(exact * 100 / total >= 85, "only {exact}/{total} exact");
}

#[test]
fn melodies_match_js_note_for_note() {
    let all = load("melodies.json");
    let mut checked = 0;
    for c in all.as_array().unwrap() {
        let o = &c["opts"];
        let prog = parse_progression(c["prog"].as_str().unwrap()).unwrap();
        let bars = o["bars"].as_i64().unwrap();
        let spans = layout_chords(&prog, bars);
        let sc = scale(o["scale"].as_str().unwrap()).unwrap();
        let register = o.get("register").map(|r| (r[0].as_i64().unwrap(), r[1].as_i64().unwrap()));
        let opts = MelodyOpts {
            root: o["root"].as_i64().unwrap(), scale: sc, spans: &spans, bars, register,
            density: f(&o["density"]), syncopation: f(&o["syncopation"]),
            form: o["form"].as_str().unwrap(), contour: o["contour"].as_str().unwrap(),
            phrase_bars: o.get("phraseBars").map(|v| v.as_u64().unwrap() as usize).unwrap_or(4),
        };
        let mut r = rng(c["seed"].as_str().unwrap());
        let got = generate_melody(&mut r, &opts);
        let want = c["notes"].as_array().unwrap();
        let ctx = format!("seed {} {:?}", c["seed"], o);
        assert_eq!(got.len(), want.len(), "{ctx}");
        for (g, w) in got.iter().zip(want) {
            assert_eq!((g.beat, g.beats, g.midi), (f(&w["beat"]), f(&w["beats"]), w["midi"].as_i64().unwrap()), "{ctx}");
        }
        checked += 1;
    }
    assert!(checked >= 750, "only {checked} melodies checked");
}
