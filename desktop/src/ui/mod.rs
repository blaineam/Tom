//! The window: a navigation rail (Melody, Composer, Radio, Songs), the screen, a mini player for what plays while you
//! are on another screen, the Share and export window, and the keyboard. Everything it does goes through [`Model`],
//! which has its own tests; this layer is checked for not panicking on every screen (a headless egui pass in
//! `tests/ui.rs`) and then by eye on the CI runners and the Hank guest, never on the host Mac.
pub mod composer;
pub mod melody;
pub mod piano;
pub mod plus;
pub mod radio;
pub mod songs;
pub mod widgets;

use crate::links;
use crate::model::{Model, Tab};
use crate::plus::Extra;
use crate::theme;
use egui::{Key, Modifiers, RichText, Ui};
use std::path::{Path, PathBuf};
use widgets::*;

/// What the window asks the OS for. A trait so tests (and the headless QA scenes) never open a real dialog.
pub trait Dialogs {
    /// Ask where to save a file; `None` when cancelled.
    fn save_file(&self, file_name: &str, extension: &str, dir: &Path) -> Option<PathBuf>;
    /// Ask for a folder to put several files in; `None` when cancelled.
    fn pick_folder(&self, dir: &Path) -> Option<PathBuf>;
}

/// Window-only state: text being typed, what is selected in a picker, rename in progress.
pub struct UiState {
    pub seed_text: String,
    pub seed_focused: bool,
    pub make_tag: String,
    pub make_style: String,
    pub make_length: String,
    pub link_text: String,
    pub focus_link: bool,
    pub renaming: Option<(String, String)>,
    pub new_style: String,
    pub new_length: String,
    /// Shown above the mini player when there is no usable sound device.
    pub audio_error: Option<String>,
    /// A Tom Plus key being typed or pasted.
    pub plus_key: String,
}

impl UiState {
    pub fn new(m: &Model) -> UiState {
        UiState { seed_text: m.recipe.tag.clone(), seed_focused: false, make_tag: String::new(), make_style: String::new(), make_length: "full".into(), link_text: String::new(), focus_link: false,
            renaming: None, new_style: String::new(), new_length: "full".into(), audio_error: None, plus_key: String::new() }
    }
}

pub struct Shell { pub model: Model, pub ui: UiState, pub dialogs: Box<dyn Dialogs> }

impl Shell {
    pub fn new(model: Model, dialogs: Box<dyn Dialogs>) -> Shell { let ui = UiState::new(&model); Shell { model, ui, dialogs } }
}

pub fn install(ctx: &egui::Context) { widgets::install(ctx); }

fn tab_name(t: Tab) -> &'static str { match t { Tab::Melody => "Melody", Tab::Composer => "Composer", Tab::Radio => "Radio", Tab::Songs => "Songs" } }

/// One frame of the whole window.
pub fn draw(ui: &mut Ui, sh: &mut Shell) {
    let ctx = ui.ctx().clone();
    sh.model.poll();
    keys(&ctx, sh);
    rail(ui, sh);
    mini_player(ui, sh);
    egui::CentralPanel::default().frame(egui::Frame::new().fill(c(theme::BODY)).inner_margin(egui::Margin::symmetric(20, 12))).show(ui, |ui| {
        // Cap the content width, but never wider than the panel: `set_max_width` alone overflows a narrow window.
        ui.set_max_width(ui.available_width().min(1180.0));
        ui.horizontal(|ui| { ui.label(RichText::new(tab_name(sh.model.tab)).size(22.0).strong()); });
        ui.add_space(4.0);
        match sh.model.tab {
            Tab::Melody => melody::show(ui, &mut sh.model, &mut sh.ui),
            Tab::Composer => composer::show(ui, &mut sh.model, &mut sh.ui),
            Tab::Radio => radio::show(ui, &mut sh.model, &mut sh.ui),
            Tab::Songs => songs::show(ui, &mut sh.model, &mut sh.ui),
        }
    });
    export_window(&ctx, sh);
    plus::window(&ctx, sh);
    if sh.model.busy() || sh.model.transport.is_playing() { ctx.request_repaint_after(std::time::Duration::from_millis(50)); }
}

