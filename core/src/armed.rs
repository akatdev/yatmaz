//! Weapons in the hand. A weapon is a body of its own weight that the hand closes around, and
//! everything else follows from that. The arms are asked for a posture that brings the sights
//! or the blade where they should be, and the eyes correct what is missing. A bullet leaves
//! along the barrel as it really lies at that moment and pushes the gun back as hard as it and
//! its powder go forward: that turns the gun up in the hand, folds the arms and rocks the body.
//! A club is as fast as the muscles have made it, and strikes that hard.
//! What it does to whoever is hit is up to `World::strike`.
//! Without a weapon in the hand nothing here changes anything.
use super::*;
use pose::smooth;
use rapier3d::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};
use tune::knob;
use wound::{Harm, Weapon};

/// Marks the shapes of weapons. They are neither ground nor part of anybody.
pub(crate) const MARK: usize = 1 << 30;
/// How far a bullet is followed, in m.
const RANGE: f32 = 200.;
/// Speed in m/s at which a club or a blade strikes as hard as `Weapon::named` says.
const ORDINARY: f32 = 14.;

/// How a weapon is made and held. Its own axes: the hand is at the origin, the barrel or the
/// blade goes along Z, the sights or the back of the blade are along Y.
#[derive(Clone, Copy, Debug)]
struct Make {
    name: &'static str,
    kilos: f32,
    /// Half sizes and middle of its weight, in m.
    half: V,
    middle: V,
    /// Muzzle or point.
    end: V,
    way: Way,
    /// N s that push a gun back, bullet and powder together.
    kick: f32,
    /// Seconds before the next shot or the next swing.
    rest: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Pistol,
    /// Against the shoulder. Where its butt is and where the other hand holds it.
    Rifle { butt: V, fore: V },
    /// One hand. Which part of it strikes, from and to in m from the hand.
    Swung([f32; 2]),
}
/// The kick is the momentum of the bullet as in `Weapon::named` and that of the powder gas by
/// the formula of SAAMI: its weight at 1.5 times the speed of the bullet for pistols and
/// shotguns, 1.75 for rifles. For a 9 mm Glock that is the 3.5 N s given for it. Weights are
/// those of ordinary loaded guns.
fn make(name: &str) -> Option<Make> {
    let pistol = |name, kilos, long: f32, kick, rest| Make {
        name,
        kilos,
        half: V::new(0.014, 0.05, long * 0.5),
        middle: V::new(0., 0.03, long * 0.5 - 0.05),
        end: V::new(0., 0.06, long - 0.05),
        way: Way::Pistol,
        kick,
        rest,
    };
    let rifle = |name, kilos, long: f32, kick, rest| Make {
        name,
        kilos,
        half: V::new(0.02, 0.035, long * 0.5 + 0.17),
        middle: V::new(0., 0.03, 0.14),
        end: V::new(0., 0.05, long),
        way: Way::Rifle { butt: V::new(0., 0.01, -0.34), fore: V::new(0., 0.0, 0.27) },
        kick,
        rest,
    };
    let swung = |name, kilos, long: f32, middle: f32, thick: V, rest| Make {
        name,
        kilos,
        half: thick.with_z(long * 0.5),
        middle: V::Z * middle,
        end: V::Z * (long - 0.1),
        way: Way::Swung([0.25, long - 0.1]),
        kick: 0.,
        rest,
    };
    Some(match name {
        ".22" => pistol(".22", 1., 0.24, 0.9, 0.35),
        "9mm" => pistol("9mm", 0.85, 0.2, 3.5, 0.35),
        ".45" => pistol(".45", 1.3, 0.22, 4.1, 0.4),
        ".44" => pistol(".44", 1.5, 0.3, 8.5, 0.8),
        "5.56" => rifle("5.56", 3.6, 0.55, 6.4, 0.3),
        ".308" => rifle(".308", 5., 0.72, 12.1, 1.5),
        "12" => rifle("12", 3.4, 0.62, 13.3, 0.9),
        "club" => swung("club", 0.9, 0.82, 0.36, V::new(0.03, 0.03, 0.), 0.5),
        "sword" => swung("sword", 1.1, 0.95, 0.22, V::new(0.006, 0.025, 0.), 0.5),
        _ => return None,
    })
}

/// What a weapon is pointed at, `World::aim`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Aim {
    Point([f32; 3]),
    /// Somebody, and which part of them.
    Body(usize, usize),
}
/// The last shot or stroke of somebody, `World::wielded`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub tick: u32,
    /// Muzzle, or where the blade met the skin, and which way it went.
    pub from: [f32; 3],
    pub direction: [f32; 3],
    /// Where the bullet ended.
    pub to: [f32; 3],
    /// Of the bullet when it leaves or of the club as it strikes, next to the ordinary one.
    pub force: f32,
    pub hit: Option<(usize, Harm)>,
}
/// A weapon as it is now, for the game to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wielded {
    pub name: &'static str,
    /// Of the grip, with the barrel or blade along Z and the sights along Y.
    pub position: [f32; 3],
    pub rotation: [f32; 4],
    /// Still in the hand, or lying where it fell.
    pub held: bool,
    /// How far the barrel points past what it is aimed at, in radians.
    pub off: Option<f32>,
    /// Shots or strokes so far.
    pub count: u32,
    pub last: Option<Stroke>,
}

