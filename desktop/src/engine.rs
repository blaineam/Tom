//! The typed face of the Rust core, over the same C interface the Swift and Kotlin apps call (`core/include/tom_core.h`).
//! JSON in, JSON out, float PCM out. The core is pure and thread-safe, so any of this may run on a worker thread.
use std::ffi::{c_char, c_void, CStr, CString};
use tom_core::ffi;
use tom_core::json::{parse, J};
use unicode_normalization::UnicodeNormalization;

extern "C" {
    fn malloc(n: usize) -> *mut c_void;
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngineError(pub String);
impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(&self.0) }
}
impl std::error::Error for EngineError {}
pub type Result<T> = std::result::Result<T, EngineError>;
fn fail<T>(m: impl Into<String>) -> Result<T> { Err(EngineError(m.into())) }

/// A song as the engine sees it: the blueprint JSON plus what the screens show.
#[derive(Debug, Clone, PartialEq)]
pub struct Song {
    pub json: String,
    /// "#song:quiet-owl-7&length=short" or "#song=…": the shortest link that rebuilds this exact song.
    pub link: String,
    pub title: String,
    pub style: String,
    pub key: String,
    pub mode: String,
    pub bpm: f64,
}

impl Song {
    fn from_response(o: &J, link_override: Option<String>) -> Result<Song> {
        let (Some(song), Some(link)) = (o.get("song"), link_override.or_else(|| o.get("link").and_then(J::as_str).map(String::from))) else {
            return fail("The engine sent a song without notes.");
        };
        let title = o.get("title").and_then(J::as_str).filter(|t| !t.is_empty()).or_else(|| song.get("title").and_then(J::as_str)).unwrap_or("Untitled").to_string();
        let s = |k: &str| song.get(k).and_then(J::as_str).unwrap_or("").to_string();
        Ok(Song { json: song.to_string(), link, title, style: s("style"), key: s("key"), mode: s("mode"), bpm: song.get("bpm").and_then(J::as_f64).unwrap_or(0.0) })
    }
}

/// The dials of the Melody Machine. Field names match the engine's recipe JSON.
#[derive(Debug, Clone, PartialEq)]
pub struct Recipe {
    pub style: String,
    pub key: String,
    pub mode: String,
    pub bpm: i64,
    pub bars: i64,
    pub density: f64,
    pub syncopation: f64,
    pub contour: String,
    pub form: String,
    pub octave: i64,
    pub progression: String,
    pub chords: bool,
    pub bass: bool,
    pub drums: String,
    pub sound: String,
    pub tag: String,
}