fn rail(ui: &mut Ui, sh: &mut Shell) {
    egui::Panel::left("rail").exact_size(150.0).frame(egui::Frame::new().fill(c(theme::PANEL)).inner_margin(egui::Margin::same(12))).show(ui, |ui| {
        ui.add_space(4.0);
        ui.label(RichText::new("Tom").size(26.0).strong().color(accent()));
        ui.label(RichText::new("music machine").small().color(muted()));
        ui.add_space(14.0);
        for (t, key) in [(Tab::Melody, "1"), (Tab::Composer, "2"), (Tab::Radio, "3"), (Tab::Songs, "4")] {
            let on = sh.model.tab == t;
            let b = egui::Button::new(RichText::new(tab_name(t)).strong().size(15.0).color(if on { c(theme::ON_ACCENT) } else { ink() }))
                .fill(if on { accent() } else { egui::Color32::TRANSPARENT }).corner_radius(egui::CornerRadius::same(10)).min_size(egui::vec2(ui.available_width(), 38.0));
            let r = ui.add(b);
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, tab_name(t)));
            if r.on_hover_text(format!("{}  (Ctrl+{key})", tab_name(t))).clicked() { sh.model.tab = t; }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            ui.label(RichText::new(format!("v{} · engine {}", env!("CARGO_PKG_VERSION"), crate::engine::version())).small().color(muted()));
            let mut v = sh.model.transport.volume();
            ui.spacing_mut().slider_width = ui.available_width() - 8.0;
            if ui.add(egui::Slider::new(&mut v, 0.0..=1.0).show_value(false)).on_hover_text("Volume").changed() { sh.model.transport.set_volume(v); }
            ui.label(RichText::new("Volume").small().color(muted()));
            if sh.model.plus.is_offered() { ui.add_space(6.0); if soft(ui, "Tom Plus") { sh.model.show_plus(None); } }
        });
    });
}

fn mini_player(ui: &mut Ui, sh: &mut Shell) {
    let m = &mut sh.model;
    let cur = m.transport.current();
    let show = cur.is_some() && m.source != m.tab;
    if sh.ui.audio_error.is_none() && !show { return; }
    egui::Panel::bottom("mini").frame(egui::Frame::new().fill(c(theme::PANEL2)).inner_margin(egui::Margin::symmetric(16, 8))).show(ui, |ui| {
        if let Some(e) = sh.ui.audio_error.clone() { error_line(ui, &e); }
        let Some(cur) = cur else { return };
        if !show { return; }
        ui.horizontal(|ui| {
            if round_button(ui, if m.transport.is_playing() { "pause" } else { "play" }, 36.0, true, if m.transport.is_playing() { "Pause" } else { "Play" }) { m.transport.toggle(); }
            ui.vertical(|ui| {
                ui.label(RichText::new(&cur.song.title).strong());
                ui.label(RichText::new(format!("{} · {} / {}", m.subtitle, clock(m.transport.position()), clock(cur.seconds))).small().color(muted()));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if soft(ui, "Go to") { m.tab = m.source; } });
        });
    });
}

fn export_window(ctx: &egui::Context, sh: &mut Shell) {
    let Some(r) = sh.model.exporting.clone() else { return };
    let mut open = true;
    let mut close = false;
    egui::Window::new("Share and export").open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        ui.set_width(440.0);
        ui.label(RichText::new(&r.song.title).size(18.0).strong());
        ui.label(RichText::new(format!("{} · {} {} · {} bpm · {}", sh.model.style_name(&r.song.style), r.song.key, r.song.mode, r.song.bpm.round() as i64, clock(r.seconds))).small().color(muted()));
        ui.add_space(6.0);
        label(ui, "Link");
        let mut url = sh.model.share_url(&r);
        ui.add(egui::TextEdit::singleline(&mut url).desired_width(f32::INFINITY).text_color(c(theme::LCD_INK)).background_color(c(theme::LCD)));
        ui.horizontal(|ui| {
            if primary(ui, "Copy link") { ui.ctx().copy_text(url.clone()); sh.model.export_status = Some("Link copied.".into()); }
            let saved = sh.model.library.contains(&r.song.link);
            if soft(ui, if saved { "Saved" } else { "Save to Songs" }) { sh.model.toggle_saved(&r.song.link, &r.song.title, &r.song.style); }
        });
        ui.add_space(6.0);
        label(ui, "Files");
        ui.horizontal(|ui| {
            for (midi, text, ext) in [(false, "Save WAV…", "wav"), (true, "Save MIDI…", "mid")] {
                if soft(ui, text) {
                    let def = sh.model.default_export_path(&r, midi);
                    let name = def.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| format!("Tom.{ext}"));
                    let dir = def.parent().map(Path::to_path_buf).unwrap_or_default();
                    if let Some(p) = sh.dialogs.save_file(&name, ext, &dir) { let _ = sh.model.export_to(&r, midi, &p); }
                }
            }
        });
        if sh.model.plus.is_offered() { ui.add_space(6.0); plus_exports(ui, sh, &r); }
        if let Some(x) = sh.model.extra_busy { ui.horizontal(|ui| { ui.spinner(); note(ui, &format!("Preparing {}…", x.name().to_lowercase())); }); }
        if let Some(s) = sh.model.export_status.clone() { note(ui, &s); }
        ui.add_space(4.0);
        if soft(ui, "Close") { close = true; }
    });
    if !open || close { sh.model.exporting = None; sh.model.export_status = None; }
}

