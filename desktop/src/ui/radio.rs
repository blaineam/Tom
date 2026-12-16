//! Radio: stations, the song on air with its piano roll and transport, and the songs you've heard. Mirrors `RadioView.swift`.
use super::{piano, widgets::*, UiState};
use crate::model::{Model, Tab};
use crate::store::{now_secs, relative};
use crate::theme;
use egui::{CornerRadius, Sense, Stroke, Ui, Vec2};
use egui::RichText;

pub const KEEPS_PLAYING: &str = "Every song is brand new, written as you listen. It keeps playing when you switch to another window, and your keyboard's media keys (and the system's media controls) control it.";

pub fn show(ui: &mut Ui, m: &mut Model, _s: &mut UiState) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.add_space(4.0);
        now_playing(ui, m);
        ui.add_space(12.0);
        stations(ui, m);
        ui.add_space(12.0);
        history(ui, m);
    });
}

fn live(m: &Model) -> bool { m.source == Tab::Radio && m.radio.station.is_some() }

fn now_playing(ui: &mut Ui, m: &mut Model) {
    card(ui, None, |ui| {
        if let (true, Some(now)) = (live(m), m.radio_now.clone()) {
            let color = m.style_color(&now.song.style);
            ui.label(RichText::new(format!("{} RADIO", m.radio.station.as_ref().map(|s| s.name.to_uppercase()).unwrap_or_default())).small().strong().color(accent()));
            ui.label(RichText::new(&now.song.title).size(22.0).strong());
            ui.label(RichText::new(format!("{} · {} {} · {} bpm", m.style_name(&now.song.style), now.song.key, now.song.mode, now.song.bpm.round() as i64)).monospace().small().color(c(theme::LCD_INK)));
            let pos = m.transport.current().is_some().then(|| m.transport.position());
            if let Some(t) = piano::roll(ui, Some(&now), pos, color, 120.0) { m.transport.seek(t); }
            piano::legend(ui, Some(&now));
            ui.horizontal(|ui| { ui.label(RichText::new(clock(m.transport.position())).monospace().small().color(muted())); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(RichText::new(clock(now.seconds)).monospace().small().color(muted()))); });
            ui.horizontal(|ui| {
                if m.radio.can_go_back() { if round_button(ui, "⏮", 44.0, false, "Previous song") { m.radio_previous(); } } else { ui.add_space(52.0); }
                let playing = m.transport.is_playing();
                if round_button(ui, if playing { "⏸" } else { "▶" }, 56.0, true, if playing { "Pause" } else { "Play" }) { m.transport.toggle(); }
                if round_button(ui, "⏭", 44.0, false, "Next song") { m.radio_next(); }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if round_button(ui, "⇪", 40.0, false, "Share or export this song") { m.exporting = Some(now.clone()); m.export_status = None; }
                    let saved = m.library.contains(&now.song.link);
                    if round_button(ui, if saved { "♥" } else { "♡" }, 40.0, false, if saved { "Remove from Songs" } else { "Save to Songs" }) { m.toggle_saved(&now.song.link, &now.song.title, &now.song.style); }
                });
            });
            note(ui, KEEPS_PLAYING);
        } else if m.radio_preparing {
            ui.horizontal(|ui| { ui.spinner(); ui.label(RichText::new("Writing the first song…").color(muted())); });
        } else {
            ui.vertical_centered(|ui| {
                ui.add_space(8.0);
                ui.label(RichText::new("📻").size(30.0));
                ui.label(RichText::new("Pick a station").size(18.0).strong());
                note(ui, "Tom writes a never-ending run of new songs in the style you choose.");
                if let Some(e) = m.radio_error.clone() { error_line(ui, &e); }
                ui.add_space(8.0);
            });
        }
    });
}

fn stations(ui: &mut Ui, m: &mut Model) {
    ui.label(RichText::new("Stations").size(18.0).strong());
    let on_air = live(m).then(|| m.radio.station.as_ref().map(|s| s.id.clone())).flatten();
    let width = ui.available_width();
    let cols = ((width + 12.0) / 202.0).floor().max(1.0) as usize;
    let w = (width - 12.0 * (cols as f32 - 1.0)) / cols as f32;
    let list = m.catalog.stations.clone();
    for row in list.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            for st in row {
                let info = m.catalog.styles.iter().find(|x| x.id == st.id).cloned();
                let color = info.as_ref().map(|i| m.style_color(&i.id)).unwrap_or(theme::ACCENT);
                let on = on_air.as_deref() == Some(st.id.as_str());
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 112.0), Sense::click());
                let p = ui.painter();
                p.rect(rect, CornerRadius::same(16), if resp.hovered() { c(theme::PANEL2) } else { c(theme::PANEL) }, Stroke::new(if on { 2.0 } else { 1.0 }, if on { accent() } else { c(theme::EDGE) }), egui::StrokeKind::Inside);
                p.circle_filled(rect.left_top() + Vec2::new(22.0, 22.0), 5.0, c(color));
                if on { p.text(rect.right_top() + Vec2::new(-14.0, 22.0), egui::Align2::RIGHT_CENTER, if m.transport.is_playing() { "▶ on air" } else { "paused" }, egui::FontId::proportional(11.0), accent()); }
                p.text(rect.left_top() + Vec2::new(16.0, 38.0), egui::Align2::LEFT_TOP, &st.name, egui::FontId::proportional(16.0), ink());
                let blurb = info.map(|i| i.blurb).unwrap_or_else(|| "Every style, shuffled".into());
                let galley = p.layout(blurb, egui::FontId::proportional(11.5), muted(), w - 32.0);
                p.galley(rect.left_top() + Vec2::new(16.0, 62.0), galley, muted());
                let label = format!("{} station", st.name);
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &label));
                if resp.on_hover_text(label).clicked() { m.tab = Tab::Radio; m.tune(st.clone()); }
            }
        });
        ui.add_space(0.0);
    }
}

fn history(ui: &mut Ui, m: &mut Model) {
    ui.label(RichText::new("Songs you've heard").size(18.0).strong());
    if m.radio.history.is_empty() {
        note(ui, "Every song Radio plays shows up here, so you can play it again or save it. It's all kept on this device.");
        return;
    }
    let now = now_secs();
    let items: Vec<_> = m.radio.history.iter().take(30).cloned().collect();
    card(ui, None, |ui| {
        for (i, h) in items.iter().enumerate() {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 5.0, c(m.style_color(&h.style)));
                let resp = ui.add(egui::Label::new(RichText::new(&h.title).strong()).sense(Sense::click())).on_hover_text("Play again");
                ui.label(RichText::new(format!("{} · {}", h.station, relative(now, h.played_at))).small().color(muted()));
                if resp.clicked() { m.radio_replay(&h.link); }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let saved = m.library.contains(&h.link);
                    if round_button(ui, if saved { "♥" } else { "♡" }, 30.0, false, if saved { "Remove from Songs" } else { "Save to Songs" }) { m.toggle_saved(&h.link, &h.title, &h.style); }
                });
            });
            if i + 1 < items.len() { ui.separator(); }
        }
    });
}
