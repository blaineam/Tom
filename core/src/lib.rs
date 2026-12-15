//! Tom's engine for the native apps. The JS engine in `lib/` is the reference: this core must produce the same
//! notes for the same share link, which the vectors in `tests/vectors` (written by `scripts/export-vectors.mjs`) enforce.
pub mod arrange;
pub mod blueprint;
pub mod data;
pub mod dsp;
pub mod export;
pub mod ffi;
pub mod instruments;
pub mod json;
pub mod jsmath;
pub mod midi;
pub mod radio;
pub mod rng;
pub mod share;
pub mod sounds;
pub mod styles;
pub mod theory;
pub mod unicode_ln;
pub mod wav;
