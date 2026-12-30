//! Saved songs, Radio history and the app's remembered state, as small JSON files in the app's own folder
//! (`%APPDATA%\Tom` on Windows, `$XDG_DATA_HOME/Tom` or `~/.local/share/Tom` on Linux). Nothing leaves the machine.
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tom_core::json::{parse, J};

pub fn data_dir() -> PathBuf {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        env("APPDATA").unwrap_or_else(|| env("USERPROFILE").unwrap_or_default().join("AppData").join("Roaming")).join("Tom")
    } else if cfg!(target_os = "macos") {
        env("HOME").unwrap_or_default().join("Library").join("Application Support").join("Tom")
    } else {
        env("XDG_DATA_HOME").unwrap_or_else(|| env("HOME").unwrap_or_default().join(".local").join("share")).join("Tom")
    }
}

/// Where exported files land by default (the Music folder, else the home folder).
pub fn export_dir() -> PathBuf {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let home = if cfg!(windows) { env("USERPROFILE") } else { env("HOME") }.unwrap_or_default();
    let music = home.join("Music");
    if music.is_dir() { music } else { home }
}

pub fn now_secs() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

/// "just now", "5 minutes ago", "yesterday" … for the saved and history lists.
pub fn relative(now: u64, then: u64) -> String {
    let d = now.saturating_sub(then);
    let plural = |n: u64, w: &str| if n == 1 { format!("1 {w} ago") } else { format!("{n} {w}s ago") };
    match d {
        0..=44 => "just now".into(),
        45..=3599 => plural((d + 30) / 60, "minute"),
        3600..=86_399 => plural(d / 3600, "hour"),
        86_400..=172_799 => "yesterday".into(),
        _ => plural(d / 86_400, "day"),
    }
}

/// Write through a temp file and rename, so a crash never leaves half a file.
pub fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() { fs::create_dir_all(dir)?; }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, path)
}
/// The same for the licence file: only this user may read it.
pub fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() { fs::create_dir_all(dir)?; }
    let tmp = path.with_extension("tmp");
    let mut o = fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    std::io::Write::write_all(&mut o.open(&tmp)?, text.as_bytes())?;
    fs::rename(&tmp, path)
}
pub fn read_json(path: &Path) -> Option<J> { fs::read_to_string(path).ok().and_then(|t| parse(&t).ok()) }

/// A file name for an export: letters, digits, space, dash and underscore only.
pub fn safe_file_name(title: &str, ext: &str) -> String {
    let cleaned: String = title.chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')).collect();
    let cleaned = cleaned.trim();
    format!("{}.{ext}", if cleaned.is_empty() { "Tom" } else { cleaned })
}

/// A song the listener kept. The link is all it needs: it rebuilds the exact song, edits included.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedSong { pub link: String, pub title: String, pub style: String, pub saved_at: u64 }

impl SavedSong {
    fn to_json(&self) -> J { J::obj(vec![("link", J::s(&self.link)), ("title", J::s(&self.title)), ("style", J::s(&self.style)), ("savedAt", J::Num(self.saved_at as f64))]) }
    fn from_json(j: &J) -> Option<SavedSong> {
        Some(SavedSong { link: j.get("link")?.as_str()?.into(), title: j.get("title")?.as_str()?.into(), style: j.get("style").and_then(J::as_str).unwrap_or("").into(), saved_at: j.get("savedAt").and_then(J::as_f64).unwrap_or(0.0) as u64 })
    }
}

/// The listener's saved songs, newest first.
pub struct Library { pub songs: Vec<SavedSong>, path: PathBuf }

impl Library {
    pub fn open(dir: &Path) -> Library {
        let path = dir.join("library.json");
        let songs = read_json(&path).and_then(|j| j.as_arr().map(|a| a.iter().filter_map(SavedSong::from_json).collect())).unwrap_or_default();
        Library { songs, path }
    }
    pub fn contains(&self, link: &str) -> bool { self.songs.iter().any(|s| s.link == link) }
    pub fn save(&mut self, link: &str, title: &str, style: &str) {
        if self.contains(link) { return; }
        self.songs.insert(0, SavedSong { link: link.into(), title: title.into(), style: style.into(), saved_at: now_secs() });
        self.persist();
    }
    pub fn remove(&mut self, link: &str) { self.songs.retain(|s| s.link != link); self.persist(); }
    pub fn toggle(&mut self, link: &str, title: &str, style: &str) { if self.contains(link) { self.remove(link) } else { self.save(link, title, style) } }
    pub fn rename(&mut self, link: &str, title: &str) {
        let t = title.trim();
        if t.is_empty() { return; }
        if let Some(s) = self.songs.iter_mut().find(|s| s.link == link) { s.title = t.to_string(); self.persist(); }
    }
    fn persist(&self) { let _ = write_atomic(&self.path, &J::Arr(self.songs.iter().map(SavedSong::to_json).collect()).to_string()); }
}

#[cfg(test)]
pub fn test_dir(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target").join("test-data").join(name);
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_times_read_naturally() {
        assert_eq!(relative(1000, 990), "just now");
        assert_eq!(relative(1000, 1000 - 60), "1 minute ago");
        assert_eq!(relative(10_000, 10_000 - 600), "10 minutes ago");
        assert_eq!(relative(100_000, 100_000 - 3600), "1 hour ago");
        assert_eq!(relative(1_000_000, 1_000_000 - 90_000), "yesterday");
        assert_eq!(relative(1_000_000, 1_000_000 - 86_400 * 5), "5 days ago");
        assert_eq!(relative(5, 10), "just now"); // a clock that went backwards
    }

    #[test]
    fn export_names_drop_everything_a_file_system_dislikes() {
        assert_eq!(safe_file_name("Quiet Owl: 7/8?", "wav"), "Quiet Owl 78.wav");
        assert_eq!(safe_file_name("///", "mid"), "Tom.mid");
        assert_eq!(safe_file_name("  Café Owl ", "wav"), "Café Owl.wav");
    }

    #[test]
    fn the_library_saves_dedupes_renames_removes_and_survives_a_restart() {
        let d = test_dir("library");
        let mut l = Library::open(&d);
        assert!(l.songs.is_empty());
        l.save("#song:a", "A", "pop");
        l.save("#song:b", "B", "jazz");
        l.save("#song:a", "A again", "pop");
        assert_eq!(l.songs.iter().map(|s| s.link.as_str()).collect::<Vec<_>>(), ["#song:b", "#song:a"]);
        l.rename("#song:a", "  Renamed ");
        l.rename("#song:b", "   ");
        let l2 = Library::open(&d);
        assert_eq!(l2.songs.len(), 2);
        assert_eq!(l2.songs[1].title, "Renamed");
        assert_eq!(l2.songs[0].title, "B");
        let mut l3 = l2;
        l3.toggle("#song:b", "B", "jazz");
        assert!(!Library::open(&d).contains("#song:b"));
        l3.toggle("#song:b", "B", "jazz");
        assert!(Library::open(&d).contains("#song:b"));
    }

    #[test]
    fn a_damaged_library_file_means_an_empty_library_not_a_crash() {
        let d = test_dir("library-bad");
        fs::write(d.join("library.json"), "{not json").unwrap();
        assert!(Library::open(&d).songs.is_empty());
        fs::write(d.join("library.json"), "[{\"link\":1},{\"link\":\"#x\",\"title\":\"T\"}]").unwrap();
        assert_eq!(Library::open(&d).songs.len(), 1);
    }

    #[test]
    fn the_data_folder_is_per_user_and_named_tom() {
        assert!(data_dir().ends_with("Tom"));
    }
}
