# Plan: environment

Status: not started. To be done after the first release, on its own branch.

The goal: any host engine (Godot, Unity, Unreal, custom) hands over numbered boxes, each with position, rotation, friction and velocity. The bodies react to them.

## What works today

- `World::crowd` puts several bodies in one physics world.
- `World::hall` adds walls.
- A running world cannot add or remove a body. This is missing.

## Design

The shapes go into the bodies' physics world. One world holds a cluster of bodies that are near each other. The environment is given to that world. Far away clusters stay on separate cores.

Walls and stairs are merged boxes. Objects are boxes. Terrain is boxes or a height map. Triangles are not needed.

Example box counts within 3 m, medians measured in one host level (not repeated here):

| Place | Building | Objects | Ground |
|---|---|---|---|
| Doorway | 31-56 | 1-6 | 6-23 |
| Room | 38-64 | 10-13 | 5-24 |
| Stairs | 86-88 (max 146) | 5-9 | 4-11 |

Refresh (a guess): hand over the surroundings within 3 m. When the body moves 0.5-1 m, refresh only the difference. Moving shapes update every step. These walls replace `World::hall`.

## Scope

1. First version: walls, steps, slopes and fixed objects. Doors, cars and the player as moving shapes.
2. Second step: other bodies.
3. Later: objects that fall over.

## Time budget

Proposed target: 10 bodies, one host step of 1/60 s (2 physics steps), at most 6 ms in total and about 3 ms on two cores. Today it is about 4 ms (measured on a Mac).

The 6 ms target is not promised. 16 bodies in one world cost about 1.5 times as much as in separate worlds (measured on a cloud machine).

Measured on a temporary copy, one body, pushed from 8 directions: 60-250 fixed boxes did not rise above the noise. Refreshing 120 boxes costs about 0.08 ms per body. In a voxel form it costs 2-3 ms (not optimised).

## Risks

1. Removing a touched shape between steps crashed with "No element at index" in `Rig::grounded` (`core/src/rig.rs`). Disabling it first and removing it at the next refresh did not crash.
2. `Rig::base` is always 0 on hard ground. It only changes with soft ground (`Earth`). `core/src/control.rs` measures hip height against it, so the fallen or standing decision may be wrong. This looks like the biggest job.
3. `Rig::load` adds up the vertical impulse of every environment contact without looking at the normal. In Rapier 0.36.1 `total_impulse` sums only normal impulses, so friction on a vertical wall adds no load. Sloped surfaces still need a test.
4. `effort::ground` uses `only_fixed`, so the top of a moving shape is not seen as ground.
5. A host that rescales a body must rescale the environment and velocities too. Bodies at different scales cannot go into the same cluster directly.
6. A body can roll down stairs. It cannot walk up them.

## Must have

1. With no environment given, the result is bit for bit the same.
2. A generic format: numbered box, position, rotation, friction, velocity. No host-specific names.
3. Ground height and slope come from the environment. They are not assumed to be 0.
4. Shapes can be added, moved and removed safely in a running world.
5. Touching a wall does not count as foot support.
6. The impulse given to a moving shape can be read back (for a car, for example).
7. The same environment and input give the same result. The environment can be written into a recording.
8. Tests: pushed into a wall, catching on a table, rolling down stairs, getting up on a slope, the time for 10 bodies.

## Done when

All the items under "Must have" hold, and the measured speed is reported next to the 6 ms target.
