//! Tom's look: a dark machine with a green LCD, and the gecko's green `#6fcf97` as the one accent. The same palette as
//! `Theme.swift` and the Android theme. Colours are plain RGB triples here so they can be tested without a window.
//!
//! The owner's rule: never yellow, gold, amber or orange. The core's style palettes contain some, so every colour that
//! comes from the engine goes through [`safe_color`], which moves any warm hue to a cool one.

pub type Rgb = [u8; 3];

pub const BODY: Rgb = [20, 22, 27];
pub const PANEL: Rgb = [29, 32, 40];
pub const PANEL2: Rgb = [37, 41, 53];
pub const EDGE: Rgb = [47, 52, 66];
pub const INK: Rgb = [238, 240, 245];
pub const MUTED: Rgb = [154, 161, 179];
pub const LCD: Rgb = [12, 20, 16];
pub const LCD_INK: Rgb = [159, 242, 184];
/// The gecko's green. The only accent.
pub const ACCENT: Rgb = [0x6f, 0xcf, 0x97];
pub const ON_ACCENT: Rgb = [13, 31, 20];
pub const DANGER: Rgb = [255, 107, 107];

/// One green family told apart by depth; the ending is a quiet grey so it never shouts.
pub fn block_color(kind: &str) -> Rgb {
    match kind {
        "intro" => [61, 112, 102],
        "verse" => [102, 173, 158],
        "build" => [128, 189, 148],
        "chorus" => ACCENT,
        "break" => [66, 107, 102],
        "outro" => [82, 115, 102],
        _ => [77, 87, 102],
    }
}

/// Note colours in the piano roll, per layer.
pub fn track_color(track: &str) -> Rgb {
    match track {
        "lead" => [158, 242, 184],
        "counter" => [115, 199, 255],
        "bells" => [217, 179, 255],
        "arp" => [255, 158, 179],
        "pad" => [102, 140, 230],
        "bass" => [92, 209, 214],
        _ => [102, 102, 102],
    }
}

fn hex(h: &str) -> Option<u32> { u32::from_str_radix(h.trim().trim_start_matches('#'), 16).ok().filter(|v| *v <= 0xffffff) }

/// Hue in degrees and the spread (max - min) of an RGB colour.
fn hue_and_spread(c: Rgb) -> (f64, f64) {
    let (r, g, b) = (c[0] as f64 / 255.0, c[1] as f64 / 255.0, c[2] as f64 / 255.0);
    let mx = r.max(g).max(b);
    let d = mx - r.min(g).min(b);
    if d == 0.0 { return (0.0, 0.0); }
    let h = if mx == r { (g - b) / d } else if mx == g { 2.0 + (b - r) / d } else { 4.0 + (r - g) / d };
    ((h * 60.0).rem_euclid(360.0), d)
}

/// Is this a yellow, gold, amber or orange (a colour that is not allowed on screen)?
pub fn is_warm(c: Rgb) -> bool {
    let (h, d) = hue_and_spread(c);
    d > 0.08 && (15.0..=75.0).contains(&h)
}

const COOL: [Rgb; 6] = [[245, 122, 158], [140, 204, 242], [184, 158, 245], [107, 209, 204], [245, 158, 199], [128, 158, 242]];

/// An engine colour (`"#rrggbb"`) made safe: warm hues (about 15 to 75 degrees) move to distinct cool ones, the way
/// `Color(hex:)` does on Apple and `SafeColor` on Android. A bad string gives the accent.
pub fn safe_color(h: &str) -> Rgb {
    let v = hex(h).unwrap_or(0x6fcf97);
    let c = [(v >> 16) as u8, (v >> 8) as u8, v as u8];
    if is_warm(c) { COOL[(v as usize) % COOL.len()] } else { c }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_accent_is_the_gecko_green() { assert_eq!(ACCENT, [0x6f, 0xcf, 0x97]); }

    #[test]
    fn every_engine_style_colour_is_safe_and_the_remap_keeps_dots_distinguishable() {
        let cat = crate::engine::catalog();
        assert_eq!(cat.styles.len(), 13);
        let mut warm_in = 0;
        let mut seen = std::collections::HashSet::new();
        for s in &cat.styles {
            let v = hex(&s.color).unwrap();
            if is_warm([(v >> 16) as u8, (v >> 8) as u8, v as u8]) { warm_in += 1; }
            let c = safe_color(&s.color);
            assert!(!is_warm(c), "{} {:?}", s.id, c);
            seen.insert(c);
        }
        assert!(warm_in > 0, "the core palette is expected to contain warm colours; this test exists to remap them");
        assert!(seen.len() >= 10, "style dots must stay distinguishable: {}", seen.len());
    }

    #[test]
    fn our_own_palette_has_no_warm_colour() {
        for c in [BODY, PANEL, PANEL2, EDGE, INK, MUTED, LCD, LCD_INK, ACCENT, ON_ACCENT, DANGER] { assert!(!is_warm(c), "{c:?}"); }
        for k in ["intro", "verse", "build", "chorus", "break", "outro", "hit"] { assert!(!is_warm(block_color(k)), "{k}"); }
        for t in ["lead", "counter", "bells", "arp", "pad", "bass", "other"] { assert!(!is_warm(track_color(t)), "{t}"); }
    }

    #[test]
    fn warm_colours_are_caught_and_cool_ones_are_not() {
        for h in ["#ffd700", "#ffbf00", "#ff8c00", "#f4c542", "#e8a317", "#ffeb3b", "#ffa500", "#ffcc33"] { assert!(!is_warm(safe_color(h)), "{h}"); }
        assert_eq!(safe_color("#6fcf97"), ACCENT);
        assert_eq!(safe_color("#3366ff"), [0x33, 0x66, 0xff]);
        assert_eq!(safe_color("nonsense"), ACCENT);
        assert_eq!(safe_color("#12345678"), ACCENT);
        assert!(is_warm([255, 200, 0]) && !is_warm([128, 128, 128]));
    }
}