impl Recipe {
    pub fn from_json(j: &J) -> Result<Recipe> {
        let s = |k: &str| j.get(k).and_then(J::as_str).map(String::from);
        let n = |k: &str| j.get(k).and_then(J::as_f64);
        let b = |k: &str| j.get(k).and_then(J::as_bool);
        let (Some(style), Some(tag)) = (s("style"), s("tag")) else { return fail("The engine sent a melody without its dials.") };
        Ok(Recipe {
            style, tag,
            key: s("key").unwrap_or_else(|| "C".into()), mode: s("mode").unwrap_or_else(|| "major".into()),
            bpm: n("bpm").unwrap_or(100.0) as i64, bars: n("bars").unwrap_or(8.0) as i64,
            density: n("density").unwrap_or(0.5), syncopation: n("syncopation").unwrap_or(0.3),
            contour: s("contour").unwrap_or_else(|| "arch".into()), form: s("form").unwrap_or_else(|| "AABA".into()),
            octave: n("octave").unwrap_or(1.0) as i64, progression: s("progression").unwrap_or_default(),
            chords: b("chords").unwrap_or(true), bass: b("bass").unwrap_or(true),
            drums: s("drums").unwrap_or_else(|| "light".into()), sound: s("sound").unwrap_or_default(),
        })
    }
    pub fn to_json(&self) -> J {
        let st = |v: &str| J::Str(v.to_string());
        J::obj(vec![
            ("style", st(&self.style)), ("key", st(&self.key)), ("mode", st(&self.mode)), ("bpm", J::Num(self.bpm as f64)), ("bars", J::Num(self.bars as f64)),
            ("density", J::Num(self.density)), ("syncopation", J::Num(self.syncopation)), ("contour", st(&self.contour)), ("form", st(&self.form)),
            ("octave", J::Num(self.octave as f64)), ("progression", st(&self.progression)), ("chords", J::Bool(self.chords)), ("bass", J::Bool(self.bass)),
            ("drums", st(&self.drums)), ("sound", st(&self.sound)), ("tag", st(&self.tag)),
        ])
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StyleInfo { pub id: String, pub name: String, pub blurb: String, pub key: String, pub mode: String, pub bpm: f64, pub color: String }
#[derive(Debug, Clone, PartialEq)]
pub struct StationInfo { pub id: String, pub name: String }
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Catalog { pub styles: Vec<StyleInfo>, pub stations: Vec<StationInfo> }

/// What a shared link or pasted tag turned out to be.
#[derive(Debug, Clone, PartialEq)]
pub enum Shared {
    Melody(Song, Recipe),
    Song(Song),
    Radio(Option<String>),
}

/// One note the engine placed, for the piano roll.
#[derive(Debug, Clone, PartialEq)]
pub struct NoteEvent { pub track: String, pub midi: Option<f64>, pub drum: Option<String>, pub time: f64, pub duration: f64, pub velocity: f64 }

/// A rendered song: 44.1 kHz stereo audio, the notes behind it, and ready-made WAV and MIDI files for export.
#[derive(Debug, Clone)]
pub struct Rendered {
    pub song: Song,
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub seconds: f64,
    pub bpm: f64,
    pub notes: Vec<NoteEvent>,
    pub wav: Vec<u8>,
    pub midi: Vec<u8>,
}
pub const SAMPLE_RATE: u32 = 44_100;

// ── plumbing ─────────────────────────────────────────────────────────────────────────────────────────────────────────

fn c(s: &str) -> CString { CString::new(s.replace('\0', "")).expect("no NUL left") }

/// Take ownership of a string the core returned.
fn take(p: *mut c_char) -> String {
    if p.is_null() { return String::new(); }
    let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
    ffi::tom_string_free(p);
    s
}
fn object(p: *mut c_char) -> Result<J> {
    let j = parse(&take(p)).map_err(|_| EngineError("The engine sent something unexpected.".into()))?;
    if let Some(e) = j.get("error").and_then(J::as_str) { return fail(e); }
    Ok(j)
}

/// Tags are NFKD-normalised and lower-cased here because the core carries no Unicode tables (the Swift and Kotlin apps
/// ask their OS to do the same). The result is what `tom_*_from_tag` expects.
pub fn normalize_tag(raw: &str) -> String { raw.nfkd().collect::<String>().to_lowercase() }

/// The callback `tom_decode_share` calls: must return a `malloc`ed copy, which the core frees with `free`.
extern "C" fn normalize_cb(raw: *const c_char) -> *mut c_char {
    if raw.is_null() { return std::ptr::null_mut(); }
    let s = normalize_tag(&unsafe { CStr::from_ptr(raw) }.to_string_lossy());
    let bytes = s.as_bytes();
    unsafe {
        let p = malloc(bytes.len() + 1) as *mut u8;
        if p.is_null() { return std::ptr::null_mut(); }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
        *p.add(bytes.len()) = 0;
        p as *mut c_char
    }
}

fn song_of(o: &J, melody_link: bool) -> Result<Song> {
    let ov = if melody_link { o.get("recipe").and_then(|r| r.get("link")).and_then(J::as_str).map(String::from) } else { None };
    Song::from_response(o, ov)
}

pub fn version() -> String { take(ffi::tom_version()) }

/// A pasted link, `#hash` or bare words. `None` for text that is nothing Tom reads (a bare phrase is a tag: see `Model::open`).
pub fn decode(input: &str) -> Result<Option<Shared>> {
    let o = object(ffi::tom_decode_share(c(input).as_ptr(), normalize_cb))?;
    Ok(match o.get("kind").and_then(J::as_str) {
        Some("song") => Some(Shared::Song(song_of(&o, false)?)),
        Some("melody") => Some(Shared::Melody(song_of(&o, true)?, Recipe::from_json(o.get("recipe").unwrap_or(&J::Null))?)),
        Some("radio") => Some(Shared::Radio(o.get("station").and_then(J::as_str).map(String::from))),
        _ => None,
    })
}

/// The Melody Machine's song and dials for a tag.
pub fn melody_from_tag(tag: &str) -> Result<(Song, Recipe)> {
    let o = object(ffi::tom_melody_from_tag(c(&normalize_tag(tag)).as_ptr()))?;
    Ok((song_of(&o, true)?, Recipe::from_json(o.get("recipe").unwrap_or(&J::Null))?))
}
/// The Melody Machine's song for a set of dials.
pub fn melody_song(r: &Recipe) -> Result<Song> { song_of(&object(ffi::tom_melody_song(c(&r.to_json().to_string()).as_ptr()))?, true) }

/// A whole song from a tag, the way a `#song:` link builds it. `gen` 3 is the richest arranger.
pub fn song_from_tag(tag: &str, length: &str, style: Option<&str>, key: Option<&str>, bpm: f64, generation: u32) -> Result<Song> {
    let (st, k) = (style.map(c), key.map(c));
    let o = object(ffi::tom_song_from_tag(
        c(&normalize_tag(tag)).as_ptr(), c(length).as_ptr(),
        st.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()), k.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()), bpm, generation))?;
    song_of(&o, false)
}
pub fn radio_track(station: &str, seed: &str, index: i64, quick_start: bool) -> Result<Song> {
    song_of(&object(ffi::tom_radio_track(c(station).as_ptr(), c(seed).as_ptr(), index, quick_start))?, false)
}
/// A fresh memorable tag ("mellow-gecko-42") from any seed text.
pub fn random_tag(seed: &str) -> String { take(ffi::tom_random_tag(c(seed).as_ptr())) }

