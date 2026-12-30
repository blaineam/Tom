//! Tom's small widget kit: cards, chips, buttons, dials and fields, drawn in the machine's dark palette with the gecko
//! green as the only accent. The same shapes as `Theme.swift` (Card, ChipPicker, DialSlider, FieldMenu, BpmField).
use crate::theme::{self, Rgb};
use egui::{Align, Color32, CornerRadius, Frame, Layout, Margin, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};

pub fn c(rgb: Rgb) -> Color32 { Color32::from_rgb(rgb[0], rgb[1], rgb[2]) }
pub fn accent() -> Color32 { c(theme::ACCENT) }
pub fn ink() -> Color32 { c(theme::INK) }
pub fn muted() -> Color32 { c(theme::MUTED) }

/// Dark visuals with the gecko accent; applied once at start-up.
pub fn install(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = c(theme::BODY);
    v.window_fill = c(theme::PANEL);
    v.extreme_bg_color = c(theme::LCD);
    v.faint_bg_color = c(theme::PANEL2);
    v.override_text_color = Some(ink());
    v.hyperlink_color = accent();
    v.selection.bg_fill = accent().gamma_multiply(0.45);
    v.selection.stroke = Stroke::new(1.0, accent());
    v.window_stroke = Stroke::new(1.0, c(theme::EDGE));
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, c(theme::EDGE));
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::same(10);
    }
    v.widgets.inactive.bg_fill = c(theme::PANEL2);
    v.widgets.inactive.weak_bg_fill = c(theme::PANEL2);
    v.widgets.hovered.weak_bg_fill = c(theme::EDGE);
    v.widgets.hovered.bg_fill = c(theme::EDGE);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, accent());
    v.widgets.active.bg_fill = accent();
    v.widgets.active.weak_bg_fill = accent();
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = Vec2::new(8.0, 8.0);
        s.spacing.button_padding = Vec2::new(14.0, 7.0);
        s.spacing.interact_size.y = 30.0;
        s.spacing.slider_width = 220.0;
    });
}

pub fn card(ui: &mut Ui, title: Option<&str>, add: impl FnOnce(&mut Ui)) {
    Frame::new().fill(c(theme::PANEL)).stroke(Stroke::new(1.0, c(theme::EDGE))).corner_radius(CornerRadius::same(16)).inner_margin(Margin::same(16)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if let Some(t) = title { ui.label(RichText::new(t.to_uppercase()).small().strong().color(muted())); }
        add(ui);
    });
}

pub fn label(ui: &mut Ui, text: &str) { ui.label(RichText::new(text).strong()); }
pub fn note(ui: &mut Ui, text: &str) { ui.label(RichText::new(text).small().color(muted())); }
pub fn error_line(ui: &mut Ui, text: &str) { ui.label(RichText::new(text.to_string()).small().color(c(theme::DANGER))); }

/// The big green capsule. Returns true when clicked.
pub fn primary(ui: &mut Ui, text: &str) -> bool { primary_enabled(ui, text, true) }
pub fn primary_enabled(ui: &mut Ui, text: &str, enabled: bool) -> bool {
    ui.add_enabled(enabled, egui::Button::new(RichText::new(text).strong().color(c(theme::ON_ACCENT))).fill(accent()).corner_radius(CornerRadius::same(255)).min_size(Vec2::new(0.0, 34.0))).clicked()
}
/// A quiet capsule.
pub fn soft(ui: &mut Ui, text: &str) -> bool { soft_enabled(ui, text, true) }
pub fn soft_enabled(ui: &mut Ui, text: &str, enabled: bool) -> bool {
    ui.add_enabled(enabled, egui::Button::new(RichText::new(text).strong()).fill(c(theme::PANEL2)).stroke(Stroke::new(1.0, c(theme::EDGE))).corner_radius(CornerRadius::same(255)).min_size(Vec2::new(0.0, 32.0))).clicked()
}

/// A chip: filled green when on. `dot` draws a style-colour dot first. Returns true when clicked.
pub fn chip(ui: &mut Ui, text: &str, on: bool, dot: Option<Rgb>) -> bool {
    let fg = if on { c(theme::ON_ACCENT) } else { ink() };
    let mut label = RichText::new(text).strong().color(fg);
    if dot.is_some() { label = RichText::new(format!("   {text}")).strong().color(fg); }
    let b = egui::Button::new(label).fill(if on { accent() } else { c(theme::PANEL2) }).stroke(if on { Stroke::NONE } else { Stroke::new(1.0, c(theme::EDGE)) })
        .corner_radius(CornerRadius::same(255)).min_size(Vec2::new(0.0, 30.0));
    let resp = ui.add(b);
    if let Some(d) = dot {
        let r = resp.rect;
        let ring = if on { c(theme::ON_ACCENT) } else { Color32::TRANSPARENT };
        ui.painter().circle(egui::pos2(r.left() + 16.0, r.center().y), 4.5, c(d), Stroke::new(1.5, ring));
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, text));
    resp.clicked()
}

