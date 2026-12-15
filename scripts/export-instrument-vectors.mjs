// Writes core/tests/vectors/instruments.json: every instrument, a few argument sets, its length, RMS and every
// 53rd sample. Rust arguments are listed in the Rust signature order (the rng is implied by `rng: true`).
import { writeFileSync, mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import { rng } from '../lib/rng.mjs';
import * as I from '../lib/instruments.mjs';

const OUT = join(dirname(fileURLToPath(import.meta.url)), '..', 'core', 'tests', 'vectors');
mkdirSync(OUT, { recursive: true });
const C = [57, 60, 64, 67];
// name: [takesRng, adapter(r, ...args), arg sets]
const T = {
  kick: [1, (r, g) => I.kick(r, g), [[1], [0.6]]],
  snare: [1, (r, tone, g, tail) => I.snare(r, tone, g, tail), [[190, 1, 0.12], [240, 0.7, 0.2]]],
  clap: [1, (r, g) => I.clap(r, g), [[1], [0.5]]],
  hat: [1, (r, g, open) => I.hat(r, g, open), [[1, false], [0.8, true]]],
  shaker: [1, (r, g) => I.shaker(r, g), [[1], [0.4]]],
  crash: [1, (r, g) => I.crash(r, g), [[1], [0.5]]],
  riser: [1, (r, d) => I.riser(r, d), [[2.4], [0.7]]],
  pluck: [1, (r, m, d, b) => I.pluck(r, m, d, b), [[57, 0.5, 0.5], [72, 0.9, 0.97], [45, 0.1, 0.2]]],
  supersaw: [0, (m, d, fc, v) => I.supersaw(m, d, fc, v), [[60, 0.6, 3000, 5], [48, 0.3, 5200, 3]]],
  epiano: [0, (m, d) => I.epiano(m, d), [[60, 0.5], [72, 1.2]]],
  marimba: [0, (m, d) => I.marimba(m, d), [[60, 0.5], [72, 0.2]]],
  bell: [0, (m, d) => I.bell(m, d), [[72, 1.2], [60, 0.4]]],
  glass: [0, (m, d) => I.glass(m, d), [[72, 1.2], [60, 2.0]]],
  chip_bell: [0, (m, d) => I.chipBell(m, d), [[72, 1.2], [60, 0.4]]],
  sqlead: [0, (m, d, duty) => I.sqlead(m, d, duty), [[60, 0.3, 0.25], [72, 0.15, 0.5]]],
  tribass: [0, (m, d) => I.tribass(m, d), [[40, 0.4], [33, 0.2]]],
  sawbass: [0, (m, d, fc) => I.sawbass(m, d, fc), [[36, 0.4, 900], [40, 0.2, 1500]]],
  subbass: [0, (m, d) => I.subbass(m, d), [[33, 1.5], [36, 0.3]]],
  pad: [0, (n, d, fc) => I.pad(n, d, fc), [[C, 2.0, 1800], [[57, 64], 1.0, 2400]]],
  lead: [0, (m, d) => I.lead(m, d), [[69, 0.5], [76, 0.2], [60, 1.1]]],
  upright: [0, (m, d) => I.upright(m, d), [[40, 0.5], [45, 0.1]]],
  ride: [1, (r, g) => I.ride(r, g), [[1], [0.5]]],
  brush: [1, (r, g) => I.brush(r, g), [[1], [0.5]]],
  vibes: [0, (m, d) => I.vibes(m, d), [[67, 0.5], [60, 1.0]]],
  piano: [0, (m, d) => I.piano(m, d), [[60, 0.5], [72, 1.0]]],
  strings: [0, (n, d, fc) => I.strings(n, d, fc), [[C, 1.5, 2600], [[60], 0.6, 3400]]],
  pizz: [0, (m, d) => I.pizz(m, d), [[60, 0.35], [72, 0.1]]],
  horn: [0, (m, d) => I.horn(m, d), [[55, 0.6], [60, 1.2]]],
  timpani: [1, (r, m, g) => I.timpani(r, m, g), [[43, 1], [48, 0.6]]],
  bassdrum: [1, (r, g) => I.bassdrum(r, g), [[1], [0.5]]],
  celesta: [0, (m, d) => I.celesta(m, d), [[72, 1], [79, 0.3]]],
  eight08: [0, (m, d) => I.eight08(m, d), [[36, 0.5], [31, 0.1]]],
  flute: [1, (r, m, d) => I.flute(r, m, d), [[72, 0.5], [79, 1.0]]],
  guitar: [0, (n, d, mute) => I.guitar(n, d, { mute }), [[[45, 52], 0.5, false], [[45, 52], 0.2, true]]],
  lead_guitar: [0, (m, d) => I.leadGuitar(m, d), [[69, 0.5], [76, 0.1]]],
  tom_drum: [1, (r, tone, g) => I.tomDrum(r, tone, g), [[120, 1], [160, 0.6]]],
  rim: [1, (r, g) => I.rim(r, g), [[1], [0.5]]],
  melodica: [1, (r, m, d) => I.melodica(r, m, d), [[67, 0.5], [72, 0.1]]],
  organ: [0, (n, d) => I.organ(n, d), [[C, 0.4], [[48], 0.1]]],
  chop: [0, (n, d) => I.chop(n, d), [[C, 0.12], [[48, 55], 0.3]]],
  dub_bass: [0, (m, d) => I.dubBass(m, d), [[36, 0.5], [40, 0.05]]],
  saw_pluck: [0, (m, d) => I.sawPluck(m, d), [[64, 0.2], [72, 0.05]]],
  strum: [1, (r, n, d, up, spread) => I.strum(r, n, d, { up, spread }), [[C, 0.6, false, 0.012], [C, 0.4, true, 0.02]]],
  steel: [0, (m, d) => I.steel(m, d), [[64, 0.5], [60, 0.2]]],
  fiddle: [0, (m, d) => I.fiddle(m, d), [[67, 0.5], [72, 0.1]]],
  slap_bass: [0, (m, d, pop) => I.slapBass(m, d, { pop }), [[40, 0.3, false], [52, 0.1, true]]],
  clav: [0, (m, d) => I.clav(m, d), [[60, 0.2], [64, 0.02]]],
  brass: [0, (m, d) => I.brass(m, d), [[60, 0.4], [67, 0.05]]],
  scratch: [1, (r, n, d, dead) => I.scratch(r, n, d, { dead }), [[C, 0.08, false], [C, 0.08, true]]],
  kalimba: [0, (m, d) => I.kalimba(m, d), [[72, 0.8], [79, 0.2]]],
  music_box: [0, (m, d) => I.musicBox(m, d), [[79, 1], [84, 0.3]]],
  harp: [1, (r, m, d) => I.harp(r, m, d), [[67, 0.5], [72, 1.4]]],
  nylon: [1, (r, m, d) => I.nylon(r, m, d), [[60, 0.3], [55, 0.9]]],
  sax: [1, (r, m, d) => I.sax(r, m, d), [[55, 0.5], [60, 0.05]]],
  clarinet: [0, (m, d) => I.clarinet(m, d), [[64, 0.5], [60, 0.05]]],
  steel_pan: [0, (m, d) => I.steelPan(m, d), [[72, 0.8], [67, 0.2]]],
  harmonica: [0, (m, d) => I.harmonica(m, d), [[67, 0.5], [72, 0.05]]],
  whistle: [1, (r, m, d) => I.whistle(r, m, d), [[79, 0.5], [84, 0.05]]],
  wurli: [0, (m, d) => I.wurli(m, d), [[60, 0.5], [67, 0.1]]],
  soft_synth: [0, (m, d) => I.softSynth(m, d), [[60, 0.5], [72, 0.05]]],
  synth_brass: [0, (m, d) => I.synthBrass(m, d), [[60, 0.5], [67, 0.05]]],
  organ_lead: [0, (m, d) => I.organLead(m, d), [[64, 0.5], [60, 0.05]]],
};
const out = [];
for (const [name, [takesRng, fn, sets]] of Object.entries(T)) {
  for (const args of sets) {
    const sig = takesRng ? fn(rng(`inst:${name}`), ...args) : fn(...args);
    let ss = 0; const samples = [];
    for (let i = 0; i < sig.length; i++) { ss += sig[i] * sig[i]; if (i % 53 === 0) samples.push(sig[i]); }
    out.push({ name, rng: !!takesRng, args, length: sig.length, rms: Math.sqrt(ss / Math.max(1, sig.length)), samples });
  }
}
writeFileSync(join(OUT, 'instruments.json'), JSON.stringify(out));
console.log(`${out.length} instrument vectors, ${Object.keys(T).length} instruments`);
