//! lib/share.mjs, the parts a #tag decides on its own: tag normalisation and the melody recipe.
use crate::blueprint::{auto_song, melody_song, style_data, AutoOpts, MelodySongOpts, Origin, Song};
use crate::data;
use crate::json::J;
use crate::jsmath::{num_to_string, round, to_fixed2};
use crate::rng::{rng, Rng, Seed};
use crate::unicode_ln::LETTER_OR_NUMBER;

pub const KEYS: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
pub const FORMS: [&str; 5] = ["AABA", "ABAB", "AAAB", "ABAC", "ABCD"];
/// Frozen at 0.1.0: bare tags pick from these five only, so shared links keep their song.
pub const TAG_STYLES: [&str; 5] = ["synthwave", "pop", "chip", "lofi", "marimba"];

/// (key, mode, bpm) of a tag style, as in lib/styles.mjs. Replaced by the generated style table in the styles step.
pub fn tag_style(style: &str) -> (&'static str, &'static str, f64) {
    match style {
        "synthwave" => ("A", "minor", 106.67),
        "pop" => ("C", "major", 106.67),
        "chip" => ("C", "major", 142.22),
        "lofi" => ("F", "major", 106.67),
        _ => ("G", "major", 106.67), // marimba
    }
}

fn is_ln(c: u32) -> bool {
    LETTER_OR_NUMBER.binary_search_by(|&(a, b)| if c < a { std::cmp::Ordering::Greater } else if c > b { std::cmp::Ordering::Less } else { std::cmp::Ordering::Equal }).is_ok()
}

/// `tagOf` for text. The caller passes the input already lower-cased and NFKD-normalised
/// (`toLowerCase().normalize('NFKD')`), which Swift (`decomposedStringWithCompatibilityMapping`) and
/// Kotlin (`java.text.Normalizer`) do natively, so the core carries no Unicode composition tables.
pub fn tag_of_normalized(trimmed_lower_nfkd: &str) -> Seed {
    let s = trimmed_lower_nfkd.strip_prefix('#').unwrap_or(trimmed_lower_nfkd);
    if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) { return Seed::Num(s.parse::<f64>().unwrap_or(f64::INFINITY)); }
    let mut out = String::new();
    let mut pending_dash = false;
    for ch in s.chars() {
        if is_ln(ch as u32) { if pending_dash && !out.is_empty() { out.push('-'); } pending_dash = false; out.push(ch); } else { pending_dash = true; }
    }
    // .slice(0, 48) counts UTF-16 units; a cut can land inside a surrogate pair, as in JS.
    let mut units: Vec<u16> = out.encode_utf16().collect();
    units.truncate(48);
    // the slice can leave a trailing '-' only if the cut hits one; JS keeps it too
    if units.is_empty() { return Seed::text("tom"); }
    Seed::Units(units)
}
/// What the caller does before `tag_of_normalized`: JS `trim`, the leading-# strip happens inside, then lower-case.
pub fn prepare_tag_input(raw: &str) -> String {
    raw.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}').to_string()
}

#[derive(Clone, Debug, PartialEq)]
pub struct MelodyRecipe {
    pub style: String, pub key: String, pub mode: String, pub bpm: i64, pub bars: i64,
    pub density: f64, pub syncopation: f64, pub contour: String, pub form: String,
    pub octave: i64, pub progression: String, pub chords: bool, pub bass: bool, pub drums: String, pub sound: String, pub seed: Seed,
}

