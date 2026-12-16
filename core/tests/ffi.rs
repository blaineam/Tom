//! The C interface, called the way Swift and Kotlin call it.
use std::ffi::{c_char, CStr, CString};
use tom_core::ffi::*;

extern "C" fn nfkd(raw: *const c_char) -> *mut c_char {
    use unicode_normalization::UnicodeNormalization;
    let s = unsafe { CStr::from_ptr(raw) }.to_str().unwrap().nfkd().collect::<String>().to_lowercase();
    // `strdup` is `_strdup` on MSVC, so build the malloc'd copy by hand (the core frees it with `free`).
    extern "C" { fn malloc(n: usize) -> *mut std::ffi::c_void; }
    let b = s.as_bytes();
    unsafe {
        let p = malloc(b.len() + 1) as *mut u8;
        std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
        *p.add(b.len()) = 0;
        p as *mut c_char
    }
}
fn take(p: *mut c_char) -> String { let s = unsafe { CStr::from_ptr(p) }.to_str().unwrap().to_string(); tom_string_free(p); s }
fn c(s: &str) -> CString { CString::new(s).unwrap() }

#[test]
fn a_link_decodes_renders_and_exports() {
    let r = take(tom_decode_share(c("#song:quiet-owl-7&length=short&gen=2").as_ptr(), nfkd));
    let j = tom_core::json::parse(&r).unwrap();
    assert_eq!(j.get("kind").unwrap().as_str(), Some("song"));
    assert_eq!(j.get("link").unwrap().as_str(), Some("#song:quiet-owl-7&length=short&gen=2"));
    let song = j.get("song").unwrap().to_string();
    let mut e: *mut c_char = std::ptr::null_mut();
    let a = tom_render(c(&song).as_ptr(), &mut e);
    assert!(!a.is_null());
    assert!(tom_audio_frames(a) > 44100 * 10 && tom_audio_seconds(a) > 10.0);
    let wav = tom_audio_wav(a); assert_eq!(unsafe { std::slice::from_raw_parts(tom_bytes_ptr(wav), 4) }, b"RIFF"); tom_bytes_free(wav);
    let mid = tom_audio_midi(a); assert_eq!(unsafe { std::slice::from_raw_parts(tom_bytes_ptr(mid), 4) }, b"MThd"); tom_bytes_free(mid);
    let ev = take(tom_audio_events(a)); assert!(ev.starts_with("[{"));
    tom_audio_free(a);
}

#[test]
fn melody_radio_and_errors() {
    let m = take(tom_melody_from_tag(c("sunset-drive").as_ptr()));
    assert!(m.contains("\"recipe\"") && m.contains("\"link\":\"#sunset-drive\""), "{m}");
    let r = take(tom_radio_track(c("mix").as_ptr(), c("abc").as_ptr(), 0, true));
    assert!(r.contains("\"song\""), "{r}");
    assert!(take(tom_radio_track(c("nope").as_ptr(), c("abc").as_ptr(), 0, false)).contains("error"));
    assert!(take(tom_decode_share(c("#song:x&style=bogus").as_ptr(), nfkd)).contains("Unknown style"));
    let mut e: *mut c_char = std::ptr::null_mut();
    assert!(tom_render(c("{bad").as_ptr(), &mut e).is_null()); assert!(!e.is_null()); tom_string_free(e);
    assert!(take(tom_catalog()).contains("synthwave"));
    assert!(take(tom_random_tag(c("s").as_ptr())).matches('-').count() == 2);
}

#[test]
fn a_recipe_makes_a_melody_song_and_renders_quickly() {
    let m = take(tom_melody_from_tag(c("sunset-drive").as_ptr()));
    let j = tom_core::json::parse(&m).unwrap();
    let recipe = j.get("recipe").unwrap().to_string();
    let r2 = take(tom_melody_song(c(&recipe).as_ptr()));
    let j2 = tom_core::json::parse(&r2).unwrap();
    let strip = |x: String| { let mut o = String::new(); let mut it = x.split("\"id\":\""); o.push_str(it.next().unwrap()); for p in it { o.push_str(&p[p.find('"').unwrap()..]); } o };
    assert_eq!(strip(j2.get("song").unwrap().to_string()), strip(j.get("song").unwrap().to_string()));
    let t = std::time::Instant::now();
    let mut e: *mut c_char = std::ptr::null_mut();
    let a = tom_render(c(&j.get("song").unwrap().to_string()).as_ptr(), &mut e);
    eprintln!("melody render {:?} for {:.1}s of audio", t.elapsed(), tom_audio_seconds(a));
    tom_audio_free(a);
}

#[test]
fn composer_calls_edit_blocks_and_finish_songs() {
    let b = tom_core::json::parse(&take(tom_make_block(c("verse").as_ptr()))).unwrap();
    let block = b.get("block").unwrap().to_string();
    assert!(block.contains("\"type\":\"verse\""));
    let song = tom_core::json::parse(&take(tom_song_from_tag(c("composer-test").as_ptr(), c("short").as_ptr(), std::ptr::null(), std::ptr::null(), 0.0, 3))).unwrap().get("song").unwrap().to_string();
    let rolled = take(tom_auto_block(c(&song).as_ptr(), c(&block).as_ptr(), c("seed-1").as_ptr(), true));
    assert!(rolled.contains("\"block\"") && !rolled.contains("error"), "{rolled}");
    // a song cut down to one block is finished again
    let mut j = tom_core::json::parse(&song).unwrap();
    if let tom_core::json::J::Obj(m) = &mut j { for (k, v) in m.iter_mut() { if k == "blocks" { if let tom_core::json::J::Arr(a) = v { a.truncate(2); } } } }
    let filled = take(tom_auto_fill(c(&j.to_string()).as_ptr(), c("fill").as_ptr(), false, c("short").as_ptr(), true));
    let fj = tom_core::json::parse(&filled).unwrap();
    let n = fj.get("song").unwrap().get("blocks").unwrap().as_arr().unwrap().len();
    assert!(n > 3, "{n}");
    assert!(take(tom_validate(c(&fj.get("song").unwrap().to_string()).as_ptr())).contains("\"starts\""));
    assert!(take(tom_block_types()).contains("chorus"));
    assert!(take(tom_make_block(c("nope").as_ptr())).contains("error"));
}
