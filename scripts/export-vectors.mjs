// Writes the reference vectors the native Rust core must reproduce exactly.
// JS is the reference: run `node scripts/export-vectors.mjs` after any change to generation,
// and commit the result (a diff here is a breaking change to every share link).
import { writeFileSync, mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import { rng, seedOf } from '../lib/rng.mjs';
import { tagOf, melodyFromTag } from '../lib/share.mjs';
import { SCALES, parseKey, parseProgression, chordOf, layoutChords, generateMelody, CONTOUR_NAMES } from '../lib/theory.mjs';

const OUT = join(dirname(fileURLToPath(import.meta.url)), '..', 'core', 'tests', 'vectors');
mkdirSync(OUT, { recursive: true });
const write = (name, v) => writeFileSync(join(OUT, name), JSON.stringify(v));

// rng: seeds of every kind a link can carry, plus the first draws of each helper.
const seeds = ['sunset-drive', 'road-trip', 'quiet-owl-7', '', 'a', 'café-déjà', '日本語のタグ', 42, 0, 1e6, 123456789, 'tag:x', '#Sunset Drive!'];
write('rng.json', seeds.map((s) => {
  const r = rng(s), f = rng(s).fork('lead');
  const q = rng(s);
  return {
    seed: s, seedOf: seedOf(s), next: Array.from({ length: 16 }, () => r.next()),
    fork: Array.from({ length: 8 }, () => f.next()),
    ints: Array.from({ length: 8 }, () => q.int(-3, 9)),
    chances: Array.from({ length: 8 }, () => q.chance(0.37)),
    weighted: Array.from({ length: 8 }, () => q.weighted([['a', 1], ['b', 2.5], ['c', 0.25]])),
  };
}));

// tags
const tagInputs = ['#Sunset Drive!', '#42', 'Mellow Gecko 42', '  --hello--  ', 'ÀÉÎ café', '日本語', '', '#', 'x'.repeat(80), 'a/b\\c?d', '007', '3.5', 'Ünïcödé'];
write('tags.json', tagInputs.map((i) => ({ input: i, tag: tagOf(i) })));
const tagsForMelody = [];
for (let i = 0; i < 120; i++) tagsForMelody.push(`mellow-gecko-${i}`);
tagsForMelody.push('sunset-drive', 'birthday-song', 'road-trip', 42, 7, 'café-déjà');
write('melody-from-tag.json', tagsForMelody.map((t) => ({ tag: t, recipe: melodyFromTag(t) })));

// progressions and chords
const progs = ['1-5-6-4', 'vi-IV-I-V', '6:4,7:4,1:8', 'Imaj7-vi7-ii7-V7', 'Vsus4 IVadd9', 'bVII-bVI-IVm', 'V/V,V7/ii,IV/IV', 'I9-iv6-viidim-bII', 'IM-iim7-#IV', 'i7-IV7'];
const modes = Object.keys(SCALES);
write('progressions.json', progs.map((p) => ({
  spec: p, parsed: parseProgression(p),
  chords: modes.map((m) => ({ mode: m, root: 57, notes: parseProgression(p).map((c) => chordOf(57, SCALES[m], c)), sevenths: parseProgression(p).map((c) => chordOf(48, SCALES[m], c, true)) })),
  layout: layoutChords(parseProgression(p), 8),
})));
write('keys.json', ['A', 'F#', 'Eb', 'C4', 'bb', 'G#3', 60, '57'].map((k) => ({ key: k, midi: parseKey(k) })));

// melodies: every contour and form, several densities, modes and seeds
const melodies = [];
let n = 0;
for (const mode of ['major', 'minor', 'dorian', 'pentatonic', 'minor-pentatonic', 'mixolydian']) {
  for (const contour of CONTOUR_NAMES) {
    for (const form of ['AABA', 'ABAB', 'AAAB', 'ABAC', 'ABCD']) {
      for (const [density, syncopation] of [[0.3, 0.15], [0.5, 0.3], [0.7, 0.5], [1, 1], [0, 0]]) {
        const seed = `m${n++}`;
        const root = parseKey(['A', 'C', 'F', 'Bb', 'E', 'F#'][n % 6]);
        const bars = [4, 8, 16, 1][n % 4];
        const prog = progs[n % progs.length];
        const spans = layoutChords(parseProgression(prog), bars);
        const opts = { root, scale: mode, spans, bars, density, syncopation, form, contour };
        if (n % 3 === 0) opts.register = [root + 7, root + 31];
        if (n % 7 === 0) opts.phraseBars = 2;
        melodies.push({ seed, prog, opts: { ...opts, spans: undefined }, notes: generateMelody(rng(seed), opts) });
      }
    }
  }
}
write('melodies.json', melodies);

// the contour curves, so the core's own sin can be checked against V8 on a dense grid
const sins = [];
for (let i = 0; i <= 4000; i++) { const x = i / 4000; sins.push([x, Math.sin(Math.PI * x), Math.sin(2 * Math.PI * x)]); }
for (let i = 0; i < 3000; i++) { const x = (i * 0.0021) - 3; sins.push([x, Math.sin(x), Math.sin(2 * x)]); }
write('sin.json', sins);
console.log(`vectors written to ${OUT}`);