/// The full melody recipe a tag implies on its own.
pub fn melody_from_tag(tag: &Seed) -> MelodyRecipe {
    let mut label = String::from("tag:");
    label.push_str(&tag.to_display());
    let mut r = rng(label.as_str());
    let style = *r.pick(&TAG_STYLES);
    let (skey, mode, bpm) = tag_style(style);
    let key = if r.chance(0.5) { skey.to_string() } else { r.pick(&KEYS).to_string() };
    let density = to_fixed2(r.float(0.3, 0.7));
    let syncopation = to_fixed2(r.float(0.15, 0.5));
    let contour = *r.pick(&["arch", "rise", "fall", "wave"]);
    let form = *r.pick(&FORMS[..4]);
    MelodyRecipe { style: style.into(), key, mode: mode.into(), bpm: round(bpm) as i64, bars: 8, density, syncopation, contour: contour.into(), form: form.into(), octave: 1, progression: String::new(), chords: true, bass: true, drums: "light".into(), sound: String::new(), seed: tag.clone() }
}

// ── song links ───────────────────────────────────────────────────────────────────────────────────────────

const ADJ_NOUN_JOIN: &str = "-";

/// A memorable random tag like "mellow-gecko-42".
pub fn random_tag(r: &mut Rng) -> Seed {
    let a = *r.pick(data::ADJ);
    let n = *r.pick(data::NOUN);
    let k = r.int(1, 99);
    Seed::text(&format!("{a}{ADJ_NOUN_JOIN}{n}{ADJ_NOUN_JOIN}{k}"))
}

/// The style a bare `#song:tag` link gets.
pub fn song_origin_style(tag: &Seed) -> &'static str { *rng(format!("songtag:{}", tag.to_display())).pick(&TAG_STYLES) }

/// Build the song a "#song:tag..." link describes. gen 2 is the varied arranger, gen 3 adds richer chords and sounds.
pub fn song_from_tag(tag: &Seed, length: &str, style: Option<&str>, key: Option<&str>, bpm: Option<f64>, gen: u32) -> Song {
    let st = style.map(|s| s.to_string()).unwrap_or_else(|| song_origin_style(tag).to_string());
    let g = if gen == 2 || gen == 3 { gen } else { 1 };
    let mut o = AutoOpts::new(&st, tag.clone());
    o.length = length; o.key = key; o.bpm = bpm; o.variety = g >= 2; o.rich = g >= 3;
    let mut song = auto_song(&o);
    song.origin = Some(Origin { tag: tag.clone(), length: length.into(), style: st, key: key.map(String::from), bpm, gen: if g >= 2 { Some(g) } else { None } });
    song.edited = Some(false);
    song
}

pub fn encode_uri_component(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) { o.push(b as char); } else { o.push_str(&format!("%{:02X}", b)); }
    }
    o
}
pub fn decode_uri_component(s: &str) -> Result<String, String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()).ok_or("URI malformed")?;
            out.push(h); i += 3;
        } else { out.push(b[i]); i += 1; }
    }
    String::from_utf8(out).map_err(|_| "URI malformed".to_string())
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
pub fn b64url_encode(data: &[u8]) -> String {
    let mut o = String::new();
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..=c.len() { o.push(B64[((n >> (18 - 6 * k)) & 63) as usize] as char); }
    }
    o
}
pub fn b64url_decode(s: &str) -> Result<Vec<u8>, String> {
    let mut acc = 0u32; let mut bits = 0; let mut out = vec![];
    for ch in s.trim_end_matches('=').bytes() {
        let v = match ch { b'A'..=b'Z' => ch - b'A', b'a'..=b'z' => ch - b'a' + 26, b'0'..=b'9' => ch - b'0' + 52, b'-' | b'+' => 62, b'_' | b'/' => 63, _ => return Err("bad base64".into()) } as u32;
        acc = acc << 6 | v; bits += 6;
        if bits >= 8 { bits -= 8; out.push((acc >> bits) as u8); acc &= (1 << bits) - 1; }
    }
    Ok(out)
}

const KEYMAP: [(&str, &str); 15] = [("style", "style"), ("key", "key"), ("mode", "mode"), ("bpm", "bpm"), ("bars", "bars"), ("density", "busy"), ("syncopation", "sync"), ("contour", "shape"), ("form", "form"), ("octave", "reg"), ("progression", "chords"), ("chords", "pad"), ("bass", "bass"), ("drums", "drums"), ("sound", "sound")];

