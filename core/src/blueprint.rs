//! lib/blueprint.mjs and lib/sounds.mjs's picker: a song is a list of blocks; Auto builds them.
use crate::data::{self, Lv};
use crate::json::J;
use crate::jsmath::{num_to_string, round, to_fixed2};
use crate::rng::{rng, seed_of, Rng, Seed};
use crate::theory::CONTOUR_NAMES;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

pub const FORMS: [&str; 5] = ["AABA", "ABAB", "AAAB", "ABAC", "ABCD"];
pub const DEFAULT_TAIL: f64 = 2.35;

#[derive(Clone, Debug, PartialEq)]
pub enum LayerVal { B(bool), S(String) }
impl LayerVal {
    pub fn truthy(&self) -> bool { match self { LayerVal::B(b) => *b, LayerVal::S(s) => !s.is_empty() } }
}
impl From<&Lv> for LayerVal { fn from(v: &Lv) -> Self { match v { Lv::B(b) => LayerVal::B(*b), Lv::S(s) => LayerVal::S(s.to_string()) } } }
pub type Layers = BTreeMap<String, LayerVal>;
fn layers_of(src: &[(&str, Lv)]) -> Layers { src.iter().map(|(k, v)| (k.to_string(), v.into())).collect() }

#[derive(Clone, Debug, PartialEq)]
pub struct Melody { pub density: f64, pub contour: String, pub form: String, pub syncopation: f64, pub octave: f64, pub range: f64 }

pub fn melody_defaults(kind: &str) -> Melody {
    let (density, contour, form, syncopation) = match kind {
        "chorus" => (0.55, "arch", "AABA", 0.35),
        "verse" => (0.4, "wave", "ABAB", 0.3),
        "break" => (0.35, "fall", "AABA", 0.2),
        _ => (0.5, "arch", "AABA", 0.3),
    };
    Melody { density, contour: contour.into(), form: form.into(), syncopation, octave: 1.0, range: 1.0 }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub id: String, pub kind: String, pub bars: i64, pub layers: Layers, pub melody: Melody, pub seed: Seed, pub locked: bool,
    pub tail: Option<f64>, pub progression: Option<String>, pub sparkle: Option<bool>, pub looped: Option<bool>,
    /// Fields this version does not know, kept so a saved song round-trips.
    pub extra: Vec<(String, J)>,
}

static COUNTER: AtomicU64 = AtomicU64::new(0);
pub fn new_id() -> String { format!("b{:x}", COUNTER.fetch_add(1, Ordering::Relaxed)) }

pub fn block_type(kind: &str) -> Option<&'static data::BlockType> { data::BLOCK_TYPES.iter().find(|t| t.id == kind) }
pub fn style_data(id: &str) -> Option<&'static data::StyleData> { data::STYLES.iter().find(|s| s.id == id) }
pub fn style_ids() -> impl Iterator<Item = &'static str> { data::STYLES.iter().map(|s| s.id) }

/// The ending's seed comes from the song's without drawing from its rng.
pub fn hit_seed(seed: &Seed) -> f64 { (seed_of(&Seed::text(&format!("{}:hit", seed.to_display()))) % 1_000_000) as f64 }

