//! The Tom Plus screen: the five optional extras, what stays free, and the owner's note. Mirrors `PaywallView.swift`.
//! Only a build whose release switch is on ever opens it.
use super::{widgets::*, Shell};
use crate::model::Model;
use crate::plus::{Extra, FREE_STAYS_FREE, SUPPORT_NOTE};
use crate::theme;
use egui::{Color32, CornerRadius, Frame, Margin, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};

pub fn window(ctx: &egui::Context, sh: &mut Shell) {
    if !sh.model.plus_open || !sh.model.plus.is_offered() { return; }
    let mut open = true;
    let mut close = false;
    let screen = ctx.content_rect();
    egui::Window::new("Tom Plus").open(&mut open).collapsible(false).resizable(false).default_height(screen.height()).order(egui::Order::Foreground).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        let w = (screen.width() - 80.0).min(620.0);
        ui.set_width(w);
        egui::ScrollArea::vertical().max_height((screen.height() - 120.0).max(240.0)).show(ui, |ui| {
            ui.set_width(w - 14.0);
            hero(ui);
            ui.label(RichText::new("Optional extras that make saving Tom's music as audio files quick and easy, ready for your own projects.").size(15.0).strong());
            ui.add_space(4.0);
            for e in Extra::ALL { feature(ui, e, sh.model.plus_highlight == Some(e)); }
            ui.add_space(4.0);
            card(ui, None, |ui| { label(ui, "Everything you already have stays free"); note(ui, FREE_STAYS_FREE); });
            offer(ui, &mut sh.model);
            ui.add_space(4.0);
            note(ui, SUPPORT_NOTE);
            ui.add_space(4.0);
            if soft(ui, "Close") { close = true; }
        });
    });
    if !open || close { sh.model.plus_open = false; }
}

fn offer(_ui: &mut Ui, _m: &mut Model) {}

/// The banner: four parts of a song as lanes of notes, with faders at the end, in the machine's own colours.
fn hero(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 132.0), Sense::hover());
    let p = ui.painter().with_clip_rect(rect);
    p.rect(rect, CornerRadius::same(16), c(theme::LCD), Stroke::new(1.0, c(theme::EDGE)), StrokeKind::Inside);
    let lanes = ["drums", "bass", "pad", "lead"];
    let (left, faders, h) = (rect.left() + 18.0, 96.0, (rect.height() - 28.0) / lanes.len() as f32);
    let width = rect.width() - 36.0 - faders;
    for (i, lane) in lanes.iter().enumerate() {
        let y = rect.top() + 14.0 + h * i as f32;
        let color = c(theme::track_color(lane));
        // A fixed little rhythm per lane: (start, length) in sixteenths of four bars.
        let notes: Vec<(f32, f32, f32)> = match i {
            0 => (0..32).map(|n| (n as f32 * 2.0, 0.9, (n % 2) as f32)).collect(),
            1 => (0..8).map(|n| (n as f32 * 8.0, 6.0, (n % 3) as f32 * 0.5)).collect(),
            2 => (0..4).map(|n| (n as f32 * 16.0, 15.0, (n % 2) as f32 * 0.5)).collect(),
            _ => (0..16).map(|n| (n as f32 * 4.0 + (n % 3) as f32, 2.4, ((n * 5) % 4) as f32 / 3.0)).collect(),
        };
        for (s, len, step) in notes {
            let x = left + width * s / 64.0;
            let r = Rect::from_min_size(Pos2::new(x, y + 4.0 + (h - 14.0) * (1.0 - step) * 0.8), Vec2::new((width * len / 64.0 - 2.0).max(3.0), 6.0));
            p.rect_filled(r, CornerRadius::same(3), color);
        }
        let (x0, x1, cy) = (rect.right() - faders, rect.right() - 22.0, y + h / 2.0);
        p.line_segment([Pos2::new(x0, cy), Pos2::new(x1, cy)], Stroke::new(3.0, c(theme::EDGE)));
        let k = x0 + (x1 - x0) * [0.8, 0.55, 0.35, 0.9][i];
        p.line_segment([Pos2::new(x0, cy), Pos2::new(k, cy)], Stroke::new(3.0, accent()));
        p.circle_filled(Pos2::new(k, cy), 6.0, accent());
    }
    let x = left + width * 0.62;
    p.line_segment([Pos2::new(x, rect.top() + 8.0), Pos2::new(x, rect.bottom() - 8.0)], Stroke::new(2.0, ink()));
}

fn feature(ui: &mut Ui, e: Extra, on: bool) {
    Frame::new().fill(if on { accent().gamma_multiply(0.16) } else { c(theme::PANEL) }).stroke(Stroke::new(1.0, if on { accent() } else { c(theme::EDGE) })).corner_radius(CornerRadius::same(12)).inner_margin(Margin::same(10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            icon(ui, e);
            ui.vertical(|ui| { ui.spacing_mut().item_spacing.y = 2.0; label(ui, e.name()); note(ui, e.detail()); });
        });
    });
}

/// The extras' icons, drawn as shapes like every icon in the app.
fn icon(ui: &mut Ui, e: Extra) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
    let (p, o, st) = (ui.painter(), rect.center(), Stroke::new(2.0, accent()));
    let at = |x: f32, y: f32| Pos2::new(o.x + x, o.y + y);
    match e {
        Extra::ExactLength => { p.circle_stroke(at(0.0, 1.5), 11.0, st); p.line_segment([at(0.0, 1.5), at(0.0, -5.5)], st); p.line_segment([at(0.0, 1.5), at(5.0, 4.0)], st); p.line_segment([at(-4.0, -13.0), at(4.0, -13.0)], st); }
        Extra::Loop => {
            p.rect_stroke(Rect::from_center_size(o, Vec2::new(26.0, 15.0)), CornerRadius::same(7), st, StrokeKind::Middle);
            for (x, y, d) in [(2.0, -7.5, 1.0), (-2.0, 7.5, -1.0)] { p.add(egui::Shape::convex_polygon(vec![at(x - d * 4.0, y - 5.0), at(x - d * 4.0, y + 5.0), at(x + d * 5.0, y)], accent(), Stroke::NONE)); }
        }
        Extra::Stems => for (i, w) in [22.0f32, 16.0, 24.0, 12.0].iter().enumerate() { p.rect_filled(Rect::from_min_size(at(-12.0, -12.0 + i as f32 * 6.5), Vec2::new(*w, 4.0)), CornerRadius::same(2), accent().gamma_multiply(1.0 - i as f32 * 0.18)); },
        Extra::Mixer => for (i, y) in [-4.0f32, 5.0, -8.0].iter().enumerate() { let x = -9.0 + i as f32 * 9.0; p.line_segment([at(x, -12.0), at(x, 12.0)], Stroke::new(2.0, c(theme::EDGE))); p.circle_filled(at(x, *y), 4.0, accent()); },
        Extra::Wav24 => for i in 0..7 { let h = [5.0f32, 11.0, 18.0, 24.0, 16.0, 21.0, 8.0][i] / 2.0; let x = -12.0 + i as f32 * 4.0; p.line_segment([at(x, -h), at(x, h)], Stroke::new(2.5, if i % 2 == 0 { accent() } else { Color32::from(accent()).gamma_multiply(0.7) })); },
    }
}
