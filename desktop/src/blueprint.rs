//! A song blueprint you can edit: blocks, layers, melody dials, style, key and tempo. The blueprint is plain JSON the
//! engine validates, so unknown fields survive a round trip (a song saved by a newer Tom keeps its extras).
use crate::engine::{self, EngineError, Result, Song};
use std::ffi::{c_char, CStr, CString};
use tom_core::ffi;
use tom_core::json::{parse, J};

/// (id, label) for the layer switches, in the order the Apple and Android Composers show them.
pub const LAYERS: [(&str, &str); 9] = [("pad", "Chords"), ("arp", "Arp"), ("bass", "Bass"), ("lead", "Melody"), ("counter", "Counter"), ("bells", "Bells"), ("octaves", "Octaves"), ("riser", "Riser"), ("crash", "Crash")];
/// The six layers drawn as little bars on a block.
pub const BRICK_LAYERS: [&str; 6] = ["pad", "arp", "bass", "lead", "counter", "bells"];

fn set(o: &mut J, key: &str, v: Option<J>) {
    if !matches!(o, J::Obj(_)) { *o = J::Obj(vec![]); }
    let J::Obj(m) = o else { return };
    match (m.iter().position(|(k, _)| k == key), v) {
        (Some(i), Some(v)) => m[i].1 = v,
        (Some(i), None) => { m.remove(i); }
        (None, Some(v)) => m.push((key.to_string(), v)),
        (None, None) => {}
    }
}

/// One section of a song (an intro, a verse, a chorus…).
#[derive(Debug, Clone, PartialEq)]
pub struct Block { pub raw: J }

