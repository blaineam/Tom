//! Turns what the OS hands the app (a command-line argument, a `tom:` link from the protocol handler, a pasted
//! `https://wemiller.com/tools/tom/app/#…` link, bare words) into what the engine's decoder reads: a `#hash` or a tag.
//! Same rules as `LinkParser.kt` on Android, so `#tag`, `#song=` and `#melody=` open identically everywhere.
use crate::SHARE_BASE;

const HOST: &str = "wemiller.com";

fn starts_ci(s: &str, prefix: &str) -> bool { s.len() >= prefix.len() && s.is_char_boundary(prefix.len()) && s[..prefix.len()].eq_ignore_ascii_case(prefix) }

/// Is this text one of ours (a `tom:` link or a Tom share URL)?
pub fn is_ours(uri: &str) -> bool {
    let u = uri.trim();
    starts_ci(u, "tom:") || starts_ci(u, &format!("https://{HOST}/tools/tom/"))
}

/// `tom://open#song:quiet-owl-7`, `tom:#song=…` → the part after `#`; `tom://radio/jazz` → `radio:jazz`;
/// `tom://song/quiet-owl` → `song:quiet-owl`; `tom://some-tag` → `some-tag`. Anything else is returned trimmed.
pub fn normalize(raw: &str) -> String {
    let text = raw.trim();
    if !starts_ci(text, "tom:") { return text.to_string(); }
    let rest = &text[4..];
    let rest = rest.strip_prefix("//").unwrap_or(rest);
    if let Some(h) = rest.find('#') { return rest[h..].to_string(); }
    let path = rest.trim_matches('/');
    match path {
        "" | "radio" => "radio".into(),
        p if p.starts_with("radio/") => format!("radio:{}", &p[6..]),
        p if p.starts_with("song/") => format!("song:{}", &p[5..]),
        p => p.to_string(),
    }
}

/// The first command-line argument that is a link of ours (the protocol handler passes it as the only argument).
pub fn from_args<I: IntoIterator<Item = String>>(args: I) -> Option<String> {
    args.into_iter().skip_while(|a| a.starts_with('-') && !is_ours(a)).find(|a| is_ours(a) || a.starts_with('#')).map(|a| normalize(&a))
}

pub fn share_url(link: &str) -> String { format!("{SHARE_BASE}{link}") }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tom_links_become_hashes_or_tags() {
        assert_eq!(normalize("tom://open#song:quiet-owl-7"), "#song:quiet-owl-7");
        assert_eq!(normalize("tom:#song=abc"), "#song=abc");
        assert_eq!(normalize("TOM://radio"), "radio");
        assert_eq!(normalize("tom://"), "radio");
        assert_eq!(normalize("tom://radio/jazz"), "radio:jazz");
        assert_eq!(normalize("tom://song/quiet-owl"), "song:quiet-owl");
        assert_eq!(normalize("tom://some-tag"), "some-tag");
        assert_eq!(normalize("  #melody=xyz  "), "#melody=xyz");
        assert_eq!(normalize("https://wemiller.com/tools/tom/app/#a-b"), "https://wemiller.com/tools/tom/app/#a-b");
    }

    #[test]
    fn only_our_links_are_ours() {
        assert!(is_ours("tom://radio"));
        assert!(is_ours(" https://wemiller.com/tools/tom/app/#x "));
        assert!(!is_ours("https://example.com/tools/tom/"));
        assert!(!is_ours("mailto:a@b.c"));
        assert!(!is_ours("é"));
    }

    #[test]
    fn the_protocol_handler_argument_is_found_after_flags() {
        let a = |v: &[&str]| from_args(v.iter().map(|s| s.to_string()));
        assert_eq!(a(&["tom.exe", "tom://song/quiet-owl"]), Some("song:quiet-owl".into()));
        assert_eq!(a(&["tom", "--silent", "#sunset-drive"]), Some("#sunset-drive".into()));
        assert_eq!(a(&["tom"]), None);
        assert_eq!(a(&["tom", "--silent"]), None);
    }

    #[test]
    fn share_urls_carry_the_link() {
        assert_eq!(share_url("#song:quiet-owl-7"), "https://wemiller.com/tools/tom/app/#song:quiet-owl-7");
    }
}
