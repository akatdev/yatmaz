# Contributing

Thank you for helping. Yatmaz is an early version, so there is a lot to improve and little that is set in stone.

## Where to start

- **Try the page and report what looks wrong.** Name the scenario, the second and what you expected. A short video helps most.
- **Take a plan from the [roadmap](docs/roadmap/README.md).** Every plan says what exists, what is missing and how to measure it. Open an issue before you start on one, so that two people do not do the same.
- **Train a better network.** No graphics card needed, see [docs/training.md](docs/training.md).
- **Reach one of the goals.** `cargo test --release -- --ignored` lists what the body cannot do yet.
- **Try it in your engine** and tell us what was missing.

For a large change, please open an issue first. The project may already be moving another way.

## Set up

You need Rust, Node.js 22 or newer and a browser with WebGL 2.

```sh
./run.sh --build
cargo test --release --locked
npm test
npm run test:page
```

`npm run test:page` needs Chromium once: `npx playwright install chromium`.

## What a good change looks like

- **Physics first.** Muscles push and joints hold. No hidden hand that holds the body up, no played-back motion. Where a pose has to be asked for, say so.
- **Off means the same.** A new ability starts switched off, and with it off the bodies move exactly as before. Check that with `node scripts/compare.mjs old.wasm`, where `old.wasm` is `web/yatmaz.wasm` from before your change.
- **Deterministic.** No clock, no global random numbers, no threads, no order that depends on a hash map inside a step.
- **Measured, not picked.** One good fall proves nothing. Fall from at least 16 sides, compare before and after, and give both numbers in the pull request, also where it got worse. The examples in `core/examples/` do that for you.
- **No violence against children.** Bodies of children get up and walk. Pushing, striking, weapons, wounds and fire on them are not accepted, not even as a test on the page.
- **Small and plain.** Fit the code around it, prefer fewer lines, comment only what the code cannot say. Everything is in English.

## Your own work only

Do not bring code, data, recordings or artwork that you may not pass on under the MIT licence, and nothing taken out of other games or commercial products. If you use an open source or a paper, name it in the pull request. Data under another licence needs an entry in [THIRD_PARTY.md](THIRD_PARTY.md).

The pull request asks you to tick one box: that you wrote the code or trained the network yourself, and that the project owner may distribute it under MIT and, if they wish, under another licence too. It also says that if you hold a patent on what you contribute, everyone may use it as part of this project. The code stays yours, and what is published here under MIT stays under MIT.

## How changes get in

Development happens in a separate repository, and this one receives finished versions. An accepted pull request is taken over there and appears here with the next version, with your name in the notes of that version. The pull request itself is then closed, not merged.