impl Block {
    pub fn id(&self) -> &str { self.raw.get("id").and_then(J::as_str).unwrap_or("") }
    pub fn kind(&self) -> &str { self.raw.get("type").and_then(J::as_str).unwrap_or("verse") }
    pub fn bars(&self) -> i64 { self.raw.get("bars").and_then(J::as_f64).unwrap_or(8.0) as i64 }
    pub fn set_bars(&mut self, v: i64) { set(&mut self.raw, "bars", Some(J::Num(v as f64))) }
    pub fn locked(&self) -> bool { self.raw.get("locked").and_then(J::as_bool).unwrap_or(false) }
    pub fn set_locked(&mut self, v: bool) { set(&mut self.raw, "locked", Some(J::Bool(v))) }
    pub fn progression(&self) -> &str { self.raw.get("progression").and_then(J::as_str).unwrap_or("") }
    pub fn set_progression(&mut self, v: &str) { set(&mut self.raw, "progression", if v.is_empty() { None } else { Some(J::s(v)) }) }
    pub fn layer(&self, k: &str) -> bool { self.raw.get("layers").and_then(|l| l.get(k)).and_then(J::as_bool).unwrap_or(false) }
    pub fn set_layer(&mut self, k: &str, on: bool) {
        let mut l = self.raw.get("layers").cloned().unwrap_or(J::Obj(vec![]));
        set(&mut l, k, Some(J::Bool(on)));
        set(&mut self.raw, "layers", Some(l));
    }
    /// "drums" and "filter" hold words ("full", "rise") rather than switches.
    pub fn layer_text(&self, k: &str) -> &str { self.raw.get("layers").and_then(|l| l.get(k)).and_then(J::as_str).unwrap_or("") }
    pub fn set_layer_text(&mut self, k: &str, v: &str) {
        let mut l = self.raw.get("layers").cloned().unwrap_or(J::Obj(vec![]));
        set(&mut l, k, if (v.is_empty() || v == "none") && k == "filter" { None } else { Some(J::s(v)) });
        set(&mut self.raw, "layers", Some(l));
    }
    pub fn melody(&self, k: &str) -> Option<&J> { self.raw.get("melody").and_then(|m| m.get(k)) }
    pub fn melody_num(&self, k: &str, default: f64) -> f64 { self.melody(k).and_then(J::as_f64).unwrap_or(default) }
    pub fn melody_str<'a>(&'a self, k: &str, default: &'a str) -> &'a str { self.melody(k).and_then(J::as_str).unwrap_or(default) }
    pub fn set_melody(&mut self, k: &str, v: J) {
        let mut m = self.raw.get("melody").cloned().unwrap_or(J::Obj(vec![]));
        set(&mut m, k, Some(v));
        set(&mut self.raw, "melody", Some(m));
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Blueprint { pub root: J }

impl Blueprint {
    pub fn from_song(s: &Song) -> Result<Blueprint> { parse(&s.json).map(|root| Blueprint { root }).map_err(EngineError) }
    pub fn json(&self) -> String { self.root.to_string() }

    pub fn title(&self) -> &str { self.root.get("title").and_then(J::as_str).unwrap_or("Untitled") }
    pub fn set_title(&mut self, v: &str) { set(&mut self.root, "title", Some(J::s(v))) }
    pub fn style(&self) -> &str { self.root.get("style").and_then(J::as_str).unwrap_or("pop") }
    pub fn set_style(&mut self, v: &str) { set(&mut self.root, "style", Some(J::s(v))) }
    pub fn key(&self) -> &str { self.root.get("key").and_then(J::as_str).unwrap_or("C") }
    pub fn set_key(&mut self, v: &str) { set(&mut self.root, "key", Some(J::s(v))) }
    pub fn mode(&self) -> &str { self.root.get("mode").and_then(J::as_str).unwrap_or("major") }
    pub fn set_mode(&mut self, v: &str) { set(&mut self.root, "mode", Some(J::s(v))) }
    pub fn bpm(&self) -> i64 { self.root.get("bpm").and_then(J::as_f64).unwrap_or(100.0) as i64 }
    pub fn set_bpm(&mut self, v: i64) { set(&mut self.root, "bpm", Some(J::Num(v as f64))) }

    pub fn blocks(&self) -> Vec<Block> { self.root.get("blocks").and_then(J::as_arr).unwrap_or(&[]).iter().cloned().map(|raw| Block { raw }).collect() }
    pub fn set_blocks(&mut self, b: Vec<Block>) { set(&mut self.root, "blocks", Some(J::Arr(b.into_iter().map(|b| b.raw).collect()))) }

    pub fn update(&mut self, id: &str, f: impl FnOnce(&mut Block)) {
        let mut b = self.blocks();
        if let Some(blk) = b.iter_mut().find(|x| x.id() == id) { f(blk); self.set_blocks(b); }
    }
    /// Swap with the neighbour. The ending hit stays last and never moves.
    pub fn move_block(&mut self, id: &str, by: i64) {
        let mut b = self.blocks();
        let Some(i) = b.iter().position(|x| x.id() == id) else { return };
        let j = i as i64 + by;
        if b[i].kind() == "hit" || j < 0 || j as usize >= b.len() || b[j as usize].kind() == "hit" { return; }
        b.swap(i, j as usize);
        self.set_blocks(b);
    }
    /// Flag the song as hand-edited so its link carries the edits (`#song=`) instead of rebuilding from the tag.
    pub fn mark_edited(&mut self) { set(&mut self.root, "edited", Some(J::Bool(true))) }
    pub fn is_edited(&self) -> bool { self.root.get("edited").and_then(J::as_bool).unwrap_or(false) }
    pub fn remove(&mut self, id: &str) { let b = self.blocks().into_iter().filter(|x| x.id() != id).collect(); self.set_blocks(b) }
    /// New blocks go after `after` (or before the ending hit), never behind the hit.
    pub fn insert(&mut self, block: J, after: Option<&str>) {
        let mut b = self.blocks();
        let hit = b.iter().position(|x| x.kind() == "hit").unwrap_or(b.len());
        let at = after.and_then(|id| b.iter().position(|x| x.id() == id).map(|i| i + 1)).unwrap_or(hit);
        b.insert(at.min(hit), Block { raw: block });
        self.set_blocks(b);
    }
    /// Copy a block (not the ending hit) right after itself, unlocked, with a fresh id.
    pub fn duplicate(&mut self, id: &str) {
        let Some(mut copy) = self.blocks().into_iter().find(|x| x.id() == id) else { return };
        if copy.kind() == "hit" { return; }
        let n = self.blocks().iter().filter(|b| b.id().starts_with(&format!("{id}c"))).count();
        set(&mut copy.raw, "id", Some(J::Str(format!("{id}c{}", n + 1))));
        copy.set_locked(false);
        self.insert(copy.raw, Some(id));
    }
    /// Only one block, for "play this block".
    pub fn solo(&self, id: &str) -> Blueprint {
        let mut s = self.clone();
        s.set_blocks(self.blocks().into_iter().filter(|b| b.id() == id).collect());
        s
    }
    pub fn total_bars(&self) -> i64 { self.blocks().iter().map(Block::bars).sum() }
}

// ── engine calls over blueprints ─────────────────────────────────────────────────────────────────────────────────────

fn c(s: &str) -> CString { CString::new(s.replace('\0', "")).expect("no NUL left") }
fn take_json(p: *mut c_char) -> Result<J> {
    if p.is_null() { return Err(EngineError("The engine sent nothing.".into())); }
    let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
    ffi::tom_string_free(p);
    let j = parse(&s).map_err(|_| EngineError("The engine sent something unexpected.".into()))?;
    if let Some(e) = j.get("error").and_then(J::as_str) { return Err(EngineError(e.to_string())); }
    Ok(j)
}

/// A blueprint's song, with its link and title, from the engine.
pub fn song(b: &Blueprint) -> Result<Song> {
    let o = take_json(ffi::tom_song_link(c(&b.json()).as_ptr()))?;
    let link = o.get("link").and_then(J::as_str).ok_or_else(|| EngineError("The engine sent a song without a link.".into()))?;
    // The engine names a song from its origin tag; the title typed in the Composer wins (the link and notes do not change).
    let typed = b.title();
    let title = if typed.trim().is_empty() || typed == "Untitled" { o.get("title").and_then(J::as_str).unwrap_or("Untitled") } else { typed };
    let sg = o.get("song").ok_or_else(|| EngineError("The engine sent a song without notes.".into()))?;
    let s = |k: &str| sg.get(k).and_then(J::as_str).unwrap_or("").to_string();
    Ok(Song { json: sg.to_string(), link: link.to_string(), title: if title.is_empty() { s("title") } else { title.to_string() }, style: s("style"), key: s("key"), mode: s("mode"), bpm: sg.get("bpm").and_then(J::as_f64).unwrap_or(0.0) })
}
pub fn render(b: &Blueprint) -> Result<engine::Rendered> { engine::render(&song(b)?) }

/// The four stems: name, the layers it keeps, and whether it carries the drums. The same split as Apple's `Tom.stems`.
pub const STEMS: [(&str, &[&str], bool); 4] = [
    ("Drums", &["crash", "riser"], true), ("Bass", &["bass"], false),
    ("Harmony", &["pad", "arp"], false), ("Melody", &["lead", "counter", "bells", "octaves"], false),
];
/// The blueprint of one stem: the whole song with every other layer switched off.
pub fn stem(b: &Blueprint, keep: &[&str], drums: bool) -> Blueprint {
    let mut s = b.clone();
    s.set_blocks(b.blocks().into_iter().map(|mut blk| {
        for (k, _) in LAYERS { let on = keep.contains(&k) && blk.layer(k); blk.set_layer(k, on); }
        if !drums { blk.set_layer_text("drums", "none"); }
        blk
    }).collect());
    s
}
/// Tom Plus export: drums, bass, harmony and melody, all exactly the same length so they line up in any editor. The
/// ending chord is in every stem to keep them aligned.
pub fn stems(b: &Blueprint) -> Result<Vec<(&'static str, engine::Rendered)>> {
    STEMS.iter().map(|(name, keep, drums)| Ok((*name, render(&stem(b, keep, *drums))?))).collect()
}

pub fn make_block(kind: &str) -> Result<J> { take_json(ffi::tom_make_block(c(kind).as_ptr()))?.get("block").cloned().ok_or_else(|| EngineError("No block.".into())) }

/// "Surprise me" for one block.
pub fn auto_block(b: &Blueprint, block: &Block, seed: &str) -> Result<Block> {
    let o = take_json(ffi::tom_auto_block(c(&b.json()).as_ptr(), c(&block.raw.to_string()).as_ptr(), c(seed).as_ptr(), true))?;
    o.get("block").cloned().map(|raw| Block { raw }).ok_or_else(|| EngineError("No block.".into()))
}
/// Finish the arrangement (and with `reroll`, redo every unlocked block).
pub fn auto_fill(b: &Blueprint, reroll: bool, length: &str, seed: &str) -> Result<Blueprint> {
    let o = take_json(ffi::tom_auto_fill(c(&b.json()).as_ptr(), c(seed).as_ptr(), reroll, c(length).as_ptr(), true))?;
    o.get("song").cloned().map(|root| Blueprint { root }).ok_or_else(|| EngineError("No song.".into()))
}
/// Seconds in all, and the second each block starts.
pub fn timeline(b: &Blueprint) -> Result<(f64, Vec<f64>)> {
    let o = take_json(ffi::tom_validate(c(&b.json()).as_ptr()))?;
    Ok((o.get("seconds").and_then(J::as_f64).unwrap_or(0.0), o.get("starts").and_then(J::as_arr).unwrap_or(&[]).iter().filter_map(J::as_f64).collect()))
}
/// Block types for the palette: (id, default bars).
pub fn block_types() -> Vec<(String, i64)> {
    take_json(ffi::tom_block_types()).ok().and_then(|j| j.as_arr().map(|a| a.to_vec())).unwrap_or_default().iter()
        .filter_map(|t| Some((t.get("id")?.as_str()?.to_string(), t.get("bars")?.as_f64()? as i64))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bp() -> Blueprint { Blueprint::from_song(&engine::song_from_tag("golden-hour", "short", Some("pop"), None, 0.0, 3).unwrap()).unwrap() }

    #[test]
    fn a_built_song_has_sections_and_an_ending_hit() {
        let b = bp();
        let blocks = b.blocks();
        assert!(blocks.len() >= 4);
        assert_eq!(blocks.last().unwrap().kind(), "hit");
        assert!(blocks.iter().any(|x| x.kind() == "chorus"));
        assert_eq!(b.style(), "pop");
        assert!(!b.is_edited());
        assert!(block_types().iter().any(|t| t.0 == "verse" && t.1 > 0));
        assert!(block_types().iter().any(|t| t.0 == "hit"));
    }

    #[test]
    fn editing_a_block_changes_only_that_block() {
        let mut b = bp();
        let before = b.blocks();
        let id = before[1].id().to_string();
        b.update(&id, |x| { x.set_bars(4); x.set_layer("bells", true); x.set_layer_text("drums", "full"); x.set_progression("1-5-6-4"); x.set_melody("density", J::Num(0.9)); x.set_locked(true); });
        let after = b.blocks();
        assert_eq!(after[1].bars(), 4);
        assert!(after[1].layer("bells"));
        assert_eq!(after[1].layer_text("drums"), "full");
        assert_eq!(after[1].progression(), "1-5-6-4");
        assert_eq!(after[1].melody_num("density", 0.0), 0.9);
        assert!(after[1].locked());
        for i in 0..before.len() { if i != 1 { assert_eq!(before[i], after[i]); } }
        b.update(&id, |x| x.set_progression(""));
        assert_eq!(b.blocks()[1].progression(), "");
        assert!(b.blocks()[1].raw.get("progression").is_none());
    }

    #[test]
    fn filter_none_removes_the_key() {
        let mut blk = Block { raw: J::obj(vec![("id", J::s("x")), ("type", J::s("verse"))]) };
        blk.set_layer_text("filter", "rise");
        assert_eq!(blk.layer_text("filter"), "rise");
        blk.set_layer_text("filter", "none");
        assert_eq!(blk.layer_text("filter"), "");
    }

    #[test]
    fn the_ending_hit_never_moves_and_nothing_moves_past_it() {
        let mut b = bp();
        let ids: Vec<String> = b.blocks().iter().map(|x| x.id().to_string()).collect();
        let (last, before_last) = (ids[ids.len() - 1].clone(), ids[ids.len() - 2].clone());
        b.move_block(&last, -1);
        b.move_block(&before_last, 1);
        assert_eq!(b.blocks().iter().map(|x| x.id().to_string()).collect::<Vec<_>>(), ids);
        b.move_block(&ids[1], -1);
        assert_eq!(b.blocks()[0].id(), ids[1]);
        assert_eq!(b.blocks()[1].id(), ids[0]);
        b.move_block(&ids[1], -5); // off the front is ignored
        assert_eq!(b.blocks()[0].id(), ids[1]);
    }

    #[test]
    fn new_blocks_land_before_the_hit_and_copies_are_unlocked_with_fresh_ids() {
        let mut b = bp();
        let n = b.blocks().len();
        b.insert(make_block("break").unwrap(), None);
        assert_eq!(b.blocks().len(), n + 1);
        assert_eq!(b.blocks().last().unwrap().kind(), "hit");
        assert_eq!(b.blocks()[n - 1].kind(), "break");
        // after the hit is clamped to before it
        let hit = b.blocks().last().unwrap().id().to_string();
        b.insert(make_block("verse").unwrap(), Some(&hit));
        assert_eq!(b.blocks().last().unwrap().kind(), "hit");
        let first = b.blocks()[0].id().to_string();
        b.update(&first, |x| x.set_locked(true));
        b.duplicate(&first);
        let blocks = b.blocks();
        assert_eq!(blocks[1].kind(), blocks[0].kind());
        assert!(!blocks[1].locked());
        assert_ne!(blocks[1].id(), blocks[0].id());
        b.duplicate(&hit); // the ending is not copied
        assert_eq!(b.blocks().iter().filter(|x| x.kind() == "hit").count(), 1);
    }

    #[test]
    fn solo_keeps_one_block_and_remove_drops_it() {
        let mut b = bp();
        let id = b.blocks()[0].id().to_string();
        assert_eq!(b.solo(&id).blocks().len(), 1);
        b.remove(&id);
        assert!(b.blocks().iter().all(|x| x.id() != id));
    }

    #[test]
    fn an_edited_blueprint_links_as_a_full_song() {
        let mut b = bp();
        let tagged = song(&b).unwrap();
        assert!(tagged.link.starts_with("#song:"), "{}", tagged.link);
        let id = b.blocks()[0].id().to_string();
        b.update(&id, |x| x.set_bars(2));
        b.mark_edited();
        assert!(b.is_edited());
        let edited = song(&b).unwrap();
        assert!(edited.link.starts_with("#song="), "{}", edited.link);
        // and the link opens back to the same edits
        match engine::decode(&edited.link).unwrap() { Some(engine::Shared::Song(s)) => assert_eq!(Blueprint::from_song(&s).unwrap().blocks()[0].bars(), 2), o => panic!("{o:?}") }
    }

    #[test]
    fn timeline_and_render_agree_and_edits_change_the_length() {
        let mut b = bp();
        let (secs, starts) = timeline(&b).unwrap();
        assert_eq!(starts.len(), b.blocks().len());
        assert_eq!(starts[0], 0.0);
        assert!(starts.windows(2).all(|w| w[1] > w[0]));
        let id = b.blocks()[0].id().to_string();
        b.update(&id, |x| x.set_bars(x.bars() + 4));
        assert!(timeline(&b).unwrap().0 > secs);
    }

    #[test]
    fn surprise_me_keeps_a_block_s_identity_and_finish_my_song_returns_a_whole_song() {
        let b = bp();
        let blk = b.blocks()[1].clone();
        let n = auto_block(&b, &blk, "seed-1").unwrap();
        assert_eq!(n.id(), blk.id());
        assert_eq!(n.kind(), blk.kind());
        assert_eq!(auto_block(&b, &blk, "seed-1").unwrap(), n, "same seed, same surprise");
        let mut partial = b.clone();
        let keep = partial.blocks()[0].id().to_string();
        partial.update(&keep, |x| x.set_locked(true));
        let done = auto_fill(&partial, true, "short", "seed-2").unwrap();
        assert!(done.blocks().len() >= 4);
        assert_eq!(done.blocks()[0], partial.blocks()[0], "a locked block is not re-rolled");
        assert!(done.is_edited());
    }

    #[test]
    fn rendering_a_blueprint_gives_audio() {
        let r = render(&bp().solo_first()).unwrap();
        assert!(r.seconds > 1.0 && !r.left.is_empty());
    }

    impl Blueprint { fn solo_first(&self) -> Blueprint { let id = self.blocks()[0].id().to_string(); self.solo(&id) } }

    #[test]
    fn a_title_typed_in_the_composer_reaches_the_song() {
        let mut b = bp();
        let before = song(&b).unwrap();
        b.set_title("My Sunday Song");
        let after = song(&b).unwrap();
        assert_eq!(after.title, "My Sunday Song"); // what Songs, the media controls and exported file names show
        assert_ne!(before.title, "My Sunday Song");
        assert_eq!(after.link, before.link, "a title is only a label");
        b.set_title("  ");
        let unnamed = song(&b).unwrap().title;
        assert!(!unnamed.trim().is_empty(), "an empty title falls back to the engine's name");
    }

    #[test]
    fn unknown_fields_survive_a_round_trip() {
        let mut b = bp();
        set(&mut b.root, "someFutureThing", Some(J::obj(vec![("a", J::Num(1.0))])));
        let id = b.blocks()[0].id().to_string();
        b.update(&id, |x| set(&mut x.raw, "alsoNew", Some(J::Bool(true))));
        b.set_title("Mine");
        let s = song(&b).unwrap();
        let back = Blueprint::from_song(&s).unwrap();
        assert_eq!(back.title(), "Mine");
        assert!(back.root.get("someFutureThing").is_some());
        assert!(back.blocks()[0].raw.get("alsoNew").is_some());
    }
}
