//! The live joint bench, a session of its own.
use yatmaz_core::{
    DT,
    bench::{Bench, Joint, Mind, Scene},
    rig::N,
};
use std::cell::RefCell;

/// standing, state, mind, center x y z, largest overshoot, its joint.
const HEAD: usize = 8;
const FRAME: usize = HEAD + N * 7 + N * 3;
/// axes, then low and high per axis, then neutral per axis.
const ROW: usize = 10;
struct Session {
    bench: Bench,
    frame: [f32; FRAME],
    table: [f32; N * ROW],
}
thread_local! {
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
}
fn with<R>(f: impl FnOnce(&mut Session) -> R) -> R {
    SESSION.with_borrow_mut(|s| {
        f(s.get_or_insert_with(|| Session {
            bench: Bench::new(Scene::Floor, Mind::Awake),
            frame: [0.; FRAME],
            table: [0.; N * ROW],
        }))
    })
}
fn mind(k: u32) -> Mind {
    match k {
        1 => Mind::Out,
        2 => Mind::Dead,
        _ => Mind::Awake,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn bench_reset(scene: u32, state: u32) {
    let scene = if scene == 1 {
        Scene::Stairs
    } else {
        Scene::Floor
    };
    with(|s| s.bench = Bench::new(scene, mind(state)));
}
#[unsafe(no_mangle)]
pub extern "C" fn bench_step(ticks: u32) {
    with(|s| (0..ticks.min((1. / DT) as u32)).for_each(|_| s.bench.step()));
}
#[unsafe(no_mangle)]
pub extern "C" fn bench_mind(state: u32) {
    with(|s| s.bench.set_mind(mind(state)));
}
/// 0 gravity, 1 soft ends, 2 neutral posture.
#[unsafe(no_mangle)]
pub extern "C" fn bench_switch(which: u32, on: bool) {
    with(|s| match which {
        0 => s.bench.set_gravity(on),
        1 => s.bench.set_soft(on),
        2 => s.bench.set_neutral(on),
        _ => (),
    });
}
#[unsafe(no_mangle)]
pub extern "C" fn bench_push(part: u32, x: f32, y: f32, z: f32) {
    with(|s| s.bench.push(part as usize, [x, y, z]));
}
#[unsafe(no_mangle)]
pub extern "C" fn bench_forearm() -> bool {
    with(|s| s.bench.drop_forearm())
}
#[unsafe(no_mangle)]
pub extern "C" fn bench_frame() -> *const f32 {
    with(|s| {
        let f = s.bench.snapshot();
        let joints = s.bench.joints();
        let (worst, past) = joints
            .iter()
            .map(Joint::past)
            .enumerate()
            .fold((0, 0.), |a, b| if b.1 > a.1 { b } else { a });
        let d = &mut s.frame;
        d[0] = s.bench.standing() as u8 as f32;
        d[1] = f.state as u8 as f32;
        d[2] = s.bench.mind() as u8 as f32;
        d[3..6].copy_from_slice(&f.center);
        d[6] = past;
        d[7] = worst as f32;
        for (k, p) in f.parts.iter().enumerate() {
            let o = HEAD + k * 7;
            d[o..o + 3].copy_from_slice(&p.position);
            d[o + 3..o + 7].copy_from_slice(&p.rotation);
        }
        for (k, j) in joints.iter().enumerate() {
            let o = HEAD + N * 7 + k * 3;
            d[o..o + 3].copy_from_slice(&j.angle);
        }
        d.as_ptr()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn bench_table() -> *const f32 {
    with(|s| {
        for (row, j) in s
            .table
            .as_chunks_mut::<ROW>()
            .0
            .iter_mut()
            .zip(s.bench.joints())
        {
            row[0] = j.axes as f32;
            for k in 0..3 {
                row[1 + 2 * k] = j.range[k][0];
                row[2 + 2 * k] = j.range[k][1];
            }
            row[7..].copy_from_slice(&j.neutral);
        }
        s.table.as_ptr()
    })
}
/// Steps of the stairs as centers and half sizes, six numbers each.
#[unsafe(no_mangle)]
pub extern "C" fn bench_boxes() -> *const [f32; 6] {
    with(|s| s.bench.boxes.as_ptr())
}
#[unsafe(no_mangle)]
pub extern "C" fn bench_box_count() -> usize {
    with(|s| s.bench.boxes.len())
}