pub fn make_block(kind: &str) -> Block {
    let t = block_type(kind).unwrap_or_else(|| panic!("Unknown block \"{kind}\""));
    Block {
        id: new_id(), kind: kind.into(), bars: t.bars, layers: layers_of(t.layers), melody: melody_defaults(kind), seed: Seed::Num(0.0), locked: false,
        tail: if kind == "hit" { Some(DEFAULT_TAIL) } else { None }, progression: None, sparkle: None, looped: None, extra: vec![],
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Origin { pub tag: Seed, pub length: String, pub style: String, pub key: Option<String>, pub bpm: Option<f64>, pub gen: Option<u32> }

#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    pub version: f64, pub title: String, pub style: String, pub key: String, pub mode: String, pub bpm: f64, pub seed: Seed,
    pub blocks: Vec<Block>, pub sounds: Option<BTreeMap<String, String>>, pub tail: Option<f64>, pub looped: Option<bool>,
    pub origin: Option<Origin>, pub edited: Option<bool>, pub extra: Vec<(String, J)>,
}

impl Song {
    pub fn new(style: &str, seed: Seed, key: Option<&str>, mode: Option<&str>, bpm: Option<f64>, title: String) -> Song {
        let s = style_data(style).unwrap_or_else(|| panic!("Unknown style \"{style}\""));
        Song {
            version: 1.0, title, style: style.into(), key: key.filter(|k| !k.is_empty()).unwrap_or(s.key).into(),
            mode: mode.filter(|m| !m.is_empty()).unwrap_or(s.mode).into(), bpm: bpm.filter(|b| *b != 0.0 && !b.is_nan()).unwrap_or(s.bpm),
            seed, blocks: vec![], sounds: None, tail: None, looped: None, origin: None, edited: None, extra: vec![],
        }
    }
}

pub fn empty_song(style: &str) -> Song { Song::new(style, Seed::Num(1.0), None, None, None, "Untitled".into()) }

fn is_minor_ish(mode: &str) -> bool { mode.contains("minor") || mode.contains("dorian") }
fn progressions_for(mode: &str) -> &'static [&'static str] { if is_minor_ish(mode) { data::PROGRESSIONS_MINOR } else { data::PROGRESSIONS_MAJOR } }

/// The wider chord vocabulary (gen 3), plus the style's own favourites twice.
pub fn rich_progressions_for(mode: &str, style: &str) -> Vec<&'static str> {
    let base = if is_minor_ish(mode) { data::RICH_MINOR } else { data::RICH_MAJOR };
    let own: &[&str] = match style_data(style) {
        Some(s) if is_minor_ish(s.mode) == is_minor_ish(mode) => data::STYLE_PROGRESSIONS.iter().find(|(k, _)| *k == style).map(|(_, v)| *v).unwrap_or(&[]),
        _ => &[],
    };
    let mut out: Vec<&str> = base.to_vec();
    if !own.is_empty() { out.extend_from_slice(own); out.extend_from_slice(own); }
    out
}

/// Re-roll one block's creative choices. `rich`: the wider chord vocabulary.
pub fn auto_block(block: &Block, r: &mut Rng, song_mode: &str, song_style: &str, rich: bool) -> Block {
    if block.locked || block.kind == "hit" { return block.clone(); }
    let mode = if song_mode.is_empty() { style_data(song_style).unwrap().mode } else { song_mode };
    let mut b = block.clone();
    b.seed = Seed::Num(r.int(0, 999_999) as f64);
    b.progression = if rich {
        if r.chance(0.85) { let l = rich_progressions_for(mode, song_style); Some(r.pick(&l).to_string()) } else { None }
    } else if r.chance(0.6) { Some(r.pick(progressions_for(mode)).to_string()) } else { None };
    b.melody.density = to_fixed2(r.float(0.3, 0.75));
    b.melody.syncopation = to_fixed2(r.float(0.1, 0.55));
    let contours: Vec<&str> = CONTOUR_NAMES.iter().copied().filter(|c| *c != "flat").collect();
    b.melody.contour = r.pick(&contours).to_string();
    b.melody.form = r.pick(&FORMS[..4]).to_string();
    b
}

fn template(length: &str) -> &'static [&'static str] {
    match length { "short" => data::TEMPLATE_SHORT, "loop" => data::TEMPLATE_LOOP, _ => data::TEMPLATE_FULL }
}

fn song_title(style: &str, seed: &Seed) -> String { format!("{} #{}", style_data(style).unwrap().name, seed.to_display()) }

