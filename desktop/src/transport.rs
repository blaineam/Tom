//! The transport between a rendered song and the sound card: play, pause, seek, loop, swap the song while it plays,
//! and queue the next song so Radio changes songs with no gap. It is plain code with no sound-card calls: the cpal
//! callback (`audio.rs`) just asks it to `fill` each buffer, which is what the tests do too, so all of this is proven
//! without a device.
//!
//! The callback never waits: it uses `try_lock` and writes silence for that one buffer if the UI happens to hold the
//! lock. The UI reads position and state from atomics, never the lock.
use crate::engine::{Rendered, SAMPLE_RATE};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

struct State {
    current: Option<Arc<Rendered>>,
    queued: Option<Arc<Rendered>>,
    looping: bool,
    /// Frames into `current` (fractional, because the device rate may differ from 44.1 kHz).
    pos: f64,
}

pub struct Transport {
    state: Mutex<State>,
    playing: AtomicBool,
    volume: AtomicU32,
    pos_bits: AtomicU64,
    /// Bumped each time the transport moves on by itself to the queued song.
    advanced: AtomicU64,
    /// Bumped each time a song runs out with nothing queued (the app then picks what is next).
    finished: AtomicU64,
    /// Bumped on every load, replace and queue change so the UI can tell what is on air.
    generation: AtomicU64,
}

impl Default for Transport { fn default() -> Self { Transport::new() } }

impl Transport {
    pub fn new() -> Transport {
        Transport {
            state: Mutex::new(State { current: None, queued: None, looping: false, pos: 0.0 }),
            playing: AtomicBool::new(false), volume: AtomicU32::new(1.0f32.to_bits()), pos_bits: AtomicU64::new(0f64.to_bits()),
            advanced: AtomicU64::new(0), finished: AtomicU64::new(0), generation: AtomicU64::new(0),
        }
    }

    /// Put a song on air from the start. `autoplay` false leaves it paused.
    pub fn load(&self, song: Arc<Rendered>, autoplay: bool) {
        let mut s = self.state.lock().unwrap();
        s.current = Some(song);
        s.queued = None;
        s.pos = 0.0;
        self.pos_bits.store(0f64.to_bits(), Relaxed);
        self.playing.store(autoplay, Relaxed);
        self.generation.fetch_add(1, Relaxed);
    }
    /// Swap the song under the playhead (the dials changed), keeping the position.
    pub fn replace(&self, song: Arc<Rendered>) {
        let mut s = self.state.lock().unwrap();
        let len = song.left.len() as f64;
        if s.pos >= len { s.pos = 0.0; }
        s.current = Some(song);
        self.pos_bits.store(s.pos.to_bits(), Relaxed);
        self.generation.fetch_add(1, Relaxed);
    }
    pub fn unload(&self) {
        let mut s = self.state.lock().unwrap();
        s.current = None; s.queued = None; s.pos = 0.0;
        self.pos_bits.store(0f64.to_bits(), Relaxed);
        self.playing.store(false, Relaxed);
        self.generation.fetch_add(1, Relaxed);
    }
    /// The song that plays when the current one ends.
    pub fn queue_next(&self, song: Option<Arc<Rendered>>) { self.state.lock().unwrap().queued = song; self.generation.fetch_add(1, Relaxed); }
    pub fn set_looping(&self, on: bool) { self.state.lock().unwrap().looping = on; }

    pub fn play(&self) {
        let mut s = self.state.lock().unwrap();
        let Some(cur) = s.current.clone() else { return };
        if s.pos >= cur.left.len() as f64 { s.pos = 0.0; self.pos_bits.store(0f64.to_bits(), Relaxed); }
        self.playing.store(true, Relaxed);
    }
    pub fn pause(&self) { self.playing.store(false, Relaxed); }
    pub fn toggle(&self) { if self.is_playing() { self.pause() } else { self.play() } }
    pub fn seek(&self, secs: f64) {
        let mut s = self.state.lock().unwrap();
        let Some(cur) = s.current.clone() else { return };
        s.pos = (secs.max(0.0) * SAMPLE_RATE as f64).min((cur.left.len().saturating_sub(1)) as f64);
        self.pos_bits.store(s.pos.to_bits(), Relaxed);
    }
    pub fn set_volume(&self, v: f32) { self.volume.store(v.clamp(0.0, 1.0).to_bits(), Relaxed); }
    pub fn volume(&self) -> f32 { f32::from_bits(self.volume.load(Relaxed)) }

