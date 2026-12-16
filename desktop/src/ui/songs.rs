//! Songs: make a song from a few words, open a link or tag, and the saved list. Mirrors `SongsView.swift`.
use super::{melody::cap, widgets::*, UiState};
use crate::links;
use crate::model::{Model, Tab};
use crate::store::{now_secs, relative};
use crate::theme;
use egui::{RichText, Ui};

pub fn show(ui: &mut Ui, m: &mut Model, s: &mut UiState) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.add_space(4.0);
        make(ui, m, s);
        ui.add_space(8.0);
        open(ui, m, s);
        ui.add_space(12.0);
        saved(ui, m, s);
    });
}

fn make(ui: &mut Ui, m: &mut Model, s: &mut UiState) {
    card(ui, Some("Make a song"), |ui| {
        ui.label(RichText::new("Give Tom a few words and it writes a whole song: intro, verses, choruses, a build and an ending.").color(muted()));
        let r = lcd_edit(ui, &mut s.make_tag, "any words, or leave blank to surprise me", ui.available_width());
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let mut opts = vec![(String::new(), "Any style".to_string())];
        opts.extend(m.catalog.styles.iter().map(|x| (x.id.clone(), x.name.clone())));
        let colors: Vec<(String, theme::Rgb)> = m.catalog.styles.iter().map(|x| (x.id.clone(), m.style_color(&x.id))).collect();
        if let Some(v) = chips(ui, &opts, &s.make_style, |id| colors.iter().find(|(i, _)| i == id).map(|(_, c)| *c)) { s.make_style = v; }
        let lengths = [("full".to_string(), "Full (about 3 min)".to_string()), ("short".into(), "Short (about 1 min)".into()), ("loop".into(), "Loop".into())];
        if let Some(v) = chips(ui, &lengths, &s.make_length, |_| None) { s.make_length = v; }
        let go = primary_enabled(ui, if m.building { "Writing…" } else { "✨  Build a song" }, !m.building);
        if go || (enter && !m.building) { let st = (!s.make_style.is_empty()).then(|| s.make_style.clone()); m.build(&s.make_tag, st.as_deref(), &s.make_length); }
        if let Some(e) = m.message.clone() { error_line(ui, &e); }
        if let (Some(o), true) = (m.opened.clone(), m.source == Tab::Songs && m.transport.current().is_some()) {
            ui.separator();
            ui.horizontal(|ui| {
                if round_button(ui, if m.transport.is_playing() { "⏸" } else { "▶" }, 40.0, true, if m.transport.is_playing() { "Pause" } else { "Play" }) { m.transport.toggle(); }
                ui.vertical(|ui| {
                    ui.label(RichText::new(&o.song.title).strong());
                    ui.label(RichText::new(format!("{} · {}", m.style_name(&o.song.style), clock(o.seconds))).small().color(muted()));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if soft(ui, "Share and export…") { m.exporting = Some(o.clone()); m.export_status = None; }
                    if soft(ui, "Edit in Composer") { m.edit_song(&o.song); }
                    let saved = m.library.contains(&o.song.link);
                    if soft(ui, if saved { "♥  Saved" } else { "♡  Save" }) { m.toggle_saved(&o.song.link, &o.song.title, &o.song.style); }
                });
            });
        }
    });
}

fn open(ui: &mut Ui, m: &mut Model, s: &mut UiState) {
    card(ui, Some("Open a link"), |ui| {
        ui.horizontal(|ui| {
            let r = lcd_edit(ui, &mut s.link_text, "paste a Tom link or a tag", ui.available_width() - 90.0);
            if s.focus_link { r.request_focus(); s.focus_link = false; }
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let can = !s.link_text.trim().is_empty();
            if (soft_enabled(ui, "Open", can) || (enter && can)) && can { let t = std::mem::take(&mut s.link_text); m.open_link(&t, false); }
        });
        note(ui, "Links from the Tom website work here too: melodies, songs and stations alike. You can also just paste one anywhere in the window.");
    });
}

fn saved(ui: &mut Ui, m: &mut Model, s: &mut UiState) {
    let count = m.library.songs.len();
    ui.label(RichText::new(if count == 0 { "Saved".to_string() } else { format!("Saved · {count}") }).size(18.0).strong());
    if count == 0 {
        card(ui, None, |ui| { ui.vertical_centered(|ui| {
            ui.label(RichText::new("♡").size(28.0).color(accent()));
            ui.label(RichText::new("Nothing saved yet").strong());
            note(ui, "Click the heart on a melody, a Radio song or a song you built and it lands here.");
        }); });
        return;
    }
    let now = now_secs();
    let songs = m.library.songs.clone();
    card(ui, None, |ui| {
        for (i, song) in songs.iter().enumerate() {
            ui.horizontal(|ui| {
                if round_button(ui, "▶", 34.0, true, &format!("Play {}", song.title)) { m.open_link(&song.link, false); }
                ui.vertical(|ui| {
                    if s.renaming.as_ref().is_some_and(|(l, _)| *l == song.link) {
                        let mut done = None;
                        if let Some((_, text)) = s.renaming.as_mut() {
                            let r = lcd_edit(ui, text, "Name", 240.0);
                            r.request_focus();
                            if r.lost_focus() { done = Some(ui.input(|i| i.key_pressed(egui::Key::Enter))); }
                        }
                        if let Some(commit) = done { if let (true, Some((l, t))) = (commit, s.renaming.clone()) { m.library.rename(&l, &t); } s.renaming = None; }
                    } else {
                        ui.label(RichText::new(&song.title).strong());
                    }
                    ui.label(RichText::new(format!("{} · saved {}", if song.style.is_empty() { "Song".to_string() } else { m.style_name(&song.style) }, relative(now, song.saved_at))).small().color(muted()));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.menu_button("⋯", |ui| {
                        if ui.button("Copy share link").clicked() { ui.ctx().copy_text(links::share_url(&song.link)); ui.close(); }
                        if ui.button("Rename").clicked() { s.renaming = Some((song.link.clone(), song.title.clone())); ui.close(); }
                        if ui.button("Edit in Composer").clicked() { m.open_link(&song.link, true); ui.close(); }
                        if ui.button("Remove").clicked() { m.library.remove(&song.link); ui.close(); }
                    }).response.on_hover_text(format!("More for {}", song.title));
                });
            });
            if i + 1 < songs.len() { ui.separator(); }
        }
    });
    let _ = cap;
}