pub fn catalog() -> Catalog {
    let Ok(o) = object(ffi::tom_catalog()) else { return Catalog::default() };
    let s = |j: &J, k: &str| j.get(k).and_then(J::as_str).unwrap_or("").to_string();
    let styles = o.get("styles").and_then(J::as_arr).unwrap_or(&[]).iter().filter(|d| d.get("id").is_some() && d.get("name").is_some()).map(|d| StyleInfo {
        id: s(d, "id"), name: s(d, "name"), blurb: s(d, "blurb"), key: if s(d, "key").is_empty() { "C".into() } else { s(d, "key") },
        mode: if s(d, "mode").is_empty() { "major".into() } else { s(d, "mode") }, bpm: d.get("bpm").and_then(J::as_f64).unwrap_or(100.0),
        color: if s(d, "color").is_empty() { "#6fcf97".into() } else { s(d, "color") },
    }).collect();
    let stations = o.get("stations").and_then(J::as_arr).unwrap_or(&[]).iter().map(|d| StationInfo { id: s(d, "id"), name: s(d, "name") }).collect();
    Catalog { styles, stations }
}

/// Render a song to audio. Takes a fraction of a second to a few seconds: call it off the UI thread.
pub fn render(song: &Song) -> Result<Rendered> {
    let mut err: *mut c_char = std::ptr::null_mut();
    let a = ffi::tom_render(c(&song.json).as_ptr(), &mut err);
    finish(a, err, song)
}

/// Tom Plus export: the song fitted to exactly `seconds` (the engine solves the tempo and pads or trims to the sample).
pub fn render_exact(song: &Song, seconds: f64) -> Result<Rendered> {
    let mut err: *mut c_char = std::ptr::null_mut();
    let a = ffi::tom_render_exact(c(&song.json).as_ptr(), seconds, &mut err);
    finish(a, err, song)
}
/// Tom Plus export: one pass of the song that repeats without a seam.
pub fn render_loop(song: &Song) -> Result<Rendered> {
    let mut err: *mut c_char = std::ptr::null_mut();
    let a = ffi::tom_render_loop(c(&song.json).as_ptr(), &mut err);
    finish(a, err, song)
}
fn finish(a: *mut ffi::TomAudio, err: *mut c_char, song: &Song) -> Result<Rendered> {
    if a.is_null() { return fail(if err.is_null() { "The song could not be rendered.".to_string() } else { take(err) }); }
    let out = collect(a, song);
    ffi::tom_audio_free(a);
    out
}

impl Rendered {
    /// Tom Plus export: the same audio as a 24-bit WAV, written by the engine.
    pub fn wav24(&self) -> Vec<u8> { tom_core::export::encode_wav24(&self.left, &self.right, SAMPLE_RATE) }
}

