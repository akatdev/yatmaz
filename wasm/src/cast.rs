//! Three characters under the same push, each in its own world.
use yatmaz_core::{State, World, HZ, PLACES, build::{Build, Load}, mind::Persona, rig::*, roll,
    soil::Soil, terrain::{Terrain, soils}};
use std::cell::{Cell, RefCell};

/// What a frame says instead of a choice while the body is afloat.
const SWIMS: f32 = 8.;
/// And while a hand holds on to something as it gets up.
const HOLDS: f32 = 7.;
/// And while it walks where it was asked to.
const WALKS: f32 = 9.;
/// Half of the floor there is to walk on, in m.
const HALL: f32 = 200.;
/// choice, state, steps, balance, center x y z, reason; then the parts.
const TOP: usize = 8;
pub(crate) const FRAME: usize = TOP + N * 7;
/// Everybody who can play, with weight and share of fat. The fourth one gives up by
/// counting steps, as in the first version.
const CAST: [(Persona, f32, f32); 7] = [
    (Persona::NORMAL, 77.4, 0.18),
    (Persona::OLD, 77.4, 0.18),
    (Persona::DRUNK, 77.4, 0.18),
    (Persona::OLD_COUNTING, 77.4, 0.18),
    (Persona::NORMAL, 110., 0.12),
    (Persona::NORMAL, 110., 0.42),
    (Persona::NORMAL, 180., 0.47),
];
/// Children come after them: m, kg, share of the weight in the head, and legs next to those
/// of a grown-up made as small. 2, 3, 5 and 8 years.
const CHILDREN: [(u32, f32, f32, f32, f32); 4] = [
    (2, 0.865, 11.9, 0.2, 0.84),
    (3, 0.956, 14.1, 0.185, 0.87),
    (5, 1.10, 18.2, 0.16, 0.92),
    (8, 1.27, 25.2, 0.125, 0.95),
];
const EVERYBODY: usize = CAST.len() + CHILDREN.len();
/// Weight of the body everything was tuned on, in kg.
const USUAL: f32 = 77.4;
/// Mind and body of `who`, and its size. A child is worked out as tall as a grown-up. It is
/// drawn `size` times as large and lives 1 / sqrt(`size`) times as fast.
pub(crate) fn person(who: usize) -> (Persona, Build, f32) {
    let Some(child) = who.checked_sub(CAST.len()) else {
        let (mind, kilos, fat) = CAST[who];
        return (mind, Build::person(kilos, fat), 1.);
    };
    let (age, height, kilos, head, legs) = CHILDREN[child];
    let size = height / 1.75;
    let whole = kilos / size.powi(3);
    let mut b = Build::person(whole, 0.18);
    (LEFT_LEG..N).for_each(|i| b.mass[i] *= legs);
    let low: f32 = b.mass[LEFT_LEG..].iter().sum();
    let rest = whole - low - b.mass[HEAD];
    (0..LEFT_LEG).for_each(|i| b.mass[i] *= (whole * (1. - head) - low) / rest);
    b.mass[HEAD] = whole * head;
    let skull = 0.93 / size;
    b.size[HEAD] = [skull; 3];
    let up = [0., 0.158 * (skull - 1.), 0.];
    (b.shift[HEAD], b.center[HEAD]) = (up, up);
    if age >= 3 {
        let arms = 0.86 + 0.14 * ((age - 1) as f32 / 11.).min(1.);
        let trunk = ((1.93 * size - 0.953 * size * legs - 0.267) / (0.67 * size)).clamp(0.7, 1.05);
        b.long = std::array::from_fn(|i| match i {
            HEAD | LEFT_FOOT | RIGHT_FOOT => 1.,
            0..HEAD => trunk,
            LEFT_ARM..LEFT_LEG => arms,
            _ => legs,
        });
        b.muscle *= 1.15;
    }
    (Persona::NORMAL, b, size)
}
/// How it gets up from the floor.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Way {
    /// Rolls over first, the old way.
    Roll,
    /// Sits up from flat on the back, `World::sits_up`. Written by hand, the standard
    /// until 24 December 2026.
    Sit,
    /// The standard: `Like` with the network on top, as in `World::taught`. That is how it
    /// was trained, so it is only fair to compare it with `Like`. The same as `Like` while
    /// no network is loaded.
    Net,
    /// `Sit`, and once up it goes to a stance it likes, `World::settles`.
    Like,
}
impl From<u32> for Way {
    /// As `cast_role` counts them.
    fn from(way: u32) -> Self {
        match way {
            1 => Way::Sit,
            2 => Way::Net,
            3 => Way::Like,
            _ => Way::Roll,
        }
    }
}
pub(crate) fn gets_up(g: &mut World, id: usize, way: Way) {
    g.sits_up(id, way != Way::Roll);
    g.settles(id, matches!(way, Way::Like | Way::Net));
    g.roll_net(id, NET.with_borrow(Clone::clone).filter(|_| way == Way::Net));
}
/// Fills the frame of `id`.
pub(crate) fn tell(g: &World, id: usize, d: &mut [f32; FRAME]) {
    let f = g.snapshot(id);
    d[0] = if g.swims(id) { SWIMS } else if g.walks(id) { WALKS } else if f.state == State::Rising && g.holding(id) { HOLDS } else { g.choice(id) as u8 as f32 };
    d[1] = f.state as u8 as f32;
    d[2] = g.steps(id) as f32;
    d[3] = f.balance;
    d[4..7].copy_from_slice(&f.center);
    d[7] = g.reason(id) as u8 as f32;
    for (p, o) in f.parts.iter().zip((TOP..).step_by(7)) {
        d[o..o + 3].copy_from_slice(&p.position);
        d[o + 3..o + 7].copy_from_slice(&p.rotation);
    }
}
/// What can lie under them: plain floor, snow, deep snow, mud, dry sand, water, ice,
/// water to the chest and over the head, powder to the chest.
pub(crate) const GROUNDS: [Soil; 10] = [
    Soil::HARD,
    soils::snow(0.2),
    soils::snow(0.6),
    soils::mud(0.15),
    soils::dry_sand(0.1),
    soils::water(0.4),
    Soil { grip: 0.15, ..Soil::HARD },
    soils::water(1.2),
    soils::water(2.5),
    soils::powder(1.3),
];
/// Most places at which one body can press on the ground.
pub(crate) const PRINTS: usize = N * 9;
struct Session {
    seed: u32,
    /// Index into `CAST` and the children after it, and the way up of each.
    roles: [(usize, Way); 3],
    /// Whose arms and trunk help it keep its balance, `World::catches`.
    catches: [bool; 3],
    /// Index into `GROUNDS` of each.
    grounds: [usize; 3],
    /// Everybody standing at ease, just before the push.
    start: [World; 3],
    /// Of each, `person`, with its share of the next tick and how hard a push of 1 N s is for it.
    size: [f32; 3],
    owed: [f32; 3],
    force: [f32; 3],
    /// Who or what is under them has changed since.
    stale: [bool; 3],
    now: [World; 3],
    frame: [f32; FRAME * 3],
    /// Size and place of every drawn part, `World::room`.
    room: [[[f32; 6]; N]; 3],
    long: [[f32; N]; 3],
    prints: [[[f32; 5]; PRINTS]; 3],
    /// Kilograms in the bag on everybody's back.
    bag: f32,
    /// Which of `PLACES` stands next to each of them, and where its ends are.
    bar: Option<usize>,
    ends: [[[f32; 3]; 2]; 3],
    /// The floor is a braking carriage: ticks since it began, direction and m/s2.
    brake: Option<(u32, [f32; 2], f32)>,
    /// The floor is `HALL` wide and has no walls.
    hall: bool,
}
/// Seconds until the brake bites and until it lets go again.
const RAMP: f32 = 0.4;
impl Session {
    /// One tick. The brake builds up, holds until 5 m/s are gone and eases off.
    fn step(&mut self) {
        if let Some((t, [x, z], a)) = &mut self.brake {
            let now = *t as f32 / HZ as f32;
            let end = (5. / *a - RAMP).max(0.) + 2. * RAMP;
            let level = (now / RAMP).min((end - now) / RAMP).clamp(0., 1.) * *a;
            self.now.iter_mut().for_each(|g| g.carriage([*x * level, *z * level]));
            *t += 1;
            if now > end {
                self.brake = None;
            }
        }
        for ((g, size), owed) in self.now.iter_mut().zip(self.size).zip(&mut self.owed) {
            *owed += 1. / size.sqrt();
            while *owed >= 1. {
                *owed -= 1.;
                g.step();
            }
        }
    }
    /// Everybody puts the bag on, or down when it is empty.
    fn pack(&mut self) {
        let bag = Load { part: CHEST, kilos: self.bag, at: [0., 0., -0.22] };
        let loads = if self.bag > 0. { vec![bag] } else { vec![] };
        self.now.iter_mut().for_each(|g| assert!(g.carry(1, &loads)));
    }
    fn again(&mut self) {
        self.brake = None;
        for i in (0..3).filter(|&i| std::mem::take(&mut self.stale[i])) {
            self.start[i] = settled(self.roles[i].0, self.grounds[i], self.seed);
        }
        self.owed = [0.; 3];
        for (i, (who, _)) in self.roles.into_iter().enumerate() {
            let (_, build, size) = person(who);
            self.size[i] = size;
            // A child gets the push that its weight makes as hard as for a grown-up.
            self.force[i] = if size < 1. { build.kilos() / USUAL } else { 1. };
        }
        self.now = self.start.each_ref().map(World::branch);
        for (g, (_, way)) in self.now.iter_mut().zip(self.roles) {
            gets_up(g, 1, way);
        }
        for (g, on) in self.now.iter_mut().zip(self.catches) {
            g.catches(1, on);
        }
        if self.hall {
            self.now.iter_mut().for_each(|g| g.hall(HALL));
        }
        self.pack();
        if let Some(place) = self.bar {
            self.ends = self.now.each_mut().map(|g| g.bar_beside(1, place, true));
        }
    }
}
thread_local! {
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
    static NET: RefCell<Option<roll::RollNet>> = const { RefCell::new(None) };
    static FILE: Cell<[u8; roll::BYTES]> = const { Cell::new([0; roll::BYTES]) };
}
fn settled(who: usize, ground: usize, seed: u32) -> World {
    let (p, build, _) = person(who);
    let mut g = World::new();
    g.build(1, &build);
    g.relax(1);
    for t in 0..4 * HZ {
        if t == 2 * HZ {
            g.alone(1);
            g.persona(1, p, seed);
            g.untether(1);
        }
        g.step();
    }
    if ground > 0 {
        // The feet find their depth before anybody pushes.
        g.terrain(1, Terrain::covered(GROUNDS[ground]));
        (0..3 * HZ / 2).for_each(|_| g.step());
    }
    g
}
fn with<R>(f: impl FnOnce(&mut Session) -> R) -> R {
    SESSION.with_borrow_mut(|s| {
        f(s.get_or_insert_with(|| open(1, [0, 1, 2].map(|who| (who, Way::Net)), [0; 3])))
    })
}
fn open(seed: u32, roles: [(usize, Way); 3], grounds: [usize; 3]) -> Session {
    let start = std::array::from_fn(|i| settled(roles[i].0, grounds[i], seed));
    let now = start.each_ref().map(World::branch);
    Session {
        seed,
        roles,
        catches: [false; 3],
        grounds,
        start,
        size: [1.; 3],
        owed: [0.; 3],
        force: [1.; 3],
        stale: [false; 3],
        now,
        frame: [0.; FRAME * 3],
        room: [[[0.; 6]; N]; 3],
        long: [[1.; N]; 3],
        prints: [[[0.; 5]; PRINTS]; 3],
        bag: 0.,
        bar: None,
        ends: [[[0.; 3]; 2]; 3],
        brake: None,
        hall: false,
    }
}
/// Back to the same moment. Another `seed` changes only how the drunk one wavers.
#[unsafe(no_mangle)]
pub extern "C" fn cast_reset(seed: u32) {
    with(|s| {
        if s.seed != seed {
            *s = Session { bar: s.bar, bag: s.bag, hall: s.hall, catches: s.catches, ..open(seed, s.roles, s.grounds) };
        }
        s.again();
    });
}
/// Everybody lies on the floor, at rest, until `cast_wake`. Call it right after `cast_reset`.
#[unsafe(no_mangle)]
pub extern "C" fn cast_lay() {
    with(|s| {
        s.now.iter_mut().for_each(|g| g.lie(1));
        (0..5 * HZ).for_each(|_| s.step());
    });
}
/// Everybody comes to and gets up.
#[unsafe(no_mangle)]
pub extern "C" fn cast_wake() {
    with(|s| s.now.iter_mut().for_each(|g| g.wake(1)));
}
/// Put a rail or pole beside everybody from the next reset on, 0 for none.
#[unsafe(no_mangle)]
pub extern "C" fn cast_bar(place: usize) {
    with(|s| s.bar = place.checked_sub(1).filter(|&p| p < PLACES.len()));
}
/// A bag of so many kilograms on everybody's back from this moment on, 0 takes it off.
#[unsafe(no_mangle)]
pub extern "C" fn cast_bag(kilos: f32) {
    with(|s| {
        s.bag = kilos.clamp(0., 60.);
        s.pack();
    });
}
/// How each part of each character is drawn: times wider, longer and deeper than
/// normal, then its middle moved left, up and forward in m.
#[unsafe(no_mangle)]
pub extern "C" fn cast_room() -> *const f32 {
    with(|s| {
        s.room = s.now.each_ref().map(|g| g.room(1));
        s.room.as_ptr().cast()
    })
}
/// How large each of them is drawn, 1 for a grown-up. Everything else here is as if it were 1.
#[unsafe(no_mangle)]
pub extern "C" fn cast_size() -> *const f32 {
    with(|s| s.size.as_ptr())
}
/// How long every bone of each of them is, 1 for a grown-up, `Build::long`.
#[unsafe(no_mangle)]
pub extern "C" fn cast_long() -> *const f32 {
    with(|s| {
        s.long = s.roles.map(|(who, _)| person(who).1.long);
        s.long.as_ptr().cast()
    })
}
/// Both ends of the bar of each character, x y z.
#[unsafe(no_mangle)]
pub extern "C" fn cast_ends() -> *const f32 {
    with(|s| s.ends.as_ptr().cast())
}
/// Who stands at `slot` and how it gets up: 2 the standard, which is 3 with the network.
/// By hand: 0 rolls over, 1 sits up first, 3 as 1 and then into a stance it likes. Counts from the next reset on.
#[unsafe(no_mangle)]
pub extern "C" fn cast_role(slot: usize, who: usize, way: u32) {
    let way = Way::from(way);
    with(|s| {
        if slot < 3 && who < EVERYBODY {
            s.stale[slot] |= s.roles[slot].0 != who;
            s.roles[slot] = (who, way);
        }
    });
}
/// Pushed, `slot` fights for its balance with arms, trunk and quicker steps,
/// `World::catches`. Counts from the next reset on.
#[unsafe(no_mangle)]
pub extern "C" fn cast_catch(slot: usize, on: bool) {
    with(|s| {
        if let Some(c) = s.catches.get_mut(slot) {
            *c = on;
        }
    });
}
/// What lies under `slot` from the next reset on, an index into `GROUNDS`.
#[unsafe(no_mangle)]
pub extern "C" fn cast_ground(slot: usize, ground: usize) {
    with(|s| {
        if slot < 3 && ground < GROUNDS.len() {
            s.stale[slot] |= s.grounds[slot] != ground;
            s.grounds[slot] = ground;
        }
    });
}
/// Of every ground: height of its untouched surface and of the hard floor in m.
#[unsafe(no_mangle)]
pub extern "C" fn cast_layers() -> *const f32 {
    static LAYERS: [[f32; 2]; GROUNDS.len()] = {
        let mut out = [[0.; 2]; GROUNDS.len()];
        let mut i = 0;
        while i < out.len() {
            let s = GROUNDS[i];
            // What bears lies in the floor, water stands on it.
            out[i] = if s.firm > 0. { [0., -s.depth] } else { [s.depth, 0.] };
            i += 1;
        }
        out
    };
    LAYERS.as_ptr().cast()
}
pub(crate) fn soft_prints(g: &World, id: usize, out: &mut [[f32; 5]; PRINTS]) {
    out.fill([0.; 5]);
    let soft = g.prints(id).into_iter().filter(|p| p.area > 0.);
    for (o, p) in out[..PRINTS - 1].iter_mut().zip(soft) {
        *o = [p.at[0], p.at[2], -p.sunk, p.area, p.part as f32];
    }
}
/// Where the body at `slot` presses into a soft layer now: x, z, height of the bottom of
/// the print, area in m2 and part. Ends with area 0.
#[unsafe(no_mangle)]
pub extern "C" fn cast_prints(slot: usize) -> *const f32 {
    with(|s| {
        let slot = slot.min(2);
        soft_prints(&s.now[slot], 1, &mut s.prints[slot]);
        s.prints[slot].as_ptr().cast()
    })
}
/// Where the page writes the file of the network, at most `cast_net_size` bytes.
#[unsafe(no_mangle)]
pub extern "C" fn cast_net_file() -> *mut u8 {
    FILE.with(|f| f.as_ptr().cast())
}
#[unsafe(no_mangle)]
pub extern "C" fn cast_net_size() -> usize {
    roll::BYTES
}
/// Reads the first `size` bytes of the file. False if it is not a network this version can use.
#[unsafe(no_mangle)]
pub extern "C" fn cast_net_load(size: usize) -> bool {
    let net = FILE.get().get(..size).and_then(|file| roll::RollNet::decode(file).ok());
    let ok = net.is_some();
    NET.set(net);
    ok
}
/// `angle` in degrees: 0 pushes backward, 90 to its left.
#[unsafe(no_mangle)]
pub extern "C" fn cast_push(angle: f32, momentum: f32) {
    let (z, x) = angle.to_radians().sin_cos();
    with(|s| {
        for (g, force) in s.now.iter_mut().zip(s.force) {
            let j = momentum * force;
            g.perturb(1, CHEST, [0., 0.075, 0.075], [x * j, 0., z * j]);
        }
    });
}
/// The floor brakes from 5 m/s at `rate` m/s2. Everybody is thrown the way a push
/// from the same `angle` would send them.
#[unsafe(no_mangle)]
pub extern "C" fn cast_brake(angle: f32, rate: f32) {
    let (z, x) = angle.to_radians().sin_cos();
    with(|s| s.brake = (rate > 0.).then_some((0, [x, z], rate)));
}
/// Room to walk from the next reset on. Only for the plain floor.
#[unsafe(no_mangle)]
pub extern "C" fn cast_hall(on: bool) {
    with(|s| s.hall = on);
}
/// Everybody walks at `speed` m/s, 0 to stop. `angle` in degrees: 0 is where they face at
/// the start, 90 to their right.
#[unsafe(no_mangle)]
pub extern "C" fn cast_walk(angle: f32, speed: f32) {
    let (z, x) = angle.to_radians().sin_cos();
    with(|s| {
        for (g, size) in s.now.iter_mut().zip(s.size) {
            let v = speed / size.sqrt();
            g.walk(1, [-x * v, -z * v]);
        }
    });
}
#[unsafe(no_mangle)]
pub extern "C" fn cast_step(ticks: u32) {
    with(|s| (0..ticks.min(HZ)).for_each(|_| s.step()));
}
#[unsafe(no_mangle)]
pub extern "C" fn cast_frame() -> *const f32 {
    with(|s| {
        for (g, d) in s.now.iter().zip(s.frame.as_chunks_mut::<FRAME>().0) {
            tell(g, 1, d);
        }
        s.frame.as_ptr()
    })
}
/// Numbers of everybody, the children last: power, reaction, tiring, grit, drunk, kilograms,
/// share of fat and muscle.
#[unsafe(no_mangle)]
pub extern "C" fn cast_table() -> *const f32 {
    static TABLE: std::sync::OnceLock<[[f32; 8]; EVERYBODY]> = std::sync::OnceLock::new();
    TABLE
        .get_or_init(|| {
            std::array::from_fn(|who| {
                let (p, build, size) = person(who);
                let fat = CAST.get(who).map_or(0.18, |c| c.2);
                [p.power, p.reaction, p.tiring, p.grit, p.drunk, build.kilos() * size.powi(3), fat, build.muscle]
            })
        })
        .as_ptr()
        .cast()
}
