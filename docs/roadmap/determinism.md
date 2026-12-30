# The same result on every device

## Goal

The same input gives the same motion on Mac, Windows, Linux, phones and in the browser. Games need that for lockstep and rollback, where every device computes the physics itself.

## Today

- Same build, same machine: identical to the last bit. `the_same_blows_repeat_bit_by_bit` and `npm test` check it.
- Rapier runs with its `enhanced-determinism` feature.
- Native builds on Mac and Linux gave different motions in an earlier measurement.
- The WebAssembly build brings all of its own mathematics, so browsers should agree with each other. Nobody has measured that on different devices yet.

## Likely cause

The core calls `sin`, `cos`, `atan2`, `exp` and others of the standard library in more than a hundred places. Native builds pass these on to the system, and systems round differently. This is a guess, not yet proven.

## Steps

1. Write a hash of the state every second in `core/examples/fingerprint.rs`, and run it on two systems and in the browser. Find the first step that differs.
2. Send all of these calls through one small module that uses `libm`. The motion will change a little once, so measure falls and getting up before and after.
3. Keep the hash in the repository and check it on Linux, Mac and Windows with every change.

## Done when

All systems give the same hash after 60 seconds with five bodies, blows and the network, and the rate of getting up is no worse than before.

Until then, compute the physics on one server and send the result to the players.
