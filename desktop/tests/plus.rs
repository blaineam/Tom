//! The five Tom Plus extras: what the app writes is compared, byte for byte, with what the core renders, and nothing is
//! written, opened or played without Tom Plus.
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tom_core::{blueprint::Song as CoreSong, export, json, wav};
use tom_desktop::blueprint::{self, Blueprint, LAYERS};
use tom_desktop::engine;
use tom_desktop::model::{Model, Tab};
use tom_desktop::plus::{Entitlement, Extra, Free, Plus};

struct Yes;
impl Entitlement for Yes { fn is_unlocked(&self) -> bool { true } }

fn dir(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn model(name: &str, plus: Plus) -> (Model, PathBuf) {
    let d = dir(name);
    let mut m = Model::new(&d, Arc::new(|| {}));
    m.plus = plus;
    m.melody_debounce = Duration::ZERO;
    m.compose_debounce = Duration::ZERO;
    settle(&mut m);
    (m, d)
}
fn settle(m: &mut Model) { assert!(m.settle(Duration::from_secs(180)), "workers did not finish"); }
fn song() -> engine::Song { engine::song_from_tag("golden-hour", "short", Some("pop"), None, 0.0, 3).unwrap() }
fn core(s: &engine::Song) -> CoreSong { CoreSong::from_json(&json::parse(&s.json).unwrap()).unwrap() }
/// Pull `frames` out of the transport at 44.1 kHz, as the sound card would.
fn pull(m: &Model, frames: usize) -> Vec<f32> { let mut b = vec![0.0; frames * 2]; m.transport.fill(&mut b, 2, 44_100); b }

#[test]
fn every_export_is_exactly_what_the_core_renders() {
    let (mut m, d) = model("plus-exports", Plus::new(true, Box::new(Yes)));
    let r = Arc::new(engine::render(&song()).unwrap());
    let c = core(&r.song);

    // A length a little off the song's own, so the tempo has to be solved.
    let secs = (r.seconds * 1.1).round() as i64;
    m.exact = (secs / 60, secs % 60);
    let to = d.join(m.extra_file_name(&r, &m.extra_label(Extra::ExactLength)));
    assert!(to.file_name().unwrap().to_string_lossy().ends_with(&format!(" ({}m{:02}s).wav", secs / 60, secs % 60)));
    assert!(m.export_extra(&r, Extra::ExactLength, &to));
    assert!(!m.export_extra(&r, Extra::Loop, &d.join("no.wav")), "one export at a time");
    settle(&mut m);
    let want = export::render_exact(&c, secs as f64).unwrap();
    assert_eq!(want.l.len(), secs as usize * 44_100, "the core lands on the exact sample");
    assert!(std::fs::read(&to).unwrap() == wav::encode_wav(&want.l, &want.r, 44_100));
    assert!(m.export_status.as_ref().unwrap().starts_with("Saved "));

    let to = d.join("loop.wav");
    assert!(m.export_extra(&r, Extra::Loop, &to));
    settle(&mut m);
    let want = export::render_loop(&c).unwrap();
    assert!(std::fs::read(&to).unwrap() == wav::encode_wav(&want.l, &want.r, 44_100));
    assert!(want.l.len() < r.left.len(), "the ending is not in the loop");

    let to = d.join("24.wav");
    assert!(m.export_extra(&r, Extra::Wav24, &to));
    settle(&mut m);
    let bytes = std::fs::read(&to).unwrap();
    let want = tom_core::arrange::render(&c).unwrap();
    assert!(bytes == export::encode_wav24(&want.l, &want.r, 44_100));
    assert_eq!((bytes[34], bytes[35]), (24, 0), "24 bits a sample");

    let folder = dir("plus-stems");
    assert!(m.export_extra(&r, Extra::Stems, &folder));
    settle(&mut m);
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 4);
    let mut sizes = vec![];
    for (name, keep) in [("Drums", vec!["crash", "riser"]), ("Bass", vec!["bass"]), ("Harmony", vec!["pad", "arp"]), ("Melody", vec!["lead", "counter", "bells", "octaves"])] {
        // Apple's rule, applied to the core's own song by hand.
        let mut b = Blueprint::from_song(&r.song).unwrap();
        for id in b.blocks().iter().map(|x| x.id().to_string()).collect::<Vec<_>>() {
            b.update(&id, |x| { for (k, _) in LAYERS { let on = x.layer(k) && keep.contains(&k); x.set_layer(k, on); } if name != "Drums" { x.set_layer_text("drums", "none"); } });
        }
        let want = tom_core::arrange::render(&core(&blueprint::song(&b).unwrap())).unwrap();
        let got = std::fs::read(folder.join(m.extra_file_name(&r, name))).unwrap();
        assert!(got == wav::encode_wav(&want.l, &want.r, 44_100), "{name}");
        sizes.push(got.len());
    }
    assert!(sizes.windows(2).all(|w| w[0] == w[1]), "the stems line up: {sizes:?}");
    assert!(m.export_status.as_ref().unwrap().starts_with("Saved 4 files in "));
}

