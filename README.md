# Yatmaz Active Ragdoll

[![CI](https://github.com/akatdev/yatmaz/actions/workflows/page.yml/badge.svg)](https://github.com/akatdev/yatmaz/actions/workflows/page.yml)
![Version 0.6.0, early](https://img.shields.io/badge/Version-0.6.0_early-orange)
![Core: Rust and Rapier](https://img.shields.io/badge/Core-Rust_%2B_Rapier-e05d44)
[![Page: Three.js and WASM](https://img.shields.io/badge/Page-Three.js_%2B_WASM-blue)](https://akatdev.github.io/yatmaz/)
[![License: MIT](https://img.shields.io/badge/License-MIT-brightgreen)](LICENSE)

An active ragdoll written in Rust. The characters stand, walk, stumble, fall and get up again with their own muscles, helped by a small neural network. No animation is played: muscles push, joints hold, and the physics decides what comes of it.

<p align="center"><a href="https://youtu.be/jErkIHdxkq4"><img src="https://i.ytimg.com/vi/jErkIHdxkq4/maxresdefault.jpg" width="640" alt="Watch the film: bodies fall and get up in snow, mud, water and a braking train"></a><br><b>Watch the film</b> (1:42). The bodies move by Yatmaz, their models are not part of it.</p>

<p align="center"><img src="docs/media/getting-up.gif" width="640" alt="Three bodies fall on their backs and get up"></p>

**[Try it in your browser](https://akatdev.github.io/yatmaz/)**, nothing to install. The page has about 60 scenarios and an empty stage of your own.

> **This is an early version.** It works, but it is unfinished, and even its foundations may still change. Do not count on a stable interface yet. Today the bodies live on open ground: snow, mud, water and slopes work, but the walls and stairs of your own level [cannot be handed over yet](docs/roadmap/environment.md).

**At a glance:** pure Rust on top of the [Rapier](https://rapier.rs) physics engine, no graphics inside, 16 parts per body, 120 steps a second. One body costs about 0.6 ms per frame at 60 frames a second, eight bodies in one world about 7 ms, on one core of a 2.1 GHz server processor.

## The neural network

Getting up is the hard part of an active ragdoll. Here a controller written by hand plans the way up, and a network of 46 KB corrects its muscles on every step. It learned that by falling in simulation, over and over, on many kinds of ground.

<p align="center"><img src="docs/media/network.gif" width="640" alt="On snow, the controller written by hand next to the neural network"></p>

The normal body, thrown down from 24 sides with two strengths (140 and 165 N·s). Counted is who got up within 20 seconds and then stood for three:

| Ground | Written by hand | With the network |
|---|---|---|
| Flat floor | 34 of 48 | **45 of 48** |
| Snow | 5 of 48 | **23 of 48** |
| Mud | 16 of 48 | **45 of 48** |
| Sand | 18 of 48 | **46 of 48** |
| Water, 40 cm | 44 of 48 | **46 of 48** |
| Ice | 12 of 48 | **26 of 48** |

`node scripts/network-table.mjs` measures this again. **Can you train a better one?** It needs no graphics card, and [this guide](docs/training.md) says how to send it in.

## Same input, same result

The simulation is deterministic. With the same build on the same machine, the same input gives the same motion, down to the last bit. You can copy a world, go back in time and play it again. `npm test` checks it for the browser build and `cargo test` for the native one.

What this means for multiplayer:

- **The way that works today:** compute the physics on one server and send the result to the players. Their devices do not have to agree on anything. The networking itself belongs to the game that uses Yatmaz, it is not part of this project.
- **Not there yet:** the same result on different kinds of devices, which lockstep and rollback need. Native builds on Mac and Linux differed when we measured. It is on the [roadmap](docs/roadmap/determinism.md).

## What it can do

**Bodies touch each other.** They bump, trip, pile up and crawl out from under each other. Here only the green one is pushed:

<p align="center"><img src="docs/media/five.gif" width="640" alt="Five bodies in a row, the last one is pushed and three of them go down"></p>

<table>
<tr><td width="50%" valign="top"><img src="docs/media/pile.gif" width="400" alt="A body of 180 kg falls onto somebody who lies on the floor"><br>180 kg on top of somebody, who gets out</td><td width="50%" valign="top"><img src="docs/media/trip.gif" width="400" alt="Somebody walks into a body on the floor, trips and falls"><br>Tripping over somebody</td></tr>
<tr><td width="50%" valign="top"><img src="docs/media/heart.gif" width="400" alt="A body is shot in the heart, stays up for some seconds and collapses"><br>Shot in the heart: it stands for some seconds, then goes down</td><td width="50%" valign="top"><img src="docs/media/fire.gif" width="400" alt="Two bodies on fire, one runs and one rolls on the floor"><br>On fire: one runs, the other rolls it out</td></tr>
</table>

<details>
<summary><b>More: walking, snow, water, a braking train, weapons</b></summary>

<table>
<tr><td width="50%" valign="top"><img src="docs/media/leg.gif" width="400" alt="A walking body is shot in the thigh, buckles and limps on"><br>Shot in the leg while walking: it limps on</td><td width="50%" valign="top"><img src="docs/media/duel.gif" width="400" alt="Two bodies aim at each other, shoot and go down"><br>Aiming, recoil and wounds</td></tr>
<tr><td width="50%" valign="top"><img src="docs/media/walking.gif" width="400" alt="Three bodies walk"><br>Walking at the speed you ask for</td><td width="50%" valign="top"><img src="docs/media/ground.gif" width="400" alt="Bodies fall and get up in snow, mud and water"><br>Snow, mud and water</td></tr>
<tr><td width="50%" valign="top"><img src="docs/media/train.gif" width="400" alt="Three bodies stand in a train that brakes"><br>Standing in a train that brakes</td><td width="50%" valign="top"><img src="docs/media/swimming.gif" width="400" alt="Bodies in deep snow, in water to the chest and in deep water"><br>Deep snow, and paddling in deep water</td></tr>
<tr><td width="50%" valign="top"><img src="docs/media/rail.gif" width="400" alt="Pushed sideways, three bodies catch themselves at a rail"><br>Quick steps, swinging arms, a hand on the rail</td><td width="50%" valign="top"><img src="docs/media/club.gif" width="400" alt="A body swings a club at another one, who goes down"><br>Swinging a club</td></tr>
</table>

</details>

- **Many bodies:** weight, fat, muscle and bone lengths of the human figure can be set, from a two-year-old to 180 kg. Old and drunk characters too.
- **Harm:** blows, weapons, wounds, bleeding and fire. Bodies of children are left out of all of this, on purpose.

Four things are poses that the muscles are asked for: aiming, swinging a weapon, clutching a wound and panicking. What becomes of them is up to the physics. The walk follows the average curves of recorded walking.

## Run it

You need [Rust](https://rustup.rs/), Node.js 22 or newer and a browser with WebGL 2.

```sh
./run.sh             # build, serve and open the page
./run.sh --build     # build only
```

This was tried on Mac and Linux. On Windows use WSL, nobody has tried it without.

## Use it in your own program

It is not on crates.io yet, so point to this repository in your `Cargo.toml`:

```toml
yatmaz-core = { git = "https://github.com/akatdev/yatmaz" }
```

```rust
use yatmaz_core::{HZ, Person, World, rig::CHEST};

let mut world = World::crowd(&[Person::default()]).unwrap();
world.taught(0, include_bytes!("../../web/getup-net.bin")).unwrap(); // The neural network.
(0..HZ).for_each(|_| world.step()); // One second in steps of 1/120 s.
world.perturb(0, CHEST, [0.; 3], [0., 0., 165.]); // In N s, from behind.
world.step();
let body = world.snapshot(0); // Position and rotation of 16 parts.
```

The whole program is [`core/examples/hello.rs`](core/examples/hello.rs), run it with `cargo run --release --example hello`. In your own project, copy `web/getup-net.bin` over and point `include_bytes!` to it. The core draws nothing. Your engine puts its own character over the 16 parts.

**Godot, Unity, Unreal:** there is no ready plug-in yet. From Rust you can use the core directly, for example in Godot through a Rust extension. A C interface for the others and a way to hand over the walls and stairs of a level are [next on the roadmap](docs/roadmap/README.md).

| Folder | Contents |
|---|---|
| `core/` | Physics, balance, walking, getting up, wounds. No rendering |
| `core/examples/` | Small programs and measurements for the terminal |
| `wasm/` | Thin layer that opens the core to the browser |
| `web/` | The page, drawn with three.js |
| `docs/roadmap/` | What is planned and how to start on it |

## Test

```sh
cargo test --release --locked
npm test             # after ./run.sh --build
npm run test:page    # opens every scenario in Chromium
```

Some tests describe goals that the body does not reach yet, such as hanging on to a pole while it falls. They are left out of the normal run and say why. `cargo test --release --locked -- --ignored` runs them.

## Contribute

Help is welcome. [CONTRIBUTING.md](CONTRIBUTING.md) says where to start, and the [roadmap](docs/roadmap/README.md) holds plans you can pick up. If you work with an AI agent, point it to [AGENTS.md](AGENTS.md).

## Origin

Yatmaz's active ragdoll code is original and written from scratch, on top of the Rapier physics engine. Other active ragdoll systems inspired it and served as comparisons while it was being tuned, but none of their code, data or recordings is included.

## Licence

[MIT](LICENSE). The walking curves come from the 100STYLE dataset (CC BY 4.0), see [THIRD_PARTY.md](THIRD_PARTY.md).

The licence covers the code, not the name. If you publish your own version, please give it another name.