#[derive(Clone)]
struct Swing {
    time: f32,
    met: bool,
    /// Where the part that strikes was a tick ago, near end and far end.
    was: Option<[V; 2]>,
}
#[derive(Clone)]
pub(crate) struct Arms {
    make: Make,
    pub body: RigidBodyHandle,
    grip: ImpulseJointHandle,
    /// The other hand and the shoulder, once they are where they belong.
    fore: Option<ImpulseJointHandle>,
    butt: Option<ImpulseJointHandle>,
    pub held: bool,
    pub aim: Option<Aim>,
    /// Where that is right now.
    pub mark: Option<V>,
    /// What the eyes have corrected so far: a turn in the world and a place.
    fix: V,
    lift: V,
    /// What they see missing right now.
    seen: V,
    off: Option<f32>,
    /// Angles asked of each joint, once there are any, and how far the trunk and the head turn.
    goal: [Option<V>; N],
    twist: [V; 4],
    /// Seconds since the trigger was asked for, and until it may be again.
    trigger: Option<f32>,
    wait: f32,
    swing: Option<Swing>,
    count: u32,
    last: Option<Stroke>,
}

impl Arms {
    /// Its weight belongs to the body as long as the hand holds it.
    pub fn carried(&self) -> Option<RigidBodyHandle> {
        self.held.then_some(self.body)
    }
    pub fn goal(&self, i: usize) -> Option<V> {
        self.goal[i].filter(|_| self.held)
    }
    pub fn twist(&self, i: usize) -> V {
        if self.held { self.twist[i] } else { V::ZERO }
    }
    /// Spring, drag and largest torque of the muscles that hold it.
    pub fn muscles(&self, i: usize) -> [f32; 3] {
        let strikes = self.swing.as_ref().is_some_and(|s| s.time > WIND && s.time < WIND + STRIKE + 0.1);
        match i {
            LEFT_ARM | RIGHT_ARM if strikes => [knob(800, 320.), knob(801, 9.), knob(802, 75.)],
            5 | 8 if strikes => [knob(803, 160.), knob(804, 4.), knob(805, 50.)],
            LEFT_FIST | RIGHT_FIST if strikes => [knob(806, 40.), knob(807, 0.8), knob(808, 16.)],
            LEFT_ARM | RIGHT_ARM if matches!(self.make.way, Way::Rifle { .. }) => [knob(847, 260.), knob(848, 34.), 100.],
            LEFT_ARM | RIGHT_ARM => [knob(809, 160.), knob(810, 18.), 80.],
            5 | 8 => [knob(811, 110.), knob(812, 9.), 60.],
            // Something long turns slowly in the hand, and the hand has to hold against that.
            _ if matches!(self.make.way, Way::Rifle { .. }) => [knob(842, 70.), knob(843, 7.), knob(844, 22.)],
            _ => [knob(813, 26.), knob(814, 1.2), knob(815, 12.)],
        }
    }
}
/// Seconds to draw back, to strike and to come back again.
const WIND: f32 = 0.38;
const STRIKE: f32 = 0.28;
const BACK: f32 = 0.45;

/// The weapon in the axes of the fist. A gun goes on along the forearm with the sights on the
/// side of the thumb, a club stands up out of the hand at an angle.
fn seat(way: Way) -> Q {
    // The grip of a gun is cut so that it lies level under a forearm that comes from below.
    Q::from_rotation_x(match way {
        Way::Pistol => FRAC_PI_2 + knob(833, 0.25),
        Way::Rifle { .. } => FRAC_PI_2 + knob(834, 0.4),
        Way::Swung(_) => CLUB,
    })
}
const CLUB: f32 = 0.87;
/// The palm of the other hand below the middle of a rifle, in m.
const GRASP: f32 = 0.005;

/// Right shoulder, elbow and wrist that bring the right hand to `at` turned like `turn`, all in
/// the axes of the chest. `out` swings the elbow away from the body.
fn reach(rig: &Rig, arm: usize, at: V, turn: Q, out: f32) -> [V; 3] {
    let side = if arm == LEFT_ARM { 1. } else { -1. };
    let d = at - rig.frame.anchors(arm).0;
    let [a, b] = rise::arm_across(d, &rig.frame, side, out);
    let fore = Q::from_scaled_axis(a) * Q::from_scaled_axis(b);
    [a, b, wrist(short_arc(fore.inverse() * turn))]
}
fn wrist(v: V) -> V {
    v.clamp(V::new(-0.85, -0.5, -0.5), V::new(0.85, 0.5, 0.5))
}
/// Turn that brings Z to `ahead` with Y as far up as that allows.
fn look(ahead: V) -> Q {
    let z = ahead.normalize_or(V::Z);
    let x = V::Y.cross(z).normalize_or(V::X);
    Q::from_mat3(&rapier3d::math::Matrix::from_cols(x, z.cross(x), z))
}

