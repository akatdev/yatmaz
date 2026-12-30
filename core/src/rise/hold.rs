//! Getting up with a hand on something: a wall, a crate, a car, a rail. The hand goes
//! to the nearest good place on what the body knows about, and only what it really
//! touches there pushes back, through the same `effort::share` as the floor. A surface
//! can be pushed and leaned on, never pulled. Only a rail can be, as far as the fingers
//! hold. A thing is any collider, so it may one day be another body.
use super::*;
use rapier3d::prelude::{ColliderHandle, ImpulseJointHandle, SphericalJointBuilder};

/// Something a hand can hold on to.
#[derive(Clone, Copy)]
pub(crate) struct Thing {
    pub collider: ColliderHandle,
    /// Thin enough for the fingers to close around it.
    pub round: bool,
}
#[derive(Clone, Copy)]
pub(crate) struct Hand {
    thing: usize,
    /// Place and way out of the surface, in the world.
    pub at: V,
    pub normal: V,
    /// Seconds on its way, and since it last touched.
    time: f32,
    pub touch: bool,
    lost: f32,
    pub joint: Option<ImpulseJointHandle>,
    /// Force on the hand, in N.
    force: V,
}
#[derive(Clone, Default)]
pub(crate) struct Holds {
    pub hands: [Option<Hand>; 2],
    /// Seconds until a hand that found nothing tries again.
    wait: [f32; 2],
}

/// Middle of the fist above the surface it presses on.
const FIST: f32 = 0.091;
/// Longest stretch of the arm, from the shoulder to the middle of the fist.
const ARM: f32 = 0.62;
/// Friction of a palm that presses.
const PALM: f32 = 0.7;

/// Force in N that the second body of a joint gets from the first.
fn pull(w: &PhysicsWorld, joint: ImpulseJointHandle) -> V {
    w.impulse_joints.get(joint).map_or(V::ZERO, |j| {
        *w.bodies[j.body1()].rotation() * crate::balance::joint_force(w, j)
    })
}

impl Holds {
    /// The hand carries, or is there to carry.
    pub fn on(&self, k: usize) -> bool {
        self.hands[k].is_some_and(|h| h.touch)
    }
    pub fn any(&self) -> bool {
        self.on(0) || self.on(1)
    }
    pub fn drop(&mut self, w: &mut PhysicsWorld, k: usize) {
        if let Some(joint) = self.hands[k].take().and_then(|h| h.joint) {
            w.remove_impulse_joint(joint);
        }
    }
    pub fn joints(&self) -> impl Iterator<Item = ImpulseJointHandle> {
        self.hands.into_iter().flatten().filter_map(|h| h.joint)
    }

    /// Best place for hand `k` on one thing: on top if the arm gets there, otherwise
    /// against the side. Lower is better.
    fn place(s: &Sense, w: &PhysicsWorld, thing: &Thing, k: usize, floor: f32) -> Option<(f32, V, V)> {
        let from = s.shoulders[k];
        let c = &w.colliders[thing.collider];
        let out = s.yaw * V::X * if k == 0 { 1. } else { -1. };
        let want = from + s.ahead * 0.25 + out * 0.1 + V::Y * 0.1;
        let mut best: Option<(f32, V, V)> = None;
        for up in [0., 0.25, 0.5] {
            // Higher and a little further in the same search finds the top of a box.
            let near = c.shape().project_point(c.position(), want, false).point;
            let over = flat(near - want).normalize_or_zero() * (0.12 * f32::from(up > 0.));
            let ask = flat(near).lerp(flat(want), if up > 0. { 0. } else { 1. }) + V::Y * (want.y + up) + over;
            let hit = c.shape().project_point(c.position(), ask, false);
            let normal = (ask - hit.point).normalize_or_zero() * if hit.is_inside { -1. } else { 1. };
            if normal == V::ZERO {
                continue;
            }
            let round = thing.round;
            let fist = hit.point + if round { V::ZERO } else { normal * FIST };
            let d = fist - from;
            let top = normal.y > 0.8 && !round;
            let flat_side = normal.y.abs() < 0.3;
            let reach = d.length();
            // Not low where the floor is as good, not behind the back or across the chest.
            if !(top || flat_side || round)
                || reach > ARM
                || fist.y < floor + 0.5
                || d.dot(out) < -0.2
                || d.dot(s.ahead) < -0.25
                || d.y > 0.45
            {
                continue;
            }
            let cost = (fist - want).length() - if top { 0.25 } else if round { 0.2 } else { 0. };
            if best.is_none_or(|b| cost < b.0) {
                best = Some((cost, hit.point, if round { V::ZERO } else { normal }));
            }
        }
        best
    }

