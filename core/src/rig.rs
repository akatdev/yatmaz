//! Rigid segments ordered parent first. +Z is forward and local +X is left.
use super::*;
use rapier3d::prelude::*;

pub const N: usize = 16;
pub const PELVIS: usize = 0;
pub const WAIST: usize = 1;
pub const CHEST: usize = 2;
pub const HEAD: usize = 3;
pub const LEFT_ARM: usize = 4;
pub const RIGHT_ARM: usize = 7;
pub const LEFT_LEG: usize = 10;
pub const RIGHT_LEG: usize = 13;
pub const LEFT_FIST: usize = 6;
pub const RIGHT_FIST: usize = 9;
pub const LEFT_FOOT: usize = 12;
pub const RIGHT_FOOT: usize = 15;
pub const PARENT: [usize; N] = [0, 0, 1, 2, 2, 4, 5, 2, 7, 8, 0, 10, 11, 0, 13, 14];
pub const MASS: [f32; N] = [
    10., 8., 18., 5., 2.5, 1.7, 0.8, 2.5, 1.7, 0.8, 8., 4., 1.2, 8., 4., 1.2,
];
pub const ANKLE_Y: f32 = 0.068;
pub const LEG: f32 = 0.438;
pub(crate) const AXES: [JointAxis; 3] = [JointAxis::AngX, JointAxis::AngY, JointAxis::AngZ];

pub(crate) fn anchors(i: usize) -> (V, V) {
    let side = if matches!(i,4..=6 | 10..=12) { 1. } else { -1. };
    match i {
        WAIST => (V::Y * 0.092, -V::Y * 0.088),
        CHEST => (V::Y * 0.088, -V::Y * 0.161),
        HEAD => (V::Y * 0.174, -V::Y * 0.149),
        LEFT_ARM | RIGHT_ARM => (V::new(side * 0.216, 0.092, 0.), V::Y * 0.157),
        5 | 8 => (-V::Y * 0.157, V::Y * 0.137),
        LEFT_FIST | RIGHT_FIST => (-V::Y * 0.137, V::Y * 0.074),
        LEFT_LEG | RIGHT_LEG => (V::new(side * 0.105, -0.067, 0.), V::Y * (LEG / 2.)),
        11 | 14 => (-V::Y * (LEG / 2.), V::Y * (LEG / 2.)),
        LEFT_FOOT | RIGHT_FOOT => (-V::Y * (LEG / 2.), V::new(0., 0.012, -0.058)),
        _ => (V::ZERO, V::ZERO),
    }
}

// Asymmetric flexion/extension, twist and abduction limits in radians.
pub(crate) fn limits(i: usize) -> [[f32; 2]; 3] {
    match i {
        WAIST | CHEST => [[-0.43, 0.60], [-0.62, 0.62], [-0.4, 0.4]],
        HEAD => [[-0.65, 0.78], [-1.15, 1.15], [-0.65, 0.65]],
        LEFT_ARM => [[-2.75, 1.1], [-1.7, 1.7], [-0.9, 2.6]],
        RIGHT_ARM => [[-2.75, 1.1], [-1.7, 1.7], [-2.6, 0.9]],
        5 | 8 => [[-2.63, 0.04], [-0.48, 0.48], [-0.13, 0.13]],
        LEFT_FIST | RIGHT_FIST => [[-0.84, 0.84], [-0.65, 0.65], [-0.48, 0.48]],
        LEFT_LEG => [[-2.22, 0.75], [-0.9, 0.9], [-0.5, 1.15]],
        RIGHT_LEG => [[-2.22, 0.75], [-0.9, 0.9], [-1.15, 0.5]],
        11 | 14 => [[-0.035, 2.65], [-0.14, 0.14], [-0.12, 0.12]],
        _ => [[-0.86, 0.68], [-0.4, 0.4], [-0.48, 0.48]],
    }
}