fn collect(a: *mut ffi::TomAudio, song: &Song) -> Result<Rendered> {
    let n = ffi::tom_audio_frames(a);
    let (l, r) = (ffi::tom_audio_left(a), ffi::tom_audio_right(a));
    let (left, right) = if n == 0 || l.is_null() || r.is_null() { (vec![], vec![]) } else { unsafe { (std::slice::from_raw_parts(l, n).to_vec(), std::slice::from_raw_parts(r, n).to_vec()) } };
    let events = parse(&take(ffi::tom_audio_events(a))).ok();
    let notes = events.as_ref().and_then(J::as_arr).unwrap_or(&[]).iter().filter_map(|e| {
        Some(NoteEvent {
            track: e.get("track")?.as_str()?.to_string(), midi: e.get("midi").and_then(J::as_f64), drum: e.get("drum").and_then(J::as_str).map(String::from),
            time: e.get("t")?.as_f64()?, duration: e.get("dur")?.as_f64()?, velocity: e.get("vel").and_then(J::as_f64).unwrap_or(0.8),
        })
    }).collect();
    let bytes = |b: *mut ffi::TomBytes| -> Vec<u8> {
        if b.is_null() { return vec![]; }
        let v = unsafe { std::slice::from_raw_parts(ffi::tom_bytes_ptr(b), ffi::tom_bytes_len(b)) }.to_vec();
        ffi::tom_bytes_free(b);
        v
    };
    let (wav, midi) = (bytes(ffi::tom_audio_wav(a)), bytes(ffi::tom_audio_midi(a)));
    Ok(Rendered { song: song.clone(), left, right, seconds: ffi::tom_audio_seconds(a), bpm: ffi::tom_audio_bpm(a), notes, wav, midi })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_the_core_version() { assert!(!version().is_empty()); }

    #[test]
    fn normalising_a_tag_matches_what_swift_and_kotlin_do() {
        assert_eq!(normalize_tag("Café-Owl"), "cafe\u{301}-owl");
        assert_eq!(normalize_tag("QUIET Owl"), "quiet owl");
        assert_eq!(normalize_tag("ﬁsh"), "fish"); // compatibility mapping (K)
    }

    #[test]
    fn the_catalog_lists_thirteen_styles_and_the_stations() {
        let c = catalog();
        assert_eq!(c.styles.len(), 13);
        assert!(c.styles.iter().any(|s| s.id == "lofi" && s.name == "Lo-fi"));
        assert!(c.stations.iter().any(|s| s.id == "mix"));
        assert!(c.stations.len() >= 14);
    }

    #[test]
    fn a_tag_makes_the_same_melody_every_time() {
        let (a, ra) = melody_from_tag("sunset-drive").unwrap();
        let (b, rb) = melody_from_tag("Sunset-Drive").unwrap();
        // Block ids come from a counter, so two builds differ only there: everything that matters is the same.
        assert_eq!((&a.link, &a.title, &a.key, &a.mode, a.bpm), (&b.link, &b.title, &b.key, &b.mode, b.bpm));
        assert_eq!(ra, rb);
        assert!(a.link.starts_with("#sunset-drive"), "{}", a.link);
        // The recipe round-trips through the engine unchanged.
        let again = melody_song(&ra).unwrap();
        assert_eq!((&again.link, &again.title), (&a.link, &a.title));
        assert_eq!(render(&again).unwrap().left, render(&a).unwrap().left, "same tag, same audio");
    }

    #[test]
    fn decode_reads_tags_songs_and_stations_like_the_other_apps() {
        match decode("#song:quiet-owl-7&length=short").unwrap() { Some(Shared::Song(s)) => assert!(s.link.starts_with("#song:quiet-owl-7")), o => panic!("{o:?}") }
        match decode("https://wemiller.com/tools/tom/app/#sunset-drive&bpm=96").unwrap() { Some(Shared::Melody(s, r)) => { assert_eq!(r.bpm, 96); assert!(s.link.contains("bpm=96")); } o => panic!("{o:?}") }
        assert!(matches!(decode("#radio:jazz").unwrap(), Some(Shared::Radio(Some(ref s))) if s == "jazz"));
        assert!(matches!(decode("radio").unwrap(), Some(Shared::Radio(None))));
    }

    #[test]
    fn a_song_from_a_tag_renders_to_stereo_audio_with_notes_wav_and_midi() {
        let s = song_from_tag("quiet-owl-7", "short", Some("jazz"), None, 0.0, 3).unwrap();
        assert_eq!(s.style, "jazz");
        let r = render(&s).unwrap();
        assert!(r.seconds > 20.0 && r.seconds < 200.0, "{}", r.seconds);
        assert_eq!(r.left.len(), r.right.len());
        assert!(r.left.len() as f64 / SAMPLE_RATE as f64 > r.seconds - 1.0);
        assert!(r.left.iter().any(|v| v.abs() > 0.01), "silent");
        assert!(!r.notes.is_empty());
        assert_eq!(&r.wav[0..4], b"RIFF");
        assert_eq!(&r.midi[0..4], b"MThd");
    }

    #[test]
    fn radio_tracks_are_deterministic_per_seed_and_differ_between_seeds() {
        let a = radio_track("lofi", "seed-a", 0, true).unwrap();
        let b = radio_track("lofi", "seed-a", 0, true).unwrap();
        let c = radio_track("lofi", "seed-b", 0, true).unwrap();
        assert_eq!((&a.link, &a.title), (&b.link, &b.title));
        assert_ne!(a.link, c.link);
        assert!(radio_track("nope", "x", 0, false).is_err());
    }

    #[test]
    fn engine_errors_come_back_as_text_not_crashes() {
        assert!(song_from_tag("x", "full", Some("not-a-style"), None, 0.0, 3).unwrap_err().0.contains("Unknown style"));
        let bad = Song { json: "{\"nope\":1}".into(), link: "#x".into(), title: "x".into(), style: "".into(), key: "".into(), mode: "".into(), bpm: 0.0 };
        assert!(render(&bad).is_err());
    }

    #[test]
    fn random_tags_are_words() {
        let t = random_tag("a");
        assert!(t.len() > 3 && t.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'), "{t}");
        assert_eq!(t, random_tag("a"));
    }
}