pub struct AutoOpts<'a> { pub style: &'a str, pub seed: Seed, pub length: &'a str, pub key: Option<&'a str>, pub mode: Option<&'a str>, pub bpm: Option<f64>, pub variety: bool, pub rich: bool }
impl<'a> AutoOpts<'a> {
    pub fn new(style: &'a str, seed: Seed) -> Self { AutoOpts { style, seed, length: "full", key: None, mode: None, bpm: None, variety: false, rich: false } }
}

/// A whole song from scratch. `variety` is the gen 2 arranger, `rich` gen 3; neither is the original.
pub fn auto_song(o: &AutoOpts) -> Song {
    if o.variety || o.rich { return varied_song(o); }
    let mut r = rng(o.seed.clone());
    let mut song = Song::new(o.style, o.seed.clone(), o.key, o.mode, o.bpm, song_title(o.style, &o.seed));
    let chorus_shape = auto_block(&make_block("chorus"), &mut r, &song.mode, &song.style, false);
    let tpl = template(o.length);
    let first = tpl.iter().position(|t| *t == "chorus");
    let last = tpl.iter().rposition(|t| *t == "chorus");
    for (i, kind) in tpl.iter().enumerate() {
        let mut b = if *kind == "chorus" { let mut c = chorus_shape.clone(); c.id = new_id(); c } else { auto_block(&make_block(kind), &mut r, &song.mode, &song.style, false) };
        let is_last_chorus = *kind == "chorus" && first != last && Some(i) == last;
        if is_last_chorus { b.layers.insert("octaves".into(), LayerVal::B(true)); }
        if *kind == "break" && b.layers.get("bells").map_or(false, |v| v.truthy()) {
            b.seed = chorus_shape.seed.clone(); b.melody = chorus_shape.melody.clone(); b.progression = chorus_shape.progression.clone();
        }
        if *kind == "hit" { b.seed = Seed::Num(hit_seed(&o.seed)); }
        song.blocks.push(b);
    }
    song
}

fn set_layers(l: &mut Layers, pairs: Vec<(&str, LayerVal)>) { for (k, v) in pairs { l.insert(k.to_string(), v); } }
fn bl(b: bool) -> LayerVal { LayerVal::B(b) }
fn st(s: &str) -> LayerVal { LayerVal::S(s.into()) }

/// gen 2 and 3: the varied arranger.
fn varied_song(o: &AutoOpts) -> Song {
    let (style, seed, rich) = (o.style, &o.seed, o.rich);
    let mut r = rng(seed.clone());
    let mut v = rng(format!("{}:variety", seed.to_display()));
    let mut song = Song::new(style, seed.clone(), o.key, o.mode, o.bpm, song_title(style, seed));
    let forms = match o.length { "short" => data::VARIED_SHORT, "loop" => data::VARIED_LOOP, _ => data::VARIED_FULL };
    let form = *v.pick(forms);
    let bars_intro = *v.pick(&[4i64, 8, 8]);
    let bars_verse = *v.pick(&[8i64, 16, 16]);
    let bars_chorus = *v.pick(&[8i64, 16, 16]);
    let bars_build = *v.pick(&[2i64, 4, 4]);
    let bars_break = *v.pick(&[4i64, 8, 8]);
    let bars_outro = *v.pick(&[4i64, 8]);
    let bars_of = |kind: &str| match kind { "intro" => bars_intro, "verse" => bars_verse, "chorus" => bars_chorus, "build" => bars_build, "break" => bars_break, _ => bars_outro };

    let mut chorus_b = make_block("chorus"); chorus_b.bars = bars_chorus;
    let chorus = auto_block(&chorus_b, &mut r, &song.mode, &song.style, rich);
    let mut verse_b = make_block("verse"); verse_b.bars = bars_verse;
    let mut verse = auto_block(&verse_b, &mut r, &song.mode, &song.style, rich);
    let mut chorus = chorus;
    if verse.progression.is_some() && verse.progression == chorus.progression {
        let pool: Vec<&str> = if rich { rich_progressions_for(&song.mode, style) } else { progressions_for(&song.mode).to_vec() };
        let filtered: Vec<&str> = pool.into_iter().filter(|p| Some(p.to_string()) != chorus.progression).collect();
        verse.progression = Some(v.pick(&filtered).to_string());
    }
    if rich { song.sounds = pick_sounds(style, &mut rng(format!("{}:sounds", seed.to_display()))); }
    let verse_sings = v.chance(0.4);
    let arp = v.chance(0.7);
    let counter = !verse_sings && v.chance(0.6);
    let drums = *v.pick(&["full", "full", "half"]);
    set_layers(&mut verse.layers, vec![("arp", bl(arp)), ("counter", bl(counter)), ("lead", bl(verse_sings)), ("drums", st(drums))]);
    if verse_sings { verse.melody.octave = 0.0; verse.melody.density = verse.melody.density.min(0.45); }
    let carp = v.chance(0.8);
    let ccounter = v.chance(0.3);
    set_layers(&mut chorus.layers, vec![("arp", bl(carp)), ("counter", bl(ccounter))]);
    let break_layers = *v.weighted(&data::BREAKS.iter().map(|(l, w)| (l, *w)).collect::<Vec<_>>());

    let n_chorus = form.iter().filter(|t| **t == "chorus").count();
    let (mut choruses, mut verses) = (0, 0);
    for kind in form {
        let mut b: Block;
        match *kind {
            "chorus" => {
                choruses += 1;
                b = chorus.clone(); b.id = new_id();
                if choruses > 1 { let cur = b.layers.get("counter").map_or(false, |x| x.truthy()); let nv = cur || v.chance(0.5); b.layers.insert("counter".into(), bl(nv)); }
                if choruses == n_chorus && n_chorus > 1 { b.layers.insert("octaves".into(), bl(true)); }
            }
            "verse" => {
                verses += 1;
                b = verse.clone(); b.id = new_id();
                if verses > 1 { let lead = b.layers.get("lead").map_or(false, |x| x.truthy()); set_layers(&mut b.layers, vec![("arp", bl(true)), ("counter", bl(!lead))]); }
            }
            "hit" => {
                b = make_block("hit"); b.seed = Seed::Num(hit_seed(seed)); b.sparkle = Some(v.chance(if rich { 0.3 } else { 0.4 }));
            }
            _ => {
                let mut mb = make_block(kind); mb.bars = bars_of(kind);
                b = auto_block(&mb, &mut r, &song.mode, &song.style, rich);
                if *kind == "break" {
                    let mut l = layers_of(data::NO_LAYERS);
                    for (k, val) in break_layers { l.insert(k.to_string(), val.into()); }
                    b.layers = l;
                    if b.layers.get("bells").map_or(false, |x| x.truthy()) { b.seed = chorus.seed.clone(); b.melody = chorus.melody.clone(); b.progression = chorus.progression.clone(); }
                }
                if *kind == "intro" {
                    let d = *v.pick(&["none", "none", "light"]);
                    let a = v.chance(0.75);
                    set_layers(&mut b.layers, vec![("drums", st(d)), ("arp", bl(a)), ("pad", bl(true))]);
                }
            }
        }
        song.blocks.push(b);
    }
    song
}

/// Pick a song's sounds: each slot keeps the style's own voice about a third of the time.
pub fn pick_sounds(style: &str, r: &mut Rng) -> Option<BTreeMap<String, String>> {
    let p = data::PALETTES.iter().find(|p| p.style == style)?;
    let mut out = BTreeMap::new();
    for slot in data::SLOTS {
        let list = match slot { "lead" => p.lead, "counter" => p.counter, _ => p.bells };
        if !list.is_empty() && !r.chance(0.35) { out.insert(slot.to_string(), r.pick(list).to_string()); }
    }
    if out.is_empty() { None } else { Some(out) }
}

/// Finish a partial song: keep what's there, re-roll unlocked blocks only if `reroll`, append the rest.
/// `hit_seed_value` seeds the new ending (JS draws it at random).
pub fn auto_fill(song: &Song, seed: Seed, reroll: bool, length: &str, rich: bool, hit_seed_value: f64) -> Song {
    let mut r = rng(seed);
    let mut body: Vec<Block> = song.blocks.iter().filter(|b| b.kind != "hit").map(|b| if reroll { auto_block(b, &mut r, &song.mode, &song.style, rich) } else { b.clone() }).collect();
    let tpl: Vec<&str> = template(length).iter().copied().filter(|t| *t != "hit").collect();
    let mut k = 0;
    for b in &body { if let Some(at) = tpl.iter().skip(k).position(|t| *t == b.kind) { k = k + at + 1; } }
    let chorus = body.iter().find(|b| b.kind == "chorus").cloned();
    for kind in &tpl[k.min(tpl.len())..] {
        let nb = match (*kind, &chorus) {
            ("chorus", Some(c)) => { let mut c = c.clone(); c.id = new_id(); c.locked = false; c }
            _ => auto_block(&make_block(kind), &mut r, &song.mode, &song.style, rich),
        };
        body.push(nb);
    }
    if body.last().map(|b| b.kind.as_str()) != Some("outro") { body.push(auto_block(&make_block("outro"), &mut r, &song.mode, &song.style, rich)); }
    let mut hit = make_block("hit"); hit.seed = Seed::Num(hit_seed_value);
    body.push(hit);
    let mut out = song.clone(); out.blocks = body; out
}

/// A short bed that lands a final hit at `hit` seconds and rings out to `length`; tempo solved so the hit is on a bar line.
pub fn jingle(style: &str, seed: Seed, length: f64, hit: f64, key: Option<&str>, mode: Option<&str>, lead: Option<bool>) -> Result<Song, String> {
    let s = style_data(style).ok_or_else(|| format!("Unknown style \"{style}\""))?;
    if !(hit > 0.0) || !(length > 0.0) { return Err("jingle: length and hit must be positive seconds".into()); }
    let bars = (round(hit * s.bpm / 240.0)).max(1.0).min(16.0) as i64;
    let bpm = (60 * bars * 4) as f64 / hit;
    let mut r = rng(seed.clone());
    let tail = (length - hit).max(0.5);
    let mut song = Song::new(style, seed.clone(), key, mode, Some(bpm), format!("{} jingle", s.name));
    let mut g = make_block("chorus"); g.bars = if bars > 1 { bars - 1 } else { 1 };
    let mut groove = auto_block(&g, &mut r, &song.mode, &song.style, false);
    groove.layers = layers_of(&[("pad", Lv::B(true)), ("arp", Lv::B(true)), ("bass", Lv::B(true)), ("drums", Lv::S("full"))]);
    groove.layers.insert("lead".into(), bl(lead.unwrap_or(style != "synthwave")));
    let mut intro = make_block("intro"); intro.bars = 1; intro.seed = Seed::Num(r.int(0, 1_000_000) as f64);
    intro.layers = layers_of(&[("pad", Lv::B(true)), ("arp", Lv::B(true)), ("filter", Lv::S("rise"))]);
    let mut h = make_block("hit"); h.tail = Some(tail); h.seed = Seed::Num(hit_seed(&seed));
    song.tail = Some(tail);
    if bars > 1 { song.blocks.push(intro); }
    song.blocks.push(groove); song.blocks.push(h);
    Ok(song)
}

pub struct MelodySongOpts<'a> {
    pub style: &'a str, pub seed: Seed, pub bars: i64, pub key: Option<&'a str>, pub mode: Option<&'a str>, pub bpm: Option<f64>,
    pub progression: Option<&'a str>, pub density: f64, pub syncopation: f64, pub contour: &'a str, pub form: &'a str,
    pub octave: f64, pub range: f64, pub chords: bool, pub bass: bool, pub drums: &'a str, pub ending: bool, pub sound: Option<&'a str>,
}
impl<'a> MelodySongOpts<'a> {
    pub fn new(style: &'a str, seed: Seed) -> Self {
        MelodySongOpts { style, seed, bars: 8, key: None, mode: None, bpm: None, progression: None, density: 0.5, syncopation: 0.3, contour: "arch", form: "AABA", octave: 1.0, range: 1.0, chords: true, bass: true, drums: "light", ending: true, sound: None }
    }
}

