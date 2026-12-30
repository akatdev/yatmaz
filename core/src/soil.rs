//! Ground that gives way: snow, mud, sand, a mattress, water. One question answers
//! everything about a place, `Ground::spot`. A soft layer carries by pressure, drags on
//! whatever moves inside it and never pulls a body up or gives back more than it took.
//!
//! Each sunken corner of a segment hangs on motors to the world, set anew every tick
//! from the state of the layer there. The solver integrates them implicitly, so thin
//! hard layers do not shake. Without soft ground none of this exists.
use super::*;
use rapier3d::prelude::*;

/// Share of the layer that no pressure can press flat.
pub const PRESSED: f32 = 0.94;
/// Bands a ground can have.
pub const BANDS: usize = 8;
/// Slowest speed at which the steady part of the drag acts in full, in m/s.
const SLOW: f32 = 0.05;
/// Speed past which being pressed faster hardly makes the layer harder, in m/s.
const QUICK: f32 = 3.;
/// Even packed snow gives a little when a load leaves it, in m.
const SPRINGY: f32 = 0.004;
/// How long pressure has to last to pack the layer, in s. If every tremble did, a heavy
/// body would work itself deeper than its weight.
const PACKING: f32 = 0.15;
const AXES: [JointAxis; 3] = [JointAxis::LinX, JointAxis::LinY, JointAxis::LinZ];

/// What lies on the hard bed. All zero but the grip is bare hard ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Soil {
    /// Thickness of the soft layer in m, 0 is hard.
    pub depth: f32,
    /// Pressure in kPa that presses it to 63% of the way. 0 carries nothing: water.
    pub firm: f32,
    /// Friction, 0.85 is dry.
    pub grip: f32,
    /// Drag on what moves inside: a steady part in kPa and one in kPa per m/s, both on
    /// the area that is under the surface.
    pub hold: f32,
    pub thick: f32,
    /// Share of the depth that comes back when the load goes. 0 snow, 1 a mattress.
    pub rebound: f32,
    /// How much it resists being pressed fast, 1 just stops a standing body from
    /// sinking past its place.
    pub damp: f32,
    /// How hard it sucks at what is pulled out, in kPa.
    pub suction: f32,
    /// Pressure in kPa that a frozen crust carries until it breaks. 0 has none.
    pub crust: f32,
    /// Weight of a cubic metre of it that lifts what is inside, 1000 for water.
    pub lift: f32,
    /// The layer itself moves, along X and Z in m/s.
    pub flow: [f32; 2],
}
impl Soil {
    pub const HARD: Self = Self {
        depth: 0.,
        firm: 0.,
        grip: 0.85,
        hold: 0.,
        thick: 0.,
        rebound: 0.,
        damp: 0.,
        suction: 0.,
        crust: 0.,
        lift: 0.,
        flow: [0.; 2],
    };
    /// Does it bear weight by giving way?
    pub fn bears(&self) -> bool {
        self.depth > 0. && self.firm > 0.
    }
    /// Depth in m that a resting pressure in kPa reaches.
    pub fn sink(&self, pressure: f32) -> f32 {
        if self.bears() {
            PRESSED * self.depth * (1. - (-pressure.max(0.) / self.firm).exp())
        } else {
            0.
        }
    }
    /// The inverse: pressure in kPa at this depth and how fast it grows, in kPa/m.
    fn pressure(&self, sunk: f32) -> (f32, f32) {
        let most = PRESSED * self.depth;
        // The curve has no end. Past this the hard bed is next.
        let u = (sunk / most).clamp(0., 0.985);
        let slope = self.firm / (most * (1. - u));
        (-self.firm * (1. - u).ln() + slope * (sunk - u * most).max(0.), slope)
    }
    /// An unbroken crust: a thin stiff plate.
    fn frozen(&self) -> Self {
        Self { depth: self.depth.min(0.04), firm: self.crust * 1.5, ..*self }
    }
}

/// A stretch of ground across the whole arena, from this distance on until the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub from: f32,
    /// Height of its hard bed, or of the surface where a soft layer bears.
    pub rise: f32,
    pub soil: Soil,
}

