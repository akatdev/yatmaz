//! The core for a web page: plain functions and flat buffers, no imports. `cast` moves bodies
//! next to each other in worlds of their own, `crowd` several in one world, `bench` one body
//! and its joints. The host reads a fresh view of a buffer after every call.
mod bench;
mod cast;
mod crowd;
