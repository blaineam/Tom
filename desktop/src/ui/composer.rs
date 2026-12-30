//! Composer: a song as a timeline of blocks you edit. Mirrors `ComposerView.swift`: title and style, key, mode and
//! tempo, the timeline with a playhead, and an inspector for the selected block (length, layers, drums, filter sweep,
//! chords, melody dials) with Play this block, Surprise me, Lock, Move, Copy and Delete.
use super::melody::{cap, progression_menu};
use super::{widgets::*, UiState};
use crate::blueprint::{Block, Blueprint, BRICK_LAYERS, LAYERS};
use crate::model::{Model, Tab, KEYS, MODES};
use crate::theme;
use egui::{Align2, CornerRadius, FontId, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};
use tom_core::json::J;

pub fn show(ui: &mut Ui, m: &mut Model, s: &mut UiState) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.add_space(4.0);
        match m.blueprint.clone() {
            None => empty(ui, m, s),
            Some(bp) => {
                header(ui, m, &bp);
                ui.add_space(8.0);
                timeline(ui, m, &bp);
                ui.add_space(8.0);
                if m.plus.is_offered() { mixer_card(ui, m); ui.add_space(8.0); }
                match m.selected_block.as_ref().and_then(|id| bp.blocks().into_iter().find(|b| b.id() == id)) {
                    Some(blk) => inspector(ui, m, &bp, blk),
                    None => { ui.vertical_centered(|ui| note(ui, "Click a block to change what it plays.")); }
                }
            }
        }
    });
}

fn style_options(m: &Model, any: bool) -> (Vec<(String, String)>, Vec<(String, theme::Rgb)>) {
    let mut o = if any { vec![(String::new(), "Any style".to_string())] } else { vec![] };
    o.extend(m.catalog.styles.iter().map(|x| (x.id.clone(), x.name.clone())));
    (o, m.catalog.styles.iter().map(|x| (x.id.clone(), m.style_color(&x.id))).collect())
}

fn empty(ui: &mut Ui, m: &mut Model, s: &mut UiState) {
    card(ui, Some("Compose a song"), |ui| {
        ui.label("Build a whole song, then snap its sections around: change their length, switch instruments on and off, reshape the melody, or ask Tom to surprise you.");
        let (opts, colors) = style_options(m, true);
        if let Some(v) = chips(ui, &opts, &s.new_style, |id| colors.iter().find(|(i, _)| i == id).map(|(_, c)| *c)) { s.new_style = v; }
        let lengths = [("full".to_string(), "Full (about 3 min)".to_string()), ("short".into(), "Short (about 1 min)".into()), ("loop".into(), "Loop".into())];
        if let Some(v) = chips(ui, &lengths, &s.new_length, |_| None) { s.new_length = v; }
        ui.horizontal(|ui| {
            if primary(ui, "Build a whole song") { let st = (!s.new_style.is_empty()).then(|| s.new_style.clone()); m.compose_new(st.as_deref(), &s.new_length); }
            ui.menu_button("Start from a block", |ui| {
                for (id, _) in m.block_types.clone().iter().filter(|t| t.0 != "hit") { if ui.button(cap(id)).clicked() { m.add_block(id); ui.close(); } }
            });
        });
        if let Some(e) = m.composer_error.clone() { error_line(ui, &e); }
    });
}

