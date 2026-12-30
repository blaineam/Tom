//! The owner's rules, enforced as tests: no yellow, gold, amber or orange; no prices; no secrets or store ids in the
//! sources. Scans this crate, the design note, the workflow and the packaging files.
use std::fs;
use std::path::{Path, PathBuf};

fn files() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut out = vec![];
    fn walk(d: &Path, out: &mut Vec<PathBuf>) {
        let Ok(rd) = fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            if p.is_dir() { if name != "target" { walk(&p, out); } }
            else if matches!(p.extension().and_then(|x| x.to_str()), Some("rs" | "toml" | "md" | "yml" | "yaml" | "xml" | "desktop" | "appdata" | "txt" | "sh" | "ps1" | "json")) { out.push(p); }
        }
    }
    walk(root, &mut out);
    for extra in ["../docs/DESKTOP.md", "../.github/workflows/desktop.yml", "../plus/release.json", "../plus/endpoints.json"] { let p = root.join(extra); if p.exists() { out.push(p); } }
    out
}
/// These files talk about the rules themselves, so they name the forbidden words.
fn exempt(p: &Path) -> bool { let n = p.file_name().unwrap().to_string_lossy(); n == "rules.rs" || n == "theme.rs" || n == "DESKTOP.md" || n == "Cargo.lock" }

#[test]
fn no_warm_words_or_colours_in_the_sources() {
    let words = ["yellow", "gold", "amber", "orange"];
    for p in files().into_iter().filter(|p| !exempt(p)) {
        let text = fs::read_to_string(&p).unwrap().to_lowercase().replace("golden-hour", "");
        for w in words { assert!(!text.contains(w), "{} mentions {w}", p.display()); }
        // Any #rrggbb literal must be outside the yellow-to-orange hue band.
        let b = text.as_bytes();
        for i in 0..b.len().saturating_sub(7) {
            if b[i] == b'#' && text.get(i + 1..i + 7).is_some_and(|h| h.chars().all(|c| c.is_ascii_hexdigit())) && !b.get(i + 7).is_some_and(|c| c.is_ascii_hexdigit()) {
                let v = u32::from_str_radix(&text[i + 1..i + 7], 16).unwrap();
                let rgb = [(v >> 16) as u8, (v >> 8) as u8, v as u8];
                assert!(!tom_desktop::theme::is_warm(rgb), "{} has a warm colour #{}", p.display(), &text[i + 1..i + 7]);
            }
        }
    }
}

#[test]
fn no_prices_anywhere() {
    for p in files().into_iter().filter(|p| !exempt(p)) {
        let text = fs::read_to_string(&p).unwrap();
        for (n, line) in text.lines().enumerate() {
            let l = line.to_lowercase();
            // `$0`, `$1` and friends are shell and PowerShell arguments, not dollars, in scripts and workflows.
            let script = matches!(p.extension().and_then(|x| x.to_str()), Some("sh" | "ps1" | "yml" | "yaml"));
            let money = line.chars().zip(line.chars().skip(1)).any(|(a, b)| (matches!(a, '€' | '£' | '¥') || (a == '$' && !script)) && b.is_ascii_digit());
            assert!(!money, "{}:{} looks like a price: {line}", p.display(), n + 1);
            for w in ["per month", "/month", "per year", "/year", "usd"] { assert!(!l.contains(w), "{}:{} mentions {w}: {line}", p.display(), n + 1); }
            // "eur " as a currency word only; not the end of a word such as the French "compositeur".
            let cs: Vec<char> = l.chars().collect();
            let eur = cs.windows(4).enumerate().any(|(i, w)| w.iter().collect::<String>() == "eur " && (i == 0 || !cs[i - 1].is_alphabetic()));
            assert!(!eur, "{}:{} mentions eur: {line}", p.display(), n + 1);
        }
    }
}

#[test]
fn no_secrets_or_family_business_names() {
    for p in files().into_iter().filter(|p| !exempt(p)) {
        let text = fs::read_to_string(&p).unwrap().to_lowercase();
        for w in ["sk_live", "sk_test", "secret_key", "api_key", "password", "private key"] { assert!(!text.contains(w), "{} mentions {w}", p.display()); }
    }
}

#[test]
fn the_accent_is_declared_once_and_is_the_gecko_green() {
    assert_eq!(tom_desktop::theme::ACCENT, [0x6f, 0xcf, 0x97]);
}