#[derive(Clone)]
pub(crate) struct Rig {
    pub body: [RigidBodyHandle; N],
    pub link: [ImpulseJointHandle; N],
    pub injury: [Injury; N],
    /// Largest muscle torque as a share of the normal body's, `Persona::power` times
    /// `Build::muscle`.
    pub power: f32,
    /// What it is made of and carries, see `build.rs`. Loads are not in the ratios.
    pub build: build::Build,
    /// Its bones, from `Build::long` and `Build::apart`.
    pub frame: Frame,
    /// How much stronger the neck has to be than its mass alone tells, 1 for a head of
    /// normal size.
    pub neck: f32,
    pub loads: Vec<build::Load>,
    pub solid: [build::Solid; N],
    /// Joints that hold nothing and only let the thighs sink into a grown belly.
    pub belly: Vec<ImpulseJointHandle>,
    /// The same for hands that hold the own throat. A fist is a ball larger than a hand, and
    /// the neck has the shape of the head: the two would keep each other a hand's width apart.
    pub throat: Vec<ImpulseJointHandle>,
    /// How far the floor presses the fat of the trunk in: left, right, front, in m.
    pub pressed: [[f32; 3]; 2],
    /// Weight next to the normal body: all of it, and what lies beyond each joint.
    pub heft: f32,
    pub heavy: [f32; N],
    /// Weight with all loads for each bit of muscle, 1 for the normal body.
    pub burden: f32,
    /// Time a leg needs to swing. The same muscles move a heavier one more slowly.
    pub slow: f32,
    /// How far the arms hang out to the side to clear a wide trunk, in radians.
    pub splay: f32,
    /// Soft layers and other levels under it, see `soil.rs`. None on hard ground.
    pub earth: Option<Box<soil::Earth>>,
    /// Stands on anything but the plain floor, so its feet have something to report.
    pub uneven: bool,
    /// What is wrong with it, see `wound.rs`.
    pub hurt: wound::Wounds,
    /// Flames on it, see `fire.rs`. None until it catches fire.
    pub fire: Option<Box<fire::Fire>>,
    /// What it holds in its hand or has dropped, see `armed.rs`.
    pub arms: Option<Box<armed::Arms>>,
    /// One of a crowd, `World::crowd`: others may lie under it.
    pub among: bool,
    /// Lab switches: the soft end of every joint, and the pull to the neutral posture.
    pub soft: bool,
    pub neutral: bool,
}

impl Rig {
    pub fn spawn(world: &mut PhysicsWorld, id: usize, pose: &[Pose; N]) -> Self {
        let mut rig = Self {
            body: [RigidBodyHandle::invalid(); N],
            link: [ImpulseJointHandle::invalid(); N],
            injury: [Injury::Healthy; N],
            power: 1.,
            build: build::Build::default(),
            frame: Frame::default(),
            neck: 1.,
            loads: vec![],
            solid: std::array::from_fn(build::solid),
            belly: vec![],
            throat: vec![],
            pressed: [[0.; 3]; 2],
            heft: 1.,
            heavy: [1.; N],
            burden: 1.,
            slow: 1.,
            splay: 0.,
            earth: None,
            uneven: false,
            hurt: Default::default(),
            fire: None,
            arms: None,
            among: false,
            soft: true,
            neutral: true,
        };
        for i in 0..N {
            let foot = matches!(i, LEFT_FOOT | RIGHT_FOOT);
            let (body, _) = world.insert(
                RigidBodyBuilder::dynamic()
                    .pose(pose[i])
                    .linear_damping(0.1)
                    .angular_damping(0.42)
                    .can_sleep(false)
                    .ccd_enabled(true),
                build::solid(i)
                    .collider(i)
                    .mass(MASS[i])
                    .friction(if foot { 0.86 } else { 0.42 })
                    .restitution(0.025)
                    .user_data((1 + id * N + i) as u128),
            );
            rig.body[i] = body;
            if i == PELVIS {
                continue;
            }
            let (a, b) = anchors(i);
            let hinge = matches!(i, 5 | 8 | 11 | 14);
            let mut joint = GenericJoint::new(if hinge {
                JointAxesMask::LOCKED_REVOLUTE_AXES
            } else {
                JointAxesMask::LOCKED_SPHERICAL_AXES
            });
            joint
                .set_local_anchor1(a)
                .set_local_anchor2(b)
                .set_contacts_enabled(false);
            for (axis, range) in AXES.into_iter().zip(limits(i)) {
                if !hinge || axis == JointAxis::AngX {
                    joint.set_limits(axis, range);
                }
            }
            rig.link[i] = world.insert_impulse_joint(rig.body[PARENT[i]], body, joint);
        }
        rig
    }

