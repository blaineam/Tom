//! The live mixer (Tom Plus): the four stems of the Composer's song with a level, mute and solo each, summed into one
//! song for the transport. The same rules as Apple's `StemMix`: solo wins over mute, levels run from 0 to 1.5 (the
//! sliders stop at 1.2), and what you hear is for listening only (exports are the song itself or its stems).
use crate::engine::Rendered;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Channel { pub level: f32, pub muted: bool, pub solo: bool }
impl Default for Channel { fn default() -> Self { Channel { level: 1.0, muted: false, solo: false } } }

#[derive(Debug, Clone, PartialEq)]
pub struct StemMix { pub channels: Vec<Channel> }

impl StemMix {
    pub fn new(count: usize) -> StemMix { StemMix { channels: vec![Channel::default(); count] } }
    /// The gain each stem plays at.
    pub fn gains(&self) -> Vec<f32> {
        let any_solo = self.channels.iter().any(|c| c.solo);
        self.channels.iter().map(|c| if if any_solo { c.solo } else { !c.muted } { c.level.clamp(0.0, 1.5) } else { 0.0 }).collect()
    }
}

/// Sum the stems at `gains`. `None` when they do not line up (stems of one song always do).
pub fn mix<'a>(stems: impl IntoIterator<Item = &'a Rendered>, gains: &[f32]) -> Option<(Vec<f32>, Vec<f32>)> {
    let stems: Vec<&Rendered> = stems.into_iter().collect();
    let n = stems.first()?.left.len();
    if stems.len() != gains.len() || stems.iter().any(|s| s.left.len() != n || s.right.len() != n) { return None; }
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    for (s, g) in stems.iter().zip(gains).filter(|(_, g)| **g > 0.0) {
        for (o, x) in l.iter_mut().zip(&s.left) { *o += x * g; }
        for (o, x) in r.iter_mut().zip(&s.right) { *o += x * g; }
    }
    Some((l, r))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Song;

    fn stem(v: f32, n: usize) -> Rendered {
        Rendered { song: Song { json: "{}".into(), link: "#x".into(), title: "x".into(), style: "pop".into(), key: "C".into(), mode: "major".into(), bpm: 100.0 },
            left: vec![v; n], right: vec![-v; n], seconds: 0.0, bpm: 100.0, notes: vec![], wav: vec![], midi: vec![] }
    }

    #[test]
    fn solo_wins_over_mute_and_levels_are_bounded() {
        let mut m = StemMix::new(4);
        assert_eq!(m.gains(), [1.0; 4]);
        m.channels[1].muted = true;
        m.channels[2].level = 9.0;
        m.channels[3].level = -1.0;
        assert_eq!(m.gains(), [1.0, 0.0, 1.5, 0.0]);
        m.channels[1].solo = true;
        assert_eq!(m.gains(), [0.0, 1.0, 0.0, 0.0], "a soloed part plays even when it is muted");
    }

    #[test]
    fn the_mix_is_the_weighted_sum_of_the_stems() {
        let s = [stem(0.1, 8), stem(0.2, 8)];
        let (l, r) = mix(&s, &[1.0, 0.5]).unwrap();
        assert!(l.iter().all(|v| (v - 0.2).abs() < 1e-6) && r.iter().all(|v| (v + 0.2).abs() < 1e-6));
        assert!(mix(&s, &[0.0, 0.0]).unwrap().0.iter().all(|v| *v == 0.0));
        assert!(mix(&[stem(0.1, 8), stem(0.1, 9)], &[1.0, 1.0]).is_none(), "stems that do not line up are refused");
        assert!(mix(&s, &[1.0]).is_none());
        assert!(mix(&[], &[]).is_none());
    }
}