/// One quick melody over a backing loop: the Melody Machine.
pub fn melody_song(o: &MelodySongOpts) -> Song {
    let s = style_data(o.style).unwrap_or_else(|| panic!("Unknown style \"{}\"", o.style));
    let mut block = make_block("chorus");
    block.bars = o.bars; block.seed = o.seed.clone();
    block.progression = o.progression.filter(|p| !p.is_empty()).map(|p| p.to_string());
    block.layers = BTreeMap::from([("pad".into(), bl(o.chords)), ("arp".into(), bl(false)), ("bass".into(), bl(o.bass)), ("drums".into(), st(o.drums)), ("lead".into(), bl(true))]);
    block.melody = Melody { density: o.density, syncopation: o.syncopation, contour: o.contour.into(), form: o.form.into(), octave: o.octave, range: o.range };
    let mut song = Song::new(o.style, o.seed.clone(), o.key, o.mode, o.bpm, format!("{} melody #{}", s.name, o.seed.to_display()));
    if let Some(snd) = o.sound.filter(|x| !x.is_empty()) { song.sounds = Some(BTreeMap::from([("lead".to_string(), snd.to_string())])); }
    song.blocks.push(block);
    if o.ending { let mut h = make_block("hit"); h.tail = Some(2.0); h.seed = Seed::Num(hit_seed(&o.seed)); song.blocks.push(h); }
    song
}

