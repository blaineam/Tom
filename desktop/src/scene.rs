//! Fixed, silent, deterministic screens for the screenshot and QA runs on the CI runners and in the Hank guest
//! (`tom --silent --scene melody|composer|radio|songs`). The same four scenes as Apple's `-TomScene`.
use crate::engine;
use crate::model::{Model, Tab};

pub const SCENES: [&str; 4] = ["melody", "composer", "radio", "songs"];

/// Set up a scene. Returns false for an unknown name. Silent scenes zero the volume first.
pub fn apply(m: &mut Model, scene: &str, silent: bool, style: Option<&str>, station: Option<&str>) -> bool {
    if !SCENES.contains(&scene) { return false; }
    if silent { m.transport.set_volume(0.0); }
    match scene {
        "melody" => { m.tab = Tab::Melody; m.set_tag("sunset-drive"); }
        "composer" => {
            if let Ok(s) = engine::song_from_tag("golden-hour", "short", Some(style.unwrap_or("pop")), None, 0.0, 3) { m.edit_song(&s); }
            m.selected_block = m.blueprint.as_ref().and_then(|b| b.blocks().into_iter().find(|x| x.kind() == "chorus")).map(|b| b.id().to_string());
            m.tab = Tab::Composer;
            m.render_composer(true);
        }
        "radio" => {
            m.tab = Tab::Radio;
            if let Some(st) = m.catalog.stations.iter().find(|s| s.id == station.unwrap_or("jazz")).cloned() { m.tune_with_seed(st, "screenshots"); }
        }
        _ => {
            m.tab = Tab::Songs;
            for (tag, style) in [("moonlit-harbor", "lofi"), ("quiet-owl-7", "jazz"), ("neon-tide-3", "synthwave")] {
                if let Ok(s) = engine::song_from_tag(tag, "short", Some(style), None, 0.0, 3) { m.library.save(&s.link, &s.title, &s.style); }
            }
        }
    }
    true
}
