use tom_core::blueprint::Song;
use tom_core::export::*;
use tom_core::share::song_from_tag;
use tom_core::rng::Seed;

fn song(tag: &str, length: &str) -> Song { song_from_tag(&Seed::text(tag), length, Some("pop"), None, None, 3) }

#[test]
fn a_song_fits_an_exact_length() {
    for want in [60.0, 75.5, 90.0] {
        let r = render_exact(&song("exact-one", "short"), want).unwrap();
        assert_eq!(r.l.len(), (want * 44100.0f64).round() as usize, "{want}");
        assert_eq!(r.l.len(), r.r.len());
        // the audio really reaches the end of the music: the last half second before the final tail is not silent padding
        let tail_start = r.l.len() - (4.0 * 44100.0) as usize;
        assert!(r.l[tail_start..].iter().any(|x| x.abs() > 0.001));
    }
    assert!(render_exact(&song("exact-two", "short"), 2.0).is_err());
    assert!(render_exact(&song("exact-three", "short"), 1700.0).unwrap_err().contains("bpm"));
}

#[test]
fn a_loop_has_no_seam() {
    let s = song("loop-one", "loop");
    let r = render_loop(&s).unwrap();
    assert!(r.l.len() > 44100 * 5);
    // played end to start the join is no louder than the music around it
    let n = r.l.len();
    let jump = (r.l[0] - r.l[n - 1]).abs().max((r.r[0] - r.r[n - 1]).abs());
    let rms = (r.l.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / n as f64).sqrt();
    assert!(jump < (6.0 * rms) as f32 + 0.05, "jump {jump} vs rms {rms}");
    // the start carries the tail of the end (not a cold start): there is signal in the first 50 ms
    assert!(r.l[..2205].iter().any(|x| x.abs() > 1e-4));
    // and the same render again is identical (loops are deterministic)
    assert_eq!(render_loop(&s).unwrap().l, r.l);
}

#[test]
fn wav24_is_well_formed() {
    let w = encode_wav24(&[0.5, -0.5, 1.0], &[0.0, 0.25, -1.0], 44100);
    assert_eq!(&w[..4], b"RIFF");
    assert_eq!(u16::from_le_bytes([w[34], w[35]]), 24);
    assert_eq!(w.len(), 44 + 3 * 6);
    let v = i32::from_le_bytes([w[44], w[45], w[46], if w[46] & 0x80 != 0 { 0xff } else { 0 }]);
    assert!((v as f64 - 0.5 * 8388607.0).abs() < 4.0);
}