/// The longest song and the most blocks a blueprint may hold: far past what anyone builds, and few enough to render.
pub const MAX_SECONDS: f64 = 1800.0;
pub const MAX_BLOCKS: usize = 1000;

/// Light validation with friendly errors.
pub fn validate(song: &Song) -> Result<(), String> {
    if style_data(&song.style).is_none() { return Err(format!("Unknown style \"{}\"", song.style)); }
    for (i, b) in song.blocks.iter().enumerate() {
        if block_type(&b.kind).is_none() { return Err(format!("Block {}: unknown type \"{}\"", i + 1, b.kind)); }
        if b.kind != "hit" && !(b.bars >= 1 && b.bars <= 64) { return Err(format!("Block {}: bars must be 1–64", i + 1)); }
        if !(b.melody.octave.abs() <= 10.0 && (0.0..=10.0).contains(&b.melody.range)) { return Err(format!("Block {}: the melody's octave or range is out of reach", i + 1)); }
        if b.kind == "hit" && !(b.tail.or(song.tail).unwrap_or(DEFAULT_TAIL) >= 0.0) { return Err(format!("Block {}: the ring-out must be 0 seconds or more", i + 1)); }
    }
    if song.blocks.len() > MAX_BLOCKS { return Err(format!("A song can have up to {MAX_BLOCKS} blocks")); }
    if !(song.bpm >= 0.0 && song.bpm.is_finite()) { return Err("The tempo must be more than 0 bpm".into()); }
    if !(timeline(song).1 <= MAX_SECONDS) { return Err(format!("A song can be up to {} minutes long", MAX_SECONDS / 60.0)); }
    Ok(())
}

