# Plan: wounds

Status: plan only.

Project rule: no wound, blow or push work is done on the bodies of children.

## What works today

Code: `core/src/wound.rs` (weapons, damage, reaction), `core/src/vital.rs` (organs, blood, breath, consciousness), and ready scenarios on the web page.

- 12 weapons: seven bullets, knife stab and cut, sword, spear, club. Each gives a push and damage. Limping, a hanging arm, staggering and falling come from muscles getting weaker. The hand going to the wound, flinching and curling over it are targets asked of the muscles. Nothing pushes from outside.
- Heart, brain, spinal cord, carotid artery, windpipe and groin artery each act differently.
- The old body has less blood and brittle bones. In heavy bodies fat slows knife and spear, and the hand goes around a big belly.

Being shot in the normal body already feels good. Keep that feel.

## Steps

### 1. Outside review

Do this first, because it may change the order of step 4.

- A short video: shot while standing and walking, vital areas, old and heavy bodies. Normal speed, no slow motion.
- There is no video script yet. Write a small one.
- Show it to somebody who was not involved, twice or to two people. Act on criticism that comes up both times.

### 2. Spreading shotgun pellets

Today the shotgun is one projectile: 12 N·s, 2400 J. Replace it with separate pellets.

- Split push and energy between them. With nine pellets each has about 1.3 N·s and 270 J.
- Each pellet flies its own path (`first_hit`) and strikes what it touches (`strike`). Spread comes only from the seeded generator, so the same seed gives the same spread.
- The pattern opens with distance. Find a measurement for spread and pellet count and cite it, or mark it as a guess.
- **The hard part:** damage adds up correctly, but the heavy wound reaction looks at the damage of a single hit (`shock`, `buckles`, threshold 0.3). Split as is, a close shotgun blast would not knock anybody down. Pellets arriving together must count as one hit. Total bleeding also goes up about 2.5 times and needs a look.
- A character holding the shotgun uses the same path. Its recoil does not change.

### 3. A spear that stays in

- The spear becomes a real body with weight, joined to the part it entered. It sags and touches the ground. A held weapon is already joined this way, so try the same.
- Hands may go to the shaft instead of the wound. That is an asked target, the result is up to the body.
- Bleeding goes up when it comes out. The amount will be a guess and marked so.
- If this works, open it for the knife too.

### 4. Known small flaws

1. Shot from behind with `.44`, the feet do not move and the body lands on all fours.
2. Standing and hit in the thigh or arm, the hand does not land right on the wound (thigh 1 of 16, arm 0).
3. The arm that opens for balance after a leg shot looks like it reaches for the weapon.
4. With a cut spinal cord the knees can stay bent on the floor.

### 5. Left over in old and heavy bodies

Falls out of 16 directions.

| Case | Now | Before fat and belly were added |
|---|---|---|
| 180 kg walking, 9 mm in the belly | 5 | 1 |
| 180 kg walking, knife in the calf | 9 | 5 |
| 180 kg walking, `.22` in the thigh | 3 | 0 |
| 110 kg fat walking, 9 mm in the belly | 5 | 2 |
| 110 kg fat walking, `.22` in the thigh | 5 | 2 |

- 9 mm in the thigh: normal 1, old 11, 110 kg fat 9, 180 kg 13. A difference is natural. How big it should be is judged by eye.
- With a big belly the hand can stay a bit above the wound.
- Standing 30 seconds after a club to the head: normal 12, old 9, 180 kg 7, 110 kg fat 4. This overlaps with getting up.

### 6. Last trials

Being shot in snow and mud, on a Mac and on a real phone. None tried.

## Tried, did not work

- More push from the spear knocked nobody down. What does is the legs giving way 1-3 s after a heavy trunk wound.
- A step first on a heavy wound: a body shot from behind sits down instead of falling forward. Do not use this for flaw 1.
- A reflex that folds the knees while falling, or leaning the hips back by 0.25, makes the body fall as a bridge.
- Keeping the arm bent for all wounds: knife in the belly falls drop from 8 to 2, but a walking body shot in the calf falls 7 times instead of 4 and limps less. Kept only for heavy chest hits.
- Sending the hand to the wound later: at 0.25 s the limp breaks, at 0.35 s the hand never reaches the belly.
- Stumbling a shot walker to a stop: 12 fall from a thigh shot, against 6 without stopping.
- Opening the elbow for a big belly on every wound: a 110 kg body shot in the chest falls 13 times instead of 2. Off for the chest.
- Both hands to the wound while walking with a big belly: 12 of the 180 kg falls.
- Fat stopping the sword as much as the knife: a thigh cut knocks nobody down.

## Done when

- An unhit body is bit for bit the same (`scripts/compare.mjs`). The normal body's record with weapons other than the shotgun is the same (`wounds record`). In step 4 only the fixed scene changes.
- Shotgun: close to the chest it knocks down in 16 of 16 directions, as today. From far some pellets miss or hit another part and the reaction is lighter. Same seed, same result.
- Spear: the body does not jitter with it stuck in, the shaft does not pass through body or floor. Tried falling, getting up and walking.
- Flaws: for flaw 2 the hand is within 13 cm of the wound in most of 16 trials. Judge the others from frames and video.
- Old and heavy: the numbers in step 5 go down without more falls from other wounds. One or two out of 16 is luck.
- Criticism from both viewings is fixed, or the reason for leaving it is written down.
- Somebody shoots on the page and is satisfied.

## Rules

- No hidden hand. Only muscles, the ground and what is really attached carry the body.
- No ready-made fall animation. For a new reaction ask: does the body do this, or does code play it?
- Blood and wound visuals belong to the host application. The core reports where and how much.
- Every number has a source or says "guess".

## Ideas not yet chosen

`.50` rifle, blast, car impact, axe and sledgehammer, electroshock, bow and arrow. Open an issue before starting one.
