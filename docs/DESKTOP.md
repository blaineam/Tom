# Tom for Windows and Linux: design note

Status: built and tested headless on the Mac, CI workflow written, nothing yet seen on a real Windows or Linux screen. Written 2026-12-15.
Owner decision (2026-12-15): Tom ships on Windows and Linux as well as Apple and Android. macOS is already covered by the SwiftUI app in `apple/`.
No prices appear here or anywhere in this repo. Prices come only from a store at purchase.

## 1. The decision

**One native Rust app for both systems, in `desktop/` (crate `tom-desktop`, binary `tom`). It links `tom-core` directly. Sound is cpal, the window is egui (through eframe, drawn with wgpu), media keys are souvlaki.** Third-party crates live only in the app shell; `core/` is untouched and still has zero runtime crates.

This is the recommendation in the brief, confirmed. The rest of this section is why, and what it costs.

### Why not the alternatives

| Option | One codebase for Win and Linux | Native, not a webview | Links the Rust core with no C bridge | Verdict |
|---|---|---|---|---|
| **Rust + egui/eframe (chosen)** | yes | yes (own GPU-drawn widgets, not HTML) | yes, `tom-core` is a normal dependency | Smallest moving parts. Cost: widgets are egui's, not Win32/GTK ones (see "What it costs"). |
| Tauri | yes | **no**: it is a system webview | yes | Ruled out by the owner's rule (native UI, not a webview). |
| iced | yes | yes | yes | Good, but has no accessibility tree on Windows or Linux and fewer ready widgets (menus, combo boxes, text edits) than egui, so more code for the same screens. Revisit if egui's accessibility turns out not good enough. |
| Slint | yes | yes | yes | Its own markup language and a GPL/commercial/royalty-free licence split. A new language and licence for one app is more than Tom needs. |
| Qt (Rust bindings or C++) | yes | yes | needs the C interface | Heavy: a Qt runtime to ship and update, LGPL obligations, and C++ glue. |
| GTK4 plus WinUI3 (two native UIs) | no | yes | needs the C interface | Two UIs to keep in step, on top of Apple and Android. Rejected for the same reason as porting the engine twice (NATIVE.md section 1). |
| Flutter / .NET MAUI / Avalonia | yes | yes | needs the C interface and a second language | Each adds a runtime and a language the owner does not otherwise maintain. |

The deciding facts are in the repo, not in taste:

