//! OS media controls through souvlaki: the System Media Transport Controls on Windows (media keys, the volume flyout,
//! the lock screen) and MPRIS on Linux (media keys, GNOME and KDE panels, `playerctl`). Playback already continues in
//! the background because the sound stream is independent of the window; this makes it controllable from outside.
//! Not available (and not needed) when there is no session bus or no window handle: the app just runs without it.
use crate::model::Model;
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig, SeekDirection};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub enum Cmd { Play, Pause, Toggle, Next, Previous, Stop, SeekTo(f64), SeekBy(f64), Open(String), Raise }

pub struct Media {
    controls: MediaControls,
    rx: Receiver<Cmd>,
    last: Option<(String, bool, u64)>,
}

impl Media {
    /// `hwnd` is the window handle on Windows (the transport controls need one); ignored on Linux.
    pub fn new(hwnd: Option<*mut std::ffi::c_void>, ctx: egui::Context) -> Option<Media> {
        let mut controls = MediaControls::new(PlatformConfig { dbus_name: "tom_music_machine", display_name: "Tom", hwnd }).ok()?;
        let (tx, rx) = channel();
        controls.attach(move |e: MediaControlEvent| {
            let cmd = match e {
                MediaControlEvent::Play => Cmd::Play,
                MediaControlEvent::Pause => Cmd::Pause,
                MediaControlEvent::Toggle => Cmd::Toggle,
                MediaControlEvent::Next => Cmd::Next,
                MediaControlEvent::Previous => Cmd::Previous,
                MediaControlEvent::Stop => Cmd::Stop,
                MediaControlEvent::SetPosition(MediaPosition(d)) => Cmd::SeekTo(d.as_secs_f64()),
                MediaControlEvent::SeekBy(dir, d) => Cmd::SeekBy(if dir == SeekDirection::Forward { d.as_secs_f64() } else { -d.as_secs_f64() }),
                MediaControlEvent::Seek(dir) => Cmd::SeekBy(if dir == SeekDirection::Forward { 5.0 } else { -5.0 }),
                MediaControlEvent::OpenUri(u) => Cmd::Open(u),
                MediaControlEvent::Raise => Cmd::Raise,
                _ => return,
            };
            let _ = tx.send(cmd);
            ctx.request_repaint();
        }).ok()?;
        Some(Media { controls, rx, last: None })
    }

    /// Apply what the OS asked for (media keys, the system flyout, `playerctl`) to the app.
    pub fn apply(&self, m: &mut Model) -> Vec<Cmd> {
        let mut passed = vec![];
        while let Ok(c) = self.rx.try_recv() {
            match &c {
                Cmd::Play => if !m.transport.is_playing() { m.transport.play() },
                Cmd::Pause | Cmd::Stop => m.transport.pause(),
                Cmd::Toggle => m.transport.toggle(),
                Cmd::Next => if m.source == crate::model::Tab::Radio { m.radio_next() },
                Cmd::Previous => if m.source == crate::model::Tab::Radio { m.radio_previous() },
                Cmd::SeekTo(t) => m.transport.seek(*t),
                Cmd::SeekBy(d) => { let t = m.transport.position(); m.transport.seek(t + d) }
                Cmd::Open(u) => m.open_link(u, false),
                Cmd::Raise => {}
            }
            passed.push(c);
        }
        passed
    }

    /// Tell the OS what is playing, when it changes (and the position about once a second).
    pub fn publish(&mut self, m: &Model) {
        let cur = m.transport.current();
        let playing = m.transport.is_playing();
        let key = (cur.as_ref().map(|c| c.song.link.clone()).unwrap_or_default(), playing, m.transport.position() as u64);
        if self.last.as_ref() == Some(&key) { return; }
        let new_song = self.last.as_ref().map(|l| l.0 != key.0).unwrap_or(true);
        self.last = Some(key);
        let Some(cur) = cur else { let _ = self.controls.set_playback(MediaPlayback::Stopped); return };
        if new_song {
            let _ = self.controls.set_metadata(MediaMetadata { title: Some(&cur.song.title), artist: Some("Tom"), album: Some(&m.subtitle), cover_url: None, duration: Some(Duration::from_secs_f64(cur.seconds)) });
        }
        let progress = Some(MediaPosition(Duration::from_secs_f64(m.transport.position())));
        let _ = self.controls.set_playback(if playing { MediaPlayback::Playing { progress } } else { MediaPlayback::Paused { progress } });
    }
}