/// All there is to know about one place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// Of the untouched surface.
    pub height: f32,
    /// Out of the surface. A ramp leans the pull of gravity instead, see `up`.
    pub normal: [f32; 3],
    /// Against the pull of gravity, in the same frame.
    pub up: [f32; 3],
    pub soil: Soil,
    /// Of the ground itself, in m/s.
    pub velocity: [f32; 3],
}

/// One place where a segment presses on the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Print {
    pub part: usize,
    pub at: [f32; 3],
    /// Straight down, in N.
    pub force: f32,
    /// Area in m2, 0 on hard ground, and depth in m.
    pub area: f32,
    pub sunk: f32,
}

#[derive(Clone, Copy)]
pub(crate) struct Ground {
    pub center: V,
    pub out: V,
    pub bands: [Option<Band>; BANDS],
    pub grip: f32,
}
impl Ground {
    pub fn band(&self, p: V) -> Band {
        let x = (p - self.center).dot(self.out);
        self.bands
            .iter()
            .flatten()
            .rfind(|b| b.from <= x)
            .or(self.bands[0].as_ref())
            .copied()
            .unwrap_or(Band {
                from: 0.,
                rise: 0.,
                soil: Soil { grip: self.grip, ..Soil::HARD },
            })
    }
    pub fn surface(b: &Band) -> f32 {
        b.rise + if b.soil.bears() { 0. } else { b.soil.depth }
    }
    /// Top of the hard ground there.
    pub fn bed(b: &Band) -> f32 {
        b.rise - if b.soil.bears() { b.soil.depth } else { 0. }
    }
}

/// Motors of one joint to the world: goal, speed, stiffness, damping and most force.
#[derive(Clone, Copy, Default)]
struct Pull {
    goal: f32,
    speed: f32,
    spring: f32,
    drag: f32,
    most: f32,
}
impl Pull {
    fn force(&self, at: f32, v: f32) -> f32 {
        (self.spring * (self.goal - at) + self.drag * (self.speed - v)).clamp(-self.most, self.most)
    }
}
#[derive(Clone, Default)]
struct Point {
    joint: Option<ImpulseJointHandle>,
    pulls: [Pull; 3],
    local: V,
    area: f32,
    /// How deep this place was pressed since the corner came in.
    packed: f32,
    /// Where it sticks.
    stick: Option<V>,
    sunk: f32,
    force: f32,
}
/// What the ground does to one body.
#[derive(Clone)]
pub(crate) struct Earth {
    pub ground: Ground,
    root: RigidBodyHandle,
    points: [[Point; 8]; N],
    media: [Point; N],
    broken: [bool; N],
    /// Weight on the soft layer, in N.
    pub load: [f32; N],
    /// Mean depth of the pressed corners.
    pub sunk: [f32; N],
    /// Force of the layer on a segment that moves through it, in N.
    pub drag: [V; N],
    /// Force with which the water lifts each segment, in N, and how much of it is under.
    pub lifted: [f32; N],
    pub under: [f32; N],
    /// Height on which the body rests now.
    pub base: f32,
    /// Depth at which a foot came to rest the last time, and so may again.
    pub expect: f32,
}