impl Rig {
    /// What moves with the body: its segments and what the hand holds.
    pub fn moved(&self) -> impl Iterator<Item = RigidBodyHandle> + '_ {
        self.body.into_iter().chain(self.arms.as_ref().and_then(|a| a.carried()))
    }
    pub fn wields(&self) -> bool {
        self.arms.as_ref().is_some_and(|a| a.held)
    }
    /// The hand opens. What it held falls and lies there.
    pub fn drop_it(&mut self, w: &mut PhysicsWorld) {
        let Some(a) = self.arms.as_mut().filter(|a| a.held) else { return };
        a.held = false;
        (a.aim, a.mark, a.off, a.trigger, a.swing) = (None, None, None, None, None);
        for joint in [Some(a.grip), a.fore.take(), a.butt.take()].into_iter().flatten() {
            w.remove_impulse_joint(joint);
        }
        let c = w.bodies[a.body].colliders()[0];
        w.colliders[c].set_collision_groups(InteractionGroups::all());
        w.colliders[c].set_solver_groups(InteractionGroups::all());
    }
    /// One tick with a weapon in the hand of a body that stands: what the arms are asked for.
    /// `free` is the left hand looking after a wound.
    pub fn wield(&mut self, w: &mut PhysicsWorld, free: bool) {
        let Some(mut a) = self.arms.take() else { return };
        if a.held {
            self.guide(w, &mut a, free);
        }
        self.arms = Some(a);
        // Nobody holds on to anything with an arm that has no strength left, or with both hands
        // at the own throat.
        if self.wields() && self.hurt.any && (self.hurt.throttled() || self.hurt.might(RIGHT_ARM).min(self.hurt.might(8)).min(self.hurt.might(RIGHT_FIST)) < knob(816, 0.3)) {
            self.drop_it(w);
        }
    }
    fn guide(&self, w: &mut PhysicsWorld, a: &mut Arms, free: bool) {
        let chest = *w.bodies[self.body[CHEST]].position();
        let hips = *w.bodies[self.body[PELVIS]].rotation();
        let ahead = (hips * V::X).cross(V::Y).normalize_or(V::Z);
        let gun = *w.bodies[a.body].position();
        let shoulder = chest.transform_point(self.frame.anchors(RIGHT_ARM).0);
        a.wait = (a.wait - DT).max(0.);
        if let Some(t) = &mut a.trigger {
            *t += DT;
        }
        let yaw = |d: V| {
            let turn = d.x.atan2(d.z) - ahead.x.atan2(ahead.z);
            turn.sin().atan2(turn.cos())
        };
        // How the trunk stands to it: square behind a pistol, the left side ahead behind a rifle.
        let to = a.mark.map(|m| m - shoulder);
        let side = to.map_or(0., yaw).clamp(-1., 1.);
        let mut goal = [None; N];
        let mut twist = [V::ZERO; 4];
        let mut quick = knob(817, 6.) / (1. + knob(841, 0.12) * a.make.kilos);
        // Raised without haste, then held on it firmly.
        if a.off.is_some_and(|o| o < 0.3) {
            quick = knob(836, 20.);
        }
        let mut turn = side;
        match a.make.way {
            Way::Pistol => if let Some(m) = a.mark {
                // Both hands ahead of the breastbone, as high as the eyes see over it.
                let from = chest.transform_point(V::new(knob(837, -0.08), knob(831, 0.16), 0.05));
                let dir = (m - from).normalize_or(ahead);
                let want = Q::from_scaled_axis(a.fix + a.seen * knob(835, 0.4)) * look(dir);
                let at = from + dir * 0.5 + a.lift;
                self.sight(w, a, &gun, m, at - a.lift);
                turn = side - knob(838, 0.25);
                let c = chest.rotation.inverse();
                let hand = c * (want * seat(a.make.way).inverse());
                let r = reach(self, RIGHT_ARM, c * (at - chest.translation), hand, knob(832, 0.5));
                // The other one lies against it from the left and below.
                let l = c * (at + want * V::new(0.155, -0.105, 0.01) - chest.translation);
                let l = reach(self, LEFT_ARM, l, c * look(dir) * seat(a.make.way).inverse() * Q::from_rotation_y(-0.4), 0.25);
                (0..3).for_each(|k| goal[RIGHT_ARM + k] = Some(r[k]));
                if !free {
                    (0..3).for_each(|k| goal[LEFT_ARM + k] = Some(l[k]));
                }
            },
            Way::Rifle { butt, fore } => {
                let pocket = chest.transform_point(V::new(-0.13, 0.1, 0.13));
                // With nothing to aim at it is carried low across the body.
                let dir = a.mark.map_or(ahead - V::Y * 0.8 + ahead.cross(V::Y) * -0.4, |m| m - pocket).normalize_or(ahead);
                turn = side - knob(819, 0.6);
                let want = Q::from_scaled_axis(a.fix + a.seen * knob(835, 0.4)) * look(dir);
                let at = pocket - want * butt;
                match a.mark {
                    Some(m) => self.sight(w, a, &gun, m, at),
                    None => (a.fix, a.lift, a.seen, a.off) = (V::ZERO, V::ZERO, V::ZERO, None),
                }
                let c = chest.rotation.inverse();
                let turned = |q: Q| c * (q * seat(a.make.way).inverse());
                let r = reach(self, RIGHT_ARM, c * (at - chest.translation), turned(want), 0.5);
                let l = c * (at + want * (fore - V::Y * GRASP) - chest.translation);
                let l = reach(self, LEFT_ARM, l, turned(want), 0.1);
                (0..3).for_each(|k| goal[RIGHT_ARM + k] = Some(r[k]));
                if !free {
                    (0..3).for_each(|k| goal[LEFT_ARM + k] = Some(l[k]));
                }
                self.close(w, a, pocket, butt, fore, free);
            }
            Way::Swung(_) => if let Some(d) = to {
                let time = a.swing.as_ref().map(|s| s.time);
                let (angles, round) = self.swing(d, a.make.end.z, time, chest.rotation);
                (0..3).for_each(|k| goal[RIGHT_ARM + k] = Some(angles[k]));
                turn = side + round;
                quick = if time.is_some_and(|t| t > WIND) { 60. } else { 14. };
            },
        }
        if let Some(s) = &mut a.swing {
            s.time += DT;
            if s.time > WIND + STRIKE + BACK {
                a.swing = None;
            }
        }
        if to.is_some() || matches!(a.make.way, Way::Rifle { .. }) {
            twist[WAIST] = V::Y * (turn * 0.3).clamp(-0.25, 0.25);
            twist[CHEST] = V::Y * (turn * 0.7).clamp(-0.6, 0.6);
        }
        if let Some(d) = to {
            let c = chest.rotation.inverse() * d;
            let down = -c.y.atan2(flat(c).length());
            twist[HEAD] = V::new(down.clamp(-0.4, 0.5), c.x.atan2(c.z).clamp(-0.9, 0.9), 0.);
        }
        for i in 1..4 {
            a.twist[i] += (twist[i] - a.twist[i]) * (DT * if a.swing.is_some() { 14. } else { 6. });
        }
        for i in LEFT_ARM..=RIGHT_FIST {
            a.goal[i] = goal[i].map(|g| {
                let now = a.goal[i].unwrap_or_else(|| tissue::angles(w, self, i));
                now + (g - now) * (DT * quick).min(1.)
            });
        }
    }
    /// The eyes see how far the barrel points past it, and the hands follow.
    fn sight(&self, w: &PhysicsWorld, a: &mut Arms, gun: &Pose, mark: V, at: V) {
        let dir = gun.rotation * V::Z;
        let want = (mark - gun.transform_point(a.make.end)).normalize_or(dir);
        let off = dir.dot(want).clamp(-1., 1.).acos();
        a.off = Some(off);
        let roll = dir * (gun.rotation * V::Y).cross(V::Y).dot(dir) * 0.3;
        // Nobody corrects while the gun still jumps.
        let calm = 1. - smooth((w.bodies[a.body].angvel().length() - 1.) / 4.);
        // And there is nothing to correct before the arms have nearly brought it there.
        let near = 1. - smooth((off - 0.3) / 0.3);
        let miss = at - gun.translation;
        let there = 1. - smooth((miss.length() - 0.15) / 0.15);
        a.seen = (dir.cross(want) + roll) * (calm * near);
        // The heavier it is, the slower the arms follow, and the more patient the eyes have to be.
        let heavy = matches!(a.make.way, Way::Rifle { .. });
        let [turn, shift] = if heavy { [knob(845, 7.) / a.make.kilos, knob(846, 1.)] } else { [knob(821, 2.5), knob(822, 1.5)] };
        a.fix = (a.fix + (dir.cross(want) + roll) * (DT * turn * calm * near)).clamp_length_max(0.6);
        a.lift = (a.lift + miss * (DT * shift * calm * there)).clamp_length_max(0.12);
        if a.butt.is_some() {
            // The shoulder tells where it is.
            a.lift *= 1. - 2. * DT;
        }
        tune::trace!("fix b{} f{} {:.2?} lift {:.2?} miss {:.2?} calm {calm:.2} near {near:.2} ankle {:.2?} wants {:.2?}", a.butt.is_some() as u8, a.fore.is_some() as u8, a.fix.to_array(), a.lift.to_array(), miss.to_array(), tissue::angles(w, self, RIGHT_FIST).to_array(), a.goal[RIGHT_FIST].map(|g| g.to_array()));
    }
    /// The butt comes to rest in the shoulder and the other hand closes once they are there.
    fn close(&self, w: &mut PhysicsWorld, a: &mut Arms, pocket: V, butt: V, fore: V, free: bool) {
        let gun = *w.bodies[a.body].position();
        if a.butt.is_none() && a.mark.is_some() && gun.transform_point(butt).distance(pocket) < 0.1 {
            // The arms draw it in, and the flesh there gives a little under the kick.
            let on = w.bodies[self.body[CHEST]].position().inverse_transform_point(gun.transform_point(butt));
            let mut joint = GenericJoint::new(JointAxesMask::empty());
            joint.set_local_anchor1(on).set_local_anchor2(butt).set_contacts_enabled(false);
            for axis in [JointAxis::LinX, JointAxis::LinY, JointAxis::LinZ] {
                joint.set_motor_model(axis, MotorModel::ForceBased);
                joint.set_motor_position(axis, 0., knob(839, 25000.), knob(840, 350.));
                joint.set_motor_max_force(axis, 4000.);
            }
            a.butt = Some(w.insert_impulse_joint(self.body[CHEST], a.body, joint));
        } else if a.mark.is_none()
            && let Some(joint) = a.butt.take()
        {
            w.remove_impulse_joint(joint);
        } else if let Some(joint) = a.butt {
            let on = w.bodies[self.body[CHEST]].position().inverse_transform_point(pocket);
            let data = &mut w.impulse_joints.get_mut(joint, true).unwrap().data;
            let now = data.local_anchor1();
            data.set_local_anchor1(now + (on - now) * (DT * 8.));
        }
        let hand = *w.bodies[self.body[LEFT_FIST]].position();
        let at = fore - V::Y * GRASP;
        if free {
            if let Some(joint) = a.fore.take() {
                w.remove_impulse_joint(joint);
            }
        } else if a.fore.is_none() && gun.transform_point(at).distance(hand.translation) < 0.08 {
            let on = gun.inverse_transform_point(hand.translation);
            let joint = SphericalJointBuilder::new().local_anchor1(on).contacts_enabled(false);
            a.fore = Some(w.insert_impulse_joint(a.body, self.body[LEFT_FIST], joint));
        }
    }
    /// Shoulder, elbow and wrist of a blow from above the right shoulder down to the left, and
    /// how far the trunk turns with it. All three move in one plane that leads through what is
    /// to be hit, `d` from the shoulder, so that the club meets it with the arm nearly out.
    /// `time` is None while it is only held ready.
    fn swing(&self, d: V, long: f32, time: Option<f32>, chest: Q) -> ([V; 3], f32) {
        // The arm trails behind what it is asked for, so it aims a little past it.
        let d = d + V::Y * knob(818, 0.2);
        let z = d.normalize_or(V::Z);
        let left = V::Y.cross(z).normalize_or(V::X);
        let over = z.cross(left);
        // Tilted to the right: it comes from the shoulder and goes to the other hip.
        let (s, c) = knob(823, 0.5).sin_cos();
        let y = over * c - left * s;
        let plane = Q::from_mat3(&rapier3d::math::Matrix::from_cols(y.cross(z), y, z));
        // Seen in that plane: forearm and club as one, as they are when it meets.
        let [upper, lower] = self.frame.arms();
        let (bent, on) = (knob(824, 0.35), long * 0.8);
        let past = bent - (FRAC_PI_2 - CLUB);
        let (x, y) = (lower + on * past.cos(), on * past.sin());
        let (whole, off) = (x.hypot(y), y.atan2(x));
        let far = d.length().clamp(whole - upper + 0.05, whole + upper - 0.02);
        let fold = PI - ((upper * upper + whole * whole - far * far) / (2. * upper * whole)).clamp(-1., 1.).acos();
        let lift = ((upper * upper + far * far - whole * whole) / (2. * upper * far)).clamp(-1., 1.).acos();
        let hit = [-FRAC_PI_2 + lift, (-fold - off).min(-0.05), bent, knob(825, 0.35)];
        let ready = [-0.95, -1.9, -0.5, -0.35];
        let wind = [knob(826, -2.3), knob(827, -1.9), -0.75, knob(828, -0.75)];
        let mix = |a: [f32; 4], b: [f32; 4], t: f32| -> [f32; 4] { std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t) };
        let now = match time {
            None => ready,
            Some(t) if t < WIND => mix(ready, wind, smooth(t / (0.8 * WIND))),
            // On past it: nobody stops at the skin.
            Some(t) if t < WIND + STRIKE => mix(wind, hit, (t - WIND) / knob(829, 0.21)),
            Some(t) => mix(mix(wind, hit, STRIKE / knob(829, 0.21)), ready, smooth((t - WIND - STRIKE) / BACK)),
        };
        let shoulder = chest.inverse() * plane * Q::from_rotation_x(now[0]);
        ([short_arc(shoulder), V::X * now[1].clamp(-2.5, 0.), wrist(V::X * now[2])], now[3])
    }
}