/// A small on/off chip whose face is one letter: `name` is what hovering and screen readers say.
pub fn chip_named(ui: &mut Ui, face: &str, on: bool, name: &str) -> bool {
    let b = egui::Button::new(RichText::new(face).strong().color(if on { c(theme::ON_ACCENT) } else { ink() })).fill(if on { accent() } else { c(theme::PANEL2) })
        .stroke(Stroke::new(1.0, c(theme::EDGE))).corner_radius(CornerRadius::same(8)).min_size(Vec2::new(34.0, 30.0));
    let r = ui.add(b);
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    r.on_hover_text(name).clicked()
}

/// A set of single-choice chips that wraps onto more rows instead of hiding options. Returns the newly chosen value.
pub fn chips<T: PartialEq + Clone>(ui: &mut Ui, options: &[(T, String)], selected: &T, dot: impl Fn(&T) -> Option<Rgb>) -> Option<T> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        for (v, text) in options { if chip(ui, text, v == selected, dot(v)) { picked = Some(v.clone()); } }
    });
    picked
}

/// A labelled slider with its value in LCD green on the right. Returns true when the value changed.
pub fn dial(ui: &mut Ui, title: &str, value_text: &str, value: &mut f64, range: std::ops::RangeInclusive<f64>, step: f64) -> bool {
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new(value_text).monospace().color(c(theme::LCD_INK))));
        });
        ui.spacing_mut().slider_width = (ui.available_width() - 70.0).max(120.0);
        ui.add(egui::Slider::new(value, range).step_by(step).show_value(false)).on_hover_text(title).changed()
    }).inner
}

/// A drop-down field showing the current choice. `options` are (value, label). Returns the newly chosen value.
pub fn field_menu(ui: &mut Ui, id: &str, current_text: &str, options: &[(String, String)], selected: &str) -> Option<String> {
    let mut picked = None;
    egui::ComboBox::from_id_salt(id).selected_text(current_text).width(ui.available_width().clamp(120.0, 260.0)).show_ui(ui, |ui| {
        for (v, text) in options { if ui.selectable_label(v == selected, text).clicked() { picked = Some(v.clone()); } }
    });
    picked
}

/// A number with minus and plus. Returns the new value when it changed.
pub fn stepper(ui: &mut Ui, value: i64, range: std::ops::RangeInclusive<i64>, unit: &str) -> Option<i64> {
    let mut out = None;
    Frame::new().fill(c(theme::PANEL2)).stroke(Stroke::new(1.0, c(theme::EDGE))).corner_radius(CornerRadius::same(10)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            if ui.add(egui::Button::new(RichText::new("-").strong().color(accent())).frame(false).min_size(Vec2::new(32.0, 30.0))).on_hover_text("Less").clicked() { out = Some((value - 1).max(*range.start())); }
            ui.add_sized([86.0, 30.0], egui::Label::new(RichText::new(format!("{value} {unit}")).monospace()));
            if ui.add(egui::Button::new(RichText::new("+").strong().color(accent())).frame(false).min_size(Vec2::new(32.0, 30.0))).on_hover_text("More").clicked() { out = Some((value + 1).min(*range.end())); }
        });
    });
    out
}