/// Corners of a segment, as far down as its round skin goes, with the share of its
/// shadow on the ground that each one carries. A shin has its foot under the end.
fn corners(s: &build::Solid, turn: Q, shin: bool) -> [(V, f32); 8] {
    let up = turn.inverse() * V::Y;
    let r = s.round;
    let line = [s.half.x, s.half.y, s.half.z].iter().filter(|h| **h > 0.).count() < 2;
    let whole = s.half + V::splat(r);
    std::array::from_fn(|n| {
        let sign = V::from_array(std::array::from_fn(|a| {
            if s.half[a] == 0. { 0. } else if n & (1 << a) == 0 { 1. } else { -1. }
        }));
        // The same corner twice.
        if (0..3).any(|a| s.half[a] == 0. && n & (1 << a) != 0) {
            return (V::ZERO, 0.);
        }
        let at = s.at + s.half * sign - up * r;
        let area = if line {
            // Two round ends and the line between them, or a ball.
            let half = s.half.element_sum();
            let slope = up.dot(sign);
            let ends = std::f32::consts::PI * r * r;
            if half == 0. {
                ends
            } else {
                2. * half * r * (1. - slope * slope).max(0.).sqrt() + if shin { 0. } else { ends * (1. - slope) * 0.5 }
            }
        } else {
            let faces = V::new(whole.y * whole.z, whole.x * whole.z, whole.x * whole.y);
            (0..3).map(|a| faces[a] * (-sign[a] * up[a]).max(0.)).sum()
        };
        (at, area)
    })
}
/// Shadow of a segment along the way it goes, in m2. A forearm that sweeps sideways meets
/// far more water than one that slides along itself. Swimming lives on that.
fn broad(s: &build::Solid, way: V) -> f32 {
    let way = way.abs();
    let (h, r) = (s.half, s.round);
    let faces = V::new(h.y * h.z, h.x * h.z, h.x * h.y) * 4.;
    let rim = |a: f32, w: f32| 4. * a * r * (1. - w * w).max(0.).sqrt();
    faces.dot(way) + rim(h.x, way.x) + rim(h.y, way.y) + rim(h.z, way.z) + std::f32::consts::PI * r * r
}
/// Weight of a cubic metre of each segment. The air in the chest keeps the whole body
/// at about 980, just light enough to float.
fn density(i: usize) -> f32 {
    match i {
        CHEST => 800.,
        WAIST => 1000.,
        PELVIS => 1040.,
        HEAD => 1080.,
        _ => 1065.,
    }
}
/// Half the height of a segment as it lies.
fn reach(s: &build::Solid, turn: Q) -> f32 {
    let up = turn.inverse() * V::Y;
    s.half.dot(up.abs()) + s.round
}

impl Earth {
    pub fn new(w: &mut PhysicsWorld, ground: Ground) -> Self {
        Self {
            ground,
            root: w.insert_body(RigidBodyBuilder::fixed()),
            points: Default::default(),
            media: Default::default(),
            broken: [false; N],
            load: [0.; N],
            sunk: [0.; N],
            drag: [V::ZERO; N],
            lifted: [0.; N],
            under: [0.; N],
            base: 0.,
            expect: 0.,
        }
    }
    /// Does this corner of the segment rest on the soft layer?
    pub fn rests(&self, i: usize, corner: usize) -> bool {
        self.points[i][corner].force > 0.
    }
    /// Middle of the pressure under both feet, if a soft layer carries any of it.
    pub fn pressed(&self, w: &PhysicsWorld, rig: &Rig) -> Option<V> {
        let (mut sum, mut at, mut soft) = (0., V::ZERO, 0.);
        for i in [LEFT_FOOT, RIGHT_FOOT] {
            let b = &w.bodies[rig.body[i]];
            for p in self.points[i].iter().filter(|p| p.force > 0.) {
                at += b.position().transform_point(p.local) * p.force;
            }
            let hard = rig.load(w, i) - self.load[i];
            at += b.translation() * hard;
            soft += self.load[i];
            sum += hard + self.load[i];
        }
        (soft > 40. * rig.heft).then(|| flat(at / sum))
    }
    /// Top of the hard ground under a place.
    pub fn bed(&self, p: V) -> f32 {
        Ground::bed(&self.ground.band(p))
    }
    /// Height and slope that a foot at `at` stands on, or would after it has sunk in.
    /// `foot` is the one that asks for the ground under itself.
    pub fn under(&self, w: &PhysicsWorld, at: V, foot: Option<usize>) -> (f32, V) {
        let band = self.ground.band(at);
        if band.soil.bears() {
            let sunk = match foot {
                Some(i) if self.load[i] > 40. => self.sunk[i],
                _ => self.expect.min(PRESSED * band.soil.depth),
            };
            return (band.rise - sunk, V::Y);
        }
        effort::ground(w, at)
    }

