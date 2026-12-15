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

// ── blueprints: every arranger, every style, radio, and share links ─────────────────────────────────────────
const { autoSong, jingle, melodySong, autoFill } = await import('../lib/blueprint.mjs');
const { STYLE_IDS } = await import('../lib/styles.mjs');
const { songFromTag, songHash, melodyHash, decodeShare, randomTag } = await import('../lib/share.mjs');
const { radioTrack, STATIONS } = await import('../lib/radio.mjs');
const { timeline } = await import('../lib/arrange.mjs');
const clean = (v) => JSON.parse(JSON.stringify(v, (k, x) => (k === 'id' ? undefined : x)));

const songs = [];
for (const style of STYLE_IDS) {
  for (const length of ['full', 'short', 'loop']) {
    for (const seed of [1, 42, 'sunset-drive']) {
      for (const [variety, rich] of [[false, false], [true, false], [true, true]]) {
        const opts = { style, seed, length, variety, rich };
        songs.push({ opts, song: clean(autoSong(opts)) });
      }
    }
  }
}
songs.push({ opts: { style: 'jazz', seed: 7, length: 'full', key: 'Eb', mode: 'dorian', bpm: 121, variety: true, rich: true }, song: clean(autoSong({ style: 'jazz', seed: 7, key: 'Eb', mode: 'dorian', bpm: 121, variety: true, rich: true })) });
write('songs.json', songs);

write('jingles.json', STYLE_IDS.flatMap((style) => [[1, 9.1, 6.75], [7, 12, 4.2], [3, 20, 15.5], [9, 2, 0.9]].map(([seed, length, hit]) => ({ args: { style, seed, length, hit }, song: clean(jingle({ style, seed, length, hit })) }))));

const melodyArgs = [];
for (const tag of ['sunset-drive', 'birthday-song', 'road-trip', 'mellow-gecko-5', 'quiet-owl-7']) {
  const p = melodyFromTag(tag);
  melodyArgs.push({ params: p, song: clean(melodySong({ ...p, progression: p.progression || undefined, ending: true })) });
}
write('melody-songs.json', melodyArgs);

const fromTag = [];
for (const style of [undefined, 'chip', 'jazz', 'funk', 'edm']) for (const gen of [1, 2, 3]) for (const tag of ['quiet-owl-7', 'neon-tide-3', 99]) {
  fromTag.push({ args: { tag, style, gen, length: 'short' }, song: clean(songFromTag(tag, { length: 'short', style, gen })), hash: songHash(songFromTag(tag, { length: 'short', style, gen })) });
}
write('song-from-tag.json', fromTag);

const radio = [];
for (const station of STATIONS) for (const seed of [1, 'abc', 20260926]) for (const n of [0, 1, 2, 5]) {
  const song = radioTrack(station, seed, n);
  radio.push({ station, seed, n, song: clean(song), hash: songHash(song), duration: timeline(song).duration });
}
for (const styles of [['jazz', 'funk'], ['lofi'], ['nope'], []]) for (let n = 0; n < 6; n++) {
  const song = radioTrack('mix', 'mixed', n, { styles });
  radio.push({ station: 'mix', seed: 'mixed', n, styles, song: clean(song), hash: songHash(song) });
}
for (const station of ['synthwave', 'jazz', 'mix']) for (const seed of [1, 5]) {
  const song = radioTrack(station, seed, 0, { quickStart: true });
  radio.push({ station, seed, n: 0, quickStart: true, song: clean(song), duration: timeline(song).duration });
}
write('radio.json', radio);

const links = ['#sunset-drive', '#birthday-song', '#road-trip&style=chip&busy=0.8', '#song:road-trip&length=short', '#song:quiet-owl-7&length=short&gen=2', '#song:neon-tide-3&style=jazz&length=short&gen=2', '#song:dusty-kite-9&style=funk&length=short&gen=2',
  'https://wemiller.com/tools/tom/app/#sunset-drive&pad=0&bass=0&drums=full&sync=0.1&shape=wave&form=ABCD&reg=2&bars=16&chords=1-5-6-4&sound=harp&key=F%23&mode=dorian&bpm=90',
  '#radio:jazz&play', '#radio', '#song:x&style=edm&bpm=130&key=Eb&gen=3', '#42', '#Hello%20World', ''];