impl World {
    /// Put a weapon into the right hand, by its name as in `Weapon::named`: guns, "club" and
    /// "sword". Only a body that stands on its own muscles takes one. What it held before is
    /// gone. False if it does not, or if nobody can hold such a weapon.
    pub fn arm(&mut self, id: usize, name: &str) -> bool {
        let Some(make) = make(name) else { return false };
        if !self.characters.get(id).is_some_and(|f| f.stand.is_some()) {
            return false;
        }
        self.disarm(id);
        let rig = &mut self.characters[id].rig;
        let fist = rig.body[RIGHT_FIST];
        let hand = *self.world.bodies[fist].position();
        let speed = self.world.bodies[fist].linvel();
        let seat = seat(make.way);
        let (body, _) = self.world.insert(
            RigidBodyBuilder::dynamic()
                .pose(Pose::from_parts(hand.translation, hand.rotation * seat))
                .linvel(speed)
                .linear_damping(0.1)
                .angular_damping(0.42)
                .can_sleep(false)
                .ccd_enabled(true)
                .additional_solver_iterations(self.world.bodies[fist].additional_solver_iterations()),
            ColliderBuilder::cuboid(make.half.x, make.half.y, make.half.z)
                .translation(make.middle)
                .mass(make.kilos)
                .friction(0.5)
                .collision_groups(InteractionGroups::none())
                .user_data((MARK + id) as u128),
        );
        let joint = FixedJointBuilder::new().local_frame1(Pose::from_parts(V::ZERO, seat)).contacts_enabled(false);
        let grip = self.world.insert_impulse_joint(fist, body, joint);
        rig.arms = Some(Box::new(Arms {
            make,
            body,
            grip,
            fore: None,
            butt: None,
            held: true,
            aim: None,
            mark: None,
            fix: V::ZERO,
            lift: V::ZERO,
            seen: V::ZERO,
            off: None,
            goal: [None; N],
            twist: [V::ZERO; 4],
            trigger: None,
            wait: 0.,
            swing: None,
            count: 0,
            last: None,
        }));
        true
    }
    /// Take the weapon away, from the hand or from the floor.
    pub fn disarm(&mut self, id: usize) {
        if let Some(f) = self.characters.get_mut(id) {
            f.rig.drop_it(&mut self.world);
            if let Some(a) = f.rig.arms.take() {
                self.world.remove_body(a.body);
            }
        }
    }
    /// The hand opens and the weapon falls.
    pub fn let_fall(&mut self, id: usize) {
        if let Some(f) = self.characters.get_mut(id) {
            f.rig.drop_it(&mut self.world);
        }
    }
    /// Raise the weapon against somebody or something and keep it there, None to lower it. The
    /// feet stay where they are, so it has to be ahead of the body.
    /// False without a weapon in the hand or for nobody.
    pub fn aim(&mut self, id: usize, at: Option<Aim>) -> bool {
        let fits = match at {
            Some(Aim::Point(p)) => p.iter().all(|x| x.is_finite()),
            Some(Aim::Body(who, part)) => who != id && who < self.characters.len() && part < N,
            None => true,
        };
        let Some(a) = self.characters.get_mut(id).and_then(|f| f.rig.arms.as_mut()).filter(|a| fits && a.held) else { return false };
        a.aim = at;
        if at.is_none() {
            (a.trigger, a.swing) = (None, None);
        }
        true
    }
    /// Shoot or strike once at what is aimed at. The shot comes as soon as the sights are on
    /// it, and after most of a second in any case. False if there is nothing to do it with yet.
    pub fn attack(&mut self, id: usize) -> bool {
        let Some(a) = self.characters.get_mut(id).and_then(|f| f.rig.arms.as_mut()) else { return false };
        if !a.held || a.aim.is_none() || a.trigger.is_some() || a.swing.is_some() || a.wait > 0. {
            return false;
        }
        if let Way::Swung(_) = a.make.way {
            a.swing = Some(Swing { time: 0., met: false, was: None });
            a.count += 1;
        } else {
            a.trigger = Some(0.);
        }
        true
    }
    /// The weapon of somebody and what it did last.
    pub fn wielded(&self, id: usize) -> Option<Wielded> {
        let a = self.characters.get(id)?.rig.arms.as_ref()?;
        let at = self.world.bodies[a.body].position();
        Some(Wielded {
            name: a.make.name,
            position: at.translation.to_array(),
            rotation: at.rotation.to_array(),
            held: a.held,
            off: a.off.filter(|_| a.held),
            count: a.count,
            last: a.last,
        })
    }
    /// Where everybody's mark is now.
    pub(crate) fn marks(&mut self) {
        for id in 0..self.characters.len() {
            let Some(a) = self.characters[id].rig.arms.as_ref().filter(|a| a.held) else { continue };
            let mark = a.aim.map(|aim| match aim {
                Aim::Point(p) => V::from(p),
                Aim::Body(who, part) => self.world.bodies[self.characters[who].rig.body[part]].translation(),
            });
            self.characters[id].rig.arms.as_mut().unwrap().mark = mark;
        }
    }
    /// Shots that go off and blades that meet somebody in this tick.
    pub(crate) fn wield(&mut self) {
        for id in 0..self.characters.len() {
            let Some(a) = self.characters[id].rig.arms.as_ref().filter(|a| a.held) else { continue };
            if let (Way::Swung(part), Some(s)) = (a.make.way, &a.swing) {
                if !s.met && s.time > WIND {
                    self.cut(id, part);
                }
            } else if let Some(t) = a.trigger {
                let off = a.off.unwrap_or(PI);
                let near = a.mark.map_or(1., |m| m.distance(self.world.bodies[a.body].translation())).max(0.5);
                let on = off < (knob(830, 0.04) / near).clamp(0.012, 0.05);
                // In a hurry or with a shaking hand it goes off all the same.
                if on || t > 0.9 && off < 0.35 {
                    self.shoot(id);
                } else if t > 3. {
                    self.characters[id].rig.arms.as_mut().unwrap().trigger = None;
                }
            }
        }
    }
    fn shoot(&mut self, id: usize) {
        let a = self.characters[id].rig.arms.as_mut().unwrap();
        (a.trigger, a.wait) = (None, a.make.rest);
        a.count += 1;
        let make = a.make;
        let gun = &mut self.world.bodies[a.body];
        let (from, way) = (gun.position().transform_point(make.end), gun.rotation() * V::Z);
        gun.apply_impulse_at_point(way * -make.kick, from, true);
        let hit = self.first_hit(from.to_array(), way.to_array(), RANGE, Some(id));
        let floor = if way.y < -1e-3 { from.y / -way.y } else { RANGE };
        let to = hit.map_or((from + way * floor.min(RANGE)).to_array(), |h| h.at);
        let told = hit.and_then(|h| Some((h.id, self.strike(h.id, h.part, h.at, way.to_array(), Weapon::named(make.name)?, 1.)?)));
        let last = Stroke { tick: self.tick, from: from.to_array(), direction: way.to_array(), to, force: 1., hit: told };
        self.characters[id].rig.arms.as_mut().unwrap().last = Some(last);
    }
    /// Has the blade passed through somebody since the last tick? It strikes as hard as it is
    /// fast there, and what it gives it loses.
    fn cut(&mut self, id: usize, [near, far]: [f32; 2]) {
        const POINTS: usize = 6;
        let a = self.characters[id].rig.arms.as_mut().unwrap();
        let gun = *self.world.bodies[a.body].position();
        let now = [near, far].map(|z| gun.transform_point(V::Z * z));
        let s = a.swing.as_mut().unwrap();
        let Some(was) = s.was.replace(now) else { return };
        let (name, body) = (a.make.name, a.body);
        let mut best: Option<(f32, Hit, V)> = None;
        for n in 0..POINTS {
            let t = n as f32 / (POINTS - 1) as f32;
            let (from, to) = (was[0].lerp(was[1], t), now[0].lerp(now[1], t));
            let d = to - from;
            let long = d.length();
            if long < 1e-4 {
                continue;
            }
            // From a little before it, or a skin just between two ticks would be missed.
            let from = from - d * 0.5;
            if let Some(h) = self.first_hit(from.to_array(), d.to_array(), 1.5 * long, Some(id)) {
                let part = h.far / (1.5 * long);
                if best.as_ref().is_none_or(|b| part < b.0) {
                    best = Some((part, h, d / DT));
                }
            }
        }
        let Some((_, h, speed)) = best else { return };
        let at = V::from(h.at);
        let met = self.world.bodies[self.characters[h.id].rig.body[h.part]].velocity_at_point(at);
        let speed = speed - met;
        let way = speed.normalize_or(V::Y);
        let force = (speed.length() / ORDINARY).min(2.);
        self.characters[id].rig.arms.as_mut().unwrap().swing.as_mut().unwrap().met = true;
        // A touch in passing.
        if force < 0.1 {
            return;
        }
        let weapon = Weapon::named(name).unwrap();
        let hit = self.strike(h.id, h.part, h.at, way.to_array(), weapon, force).map(|told| (h.id, told));
        // The club stops first, the hand and the forearm behind it bring the rest.
        let mut given = weapon.momentum * force;
        let club = &mut self.world.bodies[body];
        let arm = at - club.center_of_mass();
        let mass = {
            let turn = arm.cross(way);
            let inverse = club.mass_properties().effective_world_inv_inertia * turn;
            1. / (1. / club.mass() + turn.dot(inverse))
        };
        let own = given.min(mass * speed.length() * 1.2);
        club.apply_impulse_at_point(way * -own, at, true);
        given -= own;
        for (i, share) in [(RIGHT_FIST, 0.32), (8, 0.68)] {
            self.world.bodies[self.characters[id].rig.body[i]].apply_impulse(way * (-given * share), true);
        }
        let last = Stroke { tick: self.tick, from: h.at, direction: way.to_array(), to: h.at, force, hit };
        self.characters[id].rig.arms.as_mut().unwrap().last = Some(last);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(far: f32, weapon: &str, part: usize) -> World {
        let person = |x, facing| Person { at: [x, 0.], facing, ..Person::default() };
        let mut g = World::crowd(&[person(0., FRAC_PI_2), person(far, -FRAC_PI_2)]).unwrap();
        assert!(g.arm(0, weapon) && g.aim(0, Some(Aim::Body(1, part))));
        g
    }
    fn run(g: &mut World, seconds: f32) {
        (0..(seconds * HZ as f32) as u32).for_each(|_| g.step());
    }
    fn last(g: &World) -> Option<Stroke> {
        g.wielded(0).unwrap().last
    }

    #[test]
    fn a_gun_hits_what_it_is_aimed_at() {
        for (name, part) in [("9mm", CHEST), ("9mm", LEFT_LEG), ("5.56", CHEST), ("12", CHEST)] {
            let mut g = pair(4., name, part);
            run(&mut g, 1.5);
            assert_eq!(last(&g), None, "nobody has asked for a shot");
            assert!(g.attack(0) && !g.attack(0), "one shot at a time");
            run(&mut g, 1.2);
            let (who, harm) = last(&g).unwrap().hit.unwrap();
            assert_eq!((who, harm.part), (1, part), "{name}");
            assert!(g.wielded(0).unwrap().held && g.snapshot(0).state == State::Standing);
        }
    }
    #[test]
    fn a_shot_pushes_back_as_much_as_it_sends_ahead() {
        let mut g = pair(4., "12", CHEST);
        run(&mut g, 1.5);
        g.attack(0);
        let along = |g: &World| -> f32 { g.characters[0].rig.moved().map(|h| g.world.bodies[h].linvel().x * g.world.bodies[h].mass()).sum() };
        for _ in 0..HZ * 2 {
            let before = along(&g);
            g.step();
            if last(&g).is_some() {
                let given = before - along(&g);
                assert!((given - 13.3).abs() < 2.5, "{given}");
                return;
            }
        }
        panic!("no shot");
    }
    #[test]
    fn a_club_strikes_whoever_is_near_enough() {
        for (far, near) in [(1.05, true), (3., false)] {
            let mut g = pair(far, "club", HEAD);
            run(&mut g, 1.);
            g.attack(0);
            run(&mut g, 1.2);
            assert_eq!(last(&g).and_then(|s| s.hit).map(|h| (h.0, h.1.part)), near.then_some((1, HEAD)));
            assert_eq!(g.wielded(0).unwrap().count, 1);
        }
    }
    #[test]
    fn a_cut_throat_takes_both_hands() {
        let mut g = pair(4., "9mm", CHEST);
        run(&mut g, 1.);
        let c = g.snapshot(0).parts[HEAD].position;
        let to = g.snapshot(1).parts[HEAD].position[0] - c[0];
        let hit = g.first_hit([c[0] + 0.8 * to.signum(), c[1] - 0.13, c[2]], [-to.signum(), 0., 0.], 1.2, None).unwrap();
        g.strike(0, HEAD, hit.at, [-to.signum(), 0., 0.], crate::wound::Weapon::named("knife").unwrap(), 1.).unwrap();
        run(&mut g, 1.5);
        assert!(!g.wielded(0).unwrap().held && g.snapshot(0).state == State::Standing);
        assert!(g.tended(0).unwrap() < 0.2, "{:?}", g.tended(0));
    }
    #[test]
    fn whoever_falls_lets_go() {
        for name in ["9mm", ".308", "club"] {
            let mut g = pair(4., name, CHEST);
            run(&mut g, 1.5);
            (0..2).for_each(|_| g.perturb(0, CHEST, [0.; 3], [-90., 0., 0.]));
            run(&mut g, 5.);
            let w = g.wielded(0).unwrap();
            assert!(!w.held && !g.attack(0) && !g.aim(0, None));
            // Flung along with the arm, then it lies there.
            let still = g.world.bodies[g.characters[0].rig.arms.as_ref().unwrap().body].linvel().length();
            assert!(w.position[1] > -0.05 && w.position[1] < 0.1 && still < 0.05, "{name} {:?} {still}", w.position);
        }
    }
}