    fn set(
        w: &mut PhysicsWorld,
        root: RigidBodyHandle,
        body: RigidBodyHandle,
        p: &mut Point,
        origin: V,
    ) {
        let joint = *p.joint.get_or_insert_with(|| {
            let mut j = GenericJointBuilder::new(JointAxesMask::empty()).contacts_enabled(true);
            for axis in AXES {
                j = j.motor_model(axis, MotorModel::ForceBased).motor_velocity(axis, 0., 0.);
            }
            w.insert_impulse_joint(root, body, j)
        });
        let data = &mut w.impulse_joints.get_mut(joint, true).unwrap().data;
        data.set_local_anchor1(origin);
        data.set_local_anchor2(p.local);
        for ((axis, m), o) in AXES.into_iter().zip(p.pulls).zip(origin.to_array()) {
            data.set_motor(axis, m.goal - o, m.speed, m.spring, m.drag);
            data.set_motor_max_force(axis, m.most);
        }
    }
    fn drop(w: &mut PhysicsWorld, p: &mut Point) {
        if let Some(joint) = p.joint.take() {
            w.remove_impulse_joint(joint);
        }
        *p = Point::default();
    }

    /// Before a step: what the layer will do to every segment inside it.
    pub fn press(&mut self, w: &mut PhysicsWorld, rig: &Rig) {
        self.lifted = [0.; N];
        self.under = [0.; N];
        if !w.bodies[rig.body[0]].is_enabled() {
            return;
        }
        let top = self.ground.bands.iter().flatten().map(Ground::surface).fold(f32::MIN, f32::max);
        for i in 0..N {
            let b = &w.bodies[rig.body[i]];
            let at = *b.position();
            let solid = rig.solid[i];
            let middle = at.transform_point(solid.at);
            let half = reach(&solid, at.rotation);
            let band = self.ground.band(middle);
            if middle.y - half > top {
                if self.points[i].iter().any(|p| p.joint.is_some()) || self.media[i].joint.is_some() {
                    self.points[i].iter_mut().for_each(|p| Self::drop(w, p));
                    Self::drop(w, &mut self.media[i]);
                }
                self.broken[i] = false;
                continue;
            }
            let v_at = |w: &PhysicsWorld, p: V| w.bodies[rig.body[i]].velocity_at_point(p);
            let (mut inside, mut on_crust, mut crust) = (false, 0., 0.);
            for (n, (local, area)) in corners(&solid, at.rotation, matches!(i, 11 | 14)).into_iter().enumerate() {
                let p = &mut self.points[i][n];
                let here = at.transform_point(local);
                let band = self.ground.band(here);
                let sunk = Ground::surface(&band) - here.y;
                if area < 1e-5 || sunk <= 0. || !band.soil.bears() {
                    Self::drop(w, p);
                    continue;
                }
                inside = true;
                let v = v_at(w, here);
                // A round segment first touches with a narrow strip.
                let round = if matches!(i, PELVIS | CHEST | LEFT_FOOT | RIGHT_FOOT) {
                    1.
                } else {
                    let u = 1. - (sunk / solid.round).min(1.);
                    (1. - u * u).sqrt()
                };
                let area = area * round * 1000.;
                let mut soil = band.soil;
                if soil.crust > 0. && !self.broken[i] {
                    soil = soil.frozen();
                    on_crust += soil.pressure(sunk).0 * area;
                    crust += soil.crust * area;
                }
                p.packed += (sunk - p.packed).max(0.) * (DT / PACKING);
                // It gives back only part of the way it was pressed.
                let press = |d: f32| {
                    let (fresh, slope) = soil.pressure(d);
                    let gone = p.packed - (p.packed * soil.rebound).max(SPRINGY);
                    if d >= p.packed || gone <= 0. {
                        return (fresh, slope);
                    }
                    let back = soil.pressure(p.packed).0 / (p.packed - gone);
                    let left = back * (d - gone).max(0.);
                    if left < fresh { (left, if left > 0. { back } else { 0. }) } else { (fresh, slope) }
                };
                let (now, slope) = press(sunk);
                // A corner on its way out must not be held by the spring it leaves.
                let next = press((sunk - v.y * DT).max(0.)).0;
                p.local = local;
                p.area = area / 1000.;
                p.sunk = sunk;
                let force = now * area;
                p.pulls[1] = if force > 0. && next > 0. {
                    let k = slope * area;
                    Pull {
                        goal: here.y + force / k,
                        speed: 0.,
                        spring: k,
                        drag: {
                            // A normal body puts 950 kg on each square metre of sole.
                            let c = 2. * soil.damp * (0.95 * rig.heft * slope).sqrt() * area
                                / (1. + v.y.abs() / QUICK);
                            // On the way up it only takes from what still pushes.
                            if v.y > 0. { c.min(next * area / v.y) } else { c }
                        },
                        most: 1e6,
                    }
                } else if v.y > 0. && soil.suction > 0. && sunk > p.packed * 0.5 {
                    let most = soil.suction * area;
                    Pull { drag: most / v.y.max(SLOW), most, ..Default::default() }
                } else {
                    Pull::default()
                };
                // It sticks where it stands until more than friction pulls at it.
                let grip = soil.grip * force;
                let spring = 4e6 * p.area * rig.heft;
                let flow = V::new(soil.flow[0], 0., soil.flow[1]);
                let mut stick = p.stick.unwrap_or(here) + flow * DT;
                let off = flat(here - stick);
                if spring * off.length() > grip {
                    stick = here - off.normalize_or_zero() * (grip / spring);
                }
                p.stick = Some(stick);
                for a in [0, 2] {
                    p.pulls[a] = Pull {
                        goal: stick[a],
                        speed: flow[a],
                        spring,
                        drag: 3e4 * p.area * rig.heft,
                        most: grip,
                    };
                }
                Self::set(w, self.root, rig.body[i], p, V::new(stick.x, 0., stick.z));
            }
            // It breaks under the whole sole at once.
            self.broken[i] = inside && (self.broken[i] || on_crust > crust);
            let soil = band.soil;
            let part = ((Ground::surface(&band) - middle.y + half) / (2. * half)).clamp(0., 1.);
            if soil.depth <= 0. || part <= 0. {
                Self::drop(w, &mut self.media[i]);
                continue;
            }
            // The middle of what lies under the surface.
            let m = &mut self.media[i];
            let up = at.rotation.inverse() * V::Y;
            m.local = solid.at - solid.half * up.signum() * up.abs() * (1. - part);
            let here = at.transform_point(m.local);
            let (h, r) = (solid.half, solid.round);
            let side = 4. * (h.x * h.y + h.y * h.z + h.x * h.z) / 1.5
                + 2. * r * 2. * h.element_sum() * 0.8
                + std::f32::consts::PI * r * r;
            m.area = side * part;
            let flow = V::new(soil.flow[0], 0., soil.flow[1]);
            let v = v_at(w, here) - flow;
            // Water weighs in with the square of the speed and with what faces it.
            let water = !soil.bears() && soil.lift > 0.;
            if water {
                m.area = broad(&solid, at.rotation.inverse() * v.normalize_or(V::Y)) * part;
            }
            let area = m.area * 1000.;
            let pull = |speed: f32, to: f32| Pull {
                goal: 0.,
                speed: to,
                spring: 0.,
                drag: (soil.hold / speed.max(SLOW) + soil.thick) * area,
                most: (soil.hold + soil.thick * (1.5 * speed + 0.2)) * area,
            };
            let across = pull(flat(v).length(), 0.);
            m.pulls = if water {
                let drag = soil.thick * v.length() * area;
                flow.to_array().map(|speed| Pull { speed, drag, most: drag * (v.length() + 1.), ..Pull::default() })
            } else {
                [
                Pull { speed: flow.x, ..across },
                // What bears already resists the way down.
                if v.y > 0. || !soil.bears() { pull(v.y.abs(), 0.) } else { Pull::default() },
                Pull { speed: flow.z, ..across },
            ]};
            Self::set(w, self.root, rig.body[i], m, V::ZERO);
            if soil.lift > 0. {
                let up = -w.gravity * (rig.build.mass[i] / density(i) * soil.lift * part * DT);
                self.lifted[i] = up.length() / DT;
                self.under[i] = part;
                w.bodies[rig.body[i]].apply_impulse_at_point(up, here, true);
            }
        }
    }