write('links.json', links.map((l) => {
  const d = decodeShare(l);
  if (!d) return { link: l, kind: null };
  if (d.kind === 'melody') return { link: l, kind: 'melody', params: d.params, hash: melodyHash(d.params), song: clean(melodySong({ ...d.params, progression: d.params.progression || undefined, ending: true })) };
  if (d.kind === 'song') return { link: l, kind: 'song', song: clean(d.song), hash: songHash(d.song) };
  return { link: l, kind: 'radio', station: d.station };
}));
// an edited song round-trips through #song=<base64>
const ed = songFromTag('road-trip', { length: 'short' });
const edited = { ...ed, edited: true, blocks: ed.blocks.map((b, i) => (i === 1 ? { ...b, bars: 4 } : b)) };
write('edited-link.json', { hash: songHash(edited), song: clean(decodeShare(songHash(edited)).song) });
const base = songFromTag('rocket-1', { length: 'short', gen: 3 });
write('fill.json', [{ seed: 5, reroll: false, length: 'full' }, { seed: 9, reroll: true, length: 'short' }].map((o) => {
  const part = { ...base, blocks: base.blocks.slice(0, 2).map((b, i) => ({ ...b, locked: i === 0 })) };
  const filled = autoFill(part, o);
  return { opts: o, partial: clean(part), filled: clean({ ...filled, blocks: filled.blocks.map((b) => (b.type === 'hit' ? { ...b, seed: 0 } : b)) }) };
}));
console.log('blueprint vectors written');

// ── rendering: the note events of many songs (hashed) and the audio of a few ────────────────────────────────
const { render } = await import('../lib/arrange.mjs');
const fnv = (s) => { let h = 2166136261 >>> 0; for (let i = 0; i < s.length; i++) { h ^= s.charCodeAt(i); h = Math.imul(h, 16777619) >>> 0; } return h; };
const q6 = (x) => Math.round(x * 1e6);
const eventLine = (e) => `${e.track}|${e.voice}|${e.midi ?? e.drum}|${q6(e.t)}|${q6(e.dur)}|${q6(e.vel)}|${e.open ? 1 : 0}`;
const caseOf = (label, bp, full = false) => {
  const r = render(bp);
  const lines = r.events.map(eventLine);
  const pcm = r.L;
  let peak = 0, sum = 0;
  for (let i = 0; i < pcm.length; i++) { const a = Math.abs(pcm[i]); if (a > peak) peak = a; sum += pcm[i] * pcm[i]; }
  return { label, song: clean(bp), count: lines.length, hash: fnv(lines.join(';')), duration: r.duration,
    ...(full ? { events: lines.slice(0, 60) } : {}), pcm: { n: pcm.length, peak, rms: Math.sqrt(sum / pcm.length), stride: Array.from({ length: Math.floor(pcm.length / 9973) }, (_, k) => pcm[k * 9973]), strideR: Array.from({ length: Math.floor(pcm.length / 9973) }, (_, k) => r.R[k * 9973]) } };
};
const renders = [];
const GOLD = ['#sunset-drive', '#birthday-song', '#road-trip&style=chip&busy=0.8', '#song:road-trip&length=short', '#song:quiet-owl-7&length=short&gen=2', '#song:neon-tide-3&style=jazz&length=short&gen=2', '#song:dusty-kite-9&style=funk&length=short&gen=2'];
for (const link of GOLD) {
  const d = decodeShare(link);
  const bp = d.kind === 'melody' ? melodySong({ ...d.params, progression: d.params.progression || undefined, ending: true }) : d.song;
  renders.push(caseOf(link, bp, renders.length < 2));
}
for (const style of STYLE_IDS) for (const gen of [1, 3]) renders.push(caseOf(`${style} gen${gen}`, songFromTag(`render-${style}`, { length: 'short', style, gen })));
renders.push(caseOf('jingle', jingle({ style: 'synthwave', seed: 1 })));
renders.push(caseOf('jingle funk', jingle({ style: 'funk', seed: 3, length: 12, hit: 4.2 })));
renders.push(caseOf('melody jazz', melodySong({ style: 'jazz', seed: 'walk', bars: 8, drums: 'none', ending: false })));
renders.push(caseOf('swung-sparkle', { ...songFromTag('swing-x', { length: 'short', style: 'lofi', gen: 3 }) }));
write('renders.json', renders);
console.log('render vectors:', renders.length, 'cases');

// ── file formats: the MIDI file and WAV header of a few songs ───────────────────────────────────────────────
const { toMidi } = await import('../lib/midi.mjs');
const { encodeWav } = await import('../lib/wav.mjs');
const hex = (u8) => Buffer.from(u8).toString('hex');
write('files.json', [['pop', 'file-a'], ['jazz', 'file-b'], ['rock', 'file-c'], ['funk', 'file-d']].map(([style, tag]) => {
  const bp = songFromTag(tag, { length: 'short', style, gen: 3 });
  const r = render(bp);
  const wav = encodeWav(r.L, r.R);
  return { song: clean(bp), midi: hex(toMidi(r.events, r.bpm, bp.title)), wavLen: wav.length, wavHead: hex(wav.subarray(0, 44)), wavSampleHex: hex(wav.subarray(44 + 4 * 50000, 44 + 4 * 50050)) };
}));
console.log('file vectors written');