/// Seconds each block starts at, and the total length (arrange.timeline).
pub fn timeline(song: &Song) -> (Vec<f64>, f64) {
    let bpm = if song.bpm != 0.0 { song.bpm } else { style_data(&song.style).unwrap().bpm };
    let beat = 60.0 / bpm;
    let mut t = 0.0;
    let starts = song.blocks.iter().map(|b| {
        let s = t;
        t += if b.kind == "hit" { b.tail.or(song.tail).unwrap_or(DEFAULT_TAIL) } else { b.bars as f64 * 4.0 * beat };
        s
    }).collect();
    (starts, t)
}

// ── JSON ─────────────────────────────────────────────────────────────────────────────────────────────────────

fn seed_to_j(s: &Seed) -> J { match s { Seed::Num(n) => J::Num(*n), Seed::Units(_) => J::Str(s.to_display()) } }
fn seed_from_j(j: &J) -> Option<Seed> { match j { J::Num(n) => Some(Seed::Num(*n)), J::Str(s) => Some(Seed::text(s)), _ => None } }

impl Block {
    pub fn to_json(&self) -> J {
        let mut o: Vec<(&str, J)> = vec![
            ("id", J::s(&self.id)), ("type", J::s(&self.kind)), ("bars", J::Num(self.bars as f64)),
            ("layers", J::Obj(self.layers.iter().map(|(k, v)| (k.clone(), match v { LayerVal::B(b) => J::Bool(*b), LayerVal::S(s) => J::s(s) })).collect())),
            ("melody", J::obj(vec![("density", J::Num(self.melody.density)), ("contour", J::s(&self.melody.contour)), ("form", J::s(&self.melody.form)),
                ("syncopation", J::Num(self.melody.syncopation)), ("octave", J::Num(self.melody.octave)), ("range", J::Num(self.melody.range))])),
            ("seed", seed_to_j(&self.seed)), ("locked", J::Bool(self.locked)),
        ];
        if let Some(t) = self.tail { o.push(("tail", J::Num(t))); }
        if let Some(p) = &self.progression { o.push(("progression", J::s(p))); }
        if let Some(s) = self.sparkle { o.push(("sparkle", J::Bool(s))); }
        if let Some(l) = self.looped { o.push(("loop", J::Bool(l))); }
        let mut j = J::obj(o);
        if let J::Obj(m) = &mut j { for (k, v) in &self.extra { m.push((k.clone(), v.clone())); } }
        j
    }
    pub fn from_json(j: &J) -> Result<Block, String> {
        let kind = j.get("type").and_then(J::as_str).ok_or("Block without a type")?.to_string();
        let t = block_type(&kind);
        let defaults = melody_defaults(&kind);
        let mut layers = Layers::new();
        if let Some(J::Obj(m)) = j.get("layers") { for (k, v) in m { layers.insert(k.clone(), match v { J::Bool(b) => LayerVal::B(*b), J::Str(s) => LayerVal::S(s.clone()), J::Null => LayerVal::B(false), _ => LayerVal::B(true) }); } }
        let m = j.get("melody");
        let mf = |k: &str, d: f64| m.and_then(|m| m.get(k)).and_then(J::as_f64).unwrap_or(d);
        let ms = |k: &str, d: &str| m.and_then(|m| m.get(k)).and_then(J::as_str).unwrap_or(d).to_string();
        let known = ["id", "type", "bars", "layers", "melody", "seed", "locked", "tail", "progression", "sparkle", "loop"];
        let extra = if let J::Obj(o) = j { o.iter().filter(|(k, _)| !known.contains(&k.as_str())).cloned().collect() } else { vec![] };
        Ok(Block {
            id: j.get("id").and_then(J::as_str).map(String::from).unwrap_or_else(new_id), kind, bars: j.get("bars").and_then(J::as_f64).map(|b| b as i64).unwrap_or(t.map_or(0, |t| t.bars)),
            layers, melody: Melody { density: mf("density", defaults.density), contour: ms("contour", &defaults.contour), form: ms("form", &defaults.form), syncopation: mf("syncopation", defaults.syncopation), octave: mf("octave", 1.0), range: mf("range", 1.0) },
            seed: j.get("seed").and_then(seed_from_j).unwrap_or(Seed::Num(0.0)), locked: j.get("locked").and_then(J::as_bool).unwrap_or(false),
            tail: j.get("tail").and_then(J::as_f64), progression: j.get("progression").and_then(J::as_str).filter(|s| !s.is_empty()).map(String::from),
            sparkle: j.get("sparkle").and_then(J::as_bool), looped: j.get("loop").and_then(J::as_bool), extra,
        })
    }
}

