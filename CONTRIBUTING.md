# Come and help

Thanks for looking under the hood of Tom, the music machine that lives in your browser and on your command line. Bug reports, ideas, small fixes and good questions are all welcome. You don't need to be an expert, and you don't need to be able to sing.

## Before you start

- Please read our [Code of Conduct](CODE_OF_CONDUCT.md). Be kind; assume good intent.
- For anything bigger than a small fix, please **open an issue first** so we can talk about the approach
  before you spend a week on it.
- Found a security problem? Do not open a public issue. Follow [SECURITY.md](SECURITY.md) instead.

## Build and test

You need Node.js 18 or newer. There is nothing to install.

```sh
npm test                     # the engine tests
node tom.mjs compose         # try the command-line tool
```

The web app in `web/` has no build step: open it from any static file server and it runs.

## Style

Tom is plain JavaScript modules in `lib/`, `web/` and `tom.mjs`. The same seed and settings must always make the same music on every computer, so anything that touches the engine needs a test in `test/engine.test.mjs` that proves the output did not change by accident.

## Proposing a change

1. Fork the repository and make a branch.
2. Keep the change focused: one idea per pull request, with the tests that go with it.
3. Run the checks above, then open a pull request that says what changed and why.

## License of your contribution

Contributions are accepted under the project's [GNU AGPL-3.0-or-later license](LICENSE). By opening a pull request you confirm that you wrote the change, or have the right to submit it, and that it may be distributed under that license.

Outside contributions also need the [contributor agreement](CLA.md). Tick its box in your pull request. If any part comes from someone else, say so, and say under which license. The name, the gecko and the artwork are not licensed: see [TRADEMARKS.md](TRADEMARKS.md).

## Reporting a bug

Open an issue and tell us what you did, what you expected, what happened instead, and your version and
device or system. A screenshot or log helps. Please leave personal data out of it.

Thanks again. We are glad you are here.
