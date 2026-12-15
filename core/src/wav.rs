//! lib/wav.mjs: 16-bit stereo PCM WAV.
pub fn encode_wav(l: &[f32], r: &[f32], sample_rate: u32) -> Vec<u8> {
    let n = l.len();
    let bytes = 44 + n * 4;
    let mut o = Vec::with_capacity(bytes);
    o.extend_from_slice(b"RIFF"); o.extend_from_slice(&((bytes - 8) as u32).to_le_bytes()); o.extend_from_slice(b"WAVE");
    o.extend_from_slice(b"fmt "); o.extend_from_slice(&16u32.to_le_bytes()); o.extend_from_slice(&1u16.to_le_bytes()); o.extend_from_slice(&2u16.to_le_bytes());
    o.extend_from_slice(&sample_rate.to_le_bytes()); o.extend_from_slice(&(sample_rate * 4).to_le_bytes()); o.extend_from_slice(&4u16.to_le_bytes()); o.extend_from_slice(&16u16.to_le_bytes());
    o.extend_from_slice(b"data"); o.extend_from_slice(&((n * 4) as u32).to_le_bytes());
    let q = |x: f32| ((x as f64).clamp(-1.0, 1.0) * 32767.0) as i16;
    for i in 0..n { o.extend_from_slice(&q(l[i]).to_le_bytes()); o.extend_from_slice(&q(r[i]).to_le_bytes()); }
    o
}
