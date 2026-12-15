//! lib/arrange.mjs: renders a blueprint to stereo audio plus the log of note events (for MIDI and the piano roll).
use crate::blueprint::{block_type, melody_defaults, style_data, timeline, Block, LayerVal, Song, DEFAULT_TAIL};
use crate::data::StyleData;
use crate::dsp::{self, add_into, echo_in_place, highpass, lowpass, master, noise, reverb_channel_in_place, scale, sidechain, Bus, Sig, SR};
use crate::instruments as i;
use crate::jsmath::num_to_string;
use crate::rng::{rng, Rng, Seed};
use crate::sounds::{slot_voice, Voice};
use crate::styles;
use crate::theory::*;
use std::collections::HashMap;

/// One note or drum hit, as logged for MIDI export and the piano roll.
#[derive(Clone, Debug, PartialEq)]
pub struct Event { pub track: String, pub voice: String, pub midi: Option<f64>, pub drum: Option<String>, pub t: f64, pub dur: f64, pub vel: f64, pub open: bool }

/// Options for one drum hit (`ctx.drum(name, t, vel, opts)`).
#[derive(Clone, Debug, Default)]
pub struct Do { pub tone: Option<f64>, pub tail: Option<f64>, pub open: Option<bool>, pub lp: Option<f64>, pub bus: Option<&'static str> }

#[derive(Debug)]
pub struct Rendered { pub l: Sig, pub r: Sig, pub duration: f64, pub bpm: f64, pub events: Vec<Event> }

pub struct Ctx {
    pub beat: f64, pub root: f64, pub swing: f64, pub energy: f64, pub block_bars: i64, pub bar: i64,
    style: &'static StyleData, block_key: String, seed_rng: Rng, drum_rng: Rng, drum_cache: HashMap<String, Sig>,
    main: Bus, pads: Bus, snare: Bus, leads: Bus, pub events: Vec<Event>, kicks: Vec<f64>,
}

impl Ctx {
    pub fn style_id(&self) -> &'static str { self.style.id }
    /// A stream for one purpose in the current block.
    pub fn rng(&self, label: &str) -> Rng { self.seed_rng.fork(&format!("{label}:{}", self.block_key)) }
    fn bus(&mut self, name: &str) -> &mut Bus { match name { "pads" => &mut self.pads, "snare" => &mut self.snare, "leads" => &mut self.leads, _ => &mut self.main } }

    /// Mix a synthesized note and log it. `midi` may be one note or a chord.
    pub fn play(&mut self, track: &str, voice: &str, midi: &[f64], t: f64, sig: Sig, gain: f64, pan: f64, bus: &str) {
        self.bus(bus).add(&sig, t, gain, pan);
        let dur = sig.len() as f64 / SR;
        for m in midi { self.events.push(Event { track: track.into(), voice: voice.into(), midi: Some(*m), drum: None, t, dur, vel: gain.min(1.0), open: false }); }
    }

