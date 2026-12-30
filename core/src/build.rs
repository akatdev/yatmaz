//! What a body is made of: the weight of its segments, how strong its muscles are,
//! where the weight sits, how much room it takes and how long its bones are.
//! `Build::default()` is the body everything was tuned on and changes nothing.
use super::*;
use rapier3d::prelude::{ColliderBuilder, GenericJoint, JointAxesMask, MassProperties};

#[derive(Clone, Debug, PartialEq)]
pub struct Build {
    /// Kilograms of each segment, in the order of `rig::MASS`.
    pub mass: [f32; N],
    /// Strength of all muscles, 1 for the normal body. Fat adds weight and no strength.
    pub muscle: f32,
    /// Center of weight from the middle of the segment in m: left, up, forward.
    pub center: [[f32; 3]; N],
    /// Width, length and depth of each collision shape, 1 for the normal body. Limbs
    /// are round and take the mean of width and depth. Feet keep their height.
    pub size: [[f32; 3]; N],
    /// Where the middle of that shape lies, as in `center`.
    pub shift: [[f32; 3]; N],
    /// Length of each segment along its bone, 1 for the normal skeleton: the joints move
    /// apart or together and the shape follows. Feet are longer from heel to toe, fists
    /// larger all around. Give both legs and both arms the same.
    pub long: [f32; N],
    /// Distance between the shoulders and between the hips, 1 for the normal skeleton.
    pub apart: [f32; 2],
}
impl Default for Build {
    fn default() -> Self {
        Self {
            mass: MASS,
            muscle: 1.,
            center: [[0.; 3]; N],
            size: [[1.; 3]; N],
            shift: [[0.; 3]; N],
            long: [1.; N],
            apart: [1.; 2],
        }
    }
}
/// Something carried: a bag, a sack, a tool. It weighs and swings with its segment
/// but adds no strength and touches nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Load {
    pub part: usize,
    pub kilos: f32,
    /// Left, up and forward of the middle of that segment, in m.
    pub at: [f32; 3],
}

/// The collision shape of a segment at this moment, in its own axes: a box of these half
/// sizes with a skin of `radius` all around. A capsule has one half size, a ball none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// Left, up and forward in m, without the skin.
    pub half: [f32; 3],
    pub radius: f32,
    /// Middle of the shape from the middle of the segment: left, up, forward in m.
    pub shift: [f32; 3],
}

/// Kilos in a litre of fat and of the rest,
/// the share of fat of the normal body, where fat goes and where muscle gathers.
const FAT: f32 = 0.9;
const LEAN: f32 = 1.1;
const NORMAL_FAT: f32 = 0.18;
const FAT_SHARE: [f32; N] = [
    0.14, 0.36, 0.20, 0.01, 0.03, 0.012, 0., 0.03, 0.012, 0., 0.09, 0.013, 0., 0.09, 0.013, 0.,
];
const GATHERS: [f32; N] = [
    0.8, 0.45, 1.45, 0.2, 1.7, 1.4, 0.3, 1.7, 1.4, 0.3, 1.25, 1., 0.2, 1.25, 1., 0.2,
];

fn sum(m: &[f32; N]) -> f32 {
    m.iter().sum()
}
fn close(a: &[[f32; 3]; N], lo: f32, hi: f32) -> bool {
    a.iter().flatten().all(|x| (lo..=hi).contains(x))
}

