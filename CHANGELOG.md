# Changelog

## Unreleased

- **Tom Plus is built for Windows and Linux, and not on sale yet.** Fit a song to an exact length, export a seamless loop, stems or a 24-bit WAV, and mix the four parts live in the Composer, the same optional extras as on Apple. You pay on Stripe's page in your browser or paste a key, and Tom checks it on your computer. Until the plans are on sale, the app shows nothing about it. Everything that was free stays free.
- **Copy link and paste work with other apps (Windows and Linux).** Copying a link put it on a clipboard only Tom could read, and a link copied elsewhere couldn't be pasted in.
- **The Composer's tempo fits in a small window (Windows and Linux).** At the smallest window size it was cut off on the right.
- **The title you type in the Composer is the song's name (Windows and Linux).** Songs, the media controls and exported files kept calling it by its tag.
- **Song lengths say the real ranges (Windows and Linux).** Short is 1 to 2 minutes, Full 2 to 3, as the Apple and Android apps already said.
- **A station picked in Android Auto starts that station (Android).** The car sends "play" right after your choice, before the first song is written, and Tom could start the Melody Machine instead. The same goes for a saved song.
- **Tom for Android comes in two editions.** The Google Play edition has the free features and nothing else. The direct download has the same, and will offer the Tom Plus extras (exact length, loops, stems, live mixer, 24-bit WAV) once they are on sale. Until then neither asks for network access.
- **Your plan, any time (Apple).** Every tab has a Tom Plus button (the Mac also has it in the Tom menu). The screen it opens starts with your current plan: Free, monthly or yearly with the date it renews or ends, owned for good, or included with the Miller Suite, with a button to manage a subscription.
- **Siri starts Radio reliably (Apple).** "Play synthwave radio on Tom" wasn't among the phrases Tom gave Siri; now the usual ways to ask are, along with names Siri tends to hear ("synth wave", "lo fi"). On iOS and macOS 27, where Siri treats "play" as a request to audio apps, Tom now answers through Apple's audio schema, so the request doesn't go to Apple Music. And Tom reports back only once music is playing: before, iOS could put it to sleep while the first song was still being written, so nothing played unless the app was already open.
- **Siri keeps the station you asked for (Apple).** "Play synthwave radio on Tom" could start the Mix: Siri was allowed to match the plain "Play Tom radio", and a request without a station fell back to the Mix without a word. Every phrase now names a station, and if the name still gets lost Siri asks which one. A name heard a letter or two off ("sentwave") finds its station, and a plain "play Tom" on iOS 27 starts with the station you played last.
- **Siri learns that Tom plays your stations (Apple).** Siri could give a request meant for Tom to another audio app, such as Podcasts. Tom now tells the system which stations it has (iOS and macOS 27) and which ones you play in the app, which Siri uses to choose an app. This stays on your device.

## 1.0.0 — 2026-12-19

