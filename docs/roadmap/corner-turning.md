# Plan: turning a corner while walking

A working change exists with the maintainers. It will be merged after the first release. **Ask in an issue before starting on this.**

## What works today

The released code turns, but the turn is wide.

The new change turns the corner step by step. Each foot lands for the new direction, the outer foot wide and the inner foot close. The body slows down before the corner. The eyes and trunk turn first. The lean into the turn (3-5 degrees) is not commanded. It comes from where the feet land.

## Measured

Cloud machine.

| | Old turn | New turn |
|---|---|---|
| 90 degrees at 1.3 m/s: overshoot in the old direction / time | 5.4 m / 6.5 s | 2.8 m / 3.2 s |
| 90 degrees at 1.0 m/s | 3.3 m / 5.0 s | 2.1 m / 2.9 s |
| Old body, 90 degrees at 1.0 m/s | 3.4 m / 5.0 s | 2.3 m / 3.5 s |
| 110 kg, 90 degrees at 1.0 m/s | 3.4 m / 4.9 s | 1.9 m / 2.6 s |
| Still standing after the corner (of 240) | 235 | 239 |
| Still standing over all walking trials (of 576) | 550 | 552 |

When no walking is asked for, the result is identical (`fingerprint` example). Only the Rust tests marked `goal, not met` failed.

Not tested: the two-build recording check (`npm test`), the web page, a Mac, a corner with a wounded leg, with a weapon in hand, or in a crowd.

## What the change contains

- It changes `core/src/gait/walk.rs` and one line in `core/src/balance.rs`.
- It merges with the limp of a wounded leg in `set_off`, `ahead` and the end of the trunk posture.
- It uses tuning numbers 687-689, 691, 692 and 696-699, and changes 537, 538, 540, 541 and 549.

## Steps

1. **Merge** the change and add the corner table to `core/examples/walk.rs` (`walk corners`, `TURN=4:90`). When measuring a child, the "fallen" limit must go from 1.2 m to 0.9 m, or a standing child counts as fallen.
2. **Try it with the other features:** wounded leg, weapon in hand, passing somebody. Measure the numbers in the page's walking scenarios again.
3. **Add to the page:** "Turning a corner" in `web/lab/scenarios.js`, three bodies, 90 degrees and turning back.
4. **Outside eye:** show a short video at normal speed to somebody who was not involved. Ask where the body looks unnatural. Confirm by measurement, then fix. No slow motion.
5. **Tighten the turn.** Overshoot is still 2.8 m at 1.3 m/s. Turning more per step makes the body fall. Untried: brake harder on the last step before the corner, and stop completely to turn for 180 degrees.
6. **Fix regressions.** The 60 kg body now falls in the 1.2 m/s trial (one trial, count from more directions first). A 1 year old child falls at the corner 4 times of 144 instead of 1 (measured on an older version of the code).
7. **Recovering when pushed while walking.** A walking body falls 22 of 72 times at a 30 N·s push and 63 times at 60 N·s. The standing recovery (`core/src/balance/catch.rs`) has to join with the gait. This is the biggest job and needs its own branch.
8. **Later:** the bent stance knee at very slow walking (0.4 m/s), the stance knee staying 10 degrees bent mid-step, a 110 kg fat body doing 1.25 m/s when 1.4 is asked, walking in snow and mud.

## Tried, did not work

- Turning more in one step (537 at least 0.6, or 540 at least 0.65): a tighter corner but more falls, mostly the 1 year old.
- Commanding the trunk to lean in: the overshoot did not change.
- Keeping speed and balance learning on during the corner: it learns wrong, and the old body falls a few steps later. So it pauses for three steps.
- Turning the slow-walk knee correction back on 3-6 steps after the corner: the child falls while speeding up. It now waits ten steps.
- The same knee correction at 0.4 m/s did not help.
- Keeping the leg longer (511 = 0.91): falls at once.

## Done when

- At 1.3 m/s and 90 degrees, overshoot is at most 2.8 m and time at most 3.2 s. After step 5 the proposed target is 2 m.
- At least 239 of 240 stay up at the corner and 552 of 576 in the walking trials. A child stays up at least 143 of 144 times.
- Wounded, armed and crowded walking fall no more than today.
- With no walking asked, `fingerprint` is identical. `npm test` and `npm run test:page` pass. No Rust test fails beyond those marked `goal, not met`.
- Tried once on a Mac.
- Somebody watching the video at normal speed finds it natural.

## Credit

The gait curves come from the "Neutral" style of the 100STYLE dataset (Ian Mason, Sebastian Starke, Taku Komura, CC BY 4.0). The credit stays in `THIRD_PARTY.md`. No new recording was used for turning.
