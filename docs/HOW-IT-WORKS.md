# How Tom works

What goes on inside the gecko: how a word becomes a tune, and where to find it in the code.

- **Blueprints.** A song is a JSON list of blocks. Each block says *which* layers play and how its melody is shaped; each style says *how* those layers sound. The web app, the CLI and share links all produce the same blueprint for the same input.
- **Melodies with memory.** A motif (a bar of rhythm plus a melodic shape) is invented for each letter of the phrase form, then replayed. That repetition is what makes a tune hummable instead of a random walk. The contour steers the line, strong beats land on chord tones, every leap is answered by a step back, there are no tritone leaps, and the phrase resolves to the tonic.
- **Synthesis from scratch.** Band-limited oscillators, Karplus–Strong plucks, FM electric piano and chimes, biquad filters, a Freeverb reverb, echo, kick-driven sidechain and a soft-clipping master bus, all in plain JavaScript on `Float32Array`s. The same code runs in Node and in a Web Worker in the browser.
- **Deterministic.** Every random choice comes from a seeded generator, and each layer draws from its own forked stream, so changing one part never reshuffles another. The notes are identical everywhere. On one machine the audio is byte-identical too; across different CPUs, `sin`/`exp` can round differently in the last bit, far below anything audible.

```
lib/
  rng.mjs         seeded randomness (mulberry32, forkable streams)
  dsp.mjs         oscillators, envelopes, filters, reverb, mix bus
  instruments.mjs drums, plucks, pads, leads, bass
  theory.mjs      scales, chords, progressions, the melody generator
  styles.mjs      the styles (synthwave, pop, chip, lofi, marimba, jazz, orchestral, hiphop, rock, reggae, edm, country, funk)
  sounds.mjs      the melodic sound pool, and which sounds suit each style
  blueprint.mjs   blocks, Auto song / finish / surprise, jingles, melodies
  arrange.mjs     blueprint → audio + note events
  share.mjs       hashtag seeds and share links
  radio.mjs       stations: track n of a station, as a song with its own link
  wav.mjs midi.mjs  file writers
web/              the web app (no build step); sw.js caches it for offline use
tom.mjs           the CLI
```

Run the tests with `npm test`.
