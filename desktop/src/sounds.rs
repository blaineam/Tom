//! The sound pickers' names and which lead sounds suit each style. This is the same table the Apple app's generated
//! `SoundCatalog.swift` carries (from `lib/sounds.mjs`); a test below checks every id here is a sound the engine can use.

/// Sound id → the name shown in the picker.
pub const NAMES: [(&str, &str); 37] = [
    ("sawLead", "Saw lead"), ("square", "Square"), ("pulse", "Thin pulse"), ("triangle", "Triangle"), ("softSynth", "Soft synth"), ("synthBrass", "Synth brass"),
    ("supersaw", "Supersaw"), ("sawPluck", "Saw pluck"), ("pluck", "Pluck"), ("nylon", "Nylon guitar"), ("harp", "Harp"), ("epiano", "Electric piano"),
    ("wurli", "Wurlitzer"), ("piano", "Piano"), ("vibes", "Vibraphone"), ("marimba", "Marimba"), ("kalimba", "Kalimba"), ("steelPan", "Steel pan"),
    ("musicBox", "Music box"), ("celesta", "Celesta"), ("glass", "Glass chime"), ("chipBell", "8-bit ding"), ("flute", "Flute"), ("whistle", "Whistle"),
    ("clarinet", "Clarinet"), ("sax", "Saxophone"), ("horn", "French horn"), ("brass", "Brass"), ("strings", "Strings"), ("pizz", "Pizzicato"),
    ("fiddle", "Fiddle"), ("steel", "Pedal steel"), ("harmonica", "Harmonica"), ("melodica", "Melodica"), ("organ", "Organ"), ("clav", "Clavinet"),
    ("leadGuitar", "Lead guitar"),
];

const LEADS: [(&str, &[&str]); 13] = [
    ("synthwave", &["synthBrass", "softSynth", "square", "supersaw", "epiano"]),
    ("pop", &["softSynth", "whistle", "marimba", "kalimba", "nylon", "epiano", "piano"]),
    ("chip", &["pulse", "triangle", "softSynth"]),
    ("lofi", &["wurli", "vibes", "nylon", "kalimba", "sax", "clarinet", "flute", "piano"]),
    ("marimba", &["kalimba", "steelPan", "vibes", "pluck", "whistle", "flute", "nylon"]),
    ("jazz", &["piano", "sax", "clarinet", "flute", "nylon", "wurli"]),
    ("orchestral", &["strings", "flute", "clarinet", "harp", "piano"]),
    ("hiphop", &["epiano", "whistle", "sax", "kalimba", "wurli", "softSynth", "piano", "strings"]),
    ("rock", &["organ", "synthBrass", "harmonica"]),
    ("reggae", &["organ", "sax", "steelPan", "whistle", "harmonica", "flute"]),
    ("edm", &["sawPluck", "softSynth", "synthBrass", "whistle", "piano"]),
    ("country", &["fiddle", "harmonica", "nylon", "whistle", "piano"]),
    ("funk", &["sax", "synthBrass", "clav", "organ", "wurli", "whistle"]),
];

pub fn name(id: &str) -> &str { NAMES.iter().find(|(i, _)| *i == id).map(|(_, n)| *n).unwrap_or(id) }
pub fn leads(style: &str) -> &'static [&'static str] { LEADS.iter().find(|(s, _)| *s == style).map(|(_, l)| *l).unwrap_or(&[]) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_style_has_leads_and_every_lead_has_a_name() {
        for s in crate::engine::catalog().styles { assert!(!leads(&s.id).is_empty(), "{}", s.id); }
        for (_, l) in LEADS { for id in l { assert!(NAMES.iter().any(|(i, _)| i == id), "{id}"); } }
    }

    #[test]
    fn every_lead_sound_renders_through_the_engine() {
        // Choosing any of these in the picker must give a song, not an error.
        let (_, mut r) = crate::engine::melody_from_tag("sound-check").unwrap();
        for (style, l) in LEADS {
            r.style = style.to_string();
            for id in l { r.sound = id.to_string(); assert!(crate::engine::melody_song(&r).is_ok(), "{style}/{id}"); }
        }
    }
}

#[cfg(test)]
mod drift {
    use super::*;

    /// The Apple app's generated catalog is the reference (`scripts/export-swift-catalog.mjs` from `lib/sounds.mjs`); this table must match it.
    #[test]
    fn it_matches_the_generated_swift_catalog() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../apple/TomKit/Sources/TomKit/SoundCatalog.swift");
        let Ok(swift) = std::fs::read_to_string(&path) else { eprintln!("(apple/ not present; drift check skipped)"); return };
        let (names_part, leads_part) = swift.split_once("public static let leads").expect("leads table");
        let quoted = |l: &str| -> Vec<String> { l.split('"').enumerate().filter(|(i, _)| i % 2 == 1).map(|(_, s)| s.to_string()).collect() };
        let mut swift_names = vec![];
        for line in names_part.lines().filter(|l| l.contains("\": \"")) { let q = quoted(line); swift_names.push((q[0].clone(), q[1].clone())); }
        let ours: Vec<(String, String)> = NAMES.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        assert_eq!(swift_names, ours, "NAMES drifted from SoundCatalog.swift");
        let mut swift_leads = vec![];
        for line in leads_part.lines().filter(|l| l.contains("\": [")) { let q = quoted(line); swift_leads.push((q[0].clone(), q[1..].to_vec())); }
        let ours: Vec<(String, Vec<String>)> = LEADS.iter().map(|(s, l)| (s.to_string(), l.iter().map(|x| x.to_string()).collect())).collect();
        assert_eq!(swift_leads, ours, "LEADS drifted from SoundCatalog.swift");
    }
}
