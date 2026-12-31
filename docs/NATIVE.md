# Tom native apps: design note

Status: proposal plus the first build step (the Rust core, `core/`). Written 2026-12-14.
No prices appear here or anywhere in this repo. Prices come only from StoreKit (Apple) or Stripe through the shared licensing worker (direct Android).

## 1. How the native apps get the engine

The engine is `lib/` (about 3,400 lines): rng, theory, styles, blueprint, radio, share (generation, which must match note for note), and dsp, instruments, arrange, sounds, wav, midi (rendering, which only has to sound the same). The web app and the CLI keep using the JS engine. Monkr's `animate --music` shells out to `tom jingle`, so the CLI is untouched by any option below.

| Option | One-off cost | Ongoing cost | Verdict |
|---|---|---|---|
| A. Embed the JS engine (JavaScriptCore on Apple, QuickJS on Android) | Days | Lowest drift (one engine) | Rejected. iOS apps get no JIT outside WKWebView, and the repo's own Lockdown-Mode notes say an interpreter renders about 20x slower, mostly reverb. It is also a JS runtime inside the app, which is what "not a webview" is trying to avoid. A hybrid (JS for notes, native for DSP) still needs the whole DSP half ported, so it saves little. |
| B. Port twice, to Swift and to Kotlin | About 2 x 3,400 lines | Three engines to keep in step; every engine change lands three times | Rejected. One person keeps 24+ apps alive in spare time. |
| C. Kotlin Multiplatform engine | One port | Kotlin/Native on Apple, Gradle in the Apple build, GC in the audio path | Second choice. Fine, but pulls Gradle into every Apple build and the owner already has the Rust toolchain. |
| **D. One Rust core behind a small C ABI (recommended)** | One port, about 3,400 lines | JS reference plus Rust core, golden vectors tie them | **Chosen.** Swift and Kotlin only wrap about 12 functions, so all UI and audio output are native Swift and Kotlin and there is no webview and no JS runtime. Rust is already in the owner's stack (Haven cargo suites, cargo-ndk and cargo-tauri installed), has no GC pauses, builds an xcframework (arm64 only, Mac is arm64-only) and `.so` files through cargo-ndk, and can later compile to WASM so the web app could share the core. |

### How "same `#tag`, same notes on every platform" is proved

1. `scripts/export-vectors.mjs` (JS, the reference) writes `core/tests/vectors/*.json`: rng streams, `tagOf`, `melodyFromTag`, progression parsing, chord spelling, and `generateMelody` note events, then later whole `render().events` logs for every GOLDEN link plus each style, `gen` 1/2/3 and radio track.
2. `cargo test` in `core/` must reproduce them exactly (note events compared at the same rounding the golden test uses). The same vectors ship to the Swift and Kotlin test targets, which call the core through the C ABI, so the wrappers are proven too.
3. PCM is held to a tolerance (RMS error against the JS render), never a hash. The repo already says PCM hashes differ across CPU architectures.

