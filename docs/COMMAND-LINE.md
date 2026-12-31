# Tom on the command line

The same gecko, minus the window. Same seeds, same songs.

Zero dependencies; Node 18 or newer. [ffmpeg](https://ffmpeg.org) is optional and adds `.m4a`/`.mp3` output plus loudness normalization (−14 LUFS by default).

```sh
git clone https://github.com/blaineam/Tom.git && cd Tom
node tom.mjs help                 # or: ln -s "$PWD/bin/tom" /usr/local/bin/tom
```

```sh
tom melody --seed '#sunset-drive' --out hook.wav --midi       # the same melody as the link above
tom melody --style chip --density 0.8 --contour rise --form AAAB --bars 16
tom song --seed road-trip --length short --out road-trip.m4a --blueprint
tom jingle --style synthwave --length 9.1 --hit 6.75 --out bed.wav
tom render 'https://wemiller.com/tools/tom/app/#sunset-drive&busy=0.8'  # any share link
tom render my-song.json                                       # a song saved from the composer
tom radio --station funk --count 5 --format m4a                # the next five songs of a radio station
tom compose                                                   # run the web app locally
tom styles | tom doctor
```

| Command | Makes |
|---|---|
| `tom melody` | A melody over a backing loop. Every Melody Machine dial is a flag: `--bars --density --syncopation --contour --form --octave --progression --no-chords --no-bass --drums`. |
| `tom song` | A whole auto-arranged song. `--length full\|short\|loop` |
| `tom jingle` | A short bed whose final hit lands **exactly** at `--hit` seconds and rings out to `--length`. Tempo is solved so the hit falls on a bar line, which makes it ideal for video end cards. |
| `tom render` | A composer song (`.json`), a share link, or a bare `#hashtag`. |
| `tom radio` | The next few songs of a station, one file each, into a folder. `--station <style\|mix> --count 3 --seed <s> --out <dir> --format wav\|m4a\|mp3`. The same `--seed` gives the same songs. |
| `tom compose` | Serves the web app at `http://127.0.0.1:5178`. |

Common flags: `--style`, `--seed` (any word or `#hashtag`), `--key` (e.g. `A`, `F#`, `Eb`), `--mode`, `--bpm`, `--out`, `--midi [file]`, `--blueprint [file]`, `--loudness <LUFS>`.

## With Monkr

[Monkr](https://github.com/blaineam/Monkr) animates device mockups into video. When `tom` is installed, `monkr animate --music <style>` scores the clip with a Tom jingle whose final hit lands where you ask.
