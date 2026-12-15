//! Seeded randomness: bit-for-bit lib/rng.mjs (mulberry32 over an FNV-1a seed).
use crate::jsmath::num_to_string;

/// A seed as JavaScript sees it: a string (UTF-16 code units, which is what `charCodeAt` hashes) or a number.
#[derive(Clone, Debug, PartialEq)]
pub enum Seed { Units(Vec<u16>), Num(f64) }

impl Seed {
    pub fn text(s: &str) -> Seed { Seed::Units(s.encode_utf16().collect()) }
    /// `String(seed)` in UTF-16 units.
    pub fn units(&self) -> Vec<u16> {
        match self { Seed::Units(u) => u.clone(), Seed::Num(n) => num_to_string(*n).encode_utf16().collect() }
    }
    pub fn to_display(&self) -> String { String::from_utf16_lossy(&self.units()) }
}
impl From<&str> for Seed { fn from(s: &str) -> Seed { Seed::text(s) } }
impl From<String> for Seed { fn from(s: String) -> Seed { Seed::text(&s) } }
impl From<f64> for Seed { fn from(n: f64) -> Seed { Seed::Num(n) } }
impl From<u32> for Seed { fn from(n: u32) -> Seed { Seed::Num(n as f64) } }

/// Hash any seed into 32 bits.
pub fn seed_of(seed: &Seed) -> u32 {
    let mut h: u32 = 2166136261;
    for u in seed.units() { h ^= u as u32; h = h.wrapping_mul(16777619); }
    h
}

#[derive(Clone, Debug)]
pub struct Rng { seed: u32, a: u32 }

pub fn rng(seed: impl Into<Seed>) -> Rng { Rng::new(seed) }

impl Rng {
    pub fn new(seed: impl Into<Seed>) -> Rng { let s = seed_of(&seed.into()); Rng { seed: s, a: s } }

    pub fn next(&mut self) -> f64 {
        self.a = self.a.wrapping_add(0x6d2b79f5);
        let mut t = self.a;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) as f64) / 4294967296.0
    }
    pub fn noise(&mut self) -> f64 { self.next() * 2.0 - 1.0 }
    pub fn float(&mut self, lo: f64, hi: f64) -> f64 { lo + (hi - lo) * self.next() }
    /// Inclusive.
    pub fn int(&mut self, lo: i64, hi: i64) -> i64 { lo + (self.next() * ((hi - lo + 1) as f64)).floor() as i64 }
    pub fn chance(&mut self, p: f64) -> bool { self.next() < p }
    pub fn pick_index(&mut self, len: usize) -> usize { (self.next() * len as f64).floor() as usize }
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T { &items[self.pick_index(items.len())] }
    /// Pick from (value, weight) pairs.
    pub fn weighted<T: Clone>(&mut self, pairs: &[(T, f64)]) -> T {
        let total: f64 = pairs.iter().fold(0.0, |s, (_, w)| s + w);
        let mut x = self.next() * total;
        for (v, w) in pairs { x -= w; if x <= 0.0 { return v.clone(); } }
        pairs[pairs.len() - 1].0.clone()
    }
    /// An independent child stream: rng(`${seedOf(seed)}:${label}`).
    pub fn fork(&self, label: &str) -> Rng { Rng::new(format!("{}:{}", self.seed, label)) }
}
