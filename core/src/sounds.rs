//! lib/sounds.mjs: the sound pool a song's melody, counter-line and bells can use.
use crate::dsp::Sig;
use crate::instruments as i;
use crate::rng::Rng;

/// A melodic voice: (midi note, duration in seconds, rng) -> mono samples.
pub struct Voice { pub name: String, pub gain: f64, pub f: Box<dyn Fn(f64, f64, &mut Rng) -> Sig + Send + Sync> }

struct Sound { gain: f64, shift: f64 }
fn sound(id: &str) -> Option<Sound> {
    let (gain, shift) = match id {
        "sawLead" => (0.8, 0.0), "square" => (0.6, 0.0), "pulse" => (0.6, 0.0), "triangle" => (0.5, 0.0), "softSynth" => (0.62, 0.0),
        "synthBrass" => (0.8, 0.0), "supersaw" => (0.55, 0.0), "sawPluck" => (0.6, 0.0), "pluck" => (0.7, 0.0), "nylon" => (0.75, 0.0),
        "harp" => (0.7, 0.0), "epiano" => (0.6, 0.0), "wurli" => (0.6, 0.0), "piano" => (0.7, 0.0), "vibes" => (0.6, 0.0), "marimba" => (0.6, 0.0),
        "kalimba" => (0.5, 0.0), "steelPan" => (0.65, 0.0), "musicBox" => (0.55, 0.0), "celesta" => (0.55, 0.0), "glass" => (0.55, 0.0),
        "chipBell" => (0.55, 0.0), "flute" => (0.75, 0.0), "whistle" => (0.65, 0.0), "clarinet" => (0.55, 0.0), "sax" => (0.75, -12.0),
        "horn" => (0.75, -12.0), "brass" => (0.8, 0.0), "strings" => (0.6, 0.0), "pizz" => (0.6, 0.0), "fiddle" => (0.7, 0.0), "steel" => (0.8, 0.0),
        "harmonica" => (0.7, 0.0), "melodica" => (0.75, 0.0), "organ" => (0.6, 0.0), "clav" => (0.6, 0.0), "leadGuitar" => (0.8, 0.0),
        _ => return None,
    };
    Some(Sound { gain, shift })
}

pub fn is_sound(id: &str) -> bool { sound(id).is_some() }

fn play(id: &str, m: f64, d: f64, r: &mut Rng) -> Sig {
    match id {
        "sawLead" => i::lead(m, d),
        "square" => i::sqlead(m, d, 0.5),
        "pulse" => i::sqlead(m, d, 0.125),
        "triangle" => i::tribass(m, d),
        "softSynth" => i::soft_synth(m, d),
        "synthBrass" => i::synth_brass(m, d),
        "supersaw" => i::supersaw(m, d.max(0.15), 5200.0, 5),
        "sawPluck" => i::saw_pluck(m, d.max(0.15).min(0.5)),
        "pluck" => i::pluck(r, m, d.max(0.4), 0.7),
        "nylon" => i::nylon(r, m, d),
        "harp" => i::harp(r, m, d),
        "epiano" => i::epiano(m, d.max(0.3)),
        "wurli" => i::wurli(m, d),
        "piano" => i::piano(m, d.max(0.3)),
        "vibes" => i::vibes(m, d),
        "marimba" => i::marimba(m, d.max(0.5)),
        "kalimba" => i::kalimba(m, d),
        "steelPan" => i::steel_pan(m, d),
        "musicBox" => i::music_box(m, d),
        "celesta" => i::celesta(m, d),
        "glass" => i::glass(m, d),
        "chipBell" => i::chip_bell(m, d),
        "flute" => i::flute(r, m, d),
        "whistle" => i::whistle(r, m, d),
        "clarinet" => i::clarinet(m, d),
        "sax" => i::sax(r, m, d),
        "horn" => i::horn(m, d.max(0.35)),
        "brass" => i::brass(m, d),
        "strings" => i::strings(&[m], d.max(0.4), 3400.0),
        "pizz" => i::pizz(m, d),
        "fiddle" => i::fiddle(m, d),
        "steel" => i::steel(m, d),
        "harmonica" => i::harmonica(m, d),
        "melodica" => i::melodica(r, m, d),
        "organ" => i::organ_lead(m, d),
        "clav" => i::clav(m, d.max(0.1).min(0.4)),
        _ => i::lead_guitar(m, d), // leadGuitar
    }
}

/// General MIDI program of a sound, for MIDI export.
pub fn program(id: &str) -> Option<u8> {
    Some(match id {
        "sawLead" => 81, "square" | "pulse" | "triangle" | "softSynth" | "chipBell" => 80, "synthBrass" => 62, "supersaw" | "sawPluck" => 81,
        "pluck" => 25, "nylon" => 24, "harp" => 46, "epiano" | "wurli" => 4, "piano" => 0, "vibes" => 11, "marimba" => 12, "kalimba" => 108,
        "steelPan" => 114, "musicBox" => 10, "celesta" => 8, "glass" => 14, "flute" => 73, "whistle" => 78, "clarinet" => 71, "sax" => 65,
        "horn" => 60, "brass" => 61, "strings" => 48, "pizz" => 45, "fiddle" => 110, "steel" => 27, "harmonica" | "melodica" => 22, "organ" => 16,
        "clav" => 7, "leadGuitar" => 30, _ => return None,
    })
}

/// The voice a slot plays in a song: the picked sound, or None for the style's own.
pub fn slot_voice(slot: &str, id: Option<&str>) -> Option<Voice> {
    let id = id?;
    let s = sound(id)?;
    let (sg, ss) = match slot { "lead" => (1.0, 0.0), "counter" => (0.55, 0.0), _ => (0.6, 12.0) };
    let shift = ss + s.shift;
    let idc = id.to_string();
    Some(Voice { name: id.to_string(), gain: s.gain * sg, f: Box::new(move |m, d, r| play(&idc, m + shift, d, r)) })
}