fn header(ui: &mut Ui, m: &mut Model, bp: &Blueprint) {
    card(ui, None, |ui| {
        ui.horizontal(|ui| {
            let mut title = bp.title().to_string();
            if ui.add(egui::TextEdit::singleline(&mut title).font(FontId::proportional(20.0)).desired_width(ui.available_width() - 120.0).frame(egui::Frame::NONE)).on_hover_text("Song title").changed() { m.change(|b| b.set_title(&title)); }
            if m.composing { ui.spinner(); }
            ui.menu_button("More", |ui| {
                if ui.button("Build a new song").clicked() { let st = bp.style().to_string(); m.compose_new(Some(&st), "full"); ui.close(); }
                if ui.button("Finish my song").clicked() { m.finish(false); ui.close(); }
                if ui.button("Re-roll everything unlocked").clicked() { m.finish(true); ui.close(); }
                if let Some(r) = m.composed.clone() {
                    ui.separator();
                    if ui.button("Share and export…").clicked() { m.exporting = Some(r.clone()); m.export_status = None; ui.close(); }
                    let saved = m.library.contains(&r.song.link);
                    if ui.button(if saved { "Saved to Songs" } else { "Save to Songs" }).clicked() { m.toggle_saved(&r.song.link, &r.song.title, &r.song.style); ui.close(); }
                }
                ui.separator();
                if ui.button("Clear").clicked() { m.clear_composer(); ui.close(); }
            }).response.on_hover_text("Song actions");
        });
        let (opts, colors) = style_options(m, false);
        if let Some(v) = chips(ui, &opts, &bp.style().to_string(), |id| colors.iter().find(|(i, _)| i == id).map(|(_, c)| *c)) { m.change(|b| b.set_style(&v)); }
        let narrow = ui.available_width() < 720.0; // the tempo gets its own row in a small window
        ui.horizontal(|ui| {
            let keys: Vec<(String, String)> = KEYS.iter().map(|k| (k.to_string(), format!("Key {k}"))).collect();
            if let Some(k) = field_menu(ui, "cmp-key", &format!("Key {}", bp.key()), &keys, bp.key()) { m.change(|b| b.set_key(&k)); }
            let modes: Vec<(String, String)> = MODES.iter().map(|k| (k.to_string(), cap(&k.replace('-', " ")))).collect();
            if let Some(k) = field_menu(ui, "cmp-mode", &cap(&bp.mode().replace('-', " ")), &modes, bp.mode()) { m.change(|b| b.set_mode(&k)); }
            if !narrow { tempo(ui, m, bp); }
        });
        if narrow { ui.horizontal(|ui| tempo(ui, m, bp)); }
        ui.separator();
        ui.horizontal(|ui| {
            let playing = m.source == Tab::Composer && m.transport.is_playing();
            if primary_enabled(ui, if playing { "Pause" } else { "Play song" }, m.composed.is_some()) { m.play_composer(); }
            if let Some(r) = &m.composed { ui.label(RichText::new(format!("Runs {}", clock(r.seconds))).monospace().color(muted())); }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button("Add block", |ui| {
                    for (id, _) in m.block_types.clone() { if ui.button(cap(&id)).clicked() { m.add_block(&id); ui.close(); } }
                });
            });
        });
        if let Some(e) = m.composer_error.clone() { error_line(ui, &e); }
    });
}

fn tempo(ui: &mut Ui, m: &mut Model, bp: &Blueprint) { if let Some(v) = stepper(ui, bp.bpm(), 50..=200, "bpm") { m.change(|b| b.set_bpm(v)); } }

fn timeline(ui: &mut Ui, m: &mut Model, bp: &Blueprint) {
    card(ui, Some("Timeline"), |ui| {
        let blocks = bp.blocks();
        let unit = 12.0f32;
        let widths: Vec<f32> = blocks.iter().map(|b| (b.bars().max(2) as f32 * unit).max(58.0)).collect();
        let playing_here = m.source == Tab::Composer && m.transport.is_playing();
        egui::ScrollArea::horizontal().id_salt("timeline").show(ui, |ui| {
            let top = ui.cursor().min;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (b, w) in blocks.iter().zip(&widths) { brick(ui, m, b, *w); }
            });
            // The playhead: a green capsule under the brick being played.
            let on_air = m.transport.current().zip(m.composed.clone()).is_some_and(|(a, b)| a.song.link == b.song.link);
            if m.source == Tab::Composer && on_air && m.starts.len() == blocks.len() && !blocks.is_empty() {
                let t = m.transport.position();
                let i = m.starts.iter().rposition(|s| *s <= t).unwrap_or(0);
                let end = m.starts.get(i + 1).copied().unwrap_or_else(|| m.composed.as_ref().map(|c| c.seconds).unwrap_or(t));
                let frac = if end > m.starts[i] { ((t - m.starts[i]) / (end - m.starts[i])).clamp(0.0, 1.0) as f32 } else { 0.0 };
                let x = widths.iter().take(i).map(|w| w + 4.0).sum::<f32>() + widths[i] * frac;
                let r = Rect::from_center_size(egui::pos2(top.x + x, top.y + 86.0), Vec2::new(14.0, 4.0));
                ui.painter().rect_filled(r, CornerRadius::same(255), accent());
            }
            ui.add_space(8.0);
        });
        let sections = blocks.iter().filter(|b| b.kind() != "hit").count();
        note(ui, &format!("{sections} sections and an ending · {} bars", bp.total_bars()));
        if playing_here { ui.ctx().request_repaint_after(std::time::Duration::from_millis(33)); }
    });
}