    /// After a step: what the layer has done, as the body feels it.
    pub fn settle(&mut self, w: &PhysicsWorld, rig: &Rig) {
        let force = |b: &RigidBody, p: &Point| {
            let at = b.position().transform_point(p.local);
            let v = b.velocity_at_point(at);
            V::from_array(std::array::from_fn(|a| p.pulls[a].force(at[a], v[a])))
        };
        for i in 0..N {
            let b = &w.bodies[rig.body[i]];
            let (mut load, mut sunk, mut area) = (0., 0., 0.);
            let mut drag = V::ZERO;
            for p in self.points[i].iter_mut().filter(|p| p.joint.is_some()) {
                let f = force(b, p).y;
                p.force = f.max(0.);
                load += p.force;
                drag.y += f.min(0.);
                sunk += p.sunk * p.area;
                area += p.area;
            }
            if self.media[i].joint.is_some() {
                drag += force(b, &self.media[i]);
            }
            self.load[i] = load;
            self.sunk[i] = if area > 0. { sunk / area } else { 0. };
            self.drag[i] = drag;
        }
        let (mut on, mut low) = (0., 0.);
        for i in 0..N {
            let load = rig.load(w, i);
            if load > 1. {
                let at = w.bodies[rig.body[i]].position();
                let s = &rig.solid[i];
                on += load;
                low += load * (at.transform_point(s.at).y - reach(s, at.rotation));
            }
        }
        if on > 50. * rig.heft {
            self.base += (low / on - self.base) * (DT / 0.15);
        }
        for i in [LEFT_FOOT, RIGHT_FOOT] {
            if self.load[i] > 250. * rig.heft {
                self.expect += (self.sunk[i] - self.expect) * (DT / 0.1);
            }
        }
    }
}