impl Build {
    pub fn kilos(&self) -> f32 {
        sum(&self.mass)
    }
    /// Anybody of ordinary height from weight and share of fat. 77.4 kg with 18% fat
    /// is the normal body. Strength follows the weight that is not fat.
    pub fn person(kilos: f32, fat: f32) -> Self {
        let mut b = Self::default();
        // Written out: the sum of the parts ends a hair beside it.
        let normal = 77.4;
        let lean = kilos * (1. - fat) - normal * (1. - NORMAL_FAT);
        let soft = kilos * fat - normal * NORMAL_FAT;
        let spread: f32 = (0..N).map(|i| MASS[i] * GATHERS[i]).sum();
        b.muscle = 1. + lean / (normal * (1. - NORMAL_FAT));
        for i in 0..N {
            let (l, f) = (lean * MASS[i] * GATHERS[i] / spread, soft * FAT_SHARE[i]);
            b.mass[i] = (MASS[i] + l + f).max(MASS[i] * 0.3);
            // The normal body holds about 1.06 kg in a litre.
            let room = 1. + (l / LEAN + f / FAT) * 1.06 / MASS[i];
            let wide = room.max(0.3).sqrt();
            if wide == 1. || matches!(i, HEAD | LEFT_FIST | RIGHT_FIST | LEFT_FOOT | RIGHT_FOOT) {
                continue;
            }
            b.size[i] = [wide, 1., wide];
            // Fat lies in front and low, muscle all around. The back stays flat.
            let round = (f / (l.abs() + f.abs())).max(0.);
            let ahead = |half: f32| half * (wide - 1.).max(0.) * 0.6 * round;
            b.shift[i] = match i {
                WAIST => [0., -0.02 * round * (wide - 1.).clamp(0., 1.), ahead(0.104)],
                CHEST => [0., 0., ahead(0.126)],
                // Thighs and shins grow outward, or they would push each other apart.
                LEFT_LEG | 11 => [solid(i).round * (wide - 1.), 0., 0.],
                RIGHT_LEG | 14 => [-solid(i).round * (wide - 1.), 0., 0.],
                _ => [0.; 3],
            };
            b.center[i] = b.shift[i];
        }
        b
    }
    fn sound(&self) -> bool {
        self.mass.iter().all(|m| (0.05..=1000.).contains(m))
            && (0.01..=100.).contains(&self.muscle)
            && close(&self.size, 0.3, 4.)
            && close(&self.center, -1., 1.)
            && close(&self.shift, -1., 1.)
            && self.long.iter().chain(&self.apart).all(|x| (0.5..=2.).contains(x))
    }
    /// Size of the collision shape with the length of the bone in it.
    fn whole(&self, i: usize) -> [f32; 3] {
        let ([x, y, z], l) = (self.size[i], self.long[i]);
        match i {
            LEFT_FOOT | RIGHT_FOOT => [x, y, z * l],
            LEFT_FIST | RIGHT_FIST => [x * l, y * l, z * l],
            _ => [x, y * l, z],
        }
    }
    fn frame(&self) -> Frame {
        Frame { long: self.long, apart: self.apart }
    }
}

/// A box or line with a round skin: half sizes, skin and the middle of it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Solid {
    pub half: V,
    pub round: f32,
    pub at: V,
}
pub(crate) fn solid(i: usize) -> Solid {
    let (half, round) = match i {
        PELVIS => (V::new(0.115, 0.065, 0.073), 0.042),
        WAIST => (V::X * 0.052, 0.104),
        CHEST => (V::new(0.124, 0.092, 0.065), 0.061),
        HEAD => (V::Y * 0.041, 0.117),
        LEFT_ARM | RIGHT_ARM => (V::Y * 0.104, 0.069),
        5 | 8 => (V::Y * 0.089, 0.063),
        LEFT_FIST | RIGHT_FIST => (V::ZERO, 0.091),
        LEFT_LEG | RIGHT_LEG => (V::Y * 0.157, 0.084),
        11 | 14 => (V::Y * 0.164, 0.066),
        _ => (V::new(0.052, 0.036, 0.122), 0.02),
    };
    Solid { half, round, at: V::ZERO }
}
impl Solid {
    fn grown(i: usize, size: [f32; 3], shift: [f32; 3]) -> Self {
        let mut s = solid(i);
        let [x, y, z] = size;
        s.at = V::from(shift);
        if size == [1.; 3] {
            return s;
        }
        let y = if matches!(i, LEFT_FOOT | RIGHT_FOOT) { 1. } else { y };
        let whole = s.half + V::splat(s.round);
        match i {
            // A wide trunk is a barrel and not a box, or it could hardly roll over.
            PELVIS | WAIST | CHEST => {
                let most = if i == WAIST { whole.x * x } else { whole.y * y * 1.25 };
                s.round = (s.round * (1. + (x.min(z) - 1.) * 1.35)).min(most).min(whole.z * z);
                s.half = (whole * V::new(x, y, z) - V::splat(s.round)).max(V::ZERO);
            }
            LEFT_FOOT | RIGHT_FOOT => {
                s.round *= x.min(y).min(z);
                s.half = (whole * V::new(x, y, z) - V::splat(s.round)).max(V::ZERO);
            }
            LEFT_FIST | RIGHT_FIST => s.round *= (x + y + z) / 3.,
            _ => {
                s.round *= (x + z) * 0.5;
                s.half = V::Y * (whole.y * y - s.round).max(0.005);
            }
        }
        s
    }
    pub fn collider(&self, i: usize) -> ColliderBuilder {
        let (h, r) = (self.half, self.round);
        let shape = match i {
            LEFT_FIST | RIGHT_FIST => ColliderBuilder::ball(r),
            WAIST if h.y < 1e-3 && h.z < 1e-3 => ColliderBuilder::capsule_x(h.x, r),
            PELVIS | WAIST | CHEST | LEFT_FOOT | RIGHT_FOOT => {
                let h = h.max(V::splat(1e-3));
                ColliderBuilder::round_cuboid(h.x, h.y, h.z, r)
            }
            _ => ColliderBuilder::capsule_y(h.y, r),
        };
        if self.at == V::ZERO { shape } else { shape.translation(self.at) }
    }
}

