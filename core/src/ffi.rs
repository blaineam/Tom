//! The C interface the Swift and Kotlin wrappers call. Everything structured crosses as UTF-8 JSON; audio crosses
//! as float arrays. Strings returned by `tom_*` are owned by the caller and released with `tom_string_free`.
//! Tags are normalised (NFKD, lower case) by the platform wrapper, which has the OS's Unicode tables.
use crate::arrange::{render, Rendered};
use crate::blueprint::{style_data, Song};
use crate::json::{parse, J};
use crate::radio;
use crate::rng::{rng, Seed};
use crate::share::*;
use std::ffi::{c_char, c_void, CStr, CString};

extern "C" { fn free(p: *mut c_void); }

fn cstr<'a>(p: *const c_char) -> Option<&'a str> { if p.is_null() { None } else { unsafe { CStr::from_ptr(p) }.to_str().ok() } }
fn out(j: J) -> *mut c_char { CString::new(j.to_string().replace('\0', "")).unwrap().into_raw() }
fn err(e: impl ToString) -> *mut c_char { out(J::Obj(vec![("error".into(), J::Str(e.to_string()))])) }
fn s(v: &str) -> J { J::Str(v.into()) }
fn obj(v: Vec<(&str, J)>) -> J { J::Obj(v.into_iter().map(|(k, v)| (k.to_string(), v)).collect()) }
fn opt(p: *const c_char) -> Option<&'static str> { cstr(p).filter(|x| !x.is_empty()) }

fn recipe_json(p: &MelodyRecipe) -> J {
    obj(vec![("style", s(&p.style)), ("key", s(&p.key)), ("mode", s(&p.mode)), ("bpm", J::Num(p.bpm as f64)), ("bars", J::Num(p.bars as f64)), ("density", J::Num(p.density)),
        ("syncopation", J::Num(p.syncopation)), ("contour", s(&p.contour)), ("form", s(&p.form)), ("octave", J::Num(p.octave as f64)), ("progression", s(&p.progression)),
        ("chords", J::Bool(p.chords)), ("bass", J::Bool(p.bass)), ("drums", s(&p.drums)), ("sound", s(&p.sound)), ("tag", s(&p.seed.to_display())), ("link", s(&melody_hash(p)))])
}
fn song_json(song: &Song) -> J { obj(vec![("song", song.to_json()), ("link", s(&song_hash(song))), ("title", s(&radio::track_title(song)))]) }

#[no_mangle] pub extern "C" fn tom_string_free(p: *mut c_char) { if !p.is_null() { drop(unsafe { CString::from_raw(p) }); } }
#[no_mangle] pub extern "C" fn tom_version() -> *mut c_char { CString::new(env!("CARGO_PKG_VERSION")).unwrap().into_raw() }

/// `normalize(raw)` must return a malloc'd, NUL-terminated NFKD + lower-case copy (the core frees it).
pub type Normalize = extern "C" fn(*const c_char) -> *mut c_char;

/// A pasted link or `#tag`: {kind: "melody"|"song"|"radio"|"none", ...}.
#[no_mangle] pub extern "C" fn tom_decode_share(input: *const c_char, normalize: Normalize) -> *mut c_char {
    let Some(input) = cstr(input) else { return err("no input") };
    let norm = |t: &str| -> String {
        let c = CString::new(t.replace('\0', "")).unwrap();
        let p = normalize(c.as_ptr());
        if p.is_null() { return t.to_string(); }
        let r = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
        unsafe { free(p as *mut c_void) };
        r
    };
    match decode_share(input, &norm) {
        Err(e) => err(e),
        Ok(None) => out(obj(vec![("kind", s("none"))])),
        Ok(Some(Share::Song(sg))) => { let mut j = song_json(&sg); if let J::Obj(m) = &mut j { m.insert(0, ("kind".into(), s("song"))); } out(j) }
        Ok(Some(Share::Radio(st))) => out(obj(vec![("kind", s("radio")), ("station", st.map(|x| J::Str(x)).unwrap_or(J::Null))])),
        Ok(Some(Share::Melody(p))) => {
            let sg = melody_song_for(&p, true);
            let mut j = song_json(&sg);
            if let J::Obj(m) = &mut j { m.insert(0, ("kind".into(), s("melody"))); m.push(("recipe".into(), recipe_json(&p))); }
            out(j)
        }
    }
}

