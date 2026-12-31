<p align="center">
  <a href="https://wemiller.com/tools/tom/"><img src="docs/readme/icon.png" width="128" height="128" alt="Tom's icon, a green gecko"></a>
</p>

<h1 align="center">Tom</h1>

<p align="center"><b>A gecko who writes songs.</b></p>

<p align="center">
  <a href="https://wemiller.com/tools/tom/app/"><img src="docs/readme/open.png" height="44" alt="Open Tom in your browser"></a>&nbsp;
  <a href="https://wemiller.com/tools/tom/"><img src="docs/readme/website.png" height="44" alt="See more on the website"></a>
</p>

<p align="center">
  <img src="docs/readme/hero.webp" width="100%" alt="Tom's Melody Machine with a pink piano roll, a song built from colored bricks, and Tom the gecko looking pleased about it">
</p>

Most lizards keep quiet. The tokay gecko does not. It shouts its own name, *"to-KAY!"*, all night long, and that's who Tom is named after. This one just has better rhythm.

Tom is a music machine. Ask for a hook for your video, a loop for your game or a whole three-minute song, and Tom writes it on the spot, in your browser. There are no samples in it and nobody to ask for permission. What you make is yours.

## Things Tom will do for you

- **Hum a tune.** Press **New melody** and there it is. Then turn the dials: style, key, speed, swing, and whether the melody climbs, falls or waves about.
- **Stack a song like bricks.** Line up an intro, a verse, a chorus and an ending. Or let Auto finish it, and lock the bricks you love so that Tom keeps its sticky feet off them.
- **Run a radio station.** Thirteen styles, from synthwave to country, and a new song every time one ends. On an iPhone it keeps going with the screen locked.
- **Turn a word into a song.** Type any word after the `#` in the address. The same link always plays the same song, for everyone. Try [#sunset-drive](https://wemiller.com/tools/tom/app/#sunset-drive), then try your cat's name.
- **Hand it all over.** Save the sound as WAV, the notes as MIDI for your music software, or the song itself to open again later.
- **Sing without a signal.** After your first visit, Tom works offline.

[Tom's songbook](docs/GUIDE.md) explains every dial, style and link.

## Get it

[Open Tom](https://wemiller.com/tools/tom/app/). It's free, there's no account, and nothing you make is uploaded. On an iPhone or iPad, tap Share and then **Add to Home Screen**, and Tom opens like an app.

## Keep a gecko at home

Tom also lives on the command line. You need Node.js 18 or newer, and there's nothing else to install.

```sh
git clone https://github.com/blaineam/Tom.git
cd Tom
node tom.mjs melody --seed '#sunset-drive' --out hook.wav
node tom.mjs compose
```

The third line writes a melody to a file. The last one runs the web app on your own computer.

- [Tom on the command line](docs/COMMAND-LINE.md): songs, radio, and jingles that land exactly on the beat, for a video made with [Monkr](https://github.com/blaineam/Monkr) or anything else.
- [How Tom works](docs/HOW-IT-WORKS.md): how a word becomes a tune.

## Join the choir

Bugs, ideas and pull requests are all welcome. [Open an issue](https://github.com/blaineam/Tom/issues), or read [how to contribute](CONTRIBUTING.md) first. We keep things friendly here, and the [code of conduct](CODE_OF_CONDUCT.md) says how. For a security problem, please use **Report a vulnerability** on the Security tab.

## License

Tom's code is free software under the [GNU AGPL, version 3 or later](LICENSE). Read it, learn from it, change it and share it, as long as you pass the same freedoms on. The music you make with Tom is all yours.

The name, the gecko and the artwork stay with Tom, and [TRADEMARKS.md](TRADEMARKS.md) explains what that means for a fork.

<p align="center"><sub>Made by <a href="https://wemiller.com">Blaine Miller</a>, along with <a href="https://wemiller.com/apps/">a whole family of apps</a>.</sub></p>
