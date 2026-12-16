//! The piano roll: every pitched note of the song as a bar, drums as ticks along the bottom, and the playhead. Click or
//! drag to seek. Colours come from the theme, so no warm hue can appear.
use super::widgets::{c, muted};
use crate::engine::Rendered;
use crate::theme::{self, Rgb};
use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};

/// Draws the roll. `position` is the playhead in seconds (None = no playhead). Returns a seek target in seconds when the listener clicked or dragged.
pub fn roll(ui: &mut Ui, song: Option<&Rendered>, position: Option<f64>, lead_color: Rgb, height: f32) -> Option<f64> {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click_and_drag());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, CornerRadius::same(10), c(theme::LCD));
    let Some(song) = song else {
        p.text(rect.center(), egui::Align2::CENTER_CENTER, "Writing…", egui::FontId::monospace(14.0), c(theme::LCD_INK).gamma_multiply(0.6));
        return None;
    };
    let secs = song.seconds.max(0.1);
    let pitched: Vec<_> = song.notes.iter().filter_map(|n| n.midi.map(|m| (n, m))).collect();
    let (lo, hi) = pitched.iter().fold((127.0f64, 0.0f64), |(l, h), (_, m)| (l.min(*m), h.max(*m)));
    let (lo, hi) = if pitched.is_empty() { (48.0, 84.0) } else { (lo - 1.0, (hi + 1.0).max(lo + 12.0)) };
    let band = rect.shrink2(Vec2::new(6.0, 6.0));
    let drum_h = 8.0;
    let roll_h = band.height() - drum_h - 2.0;
    let x_of = |t: f64| band.left() + (t / secs) as f32 * band.width();
    // Faint octave lines.
    let mut m = (lo / 12.0).ceil() * 12.0;
    while m < hi { let y = band.top() + roll_h * (1.0 - ((m - lo) / (hi - lo)) as f32); p.line_segment([Pos2::new(band.left(), y), Pos2::new(band.right(), y)], Stroke::new(1.0, c(theme::EDGE).gamma_multiply(0.5))); m += 12.0; }
    for (n, midi) in &pitched {
        let col: Color32 = if n.track == "lead" { c(lead_color) } else { c(theme::track_color(&n.track)) };
        let y = band.top() + roll_h * (1.0 - ((*midi - lo) / (hi - lo)) as f32);
        let r = Rect::from_min_size(Pos2::new(x_of(n.time), y - 1.5), Vec2::new((x_of(n.time + n.duration) - x_of(n.time)).max(2.0), 3.0));
        p.rect_filled(r, CornerRadius::same(1), col.gamma_multiply((0.35 + n.velocity as f32 * 0.65).clamp(0.3, 1.0)));
    }
    for n in song.notes.iter().filter(|n| n.midi.is_none()) {
        let x = x_of(n.time);
        p.line_segment([Pos2::new(x, band.bottom() - drum_h), Pos2::new(x, band.bottom())], Stroke::new(1.0, muted().gamma_multiply(0.7)));
    }
    if let Some(t) = position {
        let x = x_of(t.clamp(0.0, secs));
        p.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], Stroke::new(2.0, c(theme::ACCENT)));
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Song position, click to seek"));
    if resp.clicked() || resp.dragged() {
        let x = resp.interact_pointer_pos()?.x;
        return Some(((x - band.left()) / band.width()).clamp(0.0, 1.0) as f64 * secs);
    }
    None
}

/// The colour key under the roll: one dot per layer that has notes.
pub fn legend(ui: &mut Ui, song: Option<&Rendered>) {
    let Some(song) = song else { return };
    let mut seen: Vec<&str> = vec![];
    for n in &song.notes { if n.midi.is_some() && !seen.contains(&n.track.as_str()) { seen.push(&n.track); } }
    let names = |t: &str| -> String { match t { "lead" => "Melody", "counter" => "Counter", "bells" => "Bells", "arp" => "Arp", "pad" => "Chords", "bass" => "Bass", o => o }.to_string() };
    ui.horizontal_wrapped(|ui| {
        for t in seen {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 4.0, c(theme::track_color(t)));
            ui.label(RichText::new(names(t)).small().color(muted()));
            ui.add_space(6.0);
        }
    });
}
