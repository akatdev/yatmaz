# Plan: react to fire earlier and turn to the burning spot first

Status: not started.

Project rule: no fire work is done on the bodies of children. They do not burn.

The goal: the reaction is good but should start a bit earlier. The first reaction goes to where the flame started. Panic comes after.

## What works today

Code: `core/src/fire.rs`. The body beats at small flames, panics, runs or rolls, and collapses.

Measured in 16 directions, normal body, without the get-up network. Median seconds.

| Catches fire at | Feels heat | Asks the hand there | Hand within 15 cm of the flame | Flight starts |
|---|---|---|---|---|
| Calf | 1.6 | 2.1 | 4 of 16, very late | 4.3 |
| Forearm | 1.6 | 1.7 | 3 of 16, very late | 8.5 |
| Chest | 1.6 | 1.7 | 8 of 16 | 2.4 |
| Everywhere | 1.2 | 1.3 | not counted | 1.6 |

Hand distance was measured to a single point on the face of the part, so it is rough.

## What looks wrong

1. **It feels it late.** Nothing happens until 1 J/cm² has built up in the skin (`step`, tuning 888).
2. **It does not look there.** The head hardly tilts before the flight. No head or trunk movement away from or toward the flame.
3. **The hand mostly does not arrive.** `beats` asks for the hand, but a standing body cannot reach its calf and does not bend for it. With a burning leg the first 2 seconds are just standing.
4. **Panic comes by the clock.** `fear` rises when the flame grows or after 5 seconds. It does not look at whether putting it out is working.

## Steps

1. **Keep the measurement.** Add `fire timing` to `core/examples/fire.rs` with the columns above. Check with it after each step.
2. **Feel it earlier.** Lower 888 from 1 to 0.3. Tried: feeling goes from 1.6 to 0.6 s, the hand reaching the chest from 2.0 to 1.0 s. It does not help the calf, where the problem is reach.
3. **First flinch.** As soon as it is felt, the burning limb pulls away, head and trunk turn to it. The direction comes from where the hottest face is. No single ready-made pose.
4. **Reach it.**
   - Calf and thigh: stamp the foot, shake the leg, bend trunk and knee to bring the hand down. Balance carries the bend (`ducks` and `gait.dip`).
   - Forearm: the burning arm comes forward and across, the other hand beats it.
   - Chest and belly: both hands, head back from the flame.
   - Back: the hand cannot reach. It reaches and fails, and panic comes sooner.
5. **Panic comes from failure.** `fear` rises while the beaten spot stays lit and the flame spreads. A small flame that goes out brings no panic. When everything catches fire, the first stage is very short.
6. **Smooth the change.** As turning to the spot fades, arm flailing and flight grow, with no freeze in between.
7. **Retune the collapse.** How long the legs last (`worn`, tuning 890) counts together with panic. When panic moves, the fall time moves too.
8. **Other bodies.** Old, 110 and 180 kg. If 180 kg topples while bending, it bends less.
9. **Update the page.** Text and numbers of the five fire scenarios in `web/lab/scenarios.js` (`fire`, `run-or-roll`, `all-over`, `water`, `fire-bodies`).
10. **Get it watched.** One video at normal speed, no slow motion. Watch it yourself, then show somebody who was not involved.

New tuning numbers start at 913 (1000-1063 belong to the rolling search). Check for a clash if other work is taking numbers too.

## Tried, did not work

- Lowering the threshold alone: with 888 at 0.1 the calf hand is still asked at 2.1 s and flight still starts at 4.3 s.
- Delaying panic by number alone (889 to 0.35): flight at the chest moved from 2.5 to 6 s, but nothing fills the gap. Steps 3 and 4 are needed first.
- The first hand-written rolling poses locked the body on its side. Today's four poses (`ROLL`) were found by search. Do not touch them.
- When a flame only went out on the face touching the ground, it never ended inside the thigh and on the arm. That is why cloth drags while turning.
- If `drops` and `worn` are not reset when the fire is out, the body that got up collapses again.

## Must not break

- The general look of today's panic, flight and collapse.
- Bodies that are not burning, and bodies that are shot, stay identical.
- A rolling body puts itself out in about 6 s when a trouser leg catches and about 13 s when everything does.
- Nothing pushes the body from outside.

## Done when

The times are our proposal. The video decides.

| What | Target |
|---|---|
| Feeling heat, one spot lit | at most 0.7 s |
| Head and trunk start turning there | at most 1 s, in all 16 directions |
| Hand arrives at chest or forearm | at most 1.5 s, at least 13 of 16 |
| Calf: stamping or bending | at most 1.2 s, at least 13 of 16 |
| Panic | 2-5 s with one spot lit, at most 1 s with everything lit |
| Toppling while bending | at most 1 of 16 in the normal body |

Also:

- `cargo test --release --locked`: all tests pass, and a new test that turning to the spot comes before panic.
- `npm test` and `npm run test:page` pass.
- `node scripts/compare.mjs old.wasm`: all trials identical . `wounds record` output is byte for byte the same.
- In the video you can tell what caught fire within the first second, without reading any text.