/// Tom Plus: a level, mute and solo for each of the four parts while the song plays.
fn mixer_card(ui: &mut Ui, m: &mut Model) {
    card(ui, Some("Mixer"), |ui| {
        let Some(mx) = &m.mixer else {
            note(ui, "Turn the drums, bass, harmony and melody up or down, mute them or solo them while the song plays.");
            ui.horizontal(|ui| {
                let text = if m.plus.is_unlocked() { "Open the mixer" } else { "Open the mixer (optional extra)" };
                if soft_enabled(ui, text, m.composed.is_some() && !m.mixer_busy) { m.open_mixer(); }
                if m.mixer_busy { ui.spinner(); }
            });
            return;
        };
        let names: Vec<&str> = mx.stems.iter().map(|s| s.0).collect();
        let mut mix = mx.mix.clone();
        for (name, ch) in names.iter().zip(mix.channels.iter_mut()) {
            ui.horizontal(|ui| {
                ui.add_sized([74.0, 30.0], egui::Label::new(RichText::new(*name).strong()).halign(egui::Align::LEFT));
                ui.spacing_mut().slider_width = (ui.available_width() - 190.0).clamp(80.0, 520.0);
                let r = ui.add(egui::Slider::new(&mut ch.level, 0.0..=1.2).show_value(false));
                r.widget_info(|| egui::WidgetInfo::slider(true, ch.level as f64, format!("{name} level")));
                ui.add_sized([44.0, 30.0], egui::Label::new(RichText::new(format!("{}%", (ch.level * 100.0).round() as i64)).monospace().color(c(theme::LCD_INK))));
                if chip_named(ui, "M", ch.muted, &format!("Mute {name}")) { ch.muted = !ch.muted; }
                if chip_named(ui, "S", ch.solo, &format!("Solo {name}")) { ch.solo = !ch.solo; }
            });
        }
        if mix != mx.mix { m.change_mix(|x| *x = mix); }
        if soft(ui, "Close the mixer") { m.close_mixer(); }
    });
}

fn brick(ui: &mut Ui, m: &mut Model, b: &Block, width: f32) {
    let on = m.selected_block.as_deref() == Some(b.id());
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 78.0), Sense::click());
    let p = ui.painter();
    p.rect(rect, CornerRadius::same(10), c(theme::block_color(b.kind())), if on { Stroke::new(3.0, ink()) } else { Stroke::NONE }, StrokeKind::Inside);
    let fg = c(theme::ON_ACCENT);
    p.text(rect.min + Vec2::new(8.0, 8.0), Align2::LEFT_TOP, format!("{}{}", cap(b.kind()), if b.locked() { "  locked" } else { "" }), FontId::proportional(12.0), fg);
    p.text(rect.min + Vec2::new(8.0, 26.0), Align2::LEFT_TOP, if b.kind() == "hit" { "end".to_string() } else { format!("{} bars", b.bars()) }, FontId::monospace(11.0), fg.gamma_multiply(0.75));
    let n = BRICK_LAYERS.len() as f32;
    let seg = (width - 16.0 - 2.0 * (n - 1.0)) / n;
    for (i, k) in BRICK_LAYERS.iter().enumerate() {
        let r = Rect::from_min_size(egui::pos2(rect.left() + 8.0 + i as f32 * (seg + 2.0), rect.bottom() - 12.0), Vec2::new(seg, 4.0));
        p.rect_filled(r, CornerRadius::same(2), egui::Color32::BLACK.gamma_multiply(if b.layer(k) { 0.55 } else { 0.12 }));
    }
    let label = format!("{} block, {} bars{}", b.kind(), b.bars(), if b.locked() { ", locked" } else { "" });
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &label));
    if resp.on_hover_text(label).clicked() { m.selected_block = if on { None } else { Some(b.id().to_string()) }; }
}

