//! Melody Machine: the piano roll, the seed, and every dial. Mirrors `MelodyView.swift`.
use super::{piano, widgets::*, UiState};
use crate::model::{Model, Tab, KEYS, MODES};
use crate::theme;
use egui::{RichText, Ui};

const MAJOR_PROGS: [&str; 8] = ["1-5-6-4", "1-6-4-5", "6-4-1-5", "1-4-5-1", "4-5-1-6", "1-4-6-5", "2-5-1-6", "1-3-4-5"];
const MINOR_PROGS: [&str; 7] = ["6-7-1-1", "1-6-3-7", "1-4-6-5", "6-4-1-5", "4-6-7-7", "1-7-6-7", "1-6-7-1"];

pub fn show(ui: &mut Ui, m: &mut Model, s: &mut UiState) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let wide = ui.available_width() > 900.0;
        ui.add_space(4.0);
        if wide {
            ui.columns(2, |cols| { screen(&mut cols[0], m, s); dials(&mut cols[1], m); });
        } else {
            screen(ui, m, s);
            dials(ui, m);
        }
    });
}

fn meta_line(m: &Model) -> String {
    let Some(r) = &m.melody else { return "Writing…".into() };
    format!("{} · {} {} · {} bpm · {}", m.style_name(&m.recipe.style), m.recipe.key, m.recipe.mode.replace('-', " "), m.recipe.bpm, clock(r.seconds))
}

fn screen(ui: &mut Ui, m: &mut Model, s: &mut UiState) {
    let playing = m.source == Tab::Melody && m.transport.is_playing();
    let color = m.style_color(&m.recipe.style);
    card(ui, None, |ui| {
        let pos = (m.source == Tab::Melody && m.transport.current().is_some()).then(|| m.transport.position());
        if let Some(t) = piano::roll(ui, m.melody.as_deref(), pos, color, 190.0) { if m.source == Tab::Melody { m.transport.seek(t); } }
        piano::legend(ui, m.melody.as_deref());
        ui.horizontal(|ui| {
            ui.label(RichText::new(meta_line(m)).monospace().small().color(c(theme::LCD_INK)));
            if m.melody_busy { ui.spinner(); }
        });
        if let Some(e) = m.melody_error.clone() { error_line(ui, &e); }
        ui.horizontal(|ui| {
            if primary_enabled(ui, if playing { "⏸  Pause" } else { "▶  Play" }, m.melody.is_some()) { m.play_melody(); }
            if soft(ui, "🎲  New melody") { m.new_melody(); }
            if soft_enabled(ui, "Share and export…", m.melody.is_some()) { m.exporting = m.melody.clone(); m.export_status = None; }
            if let Some(r) = m.melody.clone() {
                let saved = m.library.contains(&r.song.link);
                if soft(ui, if saved { "♥  Saved" } else { "♡  Save" }) { m.toggle_saved(&r.song.link, &r.song.title, &r.song.style); }
            }
        });
    });
    ui.add_space(8.0);
    card(ui, Some("Seed"), |ui| {
        let resp = lcd_edit(ui, &mut s.seed_text, "a few words", ui.available_width());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Seed"));
        s.seed_focused = resp.has_focus();
        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) { let t = s.seed_text.clone(); m.set_tag(&t); }
        if !s.seed_focused && s.seed_text != m.recipe.tag && !resp.has_focus() { s.seed_text = m.recipe.tag.clone(); }
        note(ui, "The seed is the melody's name: the same words always give the same tune, on every device. Turning the dials keeps the seed, so you shape this melody. Roll the dice for a new one.");
    });
}