fn recipe_field(p: &MelodyRecipe, k: &str) -> String {
    match k {
        "style" => p.style.clone(), "key" => p.key.clone(), "mode" => p.mode.clone(), "bpm" => p.bpm.to_string(), "bars" => p.bars.to_string(),
        "density" => num_to_string(p.density), "syncopation" => num_to_string(p.syncopation), "contour" => p.contour.clone(), "form" => p.form.clone(),
        "octave" => p.octave.to_string(), "progression" => p.progression.clone(), "chords" => (if p.chords { "1" } else { "0" }).into(),
        "bass" => (if p.bass { "1" } else { "0" }).into(), "drums" => p.drums.clone(), _ => p.sound.clone(),
    }
}

/// Melody params -> "#tag&k=v..." (only the dials that differ from the tag's recipe).
pub fn melody_hash(p: &MelodyRecipe) -> String {
    let base = melody_from_tag(&p.seed);
    let mut parts = vec![encode_uri_component(&p.seed.to_display())];
    for (k, short) in KEYMAP {
        let v = recipe_field(p, k);
        if v == recipe_field(&base, k) { continue; }
        parts.push(format!("{short}={}", encode_uri_component(&v)));
    }
    format!("#{}", parts.join("&"))
}

/// Song -> shortest faithful link. Songs still exactly as Auto built them travel as a tag.
pub fn song_hash(song: &Song) -> String {
    let origin = song.origin.as_ref().filter(|_| !song.edited.unwrap_or(false));
    // An origin naming a style this version doesn't know can't travel as a tag: the song goes in full.
    if let Some((o, s)) = origin.and_then(|o| Some((o, style_data(&o.style)?))) {
        let mut parts = vec![format!("song:{}", encode_uri_component(&o.tag.to_display()))];
        if o.length != "full" { parts.push(format!("length={}", o.length)); }
        if o.style != song_origin_style(&o.tag) { parts.push(format!("style={}", o.style)); }
        if let Some(k) = o.key.as_ref().filter(|k| !k.is_empty() && **k != s.key) { parts.push(format!("key={}", encode_uri_component(k))); }
        if let Some(b) = o.bpm.filter(|b| *b != 0.0 && round(*b) != round(s.bpm)) { parts.push(format!("bpm={}", num_to_string(round(b)))); }
        if let Some(g) = o.gen.filter(|g| *g >= 2) { parts.push(format!("gen={g}")); }
        return format!("#{}", parts.join("&"));
    }
    let mut j = song.to_json();
    if let J::Obj(m) = &mut j { m.retain(|(k, _)| k != "origin" && k != "edited"); }
    format!("#song={}", b64url_encode(j.to_string().as_bytes()))
}

#[derive(Debug, Clone, PartialEq)]
pub enum Share { Melody(MelodyRecipe), Song(Song), Radio(Option<String>) }

/// Decode a hash or full URL. `normalize` lower-cases and NFKD-normalises a tag typed into a link (the app's own
/// links are already plain ASCII, for which the identity is right).
pub fn decode_share(input: &str, normalize: &dyn Fn(&str) -> String) -> Result<Option<Share>, String> {
    let mut h = match input.find('#') { Some(at) => &input[at + 1..], None => input };
    if h.is_empty() { return Ok(None); }
    if let Some(b) = h.strip_prefix("song=") {
        let bytes = b64url_decode(b)?;
        let j = crate::json::parse(&String::from_utf8(bytes).map_err(|_| "bad song link")?)?;
        return Ok(Some(Share::Song(Song::from_json(&j)?)));
    }
    if h == "radio" || h.starts_with("radio:") { let r = h.get(6..).unwrap_or(""); return Ok(Some(Share::Radio(if r.is_empty() { None } else { Some(r.to_string()) }))); }
    let mut it = h.split('&');
    let head = it.next().unwrap_or("");
    let q: Vec<(String, String)> = it.map(|kv| match kv.rfind('=') { _ if kv.find('=').is_none() => (kv.char_indices().next_back().map_or("", |(at, _)| &kv[..at]).to_string(), decode_uri_component(kv).unwrap_or_default()), _ => { let i = kv.find('=').unwrap(); (kv[..i].to_string(), decode_uri_component(&kv[i + 1..]).unwrap_or_default()) } }).collect();
    let get = |k: &str| q.iter().rev().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    h = head;
    let tag_of = |raw: &str| -> Seed { let t = prepare_tag_input(raw); let body = t.strip_prefix('#').unwrap_or(&t); tag_of_normalized(&normalize(&body.to_lowercase())) };
    if let Some(t) = h.strip_prefix("song:") {
        let tag = tag_of(&decode_uri_component(t)?);
        let gen = get("gen").and_then(|g| g.trim().parse::<f64>().ok()).map(|g| g as u32).unwrap_or(1);
        let style = get("style").filter(|s| !s.is_empty());
        if let Some(s) = style { if style_data(s).is_none() { return Err(format!("Unknown style \"{s}\"")); } }
        let bpm = get("bpm").filter(|b| !b.is_empty()).and_then(|b| b.trim().parse::<f64>().ok());
        let length = get("length").filter(|l| !l.is_empty()).unwrap_or("full");
        return Ok(Some(Share::Song(song_from_tag(&tag, length, style, get("key").filter(|k| !k.is_empty()), bpm, gen))));
    }
    let tag = tag_of(&decode_uri_component(h)?);
    let mut p = melody_from_tag(&tag);
    for (short, raw) in &q {
        let Some((k, _)) = KEYMAP.iter().find(|(_, s)| s == short) else { continue };
        match *k {
            "chords" | "bass" => {}
            _ => {}
        }
        match *k {
            "style" => p.style = raw.clone(), "key" => p.key = raw.clone(), "mode" => p.mode = raw.clone(), "contour" => p.contour = raw.clone(),
            "form" => p.form = raw.clone(), "progression" => p.progression = raw.clone(), "drums" => p.drums = raw.clone(), "sound" => p.sound = raw.clone(),
            "bpm" => p.bpm = raw.trim().parse::<f64>().map(|x| x as i64).unwrap_or(0), "bars" => p.bars = raw.trim().parse::<f64>().map(|x| x as i64).unwrap_or(0),
            "density" => p.density = raw.trim().parse().unwrap_or(f64::NAN), "syncopation" => p.syncopation = raw.trim().parse().unwrap_or(f64::NAN),
            "octave" => p.octave = raw.trim().parse::<f64>().map(|x| x as i64).unwrap_or(0),
            _ => {} // chords / bass are set below by their own key names
        }
    }
    // the two booleans are keyed by their link names ("pad" and "bass")
    for (short, raw) in &q { match short.as_str() { "pad" => p.chords = raw == "1", "bass" => p.bass = raw == "1", _ => {} } }
    if style_data(&p.style).is_none() { return Err(format!("Unknown style \"{}\" in link", p.style)); }
    Ok(Some(Share::Melody(p)))
}

/// The Melody Machine's song for a decoded melody link.
pub fn melody_song_for(p: &MelodyRecipe, ending: bool) -> Song {
    let mut o = MelodySongOpts::new(&p.style, p.seed.clone());
    o.bars = p.bars; o.key = Some(&p.key); o.mode = Some(&p.mode); o.bpm = Some(p.bpm as f64); o.density = p.density; o.syncopation = p.syncopation;
    o.contour = &p.contour; o.form = &p.form; o.octave = p.octave as f64; o.progression = Some(&p.progression); o.chords = p.chords; o.bass = p.bass;
    o.drums = &p.drums; o.ending = ending; o.sound = Some(&p.sound);
    melody_song(&o)
}