fn inspector(ui: &mut Ui, m: &mut Model, bp: &Blueprint, blk: Block) {
    let id = blk.id().to_string();
    card(ui, Some(&format!("{} block", cap(blk.kind()))), |ui| {
        if blk.kind() == "hit" {
            note(ui, "The ending lands a tonic chord, a crash and a rising bell sparkle, then rings out.");
        } else {
            label(ui, "Length");
            if let Some(v) = stepper(ui, blk.bars(), 1..=32, "bars") { m.change_block(&id, |b| b.set_bars(v)); }
            label(ui, "Layers");
            ui.horizontal_wrapped(|ui| {
                for (k, text) in LAYERS { if chip(ui, text, blk.layer(k), None) { m.change_block(&id, |b| b.set_layer(k, !b.layer(k))); } }
            });
            label(ui, "Drums");
            let cur = if blk.layer_text("drums").is_empty() { "none" } else { blk.layer_text("drums") }.to_string();
            let drums: Vec<(String, String)> = ["none", "light", "half", "full", "build"].iter().map(|k| (k.to_string(), cap(k))).collect();
            if let Some(v) = chips(ui, &drums, &cur, |_| None) { m.change_block(&id, |b| b.set_layer_text("drums", &v)); }
            label(ui, "Filter sweep");
            let cur = if blk.layer_text("filter").is_empty() { "none" } else { blk.layer_text("filter") }.to_string();
            let sweeps = [("none".to_string(), "None".to_string()), ("rise".into(), "Open up".into()), ("fall".into(), "Close down".into())];
            if let Some(v) = chips(ui, &sweeps, &cur, |_| None) { m.change_block(&id, |b| b.set_layer_text("filter", &v)); }
            label(ui, "Chords");
            let minor = bp.mode().contains("minor") || bp.mode() == "dorian";
            if let Some(v) = progression_menu(ui, "blk-prog", blk.progression(), minor) { m.change_block(&id, |b| b.set_progression(&v)); }
            let mut text = blk.progression().to_string();
            if lcd_edit(ui, &mut text, "or type your own: Imaj7-vi7-ii7-V7", ui.available_width()).changed() { m.change_block(&id, |b| b.set_progression(&text)); }
            let mut d = blk.melody_num("density", 0.5);
            if dial(ui, "Melody busy-ness", &format!("{}%", (d * 100.0).round() as i64), &mut d, 0.0..=1.0, 0.05) { m.change_block(&id, |b| b.set_melody("density", J::Num(d))); }
            let mut sy = blk.melody_num("syncopation", 0.3);
            if dial(ui, "Syncopation", &format!("{}%", (sy * 100.0).round() as i64), &mut sy, 0.0..=1.0, 0.05) { m.change_block(&id, |b| b.set_melody("syncopation", J::Num(sy))); }
            label(ui, "Melody shape");
            let shapes: Vec<(String, String)> = ["arch", "rise", "fall", "wave", "flat"].iter().map(|k| (k.to_string(), cap(k))).collect();
            if let Some(v) = chips(ui, &shapes, &blk.melody_str("contour", "arch").to_string(), |_| None) { m.change_block(&id, |b| b.set_melody("contour", J::s(&v))); }
            label(ui, "Phrase form");
            let forms: Vec<(String, String)> = ["AABA", "ABAB", "AAAB", "ABAC", "ABCD"].iter().map(|k| (k.to_string(), k.to_string())).collect();
            if let Some(v) = chips(ui, &forms, &blk.melody_str("form", "AABA").to_string(), |_| None) { m.change_block(&id, |b| b.set_melody("form", J::s(&v))); }
            label(ui, "Register");
            if let Some(v) = chips(ui, &[(0, "Low".to_string()), (1, "Mid".into()), (2, "High".into())], &(blk.melody_num("octave", 1.0) as i64), |_| None) { m.change_block(&id, |b| b.set_melody("octave", J::Num(v as f64))); }
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if soft(ui, "Play this block") { m.play_block(&id); }
            if blk.kind() != "hit" && soft_enabled(ui, "Surprise me", !blk.locked()) { m.surprise(&id); }
            if soft(ui, if blk.locked() { "Unlock" } else { "Lock" }) { m.change_block(&id, |b| b.set_locked(!b.locked())); }
            if soft(ui, "Earlier") { m.change(|b| b.move_block(&id, -1)); }
            if soft(ui, "Later") { m.change(|b| b.move_block(&id, 1)); }
            if blk.kind() != "hit" && soft(ui, "Copy") { m.change(|b| b.duplicate(&id)); }
            if soft(ui, "Delete") { m.selected_block = None; m.change(|b| b.remove(&id)); }
        });
    });
}
