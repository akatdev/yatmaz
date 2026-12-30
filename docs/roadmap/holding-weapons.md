# Plan: holding weapons and recoil

Status: plan only. The numbers come from the `armed trace` example on a cloud machine, one side and one shot. Code: `core/src/armed.rs`.

Project rule: no weapon work is done on the bodies of children.

## What works today

The weapon is a separate body with its own weight, joined to the right fist. An aiming pose is asked of the arms, the muscles go there and the eye corrects what is left. A shot gives one backward impulse at the muzzle. There is no recorded motion. There are nine weapons: `.22`, `9mm`, `.45`, `.44`, `5.56`, `.308`, `12`, `club`, `sword`.

Must not get worse: hits land where aimed (16 of 16 directions; only `.308` at 8 m gets 13, the other 3 hit the arm), the shooter does not fall, and a body without a weapon moves exactly the same.

## What looks wrong

| Seen | Cause |
|---|---|
| With a pistol the left hand is idle, 22 cm between the fist centres | The left hand's target is 19 cm from the right hand (`guide`, `Way::Pistol`) and it never holds on. Only rifles join it (`close`) |
| Bolt upright, feet side by side, no preparation | `aim` does not touch the feet. Only waist, chest and head turn |
| Head stays upright, cheek far from the stock | The head turns to the target but does not come down to the sights. The stock is placed at a fixed point before the chest |
| Rifle and shotgun slide straight back and barely rise: muzzle 1-3 degrees | The stock spring and stiff wrist (tuning 839-848) swallow the turn. The impulse arrives in one step, 8 ms |
| The pistol bounces like a spring. 9 mm rises 9 degrees, then goes 3 degrees below the target. `.44` swings about 20 degrees, goes 10 degrees below and still shakes after 0.9 s | Muscle stiffness is the same before, during and after the shot. A spring returns it, not a brake, and the eye's built-up correction adds on top |
| `.44` fires before settling | The heavy pistol sways 3-4 degrees either way and the shot goes when 0.9 s run out |
| Raising is mechanical: arms swing out in an arc, done in half a second | The asked angles are chased at constant speed. No pull to the chest and then out |
| Every shot is the same, and it keeps aiming at a falling target | No breathing, tremor or fatigue. `Aim::Body` follows without delay and nothing decides to lower the weapon |

## Real measurements

Nine shooters firing `.308` standing ([University of Cape Town thesis](https://open.uct.ac.za/bitstreams/4505ca73-91fc-4f1f-bf2e-03455898d539/download)):

| | Measured (mean ± SD) | Here |
|---|---|---|
| Rifle moves back | 10 ± 3 cm | 5 cm |
| Muzzle rise | 4.1 ± 4.5 degrees | 1-2 degrees |
| Centre of mass shift | 7.6 ± 2.6 cm | not measured, chest 4 cm |
| Shoulder line rotation | 5.2 ± 3.6 degrees | not measured |
| Impulse duration | 24-35 ms | 8 ms |
| Pressing the stock into the shoulder beforehand | 60-160 N | not measured |
| Distance between feet | 37 cm | not measured |

We found no such measurement for pistols (one candidate paper was not opened). Until then pistol targets are guesses. The size of the impulse does not change: 9 mm 3.5, `.44` 8.5, `.308` 12.1, shotgun 13.3 N·s.

## Steps

One commit each. Take the hit and fall table again before the next step.

1. **Set up the measurement.** `core/examples/armed.rs` should also print: distance between hands, eye to sight, how far the weapon moves back, peak angle and its time, undershoot, settling time, centre of mass, distance between feet.
2. **Hands and head.** The left hand closes over the right and really holds, as with rifles, and lets go when wounded. The head tilts to the sights, the cheek comes to the stock. This is the most visible and cheapest step.
3. **Stance.** While aiming one foot steps ahead, knees soften, weight goes a little forward. `gait.rs` takes the step, the foot does not teleport. Turning to a side target comes from this too.
4. **The path of the recoil.** Spread the rifle impulse over 24-35 ms with the same total. Press the stock in beforehand, let the shoulder give, let the trunk turn. Soften the wrist and stock so the muzzle can rise.
5. **Recovery.** Muscles tighten just before the shot, then brake on the way back. The eye starts correcting shortly after the shot and the built-up correction freezes at the shot. The return comes from muscle and brake, not a written motion.
6. **Raising, waiting, lowering.** The weapon goes to the chest first, then out, with a slow start and end. Breathing and a small tremor come from the seeded generator. `.44` does not fire before settling. The weapon comes down when the target falls.
7. **Variety.** Quick shots in a row, tired, old and heavy bodies, one hand with a wounded arm, aiming while walking (today 7-9 degrees off).

The grip of club and sword is not part of this round.

## Tried, did not work

- A fast eye correction for rifles: the weapon swung 15 degrees either way with a 0.8 s period. It stopped when the correction was slowed by weight (`7 / kilos`) and wrist and shoulder were stiffened. Softening in step 4 may bring it back.
- Also correcting the sideways roll on the axis across the barrel: aiming down always hit 3 degrees high. Correct only about the barrel axis.
- The first round was mostly stiffness tuning: accuracy improved, the look did not. Stance, left hand and braking were missing, so this plan starts with them.

## Done when

- Pistol: fist centres at most 10 cm apart, the hand does not come off when firing. Sights at most 3 cm from eye level.
- `.308` is inside the measured ranges above.
- The muzzle rises once and comes down: undershoot less than a quarter of the rise. 9 mm settles in half a second, `.44` in one second. These limits are our choice.
- No shot before aiming. Accuracy no worse than today, nobody falls when firing in 16 directions.
- The impulse is unchanged (`a_shot_pushes_back_as_much_as_it_sends_ahead`), other tests pass, the unarmed body is identical (`scripts/compare.mjs`).
- Video from the front and side at normal speed, no needless slow motion. Somebody who was not involved finds it natural.