- The engine is already Rust with a stable C interface. A Rust app skips the bridge: `desktop/src/engine.rs` calls the same `tom_*` functions the Swift and Kotlin wrappers call (through `tom_core::ffi`), so the JSON contract is identical on every platform and one change to the core reaches all four apps.
- Dependencies stay small and auditable: the logic library (everything except window, sound and media keys) has a handful of crates in its tree (itself, the core, `unicode-normalization` and ring, with their helpers). The full Windows build is **184 crates**, almost all of them egui, wgpu and the OS bindings (Tom Plus adds ring for the licence's signature, and rustls for the licensing service). `core/` has 1 (itself).
- One person maintains 24+ apps. A single language, a single toolchain (`cargo`) and a single CI job per OS is the cheapest thing to keep alive.

### What it costs (read before agreeing)

1. **egui draws its own widgets.** Controls look like Tom, not like the Windows or GNOME theme. That is deliberate (the Apple and Android apps are also fully themed: a dark machine with a green LCD), and it keeps all three apps looking the same, but the owner should know it is not "Win32 look".
2. **Accessibility is partial.** egui exposes an AccessKit tree on Windows (UI Automation) and Linux (AT-SPI): buttons, chips, sliders and text fields carry labels and selected state (see `widgets.rs`, `composer.rs`). It is not as complete as SwiftUI or Compose, and the custom-drawn piano roll and timeline are only reachable as a labelled slider and labelled buttons. It needs a screen-reader pass in the guest before it can be called done.
3. **Text input** is egui's own: no native IME composition window on every platform, and emoji glyphs are limited to egui's bundled fonts (the UI therefore uses plain words, and its icons (play, pause, skip, heart, share) are drawn as shapes, not font glyphs).
4. **Graphics.** wgpu needs DirectX 12 (Windows 10 and later; the software "WARP" adapter works on a machine with no GPU) or Vulkan/OpenGL on Linux. A very old Linux box with neither will not open the window. This is the one platform risk that only a real machine can settle; the CI smoke jobs try a software adapter and report honestly.
5. **First build is slow** (about 200 crates). Incremental builds are fine. CI does a clean build each run.

## 2. Architecture

```
desktop/
  src/engine.rs      typed face of the C interface: Song, Recipe, Catalog, Rendered; NFKD tag normalisation
  src/blueprint.rs   the Composer's editor over the song JSON (blocks, layers, move/copy/delete, solo)
  src/model.rs       every screen's behaviour; renders on worker threads, latest request wins
  src/transport.rs   play, pause, seek, loop, swap-while-playing, queued next song (gapless Radio); no sound-card calls
  src/radio.rs       Radio bookkeeping and history (200 newest)
  src/store.rs       saved songs and state as JSON in %APPDATA%\Tom or $XDG_DATA_HOME/Tom
  src/links.rs       tom: links, share URLs, command-line arguments
  src/theme.rs       palette and the warm-hue remap
  src/plus.rs        Tom Plus: the optional extras and who may use them (section 5)
  src/licence/       the licence: bought on Stripe's page, checked offline
  src/mixer.rs       the live mixer's faders and sum
  src/scene.rs       fixed silent screens for screenshot runs
  src/sounds.rs      sound picker table (checked against the Apple generated copy)
  src/ui/*           egui screens: Melody, Composer, Radio, Songs, mini player, Share and export window, keyboard
  src/audio.rs       cpal output (gui feature)      src/media.rs   souvlaki media controls (gui feature)
  src/main.rs        eframe window, wiring
  packaging/         Windows zip + MSIX layout, Linux AppImage, icons (from apple/design/icon-1024.png)
```

Everything that is not pixels, sound hardware or OS media controls is in the library and compiles with `--no-default-features`, which is what makes it testable without a window or a sound card.

**Sound.** Songs are rendered to 44.1 kHz stereo float by the core, off the UI thread, then handed to `Transport`. The cpal callback only calls `Transport::fill`, which resamples linearly to the device rate and never waits (it uses `try_lock` and writes one silent buffer rather than block). A song that ends rolls straight into the queued one inside `fill`, so Radio changes song with no gap; the melody loops sample-exact. Radio prepares the next song while the current one plays, as on Apple and Android. This is the "pre-rendered songs" path. The live mixer in NATIVE.md section 2 would need a streaming path; it is optional and not in v1.

**Background playback.** The sound stream is independent of the window, so music keeps playing when the window is minimised, covered or on another desktop. Closing the window quits (there is no tray yet; see section 6).

**Media keys and system controls.** souvlaki gives one API over the Windows System Media Transport Controls (media keys, volume flyout, lock screen) and Linux MPRIS (media keys, GNOME and KDE panels, `playerctl`). Play, pause, next, previous and seek map to the transport; next and previous only act while Radio is on air, as on Android. On Windows the controls need the window handle, taken from eframe's creation context. If there is no session bus or handle the app simply runs without them.

**Links.** `#tag`, `#song:`, `#song=`, `#melody=`, `https://wemiller.com/tools/tom/app/#…`, `tom://…` and bare words all go through `tom_decode_share` (the same call as Apple and Android) after the same normalisation rules as `LinkParser.kt`. They open from: the "Open a link" box, pasting a link anywhere in the window (Ctrl+V), the command line (`tom "<link>"`), and the OS `tom:` protocol (registered by the MSIX manifest on Windows and the `.desktop` file's `x-scheme-handler/tom` on Linux). There is no single-instance hand-off yet: a second launch from a link opens a second window.

## 3. Screens and behaviour

Same four screens as Apple and Android, same wording, same engine calls.

| Screen | What it has |
|---|---|
| Melody | Piano roll with playhead (click to seek), seed box, style chips with colour dots, key, mode, tempo, busy-ness, swing, length, shape, phrase form, register, sound, chords on/off, bass on/off, drums, chord presets or typed progression, New melody, Reset dials, Save, Share and export. Dials re-render after 140 ms and swap under the playhead. |
| Composer | Title, style, key, mode, tempo; timeline of blocks with a playhead; inspector (length, layers, drums, filter sweep, chords, melody dials); Play this block, Surprise me, Lock, move, Copy, Delete; Add block; Build a whole song; Start from a block; Finish my song; Re-roll unlocked; Save; Share and export; Clear. Edits mark the song edited so its link becomes `#song=` and carries them. The song and its blueprint are remembered between launches. |
| Radio | Station grid, now playing with piano roll, scrub, previous and next, save, share; "Songs you've heard" (200 newest, play again, save). |
| Songs | Make a song from words (any style, full, short or loop), open a link or tag, saved list with play, rename, copy link, edit in Composer, remove. |
| Mini player | When something plays and you are on another screen: play and pause, position, Go to. |
| Share and export | Link with Copy, Save to Songs, Save WAV and Save MIDI through the OS save dialog. |

Keyboard: Space play and pause; N new melody; Left and Right seek 5 s; Up and Down volume; Ctrl+1 to 4 switch screen; Ctrl+Left and Ctrl+Right Radio previous and next; Ctrl+S save; Ctrl+E export; Ctrl+O open a link. None fire while typing in a field.

**Look.** Dark only, the same palette as `Theme.swift`, gecko green `#6fcf97` as the only accent. The core's style palettes contain yellows and oranges, so every engine colour goes through `theme::safe_color`, which moves hues between 15 and 75 degrees to six distinct cool colours (the same rule as Apple's `Color(hex:)` and Android's `SafeColor`). Tests assert that no style dot, block or note colour is warm and that the 13 style dots stay distinguishable; `tests/rules.rs` fails the build if the words yellow, gold, amber or orange, a warm hex colour, a price or a secret appears in the app's sources, packaging or this workflow. The app icon is the gecko from `apple/design/` (the older `web/` icon has warm eyes and spots and is not used).

Differences from Apple on purpose: egui draws its own widgets; closing the window quits; sound output is chosen by the OS default device (no picker); export dialogs are the OS save dialog.

## 4. Packaging (CI builds all of it; nothing is published)

`.github/workflows/desktop.yml`, actions pinned to full SHAs, `contents: read` only (the draft-release job alone may write).

- **Windows** (`windows-latest`): release build, then `packaging/windows/package.ps1` makes `Tom-windows-x64.zip` (the direct download: `tom.exe`, LICENSE, README), the **MSIX layout** (`AppxManifest.xml`, `tom.exe`, `Assets/`, with the `tom:` protocol and `runFullTrust`), and, since the runner has the SDK, an **unsigned** `Tom-ci-unsigned.msix` that proves the layout packs. Its identity and publisher are throw-away values: for the Store, rerun the script with the identity name and publisher Partner Center shows for the reserved name "Tom Music Machine", and let the Store sign it. Nothing about the account is stored in the repo.
- **Linux** (`ubuntu-latest` builds and tests; `ubuntu-22.04` builds the **AppImage**, because an AppImage needs a glibc at least as old as its users'): `packaging/linux/build-appimage.sh` assembles the AppDir (binary, `.desktop` file with the `tom:` handler, AppStream metadata, icons), checks `ldd` for missing libraries, and packs with a pinned, checksum-verified `appimagetool`. The `.desktop` file and metadata are validated with `desktop-file-validate` and `appstreamcli`. Sound (ALSA, which PipeWire and PulseAudio both serve) and graphics (Vulkan or OpenGL) come from the system. A Flatpak is the natural second format later (it would solve both and add sandboxing); not built in v1.
- **Smoke jobs** open each of the four QA scenes (`tom --silent --scene melody|composer|radio|songs`) on a runner, silent, and upload a screenshot of each. The runner has no sound card and a software GPU, but every scene has opened there in every run so far, so a scene that does not open now fails the run.
- **Draft release:** a `desktop-v*` tag that matches `Cargo.toml` makes a draft GitHub prerelease with the Windows zip, the AppImage and `SHA256SUMS.txt`. Nothing is public until someone publishes it.

## 5. Free tier and Tom Plus

The free feature set is the same as on Android and Apple: melody machine, Composer with Auto, all styles and sounds, Radio, share links in and out, saved songs, single-mix WAV and MIDI export, background play and media keys.

The five optional extras (exact length, seamless loops, stems, live mixer, 24-bit WAV) are built and sit behind **Tom Plus**, which is off until the release switch in `plus/release.json` is on: [PLUS.md](PLUS.md). `src/plus.rs` holds the list, the copy and the `Entitlement` seam; `src/licence/` the licence and the licensing service; `src/mixer.rs` the mixer's faders and sum; `src/ui/plus.rs` the screen. The exports call the core's own render functions, and `tests/plus.rs` compares every file with what the core renders, byte for byte. Two choices differ from Apple on purpose: a file is saved where the person says, before it is rendered (Apple prepares it, then shares it), and while the mixer plays, Save, Share and Export are about the song itself, not the mix.

## 6. Verification: what was checked where

Checked on the Mac (compile and headless only; no window, GUI or sound was run, per the owner's rule): the logic library, the model against the real engine (all four screens' behaviour, Radio hand-over by driving the transport as a sound card would), the transport, saved songs, links, the theme rules, the sound table against the Apple copy, a headless egui pass over every screen at three window sizes with real songs, the keyboard shortcuts, and every QA scene. `cargo test` in `desktop/` and in `core/` are green.

**Not checked anywhere yet** (needs the CI runners or the Hank guest): that the window opens on Windows and Linux; how it looks (layout at real DPI, text clipping, the timeline and piano roll drawing); real sound and the callback under load; the device-lost reopen; media keys and the system flyout; the `tom:` protocol; the save dialog; the MSIX pack step; the AppImage running on a clean machine; screen-reader behaviour; wgpu on a machine with no GPU. The Windows-specific code (window handle, souvlaki Windows backend, WASAPI) was not even cross-compiled on the Mac (the Rust toolchain here has no Windows target installed), so the first CI run is also its first compile.

Remaining, in the order I would do it: first green CI run and a look at the four screenshots per OS; a Hank guest pass for sound and media keys; an accessibility pass; single-instance and `tom:` hand-off to the running window; a system tray (so closing the window can keep Radio playing); a Flatpak; the Microsoft Store listing (separate, owner-driven: nothing is submitted from this repo); and turning Tom Plus on ([PLUS.md](PLUS.md)).

## 7. Notes for the other native apps

- **Song titles.** The engine titles a song from its origin tag, so editing a song's title in the Composer changes the blueprint but not the title shown in Songs, history or file names (the same on Apple). A song that was built from a tag keeps its tag-based name. Not changed here.
- **Block ids** come from a process-wide counter, so two builds of the same tag differ only in block ids. Comparing songs should use `link`, not the JSON.
- `core/` needed no change.
