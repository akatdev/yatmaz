//! Up to `MOST` characters in one world, who run into each other, and blows from outside.
use crate::cast::{FRAME, GROUNDS, PRINTS, Way, gets_up, person, soft_prints, tell};
use yatmaz_core::{HZ, PLACES, Person, Prop, World, armed::Aim, rig::*, terrain::Terrain, wound::Weapon};
use std::cell::RefCell;

const MOST: usize = 5;
/// Everybody looks along -X unless turned, like whoever is pushed in `cast`.
const AHEAD: f32 = -std::f32::consts::FRAC_PI_2;
/// What somebody can be struck with, in the order of `WEAPONS` in web/lab/scenarios.js, and how high
/// it is held, so that it comes down on whatever is low.
const WEAPONS: [&str; 11] = [".22", "9mm", ".45", ".44", "5.56", ".308", "12", "knife", "sword", "spear", "club"];
const HELD: f32 = 1.3;
/// Harm of every part, the pain, the blood lost, how each leg limps, all of the blood in ml, how
/// much runs out in a second, how awake it is, the oxygen left and the organs hit, `World::health`.
const HEALTH: usize = N + 9;
/// Weapon in the hand and what it did last, see `crowd_wielded`.
const WIELDED: usize = 24;
/// Flames and then heat on the four sides of every part, the share alight, with blisters and
/// burnt through, turns on the floor and seconds since it caught fire, `World::burns`.
const BURNS: usize = N * 8 + 5;
/// What burns if everything does. Hands, feet and head follow.
const CLOTHES: [usize; 11] = [PELVIS, WAIST, CHEST, LEFT_ARM, 5, RIGHT_ARM, 8, LEFT_LEG, 11, RIGHT_LEG, 14];
const THINGS: usize = MOST + 2;
#[derive(Clone, Copy, PartialEq)]
struct Place {
    who: usize,
    /// X and Z in m, and how far it is turned to its left in degrees.
    at: [f32; 2],
    turned: f32,
}
struct Session {
    /// Who has been put where, with the seed, and all of them at ease before anything happens.
    set: (Vec<Place>, u32),
    start: Option<World>,
    now: Option<World>,
    /// The next ones, until `crowd_reset`.
    next: Vec<(Place, Way, bool)>,
    frame: [f32; FRAME * MOST],
    room: [[[f32; 6]; N]; MOST],
    struck: [f32; 8],
    health: [f32; HEALTH * MOST],
    wielded: [f32; WIELDED * MOST],
    burns: [f32; BURNS * MOST],
    prints: [[f32; 5]; PRINTS],
    /// Boxes to draw, middle and half size, then rails, both ends, 0 after the last.
    things: [[f32; 7]; THINGS],
}
thread_local! {
    static SESSION: RefCell<Session> = const { RefCell::new(Session {
        set: (vec![], 0),
        start: None,
        now: None,
        next: vec![],
        frame: [0.; FRAME * MOST],
        room: [[[0.; 6]; N]; MOST],
        struck: [0.; 8],
        health: [0.; HEALTH * MOST],
        wielded: [0.; WIELDED * MOST],
        burns: [0.; BURNS * MOST],
        prints: [[0.; 5]; PRINTS],
        things: [[0.; 7]; THINGS],
    }) };
}
fn with<R>(f: impl FnOnce(&mut Session) -> R) -> R {
    SESSION.with_borrow_mut(f)
}
/// Does it to the world of now if `id` is in it.
fn on(id: usize, f: impl FnOnce(&mut World)) {
    with(|s| {
        if let Some(g) = s.now.as_mut().filter(|g| id < g.people()) {
            f(g);
        }
    });
}
/// Where a push from `angle` sends somebody, as in `cast_push`: 0 along X, 90 along Z.
fn along(angle: f32) -> [f32; 2] {
    let (z, x) = angle.to_radians().sin_cos();
    [x, z]
}
/// `v` in the axes of a body with the rotation `q`.
fn turn([a, b, c, w]: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let cross = |v: [f32; 3]| [b * v[2] - c * v[1], c * v[0] - a * v[2], a * v[1] - b * v[0]];
    let t = cross(v).map(|x| 2. * x);
    let u = cross(t);
    std::array::from_fn(|k| v[k] + w * t[k] + u[k])
}
/// One more grown-up for the next reset, `who`, `way` and `catches` as in `cast`. X and Z in m,
/// `turned` in degrees to its left. False if there is no room for it.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_add(who: usize, way: u32, catches: bool, x: f32, z: f32, turned: f32) -> bool {
    with(|s| {
        // A child is worked out in a time of its own, which it cannot share.
        let fits = s.next.len() < MOST && who < 7 && [x, z, turned].iter().all(|v| v.is_finite());
        if fits {
            s.next.push((Place { who, at: [x, z], turned }, Way::from(way), catches));
        }
        fits
    })
}
/// Everybody added since the last time, at ease. False if there is nobody.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_reset(seed: u32) -> bool {
    with(|s| {
        let people = std::mem::take(&mut s.next);
        if people.is_empty() {
            return false;
        }
        let set = (people.iter().map(|p| p.0).collect::<Vec<_>>(), seed);
        if s.start.is_none() || s.set != set {
            let all: Vec<_> = set.0.iter().map(|p| {
                let (persona, build, _) = person(p.who);
                Person { at: p.at, facing: AHEAD + p.turned.to_radians(), build, persona, seed }
            }).collect();
            s.start = World::crowd(&all);
            s.set = set;
        }
        s.now = s.start.as_ref().map(World::branch);
        let Some(g) = &mut s.now else { return false };
        for (id, (_, way, catches)) in people.into_iter().enumerate() {
            gets_up(g, id, way);
            g.catches(id, catches);
        }
        true
    })
}
/// The same ground under everybody, an index into `GROUNDS`. Right after `crowd_reset`.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_ground(ground: usize) {
    if ground == 0 || ground >= GROUNDS.len() {
        return;
    }
    on(0, |g| {
        g.terrain(0, Terrain::covered(GROUNDS[ground]));
        (0..3 * HZ / 2).for_each(|_| g.step());
    });
}
/// Something to hold on to in front of everybody: 1 to 3 one of `PLACES` for each of them, 4 a
/// wall, 5 a crate for each, 6 a car. They know it is there and use it when they stumble and when
/// they get up. Returns `THINGS` times seven numbers: 1 for a box or 2 for a rail, then its middle
/// and half size or its two ends. 0 after the last one.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_thing(kind: usize) -> *const f32 {
    with(|s| {
        s.things = [[0.; 7]; THINGS];
        let Some(g) = &mut s.now else { return s.things.as_ptr().cast() };
        let at: Vec<_> = (0..g.people()).map(|id| g.snapshot(id).center).collect();
        (0..at.len()).for_each(|id| g.helps_itself(id, true));
        let mut out = vec![];
        if let Some((_, ends)) = kind.checked_sub(1).and_then(|k| PLACES.get(k)) {
            for c in &at {
                // They look along -X.
                let [a, b] = ends.map(|p| [c[0] - p[0], p[2], c[2] + p[1]]);
                g.bar(a, b, true);
                out.push([2., a[0], a[1], a[2], b[0], b[1], b[2]]);
            }
        } else if let Some(prop) = kind.checked_sub(4).and_then(|k| Prop::ALL.get(k)) {
            let x = at.iter().map(|c| c[0]).fold(f32::MAX, f32::min) - 0.55;
            let mid = at.iter().map(|c| c[2]).sum::<f32>() / at.len() as f32;
            let places: Vec<_> = if kind == 5 { at.iter().map(|c| c[2]).collect() } else { vec![mid] };
            for z in places {
                g.prop(*prop, [x, 0., z], [-1., 0., 0.], true);
                out.extend(prop.boxes().iter().map(|[m, h]| [1., x - m[2], m[1], z + m[0], h[2], h[1], h[0]]));
            }
        }
        s.things.iter_mut().zip(out).for_each(|(o, t)| *o = t);
        s.things.as_ptr().cast()
    })
}
/// Those whose bit is set in `who` lie on the floor, at rest, until `crowd_wake`. Everybody else
/// stands meanwhile. Right after `crowd_reset`.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_lay(who: u32) {
    on(0, |g| {
        let low = (0..g.people()).filter(|id| who & 1 << id != 0).map(|id| g.lie(id)).count();
        if low > 0 {
            (0..5 * HZ).for_each(|_| g.step());
        }
    });
}
/// `id` comes to and gets up.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_wake(id: usize) {
    on(id, |g| g.wake(id));
}
/// Whether `id` looks for something to hold on to from its first try to get up, not only after one
/// has failed.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_seek(id: usize, on: bool) {
    self::on(id, |g| g.seeks_support(id, on));
}
/// As `cast_prints`, of `id`.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_prints(id: usize) -> *const f32 {
    with(|s| {
        if let Some(g) = s.now.as_ref().filter(|g| id < g.people()) {
            soft_prints(g, id, &mut s.prints);
        }
        s.prints.as_ptr().cast()
    })
}
/// `id` is pushed at the chest, in N s for its weight.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_push(id: usize, angle: f32, momentum: f32) {
    let [x, z] = along(angle);
    on(id, |g| {
        let j = momentum * g.kilos(id) / 77.4 / 2.;
        // In two halves, one call takes no more than 165 N s of a normal body.
        (0..2).for_each(|_| g.perturb(id, CHEST, [0., 0.05, 0.], [x * j, 0., z * j]));
    });
}
/// `id` walks at `speed` m/s the way a push from `angle` would send it, 0 to stop.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_walk(id: usize, angle: f32, speed: f32) {
    let [x, z] = along(angle);
    on(id, |g| g.walk(id, [x * speed, z * speed]));
}
/// `id` loses consciousness for good.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_out(id: usize) {
    on(id, |g| g.incapacitate(id, true));
}
/// Struck from `angle` at the place `x`, `y`, `z` in the axes of `part`, within `seconds`:
/// `World::blow`. It lands where it first meets the body on its way there. Returns N s given,
/// which is less than asked for a light part, 0 if nobody was struck.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_blow(id: usize, part: usize, x: f32, y: f32, z: f32, angle: f32, momentum: f32, seconds: f32) -> f32 {
    let mut given = 0.;
    let [dx, dz] = along(angle);
    let mut struck = [0.; 8];
    let Some(mass) = with(|s| s.set.0.get(id).map(|p| person(p.who).1.mass)) else { return 0. };
    on(id, |g| {
        let Some(p) = g.snapshot(id).parts.get(part).copied() else { return };
        let turned = turn(p.rotation, [x, y, z]);
        let to: [f32; 3] = std::array::from_fn(|k| p.position[k] + turned[k]);
        let near = g.first_hit([to[0] - dx * 0.5, to[1], to[2] - dz * 0.5], [dx, 0., dz], 0.7, None).filter(|h| h.id == id);
        let (part, at) = near.map_or((part, to), |h| (h.part, h.at));
        // The core stops there too.
        let j = momentum.min(mass[part] * 35.);
        if g.blow(id, part, at, [dx * j, 0., dz * j], seconds) {
            given = j;
            struck = [at[0], at[1], at[2], part as f32, dx, 0., dz, 0.];
        }
    });
    with(|s| s.struck = struck);
    given
}
/// `id` is struck with `weapon` from `angle`, as strongly as `force` says, at the place `x`, `y`,
/// `z` in the axes of `part`: `World::strike`. Seen along `look` the skin in front of that place
/// is what it hits, with no look what it first meets on its way. Returns the harm of that part
/// by now, 0 if nobody was struck.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_strike(id: usize, part: usize, x: f32, y: f32, z: f32, look_x: f32, look_y: f32, look_z: f32, angle: f32, weapon: usize, force: f32) -> f32 {
    let Some(weapon) = WEAPONS.get(weapon).and_then(|name| Weapon::named(name)) else { return 0. };
    let [dx, dz] = along(angle);
    let mut struck = [0.; 8];
    on(id, |g| {
        let Some(p) = g.snapshot(id).parts.get(part).copied() else { return };
        let turned = turn(p.rotation, [x, y, z]);
        let to: [f32; 3] = std::array::from_fn(|k| p.position[k] + turned[k]);
        let way = [dx, (to[1] - HELD).min(0.) / 1.5, dz];
        let look = if [look_x, look_y, look_z] == [0.; 3] { way } else { [look_x, look_y, look_z] };
        let long = look.iter().map(|v| v * v).sum::<f32>().sqrt();
        let from = std::array::from_fn(|k| to[k] - look[k] / long * 0.5);
        let met = g.first_hit(from, look, 0.7, None).filter(|h| h.id == id);
        let (part, at) = met.map_or((part, to), |h| (h.part, h.at));
        if let Some(h) = g.strike(id, part, at, way, weapon, force) {
            struck = [at[0], at[1], at[2], part as f32, way[0], way[1], way[2], h.harm];
        }
    });
    with(|s| s.struck = struck);
    struck[7]
}
/// Blood and breath of everybody run out this much faster than in life.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_bleeds(times: f32) {
    with(|s| {
        if let Some(g) = &mut s.now {
            (0..g.people()).for_each(|id| g.bleeds_fast(id, times));
        }
    });
}
/// All wounds of `id` are gone.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_heal(id: usize) {
    on(id, |g| g.heal(id));
}
/// Put a weapon into the hand of `id`, any other number takes it away. False if nobody can hold
/// that one.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_arm(id: usize, weapon: usize) -> bool {
    let mut held = false;
    on(id, |g| match WEAPONS.get(weapon) {
        Some(name) => held = g.arm(id, name),
        None => g.disarm(id),
    });
    held
}
/// `id` raises it against `part` of `who`, against itself lowers it.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_aim(id: usize, who: usize, part: usize) {
    on(id, |g| {
        g.aim(id, (who != id).then_some(Aim::Body(who, part)));
    });
}
/// The same against a place of the room, in m.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_aim_at(id: usize, x: f32, y: f32, z: f32) {
    on(id, |g| {
        g.aim(id, Some(Aim::Point([x, y, z])));
    });
}
/// `id` shoots or strikes once.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_attack(id: usize) -> bool {
    let mut does = false;
    on(id, |g| does = g.attack(id));
    does
}
/// `WIELDED` numbers for everybody: 0 for no weapon, 1 in the hand or 2 on the floor, which one,
/// place and rotation, how many shots or strokes so far and how many ticks ago the last one
/// was, where it came from, its way, where it ended, who and which part was hit, else -1, and
/// the harm there by now, how fast a club was.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_wielded() -> *const f32 {
    with(|s| {
        if let Some(g) = &s.now {
            for (id, d) in s.wielded.as_chunks_mut::<WIELDED>().0.iter_mut().enumerate().take(g.people()) {
                *d = [0.; WIELDED];
                let Some(w) = g.wielded(id) else { continue };
                d[0] = if w.held { 1. } else { 2. };
                d[1] = WEAPONS.iter().position(|n| *n == w.name).unwrap_or(0) as f32;
                d[2..5].copy_from_slice(&w.position);
                d[5..9].copy_from_slice(&w.rotation);
                (d[9], d[10], d[20], d[21]) = (w.count as f32, -1., -1., -1.);
                if let Some(l) = w.last {
                    d[10] = (g.tick() - l.tick) as f32;
                    d[11..14].copy_from_slice(&l.from);
                    d[14..17].copy_from_slice(&l.direction);
                    d[17..20].copy_from_slice(&l.to);
                    if let Some((who, h)) = l.hit {
                        (d[20], d[21], d[22]) = (who as f32, h.part as f32, h.harm);
                    }
                    d[23] = l.force;
                }
            }
        }
        s.wielded.as_ptr()
    })
}
/// Everybody one after the other: `HEALTH` numbers each.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_health() -> *const f32 {
    with(|s| {
        if let Some(g) = &s.now {
            for (id, d) in s.health.as_chunks_mut::<HEALTH>().0.iter_mut().enumerate().take(g.people()) {
                let h = g.health(id);
                d[..N].copy_from_slice(&h.harm);
                d[N..].copy_from_slice(&[h.pain, h.lost, h.limp[0], h.limp[1], h.blood, h.bleeds, h.wake, h.oxygen, f32::from(h.organs)]);
            }
        }
        s.health.as_ptr()
    })
}
/// Where the last blow landed: x, y, z and the part, then the way it went and the harm.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_struck() -> *const f32 {
    with(|s| s.struck.as_ptr())
}
#[unsafe(no_mangle)]
pub extern "C" fn crowd_step(ticks: u32) {
    with(|s| {
        if let Some(g) = &mut s.now {
            (0..ticks.min(HZ)).for_each(|_| g.step());
        }
    });
}
/// Everybody one after the other, each as in `cast_frame`.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_frame() -> *const f32 {
    with(|s| {
        if let Some(g) = &s.now {
            for (id, d) in s.frame.as_chunks_mut::<FRAME>().0.iter_mut().enumerate().take(g.people()) {
                tell(g, id, d);
            }
        }
        s.frame.as_ptr()
    })
}
/// How each part of everybody is drawn, as in `cast_room`.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_room() -> *const f32 {
    with(|s| {
        if let Some(g) = &s.now {
            (0..g.people()).for_each(|id| s.room[id] = g.room(id));
        }
        s.room.as_ptr().cast()
    })
}
/// The clothes of `id` catch fire at `part`, or all over from 16 on, `World::ignite`.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_ignite(id: usize, part: usize) -> bool {
    let mut lit = false;
    on(id, |g| lit = g.ignite(id, if part < N { std::slice::from_ref(&part) } else { &CLOTHES }));
    lit
}
/// On fire `id` drops and rolls instead of running, `World::rolls_out`.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_rolls(id: usize, rolls: bool) {
    on(id, |g| g.rolls_out(id, rolls));
}
/// Water over `id`.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_douse(id: usize) {
    on(id, |g| g.douse(id));
}
/// Everybody one after the other: `BURNS` numbers each, all 0 for whoever never burned.
#[unsafe(no_mangle)]
pub extern "C" fn crowd_burns() -> *const f32 {
    with(|s| {
        s.burns = [0.; BURNS * MOST];
        if let Some(g) = &s.now {
            for (id, d) in s.burns.as_chunks_mut::<BURNS>().0.iter_mut().enumerate().take(g.people()) {
                if let Some(b) = g.burns(id) {
                    d[..N * 4].copy_from_slice(b.flames.as_flattened());
                    d[N * 4..N * 8].copy_from_slice(b.heat.as_flattened());
                    d[N * 8..].copy_from_slice(&[b.alight, b.blistered, b.deep, b.turns, b.age]);
                }
            }
        }
        s.burns.as_ptr()
    })
}