fn dials(ui: &mut Ui, m: &mut Model) {
    let r = m.recipe.clone();
    card(ui, Some("Style"), |ui| {
        let opts: Vec<(String, String)> = m.catalog.styles.iter().map(|x| (x.id.clone(), x.name.clone())).collect();
        let colors: Vec<(String, theme::Rgb)> = m.catalog.styles.iter().map(|x| (x.id.clone(), m.style_color(&x.id))).collect();
        if let Some(id) = chips(ui, &opts, &r.style, |id| colors.iter().find(|(i, _)| i == id).map(|(_, c)| *c)) { m.choose_style(&id); }
        if let Some(st) = m.catalog.styles.iter().find(|x| x.id == r.style) { note(ui, &st.blurb); }
    });
    ui.add_space(8.0);
    card(ui, Some("Feel"), |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                note(ui, "Key");
                let keys: Vec<(String, String)> = KEYS.iter().map(|k| (k.to_string(), k.to_string())).collect();
                if let Some(k) = field_menu(ui, "mel-key", &r.key, &keys, &r.key) { m.edit_recipe(|x| x.key = k); }
            });
            ui.vertical(|ui| {
                note(ui, "Mode");
                let modes: Vec<(String, String)> = MODES.iter().map(|k| (k.to_string(), cap(&k.replace('-', " ")))).collect();
                if let Some(k) = field_menu(ui, "mel-mode", &cap(&r.mode.replace('-', " ")), &modes, &r.mode) { m.edit_recipe(|x| x.mode = k); }
            });
        });
        let mut bpm = r.bpm as f64;
        if dial(ui, "Tempo", &format!("{} bpm", r.bpm), &mut bpm, 60.0..=170.0, 1.0) { m.edit_recipe(|x| x.bpm = bpm as i64); }
        let mut d = r.density;
        if dial(ui, "Busy-ness", &format!("{}%", (r.density * 100.0).round() as i64), &mut d, 0.0..=1.0, 0.05) { m.edit_recipe(|x| x.density = d); }
        let mut sy = r.syncopation;
        if dial(ui, "Swing and syncopation", &format!("{}%", (r.syncopation * 100.0).round() as i64), &mut sy, 0.0..=1.0, 0.05) { m.edit_recipe(|x| x.syncopation = sy); }
        label(ui, "Length");
        if let Some(b) = chips(ui, &[(4, "4 bars".to_string()), (8, "8 bars".into()), (16, "16 bars".into())], &r.bars, |_| None) { m.edit_recipe(|x| x.bars = b); }
    });
    ui.add_space(8.0);
    card(ui, Some("Tune"), |ui| {
        label(ui, "Shape");
        let shapes: Vec<(String, String)> = ["arch", "rise", "fall", "wave", "flat"].iter().map(|k| (k.to_string(), cap(k))).collect();
        if let Some(v) = chips(ui, &shapes, &r.contour, |_| None) { m.edit_recipe(|x| x.contour = v); }
        label(ui, "Phrase form");
        let forms: Vec<(String, String)> = ["AABA", "ABAB", "AAAB", "ABAC", "ABCD"].iter().map(|k| (k.to_string(), k.to_string())).collect();
        if let Some(v) = chips(ui, &forms, &r.form, |_| None) { m.edit_recipe(|x| x.form = v); }
        label(ui, "Register");
        if let Some(v) = chips(ui, &[(0, "Low".to_string()), (1, "Mid".into()), (2, "High".into())], &r.octave, |_| None) { m.edit_recipe(|x| x.octave = v); }
        label(ui, "Sound");
        let mut sounds = vec![(String::new(), "Style's own".to_string())];
        for id in crate::sounds::leads(&r.style) { sounds.push((id.to_string(), crate::sounds::name(id).to_string())); }
        let cur = if r.sound.is_empty() { "Style's own".to_string() } else { crate::sounds::name(&r.sound).to_string() };
        if let Some(v) = field_menu(ui, "mel-sound", &cur, &sounds, &r.sound) { m.edit_recipe(|x| x.sound = v); }
    });
    ui.add_space(8.0);
    card(ui, Some("Backing"), |ui| {
        ui.horizontal(|ui| {
            if chip(ui, if r.chords { "✓ Chords" } else { "Chords" }, r.chords, None) { m.edit_recipe(|x| x.chords = !x.chords); }
            if chip(ui, if r.bass { "✓ Bass" } else { "Bass" }, r.bass, None) { m.edit_recipe(|x| x.bass = !x.bass); }
        });
        label(ui, "Drums");
        let drums: Vec<(String, String)> = ["none", "light", "half", "full"].iter().map(|k| (k.to_string(), cap(k))).collect();
        if let Some(v) = chips(ui, &drums, &r.drums, |_| None) { m.edit_recipe(|x| x.drums = v); }
        label(ui, "Chords");
        if let Some(v) = progression_menu(ui, "mel-prog", &r.progression, r.mode.contains("minor") || r.mode == "dorian") { m.edit_recipe(|x| x.progression = v); }
        let mut text = r.progression.clone();
        if lcd_edit(ui, &mut text, "or type your own: Imaj7-vi7-ii7-V7", ui.available_width()).changed() { m.edit_recipe(|x| x.progression = text); }
    });
    ui.add_space(8.0);
    if soft(ui, "Put the dials back for this seed") { m.reset_dials(); }
}

/// The chord-progression picker shared with the Composer's inspector.
pub fn progression_menu(ui: &mut Ui, id: &str, current: &str, minor: bool) -> Option<String> {
    let presets: Vec<&str> = if minor { MINOR_PROGS.to_vec() } else { MAJOR_PROGS.to_vec() };
    let mut opts = vec![(String::new(), "Style's own".to_string())];
    opts.extend(presets.iter().map(|p| (p.to_string(), p.to_string())));
    if !current.is_empty() && !presets.contains(&current) { opts.push((current.to_string(), format!("{current} (yours)"))); }
    let text = if current.is_empty() { "Style's own".to_string() } else { current.to_string() };
    field_menu(ui, id, &text, &opts, current)
}

pub fn cap(s: &str) -> String { let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }
