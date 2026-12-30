//! Standing on real foot loads alone. Every torque here is a pair between two
//! segments of the same body, so the only things that can push the body as a
//! whole are gravity and the floor. Nothing in this file knows about blows.
use super::*;

pub(crate) mod catch;

// Sole half sizes minus a margin, so ankle torque cannot tip a boot on its edge.
const SOLE: V = V::new(0.055, 0., 0.115);
/// No step can catch a body that is heading further than this past the feet.
const REACH: f32 = 0.9;
/// Seconds a leg stays spared after its muscles have come back.
const SPARED: f32 = 1.5;
/// Seconds to feel a pull that lasts.
const PULL: f32 = 0.12;
/// Farthest a hand reaches for a bar, from the shoulder in m.
const ARM: f32 = 0.66;
/// Distance from the middle of the fist at which the fingers close around a bar.
const CLOSE: f32 = 0.125;
/// What fingers of full strength hold, in N: about half the weight of the body.
pub(crate) const FINGERS: f32 = 400.;
/// How far the fingers give way off a bar, in m, until nothing is left of their hold.
const OPEN: f32 = 0.05;

/// A fixed rail or pole that a hand can close around.
#[derive(Clone, Copy)]
pub(crate) struct Bar {
    pub body: rapier3d::prelude::RigidBodyHandle,
    pub from: V,
    pub to: V,
}
impl Bar {
    fn nearest(&self, p: V) -> V {
        let along = self.to - self.from;
        self.from + along * ((p - self.from).dot(along) / along.length_squared()).clamp(0., 1.)
    }
}

#[derive(Clone)]
pub(crate) struct Stand {
    /// Joint angles of ordinary standing, relative to the parent.
    rest: [V; N],
    /// The upright stance the body straightens into after it is let go.
    tall: [V; N],
    /// Resting offset of the center of mass from the middle of the feet.
    neutral: V,
    /// Recent imbalance and remaining margin, oldest used first.
    sensed: [(V, f32, V); mind::SLOWEST],
    pub gait: gait::Gait,
    /// The arms and the trunk in a fight for balance, see `World::catches`.
    catch: catch::Catch,
    /// How far the pressure under the feet has to be asked for beyond its place on ground
    /// that gives way.
    trim: V,
    anchor: [V; 2],
    /// Last push of each corner of each sole.
    effort: [[V; 4]; 2],
    carried: [f32; 2],
    tick: usize,
    fall: f32,
    /// Sideways pull of a braking carriage, as the inner ear and the soles report
    /// it a moment later.
    pull: V,
    /// How far the hips have let go of the upright angle to bow the trunk.
    give: f32,
    /// How much each leg has lately been weakened. Follows its tone at once and
    /// fades later than the tone returns.
    sore: [f32; 2],
    /// The same for the loosest muscle anywhere. The first step often starts before
    /// the slack has run down to the legs.
    shaken: f32,
    /// Where a hand reaches for a wall in the way of the fall, and the wall's normal.
    wall: [Option<(V, V)>; 2],
    /// Which hand looks after a wound, `Wounds::tends`.
    tends: [bool; 2],
    /// Something the hand really holds, its joint and the last force through it.
    pub hold: Option<(usize, rapier3d::prelude::ImpulseJointHandle)>,
    /// Bar, hand and place that the body itself has chosen to grab.
    pub grab: Option<(usize, usize, V)>,
    /// Where the other hand takes the same bar, and its joint once it has closed.
    second: Option<(usize, V, Option<rapier3d::prelude::ImpulseJointHandle>)>,
    /// Seconds since balance last asked for a hand, and since the hand lost a bar.
    calm: f32,
    lost: f32,
    /// Seconds left with a hand on what helped the body up.
    propped: f32,
    /// Seconds that the hand has held on.
    gripped: f32,
    /// Torque with which the hip moves the leg in the air, in N m.
    kick: V,
    /// The body rests over its feet.
    calm_feet: bool,
    /// Has just stopped walking against its will.
    tripped: bool,
    /// Lab: seconds left of holding the left forearm up. At zero it is let go.
    pub forearm: Option<f32>,
}

/// Force in N along the axes of the joint's first body that its second one gets. The
/// solver keeps the impulse of its last substep only, and a body on its own feet takes
/// more substeps than the rest of the world.
pub(crate) fn joint_force(w: &PhysicsWorld, joint: &rapier3d::prelude::ImpulseJoint) -> V {
    let more = [joint.body1(), joint.body2()].map(|b| w.bodies[b].additional_solver_iterations());
    let substeps = w.integration_parameters.num_solver_iterations + more[0].max(more[1]);
    // A closed hand holds by motors along turned axes, every other joint by locked ones.
    let data = &joint.data;
    let [x, y, z] = [0, 1, 2].map(|k| {
        joint.impulses[k] + if data.motor_axes.bits() & (1 << k) != 0 { data.motors[k].impulse } else { 0. }
    });
    data.local_frame1.rotation * V::new(x, y, z) * (-(substeps as f32) / DT)
}
/// What a closed hand holds against, in N.
pub(crate) fn grip_pull(w: &PhysicsWorld, joint: rapier3d::prelude::ImpulseJointHandle) -> f32 {
    w.impulse_joints.get(joint).map_or(0., |j| joint_force(w, j).length())
}
/// Fingers around a bar for one more tick, with at most `most` N. What pulls harder drags
/// the hand along the bar or opens it, and it brakes with that force all the way. The hold
/// only ever works against the motion of the hand, so it cannot push the body. False once
/// the hand has come off the bar or slid past its end.
pub(crate) fn brake(
    w: &mut PhysicsWorld,
    joint: rapier3d::prelude::ImpulseJointHandle,
    bars: &[Bar],
    most: f32,
) -> bool {
    use rapier3d::prelude::{JointAxesMask, JointAxis, MotorModel};
    let Some(j) = w.impulse_joints.get(joint) else {
        return false;
    };
    let (bar, fist) = (*w.bodies[j.body1()].position(), *w.bodies[j.body2()].position());
    let pull = joint_force(w, j);
    let palm = fist.transform_point(j.data.local_frame2.translation);
    let on = bars.iter().find(|b| b.body == j.body1()).map_or(bar.translation, |b| b.nearest(palm));
    let most = most * (1. - (palm - on).length() / OPEN);
    if most <= 0. {
        return false;
    }
    // The solver limits every axis by itself. One of them follows the pull, so that all
    // three together stay within `most`.
    let strong = pull.length() > 0.5 * most;
    let share = if strong { [0.96, 0.198, 0.198] } else { [0.577; 3] };
    let data = &mut w.impulse_joints.get_mut(joint, true).unwrap().data;
    data.local_frame1.translation = bar.inverse_transform_point(palm);
    data.local_frame1.rotation = if strong { Q::from_rotation_arc(V::X, pull.normalize()) } else { Q::IDENTITY };
    data.locked_axes = JointAxesMask::empty();
    for (axis, share) in [JointAxis::LinX, JointAxis::LinY, JointAxis::LinZ].into_iter().zip(share) {
        data.set_motor_model(axis, MotorModel::ForceBased);
        // Creeps 0.4 mm/s under the full force of the hand.
        data.set_motor_velocity(axis, 0., 1e6);
        data.set_motor_max_force(axis, share * most);
    }
    true
}

impl Stand {
    pub fn new(w: &PhysicsWorld, rig: &Rig, now: &[Pose; N], tall: &[Pose; N]) -> Self {
        let (com, _) = rig.center(w);
        let joints = |pose: &[Pose; N]| {
            std::array::from_fn(|i| {
                short_arc(pose[PARENT[i]].rotation.inverse() * pose[i].rotation)
            })
        };
        Self {
            rest: joints(now),
            tall: {
                let joints: [V; N] = joints(tall);
                std::array::from_fn(|i| joints[i] + easy(i))
            },
            neutral: flat(com - middle(w, rig)),
            sensed: [(V::ZERO, 1., V::ZERO); mind::SLOWEST],
            trim: V::ZERO,
            catch: Default::default(),
            gait: gait::Gait::new((now[PELVIS].rotation * V::X).cross(V::Y)),
            anchor: [V::ZERO; 2],
            effort: [[V::ZERO; 4]; 2],
            carried: [0.; 2],
            tick: 0,
            fall: 0.,
            pull: V::ZERO,
            give: 0.,
            sore: [0.; 2],
            shaken: 0.,
            wall: [None; 2],
            tends: [false; 2],
            hold: None,
            grab: None,
            second: None,
            calm: 9.,
            lost: 9.,
            propped: 0.,
            gripped: 0.,
            forearm: None,
            tripped: false,
            calm_feet: false,
            kick: V::ZERO,
        }
    }

    /// The hands that helped the body up stay there for its first two seconds. Fingers
    /// around a rail keep hold, a palm goes on as one that leans on a wall.
    pub fn keep(&mut self, w: &mut PhysicsWorld, holds: rise::hold::Holds) {
        for (k, h) in holds.hands.into_iter().enumerate() {
            let Some((h, joint)) = h.and_then(|h| Some((h, h.joint?))) else {
                continue;
            };
            if h.normal != V::ZERO {
                w.remove_impulse_joint(joint);
                self.wall[k] = Some((h.at, h.normal));
                continue;
            }
            match self.hold {
                None => self.hold = Some((k, joint)),
                Some(_) => self.second = Some((k, h.at, Some(joint))),
            }
            self.propped = 2.;
        }
    }
    /// Joints of the hands that hold on.
    pub fn joints(&self) -> impl Iterator<Item = rapier3d::prelude::ImpulseJointHandle> {
        self.hold.map(|h| h.1).into_iter().chain(self.second.and_then(|h| h.2))
    }
    /// Open the hand.
    pub fn release(&mut self, w: &mut PhysicsWorld) {
        if let Some((_, joint)) = self.hold.take() {
            w.remove_impulse_joint(joint);
        }
        self.let_go(w);
        self.grab = None;
        self.lost = 0.;
    }
    /// Open only the second hand.
    fn let_go(&mut self, w: &mut PhysicsWorld) {
        if let Some((_, _, Some(joint))) = self.second.take() {
            w.remove_impulse_joint(joint);
        }
    }
    /// Does hand `k` hold on to something?
    fn closed(&self, k: usize) -> bool {
        self.hold.is_some_and(|h| h.0 == k)
            || self.second.is_some_and(|h| h.0 == k && h.2.is_some())
    }
    /// Place on the bar for hand `k`, if the arm gets there: neither far behind the
    /// back nor across the chest.
    fn within(w: &PhysicsWorld, rig: &Rig, bar: &Bar, k: usize) -> Option<V> {
        let arm = [LEFT_ARM, RIGHT_ARM][k];
        let chest = *w.bodies[rig.body[CHEST]].position();
        let shoulder = chest.transform_point(rig.frame.anchors(arm).0);
        let fist = w.bodies[rig.body[arm + 2]].translation();
        // Where the hand already goes, not a new place every moment.
        let at = bar.nearest(fist.lerp(shoulder, 0.5));
        let d = chest.rotation.inverse() * (at - shoulder);
        let out = d.x * if k == 0 { 1. } else { -1. };
        (d.length() <= ARM * rig.frame.arm() && d.z >= -0.35 && out >= -0.25).then_some(at)
    }
    /// The hand closes if the bar is there. Fingers cannot catch what flies past.
    fn close(
        w: &mut PhysicsWorld,
        rig: &Rig,
        bar: &Bar,
        k: usize,
    ) -> Option<rapier3d::prelude::ImpulseJointHandle> {
        let fist = rig.body[[LEFT_FIST, RIGHT_FIST][k]];
        let hand = *w.bodies[fist].position();
        let at = bar.nearest(hand.translation);
        ((at - hand.translation).length() < CLOSE && w.bodies[fist].linvel().length() < 2.5).then(
            || {
                let joint = rapier3d::prelude::SphericalJointBuilder::new()
                    .local_anchor1(w.bodies[bar.body].position().inverse_transform_point(at))
                    .local_anchor2(hand.inverse_transform_point(at))
                    .contacts_enabled(false);
                let joint = w.insert_impulse_joint(bar.body, fist, joint);
                brake(w, joint, &[*bar], FINGERS * rig.power);
                joint
            },
        )
    }

    /// Reach for a bar while balance is in danger, close the hand once it is there
    /// and open it again when the body stands safely. `miss` is how far balance was
    /// felt to lie outside the feet.
    fn grasp(&mut self, w: &mut PhysicsWorld, rig: &Rig, bars: &[Bar], miss: f32) {
        let speed = flat(rig.center(w).1).length();
        self.lost += DT;
        self.calm = if miss > tune::knob(340, 0.02) || self.calm < 9. && speed > 0.15 {
            0.
        } else {
            self.calm + DT
        };
        if self.calm > tune::knob(341, 1.5) {
            self.calm = 9.;
            if self.grab.is_some() {
                self.release(w);
            }
            return;
        }
        if let Some((k, _)) = self.hold {
            self.gripped += DT;
            // The other hand comes too if the bar is in front of it as well.
            if let Some((n, ..)) = self.grab
                && !self.closed(1 - k)
                && tune::knob(349, 1.) > 0.
            {
                let first = w.bodies[rig.body[[LEFT_FIST, RIGHT_FIST][k]]].translation();
                self.second = Self::within(w, rig, &bars[n], 1 - k)
                    .filter(|at| (*at - first).length() > 0.18)
                    .map(|at| (1 - k, at, Self::close(w, rig, &bars[n], 1 - k)));
            }
            return;
        }
        self.gripped = 0.;
        if self.lost < 0.4 {
            return;
        }
        let mut best = None;
        for (n, bar) in bars.iter().enumerate() {
            for k in 0..2 {
                let Some(at) = Self::within(w, rig, bar, k) else {
                    continue;
                };
                let fist = w.bodies[rig.body[[LEFT_FIST, RIGHT_FIST][k]]].translation();
                let far = (at - fist).length()
                    - if self.grab.is_some_and(|g| (g.0, g.1) == (n, k)) { 0.1 } else { 0. };
                if best.is_none_or(|(b, _)| far < b) {
                    best = Some((far, (n, k, at)));
                }
            }
        }
        self.grab = best.map(|b| b.1);
        if let Some((n, k, _)) = self.grab {
            self.hold = Self::close(w, rig, &bars[n], k).map(|joint| (k, joint));
        }
    }

    /// Give up walking in the middle of a step. The foot in the air goes where balance needs it.
    pub fn trip(&mut self) {
        self.gait.walk = None;
        self.tripped = true;
    }

    /// Returns how much of the reachable margin is left, 0 when balance is lost.
    pub fn update(
        &mut self,
        w: &mut PhysicsWorld,
        rig: &Rig,
        tone: &tone::Tone,
        support: &mut support::Support,
        mind: &mut mind::Mind,
        bars: &[Bar],
        ask: V,
    ) -> f32 {
        self.gait.frame = rig.frame;
        self.gait.burden = rig.burden;
        self.gait.frail = (1. / (mind.persona.power * rig.hurt.vigor()) - 1.).clamp(0., 1.);
        self.gait.limp = rig.hurt.limp;
        self.gait.dip = rig.hurt.dip().max(rig.fire.as_ref().map_or(0., |f| f.ducks()));
        self.gait.slant = rig.hurt.slant();
        self.gait.startle = rig.hurt.startle().filter(|_| flat(rig.center(w).1).length() < 0.5);
        self.gait.plump = (rig.heft - 1.).clamp(0., 1.5);
        self.gait.stiff = (4. * (self.gait.plump.max(1. / mind.persona.power - 1.) - 0.15)).clamp(0., 1.);
        self.gait.laden = rig.loads.iter().map(|l| l.kilos).sum::<f32>() / rig.mass(w);
        self.gait.slow = rig.slow;
        self.gait.excess = if self.gait.likes { rig.unwieldy() } else { rig.excess() };
        self.gait.thick = [LEFT_LEG, RIGHT_LEG].map(|i| rig.solid[i].round - build::solid(i).round).iter().sum::<f32>().max(0.);
        self.gait.deep = rig.earth.as_ref().map_or(0., |e| e.expect);
        for (sore, tone) in self.sore.iter_mut().zip(tone.legs()) {
            *sore = (*sore * (1. - DT / SPARED)).max(1. - tone);
        }
        for (sore, limp) in self.sore.iter_mut().zip(rig.hurt.limp) {
            *sore = sore.max(0.5 * limp);
        }
        let slack = (0..N).map(|i| 1. - tone.of(i)).fold(0., f32::max);
        self.shaken = (self.shaken * (1. - DT / SPARED)).max(slack);
        // Positive when the left leg is the weaker one. A blow to the trunk or the
        // head weakens both alike and changes nothing here.
        let lame = self.sore[0] - self.sore[1];
        // Straighten up within about a second.
        for i in 1..N {
            let hip = matches!(i, LEFT_LEG | RIGHT_LEG);
            if self.gait.on && i >= LEFT_LEG {
                continue;
            }
            // The hand on a wound stays there. Pulled back to hang down, it never got to it.
            let tending = matches!(i, LEFT_ARM..=RIGHT_FIST) && self.tends[usize::from(i >= RIGHT_ARM)];
            if !matches!(i, LEFT_FOOT | RIGHT_FOOT) && !tending {
                let pace = if hip { 1. - lame.abs() } else { 1. };
                self.rest[i] = self.rest[i].lerp(self.tall[i], DT * 3. * pace);
            }
            if hip {
                // While the weight is on one leg the hips yield sideways to where
                // the body has gone instead of pulling it back to the middle.
                let now = tissue::angles(w, rig, i).z;
                self.rest[i].z += (now - self.rest[i].z) * (DT * 12. * lame.abs());
            }
        }
        if let Some(left) = &mut self.forearm {
            *left -= DT;
            // Held clear of the hip, so that the hand can swing past it.
            let raise = [(LEFT_ARM, V::new(0., 0., 0.5)), (5, -V::X * 2.1)];
            for (i, up) in raise {
                if *left > 0. || i == LEFT_ARM {
                    self.rest[i] += (up - self.rest[i]) * (DT * 12.);
                }
            }
            if *left < -4. {
                self.forearm = None;
            }
        }
        self.gait.bow = (self.gait.bow - DT * tune::knob(61, 1.2)).max(0.);
        self.gait.crouch = (self.gait.crouch - DT * tune::knob(130, 0.2)).max(0.);
        if let Some((_, _, Some(joint))) = self.second
            && !brake(w, joint, bars, FINGERS * rig.power)
        {
            self.let_go(w);
        }
        if self.hold.is_some_and(|(_, j)| !brake(w, j, bars, FINGERS * rig.power)) {
            self.release(w);
        }
        let pelvis = *w.bodies[rig.body[PELVIS]].position();
        let soles = [LEFT_FOOT, RIGHT_FOOT].map(|i| flat(w.bodies[rig.body[i]].translation()));
        let ankles = [LEFT_FOOT, RIGHT_FOOT].map(|i| {
            w.bodies[rig.body[i]]
                .position()
                .transform_point(rig.frame.anchors(i).1)
        });
        let shins = [LEFT_FOOT - 1, RIGHT_FOOT - 1].map(|i| *w.bodies[rig.body[i]].rotation());
        let boots = [LEFT_FOOT, RIGHT_FOOT].map(|i| *w.bodies[rig.body[i]].rotation());
        for (k, i) in [LEFT_FOOT, RIGHT_FOOT].into_iter().enumerate() {
            self.gait.floor[k] = effort::below(w, rig, w.bodies[rig.body[i]].translation(), Some(i));
        }
        let base = (self.gait.floor[0].0 + self.gait.floor[1].0) * 0.5;
        for k in 0..2 {
            // A foot that is meant to stand is wanted back where it last carried load.
            let swings = self.gait.step.as_ref().is_some_and(|s| s.leg == k);
            if swings || self.carried[k] > 40. || !self.gait.on {
                self.anchor[k] = ankles[k];
            } else {
                self.anchor[k].y = self.gait.floor[k].0 + ANKLE_Y;
            }
        }
        let ready = self.gait.walk.is_some()
            || self.gait.bow == 0. && self.gait.crouch == 0. && self.calm_feet;
        if ready && (ask != V::ZERO || self.gait.walk.is_some()) {
            self.gait.set_off(ask, self.carried);
        }
        if self.gait.on {
            let legs = if self.gait.walk.is_some() {
                let (_, vel) = rig.center(w);
                self.gait.stride_legs(&pelvis, flat(vel), shins, boots, self.anchor)
            } else {
                self.gait.legs(&pelvis, shins, boots, self.anchor, soles)
            };
            for (k, leg) in legs.into_iter().enumerate() {
                for (n, q) in leg.into_iter().enumerate() {
                    self.rest[LEFT_LEG + 3 * k + n] = short_arc(q);
                }
            }
        }
        #[cfg(feature = "tune")]
        if let Some(st) = &self.gait.step
            && (st.time * HZ as f32).round() as u32 % 6 == 0
        {
            let leg = LEFT_LEG + 3 * st.leg;
            let f = |v: V| format!("{:.2},{:.2},{:.2}", v.x, v.y, v.z);
            tune::trace!(
                "    leg {} t {:.2} foot {} aim {} | thigh {} wants {} | knee {:.2} wants {:.2} | power {:?} tone {:.2} toe {:.2} touching {:?}",
                st.leg, st.time, f(ankles[st.leg]), f(self.gait.aim),
                f(tissue::angles(w, rig, leg)), f(self.rest[leg]),
                tissue::angles(w, rig, leg + 1).x, self.rest[leg + 1].x,
                w.impulse_joints.get(rig.link[leg]).map(|j| [3, 4, 5].map(|k| (j.data.motors[k].impulse * 240.).round())), tone.of(leg),
                (*w.bodies[rig.body[leg + 2]].rotation() * V::Z).y,
                w.narrow_phase.contact_pairs_with(w.bodies[rig.body[leg]].colliders()[0]).filter(|p| p.has_any_active_contact()).map(|p| { let o = if p.collider1 == w.bodies[rig.body[leg]].colliders()[0] { p.collider2 } else { p.collider1 }; (0..N).find(|&i| w.bodies[rig.body[i]].colliders()[0] == o) }).collect::<Vec<_>>()
            );
        }
        if self.propped > 0. {
            self.propped -= DT;
            if self.propped <= 0. {
                self.release(w);
            }
        }
        if self.gait.walk.is_some() {
            let turn = |i: usize| *w.bodies[rig.body[i]].rotation();
            self.gait.sense([turn(LEFT_LEG), turn(RIGHT_LEG)]);
            for (i, at) in self.gait.carriage(mind.handed).2 {
                if i > CHEST && (self.tends[usize::from(i >= RIGHT_ARM)] || self.asked(rig, i).is_some()) {
                    continue;
                }
                let quick = if i > CHEST { tune::knob(596, 25.) } else { 12. };
                self.rest[i] += (at - self.rest[i]) * (DT * quick);
            }
        }
        self.arms(w, rig);
        self.posture(w, rig, tone);
        // Ankles slowly settle into the lean at which the body balances. Only the
        // flexion adapts: a boot must not learn to stand on its edge.
        for i in [LEFT_FOOT, RIGHT_FOOT]
            .into_iter()
            .filter(|_| !self.gait.on)
        {
            let shin = w.bodies[rig.body[i - 1]].rotation();
            let now = short_arc(shin.inverse() * *w.bodies[rig.body[i]].rotation()).x;
            let rest = &mut self.rest[i].x;
            *rest = (*rest + (now - *rest) * (DT * 0.5)).clamp(-0.35, 0.35);
        }
        let (com, vel) = rig.center(w);
        // Contact impulses give each boot's share. Newton gives the total: what
        // the floor carries is the weight plus what accelerates the body upward.
        let total = rig.mass(w) * (9.81 + (vel.y - self.fall) / DT).clamp(0., 25.);
        self.fall = vel.y;
        let [l, r] = [LEFT_FOOT, RIGHT_FOOT].map(|i| rig.load(w, i));
        let load = [l, r].map(|x| if l + r > 0. { x / (l + r) * total } else { 0. });
        support.stick(w, rig, load);
        // From here on as the normal body would feel it.
        let load = load.map(|n| n / rig.heft);
        self.carried = load;
        let height = (com.y - base).max(0.3);
        // Where the body would come to rest if it could put its weight there.
        let down = (-w.gravity.y).max(5.);
        self.pull += (flat(w.gravity) - self.pull) * (DT / PULL);
        self.gait.drawn = pose::smooth(self.pull.length() / tune::knob(684, 0.5));
        // Under a steady pull it only rests when it leans against it.
        let capture = flat(com + vel * (height / down).sqrt()) + self.pull * (height / down);
        // A body that already tips over, or an arm and a leg that swing, will hand that turn on
        // to the way it falls. Tells how far the next foot really has to go.
        let capture = if self.gait.fights() {
            capture + rig.swirl(w, com, vel).cross(V::Y) / (rig.mass(w) * (9.81 * height).sqrt()) * tune::knob(666, 1.)
        } else {
            capture
        };
        let capture = mind.feel(capture);
        // The resting weight drifts to the middle of the feet, in front of the
        // ankles, or toward the stronger leg while the other one is weak.
        let across = flat(
            w.bodies[rig.body[RIGHT_FOOT]].translation()
                - w.bodies[rig.body[LEFT_FOOT]].translation(),
        );
        let spare = across * (0.5 * (3. * lame).clamp(-1., 1.));
        // Or over one leg, to bring the other foot beside it.
        let spare = match self.gait.shift {
            Some((leg, time)) => {
                let to = if leg == 0 { 0.5 } else { -0.5 };
                across * (to * pose::smooth(time / tune::knob(358, 0.8)))
            }
            None => spare,
        };
        // A shot leg hands its weight to the other one at once.
        let (spare, pace) = if rig.hurt.any && self.gait.shift.is_none() {
            let [l, r] = rig.hurt.limp;
            let off = across * (tune::knob(716, 0.45) * (2. * (l - r)).clamp(-1., 1.));
            (if off.length() > spare.length() { off } else { spare } + across * rig.hurt.restless(), 5.)
        } else {
            (spare, 2.)
        };
        self.neutral += (spare - self.neutral) * (DT * pace);
        let outside = self.gait.outside(soles, boots, capture);
        self.calm_feet = outside == V::ZERO;
        let strides = self.gait.walk.as_ref().map_or(0, |w| w.steps);
        let course = self.gait.walk.is_some().then(|| {
            self.gait.stride(&gait::walk::Body {
                soles,
                ankles,
                load,
                hip: flat(pelvis.translation),
                speed: flat(vel),
                // A leg swung forward has lent its speed to the body and takes it back as
                // it is slowed down. What the body turns with as a whole tells how much.
                capture: capture + rig.swirl(w, com, vel).cross(V::Y) / (rig.mass(w) * (9.81 * height).sqrt()) * tune::knob(532, 1.4),
                omega: (9.81 / height).sqrt(),
            }, mind)
        });
        let center = match &self.gait.step {
            Some(s) => soles[1 - s.leg],
            None => flat(middle(w, rig)) + self.neutral,
        };
        let (center, error) = course.unwrap_or((center, capture - center));
        let margin = 1. - outside.length() / REACH;
        if std::mem::take(&mut self.tripped) {
            // What was sensed before belongs to the course of the walk.
            for s in &mut self.sensed {
                s.0 = error;
            }
        }
        let slot = self.tick % mind.delay();
        let (late, felt, out) = std::mem::replace(&mut self.sensed[slot], (error, margin, outside));
        self.tick += 1;
        self.gait.rest = capture;
        self.gait.recover(mind, outside);
        let fights = self.gait.fights();
        let ahead = (pelvis.rotation * V::X).cross(V::Y);
        self.gait.facing = ahead.x.atan2(ahead.z);
        self.catch.feel(if fights { out / rig.frame.leg() } else { V::ZERO });
        self.gait.tip = if fights { self.catch.tip() } else { V::ZERO };
        if !bars.is_empty() {
            self.grasp(w, rig, bars, out.length());
        }
        // What the hand holds back needs no step at first. Then the feet come after,
        // or the body would hang on the bar for good.
        let short = if self.hold.is_some() && self.grab.is_some() {
            let len = out.length();
            out * ((len - tune::knob(342, 0.1) * (1. - pose::smooth(self.gripped - tune::knob(343, 1.)))).max(0.) / len.max(1e-6))
        } else {
            out
        };
        if self.hold.is_some() && self.grab.is_some() {
            self.gait.face(pelvis.rotation, tune::knob(367, 5.));
        }
        if course.is_some() {
            if self.gait.walk.as_ref().is_some_and(|w| w.steps != strides) {
                // What was sensed before belongs to the foot that has done its part.
                for s in &mut self.sensed {
                    s.0 = error;
                }
            }
            self.react(w, rig, tone, load, center, late);
            return felt;
        }
        self.gait
            .plan(mind, soles, ankles, load, self.sore, self.shaken, short);
        // Once the weight moves, that alone is no unrest.
        let calm = outside == V::ZERO
            && self.hold.is_none()
            && self.gait.bow == 0.
            && self.gait.crouch == 0.
            && flat(vel).length()
                < if self.gait.shift.is_some() {
                    tune::knob(359, 0.5)
                } else {
                    tune::knob(360, 0.15)
                };
        let wait = mind.persona.tidy * if self.gait.likes { tune::knob(376, 0.5) } else { 1. };
        self.gait.tidy(soles, ankles, load, calm, wait);
        let omega = (9.81 / height).sqrt();
        let touching = self.gait.step.as_ref().is_some_and(|s| load[s.leg] > 30.);
        if self.gait.advance(
            |p| effort::below(w, rig, p, None).0,
            soles,
            flat(pelvis.translation),
            flat(vel),
            capture,
            omega,
            touching,
        ) {
            // What was sensed before belongs to the old stance.
            for s in &mut self.sensed {
                s.2 = V::ZERO;
            }
        }
        #[cfg(feature = "tune")]
        if self.tick.is_multiple_of(12) {
            // Everything from the middle of the feet, to the left and ahead.
            let local = |p: V| {
                let l = self.gait.yaw.inverse() * (flat(p) - (soles[0] + soles[1]) * 0.5);
                [l.x, l.z]
            };
            tune::trace!(
                "  @ {:.1} left foot {:.2?} com {:.2?} arrival {:.2?} aim {:.2?} load {load:.0?} asked {:.0?}",
                self.tick as f32 / HZ as f32,
                local(soles[0]),
                local(com),
                local(capture),
                local(center),
                self.effort.map(|f| f.iter().map(|f| f.y).sum::<f32>())
            );
        }
        self.react(w, rig, tone, load, center, late);
        felt
    }

    /// What a weapon in the hand asks of this joint of the arms, unless the hand is at a wound.
    fn asked(&self, rig: &Rig, i: usize) -> Option<V> {
        let tends = i < RIGHT_ARM && self.tends[0];
        rig.arms.as_ref().filter(|_| !tends).and_then(|a| a.goal(i))
    }
    /// The left hand looks after a wound.
    pub fn tending(&self) -> bool {
        self.tends[0]
    }

    /// The arm on this joint has something to do besides hanging down.
    fn busy(&self, i: usize) -> bool {
        let k = usize::from(i >= RIGHT_ARM);
        self.wall[k].is_some()
            || self.tends[k]
            || self.hold.is_some_and(|h| h.0 == k)
            || self.grab.is_some_and(|g| g.1 == k)
            || self.second.is_some_and(|h| h.0 == k)
    }

    // Eyes and hands go where the body is heading. The head turns toward it, and
    // the hands meet a wall in the way before the chest does.
    fn arms(&mut self, w: &PhysicsWorld, rig: &Rig) {
        use rapier3d::prelude::{QueryFilter, Ray};
        let (_, vel) = rig.center(w);
        let speed = flat(vel).length();
        let chest = *w.bodies[rig.body[CHEST]].position();
        let local = chest.rotation.inverse() * flat(vel);
        let side = local.x.atan2(local.z);
        // Nobody looks over the shoulder in the middle of a stumble backward.
        let turn = if side.abs() < 2. {
            side.clamp(-0.8, 0.8)
        } else {
            0.
        };
        let look = pose::smooth((speed - 0.25) / 0.6);
        let gaze = self.tall[HEAD] + V::new(0.22, turn, 0.) * look;
        // Walking, the eyes keep to the way ahead while the trunk moves under them.
        let (gaze, quick) = if self.gait.walk.is_some() {
            let ahead = self.gait.yaw * Q::from_rotation_x(tune::knob(592, 0.06) + tune::knob(593, 0.15) * self.gait.frail);
            // The neck is told how the trunk moves, and does not wait for the head to sway.
            let soon = Q::from_scaled_axis(w.bodies[rig.body[CHEST]].angvel() * tune::knob(597, 0.12)) * chest.rotation;
            (short_arc(soon.inverse() * ahead).clamp_length_max(0.6), tune::knob(617, 30.))
        } else {
            (gaze, 7.)
        };
        self.rest[HEAD] = self.rest[HEAD].lerp(gaze, DT * quick);
        for (k, arm) in [LEFT_ARM, RIGHT_ARM].into_iter().enumerate() {
            // A hand with a weapon in it does nothing else.
            if k == 1 && rig.wields() {
                (self.wall[k], self.tends[k]) = (None, false);
                continue;
            }
            let shoulder = chest.transform_point(rig.frame.anchors(arm).0);
            if self.hold.is_some() {
                if self.closed(k) {
                    let fist = w.bodies[rig.body[arm + 2]].translation();
                    let d = chest.rotation.inverse() * (fist - shoulder);
                    [self.rest[arm], self.rest[arm + 1]] = rise::arm_ik(d, &rig.frame);
                }
                if self.closed(k) || self.second.is_none() {
                    continue;
                }
            }
            let to = self.grab.filter(|g| g.1 == k).map(|g| g.2);
            if let Some(at) = to.or(self.second.filter(|h| h.0 == k).map(|h| h.1)) {
                self.wall[k] = None;
                let want = rise::arm_ik(chest.rotation.inverse() * (at - shoulder), &rig.frame);
                for (i, a) in [arm, arm + 1].into_iter().zip(want) {
                    self.rest[i] += (a - self.rest[i]) * (DT * 14.);
                }
                continue;
            }
            let reach = |old: Option<(V, V)>| -> Option<(V, V)> {
                // A hand that leans stays until the body has come back.
                if let Some((at, n)) = old
                    && (at - shoulder).length() < 0.72 * rig.frame.arm()
                    && (speed > 0.1 || (shoulder - at).dot(n) < 0.6)
                {
                    return Some((at, n));
                }
                let dir = flat(vel).normalize_or_zero();
                let own = (chest.rotation * V::X).dot(dir) * if k == 0 { 1. } else { -1. };
                if speed < 0.25 || own < -0.5 {
                    return None;
                }
                let ray = Ray::new(shoulder - V::Y * 0.12, dir);
                let far = 0.62 * rig.frame.arm() + 0.25 * speed;
                w.cast_ray_and_get_normal(&ray, far, false, QueryFilter::only_fixed())
                    .filter(|(_, hit)| hit.normal.y.abs() < 0.3)
                    .map(|(_, hit)| (ray.origin + dir * hit.time_of_impact, hit.normal))
            };
            self.wall[k] = reach(self.wall[k]);
            self.tends[k] = false;
            if self.wall[k].is_none()
                && rig.hurt.any
                && let Some(d) = rig.fire.as_ref().and_then(|f| f.beats(w, rig, k)).or_else(|| rig.hurt.tends(w, rig, k))
            {
                self.tends[k] = true;
                for (i, a) in [arm, arm + 1].into_iter().zip(rise::arm_across(d, &rig.frame, if k == 0 { 1. } else { -1. }, rig.hurt.elbow(rig))) {
                    self.rest[i] += (a - self.rest[i]) * (DT * 12.);
                }
                continue;
            }
            if let Some((at, n)) = self.wall[k] {
                let d = chest.rotation.inverse() * (at + n * 0.085 - shoulder);
                let want = rise::arm_ik(d, &rig.frame);
                for (i, a) in [arm, arm + 1].into_iter().zip(want) {
                    self.rest[i] += (a - self.rest[i]) * (DT * 14.);
                }
            }
        }
    }

    /// 0 on flat floor, 1 on a slope of 10 degrees or a step of 12 cm. Hips give
    /// way to rough ground instead of holding the angles of level standing.
    fn uneven(&self) -> f32 {
        let [(a, n), (b, m)] = self.gait.floor;
        let tilt = n.y.min(m.y).clamp(-1., 1.).acos();
        (tilt / 0.17 + (a - b).abs() / 0.12).min(1.)
    }

    /// Where a joint rests. Arms with nothing to do clear a wide belly.
    fn hung(&self, rig: &Rig, i: usize, chest: Q) -> V {
        if let Some(goal) = self.asked(rig, i) {
            return if rig.hurt.any { goal + rig.hurt.flinch(i).0 } else { goal };
        }
        let mut rest = self.rest[i];
        if self.gait.fights() && matches!(i, 4 | 5 | 7 | 8) && !self.busy(i) {
            let k = usize::from(i >= RIGHT_ARM);
            let arm = LEFT_ARM + 3 * k;
            rest = self.catch.arm(k, chest, [self.rest[arm], self.rest[arm + 1]])[i - arm];
        }
        if i <= HEAD
            && let Some(a) = &rig.arms
        {
            rest += a.twist(i);
        }
        if rig.hurt.any && i <= HEAD {
            rest += rig.hurt.curl(i);
        }
        if rig.hurt.any && i <= RIGHT_FIST && !(i >= LEFT_ARM && self.busy(i)) {
            rest += rig.hurt.flinch(i).0 + rig.hurt.nurse(i);
        }
        if let Some((more, left)) = rig.fire.as_ref().and_then(|f| f.flails(i))
            && !(i >= LEFT_ARM && self.busy(i) && !(i <= RIGHT_FIST && self.tends[usize::from(i >= RIGHT_ARM)]))
        {
            rest = rest * left + more;
        }
        match i {
            LEFT_ARM if rig.splay > 0. && !self.busy(i) => rest.with_z(rest.z.max(rig.splay)),
            RIGHT_ARM if rig.splay > 0. && !self.busy(i) => rest.with_z(rest.z.min(-rig.splay)),
            _ => rest,
        }
    }

    // Muscles hold the joints near their ordinary angles. The motors are
    // implicit and limited, and weaken with the tone of the segment.
    fn posture(&mut self, w: &mut PhysicsWorld, rig: &Rig, tone: &tone::Tone) {
        self.kick = V::ZERO;
        let chest = *w.bodies[rig.body[CHEST]].rotation();
        for i in 1..N {
            let (spring, drag, limit) = match i {
                WAIST | CHEST if self.gait.walk.is_some() => (tune::knob(576, 600.), tune::knob(577, 91.), 125.),
                WAIST | CHEST => (960., 65., 125.),
                HEAD if self.gait.walk.is_some() => (tune::knob(590, 80.), tune::knob(591, 8.), 18.),
                HEAD => (43., 2.6, 18.),
                LEFT_ARM | RIGHT_ARM if self.busy(i) => (130., 8., 60.),
                5 | 8 if self.busy(i) => (90., 5., 50.),
                LEFT_ARM | RIGHT_ARM if self.gait.walk.is_some() => (tune::knob(574, 57.), tune::knob(575, 4.), 36.),
                LEFT_ARM | RIGHT_ARM => (57., 4., 36.),
                5 | 8 => (26., 1.8, 24.),
                LEFT_FIST | RIGHT_FIST => (5., 0.18, 5.),
                LEFT_FOOT | RIGHT_FOOT => (150., 8., 45.),
                _ if self.gait.on => {
                    let k = tune::knob(30, 1.76);
                    (1600. * k, 85. * k.sqrt(), tune::knob(11, 260.0))
                }
                _ => (1600., 85., 155.),
            };
            let [spring, drag, limit] = match self.asked(rig, i) {
                Some(_) => rig.arms.as_ref().unwrap().muscles(i),
                None => [spring, drag, limit],
            };
            let jerk = if rig.hurt.any && i <= RIGHT_FIST { rig.hurt.flinch(i).1 } else { 0. };
            let (spring, drag, limit) = if jerk > 0. {
                let more = 1. + jerk * match i { WAIST | CHEST => tune::knob(755, 1.5), HEAD => 3., _ => 4. };
                (spring * more, drag * more.sqrt(), limit * more)
            } else {
                (spring, drag, limit)
            };
            let (spring, drag, limit) = match &rig.fire {
                Some(f) if i <= RIGHT_FIST => {
                    let more = 1. + f.spurs() * if i <= CHEST { 0.3 } else { 1. };
                    (spring * more, drag * more.sqrt(), limit * more)
                }
                _ => (spring, drag, limit),
            };
            let dropped = matches!(i, 5 | LEFT_FIST) && self.forearm.is_some_and(|t| t <= 0.);
            // The jerk is a spasm and asks nobody for strength.
            let gain = (tone.of(i) * rig.strength(i)).max(jerk) * if dropped { 0. } else { 1. };
            // A leg on the floor is moved by its push. Only the swinging one is
            // led by the angles of its joints.
            let swings = self
                .gait
                .step
                .as_ref()
                .is_some_and(|s| (0..2).any(|n| LEFT_LEG + 3 * s.leg + n == i));
            let gain = gain * if i >= LEFT_LEG && !swings { self.gait.vigor() } else { 1. };
            let spring = match i {
                _ if swings => spring,
                LEFT_LEG | RIGHT_LEG => {
                    spring
                        * (1. - 0.8 * self.give)
                        * if self.gait.on {
                            tune::knob(7, 1.0) * (1. - tune::knob(53, 0.5) * self.uneven())
                        } else {
                            0.3
                        }
                }
                // Under more weight a loose knee gives way before the push can stretch it.
                11 | 14 if self.gait.on && self.gait.walk.is_none() => {
                    spring * (tune::knob(45, 0.1) + self.gait.excess * tune::knob(604, 0.35))
                }
                11 | 14 if self.gait.on => spring * tune::knob(45, 0.1),
                _ => spring,
            };
            // A leg that carries a walking body is moved on by its push alone.
            let loose = if self.gait.walk.is_some() && i >= LEFT_LEG && !swings {
                if i == LEFT_FOOT || i == RIGHT_FOOT { tune::knob(522, 1.2748) } else { tune::knob(521, 0.1846) }
            } else {
                1.
            };
            let (spring, drag) = if loose < 1. { (spring * loose, drag * loose) } else { (spring, drag) };
            let muscle = tissue::Muscle {
                spring: spring * gain,
                // A leg that was struck and has let go is a chain of loose joints, no damper.
                drag: drag * gain.sqrt() * if rig.among && i >= LEFT_LEG { tone.of(i).powf(tune::knob(709, 1.5)) } else { 1. },
                limit: limit * gain,
                target: Q::from_scaled_axis(self.hung(rig, i, chest)),
            };
            if swings && matches!(i, LEFT_LEG | RIGHT_LEG) && self.gait.walk.is_some() {
                let [hips, thigh] = [PELVIS, i].map(|p| &w.bodies[rig.body[p]]);
                let turn = hips.rotation() * (self.rest[i] - tissue::angles(w, rig, i));
                let pull = turn * muscle.spring - (thigh.angvel() - hips.angvel()) * muscle.drag;
                self.kick = pull.clamp_length_max(muscle.limit) * rig.build.muscle;
            }
            // A dropped arm keeps the friction of a limp joint.
            let limp = tissue::Tone(0., if dropped { 1.5 } else { 0. });
            tissue::drive(w, rig, i, muscle, limp);
        }
    }