/// Song a "#song:tag" link would build. `tag` is already normalised. style/key may be NULL; bpm 0 = style's own.
#[no_mangle] pub extern "C" fn tom_song_from_tag(tag: *const c_char, length: *const c_char, style: *const c_char, key: *const c_char, bpm: f64, gen: u32) -> *mut c_char {
    let Some(tag) = cstr(tag) else { return err("no tag") };
    let st = opt(style);
    if let Some(x) = st { if style_data(x).is_none() { return err(format!("Unknown style \"{x}\"")); } }
    let seed = tag_of_normalized(tag.trim());
    let sg = song_from_tag(&seed, opt(length).unwrap_or("full"), st, opt(key), if bpm > 0.0 { Some(bpm) } else { None }, gen);
    out(song_json(&sg))
}

/// The Melody Machine's song for a tag alone.
#[no_mangle] pub extern "C" fn tom_melody_from_tag(tag: *const c_char) -> *mut c_char {
    let Some(tag) = cstr(tag) else { return err("no tag") };
    let p = melody_from_tag(&tag_of_normalized(tag.trim()));
    let sg = melody_song_for(&p, true);
    let mut j = song_json(&sg);
    if let J::Obj(m) = &mut j { m.push(("recipe".into(), recipe_json(&p))); }
    out(j)
}

/// The Melody Machine's song for a recipe (the dials as JSON, the shape `recipe` has in the other calls).
#[no_mangle] pub extern "C" fn tom_melody_song(recipe: *const c_char) -> *mut c_char {
    let Some(rj) = cstr(recipe) else { return err("no recipe") };
    let j = match parse(rj) { Ok(j) => j, Err(e) => return err(e) };
    let st = |k: &str| j.get(k).and_then(J::as_str).unwrap_or("").to_string();
    let nm = |k: &str| j.get(k).and_then(J::as_f64).unwrap_or(0.0);
    let bl = |k: &str| j.get(k).and_then(J::as_bool).unwrap_or(false);
    if style_data(&st("style")).is_none() { return err(format!("Unknown style \"{}\"", st("style"))); }
    let p = MelodyRecipe { style: st("style"), key: st("key"), mode: st("mode"), bpm: nm("bpm") as i64, bars: nm("bars") as i64, density: nm("density"), syncopation: nm("syncopation"),
        contour: st("contour"), form: st("form"), octave: nm("octave") as i64, progression: st("progression"), chords: bl("chords"), bass: bl("bass"), drums: st("drums"), sound: st("sound"), seed: tag_of_normalized(st("tag").trim()) };
    let sg = melody_song_for(&p, true);
    if let Err(e) = crate::blueprint::validate(&sg) { return err(e); }
    let mut o = song_json(&sg);
    if let J::Obj(m) = &mut o { m.push(("recipe".into(), recipe_json(&p))); }
    out(o)
}

/// Track `n` of a station. `seed` is any text (the listener's session seed).
#[no_mangle] pub extern "C" fn tom_radio_track(station: *const c_char, seed: *const c_char, n: i64, quick_start: bool) -> *mut c_char {
    let (Some(st), Some(sd)) = (cstr(station), cstr(seed)) else { return err("no station") };
    // "mix:jazz,lofi" is a custom mix: the Mix station over just those styles. Plain ids behave as before.
    let (st, picked) = radio::split_custom_mix(st);
    match radio::radio_track(st, &Seed::text(sd), n, picked.as_deref(), quick_start) { Ok(sg) => out(song_json(&sg)), Err(e) => err(e) }
}

/// A fresh memorable tag ("mellow-gecko-42") from any seed text.
#[no_mangle] pub extern "C" fn tom_random_tag(seed: *const c_char) -> *mut c_char {
    let mut r = rng(cstr(seed).unwrap_or("tag").to_string());
    CString::new(random_tag(&mut r).to_display()).unwrap().into_raw()
}

/// Stations and styles for the pickers.
#[no_mangle] pub extern "C" fn tom_catalog() -> *mut c_char {
    let styles = crate::data::STYLES.iter().map(|d| obj(vec![("id", s(d.id)), ("name", s(d.name)), ("blurb", s(d.blurb)), ("key", s(d.key)), ("mode", s(d.mode)), ("bpm", J::Num(d.bpm)), ("color", s(d.color))])).collect();
    out(obj(vec![("styles", J::Arr(styles)), ("stations", J::Arr(radio::stations().into_iter().map(|x| J::Str(radio::station_name(x)).tap(x)).collect()))]))
}
trait Tap { fn tap(self, id: &str) -> J; }
impl Tap for J { fn tap(self, id: &str) -> J { obj(vec![("id", s(id)), ("name", self)]) } }