impl Earth {
    /// Height of the water over the lowest bed under it, if there is water.
    pub fn water(&self, p: V) -> Option<f32> {
        let band = self.ground.band(p);
        (!band.soil.bears() && band.soil.lift > 0.).then(|| Ground::surface(&band))
    }
}

impl World {
    /// Everything about the ground at one place. Loose stones and bumps count too.
    pub fn spot(&self, x: f32, z: f32) -> Spot {
        let at = V::new(x, 2.5, z);
        let ground = self.ground.unwrap_or(Ground {
            center: V::ZERO,
            out: V::X,
            bands: [None; BANDS],
            grip: 0.85,
        });
        let band = ground.band(at);
        let mut spot = Spot {
            height: Ground::surface(&band),
            normal: V::Y.to_array(),
            up: (-self.down).normalize_or(V::Y).to_array(),
            soil: band.soil,
            velocity: [band.soil.flow[0], 0., band.soil.flow[1]],
        };
        let own = |_: ColliderHandle, c: &Collider| c.user_data == 0;
        let ray = Ray::new(at, -V::Y);
        let filter = QueryFilter::new().predicate(&own);
        if let Some((c, hit)) = self.world.cast_ray_and_get_normal(&ray, 6., false, filter)
            && let above = at.y - hit.time_of_impact - spot.height
            // Something hard sticks out of the layer, or the bands do not know about it.
            && (above > 1e-3 || above > -0.1 && spot.soil.depth == 0. && ground.bands[0].is_none())
        {
            let high = at.y - hit.time_of_impact;
            let c = &self.world.colliders[c];
            spot.height = if high.abs() < 1e-3 { 0. } else { high };
            spot.normal = hit.normal.to_array();
            spot.soil = Soil { grip: c.friction(), ..Soil::HARD };
            spot.velocity = c.parent().map_or([0.; 3], |b| {
                self.world.bodies[b].velocity_at_point(at.with_y(high)).to_array()
            });
        }
        spot
    }
    /// Where a body presses on the ground now and how hard, for tracks, wear or sound.
    pub fn prints(&self, id: usize) -> Vec<Print> {
        let rig = &self.characters[id].rig;
        let mut out = vec![];
        for i in 0..N {
            let b = &self.world.bodies[rig.body[i]];
            let mut soft = 0.;
            for p in rig.earth.iter().flat_map(|e| &e.points[i]).filter(|p| p.force > 0.) {
                soft += p.force;
                out.push(Print {
                    part: i,
                    at: b.position().transform_point(p.local).to_array(),
                    force: p.force,
                    area: p.area,
                    sunk: p.sunk,
                });
            }
            let hard = rig.load(&self.world, i) - soft;
            if hard > 1. {
                let low = b.translation() - V::Y * reach(&rig.solid[i], *b.rotation());
                out.push(Print { part: i, at: low.to_array(), force: hard, area: 0., sunk: 0. });
            }
        }
        out
    }
}

