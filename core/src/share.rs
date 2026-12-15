//! lib/share.mjs, the parts a #tag decides on its own: tag normalisation and the melody recipe.
use crate::jsmath::{round, to_fixed2};
use crate::rng::{rng, Seed};
use crate::unicode_ln::LETTER_OR_NUMBER;

pub const KEYS: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
pub const FORMS: [&str; 5] = ["AABA", "ABAB", "AAAB", "ABAC", "ABCD"];
/// Frozen at 0.1.0: bare tags pick from these five only, so shared links keep their song.
pub const TAG_STYLES: [&str; 5] = ["synthwave", "pop", "chip", "lofi", "marimba"];

/// (key, mode, bpm) of a tag style, as in lib/styles.mjs. Replaced by the generated style table in the styles step.
pub fn tag_style(style: &str) -> (&'static str, &'static str, f64) {
    match style {
        "synthwave" => ("A", "minor", 106.67),
        "pop" => ("C", "major", 106.67),
        "chip" => ("C", "major", 142.22),
        "lofi" => ("F", "major", 106.67),
        _ => ("G", "major", 106.67), // marimba
    }
}

fn is_ln(c: u32) -> bool {
    LETTER_OR_NUMBER.binary_search_by(|&(a, b)| if c < a { std::cmp::Ordering::Greater } else if c > b { std::cmp::Ordering::Less } else { std::cmp::Ordering::Equal }).is_ok()
}

/// `tagOf` for text. The caller passes the input already lower-cased and NFKD-normalised
/// (`toLowerCase().normalize('NFKD')`), which Swift (`decomposedStringWithCompatibilityMapping`) and
/// Kotlin (`java.text.Normalizer`) do natively, so the core carries no Unicode composition tables.
pub fn tag_of_normalized(trimmed_lower_nfkd: &str) -> Seed {
    let s = trimmed_lower_nfkd.strip_prefix('#').unwrap_or(trimmed_lower_nfkd);
    if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) { return Seed::Num(s.parse::<f64>().unwrap_or(f64::INFINITY)); }
    let mut out = String::new();
    let mut pending_dash = false;
    for ch in s.chars() {
        if is_ln(ch as u32) { if pending_dash && !out.is_empty() { out.push('-'); } pending_dash = false; out.push(ch); } else { pending_dash = true; }
    }
    // .slice(0, 48) counts UTF-16 units; a cut can land inside a surrogate pair, as in JS.
    let mut units: Vec<u16> = out.encode_utf16().collect();
    units.truncate(48);
    // the slice can leave a trailing '-' only if the cut hits one; JS keeps it too
    if units.is_empty() { return Seed::text("tom"); }
    Seed::Units(units)
}
/// What the caller does before `tag_of_normalized`: JS `trim`, the leading-# strip happens inside, then lower-case.
pub fn prepare_tag_input(raw: &str) -> String {
    raw.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}').to_string()
}

#[derive(Clone, Debug, PartialEq)]
pub struct MelodyRecipe {
    pub style: &'static str, pub key: String, pub mode: &'static str, pub bpm: i64, pub bars: i64,
    pub density: f64, pub syncopation: f64, pub contour: &'static str, pub form: &'static str,
    pub octave: i64, pub seed: Seed,
}

/// The full melody recipe a tag implies on its own.
pub fn melody_from_tag(tag: &Seed) -> MelodyRecipe {
    let mut label = String::from("tag:");
    label.push_str(&tag.to_display());
    let mut r = rng(label.as_str());
    let style = *r.pick(&TAG_STYLES);
    let (skey, mode, bpm) = tag_style(style);
    let key = if r.chance(0.5) { skey.to_string() } else { r.pick(&KEYS).to_string() };
    let density = to_fixed2(r.float(0.3, 0.7));
    let syncopation = to_fixed2(r.float(0.15, 0.5));
    let contour = *r.pick(&["arch", "rise", "fall", "wave"]);
    let form = *r.pick(&FORMS[..4]);
    MelodyRecipe { style, key, mode, bpm: round(bpm) as i64, bars: 8, density, syncopation, contour, form, octave: 1, seed: tag.clone() }
}
