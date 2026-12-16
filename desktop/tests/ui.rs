//! A headless egui pass over every screen: no window, no GPU, no sound. It proves each screen draws real content at
//! small and large sizes with real songs, that the keyboard shortcuts switch screens and play, and that the QA scenes
//! open. How it looks is checked on the CI runners and in the Hank guest.
use egui::{Event, Key, Modifiers, RawInput, Rect};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tom_desktop::model::{Model, Tab};
use tom_desktop::scene;
use tom_desktop::ui::{self, Dialogs, Shell};

struct NoDialogs;
impl Dialogs for NoDialogs { fn save_file(&self, _: &str, _: &str, _: &Path) -> Option<PathBuf> { None } }

fn shell(name: &str) -> Shell {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let mut m = Model::new(&d, Arc::new(|| {}));
    m.melody_debounce = Duration::ZERO;
    m.compose_debounce = Duration::ZERO;
    assert!(m.settle(Duration::from_secs(60)));
    m.transport.set_volume(0.0);
    Shell::new(m, Box::new(NoDialogs))
}

fn frame(ctx: &egui::Context, sh: &mut Shell, w: f32, h: f32, events: Vec<Event>) -> usize {
    let input = RawInput { screen_rect: Some(Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(w, h))), events, ..Default::default() };
    let out = ctx.run_ui(input, |ui| ui::draw(ui, sh));
    let n = out.shapes.len();
    out.drop_without_applying_deltas();
    n
}
fn key(k: Key, mods: Modifiers) -> Vec<Event> {
    vec![Event::Key { key: k, physical_key: Some(k), pressed: true, repeat: false, modifiers: mods }, Event::Key { key: k, physical_key: Some(k), pressed: false, repeat: false, modifiers: mods }]
}
fn ctx() -> egui::Context { let c = egui::Context::default(); ui::install(&c); c }
fn settle(sh: &mut Shell) { assert!(sh.model.settle(Duration::from_secs(120))); }

#[test]
fn every_screen_draws_content_at_small_and_large_sizes() {
    let mut sh = shell("ui-screens");
    let ctx = ctx();
    sh.model.compose_new(Some("pop"), "short");
    settle(&mut sh);
    sh.model.selected_block = sh.model.blueprint.as_ref().and_then(|b| b.blocks().first().map(|x| x.id().to_string()));
    sh.model.open_link("tom://radio/lofi", false);
    settle(&mut sh);
    sh.model.build("garden-rain", Some("jazz"), "short");
    settle(&mut sh);
    sh.model.library.save("#song:a", "Saved A", "pop");
    for tab in [Tab::Melody, Tab::Composer, Tab::Radio, Tab::Songs] {
        sh.model.tab = tab;
        for (w, h) in [(800.0, 560.0), (1100.0, 780.0), (1600.0, 1000.0)] {
            for _ in 0..3 { assert!(frame(&ctx, &mut sh, w, h, vec![]) > 20, "{tab:?} at {w}x{h} drew almost nothing"); }
        }
    }
    // The selected-hit inspector, the empty composer, the export window and the mini player.
    let hit = sh.model.blueprint.as_ref().unwrap().blocks().last().unwrap().id().to_string();
    sh.model.selected_block = Some(hit);
    sh.model.tab = Tab::Composer;
    frame(&ctx, &mut sh, 1100.0, 780.0, vec![]);
    sh.model.exporting = sh.model.opened.clone();
    sh.model.tab = Tab::Melody; // not the source: the mini player shows
    frame(&ctx, &mut sh, 1100.0, 780.0, vec![]);
    frame(&ctx, &mut sh, 1100.0, 780.0, vec![]);
    sh.model.exporting = None;
    sh.model.clear_composer();
    sh.model.tab = Tab::Composer;
    frame(&ctx, &mut sh, 1100.0, 780.0, vec![]);
    sh.ui.audio_error = Some("No sound device was found.".into());
    frame(&ctx, &mut sh, 1100.0, 780.0, vec![]);
}