impl Song {
    pub fn to_json(&self) -> J {
        let mut o: Vec<(&str, J)> = vec![
            ("version", J::Num(self.version)), ("title", J::s(&self.title)), ("style", J::s(&self.style)), ("key", J::s(&self.key)), ("mode", J::s(&self.mode)),
            ("bpm", J::Num(self.bpm)), ("seed", seed_to_j(&self.seed)), ("blocks", J::Arr(self.blocks.iter().map(Block::to_json).collect())),
        ];
        if let Some(s) = &self.sounds { o.push(("sounds", J::Obj(s.iter().map(|(k, v)| (k.clone(), J::s(v))).collect()))); }
        if let Some(t) = self.tail { o.push(("tail", J::Num(t))); }
        if let Some(l) = self.looped { o.push(("loop", J::Bool(l))); }
        if let Some(or) = &self.origin {
            let mut oo: Vec<(&str, J)> = vec![("tag", seed_to_j(&or.tag)), ("length", J::s(&or.length)), ("style", J::s(&or.style))];
            if let Some(k) = &or.key { oo.push(("key", J::s(k))); }
            if let Some(b) = or.bpm { oo.push(("bpm", J::Num(b))); }
            if let Some(g) = or.gen { oo.push(("gen", J::Num(g as f64))); }
            o.push(("origin", J::obj(oo)));
        }
        if let Some(e) = self.edited { o.push(("edited", J::Bool(e))); }
        let mut j = J::obj(o);
        if let J::Obj(m) = &mut j { for (k, v) in &self.extra { m.push((k.clone(), v.clone())); } }
        j
    }
    pub fn from_json(j: &J) -> Result<Song, String> {
        let blocks = j.get("blocks").and_then(J::as_arr).ok_or("Not a Tom blueprint: missing \"blocks\"")?;
        let style = j.get("style").and_then(J::as_str).ok_or("Not a Tom blueprint: missing \"style\"")?;
        let sd = style_data(style).ok_or_else(|| format!("Unknown style \"{style}\""))?;
        let known = ["version", "title", "style", "key", "mode", "bpm", "seed", "blocks", "sounds", "tail", "loop", "origin", "edited"];
        let extra = if let J::Obj(o) = j { o.iter().filter(|(k, _)| !known.contains(&k.as_str())).cloned().collect() } else { vec![] };
        let sounds = if let Some(J::Obj(m)) = j.get("sounds") { let s: BTreeMap<String, String> = m.iter().filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string()))).collect(); if s.is_empty() { None } else { Some(s) } } else { None };
        let origin = j.get("origin").and_then(|o| Some(Origin {
            tag: seed_from_j(o.get("tag")?)?, length: o.get("length").and_then(J::as_str).unwrap_or("full").into(), style: o.get("style").and_then(J::as_str)?.into(),
            key: o.get("key").and_then(J::as_str).map(String::from), bpm: o.get("bpm").and_then(J::as_f64), gen: o.get("gen").and_then(J::as_f64).map(|g| g as u32) }));
        let song = Song {
            version: j.get("version").and_then(J::as_f64).unwrap_or(1.0), title: j.get("title").and_then(J::as_str).unwrap_or("Untitled").into(), style: style.into(),
            key: j.get("key").and_then(J::as_str).filter(|k| !k.is_empty()).unwrap_or(sd.key).into(), mode: j.get("mode").and_then(J::as_str).filter(|k| !k.is_empty()).unwrap_or(sd.mode).into(),
            bpm: j.get("bpm").and_then(J::as_f64).filter(|b| *b != 0.0).unwrap_or(sd.bpm), seed: j.get("seed").and_then(seed_from_j).unwrap_or(Seed::Num(1.0)),
            blocks: blocks.iter().map(Block::from_json).collect::<Result<_, _>>()?, sounds, tail: j.get("tail").and_then(J::as_f64), looped: j.get("loop").and_then(J::as_bool),
            origin, edited: j.get("edited").and_then(J::as_bool), extra,
        };
        validate(&song)?;
        Ok(song)
    }
}

#[allow(dead_code)]
fn _unused(_: &str) -> String { num_to_string(0.0) }