    // The legs on the floor push so that the body comes to rest over `center`.
    // `late` is how far it was heading past that a moment ago.
    fn react(
        &mut self,
        w: &mut PhysicsWorld,
        rig: &Rig,
        tone: &tone::Tone,
        load: [f32; 2],
        center: V,
        late: V,
    ) {
        let (com, vel) = rig.center(w);
        let (soles, turns) = feet(w, rig);
        let mut contacts = vec![];
        let mut forces = vec![];
        for (k, i) in [LEFT_FOOT, RIGHT_FOOT].into_iter().enumerate() {
            let swings = self.gait.step.as_ref().is_some_and(|s| s.leg == k);
            // A leg that should stand reaches for the floor until it is there.
            let low = w.bodies[rig.body[i]].translation().y < self.gait.floor[k].0 + 0.11;
            if swings || load[k] < 1. && !(low && self.gait.on) {
                self.effort[k] = [V::ZERO; 4];
                continue;
            }
            let sound = rig.hurt.might(i - 1).min(rig.hurt.might(i - 2)).min(rig.hurt.might(i));
            let weak = tone.of(i - 1).min(tone.of(i - 2)) * rig.strength(i) * sound;
            // A boot that rolls over its tip or its heel stands on that edge alone.
            let boot = w.bodies[rig.body[i]].position();
            let nose = (boot.rotation * V::Z).y;
            let rolls = self.gait.walk.is_some() && self.gait.heel(k) > 0.03;
            let edge = self.gait.walk.is_some() && nose.abs() > 0.06 || rolls;
            for n in 0..4 {
                let sign = |bit: usize| if n & bit == 0 { 1. } else { -1. };
                let up = edge && if rolls { sign(2) < 0. } else { sign(2) * nose > 0. };
                contacts.push(effort::Contact {
                    part: i,
                    at: if edge {
                        let at = boot.transform_point(V::new(SOLE.x * sign(1), -0.036, 0.122 * sign(2)));
                        at.with_y(self.gait.floor[k].0)
                    } else {
                        soles[k]
                            + V::Y * self.gait.floor[k].0
                            + Q::from_rotation_arc(V::Y, self.gait.floor[k].1)
                                * turns[k]
                                * V::new(SOLE.x * sign(1), 0., SOLE.z * sign(2))
                    },
                    cost: 1. / weak.max(0.05).powi(2),
                    most: rig.heft
                        * if up {
                            0.
                        } else if load[k] < 20. && !self.gait.pushes_off(k) {
                            tune::knob(44, 40.)
                        } else {
                            1000.
                        },
                    grip: 0.7,
                    normal: self.gait.floor[k].1,
                });
                forces.push(self.effort[k][n]);
            }
        }
        if contacts.is_empty() {
            return;
        }
        let feet_only = contacts.len();
        for (k, arm) in [LEFT_ARM, RIGHT_ARM].into_iter().enumerate() {
            let fist = w.bodies[rig.body[arm + 2]].translation();
            let held = self.closed(k);
            let touch = self.wall[k].filter(|(at, n)| (fist - *at).dot(*n) < 0.105);
            if held || touch.is_some() {
                let normal = touch.map_or(V::ZERO, |t| t.1);
                contacts.push(effort::Contact {
                    part: arm + 2,
                    at: fist - normal * 0.09,
                    cost: 4.,
                    most: if held { 280. * rig.power } else { 220. * rig.build.muscle },
                    grip: 0.4,
                    normal,
                });
                forces.push(V::ZERO);
            }
        }
        let walks = self.gait.walk.is_some();
        // The more there is to hold up, the sooner a sinking or a tilting body is caught.
        let extra = self.gait.excess;
        let gain = if walks {
            tune::knob(529, 2.4716)
        } else if self.gait.on {
            tune::knob(27, 1.6)
        } else {
            tune::knob(28, 1.7)
        };
        // How far the hips hang below the height the legs are meant to have.
        let low = if self.gait.on {
            self.gait.height - w.bodies[rig.body[PELVIS]].translation().y
        } else {
            0.
        };
        let stiff = if walks {
            tune::knob(527, 71.)
        } else if self.gait.crouch > 0. {
            tune::knob(131, 30.)
        } else {
            tune::knob(46, 60.) + extra * tune::knob(605, 40.)
        };
        // Pressure at `wish` pushes the center of mass away from it.
        let wish = center + late * gain;
        // A foot that sinks takes its load along. The soles feel where the pressure
        // really is, and the body leans on until that is where it should be.
        self.trim = match rig.earth.as_ref().and_then(|e| e.pressed(w, rig)) {
            Some(at) => (self.trim + flat(wish - at) * (DT * tune::knob(390, 3.))).clamp_length_max(0.12),
            None => V::ZERO,
        };
        let wish = wish + self.trim;
        // Away from what has struck it: the soles press against that way.
        let wish = if rig.hurt.any && !walks {
            // Who was on the way somewhere stumbles on that way and does not stop dead.
            let away = rig.hurt.flees();
            let on = flat(vel);
            let away = if on.length() > 0.5 && on.dot(away) < 0. { on.normalize() * away.length() } else { away };
            wish - away * rig.frame.leg()
        } else {
            wish
        };
        // What the water lifts, the legs do not have to.
        let light = rig.earth.as_ref().map_or(0., |e| e.lifted.iter().sum::<f32>());
        let up = rig.mass(w) * (9.81 - if walks { tune::knob(528, 5.2375) } else { tune::knob(32, 2.) + extra * tune::knob(606, 2.) } * vel.y + stiff * low).clamp(4., 16.);
        let up = if light > 0. { (up - light).max(0.1 * up) } else { up };
        let push = V::Y * up
            + flat(com - wish)
                * (up / (com.y - (self.gait.floor[0].0 + self.gait.floor[1].0) * 0.5).max(0.3));
        // The trunk is kept upright, but not at the price of falling.
        let b = &w.bodies[rig.body[PELVIS]];
        let chest = &w.bodies[rig.body[CHEST]];
        let (hips, turning) = if self.gait.walk.is_some() {
            let (hips, turning, _) = self.gait.carriage(0.);
            (hips, turning)
        } else {
            (self.gait.upright(), 0.)
        };
        let lean = short_arc(hips * b.rotation().inverse());
        let spin = lean * if walks { tune::knob(525, 400.) } else { tune::knob(12, 1000.) + extra * tune::knob(607, 500.) }
            - (b.angvel() + chest.angvel()) * (0.5 * if walks { tune::knob(526, 191.) } else if self.gait.likes { tune::knob(380, 70.) } else { tune::knob(13, 40.) });
        let spin = spin * rig.heft;
        // The leg in the air turns the hips the other way as it swings.
        let spin = if walks {
            let twist = lean.y * tune::knob(586, 660.) - ((b.angvel().y + chest.angvel().y) * 0.5 - turning * tune::knob(618, 0.7)) * tune::knob(587, 374.) * (1. - tune::knob(573, 0.) * self.gait.frail);
            (spin + self.kick * tune::knob(531, 0.2728)).with_y(twist * rig.heft + self.kick.y * tune::knob(585, 1.))
        } else {
            spin
        };
        let strict = if walks { tune::knob(530, 10.6881) } else { tune::knob(26, 2.0) + extra * tune::knob(608, 4.) };
        effort::share(&contacts, com, push, spin, strict, &mut forces);
        for (n, (c, f)) in contacts.iter().zip(&forces).enumerate().take(feet_only) {
            self.effort[usize::from(c.part == RIGHT_FOOT)][n % 4] = *f;
        }
        let dropped = self.forearm.is_some_and(|t| t <= 0.);
        effort::carry(w, rig, &contacts, &forces, |i| {
            if dropped && matches!(i, 5 | LEFT_FIST) {
                return 0.;
            }
            let swings = self.gait.step.as_ref().is_some_and(|s| (LEFT_LEG + 3 * s.leg..LEFT_LEG + 3 * s.leg + 3).contains(&i));
            let vigor = if i >= LEFT_LEG && !swings { self.gait.vigor() } else { 1. };
            tone.of(i) * rig.strength(i) * tune::knob(21, 1.) * vigor
        });
        // Hips bend forward easily and hardly at all backward. They give way when
        // the soles cannot do it alone, and stiffen again slowly.
        // A leg that has to swing or carry a step keeps its full strength.
        let short = (self.gait.yaw.inverse() * (wish - (soles[0] + soles[1]) * 0.5)).z - SOLE.z;
        let give = if self.gait.on {
            0.
        } else {
            pose::smooth(short / 0.08)
        };
        self.give += (give - self.give) * if give > self.give { 0.3 } else { 0.02 };
    }
}

/// Middle of each sole on the floor and the direction it points.
fn feet(w: &PhysicsWorld, rig: &Rig) -> ([V; 2], [Q; 2]) {
    let b = [LEFT_FOOT, RIGHT_FOOT].map(|i| &w.bodies[rig.body[i]]);
    (
        b.map(|b| flat(b.translation())),
        b.map(|b| {
            let toe = *b.rotation() * V::Z;
            Q::from_rotation_y(toe.x.atan2(toe.z))
        }),
    )
}
/// How resting joints differ from a body that stands to attention: no two sides
/// quite the same and the head a little down. Bent elbows and a trunk leaning
/// forward looked easier still, but made light shoves end in more steps.
fn easy(i: usize) -> V {
    match i {
        WAIST => V::new(0., 0.02, -0.02),
        CHEST => V::new(0., 0.05, 0.04),
        HEAD => V::new(0.04, 0.09, 0.03),
        _ => V::ZERO,
    }
}

fn middle(w: &PhysicsWorld, rig: &Rig) -> V {
    (w.bodies[rig.body[LEFT_FOOT]].translation() + w.bodies[rig.body[RIGHT_FOOT]].translation())
        * 0.5
}