impl Rig {
    /// How much fat a weapon meets at `at`, in the axes of segment `i`, before it gets to what
    /// the normal body has there, in m. In the trunk most of the fat lies around the bowels.
    /// Under the skin of a belly are 7 mm at a body mass index of 22 and 36 mm at 34
    /// (tomographies, doi 10.1007/s00276-010-0772-8). For the limbs the share is an estimate.
    pub fn padding(&self, i: usize, at: V) -> f32 {
        let grown = self.build.kilos() - sum(&MASS);
        let lean = (self.build.muscle - 1.) * sum(&MASS) * (1. - NORMAL_FAT);
        let soft = grown - lean.max(0.);
        if soft < 0.5 {
            return 0.;
        }
        let normal = solid(i);
        let deep = ((at.abs() - normal.half).max(V::ZERO).length() - normal.round).max(0.);
        deep * (soft / grown) * if i <= CHEST { 0.35 } else { 0.5 }
    }
    /// How far the front of the belly stands out beyond that of the normal body, in m.
    pub fn paunch(&self) -> f32 {
        let front = |s: &Solid| s.half.z + s.round + s.at.z;
        (front(&self.solid[WAIST]) - front(&solid(WAIST))).max(0.)
    }
}

/// Everything beyond each joint, in kg.
fn beyond(m: &[f32; N]) -> [f32; N] {
    let mut all = *m;
    for i in (1..N).rev() {
        all[PARENT[i]] += all[i];
    }
    all
}

/// Weight spread like the normal segment, stretched by `size`. The skin of a round
/// box has no weight for parry, so the grown shape itself cannot tell.
fn weight(i: usize, size: [f32; 3], kilos: f32) -> MassProperties {
    let mut m = solid(i).collider(i).build().shape().mass_properties(1.);
    m.set_mass(kilos, true);
    if size == [1.; 3] {
        return m;
    }
    let t = m.reconstruct_inertia_matrix();
    let turn = V::new(t.x_axis.x, t.y_axis.y, t.z_axis.z);
    // Spread along each axis, from which every moment of inertia follows.
    let far = V::splat(0.5 * turn.element_sum()) - turn;
    let far = far * V::from(size) * V::from(size);
    MassProperties::new(V::ZERO, kilos, V::splat(far.element_sum()) - far)
}

/// Share of the grown part of a fat trunk that its own weight can flatten, the load
/// at which half of that is reached, in N, and how fast it gives, in 1/s.
const GIVES: f32 = 0.6;
const HALFWAY: f32 = 250.;
const FLOWS: f32 = 10.;