    pub fn is_playing(&self) -> bool { self.playing.load(Relaxed) }
    pub fn position(&self) -> f64 { f64::from_bits(self.pos_bits.load(Relaxed)) / SAMPLE_RATE as f64 }
    pub fn advanced(&self) -> u64 { self.advanced.load(Relaxed) }
    pub fn finished(&self) -> u64 { self.finished.load(Relaxed) }
    pub fn generation(&self) -> u64 { self.generation.load(Relaxed) }
    pub fn current(&self) -> Option<Arc<Rendered>> { self.state.lock().unwrap().current.clone() }
    pub fn has_queued(&self) -> bool { self.state.lock().unwrap().queued.is_some() }

    /// Fill one device buffer (interleaved, `channels` per frame, at `rate` Hz). Called on the audio thread.
    pub fn fill(&self, out: &mut [f32], channels: usize, rate: u32) {
        out.fill(0.0);
        let channels = channels.max(1);
        if !self.playing.load(Relaxed) { return; }
        let Ok(mut s) = self.state.try_lock() else { return };
        let Some(mut cur) = s.current.clone() else { return };
        let vol = self.volume();
        let step = SAMPLE_RATE as f64 / rate.max(1) as f64;
        let mut pos = s.pos;
        let mut frame = 0;
        let frames = out.len() / channels;
        while frame < frames {
            let len = cur.left.len();
            if pos >= len as f64 || len == 0 {
                if s.looping && len > 0 { pos -= len as f64; }
                else if let Some(next) = s.queued.take() {
                    pos = (pos - len as f64).max(0.0); cur = next.clone(); s.current = Some(next);
                    self.advanced.fetch_add(1, Relaxed); self.generation.fetch_add(1, Relaxed);
                } else {
                    s.pos = len as f64;
                    self.pos_bits.store(s.pos.to_bits(), Relaxed);
                    self.playing.store(false, Relaxed);
                    self.finished.fetch_add(1, Relaxed);
                    return;
                }
                continue;
            }
            let i = pos as usize;
            let t = (pos - i as f64) as f32;
            let j = (i + 1).min(len - 1);
            let l = (cur.left[i] + (cur.left[j] - cur.left[i]) * t) * vol;
            let r = (cur.right[i] + (cur.right[j] - cur.right[i]) * t) * vol;
            let o = &mut out[frame * channels..(frame + 1) * channels];
            if channels == 1 { o[0] = ((l + r) * 0.5).clamp(-1.0, 1.0); } else { o[0] = l.clamp(-1.0, 1.0); o[1] = r.clamp(-1.0, 1.0); }
            pos += step;
            frame += 1;
        }
        s.pos = pos;
        self.pos_bits.store(pos.to_bits(), Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Song;

    /// A song of `n` frames whose left channel counts 0.001 per frame and whose right is its negative.
    fn ramp(n: usize, offset: f32) -> Arc<Rendered> {
        let left: Vec<f32> = (0..n).map(|i| offset + i as f32 * 0.001).collect();
        let right = left.iter().map(|v| -v).collect();
        Arc::new(Rendered {
            song: Song { json: "{}".into(), link: format!("#{offset}"), title: "t".into(), style: "pop".into(), key: "C".into(), mode: "major".into(), bpm: 100.0 },
            left, right, seconds: n as f64 / SAMPLE_RATE as f64, bpm: 100.0, notes: vec![], wav: vec![], midi: vec![],
        })
    }
    fn pull(t: &Transport, frames: usize, rate: u32) -> Vec<f32> { let mut b = vec![9.0; frames * 2]; t.fill(&mut b, 2, rate); b }

    #[test]
    fn a_paused_or_empty_transport_is_silent_and_does_not_move() {
        let t = Transport::new();
        assert!(pull(&t, 8, 44100).iter().all(|v| *v == 0.0));
        t.load(ramp(100, 0.1), false);
        assert!(pull(&t, 8, 44100).iter().all(|v| *v == 0.0));
        assert_eq!(t.position(), 0.0);
        t.play();
        let b = pull(&t, 4, 44100);
        assert_eq!(&b[0..2], &[0.1, -0.1]);
        assert!((b[2] - 0.101).abs() < 1e-6 && (b[3] + 0.101).abs() < 1e-6);
        t.pause();
        let p = t.position();
        assert!(pull(&t, 8, 44100).iter().all(|v| *v == 0.0));
        assert_eq!(t.position(), p);
    }

    #[test]
    fn position_advances_in_seconds_and_seek_jumps() {
        let t = Transport::new();
        t.load(ramp(44100 * 3, 0.0), true);
        pull(&t, 44100, 44100);
        assert!((t.position() - 1.0).abs() < 1e-9);
        t.seek(2.0);
        assert!((t.position() - 2.0).abs() < 1e-9);
        let b = pull(&t, 1, 44100);
        assert_eq!(b[0], 1.0, "the ramp is far above full scale there, so it clips instead of overflowing");
        t.seek(-5.0);
        assert_eq!(t.position(), 0.0);
        t.seek(999.0);
        assert!(t.position() < 3.0 && t.position() > 2.99);
    }

    #[test]
    fn a_device_at_48k_plays_the_song_at_the_right_speed() {
        let t = Transport::new();
        t.load(ramp(44100 * 2, 0.0), true);
        pull(&t, 48000, 48000);
        assert!((t.position() - 1.0).abs() < 1e-6, "{}", t.position());
        // linear interpolation between neighbours
        let t = Transport::new();
        t.load(ramp(100, 0.0), true);
        let b = pull(&t, 2, 22050); // step 2.0: frames 0 and 2
        assert!((b[0] - 0.0).abs() < 1e-6 && (b[2] - 0.002).abs() < 1e-6);
        let t = Transport::new();
        t.load(ramp(100, 0.0), true);
        let b = pull(&t, 3, 88200); // step 0.5: 0, 0.5, 1
        assert!((b[2] - 0.0005).abs() < 1e-6 && (b[4] - 0.001).abs() < 1e-6);
    }

    #[test]
    fn a_song_that_ends_stops_and_reports_it_once() {
        let t = Transport::new();
        t.load(ramp(10, 0.5), true);
        let b = pull(&t, 16, 44100);
        assert!(b[2 * 9] != 0.0 && b[2 * 10..].iter().all(|v| *v == 0.0));
        assert!(!t.is_playing());
        assert_eq!(t.finished(), 1);
        assert_eq!(t.advanced(), 0);
        pull(&t, 16, 44100);
        assert_eq!(t.finished(), 1);
        t.play(); // pressing play at the end starts over
        assert!(t.is_playing() && t.position() == 0.0);
    }

    #[test]
    fn looping_wraps_with_no_gap_and_never_reports_an_end() {
        let t = Transport::new();
        t.load(ramp(10, 0.5), true);
        t.set_looping(true);
        let b = pull(&t, 25, 44100);
        assert!(b.chunks(2).all(|f| f[0] != 0.0));
        assert!((b[2 * 10] - 0.5).abs() < 1e-6 && (b[2 * 20] - 0.5).abs() < 1e-6);
        assert_eq!(t.finished(), 0);
        assert!(t.is_playing());
    }

    #[test]
    fn a_queued_song_follows_with_no_gap_and_the_app_is_told() {
        let t = Transport::new();
        t.load(ramp(10, 0.5), true);
        t.queue_next(Some(ramp(10, 0.7)));
        assert!(t.has_queued());
        let b = pull(&t, 14, 44100);
        assert!((b[2 * 9] - 0.509).abs() < 1e-6);
        assert!((b[2 * 10] - 0.7).abs() < 1e-6, "no silent frame between songs");
        assert_eq!(t.advanced(), 1);
        assert_eq!(t.finished(), 0);
        assert!(!t.has_queued());
        assert_eq!(t.current().unwrap().song.link, "#0.7");
    }

    #[test]
    fn replace_keeps_the_playhead_and_load_resets_it() {
        let t = Transport::new();
        t.load(ramp(1000, 0.0), true);
        pull(&t, 500, 44100);
        let g = t.generation();
        t.replace(ramp(2000, 0.2));
        assert!(t.generation() > g);
        assert!((t.position() * 44100.0 - 500.0).abs() < 1e-6);
        t.load(ramp(1000, 0.3), false);
        assert_eq!(t.position(), 0.0);
        assert!(!t.is_playing());
        t.unload();
        assert!(t.current().is_none());
    }

    #[test]
    fn volume_scales_mono_folds_down_and_extra_channels_stay_silent() {
        let t = Transport::new();
        t.load(ramp(10, 0.5), true);
        t.set_volume(0.5);
        let b = pull(&t, 1, 44100);
        assert!((b[0] - 0.25).abs() < 1e-6);
        let mut mono = [0.0f32; 2];
        t.fill(&mut mono, 1, 44100);
        assert!(mono.iter().all(|v| v.abs() < 1e-6), "left and right cancel in this fixture");
        let mut six = [1.0f32; 6];
        t.fill(&mut six, 6, 44100);
        assert!(six[2..].iter().all(|v| *v == 0.0));
        t.set_volume(7.0);
        assert_eq!(t.volume(), 1.0);
    }
}