/// A single-line text field in the LCD style. Returns the response so callers can see Enter and focus.
pub fn lcd_edit(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> egui::Response {
    ui.add(egui::TextEdit::singleline(text).hint_text(hint).desired_width(width).text_color(c(theme::LCD_INK)).background_color(c(theme::LCD)).margin(Margin::symmetric(10, 8)))
}

/// A round icon button. `icon` is one of "play", "pause", "prev", "next", "heart", "heart-on", "share"; the icons are drawn
/// as shapes (not font glyphs) so they look the same on every system. Returns true when clicked.
pub fn round_button(ui: &mut Ui, icon: &str, size: f32, filled: bool, tip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let bg = if filled { accent() } else if resp.hovered() { c(theme::EDGE) } else { Color32::TRANSPARENT };
    let p = ui.painter();
    p.rect(rect, CornerRadius::same(255), bg, Stroke::NONE, StrokeKind::Inside);
    let fg = if filled { c(theme::ON_ACCENT) } else { ink() };
    let (ctr, s) = (rect.center(), size * 0.20);
    let tri = |cx: f32, dir: f32, h: f32| p.add(egui::Shape::convex_polygon(vec![egui::pos2(cx - dir * h * 0.8, ctr.y - h), egui::pos2(cx - dir * h * 0.8, ctr.y + h), egui::pos2(cx + dir * h * 0.9, ctr.y)], fg, Stroke::NONE));
    match icon {
        "play" => { tri(ctr.x + s * 0.15, 1.0, s * 1.05); }
        "pause" => { for dx in [-0.6f32, 0.6] { p.rect_filled(Rect::from_center_size(egui::pos2(ctr.x + dx * s, ctr.y), Vec2::new(s * 0.7, s * 2.1)), CornerRadius::same(1), fg); } }
        "prev" => { p.rect_filled(Rect::from_center_size(egui::pos2(ctr.x - s * 1.0, ctr.y), Vec2::new(s * 0.45, s * 1.9)), CornerRadius::same(1), fg); tri(ctr.x + s * 0.25, -1.0, s * 0.95); }
        "next" => { p.rect_filled(Rect::from_center_size(egui::pos2(ctr.x + s * 1.0, ctr.y), Vec2::new(s * 0.45, s * 1.9)), CornerRadius::same(1), fg); tri(ctr.x - s * 0.25, 1.0, s * 0.95); }
        "share" => {
            let st = Stroke::new(2.0, fg);
            p.line_segment([egui::pos2(ctr.x, ctr.y - s * 1.4), egui::pos2(ctr.x, ctr.y + s * 0.6)], st);
            p.line_segment([egui::pos2(ctr.x, ctr.y - s * 1.4), egui::pos2(ctr.x - s * 0.7, ctr.y - s * 0.7)], st);
            p.line_segment([egui::pos2(ctr.x, ctr.y - s * 1.4), egui::pos2(ctr.x + s * 0.7, ctr.y - s * 0.7)], st);
            p.add(egui::Shape::line(vec![egui::pos2(ctr.x - s * 1.2, ctr.y - s * 0.1), egui::pos2(ctr.x - s * 1.2, ctr.y + s * 1.3), egui::pos2(ctr.x + s * 1.2, ctr.y + s * 1.3), egui::pos2(ctr.x + s * 1.2, ctr.y - s * 0.1)], st));
        }
        "heart" | "heart-on" => {
            let on = icon == "heart-on";
            let col = if on { accent() } else { fg };
            let pts: Vec<egui::Pos2> = (0..48).map(|i| {
                let t = i as f32 / 48.0 * std::f32::consts::TAU;
                let (x, y) = (16.0 * t.sin().powi(3), 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos());
                egui::pos2(ctr.x + x * s * 0.115 * 2.0, ctr.y - y * s * 0.115 * 2.0 + s * 0.2)
            }).collect();
            if on {
                // Filled: two round lobes and a point, each convex.
                p.circle_filled(egui::pos2(ctr.x - s * 0.62, ctr.y - s * 0.35), s * 0.72, col);
                p.circle_filled(egui::pos2(ctr.x + s * 0.62, ctr.y - s * 0.35), s * 0.72, col);
                p.add(egui::Shape::convex_polygon(vec![egui::pos2(ctr.x - s * 1.3, ctr.y - s * 0.05), egui::pos2(ctr.x + s * 1.3, ctr.y - s * 0.05), egui::pos2(ctr.x, ctr.y + s * 1.45)], col, Stroke::NONE));
            } else {
                p.add(egui::Shape::closed_line(pts, Stroke::new(2.0, col)));
            }
        }
        other => { p.text(ctr, egui::Align2::CENTER_CENTER, other, egui::FontId::proportional(size * 0.35), fg); }
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    resp.on_hover_text(tip).clicked()
}

pub fn clock(seconds: f64) -> String { let t = seconds.max(0.0) as u64; format!("{}:{:02}", t / 60, t % 60) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clocks_read_like_a_player() { assert_eq!(clock(0.0), "0:00"); assert_eq!(clock(61.9), "1:01"); assert_eq!(clock(-3.0), "0:00"); assert_eq!(clock(185.0), "3:05"); }
}