    /// The nearest good place among all things: cost, thing, place and way out of it.
    fn best(s: &Sense, w: &PhysicsWorld, rig: &Rig, things: &[Thing], k: usize) -> Option<(f32, usize, V, V)> {
        let floor = rig.base();
        let all = things.iter().enumerate();
        all.filter_map(|(n, t)| Self::place(s, w, t, k, floor).map(|(cost, at, normal)| (cost, n, at, normal)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// What each hand feels, left and right: the place it holds or could hold from the
    /// shoulder in arm lengths, the way out of that surface (zero around a rail), both
    /// left, up and forward of the chest, then 1 while it holds and the load on it.
    /// All zero with nothing in reach.
    pub(super) fn sense(&self, s: &Sense, w: &PhysicsWorld, rig: &Rig, things: &[Thing]) -> [[f32; 8]; 2] {
        [0, 1].map(|k| {
            let held = self.hands[k].filter(|h| h.touch);
            let place = held.map(|h| (h.at, h.normal)).or_else(|| Self::best(s, w, rig, things, k).map(|b| (b.2, b.3)));
            let Some((at, normal)) = place else { return [0.; 8] };
            let local = s.chest.inverse();
            let (d, n) = (local * (at - s.shoulders[k]) / ARM, local * normal);
            let load = held.map_or(0., |h| h.force.length() / (300. * rig.heft));
            [d.x, d.y, d.z, n.x, n.y, n.z, f32::from(held.is_some()), load].map(|x| x.clamp(-1., 1.))
        })
    }

    /// One tick. `go` says which hands should take hold, `open` which should let go.
    pub(super) fn update(&mut self, s: &Sense, w: &mut PhysicsWorld, rig: &Rig, things: &[Thing], go: [bool; 2], open: [bool; 2]) {
        for k in 0..2 {
            self.wait[k] -= DT;
            let fist = rig.body[ARMS[k] + 2];
            if open[k] {
                self.drop(w, k);
            }
            if self.hands[k].is_none() && go[k] && self.wait[k] <= 0. {
                self.hands[k] = Self::best(s, w, rig, things, k).map(|(_, thing, at, normal)| Hand {
                    thing,
                    at,
                    normal,
                    time: 0.,
                    touch: false,
                    lost: 0.,
                    joint: None,
                    force: V::ZERO,
                });
            }
            let Some(mut h) = self.hands[k] else {
                continue;
            };
            h.time += DT;
            let p = w.bodies[fist].translation();
            if let Some(joint) = h.joint {
                h.touch = true;
                // What the hand really gets from there, over a tenth of a second.
                let f = pull(w, joint);
                h.force += (f - h.force) * (DT / 0.1);
                let slips = if h.normal == V::ZERO {
                    h.force.length() > balance::FINGERS * rig.power
                } else {
                    // A palm only pushes, and it slides beyond its friction.
                    let press = h.force.dot(h.normal);
                    let side = (h.force - h.normal * press).length();
                    let spare = 30. * rig.power;
                    press < -spare || side > PALM * press.max(0.) + spare
                };
                if slips && h.time > 0.1 {
                    tune::trace!("    SLID hand {k} {:.0?} way {:.1?} for {:.1}", h.force.to_array(), h.normal.to_array(), h.time);
                    self.drop(w, k);
                    self.wait[k] = 0.4;
                    continue;
                }
            } else if (p - h.normal * FIST).distance(h.at) < if h.normal == V::ZERO { 0.125 } else { 0.05 }
                && w.bodies[fist].linvel().length() < 2.5
            {
                let place = &w.colliders[things[h.thing].collider];
                let body = place.parent().unwrap();
                // Where the skin is now, on the surface.
                let slid = p - h.at;
                h.at += slid - h.normal * slid.dot(h.normal);
                if h.normal == V::ZERO {
                    h.at = place.shape().project_point(place.position(), p, true).point;
                }
                let hand = h.at + h.normal * FIST;
                let joint = SphericalJointBuilder::new()
                    .local_anchor1(w.bodies[body].position().inverse_transform_point(hand))
                    .local_anchor2(w.bodies[fist].position().inverse_transform_point(if h.normal == V::ZERO { h.at } else { p }))
                    .contacts_enabled(false);
                h.joint = Some(w.insert_impulse_joint(body, fist, joint));
                h.touch = true;
                h.time = 0.;
            }
            h.lost += if h.touch { 0. } else { DT };
            let far = (h.at - s.shoulders[k]).length() > ARM + 0.14;
            // Off the edge of a box, or past the end of a wall.
            let edge = h.normal != V::ZERO && {
                let c = &w.colliders[things[h.thing].collider];
                c.shape().project_point(c.position(), h.at, true).point.distance(h.at) > 0.03
            };
            self.hands[k] = Some(h);
            if far || edge || h.lost > 1.2 {
                tune::trace!("    DROP hand {k} far {far} edge {edge} lost {:.1} for {:.1}", h.lost, h.time);
                self.drop(w, k);
                self.wait[k] = 0.4;
            }
        }
    }

    /// Arm angles that bring the hand there and then push the shoulder up from it.
    pub(super) fn arms(&self, s: &Sense, goal: &mut [V; N]) {
        for (k, arm) in ARMS.into_iter().enumerate() {
            let Some(h) = self.hands[k] else { continue };
            let fist = s.fists[k];
            let mut to = h.at + h.normal * (FIST - 0.015);
            if !h.touch && h.normal.y > 0.8 {
                // Over the edge first and then down.
                let off = flat(h.at - fist).length();
                to.y += 0.12 * smooth((off - 0.04) / 0.12);
            }
            // Once there it pushes the shoulder up.
            let lift = if h.touch { 0.12 } else { 0. };
            let d = s.chest.inverse() * (to - s.shoulders[k] - V::Y * lift);
            [goal[arm], goal[arm + 1]] = arm_ik(d, &s.frame);
        }
    }

    pub(super) fn contacts(&self, s: &Sense, rig: &Rig) -> impl Iterator<Item = Contact> {
        let (fists, power) = (s.fists, rig.power);
        self.hands.into_iter().enumerate().filter_map(move |(k, h)| {
            let h = h.filter(|h| h.touch)?;
            Some(Contact {
                part: ARMS[k] + 2,
                at: fists[k] - h.normal * FIST,
                cost: 1.5,
                most: 300. * power,
                grip: PALM * 0.85,
                normal: h.normal,
            })
        })
    }
}

impl Rise {
    /// Which hands take hold or let go now. The body's own rule is `own`: a hand looks for
    /// help only after a try has failed, and only when the feet carry without it. `lean`
    /// moves that wish, so that a learned policy can ask for a hold or refuse one.
    pub(super) fn take_hold(&mut self, s: &mut Sense, w: &mut PhysicsWorld, rig: &Rig, things: &[Thing], own: bool) {
        let feet = s.load[LEFT_FOOT] + s.load[RIGHT_FOOT];
        let ready = own && (self.retry || self.seeks) && matches!(self.stage, Stage::Squat | Stage::Lunge) && feet > 0.8;
        // Far enough apart that a wish near one of them does not open and close the hand.
        let go = self.lean.map(|x| x + if ready { 0.5 } else { -0.5 } > 0.3);
        let open = self.lean.map(|x| x < -0.3);
        self.holds.update(s, w, rig, things, go, open);
        for k in 0..2 {
            // What it presses on up there is not the floor.
            if self.holds.hands[k].is_some() {
                s.load[ARMS[k] + 2] = 0.;
                self.planted[k] = None;
            }
        }
    }
}

/// What the lab can put beside a body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Prop {
    Wall,
    Crate,
    Car,
}
impl Prop {
    pub const ALL: [Self; 3] = [Self::Wall, Self::Crate, Self::Car];
    /// Boxes it is made of: middle and half size, along the near face, up and away from it.
    pub fn boxes(self) -> &'static [[[f32; 3]; 2]] {
        match self {
            Self::Wall => &[[[0., 1.2, 0.1], [1.6, 1.2, 0.1]]],
            Self::Crate => &[[[0., 0.35, 0.35], [0.5, 0.35, 0.35]]],
            // Body with the bonnet, and the cabin.
            Self::Car => &[[[0., 0.55, 0.85], [2.05, 0.35, 0.85]], [[-0.35, 1.15, 0.85], [1.05, 0.27, 0.68]]],
        }
    }
}

impl World {
    /// A fixed thing whose near face is `gap` metres from this character toward `angle` in
    /// degrees, counted as in the lab's pushes. With `grabs` the untethered ones know
    /// that they can hold on to it while they get up. Returns the middle of the near
    /// face on the floor and the way into it.
    pub fn prop_beside(&mut self, id: usize, prop: Prop, angle: f32, gap: f32, grabs: bool) -> [[f32; 3]; 2] {
        let (z, x) = angle.to_radians().sin_cos();
        let into = V::new(x, 0., z);
        let at = flat(V::from(self.snapshot(id).center)) + into * gap;
        self.prop(prop, at.to_array(), into.to_array(), grabs);
        [at.to_array(), into.to_array()]
    }
    pub fn prop(&mut self, prop: Prop, at: [f32; 3], into: [f32; 3], grabs: bool) {
        use rapier3d::prelude::{ColliderBuilder, RigidBodyBuilder};
        let (at, into) = (V::from(at), V::from(into));
        let pose = Pose::from_parts(at, Q::from_rotation_y(into.x.atan2(into.z)));
        let body = self.world.insert_body(RigidBodyBuilder::fixed().pose(pose));
        for [middle, half] in prop.boxes() {
            let shape = ColliderBuilder::cuboid(half[0], half[1], half[2])
                .translation(V::from(*middle))
                .friction(0.8);
            let collider = self.world.insert_collider(shape, Some(body));
            for f in self.characters.iter_mut().filter(|_| grabs) {
                f.things.push(Thing { collider, round: false });
            }
        }
    }
    /// Force in N with which each hand presses on the things it knows, left and right.
    pub fn leans(&self, id: usize) -> [f32; 2] {
        let (w, f) = (&self.world, &self.characters[id]);
        ARMS.map(|arm| {
            let fist = w.bodies[f.rig.body[arm + 2]].colliders()[0];
            let on = w.narrow_phase.contact_pairs_with(fist).filter(|p| {
                f.things.iter().any(|t| t.collider == p.collider1 || t.collider == p.collider2)
            });
            on.map(|p| p.total_impulse().length()).sum::<f32>() / DT
        })
    }
    /// What the hands feel of the things around, left and right, see `Holds::sense`.
    pub fn feels(&self, id: usize) -> [[f32; 8]; 2] {
        let f = &self.characters[id];
        let s = Sense::new(&self.world, &f.rig);
        let none = Holds::default();
        f.rise.as_ref().map_or(&none, |r| &r.holds).sense(&s, &self.world, &f.rig, &f.things)
    }
    /// Lab and learned policies: wish of each hand to hold while the body gets up, from
    /// -1, let go, to 1, take hold. At 0 the body's own rule decides.
    pub fn wishes(&mut self, id: usize, wish: [f32; 2]) {
        if let Some(r) = self.characters.get_mut(id).and_then(|f| f.rise.as_mut()) {
            r.lean = wish.map(|x| x.clamp(-1., 1.));
        }
    }
    /// Off by default, it does not get the body up more often yet: after a failed try the
    /// hands look for a known thing by themselves.
    pub fn helps_itself(&mut self, id: usize, on: bool) {
        if let Some(f) = self.characters.get_mut(id) {
            f.reaches = on;
        }
    }
    /// With `helps_itself`: the hands look for a known thing from the first try on.
    pub fn seeks_support(&mut self, id: usize, on: bool) {
        if let Some(f) = self.characters.get_mut(id) {
            f.seeks = on;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rapier3d::prelude::{ColliderBuilder, RigidBodyBuilder};

    /// A fallen body with a thing beside it, the moment it starts to get up.
    fn lying(known: bool, bearing: f32) -> World {
        let mut g = World::new();
        g.relax(1);
        g.alone(1);
        for _ in 0..HZ {
            g.step();
        }
        g.untether(1);
        for _ in 0..HZ {
            g.step();
        }
        g.perturb(1, CHEST, [0., 0.075, 0.075], [150., 0., 0.]);
        while g.snapshot(1).state != State::Rising {
            g.step();
        }
        g.prop_beside(1, Prop::Crate, bearing, 0.55, known);
        g
    }
    #[test]
    fn a_joint_reads_as_the_force_on_the_hand() {
        let mut g = World::new();
        let turn = Q::from_rotation_y(0.7) * Q::from_rotation_x(0.4);
        let wall = g.world.insert_body(RigidBodyBuilder::fixed().pose(Pose::from_parts(V::Y * 5., turn)));
        let ball = g.world.insert_body(RigidBodyBuilder::dynamic().translation(V::Y * 5.));
        g.world.insert_collider(ColliderBuilder::ball(0.1).mass(2.), Some(ball));
        let joint = g.world.insert_impulse_joint(wall, ball, SphericalJointBuilder::new());
        for _ in 0..HZ {
            g.step();
        }
        let f = pull(&g.world, joint);
        assert!((f - V::Y * 2. * 9.81).length() < 0.5, "{f}");
    }
    #[test]
    fn a_known_thing_changes_nothing_until_a_hand_wants_it() {
        let (mut a, mut b) = (lying(false, 90.), lying(true, 90.));
        assert_eq!(a.feels(1), [[0.; 8]; 2]);
        let mut felt = false;
        for _ in 0..8 * HZ {
            a.step();
            b.step();
            b.wishes(1, [0.; 2]);
            felt |= b.feels(1) != [[0.; 8]; 2];
            assert!(!b.holding(1));
            for (p, q) in a.snapshot(1).parts.iter().zip(&b.snapshot(1).parts) {
                assert_eq!((p.position, p.rotation), (q.position, q.rotation));
            }
        }
        assert!(felt);
        // Nothing around: a wish is as good as none.
        let (mut a, mut b) = (lying(false, 90.), lying(false, 90.));
        for _ in 0..4 * HZ {
            b.wishes(1, [1., -1.]);
            a.step();
            b.step();
        }
        assert_eq!(a.snapshot(1).parts.map(|p| p.position), b.snapshot(1).parts.map(|p| p.position));
    }
    #[test]
    fn a_wish_takes_hold_and_a_limp_hand_lets_go() {
        let mut held = 0;
        for bearing in [0., 90., 180., 270.] {
            let mut g = lying(true, bearing);
            for _ in 0..6 * HZ {
                g.wishes(1, [1.; 2]);
                g.step();
                if !g.holding(1) || g.snapshot(1).state != State::Rising {
                    continue;
                }
                let joints = g.world.impulse_joints.len();
                let feel = g.feels(1);
                assert!(feel.iter().any(|f| f[6] == 1.), "{feel:?}");
                held += 1;
                // Open on a wish.
                let mut open = g.branch();
                open.wishes(1, [-1.; 2]);
                open.step();
                assert!(!open.holding(1) && open.world.impulse_joints.len() < joints);
                // And when it passes out.
                g.incapacitate(1, false);
                (0..3).for_each(|_| g.step());
                assert!(!g.holding(1) && g.world.impulse_joints.len() < joints);
                break;
            }
        }
        assert!(held > 0, "no hand ever took hold");
    }
}