    pub fn center(&self, w: &PhysicsWorld) -> (V, V) {
        let mut p = V::ZERO;
        let mut v = V::ZERO;
        let mut mass = 0.;
        for h in self.moved() {
            let b = &w.bodies[h];
            mass += b.mass();
            p += b.center_of_mass() * b.mass();
            v += b.linvel() * b.mass();
        }
        (p / mass, v / mass)
    }

    /// Angular momentum of the segments as they move around the center of mass, in N m s.
    pub fn swirl(&self, w: &PhysicsWorld, com: V, vel: V) -> V {
        self.moved()
            .map(|h| &w.bodies[h])
            .map(|b| (b.center_of_mass() - com).cross((b.linvel() - vel) * b.mass()))
            .sum()
    }

    /// How far the weight has outgrown the muscles: 0 up to about 112 kg and for a body
    /// that is as strong as it is heavy, 1 for a fat one from about 178 kg on.
    pub fn excess(&self) -> f32 {
        ((self.heft - 1.45) / 0.85).clamp(0., 1.) * ((self.burden - 1.) * 2.).clamp(0., 1.)
    }
    /// How much too large the head is for the body: 0 normal, 1 from about two years down.
    pub fn top(&self) -> f32 {
        ((self.neck - 1.) * 0.2).clamp(0., 1.)
    }
    /// The same for a body that looks for a stance it likes. It minds its weight sooner:
    /// 0 for the normal body, 1 for a fat one from about 108 kg on.
    pub fn unwieldy(&self) -> f32 {
        ((self.heft - 1.) / 0.4).clamp(0., 1.) * ((self.burden - 1.) / 0.35).clamp(0., 1.)
    }
    pub fn strength(&self, i: usize) -> f32 {
        let mut j = i;
        while j > 0 {
            if self.injury[j] != Injury::Healthy {
                return 0.075;
            }
            j = PARENT[j];
        }
        1.
    }

    // Moment of the contact impulse about each nearby joint, in N m s.
    pub fn overload(&mut self, w: &mut PhysicsWorld, part: usize, point: V, impulse: V) {
        let mut i = part;
        for _ in 0..3 {
            if i <= HEAD {
                break;
            }
            let body = &w.bodies[self.body[i]];
            let hinge = body.translation() + *body.rotation() * self.frame.anchors(i).1;
            let lever = point - hinge;
            let moment = lever.cross(impulse).length();
            let threshold = match i {
                LEFT_FIST | RIGHT_FIST => 7.2,
                5 | 8 => 15.5,
                LEFT_ARM | RIGHT_ARM => 22.0,
                LEFT_FOOT | RIGHT_FOOT => 10.,
                11 | 14 => 18.,
                _ => 31.,
            };
            if moment > threshold && self.injury[i] == Injury::Healthy {
                self.injure(
                    w,
                    i,
                    if moment > threshold * 1.65 || matches!(i, 5 | 8 | 11 | 14) {
                        Injury::Fracture
                    } else {
                        Injury::Dislocation
                    },
                );
                break;
            }
            i = PARENT[i];
        }
    }

    pub fn injure(&mut self, w: &mut PhysicsWorld, i: usize, kind: Injury) {
        self.injury[i] = kind;
        let joint = &mut w.impulse_joints.get_mut(self.link[i], true).unwrap().data;
        joint.locked_axes = JointAxesMask::LOCKED_SPHERICAL_AXES;
        for (axis, [lo, hi]) in AXES.into_iter().zip(limits(i)) {
            let extra = if kind == Injury::Fracture { 0.75 } else { 0.48 };
            joint.set_limits(axis, [(lo - extra).max(-2.95), (hi + extra).min(2.95)]);
        }
    }
}