- **Terms of Use and Privacy Policy links on the Tom Plus sheet,** as App Review requires wherever something can be bought.
- **Custom mix for Radio (Apple and Android).** Pick your own set of genres and Radio plays new songs across just those. The core accepts a station id like `mix:jazz,lofi` (the Mix station over the listed styles), so Back, the quick first song and the cover art work as they do on any station. Your picks are remembered on this device; nothing is sent anywhere.
- **Tom Plus unlock in TestFlight and App Review.** The Suite verifier now accepts the sandbox receipts those builds carry, and Tom re-reads its own and the Suite entitlement after every purchase and restore.
- **Radio no longer crashes when a station starts.** The Now Playing artwork handler was tied to the main thread, but the system asks for the picture on its own queue.
- **Radio's Back button replays the song you just heard, and every song has its own cover.** Going back to a station's first song made a different, full-length song, because the first song is written short and Back asked for it the other way. Back now replays the exact songs played this session (Apple and Android). Now Playing, the lock screen, CarPlay, the Android notification and Android Auto now show a cover drawn on the device for each song from its genre and title: the same song always gets the same cover, nothing is downloaded, and no warm hues are used.
- **Tom for Android (native, in `android/`).** Kotlin and Jetpack Compose over the same Rust core as the Apple app: Melody Machine, Radio and Songs, screen for screen. Plays through an AudioTrack with gapless Radio and a gapless looping melody, keeps playing with the screen off, shows lock-screen, notification and Bluetooth controls, and browses stations and saved songs in Android Auto. Opens `wemiller.com/tools/tom/app/` links and `tom://` links, shares links, WAV and MIDI. Includes the Composer (edit a whole song block by block) and one share and export sheet. Dark, gecko-green, large touch targets, TalkBack labels, tablet layout, predictive back. No network permission. Not yet run on a device; see `docs/NATIVE.md` section 5.
- **Groundwork for native Tom apps.** `core/` is a Rust port of the whole engine (generation, instruments, arranger, mixing, WAV and MIDI) for the iPhone, iPad, Mac and Android apps, built to give the same notes for the same `#tag` as this JS engine; `docs/NATIVE.md` is the plan. `scripts/export-vectors.mjs` writes the reference vectors it is tested against. The web app, the CLI and every share link are unchanged. (`lib/` only gained `export` on a few data tables the generator reads.)
- **The volume slider works on iPhone and iPad.** iOS plays a web page's media at the device volume and ignores the level a page sets, so the slider did nothing in Radio, and nothing anywhere in Lockdown Mode (where every mode plays through a media element). Newer iOS versions also report back the level that was set, so Tom no longer noticed and left the slider live. There, Tom now writes the level into the audio itself: a moment after the slider settles, the song playing (and the Radio songs already written) are rewritten at that level and playback carries on from the same place. Mute is instant. The slider is no longer greyed out in Radio.
- **Tom plays in Lockdown Mode.** Safari's Lockdown Mode has no Web Audio ("Can't find variable: AudioContext") and won't play WAV, which silenced both the composer and Radio. There, Tom now encodes each song to AAC with the browser's own encoder (WebCodecs `AudioEncoder`, which Lockdown Mode keeps) and plays it through an `<audio>` element. The scrub bar and looping blocks still work, as plain jumps without the crossfade. Everywhere else nothing changes.
- **Radio starts sooner in Lockdown Mode.** Its first song there is a short one (about 45–70 s, picked from up to 64 candidates in well under a millisecond), so music starts in roughly 10–20 seconds instead of a minute; the rest of the station is unchanged and renders while you listen. The reverbs in each render's mix, most of the work without a JIT, also run at once on a few background workers, with bit-identical audio.
- **Rendering is about 1.7× faster without a JIT.** Lockdown Mode runs JavaScript in an interpreter, roughly 20× slower, where the reverb was most of a render. Its loop now keeps each filter in its own variable instead of looping over objects. Every song renders bit-for-bit the same audio as before.
- **Tom has a new address: [wemiller.com/tools/tom](https://wemiller.com/tools/tom/).** The app is at `wemiller.com/tools/tom/app/`, next to a page about it. `tom.wemiller.com` now forwards every link there, share-link hashes and Siri/Shortcuts start links included, and brings your saved songs, Radio history and settings along on your first visit. The old offline copy retires itself. The CLI prints share links with the new address; old links still decode.

## 0.10.0 — 2026-09-26

- **No more church bells, for real.** 0.7.0 replaced the clangy FM bell (a 3.5:1 ratio that rings like a church bell) as the bells of five styles, but it was still the **counter-line in Lo-fi and Marimba verses** (so it played under most of their songs) and the bells in Hip-Hop and Reggae breaks. Now Lo-fi's counter-line is vibraphone, Marimba's a kalimba, Hip-Hop's bells a glass chime and Reggae's a steel pan. No style uses the old bell. Existing links keep every note; only those voices changed.
- **A wider sound pool.** 13 new instruments (kalimba, music box, harp, nylon guitar, saxophone, clarinet, steel pan, harmonica, whistle, Wurlitzer, soft synth, synth brass, drawbar organ lead) join the voices the styles already had, 37 in all. Each style has a palette of sounds that suit it: Jazz can put the tune on sax, clarinet or piano; Lo-fi on Wurlitzer, nylon guitar, kalimba or sax; Reggae on steel pan or harmonica; Orchestral on flute, clarinet, harp or strings; and so on.
  - **New songs pick their own sounds.** Every song Radio writes, and every **Build a whole song**, picks its melody, counter-line and bell sounds from its style's palette (each keeps the style's own voice about a third of the time), so a station doesn't sound the same song after song.
  - **Choose them yourself.** The composer has **Melody**, **Counter-line** and **Bells** sound menus, and the Melody Machine a **Sound** dial. Links carry the choice (`&sound=kalimba`).
  - MIDI export gives each part its sound's General MIDI program.