    /// A drum hit from the per-render sample cache (drums are the same sample every time, like a drum machine).
    pub fn drum(&mut self, name: &str, t: f64, vel: f64, o: Do) {
        let f = |v: Option<f64>| v.map(num_to_string).unwrap_or_default();
        let key = format!("{name}:{}:{}:{}:{}", f(o.tone), f(o.tail), o.open.map(|b| b.to_string()).unwrap_or_default(), f(o.lp));
        if !self.drum_cache.contains_key(&key) {
            let r = &mut self.drum_rng;
            let mut sig = match name {
                "kick" => i::kick(r, 1.0), "snare" => i::snare(r, o.tone.unwrap_or(190.0), 1.0, o.tail.unwrap_or(0.12)), "clap" => i::clap(r, 1.0),
                "hat" => i::hat(r, 1.0, o.open.unwrap_or(false)), "shaker" => i::shaker(r, 1.0), "crash" => i::crash(r, 1.0), "ride" => i::ride(r, 1.0),
                "brush" => i::brush(r, 1.0), "bassdrum" => i::bassdrum(r, 1.0), "tom" => i::tom_drum(r, o.tone.unwrap_or(120.0), 1.0), "rim" => i::rim(r, 1.0),
                _ => panic!("Unknown drum {name}"),
            };
            if let Some(lp) = o.lp { if lp != 0.0 { sig = lowpass(&sig, lp); } }
            self.drum_cache.insert(key.clone(), sig);
        }
        let sig = self.drum_cache.get(&key).unwrap().clone();
        let bus = o.bus.unwrap_or(if name == "snare" { "snare" } else { "main" });
        self.bus(bus).add(&sig, t, vel, 0.0);
        if name == "kick" { self.kicks.push(t); }
        self.events.push(Event { track: "drums".into(), voice: name.into(), midi: None, drum: Some(name.into()), t, dur: 0.1, vel: vel.min(1.0), open: o.open.unwrap_or(false) });
    }
}

fn extra_f64(extra: &[(String, crate::json::J)], k: &str) -> Option<f64> { extra.iter().find(|(n, _)| n == k).and_then(|(_, v)| v.as_f64()) }

pub struct Resolved { pub style: &'static StyleData, pub mode: String, pub scale: &'static [i64], pub root: i64, pub bpm: f64, pub beat: f64 }
pub fn resolve(song: &Song) -> Result<Resolved, String> {
    let style = style_data(&song.style).ok_or_else(|| format!("Unknown style \"{}\"", song.style))?;
    let mode = if song.mode.is_empty() { style.mode.to_string() } else { song.mode.clone() };
    let sc = crate::theory::scale(&mode).ok_or_else(|| format!("Unknown mode \"{mode}\". Try: {}", SCALE_NAMES.join(", ")))?;
    let bpm = if song.bpm != 0.0 { song.bpm } else { style.bpm };
    let key = if song.key.is_empty() { style.key } else { &song.key };
    Ok(Resolved { style, mode, scale: sc, root: parse_key(key)?, bpm, beat: 60.0 / bpm })
}

fn block_spans(style: &StyleData, b: &Block) -> Vec<Span> {
    let find = |k: &str| style.progressions.iter().find(|(n, _)| *n == k).map(|(_, v)| *v);
    let spec = b.progression.clone().filter(|p| !p.is_empty()).or_else(|| find(&b.kind).map(String::from)).or_else(|| find("default").map(String::from)).unwrap_or_else(|| "1-5-6-4".into());
    layout_chords(&parse_progression(&spec).unwrap_or_else(|_| parse_progression("1-5-6-4").unwrap()), b.bars)
}

/// The melody a block will play (also used by the piano roll).
pub fn block_melody(song: &Song, index: usize) -> Result<Vec<MelodyNote>, String> {
    let rs = resolve(song)?;
    let b = &song.blocks[index];
    let spans = block_spans(rs.style, b);
    let m = &b.melody;
    let mut r = rng(format!("{}:{}:melody", song.seed.to_display(), b.seed.to_display()));
    let base = rs.root + (12.0 * m.octave) as i64;
    let reg = (base, base + (12.0 * m.range) as i64 + 4);
    Ok(generate_melody(&mut r, &MelodyOpts { root: base, scale: rs.scale, spans: &spans, bars: b.bars, register: Some(reg), density: m.density, syncopation: m.syncopation, form: &m.form, contour: &m.contour, phrase_bars: 4 }))
}

fn chord_f(root: i64, sc: &[i64], spec: &ChordSpec, sevenths: bool) -> Vec<f64> { chord_of(root, sc, spec, sevenths).into_iter().map(|x| x as f64).collect() }

/// Render a song to stereo PCM and its note events.
pub fn render(song: &Song) -> Result<Rendered, String> {
    let rs = resolve(song)?;
    let (starts, duration) = timeline(song);
    let beat = rs.beat;
    let style = rs.style;
    let root_seed = rng(song.seed.clone());
    let mut ctx = Ctx {
        beat, root: rs.root as f64, swing: style.swing.unwrap_or(0.0) * beat * extra_f64(&song.extra, "swing").unwrap_or(1.0), energy: 0.5, block_bars: 0, bar: 0,
        style, block_key: "0".into(), drum_rng: root_seed.fork("drums"), seed_rng: root_seed, drum_cache: HashMap::new(),
        main: Bus::new(duration), pads: Bus::new(duration), snare: Bus::new(duration), leads: Bus::new(duration), events: vec![], kicks: vec![],
    };
    let snd = song.sounds.clone().unwrap_or_default();
    let lead = slot_voice("lead", snd.get("lead").map(|s| s.as_str())).unwrap_or_else(|| styles::style_voice(style.id, "lead"));
    let counter_v = slot_voice("counter", snd.get("counter").map(|s| s.as_str())).unwrap_or_else(|| styles::style_voice(style.id, "counter"));
    let bells = slot_voice("bells", snd.get("bells").map(|s| s.as_str())).unwrap_or_else(|| styles::style_voice(style.id, "bells"));
    let sevenths = style.sevenths;

    for (bi, b) in song.blocks.iter().enumerate() {
        let t0 = starts[bi];
        ctx.block_key = b.seed.to_display();
        if b.kind == "hit" {
            ending(&mut ctx, &rs, &bells, t0, b.tail.or(song.tail).unwrap_or(DEFAULT_TAIL), b.sparkle != Some(false));
            continue;
        }
        let bt = block_type(&b.kind);
        let mut layers = bt.map(|t| t.layers.iter().map(|(k, v)| (k.to_string(), LayerVal::from(v))).collect::<crate::blueprint::Layers>()).unwrap_or_default();
        for (k, v) in &b.layers { layers.insert(k.clone(), v.clone()); }
        let on = |k: &str| layers.get(k).map_or(false, |v| v.truthy());
        let sval = |k: &str| match layers.get(k) { Some(LayerVal::S(s)) => Some(s.clone()), _ => None };
        let energy = extra_f64(&b.extra, "energy").or(bt.map(|t| t.energy)).unwrap_or(0.5);
        let spans = block_spans(style, b);
        let total = (b.bars * 4) as f64;
        ctx.energy = energy; ctx.block_bars = b.bars;

        let filter = sval("filter");
        for (si, span) in spans.iter().enumerate() {
            let ch = chord_f(rs.root, rs.scale, &span.spec, sevenths);
            let next = spans.get(si + 1).map(|s| chord_f(rs.root, rs.scale, &s.spec, sevenths)).unwrap_or_else(|| ch.clone());
            let (ts, dur) = (t0 + span.start * beat, span.beats * beat);
            let pos = span.start / total;
            let fc = match filter.as_deref() { Some("rise") => Some(500.0 + 1900.0 * pos), Some("fall") => Some(2400.0 - 1800.0 * pos), _ => None };
            if on("pad") { styles::pad(&mut ctx, &ch, ts, dur, fc); }
            if on("arp") { styles::arp(&mut ctx, &ch, ts, span.beats, beat); }
            if on("bass") { styles::bass(&mut ctx, &ch, ts, span.beats, beat, energy, &next); }
        }
        let drums = sval("drums");
        for k in 0..b.bars {
            let tb = t0 + k as f64 * 4.0 * beat;
            ctx.bar = k;
            match drums.as_deref() {
                Some("build") => styles::build_roll(&mut ctx, tb, beat, k, b.bars),
                Some(d) if !d.is_empty() && d != "none" => styles::drums(&mut ctx, tb, beat, d),
                _ => {}
            }
        }
        if on("riser") { let sig = i::riser(&mut ctx.rng("riser"), b.bars as f64 * 4.0 * beat); ctx.main.add(&sig, t0, 1.0, 0.0); }
        if on("crash") { ctx.drum("crash", t0, 0.9, Do::default()); }

        if on("lead") || on("bells") || on("counter") {
            let mel = block_melody(song, bi)?;
            let mut r = ctx.rng("lead");
            for n in &mel {
                let offbeat = style.swing_lead && ((n.beat % 1.0) - 0.5).abs() < 1e-6;
                let t = t0 + n.beat * beat + if offbeat { ctx.swing } else { 0.0 };
                let d = n.beats * beat;
                let midi = n.midi as f64;
                if on("lead") {
                    let sig = (lead.f)(midi, d, &mut r);
                    ctx.play("lead", &lead.name, &[midi], t, sig, lead.gain, 0.0, "leads");
                    if on("octaves") {
                        let s1 = (lead.f)(midi + 12.0, d, &mut r);
                        ctx.play("lead", &lead.name, &[midi + 12.0], t, s1, lead.gain * 0.45, 0.3, "leads");
                        let s2 = (lead.f)(midi - 12.0, d, &mut r);
                        ctx.play("lead", &lead.name, &[midi - 12.0], t, s2, lead.gain * 0.4, -0.3, "leads");
                    }
                }
                if on("bells") { let sig = (bells.f)(midi, d + 0.6, &mut r); ctx.play("bells", &bells.name, &[midi], t, sig, bells.gain, 0.1, "leads"); }
            }
            if on("counter") {
                let mut cr = rng(format!("{}:{}:counter", song.seed.to_display(), b.seed.to_display()));
                let cm = if song.mode.is_empty() { style.mode } else { &song.mode };
                let counter = generate_melody(&mut cr, &MelodyOpts { root: rs.root + 12, scale: crate::theory::scale(cm).unwrap(), spans: &spans, bars: b.bars, register: Some((rs.root + 7, rs.root + 19)), density: 0.2, syncopation: 0.5, form: "ABAB", contour: "wave", phrase_bars: 4 });
                for n in &counter {
                    let (t, d) = (t0 + n.beat * beat, n.beats * beat);
                    let sig = (counter_v.f)(n.midi as f64, d, &mut r);
                    ctx.play("counter", &counter_v.name, &[n.midi as f64], t, sig, counter_v.gain, -0.2, "leads");
                }
            }
        }
    }

    // ── mix ──
    let kicks = ctx.kicks.clone();
    let curve = sidechain(ctx.main.n, &kicks, beat, style.pump.unwrap_or(0.65));
    let pads = std::mem::replace(&mut ctx.pads, Bus::new(0.0));
    ctx.main.mix_in(&pads, Some(&curve), 1.0);
    drop(pads);
    let (sr_size, sr_mix) = style.snare_reverb.unwrap_or((0.5, 0.2));
    let (lr_size, lr_mix) = (0.75, 0.3);
    let mut main = std::mem::replace(&mut ctx.main, Bus::new(0.0));
    let mut snares = std::mem::replace(&mut ctx.snare, Bus::new(0.0));
    let mut leads = std::mem::replace(&mut ctx.leads, Bus::new(0.0));
    // The four channel effects are independent, so they run at once on their own threads (same arithmetic, same audio).
    std::thread::scope(|s| {
        s.spawn(|| reverb_channel_in_place(&mut snares.l, 0, sr_size, 0.4, sr_mix));
        s.spawn(|| reverb_channel_in_place(&mut snares.r, 23, sr_size, 0.4, sr_mix));
        s.spawn(|| { echo_in_place(&mut leads.l, beat * 0.75, 0.35, 0.3); reverb_channel_in_place(&mut leads.l, 0, lr_size, 0.4, lr_mix); });
        s.spawn(|| { echo_in_place(&mut leads.r, beat * 0.75 + 0.012, 0.35, 0.3); reverb_channel_in_place(&mut leads.r, 23, lr_size, 0.4, lr_mix); });
    });
    main.l = add_into(main.l, &snares.l, 1.0); main.r = add_into(main.r, &snares.r, 1.0);
    drop(snares);
    main.l = add_into(main.l, &leads.l, 1.0); main.r = add_into(main.r, &leads.r, 1.0);
    drop(leads);
    if style.crackle {
        let mut cr = rng(format!("{}:crackle", song.seed.to_display()));
        let mut c = vec![0f32; main.n];
        let mut k = 0usize;
        while (k as f64) < main.n as f64 / 441.0 { let idx = cr.int(0, main.n as i64 - 1) as usize; c[idx] = cr.noise() as f32; k += 1; }
        let crackle = add_into(scale(lowpass(&highpass(&c, 1500.0), 6000.0), 0.25), &scale(lowpass(&noise(main.n, &mut cr), 3000.0), 0.004), 1.0);
        main.l = add_into(main.l, &crackle, 1.0); main.r = add_into(main.r, &crackle, 1.0);
    }
    let (h_size, h_mix) = style.hall.unwrap_or((0.7, 0.15));
    std::thread::scope(|s| {
        s.spawn(|| reverb_channel_in_place(&mut main.l, 0, h_size, 0.4, h_mix));
        s.spawn(|| reverb_channel_in_place(&mut main.r, 23, h_size, 0.4, h_mix));
    });
    master(&mut main.l, &mut main.r, 0.02, 0.45f64.min(duration * 0.1), 1.4, 0.89);
    Ok(Rendered { l: main.l, r: main.r, duration, bpm: rs.bpm, events: ctx.events })
}

/// Tonic hit plus (unless the block says `sparkle: false`) a rising bell sparkle: the signature ending.
fn ending(ctx: &mut Ctx, rs: &Resolved, bells: &Voice, t: f64, tail: f64, sparkle: bool) {
    let beat = rs.beat;
    let tonic: Vec<f64> = chord(rs.root, rs.scale, 1, false).into_iter().map(|x| x as f64).collect();
    ctx.drum("kick", t, 0.9, Do::default());
    ctx.drum("crash", t, 1.0, Do::default());
    styles::hit_voice(ctx, &tonic, t, tail);
    let sub = rs.root as f64 - 24.0;
    ctx.play("bass", "subbass", &[sub], t, i::subbass(sub, tail), 0.8, 0.0, "main");
    if sparkle {
        let mut all = tonic.clone(); all.push(tonic[0] + 12.0);
        for (k, m) in all.iter().enumerate() {
            let sig = (bells.f)(m + 12.0, 2.0, &mut ctx.rng("sparkle"));
            ctx.play("bells", &bells.name, &[m + 12.0], t + 0.35 + k as f64 * beat / 2.0, sig, 0.4, 0.3 - k as f64 * 0.2, "leads");
        }
    }
}

#[allow(dead_code)]
fn _keep(_: &Seed, _: &dsp::Sig) { let _ = melody_defaults("verse"); }
