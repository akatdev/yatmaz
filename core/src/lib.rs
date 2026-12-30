//! Single-threaded, fixed-step simulation of active ragdolls. SI units, right-handed, Y up.
pub mod armed;
mod balance;
pub mod bench;
pub mod build;
mod contact;
mod control;
mod crowd;
pub use crowd::{Hit, Person};
mod effort;
pub mod fire;
mod frame;
mod gait;
pub mod metro;
pub mod mind;
mod pose;
mod reflex;
pub mod rig;
mod rise;
pub use rise::{
    hold::Prop,
    measure::{ReturnMeter, RollScore},
    net as roll,
};
pub mod soil;
mod support;
mod swim;
pub mod terrain;
mod tissue;
mod tone;
#[doc(hidden)]
pub mod tune;
pub mod vital;
pub mod wound;
use control::Character;
use frame::Frame;
use rapier3d::prelude::{PhysicsWorld, Pose, Rotation as Q, Vector as V};
use rig::*;

pub const HZ: u32 = 120;
pub const DT: f32 = 1. / HZ as f32;
pub const HALF: f32 = 4.5;
/// Fastest walk that `World::walk` takes, in m/s.
pub const FASTEST: f32 = 1.5;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum State {
    #[default]
    Standing,
    Stumbling,
    Fallen,
    Rising,
    Unconscious,
    Dead,
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Injury {
    #[default]
    Healthy,
    Dislocation,
    Fracture,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub position: [f32; 3],
    /// Unit quaternion, x y z w.
    pub rotation: [f32; 4],
    pub injury: Injury,
    pub grounded: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Impact {
    pub tick: u32,
    pub part: usize,
    pub point: [f32; 3],
    pub direction: [f32; 3],
    pub momentum: f32,
    pub damage: f32,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    /// Normalized progress from the floor to stance.
    pub rise: f32,
    pub parts: [Part; N],
    pub state: State,
    pub center: [f32; 3],
    pub health: f32,
    pub balance: f32,
    pub hit: Option<Impact>,
}
/// Rails and a pole for the lab: how far ahead, to the left and up each end is.
pub const PLACES: [(&str, [[f32; 3]; 2]); 3] = [
    ("side rail", [[-1.2, 0.42, 1.0], [1.2, 0.42, 1.0]]),
    ("front rail", [[0.45, -1.2, 1.0], [0.45, 1.2, 1.0]]),
    ("pole", [[0.35, 0.3, 0.], [0.35, 0.3, 2.2]]),
];

fn flat(v: V) -> V {
    V::new(v.x, 0., v.z)
}
fn short_arc(mut q: Q) -> V {
    if q.w < 0. {
        q = -q
    }
    q.to_scaled_axis()
}

pub struct World {
    world: PhysicsWorld,
    characters: Vec<Character>,
    tick: u32,
    /// Blows from outside that still press, `World::blow`.
    blows: Vec<crowd::Pressing>,
    /// Gravity without a carriage, see `World::terrain`.
    down: V,
    /// Bands of ground, once `World::terrain` has laid them.
    ground: Option<soil::Ground>,
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}
impl World {
    /// Two bodies a step apart, facing each other, each held up by a planned stance until
    /// `untether`. For several bodies on their own muscles see `World::crowd`.
    pub fn new() -> Self {
        let mut world = arena();
        let characters = [1., -1.].map(|s| Character::spawn(&mut world, usize::from(s < 0.), s)).into();
        Self::with(world, characters)
    }
    fn with(world: PhysicsWorld, characters: Vec<Character>) -> Self {
        Self {
            world,
            characters,
            tick: 0,
            blows: Vec::new(),
            down: V::Y * -9.81,
            ground: None,
        }
    }
    pub fn tick(&self) -> u32 {
        self.tick
    }
    pub fn snapshot(&self, id: usize) -> Snapshot {
        let f = &self.characters[id];
        Snapshot {
            rise: if let Some(r) = &f.rise {
                r.progress()
            } else if f.state == State::Rising {
                f.support.rise()
            } else if f.upright() {
                1.
            } else {
                0.
            },
            parts: std::array::from_fn(|i| {
                let body = &self.world.bodies[f.rig.body[i]];
                Part {
                    position: body.translation().to_array(),
                    rotation: body.rotation().to_array(),
                    injury: f.rig.injury[i],
                    grounded: f.rig.grounded(&self.world, i),
                }
            }),
            state: f.state,
            center: f.rig.center(&self.world).0.to_array(),
            health: f.health,
            balance: f.balance,
            hit: f.last,
        }
    }
    /// Advance one fixed tick.
    pub fn step(&mut self) {
        let pair = [0, 1].map(|i| {
            self.characters.get(i).map_or(V::ZERO, |f| self.world.bodies[f.rig.body[0]].translation())
        });
        self.tick = self.tick.wrapping_add(1);
        self.marks();
        for (i, f) in self.characters.iter_mut().enumerate() {
            // The two of `World::new` face each other.
            let to = f.faces.unwrap_or_else(|| flat(pair[1 - i] - pair[i]));
            f.control(&mut self.world, to);
        }
        self.wield();
        self.press_on();
        self.soils(soil::Earth::press);
        self.world.step();
        self.soils(|e, w, rig| e.settle(w, rig));
        self.collide();
    }
    fn soils(&mut self, f: impl Fn(&mut soil::Earth, &mut PhysicsWorld, &Rig)) {
        for character in &mut self.characters {
            if let Some(mut earth) = character.rig.earth.take() {
                f(&mut earth, &mut self.world, &character.rig);
                character.rig.earth = Some(earth);
            }
        }
    }
    /// Apply a measured external impulse (N s) at an offset from a segment's center (world m).
    pub fn impulse(&mut self, id: usize, part: usize, offset: [f32; 3], momentum: [f32; 3]) {
        self.external(id, part, offset, momentum, true)
    }

    /// Physical perturbation without harm, shock or an instant balance penalty.
    /// The controller can step, lose its support, fall and recover as usual.
    pub fn perturb(&mut self, id: usize, part: usize, offset: [f32; 3], momentum: [f32; 3]) {
        self.external(id, part, offset, momentum, false)
    }

    fn external(
        &mut self,
        id: usize,
        part: usize,
        offset: [f32; 3],
        momentum: [f32; 3],
        hurts: bool,
    ) {
        let j = V::from(momentum);
        let r = V::from(offset);
        if id >= self.characters.len() || part >= N || !j.is_finite() || !r.is_finite() || j.length() < 0.01 {
            return;
        }
        let h = self.characters[id].rig.body[part];
        let point = self.world.bodies[h].translation() + r.clamp_length_max(0.25);
        let j = j.clamp_length_max((165. * self.characters[id].rig.heft).min(self.characters[id].rig.build.mass[part] * 35.));
        self.world.bodies[h].apply_impulse_at_point(j, point, true);
        if !hurts {
            self.characters[id].perturb(&self.world, part, point, j);
            return;
        }
        self.characters[id].receive(
            &mut self.world,
            self.tick,
            contact::Blow {
                part,
                point,
                j,
            },
        );
    }
    /// Lab stance: stand upright with the arms down instead of crouched and ready.
    /// The feet step into place, so allow about two seconds to settle.
    pub fn relax(&mut self, id: usize) {
        if let Some(f) = self.characters.get_mut(id) {
            f.plan.calm = 1.;
        }
    }
    /// Lab trial: cut every pull toward a planned stance. The body stands only on
    /// its joint muscles and the load under its feet, and cannot step yet.
    /// Falling ends the trial. Call it once the character has settled.
    pub fn untether(&mut self, id: usize) {
        if let Some(f) = self.characters.get_mut(id) {
            f.untether(&mut self.world);
        }
    }
    /// Lab trial, call it before `untether`: every step to regain balance costs this
    /// share of leg strength, until the body stands over its feet again. 0 is off,
    /// `gait::TIRE` the default.
    pub fn tire(&mut self, id: usize, share: f32) {
        if let Some(f) = self.characters.get_mut(id) {
            f.tire = share.clamp(0., 0.5);
        }
    }
    /// On by default: from flat on the back it sits up, pushes off its hands and
    /// squats onto its feet. Off, it rolls over first.
    pub fn sits_up(&mut self, id: usize, on: bool) {
        if let Some(f) = self.characters.get_mut(id) {
            f.sits = on;
        }
    }
    /// Off by default: once up from the floor it catches itself without turning into the
    /// fall, and as soon as it stands quietly it brings its feet to the nearest of a few
    /// stances it feels safe in, `gait::LIKED`.
    pub fn settles(&mut self, id: usize, on: bool) {
        if let Some(f) = self.characters.get_mut(id) {
            f.settles = on;
        }
    }
    /// Off by default: pushed while it stands, it fights for its balance with its arms and
    /// trunk as well as with its steps, `balance/catch.rs`. Only muscles, no push from outside.
    pub fn catches(&mut self, id: usize, on: bool) {
        if let Some(f) = self.characters.get_mut(id) {
            f.catches = on;
        }
    }
    /// Walk this way at this speed, in m/s along X and Z, until another call. `[0., 0.]`
    /// stops. Only an untethered body walks, and only from its feet: after a fall it goes on
    /// as soon as it stands again. Up to `FASTEST`.
    pub fn walk(&mut self, id: usize, velocity: [f32; 2]) {
        let v = V::new(velocity[0], 0., velocity[1]);
        if let Some(f) = self.characters.get_mut(id)
            && v.is_finite()
        {
            f.ask = v.clamp_length_max(FASTEST);
        }
    }
    /// Stepping along as `walk` asked, from the first shift of weight to the last step.
    pub fn walks(&self, id: usize) -> bool {
        self.characters[id].stand.as_ref().is_some_and(|s| s.gait.walk.is_some())
    }
    /// Give a character its nature. Call it before `untether`. `seed` decides the
    /// wavering of a drunk one and nothing else.
    pub fn persona(&mut self, id: usize, persona: mind::Persona, seed: u32) {
        if let Some(f) = self.characters.get_mut(id) {
            f.mind = mind::Mind::new(persona, seed);
            f.rig.power = persona.power * f.rig.build.muscle;
            f.tire = persona.tiring;
        }
    }
    /// What the mind of an untethered character is doing right now.
    pub fn choice(&self, id: usize) -> mind::Choice {
        let f = &self.characters[id];
        if f.hang.is_some() || f.rise.as_ref().is_some_and(|r| r.holds.any()) { mind::Choice::Grab } else { f.mind.choice }
    }
    /// Steps an untethered body has begun since it last came to its feet.
    pub fn steps(&self, id: usize) -> u32 {
        self.characters[id].stand.as_ref().map_or(0, |s| s.gait.count)
    }
    /// Why it let go of its balance, if that was its own choice.
    pub fn reason(&self, id: usize) -> mind::Reason {
        self.characters[id].mind.reason
    }
    /// Lab: mean miss of the feet that landed since it stands, in m, and how late, in s.
    pub fn landings(&self, id: usize) -> [f32; 2] {
        self.characters[id].stand.as_ref().map_or([0.; 2], |s| {
            [0, 1].map(|k| s.gait.landings[k] / s.gait.count.max(1) as f32)
        })
    }
    /// How worn out getting up has left it, 0 fresh to 1.
    pub fn worn(&self, id: usize) -> f32 {
        self.characters[id].mind.worn
    }
    /// Lab: the floor belongs to a carriage that speeds up or brakes. Everything
    /// in it is pulled the other way, `pull` in m/s2 along X and Z.
    pub fn carriage(&mut self, pull: [f32; 2]) {
        self.deck([pull[0], 0., pull[1]]);
    }
    /// The same for a floor that also rises and falls, like a boat. `pull` has Y in the middle.
    pub fn deck(&mut self, pull: [f32; 3]) {
        self.world.gravity = self.down + V::from(pull);
    }
    /// Lab: take the other character out of the way and out of the simulation.
    pub fn alone(&mut self, id: usize) {
        for (_, f) in self.characters.iter().enumerate().filter(|(i, _)| *i != id) {
            for h in f.rig.body {
                self.world.bodies[h].set_translation(V::new(-3.8, 0.5, -3.8), true);
                self.world.bodies[h].set_enabled(false);
            }
        }
    }
    /// Lab: a floor that reaches `half` m each way, without walls.
    pub fn hall(&mut self, half: f32) {
        use rapier3d::prelude::SharedShape;
        let fixed: Vec<_> = self.world.colliders.iter().filter(|(_, c)| c.user_data == 0).map(|(h, _)| h).collect();
        for h in fixed {
            let c = &mut self.world.colliders[h];
            if c.position().translation.y < 0. {
                c.set_shape(SharedShape::cuboid(half, 0.15, half));
            } else if let Some(wall) = c.parent() {
                self.world.bodies[wall].set_enabled(false);
            }
        }
    }
    /// Lab: a second copy that goes on from exactly this moment.
    pub fn branch(&self) -> Self {
        let w = &self.world;
        Self {
            world: PhysicsWorld {
                gravity: w.gravity,
                integration_parameters: w.integration_parameters,
                islands: w.islands.clone(),
                broad_phase: w.broad_phase.clone(),
                narrow_phase: w.narrow_phase.clone(),
                bodies: w.bodies.clone(),
                colliders: w.colliders.clone(),
                impulse_joints: w.impulse_joints.clone(),
                multibody_joints: w.multibody_joints.clone(),
                ccd_solver: w.ccd_solver.clone(),
                ..PhysicsWorld::new()
            },
            characters: self.characters.clone(),
            tick: self.tick,
            blows: self.blows.clone(),
            down: self.down,
            ground: self.ground,
        }
    }
    /// Lab: the hand (0 left, 1 right) takes hold of a fixed bar at `at`. It must
    /// be within reach. The fingers open when more than they can hold pulls.
    pub fn hold(&mut self, id: usize, hand: usize, at: [f32; 3]) -> bool {
        use rapier3d::prelude::{RigidBodyBuilder, SphericalJointBuilder};
        let Some(f) = self.characters.get_mut(id) else {
            return false;
        };
        let Some(stand) = &mut f.stand else {
            return false;
        };
        let fist = f.rig.body[[LEFT_FIST, RIGHT_FIST][hand.min(1)]];
        let at = V::from(at);
        if stand.hold.is_some() || self.world.bodies[fist].translation().distance(at) > 0.12 {
            return false;
        }
        let bar = self
            .world
            .insert_body(RigidBodyBuilder::fixed().translation(at));
        let grip = self.world.bodies[fist]
            .position()
            .inverse_transform_point(at);
        let joint = SphericalJointBuilder::new().local_anchor2(grip);
        let joint = self.world.insert_impulse_joint(bar, fist, joint);
        stand.hold = Some((hand.min(1), joint));
        true
    }
    /// Lab: a fixed round rail or pole between two points. Bodies run into it, and an
    /// untethered one whose balance is in danger grabs it when `grabs` is set.
    pub fn bar(&mut self, from: [f32; 3], to: [f32; 3], grabs: bool) {
        use rapier3d::prelude::{ColliderBuilder, RigidBodyBuilder};
        let (from, to) = (V::from(from), V::from(to));
        let (body, collider) = self.world.insert(
            RigidBodyBuilder::fixed(),
            ColliderBuilder::capsule_from_endpoints(from, to, 0.02).friction(0.5),
        );
        for f in self.characters.iter_mut().filter(|_| grabs) {
            f.bars.push(balance::Bar { body, from, to });
            if f.reaches {
                f.things.push(rise::hold::Thing { collider, round: true });
            }
        }
    }
    /// Lab: one of `PLACES` next to a character who looks along X, as at the start.
    /// Returns its ends.
    pub fn bar_beside(&mut self, id: usize, place: usize, grabs: bool) -> [[f32; 3]; 2] {
        let c = self.snapshot(id).center;
        let s = if id == 0 { 1. } else { -1. };
        let ends = PLACES[place].1.map(|p| [c[0] + s * p[0], p[2], c[2] - s * p[1]]);
        self.bar(ends[0], ends[1], grabs);
        ends
    }
    /// Afloat, with nothing to stand on, see `swim.rs`.
    pub fn swims(&self, id: usize) -> bool {
        self.characters[id].swim.is_some()
    }
    /// Is a hand closed around something?
    pub fn holding(&self, id: usize) -> bool {
        let f = &self.characters[id];
        f.hang.is_some() || f.rise.as_ref().is_some_and(|r| r.holds.any()) || f.stand.as_ref().is_some_and(|s| s.hold.is_some())
    }
    /// Its muscles let go and it stays on the floor until `wake`, without any harm. Take some
    /// steps for it to come to rest.
    pub fn lie(&mut self, id: usize) {
        self.incapacitate(id, false);
        if let Some(f) = self.characters.get_mut(id) {
            f.stay = true;
        }
    }
    /// It comes to and may get up. Nothing happens to whoever is on its feet or dead.
    pub fn wake(&mut self, id: usize) {
        if let Some(f) = self.characters.get_mut(id) {
            f.stay = false;
            if f.state == State::Unconscious {
                f.shock = 0.;
                f.change(State::Fallen);
            }
        }
    }
    /// Lab controls for comparing passive responses.
    pub fn incapacitate(&mut self, id: usize, permanent: bool) {
        if let Some(f) = self.characters.get_mut(id) {
            if permanent {
                f.health = 0.;
                f.change(State::Dead)
            } else if f.state != State::Dead {
                f.change(State::Unconscious)
            }
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod probes;

#[cfg(test)]
mod exams;