/// Numbers that each foot feels, see `World::footing`.
pub const FOOTING: usize = 8;
/// Boots shuffle a little on dry ground too, in m/s. Only what is faster counts.
const SHUFFLE: f32 = 0.15;

/// What the soles and the legs feel of the ground, in the frame `yaw` of the body.
pub(crate) fn footing(w: &PhysicsWorld, rig: &Rig, yaw: Q) -> [[f32; FOOTING]; 2] {
    let mut out = [[0.; FOOTING]; 2];
    if !rig.uneven {
        return out;
    }
    let up = (-w.gravity).normalize_or(V::Y);
    let weight = rig.mass(w) * 9.81;
    for (k, foot) in [LEFT_FOOT, RIGHT_FOOT].into_iter().enumerate() {
        let b = &w.bodies[rig.body[foot]];
        let own = |v: V| yaw.inverse() * v;
        let mut full = [0.; FOOTING];
        if rig.load(w, foot) > 0.05 * weight {
            // Which way the ground under this sole pushes, and how it moves itself.
            let soft = rig.earth.as_ref().map_or(0., |e| e.load[foot]);
            // In a soft layer the boot lies as the hole does, unless it stands on its
            // tip or its back.
            let boot = *b.rotation() * V::Y;
            let mut normal = if boot.dot(up) > 0.7 { boot * soft } else { up * soft };
            let mut under = V::ZERO;
            let c = b.colliders()[0];
            for pair in w.narrow_phase.contact_pairs_with(c) {
                let first = pair.collider1 == c;
                let other = &w.colliders[if first { pair.collider2 } else { pair.collider1 }];
                if other.user_data != 0 {
                    continue;
                }
                normal += pair.total_impulse() * (if first { -1. } else { 1. } / DT);
                if let Some(h) = other.parent() {
                    under = w.bodies[h].velocity_at_point(b.translation());
                }
            }
            let normal = own(normal.normalize_or(up) - up);
            let sole = b.position().transform_point(-V::Y * 0.056);
            let slip = flat(own(b.velocity_at_point(sole) - under));
            let slip = slip.normalize_or_zero() * (slip.length() - SHUFFLE).max(0.);
            full[0] = slip.z * 0.5;
            full[1] = slip.x * 0.5;
            full[2] = normal.z * 2.;
            full[3] = normal.x * 2.;
        }
        if let Some(e) = &rig.earth {
            let drag = own((foot - 2..=foot).map(|i| e.drag[i]).sum::<V>()) * (3. / weight);
            full[4] = e.sunk[foot] * 2.;
            full[5] = drag.z;
            full[6] = drag.x;
            full[7] = -drag.y;
        }
        out[k] = full.map(|x| x.clamp(-1., 1.));
    }
    out
}
impl World {
    /// What each foot feels of the ground, left then right and never mirrored:
    /// 0 slip ahead, 1 slip to the left (1 is 2 m/s), 2 slope of the footing ahead, 3 to
    /// the left (1 is 30 degrees, positive falls away), 4 depth (1 is 0.5 m), 5 drag on
    /// the leg ahead, 6 to the left, 7 downward (1 is a third of the weight).
    /// Exactly zero on the plain hard floor. What the ground does as a whole, tilt and
    /// acceleration, is in the pull of gravity already.
    pub fn footing(&self, id: usize) -> [[f32; FOOTING]; 2] {
        let rig = &self.characters[id].rig;
        let chest = *self.world.bodies[rig.body[CHEST]].rotation();
        let (up, face) = (chest * V::Y, chest * V::Z);
        let ahead = (flat(up) * -face.y + flat(face) * up.y).normalize_or(V::Z);
        footing(&self.world, rig, Q::from_rotation_y(ahead.x.atan2(ahead.z)))
    }
}