/// A song's link ("#song:..." or "#song=...") from its JSON.
#[no_mangle] pub extern "C" fn tom_song_link(song: *const c_char) -> *mut c_char {
    let Some(sj) = cstr(song) else { return err("no song") };
    match parse(sj).and_then(|j| Song::from_json(&j)) { Ok(sg) => out(song_json(&sg)), Err(e) => err(e) }
}

/// A new block of a kind ("intro", "verse", "build", "chorus", "break", "outro", "hit") with its default layers.
#[no_mangle] pub extern "C" fn tom_make_block(kind: *const c_char) -> *mut c_char {
    let Some(k) = cstr(kind) else { return err("no kind") };
    if crate::blueprint::block_type(k).is_none() { return err(format!("Unknown block \"{k}\"")); }
    out(obj(vec![("block", crate::blueprint::make_block(k).to_json())]))
}

/// Re-roll one block's creative choices ("Surprise me"). `rich` uses the wider chord vocabulary.
#[no_mangle] pub extern "C" fn tom_auto_block(song: *const c_char, block: *const c_char, seed: *const c_char, rich: bool) -> *mut c_char {
    let (Some(sj), Some(bj), Some(sd)) = (cstr(song), cstr(block), cstr(seed)) else { return err("missing input") };
    let sg = match parse(sj).and_then(|j| Song::from_json(&j)) { Ok(x) => x, Err(e) => return err(e) };
    let b = match parse(bj).and_then(|j| crate::blueprint::Block::from_json(&j)) { Ok(x) => x, Err(e) => return err(e) };
    let mut r = rng(Seed::text(sd));
    out(obj(vec![("block", crate::blueprint::auto_block(&b, &mut r, &sg.mode, &sg.style, rich).to_json())]))
}

/// Finish a partial song (and with `reroll`, re-roll every unlocked block). Returns the whole song.
#[no_mangle] pub extern "C" fn tom_auto_fill(song: *const c_char, seed: *const c_char, reroll: bool, length: *const c_char, rich: bool) -> *mut c_char {
    let (Some(sj), Some(sd)) = (cstr(song), cstr(seed)) else { return err("missing input") };
    let sg = match parse(sj).and_then(|j| Song::from_json(&j)) { Ok(x) => x, Err(e) => return err(e) };
    let seed = Seed::text(sd);
    let hs = crate::blueprint::hit_seed(&seed);
    let mut out_song = crate::blueprint::auto_fill(&sg, seed, reroll, opt(length).unwrap_or("full"), rich, hs);
    out_song.edited = Some(true);
    out(song_json(&out_song))
}

/// Block types for the palette, with their default lengths.
#[no_mangle] pub extern "C" fn tom_block_types() -> *mut c_char {
    out(J::Arr(crate::data::BLOCK_TYPES.iter().map(|t| obj(vec![("id", s(t.id)), ("bars", J::Num(t.bars as f64)), ("energy", J::Num(t.energy))])).collect()))
}

/// Check a blueprint the user edited.
#[no_mangle] pub extern "C" fn tom_validate(song: *const c_char) -> *mut c_char {
    let Some(sj) = cstr(song) else { return err("no song") };
    match parse(sj).and_then(|j| Song::from_json(&j)).and_then(|sg| crate::blueprint::validate(&sg).map(|_| sg)) {
        Ok(sg) => { let (starts, secs) = crate::blueprint::timeline(&sg); out(obj(vec![("ok", J::Bool(true)), ("seconds", J::Num(secs)), ("starts", J::Arr(starts.into_iter().map(J::Num).collect()))])) } Err(e) => err(e) }
}

// ── audio ────────────────────────────────────────────────────────────────────────────────────────────────
pub struct TomAudio { r: Rendered, title: String }

