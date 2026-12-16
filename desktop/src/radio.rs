//! Radio's bookkeeping: which station, which song number, and the history of what played. The model renders the songs
//! (with the next one prepared while the current one plays); this part is pure so it can be tested on its own.
use crate::engine::{Song, StationInfo};
use crate::store::{now_secs, read_json, write_atomic};
use std::path::{Path, PathBuf};
use tom_core::json::J;

pub const HISTORY_LIMIT: usize = 200;

/// A song Radio played (kept on this device so it can be heard again or saved).
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryItem { pub link: String, pub title: String, pub style: String, pub station: String, pub played_at: u64 }

impl HistoryItem {
    fn to_json(&self) -> J { J::obj(vec![("link", J::s(&self.link)), ("title", J::s(&self.title)), ("style", J::s(&self.style)), ("station", J::s(&self.station)), ("playedAt", J::Num(self.played_at as f64))]) }
    fn from_json(j: &J) -> Option<HistoryItem> {
        let s = |k: &str| j.get(k).and_then(J::as_str).map(String::from);
        Some(HistoryItem { link: s("link")?, title: s("title")?, style: s("style").unwrap_or_default(), station: s("station").unwrap_or_default(), played_at: j.get("playedAt").and_then(J::as_f64).unwrap_or(0.0) as u64 })
    }
}

pub struct Radio {
    pub station: Option<StationInfo>,
    pub seed: String,
    pub index: i64,
    pub history: Vec<HistoryItem>,
    path: PathBuf,
}

impl Radio {
    pub fn open(dir: &Path) -> Radio {
        let path = dir.join("radio-history.json");
        let history = read_json(&path).and_then(|j| j.as_arr().map(|a| a.iter().filter_map(HistoryItem::from_json).collect())).unwrap_or_default();
        Radio { station: None, seed: String::new(), index: 0, history, path }
    }
    /// Switch station. A fresh seed gives different songs each time you tune in.
    pub fn tune(&mut self, st: StationInfo, seed: String) { self.station = Some(st); self.seed = seed; self.index = 0; }
    pub fn next(&mut self) -> Option<i64> { self.station.as_ref()?; self.index += 1; Some(self.index) }
    pub fn previous(&mut self) -> Option<i64> { self.station.as_ref()?; if self.index == 0 { return None; } self.index -= 1; Some(self.index) }
    pub fn can_go_back(&self) -> bool { self.index > 0 }
    /// The first track of a station is a quick start (shorter, so music begins fast).
    pub fn quick_start(index: i64) -> bool { index == 0 }

    pub fn remember(&mut self, song: &Song, station_name: &str) {
        self.history.retain(|h| h.link != song.link);
        self.history.insert(0, HistoryItem { link: song.link.clone(), title: song.title.clone(), style: song.style.clone(), station: station_name.into(), played_at: now_secs() });
        self.history.truncate(HISTORY_LIMIT);
        let _ = write_atomic(&self.path, &J::Arr(self.history.iter().map(HistoryItem::to_json).collect()).to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::test_dir;

    fn song(n: u32) -> Song { Song { json: "{}".into(), link: format!("#song:t{n}"), title: format!("T{n}"), style: "jazz".into(), key: "C".into(), mode: "major".into(), bpm: 90.0 } }
    fn st() -> StationInfo { StationInfo { id: "jazz".into(), name: "Jazz".into() } }

    #[test]
    fn next_and_previous_walk_the_station_and_stop_at_the_first_song() {
        let mut r = Radio::open(&test_dir("radio-walk"));
        assert_eq!(r.next(), None, "no station tuned");
        r.tune(st(), "s".into());
        assert!(!r.can_go_back());
        assert_eq!(r.previous(), None);
        assert_eq!((r.next(), r.next()), (Some(1), Some(2)));
        assert!(r.can_go_back());
        assert_eq!(r.previous(), Some(1));
        r.tune(st(), "s2".into());
        assert_eq!(r.index, 0);
        assert!(Radio::quick_start(0) && !Radio::quick_start(1));
    }

    #[test]
    fn history_dedupes_newest_first_caps_at_200_and_persists() {
        let d = test_dir("radio-history");
        let mut r = Radio::open(&d);
        r.remember(&song(1), "Jazz");
        r.remember(&song(2), "Jazz");
        r.remember(&song(1), "Lo-fi");
        assert_eq!(r.history.iter().map(|h| h.title.as_str()).collect::<Vec<_>>(), ["T1", "T2"]);
        assert_eq!(r.history[0].station, "Lo-fi");
        for n in 10..300 { r.remember(&song(n), "Jazz"); }
        assert_eq!(r.history.len(), HISTORY_LIMIT);
        assert_eq!(r.history[0].title, "T299");
        let again = Radio::open(&d);
        assert_eq!(again.history.len(), HISTORY_LIMIT);
        assert_eq!(again.history[0], r.history[0]);
    }
}
