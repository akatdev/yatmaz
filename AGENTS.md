# Guide for AI coding agents

Read [CONTRIBUTING.md](CONTRIBUTING.md) first, its rules hold for you too. This page adds what an agent tends to miss.

## Map

| Where | What |
|---|---|
| `core/src/lib.rs` | `World`: characters, `step`, `snapshot` |
| `core/src/control.rs` | One character: which behaviour is in charge, muscles to torques |
| `core/src/balance.rs`, `gait.rs` | Standing, steps, walking |
| `core/src/rise.rs`, `rise/` | Getting up. `rise/net.rs` is the network, `rise/hold.rs` hands on things |
| `core/src/rig.rs`, `build.rs` | The 16 parts, joints, weight and size |
| `core/src/crowd.rs` | Several bodies in one world, blows from outside |
| `core/src/soil.rs`, `terrain.rs`, `swim.rs` | Ground and water |
| `core/src/wound.rs`, `vital.rs`, `fire.rs`, `armed.rs` | Weapons, wounds, fire |
| `core/src/exams.rs` | Tests of behaviour |
| `wasm/src/cast.rs`, `crowd.rs` | What the page can call: bodies side by side, bodies together |
| `web/lab/scenarios.js` | Every scenario of the page |

SI units, right-handed, Y up, 120 steps a second.

## Before you change physics

1. Build and keep the old one: `./run.sh --build && cp web/yatmaz.wasm /tmp/old.wasm`.
2. Change one thing.
3. `./run.sh --build && node scripts/compare.mjs /tmp/old.wasm`. If a motion differs that you did not mean to change, stop and find out why.
4. Measure with the example that fits (`crowd`, `recovery`, `walk`, `ground`, `bodies`, `wounds`, `fire`, `armed`), from many sides. Falling is chaotic: a tiny change flips single results, so only totals count.

## Rules that are easy to break

- Do not make a test pass by loosening, ignoring or deleting it. The tests marked `goal, not met` are known. Everything else has to pass.
- Do not add a force from nowhere to get a nicer motion.
- Do not report one good-looking run as an improvement. Give the numbers, also the bad ones.
- `web/getup-net.bin` only changes through training (`core/examples/train.rs`). See `docs/training.md`. Do not start a long training unless you were asked to.
- Constants called `knob(N, value)` are values under tuning. `N` must be unused: `grep -rhoE 'knob\([0-9]+' core/src | sort -u`.
- The bodies of children (`who` 7 and above) are never pushed, struck, wounded or burnt.
- Keep the credit in `THIRD_PARTY.md` and in `core/src/gait/taken.rs`.
- No names of other products in code or documents, unless it is a dependency or a licence asks for it.
- English only. Do not commit prompts, chat logs or notes about people.

## Commands

```sh
cargo test --release --locked NAME      # one test, the whole suite takes some minutes
npm test                                # the same input gives the same bytes
node scripts/check-page.mjs             # every scenario at two sizes, needs Chromium
node scripts/thumbs.mjs SCENARIO        # new small picture after a motion changed
```

A person has to read your change and tick the licence box in the pull request. Do not tick it for them.
