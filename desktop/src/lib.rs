//! Tom for Windows and Linux: the app around the shared `tom-core` engine.
//!
//! Everything that is not pixels or sound hardware lives in this library so it can be tested without a window or a
//! sound card (`cargo test --no-default-features`): the typed face of the engine, the blueprint editor, share-link
//! parsing, saved songs and Radio history, the transport that feeds the sound card, the app model and Tom Plus
//! (the optional extras). The window (`ui`), sound output (`audio`), file dialogs and OS media controls (`media`) sit behind the `gui`
//! feature and are checked on the CI runners and in the Hank guest, never run on the host Mac.
pub mod blueprint;
pub mod engine;
pub mod licence;
pub mod links;
pub mod mixer;
pub mod model;
pub mod plus;
pub mod radio;
pub mod scene;
pub mod store;
pub mod theme;
pub mod transport;

#[cfg(feature = "gui")]
pub mod audio;
#[cfg(feature = "gui")]
pub mod media;
#[cfg(feature = "gui")]
pub mod ui;

/// Where share links point; the part after `#` is what the engine reads.
pub const SHARE_BASE: &str = "https://wemiller.com/tools/tom/app/";
pub mod sounds;