#[test]
fn the_keyboard_switches_screens_plays_and_nudges_volume() {
    let mut sh = shell("ui-keys");
    let ctx = ctx();
    frame(&ctx, &mut sh, 1100.0, 780.0, vec![]);
    for (k, t) in [(Key::Num2, Tab::Composer), (Key::Num3, Tab::Radio), (Key::Num4, Tab::Songs), (Key::Num1, Tab::Melody)] {
        frame(&ctx, &mut sh, 1100.0, 780.0, key(k, Modifiers::COMMAND));
        assert_eq!(sh.model.tab, t);
    }
    frame(&ctx, &mut sh, 1100.0, 780.0, key(Key::Space, Modifiers::NONE));
    assert!(sh.model.transport.is_playing(), "space plays the melody");
    frame(&ctx, &mut sh, 1100.0, 780.0, key(Key::Space, Modifiers::NONE));
    assert!(!sh.model.transport.is_playing(), "and pauses it");
    sh.model.transport.set_volume(0.5);
    frame(&ctx, &mut sh, 1100.0, 780.0, key(Key::ArrowUp, Modifiers::NONE));
    assert!((sh.model.transport.volume() - 0.55).abs() < 1e-6);
    frame(&ctx, &mut sh, 1100.0, 780.0, key(Key::ArrowDown, Modifiers::NONE));
    assert!((sh.model.transport.volume() - 0.5).abs() < 1e-6);
    let old = sh.model.recipe.tag.clone();
    frame(&ctx, &mut sh, 1100.0, 780.0, key(Key::N, Modifiers::NONE));
    settle(&mut sh);
    assert_ne!(sh.model.recipe.tag, old, "N rolls a new melody");
    // Ctrl+O goes to Songs and asks for the link box to take focus.
    frame(&ctx, &mut sh, 1100.0, 780.0, key(Key::O, Modifiers::COMMAND));
    assert_eq!(sh.model.tab, Tab::Songs);
    // Ctrl+S saves what is playing; again removes it.
    sh.model.transport.play();
    let link = sh.model.current().unwrap().song.link.clone();
    frame(&ctx, &mut sh, 1100.0, 780.0, key(Key::S, Modifiers::COMMAND));
    assert!(sh.model.library.contains(&link));
    frame(&ctx, &mut sh, 1100.0, 780.0, key(Key::S, Modifiers::COMMAND));
    assert!(!sh.model.library.contains(&link));
    // Ctrl+E opens the export window.
    frame(&ctx, &mut sh, 1100.0, 780.0, key(Key::E, Modifiers::COMMAND));
    assert!(sh.model.exporting.is_some());
}

#[test]
fn pasting_a_tom_link_anywhere_opens_it_and_other_text_is_left_alone() {
    let mut sh = shell("ui-paste");
    let ctx = ctx();
    frame(&ctx, &mut sh, 1100.0, 780.0, vec![Event::Paste("https://wemiller.com/tools/tom/app/#song:quiet-owl-7&length=short".into())]);
    settle(&mut sh);
    assert!(sh.model.opened.as_ref().is_some_and(|o| o.song.link.starts_with("#song:quiet-owl-7")));
    let before = sh.model.recipe.tag.clone();
    frame(&ctx, &mut sh, 1100.0, 780.0, vec![Event::Paste("some random clipboard text".into())]);
    settle(&mut sh);
    assert_eq!(sh.model.recipe.tag, before);
}

#[test]
fn every_qa_scene_opens_and_draws() {
    let ctx = ctx();
    for name in scene::SCENES {
        let mut sh = shell(&format!("ui-scene-{name}"));
        assert!(scene::apply(&mut sh.model, name, true, None, None), "{name}");
        settle(&mut sh);
        assert_eq!(sh.model.transport.volume(), 0.0, "silent scenes are silent");
        for _ in 0..3 { assert!(frame(&ctx, &mut sh, 1100.0, 780.0, vec![]) > 20, "{name}"); }
    }
    let mut sh = shell("ui-scene-none");
    assert!(!scene::apply(&mut sh.model, "nope", true, None, None));
}

/// At 1280 wide (and the minimum window width) nothing may be laid out past the right edge: the Linux CI screenshot
/// once showed the Radio station cards and the on-air card cut off.
#[test]
fn nothing_is_laid_out_past_the_right_edge() {
    let mut sh = shell("ui-fit");
    let ctx = ctx();
    sh.model.open_link("tom://radio/rock", false);
    settle(&mut sh);
    sh.model.library.save("#song:a", "Saved A", "pop");
    for tab in [Tab::Melody, Tab::Composer, Tab::Radio, Tab::Songs] {
        sh.model.tab = tab;
        for (w, h) in [(1280.0_f32, 900.0_f32), (1100.0, 780.0), (760.0, 540.0)] {
            let mut worst = 0.0_f32;
            for _ in 0..3 {
                let input = RawInput { screen_rect: Some(Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(w, h))), ..Default::default() };
                let out = ctx.run_ui(input, |ui| ui::draw(ui, &mut sh));
                for s in &out.shapes {
                    worst = worst.max(s.shape.visual_bounding_rect().right());
                }
                out.drop_without_applying_deltas();
            }
            assert!(worst <= w + 0.5, "{tab:?} at {w}x{h}: content reaches x={worst}, past the {w} wide window");
        }
    }
}