- **Many more chords.** Progressions can now ask for sevenths, ninths and sixths (`Imaj7-vi7-ii7-V7`), suspensions and added ninths (`Vsus4`, `IVadd9`), chords borrowed from the parallel key (`bVII`, `bVI`, the minor `IVm`), and secondary dominants (`V/V`, `V7/ii`). `V7` is a dominant seventh in minor keys too.
  - **Type your own** progression in the Melody Machine and in any composer block (it tells you what went wrong if it can't read one). The piano roll names the chords (Cmaj7, D7, Bb, Gsus4…).
  - 36 presets (up from 13): smooth, jazz turnaround, lo-fi, royal road, shimmer, tearjerker, bittersweet, rock ♭VII, heroic ♭VI–♭VII, country II, gospel, Pachelbel, classic minor, flamenco, dorian, funk vamp…
  - New songs draw from about 40 progressions plus each style's own favorites (ii–V turnarounds for Jazz, maj7/9 chains for Lo-fi, ♭VII rock changes, V/V in Country, i7–IV7 vamps in Funk), instead of 15.
- New songs use a new arranger, **gen 3** (`&gen=3`): gen 2's varied forms, plus richer chords and the song's own sounds, and a little less ending sparkle. Links from earlier versions (no `gen`, or `gen=2`) keep every note (golden tests now pin gen 2 too). `tom song --gen 2` builds with the previous arranger.

## 0.9.0 — 2026-09-25

Suggestions from Nigel Lundsten:

- **Volume for every mode.** A volume slider and mute button sit next to Play and work in the Melody Machine, the composer and Radio. Tom remembers the level. (On iPhone and iPad, Radio plays at the volume set with the device's buttons, because iOS doesn't let a web page change the volume of a media element. The slider applies to the Melody Machine and the composer there.)
- **A scrub bar.** Drag the bar under the clock to jump anywhere in a melody or song while it plays. With nothing playing, dragging sets where Play starts. It moves through the Radio song you're hearing too.
- **Loop blocks in the composer.** Tap 🔁 on any blocks (on the brick, or **🔁 Loop** in the inspector) and they play in order, then round again, until you turn a block's loop off or switch **Loop** off. Mark blocks 2 and 3, for example, and you hear 2, 3, 2, 3… Blocks don't have to be next to each other. Play goes straight to the first looped block (unless you've dragged the scrub bar somewhere else), and a song that plays past its loop goes back round to it. Toggling loops while a song plays takes effect at the next block boundary, without re-rendering or stopping, and each jump is a short crossfade so there's no click. Loop marks are saved with the song. They don't change the audio, so exports are the same as before.

## 0.8.1 — 2026-09-23

- **Radio no longer stops after one song when the audio ends a hair early.** iOS fires `pause` just before `ended`, and Radio treated that pause as you pausing unless the element already reported `ended`. If the decoder stopped slightly short of the duration it reported (which depends on each song's exact length), Radio stopped the station and ignored the `ended` that followed. Now only a pause you ask for stops the station, and a watchdog moves on from a song that's sitting at its end without `ended`.
- **Tom updates itself.** iOS keeps a Safari tab or Home Screen app open for days without reloading it, so it could keep running an old version. Tom now checks for a new version whenever it comes back on screen (and every 30 minutes). If nothing is playing it reloads into the new version on its own (your work is saved); otherwise it offers an Update button. The footer shows the version and build.
- **Radio diagnostics** (under the stations): a log of what the player did (songs written, played, ended, paused, and by whom), kept across reloads, with a Copy button for bug reports.
- The lock screen artwork is the app icon, served as a plain URL (the generated image showed as a grey square).
- Next no longer pauses the old song before switching.

## 0.8.0 — 2026-09-23

- **Pick the styles in the Mix.** Choose Mix and toggle styles on or off; the song playing finishes, then the Mix plays only what you picked (still never the same style twice in a row). Links carry it: `#radio:mix&styles=jazz,funk`.
- **Previous and next on the lock screen and in CarPlay**, instead of ±10 s. iOS shows the skip buttons unless a page clears them explicitly, which Radio now does. Previous restarts a song past its first few seconds, and otherwise goes back to the last one (instantly: it stays rendered). Next then returns to where you were. There's a ⏮ button in the app too (and the `p` key).
- **Songs you've heard.** Every song Radio plays is listed under the stations, with Recent and ☆ Saved. Play any of them again, save it (from the list or with **☆ Save this song**), open it in the composer, or copy its link. The last 200 are kept, and saved songs stay forever, all on your device.
- **Radio remembers your settings**: station, the Mix's styles and the history list, between visits.
- **Start a station from Siri, a Shortcut or CarPlay.** Add `&play` to a station link (`#radio:jazz&play`; **Copy start link** under the stations) and use it in a Shortcut's **Open URLs** action. Tom opens and writes the first song. iOS needs one tap before a page can make sound, so the whole screen becomes a big "Tap anywhere to start" button (play on the lock screen works too). After that it's in Now Playing, including in CarPlay.

## 0.7.0 — 2026-09-23

- **Radio keeps going with the screen locked.** A station that had started one song could stall at the next on a locked iPhone: the next song hadn't finished rendering before the lock, the page went quiet when the song ended, and iOS wouldn't let it start the next one. Now:
  - it renders **two songs ahead**, so minutes of music are ready before the screen locks;
  - if the next song still isn't ready, it **plays silence instead of stopping**, so iOS keeps the page running and allows the switch when the song is ready (the lock screen says "Writing the next song…");
  - a render that **stalls or loses its worker** is retried on a fresh one, and if it still fails, play picks up where the queue left off.
- **Renders use about half the memory.** Reverb and echo now run in place, and each mix bus is dropped once it's mixed. A 3-minute song peaks around 430 MB instead of 810 MB. The audio is bit-identical (test).
- **Songs vary much more.** New auto-built songs (Radio, **Build a whole song**, `tom song`) come from a new arranger: six song forms (verse–chorus–verse, songs that open on the chorus, double verses, a repeated last chorus…), different section lengths, verses that sometimes carry their own low melody, second verses and later choruses that build, breaks that can be a breakdown, a drum break, a counter-line or (less often) the hook on bells, and an ending sparkle in about 40% of songs. Their links say `&gen=2`; links without it keep the original arranger, note for note.
- **No more church bells.** Synthwave, Bright Pop, Chiptune, Lo-fi and Marimba had no bell voice of their own, so they fell back to an FM bell tuned to a clangy 3.5:1 ratio. Synthwave played it louder than any other style, through echo and a big reverb. Now Synthwave and Pop use a glassy, in-tune chime at about half the level, Chiptune an 8-bit ding, Lo-fi a high electric piano, and Marimba a high marimba. Existing links keep every note and its timing; only the timbre changed.
- `tom song --gen 1` builds with the original arranger.

## 0.6.0 — 2026-09-23

- **Radio.** Pick a station (any style, or **Mix**, which rotates through every style without repeats) and Tom writes an endless run of new songs, each with a fresh tag, key and tempo (within ±6% of the style's feel). The next song renders while the current one plays.
- **Background playback on iOS.** Radio plays through an audio element, so it keeps going with the screen locked, with Safari in the background, and with the ringer switch on silent. The lock screen and Control Center show the song, station and artwork, with play, pause, next and scrubbing (Media Session).
- Every radio song is an ordinary auto-built song: **Open in the composer** keeps editing it, and **Copy link** shares its `#song:` link. `#radio:<style>` opens a station.
- **Works offline.** A service worker caches the app on your first visit, and Add to Home Screen installs it (manifest and icons). Stamped deploy files are cached for good, the page itself is network-first, and files from older deploys are pruned.
- CLI: `tom radio --station <style|mix> --count N` renders the next songs of a station into a folder. `tom render '#radio:…'` does the same.
- Fixed: the composer's play cursor ran ahead of the blocks (it counted the timeline's padding twice, and drifted further once the timeline scrolled).
- Fixed: Play could start several songs at once if pressed while a song was still rendering, which left audio that Stop couldn't reach, and switching tabs mid-render let the song start on the other tab. Play now shows Stop at once, and Stop or a tab switch cancels a render that's still in progress.
- Fixed: Orchestral and Country endings (timpani, strum) drew from a random seed, so the same link's final hit could differ slightly between renders. The ending's seed now comes from the song's. The notes are unchanged (golden test).

## 0.5.0 — 2026-09-22

- **Country** style: boom-chick (bass alternating root and fifth on 1 and 3, walking up into each chord change; a strummed acoustic guitar on 2 and 4 with an up-strum on the "and" of 4), a brushed two-step kit, banjo forward rolls, a pedal-steel melody that swells in and slides up into its notes, and a fiddle counter-line, in G major at 112 BPM.
- **Funk** style: a syncopated 16th groove (kick on 1, the "a" of 1, the "and" of 3 and the "e" of 4; snare on 2 and 4 with ghost notes; 16th hats with an open hat on the "and" of 4), slap bass that pops the octave and leans on the flat seven, chicken-scratch guitar on 9th chords with dead strokes between accents, keys in the verses and horn-section stabs in the choruses, and a brass lead, in E dorian at 104 BPM.
- New instruments: acoustic strum, pedal steel, fiddle, slap bass, clavinet, brass, scratch guitar.
- Existing links are unchanged (golden note-level test).

## 0.4.0 — 2026-09-22

- **Reggae** style: one-drop drums (nothing on the one; kick and rimshot together on three, a turnaround every fourth bar), a muted guitar skank on 2 and 4, an organ bubble on every off-beat, a deep dub bass that alternates two breathing patterns, and a melodica lead through dub echo, in G major at 76 BPM.
- **EDM** style: four-on-the-floor kick with claps, off-beat open hats and 16th shakers, supersaw chords pumping hard against the kick, an off-beat house bassline, 16th-note saw-pluck arps and a supersaw lead, in F minor at 126 BPM.
- New instruments: rimshot, melodica, drawbar organ, skank chop, dub bass, saw pluck. MIDI maps the rimshot to GM side stick (37).
- Styles can set their own sidechain depth (`pump`); older styles keep the original 0.65. Existing links are unchanged (golden note-level test).

## 0.3.0 — 2026-09-22

- **Hip-Hop** style: boom-bap drums (kick on 1, the "and" of 2 and 3; snare layered with a clap on 2 and 4; swung hats with a ghost note), an 808 that slides into pitch and sustains from each kick to the next, dusty electric-piano chords with off-beat stabs, and a breathy flute hook, in C minor at 90 BPM.
- **Rock** style: distorted power chords (root–fifth–octave, since thirds turn to mud under distortion) that chug palm-muted in quiet sections and ring open in choruses, a driving eighth-note bass, a roomy kit with a tom fill every fourth bar, and an overdriven lead guitar on the melody, in E major at 124 BPM.
- New instruments: 808, flute, rhythm guitar, lead guitar, toms. MIDI maps toms to GM 47.
- Existing links are unchanged: the golden note-level test passes against 0.1.0.

## 0.2.0 — 2026-09-22

- **Jazz** style: walking upright bass (roots on the downbeat, chord tones between, a chromatic step into every next chord), swung ride with hi-hat on 2 and 4 and brush ghost notes, rootless 3-5-7-9 piano voicings in a Charleston comp, and a swung vibraphone melody over ii–V–I changes.
- **Orchestral** style: divided strings that swell in, a french-horn melody, pizzicato arpeggios, low strings, timpani tuned to the key with timpani rolls for builds, celesta bells, and a concert-hall reverb.
- New instruments: upright bass, ride cymbal, brush snare, vibraphone, jazz piano, string ensemble, pizzicato, french horn, timpani, concert bass drum, celesta. MIDI export adds a Timpani track and GM ride/brush/bass-drum notes.
- **Share links are now a promise.** Bare hashtags pick their style from the original five styles, frozen, so adding styles never changes a link someone already shared. Golden note-level hashes in the tests enforce it (audio samples can differ in the last bit across CPU architectures; the notes cannot).

## 0.1.0 — 2026-09-22

First release.

- **Melody Machine** (web): one button for a new melody, with dials for style, key, mode, tempo, bars, busy-ness, syncopation, shape, phrase form, register, chords and backing. Turning a dial keeps the seed, so you shape the same melody.
- **Composer** (web): snap Intro, Verse, Build, Chorus, Break, Outro and Ending blocks together like Lego. Each block has its own layers, drums, filter sweep, chords and melody dials. **Auto** builds a whole song, finishes a partial one, or re-rolls one block; locked blocks are never touched.
- **CLI**: `tom melody`, `tom song`, `tom jingle` (lands a final hit at an exact time, for video end cards), `tom render` (blueprints from the composer), `tom compose`, `tom styles`, `tom doctor`.
- Five styles: Synthwave, Bright Pop, Chiptune, Lo-fi, Marimba.
- Melody generator: motif + phrase form (AABA, ABAB, …) + contour, strong beats on chord tones, gap-filled leaps, no tritone leaps, tonic cadence.
- Export WAV and Standard MIDI (one track per layer, GM drums); ffmpeg adds m4a/mp3 and loudness normalization in the CLI.
- Deterministic: the same blueprint and seed give the same notes everywhere, and byte-identical audio on the same machine.
- Zero dependencies. The same engine runs in Node and in the browser (Web Worker).
