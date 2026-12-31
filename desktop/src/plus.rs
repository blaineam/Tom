//! Tom Plus on Windows and Linux: the five optional paid extras, the same ones as on Apple (`apple/App/Plus.swift`;
//! Apple's sixth, the Shortcuts action, has no counterpart here). Everything else in Tom is free.
//!
//! Two things decide what a build offers:
//!  * the release switch in `plus/release.json` (one file for Windows, Linux and the direct Android build). While it is
//!    off nothing about Plus is shown, nothing is unlocked and the licensing service is never called;
//!  * an [`Entitlement`]: the licence this computer holds (`licence::Manager`), or [`Free`] when there is none.
//! No price is written here: prices come from the licensing service when the Plus screen opens.
use tom_core::json::{parse, J};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Extra { ExactLength, Loop, Stems, Mixer, Wav24 }

impl Extra {
    /// In the order the Plus screen lists them.
    pub const ALL: [Extra; 5] = [Extra::ExactLength, Extra::Loop, Extra::Stems, Extra::Mixer, Extra::Wav24];
    pub fn name(self) -> &'static str {
        match self { Extra::ExactLength => "Fit to an exact length", Extra::Loop => "Seamless loops", Extra::Stems => "Stems", Extra::Mixer => "Live mixer", Extra::Wav24 => "Studio-quality WAV" }
    }
    pub fn detail(self) -> &'static str {
        match self {
            Extra::ExactLength => "Make a song land on exactly 30 seconds, 60 seconds or another length in 5-second steps, for a video or a podcast.",
            Extra::Loop => "Export a loop that repeats with no click or gap, for games and apps.",
            Extra::Stems => "Drums, bass, harmony and melody as separate, aligned audio files for your editor.",
            Extra::Mixer => "Turn the drums, bass, harmony and melody up, down, mute or solo them while the song plays.",
            Extra::Wav24 => "24-bit audio files with room to mix.",
        }
    }
}

/// The note under the Plus screen.
pub const SUPPORT_NOTE: &str = "Paid features are completely optional. Tom is one of more than 24 apps that one person makes as a hobby project, not as a full-time job. Your support funds new features and the fixes each new device and software update requires. If you find Tom useful, it is appreciated, and the app keeps working either way.";
pub const FREE_STAYS_FREE: &str = "Every style, sound and dial, Radio, the Composer, saving songs, sharing links, and a standard WAV and MIDI export.";

/// Whether the optional extras are unlocked on this machine.
pub trait Entitlement: Send + Sync {
    fn is_unlocked(&self) -> bool;
}
impl<T: Entitlement + ?Sized> Entitlement for std::sync::Arc<T> { fn is_unlocked(&self) -> bool { (**self).is_unlocked() } }

/// No licence: the extras stay locked, everything else is free.
pub struct Free;
impl Entitlement for Free { fn is_unlocked(&self) -> bool { false } }

/// The release switch as this build was made. Anything but a plain `true` is off.
pub fn on_sale() -> bool { switch(include_str!("../../plus/release.json")) }
fn switch(raw: &str) -> bool { parse(raw).ok().and_then(|j| j.get("onSale").and_then(J::as_bool)).unwrap_or(false) }

pub struct Plus { entitlement: Box<dyn Entitlement>, on_sale: bool }

impl Default for Plus { fn default() -> Self { Plus::new(on_sale(), Box::new(Free)) } }

impl Plus {
    pub fn new(on_sale: bool, entitlement: Box<dyn Entitlement>) -> Plus { Plus { entitlement, on_sale } }
    /// Whether the app may show the extras at all.
    pub fn is_offered(&self) -> bool { self.on_sale }
    /// Whether the extras may run. Never while the switch is off.
    pub fn is_unlocked(&self) -> bool { self.on_sale && self.entitlement.is_unlocked() }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Unlocked;
    impl Entitlement for Unlocked { fn is_unlocked(&self) -> bool { true } }

    #[test]
    fn without_a_licence_the_extras_are_locked() {
        assert!(!Plus::default().is_unlocked());
        assert!(!Plus::new(true, Box::new(Free)).is_unlocked());
        assert!(Plus::new(true, Box::new(Unlocked)).is_unlocked());
    }

    #[test]
    fn with_the_switch_off_nothing_is_shown_or_unlocked_even_with_a_licence() {
        let p = Plus::new(false, Box::new(Unlocked));
        assert!(!p.is_offered() && !p.is_unlocked());
    }

    #[test]
    fn only_a_plain_true_turns_the_switch_on() {
        assert!(switch(r#"{"onSale": true}"#));
        for off in [r#"{"onSale": false}"#, r#"{"onSale": "true"}"#, r#"{"onSale": 1}"#, "{}", "", "not json"] { assert!(!switch(off), "{off}"); }
        assert!(parse(include_str!("../../plus/release.json")).unwrap().get("onSale").and_then(J::as_bool).is_some(), "the switch file is readable");
    }

    #[test]
    fn the_copy_is_the_owners_and_never_shows_a_price() {
        assert_eq!(Extra::ALL.len(), 5);
        assert!(SUPPORT_NOTE.starts_with("Paid features are completely optional. Tom is one of more than 24 apps") && SUPPORT_NOTE.ends_with("the app keeps working either way."));
        for t in Extra::ALL.iter().flat_map(|e| [e.name(), e.detail()]).chain([SUPPORT_NOTE, FREE_STAYS_FREE]) {
            assert!(!t.chars().any(|c| matches!(c, '$' | '€' | '£')), "{t}");
        }
    }
}