#[test]
fn a_length_the_song_cannot_reach_says_so_and_writes_nothing() {
    let (mut m, d) = model("plus-impossible", Plus::new(true, Box::new(Yes)));
    let r = Arc::new(engine::render(&song()).unwrap());
    for exact in [(0, 0), (0, 5), (30, 0)] {
        m.exact = exact;
        let to = d.join("x.wav");
        assert!(m.export_extra(&r, Extra::ExactLength, &to));
        settle(&mut m);
        assert!(!to.exists());
        assert!(m.export_status.as_ref().unwrap().starts_with("Fit to an exact length: "), "{:?}", m.export_status);
    }
    assert!(m.export_extra(&r, Extra::Loop, &d.join("no-such-folder").join("x.wav")));
    settle(&mut m);
    assert!(m.export_status.as_ref().unwrap().contains("couldn't save"));
}

#[test]
fn without_tom_plus_nothing_runs_and_the_plus_screen_opens() {
    let (mut m, d) = model("plus-locked", Plus::new(true, Box::new(Free)));
    let r = Arc::new(engine::render(&song()).unwrap());
    for e in Extra::ALL {
        (m.plus_open, m.plus_highlight) = (false, None);
        let to = d.join("locked.wav");
        assert!(!m.export_extra(&r, e, &to) && !to.exists() && m.extra_busy.is_none());
        if e != Extra::Mixer { assert_eq!((m.plus_open, m.plus_highlight), (true, Some(e))); }
    }
    m.edit_song(&r.song);
    settle(&mut m);
    m.plus_open = false;
    m.open_mixer();
    settle(&mut m);
    assert!(m.mixer.is_none() && !m.mixer_busy);
    assert_eq!((m.plus_open, m.plus_highlight), (true, Some(Extra::Mixer)));
    // The free exports need nothing.
    let w = d.join("free.wav");
    m.export_to(&r, false, &w).unwrap();
    m.export_to(&r, true, &d.join("free.mid")).unwrap();
    assert!(std::fs::read(&w).unwrap() == r.wav);
}

#[test]
fn with_the_release_switch_off_nothing_opens_even_for_someone_with_a_licence() {
    let (mut m, d) = model("plus-off", Plus::new(false, Box::new(Yes)));
    let r = Arc::new(engine::render(&song()).unwrap());
    m.edit_song(&r.song);
    settle(&mut m);
    m.open_mixer();
    m.show_plus(None);
    assert!(!m.export_extra(&r, Extra::Loop, &d.join("off.wav")));
    settle(&mut m);
    assert!(!m.plus_open && m.mixer.is_none() && !d.join("off.wav").exists());
}

#[test]
fn the_live_mixer_plays_the_stems_at_their_faders() {
    let (mut m, _) = model("plus-mixer", Plus::new(true, Box::new(Yes)));
    m.edit_song(&song());
    settle(&mut m);
    m.play_composer();
    pull(&m, 1000);
    m.open_mixer();
    settle(&mut m);
    let stems = blueprint::stems(m.blueprint.as_ref().unwrap()).unwrap();
    assert_eq!(m.mixer.as_ref().unwrap().stems.iter().map(|s| s.0).collect::<Vec<_>>(), ["Drums", "Bass", "Harmony", "Melody"]);
    assert_eq!((m.transport.position() * 44_100.0).round() as usize, 1000, "opening the mixer keeps the place in the song");
    assert!(m.transport.is_playing() && m.subtitle == "Composer · mixer");
    let sum = |g: [f32; 4], i: usize| -> f32 { stems.iter().zip(g).filter(|x| x.1 > 0.0).fold(0.0, |a, (s, g)| a + s.1.left[i] * g) };
    let at = 44_100;
    let check = |m: &Model, g: [f32; 4], why: &str| { let cur = m.transport.current().unwrap(); for i in at..at + 2000 { assert_eq!(cur.left[i], sum(g, i), "{why} at {i}"); } };
    check(&m, [1.0; 4], "all parts up");
    m.change_mix(|x| x.channels[0].muted = true);
    m.change_mix(|x| x.channels[1].level = 0.5);
    m.change_mix(|x| x.channels[3].level = 1.2);
    settle(&mut m);
    check(&m, [0.0, 0.5, 1.0, 1.2], "the last fader move wins");
    m.change_mix(|x| x.channels[2].solo = true);
    settle(&mut m);
    check(&m, [0.0, 0.0, 1.0, 0.0], "solo");
    // Saving, sharing and exporting are about the song, not the mix.
    let cur = m.current().unwrap();
    assert!(Arc::ptr_eq(&cur, m.composed.as_ref().unwrap()));
    m.play_composer();
    assert!(!m.transport.is_playing(), "the play button pauses the mix");
    m.play_composer();
    m.close_mixer();
    assert!(m.mixer.is_none() && m.subtitle == "Composer");
    assert_eq!(m.transport.current().unwrap().left, m.composed.as_ref().unwrap().left);
    // An edit makes the stems stale, so the mixer closes and the new song plays.
    m.open_mixer();
    settle(&mut m);
    m.change(|b| b.set_bpm(91));
    settle(&mut m);
    assert!(m.mixer.is_none() && m.source == Tab::Composer);
    assert_eq!(m.transport.current().unwrap().left.len(), m.composed.as_ref().unwrap().left.len());
}
