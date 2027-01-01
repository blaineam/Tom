//! Styles' data, Auto, jingles, Radio and share links, checked against the JS engine's own output.
use serde_json::Value;
use tom_core::blueprint::*;
use tom_core::radio::*;
use tom_core::rng::Seed;
use tom_core::share::*;
use unicode_normalization::UnicodeNormalization;

fn load(name: &str) -> Value {
    let p = format!("{}/tests/vectors/{}", env!("CARGO_MANIFEST_DIR"), name);
    serde_json::from_str(&std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{p}: {e}"))).unwrap()
}
fn seed_from(v: &Value) -> Seed { match v { Value::String(s) => Seed::text(s), n => Seed::Num(n.as_f64().unwrap()) } }
fn nfkd(s: &str) -> String { s.nfkd().collect() }

/// A song as JSON without block ids (JS ids come from the clock), for comparing with the reference.
fn as_value(song: &Song) -> Value {
    let mut v: Value = serde_json::from_str(&song.to_json().to_string()).unwrap();
    for b in v["blocks"].as_array_mut().unwrap() { b.as_object_mut().unwrap().remove("id"); }
    v
}
/// A link's `&bpm=130` is the string "130" in JS and the number 130 here; they behave the same, so compare as numbers.
fn norm(mut v: Value) -> Value {
    if let Some(b) = v.pointer_mut("/origin/bpm") { if let Some(n) = b.as_str().and_then(|s| s.parse::<f64>().ok()) { *b = serde_json::from_str(&n.to_string()).unwrap(); } }
    v
}
fn same(got: &Song, want: &Value, ctx: &str) {
    let (g, want) = (norm(as_value(got)), &norm(want.clone()));
    assert_eq!(g, *want, "{ctx}\n got: {g}\nwant: {want}");
}

#[test]
fn every_arranger_builds_the_same_song() {
    let mut n = 0;
    for c in load("songs.json").as_array().unwrap() {
        let o = &c["opts"];
        let mut a = AutoOpts::new(o["style"].as_str().unwrap(), seed_from(&o["seed"]));
        a.length = o["length"].as_str().unwrap();
        a.variety = o["variety"].as_bool().unwrap_or(false);
        a.rich = o["rich"].as_bool().unwrap_or(false);
        a.key = o.get("key").and_then(|k| k.as_str());
        a.mode = o.get("mode").and_then(|k| k.as_str());
        a.bpm = o.get("bpm").and_then(|k| k.as_f64());
        same(&auto_song(&a), &c["song"], &o.to_string());
        n += 1;
    }
    assert!(n >= 350, "{n}");
}

#[test]
fn jingles_land_the_same() {
    for c in load("jingles.json").as_array().unwrap() {
        let a = &c["args"];
        let song = jingle(a["style"].as_str().unwrap(), seed_from(&a["seed"]), a["length"].as_f64().unwrap(), a["hit"].as_f64().unwrap(), None, None, None).unwrap();
        same(&song, &c["song"], &a.to_string());
    }
    assert!(jingle("nope", Seed::Num(1.0), 9.0, 6.0, None, None, None).is_err());
    assert!(jingle("pop", Seed::Num(1.0), 9.0, 0.0, None, None, None).is_err());
}

#[test]
fn a_tag_makes_the_same_melody_song() {
    for c in load("melody-songs.json").as_array().unwrap() {
        let tag = seed_from(&c["params"]["seed"]);
        let r = melody_from_tag(&tag);
        same(&melody_song_for(&r, true), &c["song"], &c["params"].to_string());
    }
}

#[test]
fn song_links_rebuild_the_same_song_and_hash() {
    for c in load("song-from-tag.json").as_array().unwrap() {
        let a = &c["args"];
        let song = song_from_tag(&seed_from(&a["tag"]), a["length"].as_str().unwrap(), a["style"].as_str(), None, None, a["gen"].as_u64().unwrap() as u32);
        same(&song, &c["song"], &a.to_string());
        assert_eq!(song_hash(&song), c["hash"].as_str().unwrap(), "{a}");
    }
}

#[test]
fn radio_tracks_match_for_every_station() {
    let mut n = 0;
    for c in load("radio.json").as_array().unwrap() {
        let styles: Option<Vec<String>> = c.get("styles").map(|s| s.as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect());
        let song = radio_track(c["station"].as_str().unwrap(), &seed_from(&c["seed"]), c["n"].as_i64().unwrap(), styles.as_deref(), c.get("quickStart").is_some()).unwrap();
        let ctx = format!("{} {} {} {:?}", c["station"], c["seed"], c["n"], styles);
        same(&song, &c["song"], &ctx);
        if let Some(h) = c.get("hash") { assert_eq!(song_hash(&song), h.as_str().unwrap(), "{ctx}"); }
        if let Some(d) = c.get("duration") { assert_eq!(timeline(&song).1, d.as_f64().unwrap(), "{ctx} duration"); }
        n += 1;
    }
    assert!(n >= 60, "{n}");
    assert!(radio_track("polka", &Seed::Num(1.0), 0, None, false).is_err());
}

#[test]
fn share_links_decode_and_re_encode_alike() {
    for c in load("links.json").as_array().unwrap() {
        let link = c["link"].as_str().unwrap();
        let got = decode_share(link, &|t| nfkd(t)).unwrap();
        match (c["kind"].as_str(), got) {
            (None, None) => {}
            (Some("melody"), Some(Share::Melody(p))) => {
                assert_eq!(melody_hash(&p), c["hash"].as_str().unwrap(), "{link}");
                same(&melody_song_for(&p, true), &c["song"], link);
                let w = &c["params"];
                assert_eq!((p.style.as_str(), p.key.as_str(), p.mode.as_str(), p.bpm, p.bars), (w["style"].as_str().unwrap(), w["key"].as_str().unwrap(), w["mode"].as_str().unwrap(), w["bpm"].as_i64().unwrap(), w["bars"].as_i64().unwrap()), "{link}");
            }
            (Some("song"), Some(Share::Song(s))) => { same(&s, &c["song"], link); assert_eq!(song_hash(&s), c["hash"].as_str().unwrap(), "{link}"); }
            (Some("radio"), Some(Share::Radio(st))) => assert_eq!(st.as_deref(), c["station"].as_str(), "{link}"),
            (k, g) => panic!("{link}: expected {k:?}, got {g:?}"),
        }
    }
}

#[test]
fn an_edited_song_travels_in_full_and_comes_back() {
    let c = load("edited-link.json");
    let Some(Share::Song(s)) = decode_share(c["hash"].as_str().unwrap(), &|t| t.to_string()).unwrap() else { panic!() };
    same(&s, &c["song"], "js-made link");
    // and our own link decodes to the same song
    let mut again = s.clone(); again.edited = Some(true);
    let Some(Share::Song(back)) = decode_share(&song_hash(&again), &|t| t.to_string()).unwrap() else { panic!() };
    assert_eq!(as_value(&back), as_value(&s));
}

#[test]
fn auto_fill_finishes_and_keeps_locked_blocks() {
    for c in load("fill.json").as_array().unwrap() {
        let part = Song::from_json(&tom_core::json::parse(&c["partial"].to_string()).unwrap()).unwrap();
        let o = &c["opts"];
        let filled = auto_fill(&part, seed_from(&o["seed"]), o["reroll"].as_bool().unwrap(), o["length"].as_str().unwrap(), false, 0.0);
        same(&filled, &c["filled"], &o.to_string());
        assert!(filled.blocks[0].locked);
    }
}

#[test]
fn bad_blueprints_are_refused_kindly() {
    let j = |s: &str| tom_core::json::parse(s).unwrap();
    assert!(Song::from_json(&j(r#"{"style":"pop"}"#)).unwrap_err().contains("blocks"));
    assert!(Song::from_json(&j(r#"{"style":"polka","blocks":[]}"#)).unwrap_err().contains("Unknown style \"polka\""));
    assert!(Song::from_json(&j(r#"{"style":"pop","blocks":[{"type":"verse","bars":99}]}"#)).unwrap_err().contains("bars must be 1–64"));
    assert!(Song::from_json(&j(r#"{"style":"pop","blocks":[{"type":"coda","bars":4}]}"#)).unwrap_err().contains("unknown type"));
}

#[test]
fn json_round_trips_awkward_text() {
    let src = r#"{"a":[1,2.5,-3e2,true,null],"s":"tab\t quote\" slash\\ é 🦎","o":{}}"#;
    let v = tom_core::json::parse(src).unwrap();
    assert_eq!(tom_core::json::parse(&v.to_string()).unwrap(), v);
    assert!(tom_core::json::parse("{\"a\":}").is_err());
    assert!(tom_core::json::parse("[1,2").is_err());
}

/// A `#song=` link holding this blueprint text.
fn song_link(json: &str) -> String { format!("#song={}", b64url_encode(json.as_bytes())) }

#[test]
fn songs_past_any_real_length_are_refused_with_a_message() {
    let song = |bpm: &str, blocks: &str| decode_share(&song_link(&format!(r#"{{"style":"pop","bpm":{bpm},"blocks":[{blocks}]}}"#)), &nfkd);
    let verse = r#"{"type":"verse","bars":8}"#;
    for (bpm, blocks) in [("0.0001", verse), ("1e-300", verse), ("-90", verse), ("1e999", verse), ("90", r#"{"type":"hit","tail":1e9}"#), ("90", r#"{"type":"hit","tail":-5}"#), ("90", r#"{"type":"hit","tail":1e999}"#)] {
        assert!(song(bpm, blocks).is_err(), "{bpm} {blocks}");
    }
    assert!(song("90", &vec![r#"{"type":"hit","tail":0}"#; MAX_BLOCKS + 1].join(",")).is_err());
    assert!(song("50", &vec![r#"{"type":"verse","bars":64}"#; 6].join(",")).is_err(), "over half an hour");
    for melody in [r#"{"octave":1e300}"#, r#"{"octave":-1e300}"#, r#"{"range":1e300}"#, r#"{"range":-1000}"#] {
        assert!(song("90", &format!(r#"{{"type":"verse","bars":8,"melody":{melody}}}"#)).is_err(), "{melody}");
    }
    // Slow, long and fast songs people do make still open: 25 minutes at the slowest tempo, and a one-second jingle.
    assert!(song("50", &vec![r#"{"type":"verse","bars":64}"#; 5].join(",")).is_ok());
    assert!(song("480", r#"{"type":"verse","bars":1},{"type":"hit"}"#).is_ok());
    assert!(song("0", verse).is_ok(), "no tempo means the style's own");
}

#[test]
fn links_with_odd_text_open_or_say_why() {
    for link in ["#gecko&café", "#gecko&🦎", "#gecko&", "#gecko&&x"] {
        assert!(matches!(decode_share(link, &nfkd), Ok(Some(Share::Melody(_)))), "{link}");
    }
    assert!(decode_share(&song_link(r#"{"style":"pop","title":"\u12€","blocks":[]}"#), &nfkd).is_err());
}

#[test]
fn a_song_from_a_style_of_tag_this_version_lacks_travels_in_full() {
    let json = r#"{"style":"pop","origin":{"tag":"gecko","style":"from-a-newer-version"},"blocks":[{"type":"verse","bars":4}]}"#;
    let Ok(Some(Share::Song(song))) = decode_share(&song_link(json), &nfkd) else { panic!("should open") };
    let hash = song_hash(&song);
    assert!(hash.starts_with("#song="), "{hash}");
    assert!(matches!(decode_share(&hash, &nfkd), Ok(Some(Share::Song(_)))));
}