Known traps handled in the port, each with a test: `Math.imul` and `>>>0` (wrapping u32), `Math.round` (rounds halves up, not away from zero), `%` on negatives, `toFixed(2)`, object key order (`Object.keys(STYLES)` order is part of the format), number-to-string for numeric seeds, `\p{L}\p{N}` and NFKD in `tagOf` (Swift and Kotlin normalise the tag with the platform's own NFKD, then pass it in), and `Math.sin` in the contour curves. The core carries its own fdlibm `sin` so it gives one answer on every CPU and OS. Node itself differs from Node on x86 by one ulp here (V8 on arm64 fuses multiply-adds), so the test allows one ulp against Node and the 800-melody test proves no note ever lands on that difference.

### Where things live

`core/` (Rust, AGPL-3.0-or-later, zero crates) -> `apple/` (SwiftPM `TomKit`: C ABI wrapper, AVAudioEngine playback, SwiftUI app for iPhone, iPad and Mac) and `android/` (Kotlin, Compose, JNI wrapper). Playback of pre-rendered songs: AVAudioEngine with `MPNowPlayingInfoCenter` on Apple; on Android `AudioTrack` streaming (AAudio underneath) inside a Media3 session, which gives background play, the lock screen and Android Auto. Oboe or raw AAudio comes in only for the live performance mixer (section 2), the one place that needs low latency. That is a deliberate step away from "Oboe or AAudio" for phase 1 and is the owner's call.

### Phases

0. Core: rng, tags, theory, melody, vectors. **Done in this branch:** 8 reference tests green, 810 generated melodies identical note for note to JS.
1. Core: styles' data, blueprint, Auto, jingle, Radio, share links, JSON. **Done:** 10 more tests green. All 13 styles x 3 lengths x gen 1/2/3 build the identical blueprint, jingles, Radio tracks for every station (including Mix with chosen styles and quick start), link encode and decode, edited `#song=` links and Auto-finish match JS exactly. `scripts/export-data.mjs` generates `core/src/data.rs` from `lib/` so the tables cannot drift. 
   - **Stage 1b done:** the whole engine is in the core, not only the notes: `dsp`, all 62 `instruments`, the style hooks (`styles`), the sound pool (`sounds`) and the arranger (`arrange`), plus `wav` and `midi`. Against the JS engine: every note event of 37 renders matches (the seven golden links, all 13 styles at gen 1 and 3, jingles, a swung Lo-fi and a walking Jazz bass); the audio matches at every sampled point (largest difference 0 on this Mac, tolerance 3e-3 for other CPUs); and the MIDI files and WAV bytes are identical. The four reverb and echo channels render on their own threads, with the same arithmetic. Phase 2 is therefore folded into phase 1: what is left of it is a C ABI and timing on a phone-class CPU.
   - **Stage 2 done (Apple):** `core/src/ffi.rs` is the C interface (JSON in and out, float PCM out; header in `core/include`), `apple/scripts/build-xcframework.sh` builds the arm64 xcframework (macOS, iPhone, Simulator), `apple/TomKit` wraps it (engine, AVAudioEngine player with Now Playing and remote commands, Radio with next-song prefetch, Library), and `apple/App` is the SwiftUI app for iPhone, iPad and Mac: Melody Machine (all dials, live re-render in about 80 ms), Radio, Songs (make a song, open a link, saved list), mini player, share links, WAV and MIDI export. It builds for macOS, iPhone and the Simulator with warnings as errors; the engine bridge has Swift tests. Not yet verified on screen: that needs the Hank guest.
   - **Composer done (Apple):** timeline of section bricks with a playhead, an inspector for each block (length, layers, drums, filter sweep, chords including typed ones, melody dials), Surprise me, Lock, Copy, Move, Delete, Finish my song, Re-roll unlocked, Add block, and play one block alone; engine calls `tom_make_block`, `tom_auto_block`, `tom_auto_fill`, `tom_block_types`, and `tom_validate` now returns each section's start time.
   - **Optional paid layer, first cut (Apple):** `core/src/export.rs` renders a song fitted to an exact length (tempo solved so the ending ring-out lands on the mark, then trimmed to the exact sample) and a seamless loop (middle pass of three, so the end's reverb tail runs into the start), plus 24-bit WAV; `Tom.stems` renders drums, bass, harmony and melody as aligned files. The app has one Export sheet (free: link, WAV, MIDI; optional: exact length, loop, 24-bit, stems), the plans screen (`TomPaywall.swift` and `PaywallContent.swift` on the shared showcase paywall, StoreKit-supplied prices only, Suite build only; `PlanView.swift` shows the current plan, and explains Tom Plus in the open-source build), and Shortcuts actions (free: play a station; optional: make a song, returns audio). `PlusAccess` unlocks from Tom's own StoreKit products (monthly `com.blainemiller.Tom.pro.monthly`, yearly `com.blainemiller.Tom.pro.yearly`, one-time `com.blainemiller.Tom.lifetime`; prices live only in App Store Connect) or from the Suite (`suiteUnlocked`, wired once the Suite registry carries Tom). Not built yet: iCloud sync, AUv3/Link, performance mixer.
   - **Live mixer (Apple, optional Plus):** `StemMix` + `Tom.mix` in TomKit sum the four stems with per-part level, mute and solo (solo wins); the Composer's Mixer card applies changes live through `Player.replace`. Unit-tested; not yet heard or seen on a device (no audio QA on the host). Not built yet: AUv3, Ableton Link, iCloud sync.
   - **Suite wiring (Apple):** `apple/project.suite.yml` + `apple/tools/gen-suite-project.sh` build the Miller Suite variant (package path at the pinned ark commit; private registry, app icons, test store file and Apple root copied into git-ignored `.suite-inputs/`, where the Suite build's Info.plist is generated too, so its iCloud flag can't reach the open-source build); `apple/App/Suite/` compiles only when `MillerSuite` is linked, so the open-source build stays the free tier. Tests: `apple/SuiteTests` (what is sold to whom, sharing setup, a local purchase) and `apple/SuiteUITests` (one App Review picture per purchase). Both variants build for macOS and iPhone. Tom is in the private registry (utilities); the App Store Connect app record and bundle id `com.blainemiller.Tom` (with the Suite keychain group and iCloud container capabilities) must exist before the Suite products can be created.
2. Core: dsp, instruments, render. PCM within tolerance; WAV, MIDI and stem output.
3. Apple app and Android app shells: Melody Machine, composer, Radio, saved songs, share-link handling.
4. Paid layer (section 3), Suite wiring, then QA in the Hank guest and CI.
5. AUv3 and the performance mixer.

### Next feature: a custom Radio mix (owner idea, 2026-12-19)

Let the listener pick their own set of genres for Radio: a "Custom mix" station that draws songs only from the styles they tick (saved on the device, shown beside the Mix). Not in 1.0.0. Notes for whoever builds it: the core already has a `mix` station that draws across every style (`core/src/radio.rs`), so the change is a station that takes a style list, with the same quick-start first song and the same replay-on-Back rule (keep every played song by index). It needs the same on Apple, Android and desktop, and no prices or paywall: it is a free feature unless the owner says otherwise.

## 2. Why pay for native Tom when the web app is free

The web app already does the listening well: 13 styles, 37 sounds, Radio, scrub bar, loops, offline PWA, WAV and MIDI export, even Lockdown Mode playback. Native must not charge for any of that. What the web app cannot or should not do is where the money is: talking to other software, working on a schedule, and getting a person's music out in exactly the shape their project needs.

Ranked by what people would pay for against the work. Value and work are 1 to 5; score is value divided by work.

| # | Paid feature | Value | Work | Score | Why it earns money |
|---|---|---|---|---|---|
| 1 | **Exact-length and seamless-loop export** (song fitted to N seconds with the hit landing on the last beat; tail-wrapped perfect loops; AAC/WAV) | 4 | 1 | 4.0 | Video editors and creators; the engine already has `jingle()` and the Monkr case. Cheapest strong feature. |
| 2 | **Shortcuts and App Intents "make a song" actions** that return a file (tag, style, length, exact seconds), Siri phrases | 3 | 1 | 3.0 | Automation users; reuses #1. The free tier keeps "play a station". |
| 3 | **Stems and multitrack MIDI** (one WAV per layer: pad, arp, bass, drums, lead, counter, bells; one MIDI track per part with tempo and key; project-ready bundle for Logic, GarageBand, Ableton, FL, Reaper) | 5 | 2 | 2.5 | The reason musicians keep an app like this. Engine already mixes layers on separate buses. Web keeps the single mix (a product choice, not a technical limit). |
| 4 | **Studio quality and longer songs** (24-bit, 48 and 96 kHz, up to 10-minute songs, batch export of a Radio session) | 2 | 1 | 2.0 | Cheap sweetener bundled with #1 and #3. |
| 5 | **iCloud library** (saved songs, collections, history synced across iPhone, iPad, Mac; web is per-device) | 3 | 2 | 1.5 | Apple only; uses the Suite's shared CloudKit setup. Android gets file export and import instead. |
| 6 | **AUv3 MIDI generator plus Ableton Link** (a tag plays as MIDI inside any host, tempo-synced) | 4 | 3 | 1.3 | Highest willingness to pay among musicians, but needs a streaming render path. Phase 5; the full AUv3 instrument after that. |
| 7 | **Performance mixer** (live per-layer mute, solo, filter and fills over the generating song, MIDI-learn) | 3 | 3 | 1.0 | Uses the native low-latency path; a showpiece rather than a need. |
| 8 | **Custom instruments and sample packs** | 4 | 5 | 0.8 | A tag can't carry user samples, so links would stop being the song. Park until the rest is shipped. |

Free because they are table stakes and drive adoption: background and lock-screen play, CarPlay and Android Auto (Apple's audio entitlement needs applying for early), Watch remote, a basic widget, "play a station" intents, saved songs on the device, single WAV and MIDI export. Gating these would be charging for what the web app already offers.

## 3. Proposed free and paid split

Principles from the owner: core free, nice and power-user features paid and always optional; no price in any public copy, repo or registry file; no Google Play Billing.

**Free (everything the web app does, plus native reach):** Melody Machine, composer with Auto, all styles and sounds, Radio and the Mix, share links in and out, saved songs on the device, single-mix WAV and MIDI export, background and lock-screen play, CarPlay or Android Auto, widgets, "play a station" intents.

**Paid, optional ("Tom Studio"):** items 1 to 7 above as they ship: exact-length and loop export, stems and multitrack MIDI, studio quality and long songs, Shortcuts "make a song" actions, iCloud library, AUv3 and Link, performance mixer. Each lock panel and the paywall carry the optional-support note: optional, funds new features and OS fixes, one person maintains 24+ apps in spare time. Features are labelled paid in store copy (guideline 2.3.2). Tom itself is never nagged: a locked feature explains itself once, and listening, writing and sharing never stop.

**How people get it:**
- Apple: a Miller Suite or Ultimate subscription that covers Tom (shared entitlement, below), or Tom's own purchase. Tom's own products, prices and the standalone price are undecided and not written anywhere.
- Android direct builds: Stripe through the shared licensing worker (`POST /v1/checkout`, then claim), same Suite entitlement path as the other apps. Android Play builds have no paid unlock (no Play Billing); the free tier there is complete.
- Web and CLI: unchanged, free, AGPL-3.0-or-later.

### Suite wiring (shared with the Monkr native session)

The Ari, Luma and Sami `miller-suite` branches share one pattern, so Tom and Monkr should too:
- The Swift package `MillerSuite` (`SuiteAccess.isUnlocked(for:)`, `SuiteAppEntitlement`, `SuiteCatalog`, themeable `SuitePaywallView`, grandfather check, keychain-group and CloudKit entitlement stores). Entitlement is Apple's own StoreKit JWS pair re-verified in every app, so no key of ours sits in a binary.
- A per-app file: config (bundle id, own product ids, the shared keychain groups and iCloud container, which the package derives from `MillerSuiteIdentifier` in the Info.plist), an `…OwnEntitlement` conforming to `SuiteAppEntitlement`, an observable model with `isPro` and `require(feature)`, a feature enum, and the paywall host, plus `MillerSuiteRegistry.json` (the bundle ids the app recognises) and a bundled Apple root cert.
- Android and Windows: the Licensing repo's Kotlin client (`clients/kotlin`), keyed by an `app` id in the worker catalog.

Shared pieces to build once for Tom and Monkr (proposal, to settle with the Monkr session): a generic `SuiteGate<Feature>` model in `MillerSuite` so each app writes about 60 lines (config plus feature enum) rather than a 431-line copy; one Kotlin `SuiteGate` over the licensing client; one paywall copy block (optional-support note, trial terms); one registry entry format.

Needed from the owner or the Suite and Licensing sessions, not done here: Tom's bundle id (proposed `com.blainemiller.Tom`), a `SuiteCatalog` entry and an ASC "Miller Suite" group membership, and a `tom` app id in the licensing `catalog.json` and `catalog.live.json` (the Licensing session asks that nobody edits it from another repo). **Confirmed by the owner 2026-12-14:** Tom and Monkr can be part of Suite and Ultimate. The catalog entries, ASC group membership and licensing app ids above are therefore wanted; they still go through the Suite and Licensing sessions. The free tier stays generous.

## 4. Hard rules honoured

Worktree `~/Worktrees/Tom-native` on `native-apps`; nothing pushed, tagged, or sent to App Store Connect or Play; no UI or simulator run on the host; one heavy lane at a time (checked host load before any build); no Gradle runs.

## 5. The Android app (`android/`)

Native Kotlin and Jetpack Compose, no webview, no JS. It matches the Apple app screen for screen: Melody Machine, Composer (a built or opened song as a timeline of blocks you edit: length, layers, drums, filter, chords, melody dials, Play this block, Surprise me, Lock, move, copy, delete, Finish my song, Re-roll; saved between launches), (piano-roll screen, dice, seed, every dial, typed chords, reset), Radio (stations grid, now playing with scrub, previous and next, save, share, history) and Songs (make a song from words, open a link or tag, saved list with rename, remove and share). Status: builds (`assembleDebug` and `assembleRelease`, warnings as errors), 80 unit tests green. Nothing has been run on a phone, an emulator or the Hank guest yet (owner rule: no UI runs on the host Mac).

### Build and test

```
cd android
export PATH=$HOME/.cargo/bin:$PATH JAVA_HOME=/opt/homebrew/opt/openjdk@17 ANDROID_HOME=/opt/homebrew/share/android-commandlinetools
scripts/build-host.sh                  # once: the JNI shim for this Mac, so unit tests run the real engine on the JVM
nice ./gradlew assembleDebug           # runs scripts/build-core.sh first (cargo ndk -> libtom_core.a for arm64-v8a and x86_64)
nice ./gradlew testDebugUnitTest       # 80 tests; EngineTest skips itself if host-out/libtom_jni.dylib is missing
```

One Gradle at a time. Homebrew's Rust has no Android targets, so `~/.cargo/bin` goes first on `PATH`. Versions match the other Android apps here (AGP 9.5.3, Kotlin 2.4.21, Compose BOM 2026.11.01, Media3 1.5.1), minSdk 26.

### How the engine is wrapped

- `app/src/main/cpp/tom_jni.c`: a 150-line JNI shim over `core/include/tom_core.h`, linked statically against `libtom_core.a`. Everything crosses as UTF-8 byte arrays (JNI's own strings are "modified UTF-8" and mangle emoji in tags). The `TomNormalize` callback of `tom_decode_share` is a JNI upcall to `NativeCore.normalizeTag`, which uses `java.text.Normalizer` (NFKD) and lower-cases with `Locale.ROOT`. Audio is copied once, in C, into interleaved 16-bit PCM (rounded and clipped), which halves the memory of a three-minute song against floats.
- `engine/Tom.kt` mirrors `Tom` in Engine.swift (decode, melody, song, radioTrack, catalog, render, randomTag) over a `CoreBackend` interface; `JniBackend` is the Rust core and the unit tests also pass a fake. The WAV and MIDI files are made on demand when exporting, not kept with every song.
- No change to `core/` was needed.

### Playback

- `PcmPlayer` streams to an `AudioTrack` (AAudio underneath, power-saving mode, about a second of buffer) from one writer thread. When a song is fully written it asks `nextProvider` for what follows and keeps writing into the same stream, so Radio's next song (prepared while the current one plays, like Radio.swift) and the Melody Machine's loop start with no gap. Position is the speaker's played-frame count mapped through a short list of segments, and it copes with `flush()` resetting that count or not.
- `TomService` (a Media3 `MediaLibraryService`, foreground type `mediaPlayback`) holds a `MediaLibrarySession` around `TomSessionPlayer`, a `SimpleBasePlayer` that owns no audio and republishes the model's state. It gives the notification, lock-screen and Bluetooth controls (play, pause, scrub, and next and previous for Radio) and Android Auto browse (Radio stations, Saved songs). Media3 only offers next and previous when the playlist has neighbours, so while a station plays the session playlist is placeholder, now playing, placeholder, and a seek onto a placeholder is the skip command.
- `PlaybackGuard`: audio focus (pause for calls, duck for prompts), pause when headphones unplug, and a partial wake lock while playing so the writer thread keeps running with the screen off. The notification permission is asked for the first time music starts.
- The app declares no INTERNET permission: Tom never talks to a server.

### Composer and export

`engine/Blueprint.kt` is an immutable blueprint and block model over the song JSON (mirrors Blueprint.swift); `Tom` gained `song(blueprint)`, `render(blueprint)`, `makeBlock`, `autoBlock`, `autoFill`, `timeline` and `blockTypes` over the new core calls. Every edit in the Composer marks the blueprint `edited`, so its link becomes `#song=…` and carries the changes (without that flag the engine rebuilds the song from its tag and the edits are lost on share; the Apple Composer does not set it yet, see the hand-over note). The share and export sheet (Melody, Radio, Songs, Composer) holds the free items only: link, WAV, MIDI, save. The optional extras (exact length, loop, 24-bit, stems) are not wired on Android; their core calls exist but the Android JNI shim does not expose them.

### Links and storage

Share links are `https://wemiller.com/tools/tom/app/` plus the link hash. The activity handles VIEW for that URL (path prefix `/tools/tom/app`, `autoVerify` set, which needs a Digital Asset Links file on the site before Android opens them without a chooser), the `tom://` scheme and shared plain text. `tom://open#song:quiet-owl-7`, `tom:#song=…`, `tom://radio/jazz`, `tom://song/quiet-owl` and `tom://some-tag` all work (`LinkParser`). Saved songs, Radio history (200 newest) and the Melody Machine's dials are JSON files under `files/Tom/`, like Library.swift and Radio.swift.

### UX

Dark only, the gecko green `#6fcf97` as the only accent, 48 dp and larger touch targets, haptics on dice, tuning, saving and building, TalkBack labels and state descriptions on every control (the piano roll has "forward 5 seconds" and "back 5 seconds" actions), empty states, inline errors, a navigation rail and a two-column Melody Machine from 600 and 840 dp wide, edge to edge, and predictive back (from Radio or Songs, back goes to the Melody Machine before leaving).

Never yellow, gold or amber: the core's style palette contains some, so `SafeColor` swaps any colour in the yellow-to-orange band for coral or teal before it reaches the screen, and `RulesTest` fails the build if any warm hex colour or colour word appears in the app sources, if a price or Play Billing appears, or if INTERNET is requested.

Differences from the Apple app, on purpose: the Songs screen shows a Now Playing card with scrub and transport while a built or opened song plays (the Apple screen has none there, and its mini player hides on the tab that is playing); PCM is 16-bit.

### What still needs a device or the Hank guest

Everything visual and everything that needs real audio hardware or a system service: layout on phone, tablet and landscape; TalkBack; haptics; the AudioTrack hand-off between songs and the pause and resume feel; the notification and lock-screen controls; Android Auto in the desktop head unit; Bluetooth next and previous; the notification permission flow; opening `https` and `tom://` links; the share sheet for links, WAV and MIDI; predictive back; render time on a phone-class CPU (the core targets this, but nothing has measured it).

### Not built yet

The paid layer (section 3). When it comes, a locked feature must say it is optional, there is no Play Billing (direct Android builds use the licensing worker), and no price is written in the repo.

## 6. Windows and Linux (`desktop/`)

Owner decision 2026-12-15: Tom also ships on Windows and Linux, as one native Rust app (egui window, cpal sound, souvlaki media keys) that links `tom-core` directly. Design, packaging, what is verified where and what remains: [DESKTOP.md](DESKTOP.md). Build and test: `cargo test --manifest-path desktop/Cargo.toml` (headless: no window, no sound card). CI: `.github/workflows/desktop.yml`.
