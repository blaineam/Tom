// No console window behind the app on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! Tom for Windows and Linux. Usage: `tom [link-or-tag] [--silent] [--scene melody|composer|radio|songs]`.
//! A link argument (a `tom:` link from the OS protocol handler, a share URL, a `#tag`) opens and plays it.
use eframe::egui;
use std::sync::Arc;
use tom_desktop::audio::Output;
use tom_desktop::licence::{self, http::Https, Manager, Setup};
use tom_desktop::media::Media;
use tom_desktop::model::Model;
use tom_desktop::ui::{self, Dialogs, Shell};
use tom_desktop::{links, plus, scene, store};

struct Native;
impl Dialogs for Native {
    fn save_file(&self, file_name: &str, extension: &str, dir: &std::path::Path) -> Option<std::path::PathBuf> {
        rfd::FileDialog::new().set_file_name(file_name).add_filter(extension.to_uppercase(), &[extension]).set_directory(dir).save_file()
    }
    fn pick_folder(&self, dir: &std::path::Path) -> Option<std::path::PathBuf> { rfd::FileDialog::new().set_directory(dir).pick_folder() }
}

/// Tom Plus, in a build whose release switch is on. (A debug build can look at it early with `TOM_PLUS=sale`, or with
/// everything unlocked with `TOM_PLUS=1`, as on Apple.)
fn plus_setup(model: &mut Model, repaint: Arc<dyn Fn() + Send + Sync>) {
    let preview = if cfg!(debug_assertions) { std::env::var("TOM_PLUS").unwrap_or_default() } else { String::new() };
    if preview == "1" { model.plus = plus::Plus::new(true, Box::new(Unlocked)); return; }
    if !plus::on_sale() && preview != "sale" { return; }
    let over = std::env::var("LICENSING_ENV").ok();
    let made = licence::endpoint(over.as_deref()).and_then(|(base, keys)| Manager::new(Setup {
        app: licence::APP.into(), base, keys, http: Box::new(Https), file: model.dir.join("plus.json"),
        changed: Box::new(move || repaint()), now: Box::new(|| store::now_secs() as i64),
    }));
    match made { Ok(m) => model.sell_plus(m), Err(e) => eprintln!("Tom Plus is off: {e}") }
}
struct Unlocked;
impl plus::Entitlement for Unlocked { fn is_unlocked(&self) -> bool { cfg!(debug_assertions) } }

struct App {
    shell: Shell,
    output: Option<Output>,
    media: Option<Media>,
    retry_audio_at: Option<std::time::Instant>,
}

impl App {
    fn open_audio(&mut self) {
        match Output::start(self.shell.model.transport.clone()) {
            Ok(o) => { self.output = Some(o); self.shell.ui.audio_error = None; self.retry_audio_at = None; }
            Err(e) => { self.output = None; self.shell.ui.audio_error = Some(e); self.retry_audio_at = Some(std::time::Instant::now() + std::time::Duration::from_secs(3)); }
        }
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.output.as_ref().is_some_and(Output::lost) { self.open_audio(); }
        if self.output.is_none() && self.retry_audio_at.is_some_and(|t| std::time::Instant::now() >= t) { self.open_audio(); }
        if let Some(media) = self.media.as_mut() {
            let cmds = media.apply(&mut self.shell.model);
            if cmds.contains(&tom_desktop::media::Cmd::Raise) { ctx.send_viewport_cmd(egui::ViewportCommand::Focus); }
            media.publish(&self.shell.model);
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) { ui::draw(ui, &mut self.shell); }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let silent = args.iter().any(|a| a == "--silent");
    let flag = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let (scene_name, style, station) = (flag("--scene"), flag("--style"), flag("--station"));
    let link = links::from_args(args.clone());
    let dir = store::data_dir();

    let mut viewport = egui::ViewportBuilder::default().with_title("Tom").with_app_id("tom").with_inner_size([1100.0, 780.0]).with_min_inner_size([760.0, 540.0]);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../packaging/assets/icon-256.png")) { viewport = viewport.with_icon(Arc::new(icon)); }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native("Tom", options, Box::new(move |cc| {
        ui::install(&cc.egui_ctx);
        let ctx = cc.egui_ctx.clone();
        let repaint: Arc<dyn Fn() + Send + Sync> = Arc::new(move || ctx.request_repaint());
        let mut model = Model::new(&dir, repaint.clone());
        plus_setup(&mut model, repaint);
        if silent { model.transport.set_volume(0.0); }
        if let Some(s) = &scene_name { if !scene::apply(&mut model, s, silent, style.as_deref(), station.as_deref()) { eprintln!("Unknown scene \"{s}\"; use one of {:?}", scene::SCENES); } }
        else if let Some(l) = &link { model.open_link(l, false); }
        let hwnd = hwnd_of(cc);
        // Silent QA runs skip the OS media controls so they never touch the user's session.
        let media = if silent { None } else { Media::new(hwnd, cc.egui_ctx.clone()) };
        let mut app = App { shell: Shell::new(model, Box::new(Native)), output: None, media, retry_audio_at: None };
        app.open_audio();
        Ok(Box::new(app))
    }))
}

#[cfg(windows)]
fn hwnd_of(cc: &eframe::CreationContext<'_>) -> Option<*mut std::ffi::c_void> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match cc.window_handle().ok()?.as_raw() { RawWindowHandle::Win32(h) => Some(h.hwnd.get() as *mut std::ffi::c_void), _ => None }
}
#[cfg(not(windows))]
fn hwnd_of(_cc: &eframe::CreationContext<'_>) -> Option<*mut std::ffi::c_void> { None }
