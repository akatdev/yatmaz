# Use from game engines

## Goal

Godot, Unity and Unreal can put these bodies into a level without knowing Rust.

## Today

The core is a Rust library, and the page uses it through WebAssembly. There is no C interface and no plug-in. From Rust, `World::crowd`, `step` and `snapshot` are all a host needs, see `core/examples/hello.rs`.

## Steps

1. A small crate with a C interface: create and free a world, add a person, step, read the parts, push, walk. Plain numbers and pointers, a version number, no panics across the border.
2. A header made from it, and builds for the usual systems.
3. An example for Godot, where a Rust extension is the shortest way. Then Unity and Unreal.
4. A guide for each: how to lay a skinned character over the 16 parts, and how to blend from an animation into the physics and back.

Walls, stairs and objects of the level come through [the environment](environment.md), which should be ready first.

## Done when

Somebody who has never used Rust gets a body to fall and get up in an empty Godot scene in under half an hour, with the guide alone.
