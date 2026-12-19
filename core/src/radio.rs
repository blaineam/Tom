//! lib/radio.mjs: stations of endless songs. Track n of a station is a pure function of (station, seed, n).
use crate::blueprint::{style_data, style_ids, timeline, Song};
use crate::data;
use crate::jsmath::round;
use crate::rng::{rng, Rng, Seed};
use crate::share::{random_tag, song_from_tag, KEYS};

pub const MIX: &str = "mix";
const QUICK_START_SECS: f64 = 50.0;
const QUICK_START_TRIES: usize = 64;

pub fn stations() -> Vec<&'static str> { let mut v: Vec<&str> = style_ids().collect(); v.push(MIX); v }

/// Only real styles, in catalog order; empty or unknown means every style.
pub fn mix_styles(styles: Option<&[String]>) -> Vec<&'static str> {
    let picked: Vec<&str> = style_ids().filter(|id| styles.map_or(false, |s| s.iter().any(|x| x == id))).collect();
    if picked.is_empty() { style_ids().collect() } else { picked }
}

fn mix_order(seed: &Seed, styles: Option<&[String]>) -> Vec<&'static str> {
    let all = mix_styles(styles);
    let label = format!("radio:mix-order:{}{}", seed.to_display(), if all.len() == data::STYLES.len() { String::new() } else { format!(":{}", all.join(",")) });
    let mut r = rng(label);
    let mut order = all.clone();
    let mut i = order.len();
    while i > 1 { i -= 1; let j = r.int(0, i as i64) as usize; order.swap(i, j); }
    order
}

/// "mix:jazz,lofi,rock" is the Mix station over just those styles (the apps' custom mix); anything else is returned unchanged.
/// The part after the colon is kept in the station id, so the same picks and seed give the same songs.
pub fn split_custom_mix(station: &str) -> (&str, Option<Vec<String>>) {
    match station.strip_prefix("mix:") {
        Some(list) => (MIX, Some(list.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect())),
        None => (station, None),
    }
}

/// Track `n` (0-based) of a station. With `quick_start`, the first track is a short song near 50 s.
pub fn radio_track(station: &str, seed: &Seed, n: i64, styles: Option<&[String]>, quick_start: bool) -> Result<Song, String> {
    if station != MIX && style_data(station).is_none() { return Err(format!("Unknown station \"{station}\". Try: {}", stations().join(", "))); }
    let mut r: Rng = rng(format!("radio:{station}:{}:{n}", seed.to_display()));
    let style = if station == MIX { let o = mix_order(seed, styles); o[(n as usize) % o.len()] } else { style_data(station).unwrap().id };
    let s = style_data(style).unwrap();
    let tag = random_tag(&mut r);
    let key = if r.chance(0.35) { s.key.to_string() } else { r.pick(&KEYS).to_string() };
    let bpm = round(s.bpm * r.float(0.94, 1.06));
    let length = if r.chance(0.8) { "full" } else { "short" };
    if !quick_start || n > 0 { return Ok(song_from_tag(&tag, length, Some(style), Some(&key), Some(bpm), 3)); }
    let mut best: Option<(Song, f64)> = None;
    for k in 0..QUICK_START_TRIES {
        let t = if k > 0 { random_tag(&mut r) } else { tag.clone() };
        let song = song_from_tag(&t, "short", Some(style), Some(&key), Some(bpm), 3);
        let secs = timeline(&song).1;
        if secs <= QUICK_START_SECS { return Ok(song); }
        if best.as_ref().map_or(true, |(_, b)| secs < *b) { best = Some((song, secs)); }
    }
    Ok(best.unwrap().0)
}

/// "mellow-gecko-42" -> "Mellow Gecko 42".
pub fn track_title(song: &Song) -> String {
    let src = song.origin.as_ref().map(|o| o.tag.to_display()).unwrap_or_else(|| song.title.clone());
    src.split('-').map(|w| { let mut c = w.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }).collect::<Vec<_>>().join(" ")
}
pub fn station_name(station: &str) -> String { if station == MIX { "Mix".into() } else { style_data(station).map(|s| s.name.to_string()).unwrap_or_default() } }

#[cfg(test)]
mod custom_mix_tests {
    use super::*;
    #[test] fn custom_mix_only_plays_the_picked_styles_and_is_stable() {
        let (st, picked) = split_custom_mix("mix:jazz,lofi");
        assert_eq!(st, MIX);
        let picked = picked.unwrap();
        let seed = Seed::text("s");
        let mut seen = std::collections::HashSet::new();
        for n in 0..8 { let sg = radio_track(st, &seed, n, Some(&picked), n == 0).unwrap(); seen.insert(sg.style.clone()); }
        assert!(seen.iter().all(|x| x == "jazz" || x == "lofi"), "{seen:?}");
        let a = radio_track(st, &seed, 0, Some(&picked), true).unwrap(); let b = radio_track(st, &seed, 0, Some(&picked), true).unwrap();
        assert_eq!(a.title, b.title);
        assert_eq!(split_custom_mix("jazz"), ("jazz", None));
        let (_, empty) = split_custom_mix("mix:");
        assert_eq!(mix_styles(empty.as_deref()).len(), data::STYLES.len(), "empty falls back to every style");
    }
}