/// The Tom Plus exports, under the free ones. Locked buttons open the Plus screen.
fn plus_exports(ui: &mut Ui, sh: &mut Shell, r: &std::sync::Arc<crate::engine::Rendered>) {
    let open = sh.model.plus.is_unlocked();
    let idle = sh.model.extra_busy.is_none();
    ui.separator();
    ui.horizontal(|ui| { label(ui, "Tom Plus"); note(ui, "optional"); });
    let wanted = |ui: &mut Ui, sh: &mut Shell, extra: Extra, text: &str| {
        let text = if open { text.to_string() } else { format!("{text}  (locked)") };
        ui.add_enabled_ui(idle, |ui| soft(ui, &text)).inner.then(|| if open { export_extra(sh, r, extra) } else { sh.model.show_plus(Some(extra)) });
    };
    ui.horizontal(|ui| {
        let (min, sec) = sh.model.exact;
        if let Some(v) = stepper(ui, min, 0..=30, "min") { sh.model.exact.0 = v; }
        ui.push_id("exact-sec", |ui| if let Some(v) = stepper(ui, sec, 0..=55, "sec") { sh.model.exact.1 = if v > sec { (sec + 5).min(55) } else { (sec - 5).max(0) }; });
    });
    ui.horizontal_wrapped(|ui| {
        let (min, sec) = sh.model.exact;
        wanted(ui, sh, Extra::ExactLength, &format!("Make it {min}:{sec:02}…"));
        wanted(ui, sh, Extra::Loop, "Seamless loop…");
        wanted(ui, sh, Extra::Wav24, "24-bit WAV…");
        wanted(ui, sh, Extra::Stems, "Stems…");
    });
}
fn export_extra(sh: &mut Shell, r: &std::sync::Arc<crate::engine::Rendered>, extra: Extra) {
    let dir = crate::store::export_dir();
    let to = if extra == Extra::Stems { sh.dialogs.pick_folder(&dir) } else { sh.dialogs.save_file(&sh.model.extra_file_name(r, &sh.model.extra_label(extra)), "wav", &dir) };
    if let Some(p) = to { sh.model.export_extra(r, extra, &p); }
}

/// Keyboard: space plays and pauses; N rolls a new melody; arrows seek and nudge the volume; Ctrl+1 to 4 switch screen;
/// Ctrl+Left and Ctrl+Right are Radio's previous and next; Ctrl+S saves; Ctrl+E exports; Ctrl+O opens a link;
/// pasting a Tom link anywhere opens it. None of these fire while you are typing in a field.
fn keys(ctx: &egui::Context, sh: &mut Shell) {
    let typing = ctx.egui_wants_keyboard_input();
    let m = &mut sh.model;
    let ctrl = Modifiers::COMMAND;
    for (k, t) in [(Key::Num1, Tab::Melody), (Key::Num2, Tab::Composer), (Key::Num3, Tab::Radio), (Key::Num4, Tab::Songs)] {
        if ctx.input_mut(|i| i.consume_key(ctrl, k)) { m.tab = t; }
    }
    if ctx.input_mut(|i| i.consume_key(ctrl, Key::O)) { m.tab = Tab::Songs; sh.ui.focus_link = true; }
    if ctx.input_mut(|i| i.consume_key(ctrl, Key::E)) { if let Some(r) = m.current() { m.exporting = Some(r); m.export_status = None; } }
    if ctx.input_mut(|i| i.consume_key(ctrl, Key::S)) { if let Some(r) = m.current() { m.toggle_saved(&r.song.link, &r.song.title, &r.song.style); } }
    if ctx.input_mut(|i| i.consume_key(ctrl, Key::ArrowRight)) { m.radio_next(); }
    if ctx.input_mut(|i| i.consume_key(ctrl, Key::ArrowLeft)) { m.radio_previous(); }
    let pasted: Vec<String> = ctx.input(|i| i.events.iter().filter_map(|e| if let egui::Event::Paste(t) = e { Some(t.clone()) } else { None }).collect());
    if !typing {
        for t in pasted { if links::is_ours(&t) || t.trim_start().starts_with('#') { m.open_link(&t, false); } }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Space)) { m.toggle_current(); }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::N)) && m.tab == Tab::Melody { m.new_melody(); }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowRight)) && m.transport.current().is_some() { let t = m.transport.position(); m.transport.seek(t + 5.0); }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowLeft)) && m.transport.current().is_some() { let t = m.transport.position(); m.transport.seek(t - 5.0); }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) { let v = m.transport.volume(); m.transport.set_volume(v + 0.05); }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) { let v = m.transport.volume(); m.transport.set_volume(v - 0.05); }
    }
}
