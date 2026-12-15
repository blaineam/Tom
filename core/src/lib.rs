//! Tom's engine for the native apps. The JS engine in `lib/` is the reference: this core must produce the same
//! notes for the same share link, which the vectors in `tests/vectors` (written by `scripts/export-vectors.mjs`) enforce.
pub mod jsmath;
pub mod rng;
pub mod share;
pub mod theory;
pub mod unicode_ln;