pub(crate) fn arena() -> PhysicsWorld {
    let mut w = PhysicsWorld::new();
    let p = &mut w.integration_parameters;
    p.dt = DT;
    p.normalized_max_linear_velocity = 42.;
    p.num_solver_iterations = 8;
    p.num_internal_pgs_iterations = 2;
    p.max_ccd_substeps = 2;
    w.insert(
        RigidBodyBuilder::fixed().translation(-V::Y * 0.15),
        ColliderBuilder::cuboid(HALF + 0.4, 0.15, HALF + 0.4).friction(0.85),
    );
    for axis in [V::X, V::Z] {
        for sign in [-1., 1.] {
            let size = V::new(HALF + 0.25, 1.6, HALF + 0.25) - axis * (HALF + 0.1);
            w.insert(
                RigidBodyBuilder::fixed().translation(axis * (HALF + 0.15) * sign + V::Y * 1.5),
                ColliderBuilder::cuboid(size.x, size.y, size.z).friction(0.36),
            );
        }
    }
    w
}

// Only loaded, upward-facing floor contacts count as support.
// A hand against the wall or another body is not a planted hand.
impl Rig {
    pub fn mass(&self, w: &PhysicsWorld) -> f32 {
        self.moved().map(|h| w.bodies[h].mass()).sum()
    }
    /// Floor load on a segment. Compare it between segments: the solver's
    /// impulses over-read the total while muscles strain against the floor.
    pub fn load(&self, w: &PhysicsWorld, part: usize) -> f32 {
        let c = w.bodies[self.body[part]].colliders()[0];
        w.narrow_phase
            .contact_pairs_with(c)
            .filter(|pair| {
                let other = if pair.collider1 == c {
                    pair.collider2
                } else {
                    pair.collider1
                };
                w.colliders[other].user_data == 0
            })
            .map(|pair| pair.total_impulse().y.abs() / DT)
            .sum::<f32>()
            + self.earth.as_ref().map_or(0., |e| e.load[part])
            + if self.among { self.resting(w, part).iter().map(|r| r.2).sum() } else { 0. }
    }
    /// Where this segment rests on somebody else: the place, out of the other body, and how
    /// hard in N. Only what holds it up counts.
    pub fn resting(&self, w: &PhysicsWorld, part: usize) -> Vec<(V, V, f32)> {
        let c = w.bodies[self.body[part]].colliders()[0];
        let own = (w.colliders[c].user_data as usize - 1) / N;
        let mut out = vec![];
        for pair in w.narrow_phase.contact_pairs_with(c) {
            let first = pair.collider1 == c;
            let other = &w.colliders[if first { pair.collider2 } else { pair.collider1 }];
            if other.user_data == 0 || other.user_data as usize >= armed::MARK || (other.user_data as usize - 1) / N == own {
                continue;
            }
            for m in pair.manifolds() {
                let n = m.data.normal * if first { -1. } else { 1. };
                let force = m.points.iter().map(|p| p.data.impulse).sum::<f32>() / DT;
                let Some(p) = m.find_deepest_contact().filter(|_| n.y > 0.5 && force > 5.) else {
                    continue;
                };
                let at = w.colliders[pair.collider1].position().transform_point(p.local_p1);
                out.push((at, n, force * n.y));
            }
        }
        out
    }
    /// Height of what the body rests on.
    pub fn base(&self) -> f32 {
        self.earth.as_ref().map_or(0., |e| e.base)
    }
    pub fn grounded(&self, w: &PhysicsWorld, part: usize) -> bool {
        if self.earth.as_ref().is_some_and(|e| e.load[part] > 2. * self.heft) {
            return true;
        }
        let c = w.bodies[self.body[part]].colliders()[0];
        w.narrow_phase.contact_pairs_with(c).any(|pair| {
            let other = if pair.collider1 == c {
                pair.collider2
            } else {
                pair.collider1
            };
            w.colliders[other].user_data == 0
                && pair.total_impulse_magnitude() > 0.003 * self.heft
                && pair.manifolds().iter().any(|m| m.data.normal.y.abs() > 0.7)
        })
    }
}