impl Rig {
    /// Fat is soft: the side of the belly and chest that the body lies on flattens and
    /// comes back once nothing presses. Only where fat has moved the shape forward.
    pub fn flatten(&mut self, w: &mut PhysicsWorld) {
        for (n, i) in [WAIST, CHEST].into_iter().enumerate() {
            let (size, shift) = (self.build.whole(i), self.build.shift[i]);
            if shift[2] <= 0. {
                continue;
            }
            let full = Solid::grown(i, size, shift);
            let old = solid(i);
            let wide = |s: &Solid| s.half + V::splat(s.round);
            let side = (wide(&full).x - wide(&old).x).max(0.);
            let front = (wide(&full).z + full.at.z - wide(&old).z).max(0.);
            let load = self.load(w, i);
            let down = w.bodies[self.body[i]].rotation().inverse() * -V::Y;
            for (now, (room, toward)) in self.pressed[n].iter_mut().zip([
                (side, down.x),
                (side, -down.x),
                (front, down.z),
            ]) {
                let load = load * toward.max(0.);
                let aim = GIVES * room * load / (load + HALFWAY * self.heft);
                *now += (aim - *now) * (FLOWS * DT);
                if *now < 1e-5 {
                    *now = 0.;
                }
            }
            let [left, right, front] = self.pressed[n];
            let mut soft = full;
            soft.half.x = (soft.half.x - (left + right) * 0.5).max(0.);
            soft.half.z = (soft.half.z - front * 0.5).max(0.);
            soft.at += V::new(right - left, 0., -front) * 0.5;
            if soft == self.solid[i] {
                continue;
            }
            let c = &mut w.colliders[w.bodies[self.body[i]].colliders()[0]];
            c.set_shape(soft.collider(i).build().shared_shape().clone());
            c.set_position_wrt_parent(Pose::from_translation(soft.at));
            // The weight stays where it was.
            let mut m = c.mass_properties();
            m.local_com += self.solid[i].at - soft.at;
            c.set_mass_properties(m);
            self.solid[i] = soft;
        }
    }
    /// Bones of another length. Every segment keeps its direction and its speed, and the
    /// lowest point of the body stays as high as it was.
    fn stretch(&mut self, w: &mut PhysicsWorld, build: &Build) {
        self.frame = build.frame();
        let angles = self.body.map(|h| *w.bodies[h].rotation());
        let low = |pose: &[Pose; N], solid: &dyn Fn(usize) -> Solid| {
            (0..N)
                .map(|i| {
                    let s = solid(i);
                    let down = (pose[i].rotation.inverse() * V::Y).abs();
                    pose[i].transform_point(s.at).y - down.dot(s.half) - s.round
                })
                .fold(f32::MAX, f32::min)
        };
        let old = self.body.map(|h| *w.bodies[h].position());
        let new = pose::assemble(&self.frame, old[0].translation, angles);
        let up = low(&old, &|i| self.solid[i]) - low(&new, &|i| Solid::grown(i, build.whole(i), build.shift[i]));
        for i in 0..N {
            w.bodies[self.body[i]].set_translation(new[i].translation + V::Y * up, true);
            if i > 0 {
                let (a, b) = self.frame.anchors(i);
                let joint = &mut w.impulse_joints.get_mut(self.link[i], true).unwrap().data;
                joint.set_local_anchor1(a).set_local_anchor2(b);
            }
        }
    }
    /// Give the body this build and these loads, now or in the middle of a movement.
    /// Everything keeps its speed. False, and nothing changes, for impossible numbers.
    pub fn rebuild(&mut self, w: &mut PhysicsWorld, build: &Build, loads: &[Load]) -> bool {
        let fits = |l: &Load| {
            l.part < N
                && (0. ..=1000.).contains(&l.kilos)
                && l.at.iter().all(|x| (-2. ..=2.).contains(x))
        };
        if !build.sound() || !loads.iter().all(fits) {
            return false;
        }
        if *build == self.build && *loads == self.loads {
            return true;
        }
        let (now, before) = (beyond(&build.mass), beyond(&MASS));
        self.heft = now[0] / before[0];
        self.heavy = std::array::from_fn(|i| now[i] / before[i]);
        let carried: f32 = loads.iter().map(|l| l.kilos).sum();
        self.burden = (now[0] + carried) / before[0] / build.muscle;
        self.slow = ((self.heavy[LEFT_LEG] + self.heavy[RIGHT_LEG]) * 0.5 / build.muscle).sqrt().clamp(0.7, 1.7);
        // A head further from the neck needs a stronger one, as far as it is also heavier
        // than the rest of the body.
        let lever = (0.149 * build.long[HEAD] + build.center[HEAD][1]) / 0.149;
        self.neck = 1. + (self.heavy[HEAD] / self.heft * lever - 1.).max(0.) * ((lever - 1.) * 4.).clamp(0., 1.);
        if build.frame() != self.frame {
            self.stretch(w, build);
        }
        for i in 0..N {
            let solid = Solid::grown(i, build.whole(i), build.shift[i]);
            let h = self.body[i];
            let c = w.bodies[h].colliders()[0];
            if solid != self.solid[i] {
                self.solid[i] = solid;
                let new = solid.collider(i).build();
                let c = &mut w.colliders[c];
                c.set_shape(new.shared_shape().clone());
                c.set_position_wrt_parent(Pose::from_translation(solid.at));
            }
            let mut m = weight(i, build.whole(i), build.mass[i]);
            m.local_com = V::from(build.center[i]) - solid.at;
            for l in loads.iter().filter(|l| l.part == i && l.kilos > 0.) {
                m += MassProperties::new(V::from(l.at) - solid.at, l.kilos, V::ZERO);
            }
            w.colliders[c].set_mass_properties(m);
            let b = &mut w.bodies[h];
            // Speed belongs to the center of weight, which may have moved.
            let old = b.center_of_mass();
            let (v, spin) = (b.linvel(), b.angvel());
            b.recompute_mass_properties_from_colliders(&w.colliders);
            let new = b.center_of_mass();
            if new != old {
                b.set_linvel(v + spin.cross(new - old), true);
            }
        }
        // A belly gives way to one's own thighs. Stiff, it would keep the body from
        // ever bending far enough to get up.
        for joint in self.belly.drain(..) {
            w.remove_impulse_joint(joint);
        }
        if self.solid[WAIST] != solid(WAIST) {
            self.belly = [LEFT_LEG, RIGHT_LEG].map(|thigh| {
                let mut joint = GenericJoint::new(JointAxesMask::empty());
                joint.set_contacts_enabled(false);
                w.insert_impulse_joint(self.body[WAIST], self.body[thigh], joint)
            }).to_vec();
        }
        // Arms hang beside the belly, not in it.
        let side = |i: usize| self.solid[i].half.x + self.solid[i].round;
        let past = side(WAIST).max(side(PELVIS)) + self.solid[LEFT_FIST].round - 0.216 * build.apart[0];
        self.splay = if past > 0.05 { (past / 0.5).atan().min(1.) } else { 0. };
        (self.build, self.loads) = (build.clone(), loads.to_vec());
        true
    }
}