/// Render a song (takes seconds for a full song: call off the main thread). NULL on failure; `*error` then holds a message.
#[no_mangle] pub extern "C" fn tom_render(song: *const c_char, error: *mut *mut c_char) -> *mut TomAudio {
    let fail = |m: String| { if !error.is_null() { unsafe { *error = CString::new(m).unwrap().into_raw() }; } std::ptr::null_mut() };
    let Some(sj) = cstr(song) else { return fail("no song".into()) };
    let sg = match parse(sj).and_then(|j| Song::from_json(&j)) { Ok(x) => x, Err(e) => return fail(e) };
    if let Err(e) = crate::blueprint::validate(&sg) { return fail(e); }
    match render(&sg) { Ok(r) => Box::into_raw(Box::new(TomAudio { r, title: sg.title.clone() })), Err(e) => fail(e) }
}
fn render_with(song: *const c_char, error: *mut *mut c_char, f: &dyn Fn(&Song) -> Result<Rendered, String>) -> *mut TomAudio {
    let fail = |m: String| { if !error.is_null() { unsafe { *error = CString::new(m).unwrap().into_raw() }; } std::ptr::null_mut() };
    let Some(sj) = cstr(song) else { return fail("no song".into()) };
    let sg = match parse(sj).and_then(|j| Song::from_json(&j)) { Ok(x) => x, Err(e) => return fail(e) };
    match f(&sg) { Ok(r) => Box::into_raw(Box::new(TomAudio { r, title: sg.title.clone() })), Err(e) => fail(e) }
}
/// Optional paid export: the song fitted to exactly `seconds`.
#[no_mangle] pub extern "C" fn tom_render_exact(song: *const c_char, seconds: f64, error: *mut *mut c_char) -> *mut TomAudio { render_with(song, error, &|s| crate::export::render_exact(s, seconds)) }
/// Optional paid export: one seamless loop of the song.
#[no_mangle] pub extern "C" fn tom_render_loop(song: *const c_char, error: *mut *mut c_char) -> *mut TomAudio { render_with(song, error, &|s| crate::export::render_loop(s)) }
#[no_mangle] pub extern "C" fn tom_audio_wav24(a: *const TomAudio) -> *mut TomBytes { let a = unsafe { &*a }; Box::into_raw(Box::new(TomBytes(crate::export::encode_wav24(&a.r.l, &a.r.r, 44100)))) }

#[no_mangle] pub extern "C" fn tom_audio_free(a: *mut TomAudio) { if !a.is_null() { drop(unsafe { Box::from_raw(a) }); } }
#[no_mangle] pub extern "C" fn tom_audio_frames(a: *const TomAudio) -> usize { unsafe { &*a }.r.l.len() }
#[no_mangle] pub extern "C" fn tom_audio_left(a: *const TomAudio) -> *const f32 { unsafe { &*a }.r.l.as_ptr() }
#[no_mangle] pub extern "C" fn tom_audio_right(a: *const TomAudio) -> *const f32 { unsafe { &*a }.r.r.as_ptr() }
#[no_mangle] pub extern "C" fn tom_audio_seconds(a: *const TomAudio) -> f64 { unsafe { &*a }.r.duration }
#[no_mangle] pub extern "C" fn tom_audio_bpm(a: *const TomAudio) -> f64 { unsafe { &*a }.r.bpm }
/// Note events as JSON: [{track,voice,midi|drum,t,dur,vel,open}].
#[no_mangle] pub extern "C" fn tom_audio_events(a: *const TomAudio) -> *mut c_char {
    let ev = unsafe { &*a }.r.events.iter().map(|e| obj(vec![("track", s(&e.track)), ("voice", s(&e.voice)), ("midi", e.midi.map(J::Num).unwrap_or(J::Null)), ("drum", e.drum.as_deref().map(s).unwrap_or(J::Null)),
        ("t", J::Num(e.t)), ("dur", J::Num(e.dur)), ("vel", J::Num(e.vel)), ("open", J::Bool(e.open))])).collect();
    out(J::Arr(ev))
}

pub struct TomBytes(Vec<u8>);
#[no_mangle] pub extern "C" fn tom_audio_wav(a: *const TomAudio) -> *mut TomBytes { let a = unsafe { &*a }; Box::into_raw(Box::new(TomBytes(crate::wav::encode_wav(&a.r.l, &a.r.r, 44100)))) }
#[no_mangle] pub extern "C" fn tom_audio_midi(a: *const TomAudio) -> *mut TomBytes { let a = unsafe { &*a }; Box::into_raw(Box::new(TomBytes(crate::midi::to_midi(&a.r.events, a.r.bpm, &a.title)))) }
#[no_mangle] pub extern "C" fn tom_bytes_len(b: *const TomBytes) -> usize { unsafe { &*b }.0.len() }
#[no_mangle] pub extern "C" fn tom_bytes_ptr(b: *const TomBytes) -> *const u8 { unsafe { &*b }.0.as_ptr() }
#[no_mangle] pub extern "C" fn tom_bytes_free(b: *mut TomBytes) { if !b.is_null() { drop(unsafe { Box::from_raw(b) }); } }
