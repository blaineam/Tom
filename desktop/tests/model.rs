//! The app model against the real engine: every screen's behaviour without a window or a sound card. The transport is
//! driven by hand (`fill`), the way the sound card would, so Radio's hand-over between songs is exercised too.
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tom_desktop::engine::{self, Shared};
use tom_desktop::model::{Model, Tab};

fn dir(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn model(name: &str) -> Model {
    let mut m = Model::new(&dir(name), Arc::new(|| {}));
    m.melody_debounce = Duration::ZERO;
    m.compose_debounce = Duration::ZERO;
    assert!(m.settle(Duration::from_secs(60)), "start-up render");
    m
}
fn settle(m: &mut Model) { assert!(m.settle(Duration::from_secs(120)), "workers did not finish"); }
/// What the sound card does: pull audio until `frames` have been consumed.
fn consume(m: &Model, frames: usize) { let mut buf = vec![0.0f32; 44100 * 2]; let mut left = frames; while left > 0 { let n = left.min(44100); m.transport.fill(&mut buf[..n * 2], 2, 44100); left -= n; } }

#[test]
fn it_starts_with_a_melody_ready_and_silent() {
    let m = model("start");
    assert!(m.melody.is_some() && m.melody_error.is_none());
    assert!(!m.transport.is_playing(), "nothing plays until asked");
    assert_eq!(m.catalog.styles.len(), 13);
    assert!(m.catalog.stations.len() >= 14);
    assert!(m.block_types.iter().any(|t| t.0 == "chorus"));
}

#[test]
fn the_melody_machine_plays_loops_and_follows_the_dials() {
    let mut m = model("melody");
    m.set_tag("sunset-drive");
    settle(&mut m);
    assert_eq!(m.recipe.tag, "sunset-drive");
    assert!(m.transport.is_playing() && m.source == Tab::Melody);
    let first = m.melody.clone().unwrap().song.link.clone();
    // Looping: play two full passes and it is still going and never reports an end.
    let secs = m.melody.as_ref().unwrap().seconds;
    consume(&m, (secs * 44100.0 * 2.0) as usize);
    assert!(m.transport.is_playing());
    assert_eq!(m.transport.finished(), 0);
    // A dial re-renders and swaps the song under the playhead without stopping.
    m.edit_recipe(|r| r.bpm = 91);
    settle(&mut m);
    assert_ne!(m.melody.as_ref().unwrap().song.link, first);
    assert!(m.melody.as_ref().unwrap().song.link.contains("bpm=91"));
    assert!(m.transport.is_playing());
    // The last dial is what the state file keeps.
    let again = Model::new(&m.dir.clone(), Arc::new(|| {}));
    assert_eq!(again.recipe.bpm, 91);
    assert_eq!(again.recipe.tag, "sunset-drive");
    // Reset puts the dials back for the seed.
    m.reset_dials();
    settle(&mut m);
    assert_ne!(m.recipe.bpm, 91);
    // Choosing a style takes its key, mode and tempo.
    m.choose_style("jazz");
    settle(&mut m);
    let jazz = m.catalog.styles.iter().find(|s| s.id == "jazz").unwrap().clone();
    assert_eq!((m.recipe.style.as_str(), m.recipe.key.as_str(), m.recipe.bpm), ("jazz", jazz.key.as_str(), jazz.bpm.round() as i64));
    // New melody rolls a new seed and plays it.
    let old = m.recipe.tag.clone();
    m.new_melody();
    settle(&mut m);
    assert_ne!(m.recipe.tag, old);
    assert!(m.transport.is_playing());
}

#[test]
fn a_flurry_of_dial_changes_ends_on_the_last_one() {
    let mut m = model("flurry");
    for bpm in [70, 80, 90, 100, 110] { m.render_melody(false); m.recipe.bpm = bpm; }
    m.render_melody(false);
    settle(&mut m);
    assert!(m.melody.as_ref().unwrap().song.link.contains("bpm=110"), "{}", m.melody.as_ref().unwrap().song.link);
}

#[test]
fn links_open_the_same_way_whatever_they_look_like() {
    let mut m = model("links");
    // A whole song by #song: plays on the Songs screen.
    m.open_link("https://wemiller.com/tools/tom/app/#song:quiet-owl-7&length=short&style=jazz", false);
    assert!(m.building);
    settle(&mut m);
    assert!(!m.building && m.source == Tab::Songs && m.transport.is_playing());
    let opened = m.opened.clone().unwrap();
    assert!(opened.song.link.starts_with("#song:quiet-owl-7"));
    assert_eq!(opened.song.style, "jazz");
    // tom:// opens a station.
    m.open_link("tom://radio/lofi", false);
    assert_eq!((m.tab, m.radio.station.as_ref().map(|s| s.id.as_str())), (Tab::Radio, Some("lofi")));
    settle(&mut m);
    assert_eq!(m.source, Tab::Radio);
    // A #tag and a bare phrase both make a melody.
    m.open_link("#sunset-drive&bpm=96", false);
    settle(&mut m);
    assert_eq!((m.tab, m.recipe.bpm), (Tab::Melody, 96));
    m.open_link("moonlit harbor", false);
    settle(&mut m);
    assert_eq!(m.recipe.tag, "moonlit-harbor");
    // Editing a song opens it in the Composer without playing.
    m.open_link("#song:quiet-owl-7&length=short", true);
    settle(&mut m);
    assert_eq!(m.tab, Tab::Composer);
    assert!(m.blueprint.is_some() && m.composed.is_some());
    // Rubbish says so instead of crashing.
    m.message = None;
    m.open_link("#song=not-a-real-song", false);
    settle(&mut m);
    assert!(m.message.is_some(), "an unreadable link must explain itself");
    m.message = None;
    m.open_link("tom://radio/not-a-station", false);
    assert!(m.message.as_deref().unwrap().contains("not-a-station"));
}

#[test]
fn make_a_song_builds_and_plays_a_whole_song() {
    let mut m = model("build");
    m.build("garden-rain", Some("lofi"), "short");
    settle(&mut m);
    let o = m.opened.clone().unwrap();
    assert_eq!(o.song.style, "lofi");
    assert!(o.song.title.to_lowercase().contains("garden"));
    assert!(m.transport.is_playing() && m.source == Tab::Songs);
    // It plays through once and stops, instead of looping.
    consume(&m, (o.seconds * 44100.0) as usize + 100_000);
    assert!(!m.transport.is_playing() && m.transport.finished() == 1);
    m.poll();
    assert_eq!(m.source, Tab::Songs, "a finished song stays put");
    // A blank box surprises.
    m.build("   ", None, "short");
    settle(&mut m);
    assert_ne!(m.opened.as_ref().unwrap().song.link, o.song.link);
    assert!(m.message.is_none());
    m.build("x", Some("not-a-style"), "short");
    assert!(m.message.as_deref().unwrap().contains("Unknown style"));
}

#[test]
fn radio_plays_prepares_the_next_song_and_hands_over_with_no_gap() {
    let mut m = model("radio");
    let st = m.catalog.stations.iter().find(|s| s.id == "jazz").unwrap().clone();
    m.tune(st);
    assert!(m.radio_preparing);
    settle(&mut m);
    let first = m.radio_now.clone().expect("the first song");
    assert!(m.transport.is_playing() && m.source == Tab::Radio && !m.radio_preparing);
    assert_eq!(m.radio.history.len(), 1);
    assert_eq!(m.radio.history[0].link, first.song.link);
    assert!(m.transport.has_queued(), "the next song is prepared while this one plays");
    assert!(!m.radio.can_go_back());
    // The sound card runs off the end of song one: song two follows by itself.
    consume(&m, (first.seconds * 44100.0) as usize + 4410);
    m.poll();
    settle(&mut m);
    assert_eq!(m.radio.index, 1);
    let second = m.radio_now.clone().unwrap();
    assert_ne!(second.song.link, first.song.link);
    assert!(m.transport.is_playing());
    assert_eq!(m.transport.current().unwrap().song.link, second.song.link);
    assert_eq!(m.radio.history.len(), 2);
    assert_eq!(m.subtitle, "Jazz Radio");
    // Previous goes back to song one, next goes on again, history never repeats a song.
    assert!(m.radio.can_go_back());
    m.radio_previous();
    settle(&mut m);
    assert_eq!(m.radio_now.as_ref().unwrap().song.link, first.song.link);
    assert_eq!(m.radio.history.len(), 2);
    m.radio_next();
    settle(&mut m);
    assert_eq!(m.radio_now.as_ref().unwrap().song.link, second.song.link);
    // History replays outside the station's flow.
    m.radio_replay(&first.song.link.clone());
    settle(&mut m);
    assert_eq!(m.transport.current().unwrap().song.link, first.song.link);
    // And survives a restart.
    assert_eq!(Model::new(&m.dir.clone(), Arc::new(|| {})).radio.history.len(), 2);
}

#[test]
fn radio_with_nothing_prepared_asks_for_the_next_song_when_one_ends() {
    let mut m = model("radio-end");
    let st = m.catalog.stations.iter().find(|s| s.id == "mix").unwrap().clone();
    m.tune(st);
    settle(&mut m);
    // Throw the prepared song away, as if the machine were too slow.
    m.transport.queue_next(None);
    let secs = m.radio_now.as_ref().unwrap().seconds;
    consume(&m, (secs * 44100.0) as usize + 4410);
    assert_eq!(m.transport.finished(), 1);
    m.poll();
    settle(&mut m);
    assert_eq!(m.radio.index, 1);
    assert!(m.transport.is_playing());
}

#[test]
fn the_composer_builds_edits_surprises_finishes_and_clears() {
    let mut m = model("composer");
    m.compose_new(Some("pop"), "short");
    settle(&mut m);
    let bp = m.blueprint.clone().unwrap();
    let blocks = bp.blocks();
    assert!(blocks.len() >= 4 && blocks.last().unwrap().kind() == "hit");
    assert_eq!(m.starts.len(), blocks.len());
    assert!(m.transport.is_playing() && m.source == Tab::Composer);
    let before = m.composed.as_ref().unwrap().seconds;
    // Edit a block: the song is flagged edited, links as #song=, and the length follows.
    let id = blocks[0].id().to_string();
    m.change_block(&id, |b| b.set_bars(b.bars() + 4));
    settle(&mut m);
    assert!(m.composed.as_ref().unwrap().seconds > before);
    assert!(m.composed.as_ref().unwrap().song.link.starts_with("#song="));
    assert!(m.transport.is_playing(), "editing keeps the music going");
    // Title, key, mode, tempo, style.
    m.change(|b| { b.set_title("My tune"); b.set_key("D"); b.set_mode("minor"); b.set_bpm(88); b.set_style("jazz"); });
    settle(&mut m);
    let c = m.composed.clone().unwrap();
    // The typed title is the song's name, so saving and exporting use it, as on Apple and Android.
    assert_eq!(c.song.title, "My tune");
    assert_eq!(m.default_export_path(&c, false).file_name().unwrap(), "My tune.wav");
    assert_eq!((c.song.key.as_str(), c.song.mode.as_str()), ("D", "minor"));
    assert!(c.song.json.contains("\"title\":\"My tune\""));
    // Surprise me changes the block but not its identity or lock.
    let chorus = m.blueprint.as_ref().unwrap().blocks().into_iter().find(|b| b.kind() == "chorus").unwrap();
    let cid = chorus.id().to_string();
    m.change_block(&cid, |b| b.set_locked(true));
    m.surprise(&cid);
    settle(&mut m);
    let after = m.blueprint.as_ref().unwrap().blocks().into_iter().find(|b| b.id() == cid).unwrap();
    assert!(after.locked());
    // Play one block alone, then the whole song again.
    m.play_block(&cid);
    settle(&mut m);
    let solo = m.transport.current().unwrap();
    assert!(solo.seconds < m.composed.as_ref().unwrap().seconds);
    m.change_block(&id, |b| b.set_bars(2));
    settle(&mut m);
    assert_eq!(m.transport.current().unwrap().song.link, solo.song.link, "a re-render must not replace a block that is playing alone");
    m.play_composer();
    assert_eq!(m.transport.current().unwrap().song.link, m.composed.as_ref().unwrap().song.link);
    // Add, move, copy, delete.
    let n = m.blueprint.as_ref().unwrap().blocks().len();
    m.add_block("break");
    settle(&mut m);
    assert_eq!(m.blueprint.as_ref().unwrap().blocks().len(), n + 1);
    let added = m.selected_block.clone().unwrap();
    m.change(|b| b.duplicate(&added));
    m.change(|b| b.move_block(&added, -1));
    m.change(|b| b.remove(&added));
    settle(&mut m);
    assert_eq!(m.blueprint.as_ref().unwrap().blocks().len(), n + 1);
    // Finish my song and re-roll keep a locked block and return a whole song.
    m.finish(true);
    settle(&mut m);
    assert!(m.blueprint.as_ref().unwrap().blocks().iter().any(|b| b.id() == cid && b.locked()));
    assert!(m.composed.is_some());
    // The blueprint survives a restart.
    let again = Model::new(&m.dir.clone(), Arc::new(|| {}));
    assert_eq!(again.blueprint.as_ref().map(|b| b.title().to_string()), m.blueprint.as_ref().map(|b| b.title().to_string()));
    // Clear empties the screen and stops what it was playing.
    m.play_composer();
    m.clear_composer();
    assert!(m.blueprint.is_none() && m.composed.is_none() && m.transport.current().is_none());
    assert!(Model::new(&m.dir.clone(), Arc::new(|| {})).blueprint.is_none());
}

#[test]
fn start_from_a_block_makes_a_playable_song() {
    let mut m = model("composer-block");
    assert!(m.blueprint.is_none());
    m.add_block("chorus");
    settle(&mut m);
    let blocks = m.blueprint.as_ref().unwrap().blocks();
    assert_eq!(blocks.iter().map(|b| b.kind().to_string()).collect::<Vec<_>>(), ["chorus", "hit"]);
    assert!(m.composed.is_some(), "{:?}", m.composer_error);
    assert_eq!(m.starts.len(), 2);
}

#[test]
fn saving_and_exporting_work_and_say_what_happened() {
    let mut m = model("export");
    m.build("river-stone", Some("pop"), "short");
    settle(&mut m);
    let r = m.opened.clone().unwrap();
    m.toggle_saved(&r.song.link, &r.song.title, &r.song.style);
    assert!(m.library.contains(&r.song.link));
    assert!(Model::new(&m.dir.clone(), Arc::new(|| {})).library.contains(&r.song.link));
    m.toggle_saved(&r.song.link, &r.song.title, &r.song.style);
    assert!(!m.library.contains(&r.song.link));
    let wav = m.dir.join("out.wav");
    let mid = m.dir.join("out.mid");
    m.export_to(&r, false, &wav).unwrap();
    m.export_to(&r, true, &mid).unwrap();
    assert_eq!(&std::fs::read(&wav).unwrap()[0..4], b"RIFF");
    assert_eq!(&std::fs::read(&mid).unwrap()[0..4], b"MThd");
    assert!(m.export_status.as_deref().unwrap().starts_with("Saved"));
    assert!(m.export_to(&r, false, &m.dir.join("no-such-folder").join("x.wav")).is_err());
    assert!(m.export_status.as_deref().unwrap().contains("Couldn't save"));
    assert!(m.default_export_path(&r, true).extension().unwrap() == "mid");
    assert_eq!(m.share_url(&r), format!("https://wemiller.com/tools/tom/app/{}", r.song.link));
    // A saved link opens back to the very same song.
    match engine::decode(&r.song.link).unwrap() { Some(Shared::Song(s)) => assert_eq!(s.link, r.song.link), o => panic!("{o:?}") }
}

#[test]
fn space_plays_and_pauses_whatever_the_screen_is_about() {
    let mut m = model("toggle");
    m.tab = Tab::Melody;
    m.toggle_current();
    assert!(m.transport.is_playing());
    m.toggle_current();
    assert!(!m.transport.is_playing());
    m.toggle_current();
    assert!(m.transport.is_playing());
    m.tab = Tab::Songs;
    m.toggle_current(); // nothing opened yet: nothing to start
    assert!(m.transport.is_playing() && m.source == Tab::Melody);
}