impl World {
    /// Another body for this character: weight, muscle, balance point and room. Best
    /// before the first step, but it may change at any time.
    /// False, and nothing changes, for numbers no body can have.
    pub fn build(&mut self, id: usize, build: &Build) -> bool {
        let Some(f) = self.characters.get_mut(id) else {
            return false;
        };
        let loads = f.rig.loads.clone();
        let ok = f.rig.rebuild(&mut self.world, build, &loads);
        f.rig.power = f.mind.persona.power * f.rig.build.muscle;
        f.plan.frame = f.rig.frame;
        ok
    }
    /// All that this character carries from now on. An empty list puts everything down.
    pub fn carry(&mut self, id: usize, loads: &[Load]) -> bool {
        let Some(f) = self.characters.get_mut(id) else {
            return false;
        };
        let build = f.rig.build.clone();
        f.rig.rebuild(&mut self.world, &build, loads)
    }
    /// The exact shape of every segment, for drawing and for picking. Read from the shapes
    /// that touch, so it is right for any weight and while a belly is pressed flat. That
    /// may change with every step.
    pub fn shapes(&self, id: usize) -> [Shape; N] {
        std::array::from_fn(|i| {
            let body = &self.world.bodies[self.characters[id].rig.body[i]];
            let c = &self.world.colliders[body.colliders()[0]];
            let (half, radius) = if let Some(s) = c.shape().as_round_cuboid() {
                (s.inner_shape.half_extents, s.border_radius)
            } else if let Some(s) = c.shape().as_capsule() {
                ((s.segment.b - s.segment.a).abs() * 0.5, s.radius)
            } else {
                (V::ZERO, c.shape().as_ball().expect("segments are balls, capsules and round boxes").radius)
            };
            let shift = c.position_wrt_parent().map_or(V::ZERO, |p| p.translation);
            Shape { half: half.to_array(), radius, shift: shift.to_array() }
        })
    }
    /// To draw it: how many times wider, longer and deeper each segment is than on the
    /// normal body, and how far its middle has moved left, up and forward in m.
    pub fn room(&self, id: usize) -> [[f32; 6]; N] {
        let whole = |s: &Solid| s.half + V::splat(s.round);
        std::array::from_fn(|i| {
            let now = &self.characters[id].rig.solid[i];
            let [x, y, z] = (whole(now) / whole(&solid(i))).to_array();
            [x, y, z, now.at.x, now.at.y, now.at.z]
        })
    }
    /// What the body weighs with everything it carries, in kg.
    pub fn kilos(&self, id: usize) -> f32 {
        self.characters[id].rig.mass(&self.world)
    }
}
