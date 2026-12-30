//! The app's brain: what each screen shows and what its buttons do, with no window and no sound card in sight. Rendering
//! a song takes a fraction of a second to a few seconds, so every render runs on a worker thread and reports back as a
//! message; the UI calls [`Model::poll`] once per frame to apply them. A newer request always beats an older one (each
//! lane has a generation number, and a stale result is thrown away), which is what makes dragging a slider safe.
//!
//! This mirrors `AppModel.swift` on Apple and the Android view-model, screen for screen.
use crate::blueprint::{self, Blueprint, Block};
use crate::engine::{self, Catalog, EngineError, Recipe, Rendered, Shared, Song, StationInfo, StyleInfo};
use crate::licence::Manager;
use crate::links;
use crate::mixer::{self, StemMix};
use crate::plus::{Extra, Plus};
use crate::radio::Radio;
use crate::store::{self, Library};
use crate::theme::{self, Rgb};
use crate::transport::Transport;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tom_core::json::J;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab { Melody, Composer, Radio, Songs }

pub const KEYS: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
pub const MODES: [&str; 6] = ["major", "minor", "dorian", "mixolydian", "pentatonic", "minor-pentatonic"];

type Repaint = Arc<dyn Fn() + Send + Sync>;

enum Msg {
    Melody { gen: u64, autoplay: bool, result: Result<Rendered, EngineError> },
    Opened { gen: u64, result: Result<Rendered, EngineError> },
    Radio { epoch: u64, index: i64, prefetch: bool, result: Result<Rendered, EngineError> },
    Replay { epoch: u64, result: Result<Rendered, EngineError> },
    Compose { gen: u64, autoplay: bool, result: Result<(Rendered, Vec<f64>), EngineError> },
    Block { gen: u64, result: Result<Rendered, EngineError> },
    Extra { gen: u64, extra: Extra, result: Result<Vec<PathBuf>, String> },
    Stems { gen: u64, result: Result<Vec<(&'static str, Rendered)>, EngineError> },
    Mixed { gen: u64, audio: Option<(Vec<f32>, Vec<f32>)> },
}

/// The open live mixer: the four stems and where their faders are.
pub struct Mixer { pub stems: Arc<Vec<(&'static str, Rendered)>>, pub mix: StemMix }

pub struct Model {
    pub dir: PathBuf,
    pub catalog: Catalog,
    pub block_types: Vec<(String, i64)>,
    pub plus: Plus,
    /// The licence behind `plus`, in a build that sells it.
    pub licence: Option<Manager>,
    pub transport: Arc<Transport>,
    pub library: Library,
    pub radio: Radio,

    pub tab: Tab,
    /// Which screen owns the transport right now, so the right screen shows the controls and the mini player knows where to go back to.
    pub source: Tab,
    pub subtitle: String,
    /// A short message for the Songs screen (errors from building or opening).
    pub message: Option<String>,

    // Melody Machine
    pub recipe: Recipe,
    pub melody: Option<Arc<Rendered>>,
    pub melody_error: Option<String>,
    pub melody_busy: bool,

    // Songs
    pub opened: Option<Arc<Rendered>>,
    pub building: bool,

    // Composer
    pub blueprint: Option<Blueprint>,
    pub composed: Option<Arc<Rendered>>,
    pub starts: Vec<f64>,
    pub selected_block: Option<String>,
    pub composer_error: Option<String>,
    pub composing: bool,
    playing_solo: bool,
    /// The live mixer (Tom Plus), while it is open.
    pub mixer: Option<Mixer>,
    pub mixer_busy: bool,
    mixer_gen: u64,
    /// A mix is being summed on a worker, and whether a fader moved since it started.
    mixing: bool,
    mix_again: bool,

    // Radio
    pub radio_now: Option<Arc<Rendered>>,
    pub radio_error: Option<String>,
    pub radio_preparing: bool,
    upcoming: HashMap<i64, Arc<Rendered>>,
    requested: Vec<i64>,
    radio_epoch: u64,
    seen_advanced: u64,
    seen_finished: u64,

    /// The song the Export window is about.
    pub exporting: Option<Arc<Rendered>>,
    pub export_status: Option<String>,
    /// The Tom Plus export being prepared, if any.
    pub extra_busy: Option<Extra>,
    extra_gen: u64,
    /// The length picked for "Fit to an exact length", in minutes and seconds.
    pub exact: (i64, i64),
    /// The Tom Plus screen, and the extra that opened it.
    pub plus_open: bool,
    pub plus_highlight: Option<Extra>,

    pub melody_debounce: Duration,
    pub compose_debounce: Duration,
    melody_deadline: Option<Instant>,
    compose_deadline: Option<Instant>,
    melody_gen: AtomicU64,
    compose_gen: AtomicU64,
    open_gen: AtomicU64,
    block_gen: AtomicU64,
    pending: usize,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    repaint: Repaint,
}

static SEED: AtomicU64 = AtomicU64::new(1);
/// Any text that differs every call, for tags and Radio sessions.
pub fn fresh_seed() -> String {
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("{n}-{}-{}", std::process::id(), SEED.fetch_add(1, Relaxed))
}

fn err(e: EngineError) -> String { e.0 }

fn default_recipe() -> Recipe {
    Recipe { style: "pop".into(), key: "C".into(), mode: "major".into(), bpm: 108, bars: 8, density: 0.5, syncopation: 0.3, contour: "arch".into(), form: "AABA".into(), octave: 1,
        progression: String::new(), chords: true, bass: true, drums: "light".into(), sound: String::new(), tag: "sunset-drive".into() }
}

impl Model {
    /// `dir` is where saved songs, history and the last state live. `repaint` wakes the window when a worker finishes.
    pub fn new(dir: &Path, repaint: Repaint) -> Model {
        let (tx, rx) = channel();
        let saved = store::read_json(&dir.join("state.json"));
        let recipe = saved.as_ref().and_then(|s| s.get("recipe")).and_then(|r| Recipe::from_json(r).ok())
            .or_else(|| engine::melody_from_tag(&engine::random_tag(&fresh_seed())).ok().map(|(_, r)| r))
            .unwrap_or_else(default_recipe);
        let blueprint = saved.as_ref().and_then(|s| s.get("blueprint")).map(|b| Blueprint { root: b.clone() }).filter(|b| !b.blocks().is_empty());
        let mut m = Model {
            dir: dir.to_path_buf(), catalog: engine::catalog(), block_types: blueprint::block_types(), plus: Plus::default(), licence: None,
            transport: Arc::new(Transport::new()), library: Library::open(dir), radio: Radio::open(dir),
            tab: Tab::Melody, source: Tab::Melody, subtitle: String::new(), message: None,
            recipe, melody: None, melody_error: None, melody_busy: false, opened: None, building: false,
            blueprint, composed: None, starts: vec![], selected_block: None, composer_error: None, composing: false, playing_solo: false,
            mixer: None, mixer_busy: false, mixer_gen: 0, mixing: false, mix_again: false,
            radio_now: None, radio_error: None, radio_preparing: false, upcoming: HashMap::new(), requested: vec![], radio_epoch: 0, seen_advanced: 0, seen_finished: 0,
            exporting: None, export_status: None, extra_busy: None, extra_gen: 0, exact: (1, 0), plus_open: false, plus_highlight: None,
            melody_debounce: Duration::from_millis(140), compose_debounce: Duration::from_millis(250), melody_deadline: None, compose_deadline: None,
            melody_gen: AtomicU64::new(0), compose_gen: AtomicU64::new(0), open_gen: AtomicU64::new(0), block_gen: AtomicU64::new(0),
            pending: 0, tx, rx, repaint,
        };
        m.render_melody(false);
        if m.blueprint.is_some() { m.render_composer(false); }
        m
    }

    // ── plumbing ────────────────────────────────────────────────────────────────────────────────────────────────────

    fn spawn(&mut self, work: impl FnOnce() -> Msg + Send + 'static) {
        self.pending += 1;
        let (tx, repaint) = (self.tx.clone(), self.repaint.clone());
        let spawned = std::thread::Builder::new().name("tom-render".into()).spawn(move || {
            let _ = tx.send(work());
            repaint();
        });
        if spawned.is_err() { self.pending -= 1; }
    }

    /// Anything still being written?
    pub fn busy(&self) -> bool { self.pending > 0 || self.melody_deadline.is_some() || self.compose_deadline.is_some() }

    /// Apply finished work, fire debounced renders, and follow what the transport did by itself. Call once per frame.
    pub fn poll(&mut self) {
        let now = Instant::now();
        if self.melody_deadline.is_some_and(|d| now >= d) { self.melody_deadline = None; self.render_melody(false); }
        if self.compose_deadline.is_some_and(|d| now >= d) { self.compose_deadline = None; self.render_composer(false); }
        while let Ok(m) = self.rx.try_recv() { self.pending = self.pending.saturating_sub(1); self.apply(m); }
        let (adv, fin) = (self.transport.advanced(), self.transport.finished());
        if adv != self.seen_advanced { self.seen_advanced = adv; self.radio_moved_on(); }
        if fin != self.seen_finished {
            self.seen_finished = fin;
            if self.source == Tab::Radio && self.radio.station.is_some() { self.radio_next(); }
        }
    }

    /// Wait (up to `timeout`) until every worker has reported. For tests and the first-frame QA scene.
    pub fn settle(&mut self, timeout: Duration) -> bool {
        let end = Instant::now() + timeout;
        loop {
            self.poll();
            if !self.busy() { return true; }
            if Instant::now() > end { return false; }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn apply(&mut self, m: Msg) {
        match m {
            Msg::Melody { gen, autoplay, result } => {
                if gen != self.melody_gen.load(Relaxed) { return; }
                self.melody_busy = false;
                match result {
                    Err(e) => self.melody_error = Some(err(e)),
                    Ok(r) => {
                        let r = Arc::new(r);
                        self.melody_error = None;
                        self.melody = Some(r.clone());
                        self.save_state();
                        if autoplay { self.play_on(Tab::Melody, r, "Melody Machine"); }
                        else if self.source == Tab::Melody && self.transport.current().is_some() { self.transport.replace(r); }
                    }
                }
            }
            Msg::Opened { gen, result } => {
                if gen != self.open_gen.load(Relaxed) { return; }
                self.building = false;
                match result {
                    Err(e) => self.message = Some(err(e)),
                    Ok(r) => { let r = Arc::new(r); self.message = None; self.opened = Some(r.clone()); self.play_on(Tab::Songs, r, "Songs"); }
                }
            }
            Msg::Compose { gen, autoplay, result } => {
                if gen != self.compose_gen.load(Relaxed) { return; }
                self.composing = false;
                match result {
                    Err(e) => self.composer_error = Some(err(e)),
                    Ok((r, starts)) => {
                        let r = Arc::new(r);
                        self.composer_error = None;
                        self.drop_mixer(); // the song changed, so the stems are stale
                        self.composed = Some(r.clone());
                        self.starts = starts;
                        self.save_state();
                        if autoplay { self.play_on(Tab::Composer, r, "Composer"); }
                        else if self.source == Tab::Composer && self.transport.current().is_some() && !self.playing_solo { self.subtitle = "Composer".into(); self.transport.replace(r); }
                    }
                }
            }
            Msg::Block { gen, result } => {
                if gen != self.block_gen.load(Relaxed) { return; }
                match result {
                    Err(e) => self.composer_error = Some(err(e)),
                    Ok(r) => { self.play_on(Tab::Composer, Arc::new(r), "Composer · one block"); self.playing_solo = true; }
                }
            }
            Msg::Extra { gen, extra, result } => {
                if gen != self.extra_gen { return; }
                self.extra_busy = None;
                self.export_status = Some(match result {
                    Ok(files) if files.len() == 1 => format!("Saved {}", files[0].display()),
                    Ok(files) => format!("Saved {} files in {}", files.len(), files.first().and_then(|f| f.parent()).unwrap_or(Path::new("")).display()),
                    Err(e) => format!("{}: {e}", extra.name()),
                });
            }
            Msg::Stems { gen, result } => {
                if gen != self.mixer_gen { return; }
                self.mixer_busy = false;
                match result {
                    Err(e) => self.composer_error = Some(err(e)),
                    Ok(stems) => { let mix = StemMix::new(stems.len()); self.mixer = Some(Mixer { stems: Arc::new(stems), mix }); self.start_mix(); }
                }
            }
            Msg::Mixed { gen, audio } => {
                if gen != self.mixer_gen { return; }
                self.mixing = false;
                if let (Some(_), Some((left, right)), Some(c)) = (&self.mixer, audio, self.composed.clone()) {
                    // The same song (its name, link and notes) with different audio, so saving, sharing and exporting stay about the song itself.
                    let r = Arc::new(Rendered { left, right, ..(*c).clone() });
                    if self.composer_on_air() { self.subtitle = "Composer · mixer".into(); self.transport.replace(r); } else { self.play_on(Tab::Composer, r, "Composer · mixer"); }
                }
                if std::mem::take(&mut self.mix_again) { self.start_mix(); }
            }
            Msg::Radio { epoch, index, prefetch, result } => {
                if epoch != self.radio_epoch { return; }
                self.requested.retain(|i| *i != index);
                match result {
                    Err(e) => if !prefetch { self.radio_preparing = false; self.radio_error = Some(err(e)); },
                    Ok(r) => {
                        let r = Arc::new(r);
                        if prefetch {
                            self.upcoming.insert(index, r.clone());
                            // If this is what plays next and the transport has nothing lined up, line it up.
                            if self.source == Tab::Radio && index == self.radio.index + 1 && !self.transport.has_queued() { self.transport.queue_next(Some(r)); }
                        } else if index == self.radio.index {
                            self.radio_preparing = false;
                            self.radio_start(r);
                        }
                    }
                }
            }
            Msg::Replay { epoch, result } => {
                if epoch != self.radio_epoch { return; }
                match result {
                    Err(e) => { self.radio_preparing = false; self.radio_error = Some(err(e)); }
                    Ok(r) => {
                        let r = Arc::new(r);
                        self.radio_preparing = false;
                        self.radio_now = Some(r.clone());
                        let sub = self.radio.station.as_ref().map(|s| format!("{} Radio", s.name)).unwrap_or_else(|| "Tom".into());
                        self.play_on(Tab::Radio, r, &sub);
                        self.transport.queue_next(None);
                    }
                }
            }
        }
    }

    /// Put a song on the transport and say which screen owns it. The Melody Machine loops; everything else plays once.
    fn play_on(&mut self, source: Tab, r: Arc<Rendered>, subtitle: &str) {
        self.source = source;
        self.subtitle = subtitle.into();
        self.playing_solo = false;
        self.transport.set_looping(source == Tab::Melody);
        self.transport.load(r, true);
    }

    fn style_info(&self, id: &str) -> Option<&StyleInfo> { self.catalog.styles.iter().find(|s| s.id == id) }
    pub fn style_name(&self, id: &str) -> String { self.style_info(id).map(|s| s.name.clone()).unwrap_or_else(|| "Song".into()) }
    /// The colour of a style's dot, with warm hues moved to cool ones.
    pub fn style_color(&self, id: &str) -> Rgb { theme::safe_color(self.style_info(id).map(|s| s.color.as_str()).unwrap_or("#6fcf97")) }

    fn save_state(&self) {
        let mut o = vec![("recipe", self.recipe.to_json())];
        if let Some(b) = &self.blueprint { o.push(("blueprint", b.root.clone())); }
        let _ = store::write_atomic(&self.dir.join("state.json"), &J::obj(o).to_string());
    }

    // ── Melody Machine ──────────────────────────────────────────────────────────────────────────────────────────────

    /// Change a dial. The song re-renders after a short pause (so a drag is one render) and keeps playing.
    pub fn edit_recipe(&mut self, f: impl FnOnce(&mut Recipe)) { f(&mut self.recipe); self.melody_deadline = Some(Instant::now() + self.melody_debounce); }

    pub fn choose_style(&mut self, id: &str) {
        let Some(s) = self.style_info(id).cloned() else { return };
        self.edit_recipe(|r| { r.style = id.into(); r.key = s.key; r.mode = s.mode; r.bpm = s.bpm.round() as i64; r.progression.clear(); r.sound.clear(); });
    }

    pub fn new_melody(&mut self) {
        if let Ok((_, r)) = engine::melody_from_tag(&engine::random_tag(&fresh_seed())) { self.recipe = r; self.render_melody(true); }
    }

    pub fn set_tag(&mut self, text: &str) {
        let t = text.trim();
        if t.is_empty() { return; }
        if let Ok((_, r)) = engine::melody_from_tag(t) { self.recipe = r; self.render_melody(true); }
    }

    /// Dials back to what the seed alone gives.
    pub fn reset_dials(&mut self) {
        if let Ok((_, r)) = engine::melody_from_tag(&self.recipe.tag) { self.recipe = r; self.render_melody(false); }
    }

    pub fn render_melody(&mut self, autoplay: bool) {
        self.melody_deadline = None;
        let gen = self.melody_gen.fetch_add(1, Relaxed) + 1;
        self.melody_busy = true;
        let r = self.recipe.clone();
        self.spawn(move || Msg::Melody { gen, autoplay, result: engine::melody_song(&r).and_then(|s| engine::render(&s)) });
    }

    pub fn play_melody(&mut self) {
        let Some(m) = self.melody.clone() else { return };
        if self.source == Tab::Melody && self.transport.current().is_some_and(|c| c.song.link == m.song.link) { self.transport.toggle(); return; }
        self.play_on(Tab::Melody, m, "Melody Machine");
    }

    // ── links and Songs ─────────────────────────────────────────────────────────────────────────────────────────────

    /// Play a link (a melody, a whole song or a station) from anywhere: paste box, command line, history, protocol handler.
    pub fn open_link(&mut self, raw: &str, edit: bool) {
        let text = links::normalize(raw);
        if text.is_empty() { return; }
        match engine::decode(&text) {
            Ok(Some(Shared::Melody(_, r))) => { self.recipe = r; self.tab = Tab::Melody; self.render_melody(true); }
            Ok(Some(Shared::Song(s))) => if edit { self.edit_song(&s) } else { self.play_song(s) },
            Ok(Some(Shared::Radio(id))) => {
                let id = id.unwrap_or_else(|| "mix".into());
                if let Some(st) = self.catalog.stations.iter().find(|s| s.id == id).cloned() { self.tab = Tab::Radio; self.tune(st); }
                else { self.message = Some(format!("There is no station called \"{id}\".")); }
            }
            // A bare phrase is a tag: it makes a melody.
            Ok(None) => match engine::melody_from_tag(&text) {
                Ok((_, r)) => { self.recipe = r; self.tab = Tab::Melody; self.render_melody(true); }
                Err(e) => self.message = Some(err(e)),
            },
            Err(e) => self.message = Some(err(e)),
        }
    }

    pub fn play_song(&mut self, s: Song) {
        self.building = true;
        let gen = self.open_gen.fetch_add(1, Relaxed) + 1;
        self.spawn(move || Msg::Opened { gen, result: engine::render(&s) });
    }

    /// "Make a song": words (or blank for a surprise), an optional style and a length (`full`, `short`, `loop`).
    pub fn build(&mut self, tag: &str, style: Option<&str>, length: &str) {
        let t = tag.trim();
        let t = if t.is_empty() { engine::random_tag(&fresh_seed()) } else { t.to_string() };
        match engine::song_from_tag(&t, length, style, None, 0.0, 3) { Ok(s) => self.play_song(s), Err(e) => self.message = Some(err(e)) }
    }

    pub fn toggle_saved(&mut self, link: &str, title: &str, style: &str) { self.library.toggle(link, title, style); }

    /// Play or pause whatever the current screen is about (the space bar and the media key).
    pub fn toggle_current(&mut self) {
        match self.tab {
            Tab::Melody => self.play_melody(),
            Tab::Composer => self.play_composer(),
            Tab::Radio | Tab::Songs => {
                if self.transport.current().is_some() && self.source == self.tab { self.transport.toggle(); }
                else if self.tab == Tab::Songs { if let Some(o) = self.opened.clone() { self.play_on(Tab::Songs, o, "Songs"); } }
                else if let Some(st) = self.radio.station.clone() { if self.radio_now.is_none() { self.tune(st); } else { self.transport.toggle(); } }
            }
        }
    }

    // ── Radio ───────────────────────────────────────────────────────────────────────────────────────────────────────

    /// Switch station and start playing. A fresh seed gives different songs each time you tune in.
    pub fn tune(&mut self, st: StationInfo) { self.tune_with_seed(st, &fresh_seed()); }
    /// Like `tune`, with a fixed session seed (the QA scenes use it so screenshots repeat).
    pub fn tune_with_seed(&mut self, st: StationInfo, seed: &str) {
        self.radio.tune(st, seed.to_string());
        self.upcoming.clear();
        self.requested.clear();
        self.radio_epoch += 1;
        self.radio_error = None;
        self.radio_preparing = true;
        self.source = Tab::Radio;
        self.transport.queue_next(None);
        self.request_radio(0, false);
    }
    pub fn radio_next(&mut self) { if self.radio.next().is_some() { self.radio_go(); } }
    pub fn radio_previous(&mut self) { if self.radio.previous().is_some() { self.radio_go(); } }

    fn radio_go(&mut self) {
        self.radio_epoch += 1;
        self.radio_error = None;
        self.source = Tab::Radio;
        self.transport.queue_next(None);
        // Songs prepared for other positions are kept only if they are still ahead.
        let keep = self.radio.index;
        self.upcoming.retain(|i, _| *i >= keep);
        self.requested.clear();
        let i = self.radio.index;
        if let Some(r) = self.upcoming.remove(&i) { self.radio_start(r); } else { self.radio_preparing = true; self.request_radio(i, false); }
    }

    fn request_radio(&mut self, index: i64, prefetch: bool) {
        if self.requested.contains(&index) || self.upcoming.contains_key(&index) { return; }
        let Some(st) = self.radio.station.clone() else { return };
        self.requested.push(index);
        let (epoch, seed) = (self.radio_epoch, self.radio.seed.clone());
        self.spawn(move || Msg::Radio { epoch, index, prefetch, result: engine::radio_track(&st.id, &seed, index, Radio::quick_start(index) && !prefetch).and_then(|s| engine::render(&s)) });
    }

    /// A rendered song is the one on air: play it, remember it, line up the next.
    fn radio_start(&mut self, r: Arc<Rendered>) {
        let name = self.radio.station.as_ref().map(|s| s.name.clone()).unwrap_or_default();
        self.radio_now = Some(r.clone());
        self.radio.remember(&r.song, &name);
        self.play_on(Tab::Radio, r, &format!("{name} Radio"));
        self.prepare_next();
    }
    fn prepare_next(&mut self) {
        let n = self.radio.index + 1;
        match self.upcoming.get(&n).cloned() { Some(r) => self.transport.queue_next(Some(r)), None => self.request_radio(n, true) }
    }
    /// The transport slid into the queued song by itself.
    fn radio_moved_on(&mut self) {
        if self.source != Tab::Radio { return; }
        self.radio.index += 1;
        let i = self.radio.index;
        if let Some(r) = self.upcoming.remove(&i) {
            let name = self.radio.station.as_ref().map(|s| s.name.clone()).unwrap_or_default();
            self.radio_now = Some(r.clone());
            self.radio.remember(&r.song, &name);
            self.subtitle = format!("{name} Radio");
            self.prepare_next();
        }
    }
    /// Play a song from history again, outside the station's flow.
    pub fn radio_replay(&mut self, link: &str) {
        let Ok(Some(shared)) = engine::decode(link) else { return };
        let song = match shared { Shared::Song(s) | Shared::Melody(s, _) => s, Shared::Radio(_) => return };
        self.radio_epoch += 1;
        self.radio_preparing = true;
        self.source = Tab::Radio;
        let epoch = self.radio_epoch;
        self.spawn(move || Msg::Replay { epoch, result: engine::render(&song) });
    }

    // ── Composer ────────────────────────────────────────────────────────────────────────────────────────────────────

    /// Build a brand-new whole song and open it for editing.
    pub fn compose_new(&mut self, style: Option<&str>, length: &str) {
        match engine::song_from_tag(&engine::random_tag(&fresh_seed()), length, style, None, 0.0, 3).and_then(|s| Blueprint::from_song(&s)) {
            Ok(b) => { self.blueprint = Some(b); self.selected_block = None; self.render_composer(true); }
            Err(e) => self.composer_error = Some(err(e)),
        }
    }
    pub fn edit_song(&mut self, s: &Song) {
        if let Ok(b) = Blueprint::from_song(s) { self.blueprint = Some(b); self.selected_block = None; self.tab = Tab::Composer; self.render_composer(false); }
    }
    /// Edit the blueprint. The song is marked hand-edited so its link carries the edits, and re-renders after a short pause.
    pub fn change(&mut self, f: impl FnOnce(&mut Blueprint)) {
        let Some(b) = self.blueprint.as_mut() else { return };
        f(b);
        b.mark_edited();
        self.compose_deadline = Some(Instant::now() + self.compose_debounce);
    }
    pub fn change_block(&mut self, id: &str, f: impl FnOnce(&mut Block)) { self.change(|b| b.update(id, f)); }

    pub fn render_composer(&mut self, autoplay: bool) {
        self.compose_deadline = None;
        let Some(b) = self.blueprint.clone() else { return };
        let gen = self.compose_gen.fetch_add(1, Relaxed) + 1;
        self.composing = true;
        self.spawn(move || Msg::Compose { gen, autoplay, result: blueprint::render(&b).and_then(|r| blueprint::timeline(&b).map(|(_, s)| (r, s))) });
    }

    pub fn play_composer(&mut self) {
        let Some(c) = self.composed.clone() else { return };
        if self.source == Tab::Composer && !self.playing_solo && self.transport.current().is_some_and(|t| t.song.link == c.song.link) { self.transport.toggle(); return; }
        self.play_on(Tab::Composer, c, "Composer");
    }
    pub fn play_block(&mut self, id: &str) {
        let Some(b) = self.blueprint.as_ref().map(|b| b.solo(id)) else { return };
        let gen = self.block_gen.fetch_add(1, Relaxed) + 1;
        self.spawn(move || Msg::Block { gen, result: blueprint::render(&b) });
    }
    /// "Surprise me" for one block.
    pub fn surprise(&mut self, id: &str) {
        let Some(b) = self.blueprint.clone() else { return };
        let Some(blk) = b.blocks().into_iter().find(|x| x.id() == id) else { return };
        let mut unlocked = blk.clone();
        unlocked.set_locked(false);
        match blueprint::auto_block(&b, &unlocked, &fresh_seed()) {
            Ok(mut n) => { n.set_locked(blk.locked()); self.change(|b| b.update(id, |x| *x = n)); }
            Err(e) => self.composer_error = Some(err(e)),
        }
    }
    /// "Finish my song" (and with `reroll`, redo everything unlocked).
    pub fn finish(&mut self, reroll: bool) {
        let Some(b) = self.blueprint.clone() else { return };
        match blueprint::auto_fill(&b, reroll, "full", &fresh_seed()) {
            Ok(n) => { self.blueprint = Some(n); self.render_composer(false); }
            Err(e) => self.composer_error = Some(err(e)),
        }
    }
    pub fn add_block(&mut self, kind: &str) {
        match blueprint::make_block(kind) {
            Ok(nb) => {
                if self.blueprint.is_none() {
                    // "Start from a block": a song with only its ending, then the new block goes in front of that.
                    if let Ok(mut b) = engine::song_from_tag(&engine::random_tag(&fresh_seed()), "short", None, None, 0.0, 3).and_then(|s| Blueprint::from_song(&s)) {
                        b.set_blocks(b.blocks().into_iter().filter(|x| x.kind() == "hit").collect());
                        self.blueprint = Some(b);
                    }
                }
                let id = Block { raw: nb.clone() }.id().to_string();
                let after = self.selected_block.clone();
                self.change(|b| b.insert(nb, after.as_deref()));
                self.selected_block = Some(id);
            }
            Err(e) => self.composer_error = Some(err(e)),
        }
    }
    // ── the live mixer (Tom Plus) ───────────────────────────────────────────────────────────────────────────────────

    /// The whole song (mixed or not) is what is on the transport, rather than another screen's song or a single block.
    fn composer_on_air(&self) -> bool {
        self.source == Tab::Composer && !self.playing_solo && self.transport.current().zip(self.composed.as_ref()).is_some_and(|(a, b)| a.song.link == b.song.link)
    }
    /// Render the stems once, then play the mix. Without Tom Plus this opens the Plus screen instead.
    pub fn open_mixer(&mut self) {
        if !self.allow(Extra::Mixer) || self.mixer_busy || self.mixer.is_some() || self.composed.is_none() { return; }
        let Some(b) = self.blueprint.clone() else { return };
        self.mixer_gen += 1;
        let gen = self.mixer_gen;
        self.mixer_busy = true;
        self.spawn(move || Msg::Stems { gen, result: blueprint::stems(&b) });
    }
    /// Move a fader or press mute or solo; the mix follows while the song plays.
    pub fn change_mix(&mut self, f: impl FnOnce(&mut StemMix)) {
        let Some(m) = self.mixer.as_mut() else { return };
        f(&mut m.mix);
        self.start_mix();
    }
    fn start_mix(&mut self) {
        if self.mixing { self.mix_again = true; return; }
        let Some(m) = &self.mixer else { return };
        let (gen, stems, gains) = (self.mixer_gen, m.stems.clone(), m.mix.gains());
        self.mixing = true;
        self.spawn(move || Msg::Mixed { gen, audio: mixer::mix(stems.iter().map(|s| &s.1), &gains) });
    }
    /// Back to the song as written, from the same spot.
    pub fn close_mixer(&mut self) {
        let was_on_air = self.mixer.is_some() && self.composer_on_air();
        self.drop_mixer();
        if let (true, Some(c)) = (was_on_air, self.composed.clone()) { self.subtitle = "Composer".into(); self.transport.replace(c); }
    }
    fn drop_mixer(&mut self) { self.mixer_gen += 1; self.mixer = None; self.mixer_busy = false; self.mixing = false; self.mix_again = false; }

    pub fn clear_composer(&mut self) {
        self.drop_mixer();
        self.compose_deadline = None;
        self.compose_gen.fetch_add(1, Relaxed);
        self.blueprint = None; self.composed = None; self.starts.clear(); self.selected_block = None; self.composing = false; self.composer_error = None;
        self.save_state();
        if self.source == Tab::Composer { self.transport.unload(); }
    }

    // ── export ──────────────────────────────────────────────────────────────────────────────────────────────────────

    pub fn default_export_path(&self, r: &Rendered, midi: bool) -> PathBuf { store::export_dir().join(store::safe_file_name(&r.song.title, if midi { "mid" } else { "wav" })) }

    /// Write the song's WAV or MIDI to `path`.
    pub fn export_to(&mut self, r: &Rendered, midi: bool, path: &Path) -> Result<(), String> {
        let bytes = if midi { &r.midi } else { &r.wav };
        let res = std::fs::write(path, bytes).map_err(|e| format!("Couldn't save the file: {e}"));
        self.export_status = Some(match &res { Ok(()) => format!("Saved {}", path.display()), Err(e) => e.clone() });
        res
    }

    // ── Tom Plus ────────────────────────────────────────────────────────────────────────────────────────────────────

    /// Sell and honour Tom Plus through the licensing service. Only a build whose release switch is on calls this.
    pub fn sell_plus(&mut self, m: Manager) { m.start(); self.plus = Plus::new(true, Box::new(m.clone())); self.licence = Some(m); }
    /// Open the Tom Plus screen (only in a build that offers it).
    pub fn show_plus(&mut self, about: Option<Extra>) {
        if !self.plus.is_offered() { return; }
        (self.plus_open, self.plus_highlight) = (true, about);
        if let Some(l) = &self.licence { l.show_plans(); }
    }
    /// May this extra run? If not, open the Plus screen on it.
    fn allow(&mut self, extra: Extra) -> bool {
        if self.plus.is_unlocked() { return true; }
        self.show_plus(Some(extra));
        false
    }
    /// The file name an extra's export gets, next to the free ones: "Quiet Owl (1m30s).wav".
    pub fn extra_file_name(&self, r: &Rendered, what: &str) -> String { store::safe_file_name(&r.song.title, "wav").replacen(".wav", &format!(" {what}.wav"), 1) }
    /// The end of that name for each single-file extra.
    pub fn extra_label(&self, extra: Extra) -> String {
        match extra { Extra::ExactLength => format!("({}m{:02}s)", self.exact.0, self.exact.1), Extra::Loop => "loop".into(), Extra::Wav24 => "24-bit".into(), Extra::Stems | Extra::Mixer => String::new() }
    }
    /// Prepare a Tom Plus export on a worker and write it: to the file `to`, or for stems into the folder `to`. Returns
    /// false (and opens the Plus screen) without Tom Plus.
    pub fn export_extra(&mut self, r: &Arc<Rendered>, extra: Extra, to: &Path) -> bool {
        if extra == Extra::Mixer || self.extra_busy.is_some() || !self.allow(extra) { return false; }
        self.extra_gen += 1;
        let (gen, r, to, secs) = (self.extra_gen, r.clone(), to.to_path_buf(), (self.exact.0 * 60 + self.exact.1) as f64);
        let names: Vec<String> = blueprint::STEMS.iter().map(|s| self.extra_file_name(&r, s.0)).collect();
        self.extra_busy = Some(extra);
        self.export_status = None;
        self.spawn(move || Msg::Extra { gen, extra, result: write_extra(&r, extra, secs, &to, &names) });
        true
    }

    pub fn share_url(&self, r: &Rendered) -> String { links::share_url(&r.song.link) }

    /// The song on the transport right now, for the save and share buttons (while the mixer plays: the song itself, not the mix).
    pub fn current(&self) -> Option<Arc<Rendered>> { if self.mixer.is_some() && self.composer_on_air() { self.composed.clone() } else { self.transport.current() } }
}

fn write_extra(r: &Rendered, extra: Extra, secs: f64, to: &Path, stem_names: &[String]) -> Result<Vec<PathBuf>, String> {
    let write = |p: PathBuf, bytes: &[u8]| std::fs::write(&p, bytes).map(|()| p).map_err(|e| format!("couldn't save the file: {e}"));
    match extra {
        Extra::ExactLength => write(to.into(), &engine::render_exact(&r.song, secs).map_err(err)?.wav).map(|p| vec![p]),
        Extra::Loop => write(to.into(), &engine::render_loop(&r.song).map_err(err)?.wav).map(|p| vec![p]),
        Extra::Wav24 => write(to.into(), &r.wav24()).map(|p| vec![p]),
        Extra::Stems => {
            let stems = Blueprint::from_song(&r.song).and_then(|b| blueprint::stems(&b)).map_err(err)?;
            stems.iter().zip(stem_names).map(|((_, s), name)| write(to.join(name), &s.wav)).collect()
        }
        Extra::Mixer => Err("the mixer has no file.".into()),
    }
}
