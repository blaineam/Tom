//! The seam for Tom's optional paid extras (exact-length and loop export, 24-bit WAV, stems, the live mixer).
//!
//! Version 1 of the Windows and Linux app ships the free feature set only, like Android: direct builds have no store
//! billing, so `Free` is the only entitlement and every extra is locked. Later, a build can plug in one of:
//!  * the Microsoft Store's own purchase (the Store build only; the Store supplies the price, never this repo), or
//!  * the shared licensing worker (Stripe checkout and claim) for direct downloads.
//! Both just implement [`Entitlement`]. Nothing here names a price: prices come only from the store at purchase.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extra { ExactLength, Loop, Wav24, Stems, Mixer }

impl Extra {
    pub const ALL: [Extra; 5] = [Extra::ExactLength, Extra::Loop, Extra::Wav24, Extra::Stems, Extra::Mixer];
    pub fn name(self) -> &'static str {
        match self { Extra::ExactLength => "Exact-length export", Extra::Loop => "Seamless loop export", Extra::Wav24 => "Studio-quality WAV", Extra::Stems => "Stems", Extra::Mixer => "Live mixer" }
    }
}

/// Whether the optional extras are unlocked on this machine.
pub trait Entitlement: Send + Sync {
    fn is_unlocked(&self) -> bool;
}

/// Direct Windows and Linux builds, version 1: no billing, extras stay locked, everything else is free.
pub struct Free;
impl Entitlement for Free { fn is_unlocked(&self) -> bool { false } }

pub struct Plus { entitlement: Box<dyn Entitlement> }

impl Default for Plus { fn default() -> Self { Plus { entitlement: Box::new(Free) } } }

impl Plus {
    pub fn with(entitlement: Box<dyn Entitlement>) -> Plus { Plus { entitlement } }
    pub fn is_unlocked(&self) -> bool { self.entitlement.is_unlocked() }
    /// `Ok` when the extra may run; otherwise the note to show, which always says the extra is optional.
    pub fn require(&self, extra: Extra) -> Result<(), String> { if self.is_unlocked() { Ok(()) } else { Err(locked_note(extra)) } }
}

/// What a locked extra says about itself. It is optional, listening and sharing never stop, and no price appears.
pub fn locked_note(extra: Extra) -> String {
    format!("{} is an optional extra. Tom's songs, Radio, sharing and everything else stay free; the extras help fund new features and fixes, and this build doesn't include them yet.", extra.name())
}

/// One line for the Export window, listing what the optional extras are.
pub fn extras_note() -> String {
    let names: Vec<&str> = Extra::ALL.iter().map(|e| e.name()).collect();
    format!("Optional extras (not in this build yet): {}. Everything else is free.", names.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Unlocked;
    impl Entitlement for Unlocked { fn is_unlocked(&self) -> bool { true } }

    #[test]
    fn direct_builds_are_free_and_every_extra_is_locked() {
        let p = Plus::default();
        assert!(!p.is_unlocked());
        for e in Extra::ALL { assert!(p.require(e).is_err(), "{e:?}"); }
    }

    #[test]
    fn a_store_or_licence_entitlement_unlocks_every_extra() {
        let p = Plus::with(Box::new(Unlocked));
        assert!(p.is_unlocked());
        for e in Extra::ALL { assert!(p.require(e).is_ok()); }
    }

    #[test]
    fn locked_copy_says_optional_and_never_shows_a_price() {
        for e in Extra::ALL {
            let n = locked_note(e);
            assert!(n.contains("optional"), "{n}");
            assert!(!n.chars().any(|c| c.is_ascii_digit() || c == '$' || c == '€' || c == '£'), "{n}");
        }
        let n = extras_note();
        assert!(n.contains("Optional") && !n.chars().any(|c| c.is_ascii_digit() || c == '$'));
    }
}
