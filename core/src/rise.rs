//! Getting up with the body's own limbs. Each stage only says where the hands,
//! knees and feet should go and which way the whole body should be pushed.
//! Whatever really touches the floor does the pushing (`effort.rs`), so a stage
//! ends when the next support carries weight, and a lost one falls back.
use super::*;
use effort::Contact;
use pose::smooth;
use tune::knob;

pub mod hold;
pub mod net;
pub mod measure;
mod sit;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Debug)]
pub(crate) enum Stage {
    /// Flat on the back: curl up on the elbows and hands until it sits.
    Sit,
    /// From sitting forward over both feet and up.
    Squat,
    /// Turn from the back or the side onto the front.
    Roll,
    /// Hands beside the chest, push up and draw the knees under the hips.
    Press,
    /// On hands and toes, hips up.
    Pike,
    /// The hands walk back, one at a time, until the feet carry the body.
    Walk,
    /// On hands and knees, the back round, until the hips are upright enough for a
    /// leg to fold under them.
    Kneel,
    /// Up on toes and hands, one foot comes forward under the body.
    Step,
    /// The hands push the weight back over that foot, then the bent legs lift.
    Lunge,
}

#[derive(Clone)]
pub(crate) struct Rise {
    pub stage: Stage,
    /// Seconds in this stage and seconds its goal has held.
    time: f32,
    held: f32,
    /// Joint angles the muscles aim at, relative to the parent.
    rest: [V; N],
    /// +1 rolls over the left side.
    side: f32,
    /// What the network added last, see `net.rs`.
    feedback: [f32; net::OUTPUT],
    policy: net::policy::Drive,
    /// Sits up from the back instead of rolling over, `World::sits_up`.
    sits: bool,
    /// Comes up over the front foot and not between the feet, `World::settles`.
    pub settles: bool,
    /// More weight than the normal body, itself or carried. It has more than one way
    /// up and takes another one when the last did not work.
    heavy: bool,
    /// How far the weight has outgrown the muscles, `Rig::excess`.
    much: f32,
    /// Weight for each bit of strength.
    burden: f32,
    /// Tries that have failed so far.
    pub tries: u32,
    /// Times the feet have changed places under a body that will not come up.
    swaps: u32,
    planted: [Option<V>; 2],
    /// What the body still moves differently from what its push should do, in
    /// m/s2. It pushes that much harder. Stiff muscles in a body that rests on
    /// hands and feet add forces of their own.
    miss: V,
    /// Hand on its way back to the feet: which, for how long and from where.
    reach: Option<(usize, f32, V)>,
    /// Hand about to move. The weight goes over to the other one first.
    next: Option<usize>,
    rested: f32,
    before: V,
    ready: bool,
    /// Foot that goes first and where it was when it left.
    front: usize,
    from: V,
    /// Seconds since it left the floor.
    swing: f32,
    /// Where each foot last carried weight.
    stood: [V; 2],
    /// The far foot stands out to the side, where its push turns the body.
    wide: bool,
    /// When the present swing of the roll began, how long it has been going back for
    /// the next one, when it last came further and how far.
    began: f32,
    back: f32,
    since: f32,
    best: f32,
    /// Swings so far.
    swings: u32,
    /// Will not come any further over, and does not have to.
    over: bool,
    /// A heavy body straight from its roll.
    came: bool,
    /// How often it has tipped back in this push-up and come down onto its front again.
    relapses: u32,
    /// Past its side, 0 to 1.
    late: f32,
    /// How fast the face turns up, in 1/s, and where it was.
    turning: f32,
    faced: f32,
    /// How long a heavy body has had no weight on its legs while it pushes up, in s.
    aloft: f32,
    /// How hard the muscles work now, see `effort::carry`.
    pub effort: f32,
    /// Hands on something beside the body, see `hold.rs`.
    pub holds: hold::Holds,
    /// Wish of each hand to hold, -1 to 1. At 0 the body's own rule decides.
    pub lean: [f32; 2],
    /// This tick the try lost what it stood on and starts over.
    pub setback: bool,
    /// It did not come down flat after its roll and lets go for a moment.
    pub slumps: bool,
    retry: bool,
    /// See `World::seeks_support`.
    pub seeks: bool,
    /// The lead foot did not get under the weight, the other tries now.
    restepping: bool,
    #[cfg(feature = "tune")]
    mean: Vec<f32>,
}

#[derive(Clone)]
struct Sense {
    com: V,
    vel: V,
    chest: Q,
    pelvis: Q,
    /// Upright version of the way the body faces.
    yaw: Q,
    ahead: V,
    shoulders: [V; 2],
    hips: [V; 2],
    knees: [V; 2],
    ankles: [V; 2],
    thighs: [Q; 2],
    fists: [V; 2],
    /// Height that is left out of all places here.
    base: V,
    /// Share of the floor load, and the weight in N.
    load: [f32; N],
    frame: Frame,
    /// Leg and arm next to the normal ones, and what a height between hips and shoulders is.
    leg: f32,
    arm: f32,
    /// `Rig::top`.
    top: f32,
    weight: f32,
}

/// From the ankle to the middle of the sole.
const SOLE_AHEAD: f32 = 0.058;
/// Water deeper than this, in m, is not for the muscles of the network.
const DEEP: f32 = 0.5;
const ARMS: [usize; 2] = [LEFT_ARM, RIGHT_ARM];
const LEGS: [usize; 2] = [LEFT_LEG, RIGHT_LEG];

impl Sense {
    fn new(w: &PhysicsWorld, rig: &Rig) -> Self {
        let (com, vel) = rig.center(w);
        // Heights count from what the body rests on.
        let base = V::Y * rig.base();
        let com = com - base;
        let at = |i: usize| {
            let mut p = *w.bodies[rig.body[i]].position();
            p.translation -= base;
            p
        };
        let chest = at(CHEST).rotation;
        let (up, face) = (chest * V::Y, chest * V::Z);
        // The same direction whether the trunk is upright, bowed or lying.
        let ahead = (flat(up) * -face.y + flat(face) * up.y).normalize_or(V::Z);
        let raw: [f32; N] = std::array::from_fn(|i| rig.load(w, i));
        let total = raw.iter().sum::<f32>().max(1.);
        Self {
            com,
            vel,
            chest,
            pelvis: at(PELVIS).rotation,
            yaw: Q::from_rotation_y(ahead.x.atan2(ahead.z)),
            ahead,
            shoulders: ARMS.map(|i| at(CHEST).transform_point(rig.frame.anchors(i).0)),
            hips: LEGS.map(|i| at(PELVIS).transform_point(rig.frame.anchors(i).0)),
            knees: LEGS.map(|i| at(i + 1).transform_point(rig.frame.anchors(i + 1).1)),
            ankles: LEGS.map(|i| at(i + 2).transform_point(rig.frame.anchors(i + 2).1)),
            thighs: LEGS.map(|i| at(i).rotation),
            fists: ARMS.map(|i| at(i + 2).translation),
            base,
            load: raw.map(|x| x / total),
            weight: rig.mass(w) * 9.81,
            frame: rig.frame,
            leg: rig.frame.leg(),
            arm: rig.frame.arm(),
            top: rig.top(),
        }
    }
    /// How much nearer to the feet the hands of short arms have to come, in m.
    fn closer(&self) -> f32 {
        1.5 * (1. - self.arm)
    }
    fn up(&self) -> f32 {
        (self.chest * V::Y).y
    }
    /// 1 on the back, -1 face down.
    fn face(&self) -> f32 {
        (self.chest * V::Z).y
    }
    fn knee_load(&self) -> f32 {
        [11, 14, LEFT_FOOT, RIGHT_FOOT, LEFT_LEG, RIGHT_LEG]
            .iter()
            .map(|&i| self.load[i])
            .sum()
    }
}

/// Shoulder and elbow angles that bring the hand to `d` from the shoulder, in the
/// frame of the chest, with the elbow behind the line.
pub(crate) fn arm_ik(d: V, frame: &Frame) -> [V; 2] {
    let [a, b] = frame.arms();
    let len = d.length().clamp(0.2 * frame.arm(), a + b - 0.01);
    let elbow = std::f32::consts::PI - ((a * a + b * b - len * len) / (2. * a * b)).acos();
    let lift = ((a * a + len * len - b * b) / (2. * a * len)).acos();
    let to = Q::from_rotation_arc(-V::Y, d.normalize_or(-V::Y));
    [
        short_arc(to * Q::from_rotation_x(lift)),
        V::new(-elbow, 0., 0.),
    ]
}

/// The same with the elbow swung out to the side instead of back, for a hand in front of the
/// own body. `side` is 1 for the left arm, `far` how far out, in radians.
pub(crate) fn arm_across(d: V, frame: &Frame, side: f32, far: f32) -> [V; 2] {
    let [shoulder, elbow] = arm_ik(d, frame);
    let out = Q::from_scaled_axis(d.normalize_or(-V::Y) * (side * far));
    [short_arc(out * Q::from_scaled_axis(shoulder)), elbow]
}

impl Rise {
    pub fn new(w: &PhysicsWorld, rig: &Rig, sits: bool, tries: u32) -> Self {
        let s = Sense::new(w, rig);
        // Over whichever side is already lower.
        let side = if (s.chest * V::X).y < 0. { 1. } else { -1. };
        let mut rise = Self {
            stage: Stage::Roll,
            time: 0.,
            held: 0.,
            rest: std::array::from_fn(|i| {
                if i == 0 {
                    V::ZERO
                } else {
                    tissue::angles(w, rig, i)
                }
            }),
            side,
            feedback: [0.; net::OUTPUT],
            policy: Default::default(),
            sits,
            settles: false,
            heavy: rig.heft > 1.05,
            much: rig.excess(),
            burden: rig.burden,
            tries,
            swaps: 0,
            planted: [None; 2],
            miss: V::ZERO,
            reach: None,
            next: None,
            rested: 0.,
            before: V::ZERO,
            ready: false,
            wide: false,
            began: 0.,
            back: 0.,
            since: 0.,
            best: 0.,
            swings: 0,
            over: false,
            came: false,
            relapses: 0,
            late: 0.,
            turning: 0.,
            faced: s.face(),
            aloft: 0.,
            effort: 0.,
            holds: hold::Holds::default(),
            lean: [0.; 2],
            setback: false,
            slumps: false,
            retry: false,
            seeks: false,
            restepping: false,
            front: 0,
            from: V::ZERO,
            swing: 0.,
            stood: s.ankles,
            #[cfg(feature = "tune")]
            mean: vec![],
        };
        rise.stage = rise.first(&s);
        rise
    }
    /// Where to begin from the way it lies.
    fn first(&self, s: &Sense) -> Stage {
        if s.face() < -0.6 {
            Stage::Press
        } else if self.sits && s.face() > knob(286, 0.6) && !self.otherwise() {
            Stage::Sit
        } else {
            Stage::Roll
        }
    }
    /// Where the muscles hold the body right now.
    pub fn shape(&self) -> [Q; N] {
        self.rest.map(Q::from_scaled_axis)
    }
    /// 0 lying, 1 standing. For display only.
    pub fn progress(&self) -> f32 {
        match self.stage {
            Stage::Roll => 0.,
            Stage::Sit => 0.04,
            Stage::Squat => 0.5,
            Stage::Press => 0.2,
            Stage::Pike | Stage::Kneel => 0.4,
            Stage::Walk | Stage::Step => 0.6,
            Stage::Lunge => 0.8,
        }
    }
    fn enter(&mut self, s: Stage) {
        tune::trace!("  {:?} {:.2} s -> {s:?}", self.stage, self.time);
        self.restepping = self.stage == Stage::Lunge && s == Stage::Step;
        self.came = s == Stage::Press && self.stage == Stage::Roll && self.otherwise();
        self.relapses = 0;
        self.stage = s;
        self.feedback = [0.; net::OUTPUT];
        self.time = 0.;
        self.held = 0.;
        self.reach = None;
        self.next = None;
        self.rested = 0.;
        self.wide = false;
        self.began = 0.;
        self.back = 0.;
        self.since = 0.6;
        self.best = 0.;
        self.over = false;
        self.swing = 0.;
    }

    /// True once the body is up on its feet and the standing muscles can take over.
    pub fn update(
        &mut self,
        w: &mut PhysicsWorld,
        rig: &Rig,
        tone: &tone::Tone,
        net: Option<&net::RollNet>,
        things: &[hold::Thing],
        own: bool,
    ) -> bool {
        let mut s = Sense::new(w, rig);
        // In water above the knees the network of 25 December gets up more often, but low and
        // off its feet, and falls over again. Its muscles are to blame, so they rest there.
        let deep = rig.earth.as_ref().and_then(|e| e.water(s.com + s.base)).unwrap_or(0.) > knob(614, DEEP);
        // First, so that it feels exactly what `World::rise_input` shows in training.
        let learned = net.filter(|n| n.learned());
        if let Some(n) = learned {
            let plan = self.plan();
            self.policy.step(n, &s, w, rig, &self.holds, things, &plan);
            if !things.is_empty() {
                self.lean = self.policy.lean();
            }
        }
        if !things.is_empty() {
            self.take_hold(&mut s, w, rig, things, own);
        }
        self.time += DT;
        for k in 0..2 {
            // A foot that lost the floor goes back to where it stood.
            if s.load[LEGS[k] + 2] > 0.05 || self.stage < Stage::Step {
                if self.stage == Stage::Lunge {
                    // The place holds, only the heel may sink.
                    self.stood[k].y = s.ankles[k].y;
                } else {
                    self.stood[k] = s.ankles[k];
                }
            } else if self.stage > Stage::Step || self.swing == 0. {
                self.stood[k].y = (self.stood[k].y - DT * 0.4).max(ANKLE_Y - 0.03);
            }
        }
        self.turning += ((s.face() - self.faced) / DT - self.turning) * 0.15;
        self.faced = s.face();
        let legs = (LEFT_LEG..=RIGHT_FOOT).map(|i| s.load[i]).sum::<f32>();
        let pushes = self.stage >= Stage::Press && self.otherwise();
        self.aloft = if pushes && legs < 0.02 { self.aloft + DT } else { 0. };
        self.setback = false;
        self.effort = 0.;
        self.judge(&s, rig, net);
        if self.ready {
            return true;
        }
        self.retry |= self.setback;
        let corrections = net.and_then(|net| self.corrections(net, &s));
        let residual = learned.filter(|_| !deep).map(|_| self.policy.corrections());
        let (mut goal, push, spin, strict) = match self.stage {
            Stage::Sit => self.sit(&s, w, rig),
            Stage::Squat => self.squat(&s, w, rig),
            Stage::Roll => self.roll(&s, w, rig),
            Stage::Press => self.press(&s, w, rig),
            Stage::Pike | Stage::Walk => self.bear(&s, w, rig),
            Stage::Kneel => self.kneel(&s, w, rig),
            Stage::Step => self.step(&s, w, rig),
            Stage::Lunge => self.lunge(&s, w, rig),
        };
        self.holds.arms(&s, &mut goal);
        let kneels = matches!(self.stage, Stage::Press | Stage::Kneel);
        let swing = (self.stage == Stage::Step
            && self.swing > 0.
            && (self.swing < self.pass() * 0.85 || s.load[LEGS[self.front] + 2] < 0.05))
            .then_some(LEGS[self.front]);
        let landed = self.stage == Stage::Lunge || self.swing > self.pass();
        let mass = s.weight / 9.81;
        let wanted = push / mass - V::Y * 9.81;
        let moved = (s.vel - self.before) / DT;
        self.before = s.vel;
        if self.stage >= Stage::Pike && self.time > DT {
            // Only sideways: straight legs cannot lift it further anyway.
            let gap = flat(wanted - moved).clamp_length_max(20.);
            self.miss = (self.miss + gap * (DT * knob(69, 4.6277))).clamp_length_max(
                if self.stage >= Stage::Kneel {
                    knob(118, 2.7)
                } else {
                    knob(70, 2.704)
                },
            );
        } else {
            self.miss = V::ZERO;
        }
        // Its hands alone do not carry a heavy body: with both legs up it lets itself down.
        let hang = smooth((self.aloft - 0.05) / 0.2);
        let push = (push + self.miss * mass) * (1. - knob(489, 1.) * hang);
        let spin = spin * (1. - knob(490, 1.) * hang);
        // Muscles that already carry the body do not let go between stages.
        let fresh = if self.stage >= Stage::Kneel || self.stage == Stage::Press && self.came {
            1.
        } else {
            smooth(self.time / 0.2 + 0.3)
        };
        let strain = self.strain();
        // On its way down onto the front the body goes slack, all but the upper leg.
        let sinking = match self.stage {
            Stage::Roll => self.late,
            Stage::Press if self.came && self.began == 0. => 1.,
            _ => 0.,
        };
        let limp = 1. + (knob(479, 0.6) - 1.) * sinking;
        let upper = LEGS[usize::from(self.side > 0.)];
        let under = ARMS[usize::from(self.side < 0.)];
        for i in 1..N {
            let mut stiffness = 1.;
            if let Some(delta) = &corrections {
                let (angle, scale) = delta[i];
                if angle != V::ZERO {
                    goal[i] += angle;
                }
                stiffness = scale;
            }
            if let Some(delta) = &residual {
                let (angle, scale) = delta[i];
                if angle != V::ZERO {
                    goal[i] += angle;
                }
                stiffness *= scale;
            }
            self.rest[i] += (goal[i] - self.rest[i]) * (DT * knob(33, 16.7592)).min(1.);
            let (spring, drag, limit) = match i {
                // A leg on its way through the air carries nothing but itself.
                _ if swing.is_some_and(|l| i == l || i == l + 1)
                    || self.stage == Stage::Lunge
                        && (0..2).any(|k| {
                            (i == LEGS[k] || i == LEGS[k] + 1) && s.load[LEGS[k] + 2] < 0.05
                        }) =>
                {
                    (knob(100, 700.), 35., 160.)
                }
                // The front leg holds its bent shape until it takes the weight.
                _ if self.stage == Stage::Lunge && i == LEGS[self.front] => {
                    (knob(131, 400.), 25., 160.)
                }
                _ if self.stage == Stage::Lunge && i == LEGS[self.front] + 1 => {
                    (knob(132, 300.), 15., 160.)
                }
                LEFT_LEG | RIGHT_LEG if self.stage == Stage::Kneel => (knob(101, 160.), 20., 160.),
                11 | 14 if self.stage == Stage::Kneel => (400., 30., 160.),
                // An arm on its way up to something must not sag.
                4 | 5 | 7 | 8 if self.holds.hands[usize::from(i >= RIGHT_ARM)].is_some() => {
                    (400., 18., 60.)
                }
                WAIST | CHEST => (960., 65., 125.),
                HEAD => (43., 2.6, 18.),
                // The same holds for a shoulder that carries.
                LEFT_ARM | RIGHT_ARM
                    if self.stage >= Stage::Pike
                        && self.planted[usize::from(i == RIGHT_ARM)].is_some() =>
                {
                    (knob(76, 45.86), 5., 60.)
                }
                LEFT_LEG | RIGHT_LEG if self.stage == Stage::Squat => (knob(350, 537.7), 25., 160.),
                11 | 14 if self.stage == Stage::Squat => (knob(334, 595.1), 15., 160.),
                LEFT_ARM | RIGHT_ARM => (120., 7., 60.),
                5 | 8 => (90., 5., 50.),
                LEFT_FIST | RIGHT_FIST => (30., 1., 15.),
                // Stiff toes would lift the knee they lie behind.
                LEFT_FOOT | RIGHT_FOOT
                    if kneels && self.stage >= Stage::Kneel && swing != Some(i - 2) =>
                {
                    (knob(126, 15.), 3., 45.)
                }
                LEFT_FOOT | RIGHT_FOOT => (100., 6., 45.),
                // The push turns the trunk about a hip that carries. A stiff one
                // would hold it down.
                LEFT_LEG | RIGHT_LEG if self.stage >= Stage::Pike => {
                    let k = knob(51, 0.3198);
                    (500. * k, 40. * k.sqrt(), 160.)
                }
                // The same for the leg that pushes the body over.
                LEFT_LEG | RIGHT_LEG | 11 | 14
                    if self.stage == Stage::Roll
                        && (i >= RIGHT_LEG) == (self.side > 0.)
                        && s.load[LEGS[usize::from(self.side > 0.)] + 2] > 0.04 =>
                {
                    let k = self.way(knob(91, 0.22), 0.09);
                    (450. * k, 35. * k.sqrt(), 160.)
                }
                LEFT_LEG | RIGHT_LEG => (500., 40., 160.),
                // Nearly straight, a stiff knee shoves the body along the leg.
                11 | 14 if self.stage >= Stage::Pike => (knob(66, 59.9019), 12., 160.),
                _ => (400., 30., 160.),
            };
            let falls = self.stage == Stage::Press && sinking > 0.;
            let loose = if (upper..upper + 3).contains(&i) {
                if falls { 0.1 } else { 1. }
            } else if falls && i >= LEFT_LEG {
                0.1
            } else {
                limp
            };
            let gain = tone.of(i) * rig.strength(i) * fresh * strain * loose * (1. - knob(486, 0.8) * hang);
            let muscle = tissue::Muscle {
                spring: spring * gain * stiffness,
                drag: drag * gain.sqrt(),
                limit: limit * gain,
                target: Q::from_scaled_axis(self.rest[i]),
            };
            tissue::drive(w, rig, i, muscle, tissue::Tone::default());
        }
        let contacts: Vec<Contact> = effort::touching(w, rig)
            .into_iter()
            // Pushing with the toes would lift the knees off again.
            // Only what stays on the floor may carry.
            .filter(|c| match self.stage {
                Stage::Sit => !matches!(c.part, WAIST | CHEST | HEAD),
                Stage::Squat => matches!(c.part, LEFT_FOOT | RIGHT_FOOT | LEFT_FIST | RIGHT_FIST),
                _ => true,
            })
            .filter(|c| !kneels || !matches!(c.part, LEFT_FOOT | RIGHT_FOOT))
            // Leaning on the arm underneath would keep the trunk from coming down.
            .filter(|c| !(sinking > 0.5 && (under..under + 3).contains(&c.part)))
            .collect();
        let away = match self.stage {
            Stage::Roll if !self.wide => Some(LEGS[usize::from(self.side > 0.)] + 2),
            _ => self.reach.map(|r| ARMS[r.0] + 2),
        };
        let contacts: Vec<Contact> = contacts
            .into_iter()
            .filter(|c| {
                Some(c.part) != away && !swing.is_some_and(|l| (l..l + 3).contains(&c.part))
            })
            .map(|mut c| {
                // The foot under the body takes the weight, not the one left behind.
                if self.stage >= Stage::Step && c.part == LEGS[1 - self.front] + 2 && landed {
                    c.cost = knob(141, 4.);
                }
                // The toes lift the knees off.
                if self.stage >= Stage::Step && matches!(c.part, 11 | 14) {
                    c.cost = knob(153, 10.);
                }
                c
            })
            .collect();
        let contacts: Vec<Contact> =
            contacts.into_iter().chain(self.holds.contacts(&s, rig)).collect();
        // Turning a heavier trunk as fast takes more.
        let spin = spin * rig.heft;
        if !contacts.is_empty() {
            let mut forces = vec![V::ZERO; contacts.len()];
            // What the water lifts, the limbs do not have to.
            let light = rig.earth.as_ref().map_or(0., |e| e.lifted.iter().sum::<f32>());
            let push = if light > 0. { push - V::Y * light.min(0.9 * push.y.max(0.)) } else { push };
            effort::share(&contacts, s.com + s.base, push, spin, strict, &mut forces);
            #[cfg(feature = "tune")]
            if self.stage >= Stage::Kneel && std::env::var("TRACE").is_ok() {
                self.watch(&s, w, rig, &contacts, &forces, moved, spin, push);
            }
            #[cfg(feature = "tune")]
            if self.stage == Stage::Walk && (self.time * HZ as f32) as u32 % 24 == 0 {
                let f = |v: V| {
                    let q = s.yaw.inverse() * v;
                    format!("{:.2},{:.2},{:.2}", q.x, q.y, q.z)
                };
                let at = |v: V| f(flat(v - s.com) + V::Y * v.y);
                let mut want = [0.; N];
                contacts
                    .iter()
                    .zip(&forces)
                    .for_each(|(c, g)| want[c.part] += g.y);
                let sum = forces.iter().sum::<V>();
                tune::trace!(
                    "   hand {} | {}  foot {} | {}  hips {}  speed {}",
                    at(s.fists[0]),
                    at(s.fists[1]),
                    at(s.ankles[0]),
                    at(s.ankles[1]),
                    at(s.hips[0]),
                    f(s.vel)
                );
                tune::trace!(
                    "   push asked {} given {}  hand {:.0?} foot {:.0?} real {:.0?}",
                    f(push),
                    f(sum),
                    [want[6], want[9]],
                    [want[12], want[15]],
                    [6, 9, 12, 15].map(|i: usize| s.load[i] * s.weight)
                );
                tune::trace!(
                    "   hips {:.2} {:.2} knee {:.2} {:.2}/{:.2} {:.2} ankle {:.2} {:.2}",
                    tissue::angles(w, rig, 10).x,
                    tissue::angles(w, rig, 13).x,
                    tissue::angles(w, rig, 11).x,
                    tissue::angles(w, rig, 14).x,
                    goal[11].x,
                    goal[14].x,
                    tissue::angles(w, rig, 12).x,
                    tissue::angles(w, rig, 15).x
                );
            }
            #[cfg(feature = "tune")]
            if self.stage == Stage::Roll && (self.time * HZ as f32) as u32 % 24 == 0 {
                let long = flat(s.chest * V::Y).normalize_or_zero();
                let got: V = contacts
                    .iter()
                    .zip(&forces)
                    .map(|(c, g)| (c.at - s.com).cross(*g))
                    .sum();
                let across = long.cross(V::Y);
                let mut list = String::new();
                for i in 0..N {
                    if s.load[i] > 0.02 {
                        let want: f32 = contacts
                            .iter()
                            .zip(&forces)
                            .filter(|(c, _)| c.part == i)
                            .map(|(_, f)| f.y)
                            .sum();
                        let x = contacts
                            .iter()
                            .filter(|c| c.part == i)
                            .map(|c| (c.at - s.com).dot(across) * self.side)
                            .fold(-9., f32::max);
                        list += &format!(" {i}:{:.0}/{want:.0}@{x:.2}", s.load[i] * s.weight);
                    }
                }
                let far = usize::from(self.side > 0.);
                tune::trace!(
                    "   {:.1} side {} pressed {} pelvis {:.2} chest {:.2} foot {:.2} turn asked {:.0} given {:.0} |{list}",
                    self.time,
                    self.side,
                    self.wide,
                    (s.pelvis * V::Z).y,
                    s.face(),
                    (s.ankles[far] - s.com).dot(across) * self.side,
                    spin.dot(long) * self.side,
                    got.dot(long) * self.side
                );
            }
            self.effort = effort::carry(w, rig, &contacts, &forces, |i| {
                tone.of(i) * rig.strength(i) * fresh * strain
            });
        }
        false
    }

    /// Averages of what was asked and what happened, for `TRACE=1`.
    #[cfg(feature = "tune")]
    #[allow(clippy::too_many_arguments)]
    fn watch(
        &mut self,
        s: &Sense,
        w: &PhysicsWorld,
        rig: &Rig,
        contacts: &[Contact],
        forces: &[V],
        moved: V,
        spin: V,
        push: V,
    ) {
        let own = |v: V| s.yaw.inverse() * v;
        let m = &mut self.mean;
        let mut add = vec![];
        let sum: V = forces.iter().sum();
        let got: V = contacts
            .iter()
            .zip(forces)
            .map(|(c, f)| (c.at - s.com).cross(*f))
            .sum();
        for v in [
            own(push) * 9.81 / s.weight,
            own(sum) * 9.81 / s.weight,
            own(moved),
            own(spin),
            own(got),
        ] {
            add.extend([v.x, v.y, v.z]);
        }
        for i in [6, 9, 11, 14, 12, 15] {
            let f: f32 = contacts
                .iter()
                .zip(forces)
                .filter(|(c, _)| c.part == i)
                .map(|(_, f)| f.y)
                .sum();
            add.extend([f / s.weight * 100., s.load[i] * 100.]);
        }
        if m.len() != add.len() + 1 {
            *m = vec![0.; add.len() + 1];
        }
        for (m, a) in m[1..].iter_mut().zip(&add) {
            *m += a;
        }
        m[0] += 1.;
        if m[0] < 12. {
            return;
        }
        let v: Vec<f32> = m[1..].iter().map(|x| x / m[0]).collect();
        m.clear();
        let f = |v: V| {
            let q = own(flat(v - s.com));
            format!("{:.2},{:.2}", q.x, q.z)
        };
        let a = |i: usize| tissue::angles(w, rig, i).x;
        let l = |i: usize| format!("{:.0}/{:.0}", v[15 + 2 * i], v[16 + 2 * i]);
        eprintln!(
            "  {:?} {:.1} com {:.2} speed {} | knee {} {} | ankle {}^{:.2} {}^{:.2} | hand {}^{:.2} {}^{:.2} | hipy {:.2} shouldery {:.2} pelvis {:.2} chest {:.2} | hips {:.1} {:.1} knee {:.1} {:.1} | arm {:.2} {:.2} | accel ask {:.1},{:.1} give {:.1},{:.1} real {:.1},{:.1} | turn ask {:.0},{:.0} give {:.0},{:.0} | hand {} {} knee {} {} foot {} {}",
            self.stage,
            self.time,
            s.com.y,
            f(s.com + s.vel),
            f(s.knees[0]),
            f(s.knees[1]),
            f(s.ankles[0]),
            s.ankles[0].y,
            f(s.ankles[1]),
            s.ankles[1].y,
            f(s.fists[0]),
            s.fists[0].y,
            f(s.fists[1]),
            s.fists[1].y,
            (s.hips[0].y + s.hips[1].y) / 2.,
            (s.shoulders[0].y + s.shoulders[1].y) / 2.,
            (s.pelvis * V::Y).y.acos(),
            s.up().acos(),
            a(10),
            a(13),
            a(11),
            a(14),
            (s.fists[0] - s.shoulders[0]).dot(s.ahead),
            (s.fists[1] - s.shoulders[1]).dot(s.ahead),
            v[0],
            v[2],
            v[3],
            v[5],
            v[6],
            v[8],
            v[9],
            v[11],
            v[12],
            v[14],
            l(0),
            l(1),
            l(2),
            l(3),
            l(4),
            l(5)
        );
    }

    fn judge(&mut self, s: &Sense, rig: &Rig, net: Option<&net::RollNet>) {
        let shoulder = s.shoulders[0].y.min(s.shoulders[1].y);
        let hip = s.hips[0].y.min(s.hips[1].y);
        let feet = s.load[LEFT_FOOT] + s.load[RIGHT_FOOT];
        let done = match self.stage {
            Stage::Roll if self.over => true,
            Stage::Roll if self.otherwise() => {
                s.face() < knob(430, -0.74) && (s.pelvis * V::Z).y < knob(431, -0.48)
            }
            Stage::Roll => s.face() < -0.35,
            Stage::Sit => Self::seated(s),
            Stage::Squat => hip > knob(349, 0.644) * s.leg && feet > 0.8,
            Stage::Press if self.came => {
                s.knee_load() > 0.4 && shoulder > 0.42 * s.arm && hip > 0.36 * s.leg && s.face() < 0.
                    && (s.chest * V::X).y.abs() < knob(481, 0.55) && self.turning.abs() < knob(482, 0.8)
            }
            Stage::Press => s.knee_load() > 0.4 && shoulder > 0.42 * s.arm && hip > 0.36 * s.leg && s.face() < 0.,
            Stage::Pike => hip > knob(55, 0.5734) * s.leg && feet > 0.25,
            // The trunk has come up far enough for a foot to fit in front.
            Stage::Kneel => {
                let near = |k: usize| (s.fists[k] - s.shoulders[k]).dot(s.ahead) < knob(133, 0.25) * s.arm;
                (s.pelvis * V::Y).y.acos() < knob(102, 0.75)
                    && s.vel.length() < knob(123, 0.5)
                    && s.vel.dot(s.yaw * V::X).abs() < knob(149, 0.2)
                    && (near(0) && near(1) || self.time > knob(156, 0.8))
                    && self.reach.is_none()
            }
            Stage::Step => {
                let foot = LEGS[self.front] + 2;
                self.swing > self.pass() && s.load[foot] > knob(142, 0.2)
            }
            Stage::Lunge => {
                hip > if self.settles { knob(394, 0.62) } else { knob(122, 0.65) } * s.leg
                    && feet > 0.8 && Self::beyond(s, self.front) < knob(135, 0.05)
            }
            // Both feet close enough under the body to carry it alone.
            Stage::Walk => {
                // A child that already rests on its feet does not wait for the last few cm. With
                // the head of a baby it would only run after it and fall again.
                let rests = s.top > 0. && feet > 0.8 && s.vel.length() < 0.15;
                let near = knob(56, 0.1265) + if rests { 0.1 * (7. - rig.neck).clamp(0., 1.) } else { 0. };
                feet > 0.5 && (0..2).all(|k| Self::behind(s, k) < near)
            }
        };
        #[cfg(feature = "tune")]
        if matches!(self.stage, Stage::Press | Stage::Pike | Stage::Walk) && (self.time * HZ as f32) as u32 % 18 == 0 {
            tune::trace!(
                "   {:?} {:.2} side {} face {:.2} upright {:.2} chest x {:.2} pelvis z {:.2} x {:.2} | shoulder {:.2} {:.2} hips {:.2} {:.2} com {:.2} | {}",
                self.stage, self.time, self.side, s.face(), s.up(), (s.chest * V::X).y, (s.pelvis * V::Z).y, (s.pelvis * V::X).y,
                s.shoulders[0].y, s.shoulders[1].y, s.hips[0].y, s.hips[1].y, s.com.y,
                (0..N).filter(|&i| s.load[i] > 0.03).map(|i| format!("{i}:{:.0}", s.load[i] * 100.)).collect::<Vec<_>>().join(" ")
            );
        }
        self.held = if done { self.held + DT } else { 0. };
        // Change the dwell only while the original support test holds.
        // Losing that support resets the dwell exactly as before.
        let dwell = if done && matches!(self.stage, Stage::Squat | Stage::Lunge) {
            match net {
                Some(n) if n.learned() => self.policy.dwell(n.handover(s, self.stage)),
                Some(n) => n.handover(s, self.stage),
                None => 0.08,
            }
        } else {
            0.08
        };
        if self.held > dwell {
            match self.stage {
                Stage::Roll => self.enter(Stage::Press),
                Stage::Sit => self.enter(Stage::Squat),
                Stage::Squat => {
                    self.ready = true;
                    tune::trace!("READY without crouching {:.2} s, hips {hip:.2} m", self.time);
                }
                Stage::Press if knob(99, 1.) > 0. => self.enter(Stage::Kneel),
                Stage::Press => self.enter(Stage::Pike),
                Stage::Kneel => {
                    // The knee with less weight on it.
                    let on = LEGS.map(|l| s.load[l] + s.load[l + 1] + s.load[l + 2]);
                    self.front = usize::from(on[1] < on[0]);
                    self.from = s.ankles[self.front];
                    self.enter(Stage::Step);
                }
                Stage::Step => {
                    tune::trace!(
                        "STEP foot {} {:.2} m ahead",
                        self.front,
                        (s.ankles[self.front] - self.from).dot(s.ahead)
                    );
                    self.enter(Stage::Lunge);
                }
                Stage::Lunge => {
                    self.ready = true;
                    tune::trace!("READY {:.2} s, hips {hip:.2} m", self.time);
                }
                Stage::Pike => self.enter(Stage::Walk),
                Stage::Walk => self.ready = true,
            }
            return;
        }
        // Still short of the feet with the arms at full reach: the rear one comes too.
        if self.stage == Stage::Lunge
            && self.time > knob(143, 0.7) - self.much * knob(612, 0.15)
            && Self::beyond(s, self.front) > knob(144, 0.08)
            && hip < 0.7 * s.leg
            && feet > 0.3
        {
            let rear = 1 - self.front;
            self.swaps += 1;
            if self.heavy && self.swaps > 2 {
                self.swaps = 0;
                self.enter(Stage::Pike);
                return;
            }
            self.enter(Stage::Step);
            self.front = rear;
            self.from = s.ankles[rear];
            return;
        }
        // Tipping back over the one hand it stands on, a very heavy body stops pushing and
        // drops onto its front again, instead of falling on its back and starting over.
        let tips = self.stage == Stage::Press
            && self.vast()
            && self.began > 0.
            && self.relapses < knob(636, 2.) as u32
            && s.up() < 0.5
            && s.face() > knob(637, -0.3)
            && self.turning > 0.5;
        if tips {
            tune::trace!("   BACK {:.2} s, face {:.2}, speed {:.2}", self.time, s.face(), self.turning);
            self.side = if (s.chest * V::X).y < 0. { 1. } else { -1. };
            self.came = true;
            self.relapses += 1;
            (self.time, self.began, self.held) = (0., 0., 0.);
            return;
        }
        // Lost what this stage stands on.
        let back = match self.stage {
            Stage::Roll => self.time > if self.otherwise() { 7. } else { 2. },
            Stage::Sit => false,
            Stage::Squat => s.face() > 0.6 || s.up() < -0.5 || hip < 0.16 && self.time > 1.,
            Stage::Press if self.came => s.face() > if self.began > 0. { 0. } else { 0.35 } && s.up() < 0.5,
            Stage::Press if self.otherwise() => s.face() > 0.35 && s.up() < 0.5,
            Stage::Press => s.face() > 0. && s.up() < 0.5,
            Stage::Kneel | Stage::Step | Stage::Lunge => hip < 0.25 * s.leg || s.up() < -0.7,
            Stage::Pike | Stage::Walk => s.face() > -0.1 && s.up() < 0.4 || hip < 0.25 * s.leg,
        };
        if back || self.time > if self.stage == Stage::Walk { 6. } else if self.stage == Stage::Roll && self.otherwise() { 7. } else if self.otherwise() { 4. } else { 3. } {
            self.setback = true;
            self.tries += 1;
            self.swaps = 0;
            // Try over the other side only when this one led nowhere.
            let over = if self.otherwise() { 0.3 } else { 0.8 };
            if self.stage == Stage::Roll && s.face() > over {
                self.side = -self.side;
            }
            self.enter(if s.face() < -0.35 {
                Stage::Press
            } else if self.sits && s.face() > knob(286, 0.6) && !self.otherwise() {
                Stage::Sit
            } else {
                Stage::Roll
            });
        }
    }
    /// Whether this try takes the heavy body's way up. One that is as strong as it is
    /// heavy first tries it like everybody else.
    fn otherwise(&self) -> bool {
        self.heavy && (self.burden > 1.1 || self.tries % 2 == 1)
    }
    /// So heavy for its strength that a trunk off its side cannot be pushed level any more:
    /// a fat body from about 145 kg on.
    fn vast(&self) -> bool {
        self.much > 0.5
    }
    /// A setting of the roll: the one everybody uses, or the one for a heavy body. Every
    /// third swing goes the usual way, what did not work twice will not work again.
    fn way(&self, usual: f32, heavy: f32) -> f32 {
        let usually = self.burden > 1.1 && (self.tries + self.swings) % 3 == 2;
        if self.otherwise() && !usually { heavy } else { usual }
    }
    /// Seconds in which the foot comes through under the body. On one foot and two hands a
    /// heavy body sinks sooner, so it steps quicker and lower.
    fn pass(&self) -> f32 {
        knob(110, 0.5) - self.much * knob(609, 0.15)
    }
    /// Push for each metre that the hips are too low, as a share of the weight.
    fn steady(&self) -> f32 {
        knob(116, 2.) + self.much * knob(611, 2.)
    }
    /// Nobody gives all at once. After every failed try a body with too much weight for
    /// its strength strains harder, at most until each kilogram has as much behind it
    /// as in the normal body.
    fn strain(&self) -> f32 {
        if !self.heavy {
            return 1.;
        }
        let most = self.burden.clamp(1., 1.7);
        (1. + (2. + self.tries as f32) * 0.2).min(most)
    }
    /// The hands stay under the shoulders while these go up and back, one at a time.
    fn follow(&mut self, s: &Sense) {
        if let Some((k, t, _)) = &mut self.reach {
            *t += DT;
            if *t > knob(71, 0.2596) + 0.05 {
                self.planted[*k] = None;
                self.reach = None;
                self.rested = 0.;
            }
            return;
        }
        self.rested += DT;
        let gap = |k: usize| (s.fists[k] - s.shoulders[k]).dot(s.ahead);
        let k = usize::from(gap(1) > gap(0));
        // Between the other hand and the knee on its own side the body will not tip.
        let safe = Self::inside(s, s.knees[k], 1 - k, k) > knob(158, 0.02);
        if gap(k) > knob(104, 0.12) * s.arm && safe && self.rested > 0.1 && s.load[ARMS[1 - k] + 2] > 0.05 {
            self.reach = Some((k, 0., s.fists[k]));
        }
        // Not safe yet: lean over to the other side first.
        self.next = (gap(k) > knob(104, 0.12) * s.arm && self.reach.is_none()).then_some(k);
    }

    fn kneel(&mut self, s: &Sense, w: &PhysicsWorld, rig: &Rig) -> ([V; N], V, V, f32) {
        let mut goal = [V::ZERO; N];
        self.follow(s);
        self.hands(s, &mut goal, 0.2, 0.);
        // A round back lets the hips come up while the hands stay down.
        goal[WAIST] = V::X * 0.6;
        goal[CHEST] = V::X * 0.45;
        goal[HEAD] = -V::X * 0.4;
        for k in 0..2 {
            self.kneeling(s, &mut goal, k, knob(105, 0.));
        }
        let knees = flat(s.knees[0] + s.knees[1]) * 0.5;
        let hands = match self.reach {
            Some((k, ..)) => flat(s.fists[1 - k]),
            None => flat(s.fists[0] + s.fists[1]) * 0.5,
        };
        let mut center = knees.lerp(hands, knob(106, 0.35));
        if let Some(k) = self.next {
            let line = flat(s.fists[1 - k]) - knees;
            center = knees + line * knob(157, 0.35);
        }
        let mut push = self.toward(s, center);
        push.y =
            s.weight * (1. + 0.8 * (knob(107, 0.62) * s.leg - s.com.y) - 0.3 * s.vel.y).clamp(0.7, 1.3);
        let spin = self.trunk(s, w, rig, knob(108, 0.55), 0.9, 400.);
        (goal, push, spin, 1.)
    }

    /// How far the body is inside the edge from `f` to hand `h`, seen from the
    /// side that keeps carrying when the limb on side `k` lifts.
    fn inside(s: &Sense, f: V, h: usize, k: usize) -> f32 {
        let line = flat(s.fists[h] - f).normalize_or(s.ahead);
        let out = line.cross(V::Y);
        let side = s.yaw * V::X * if k == 0 { 1. } else { -1. };
        (s.com - f).dot(out * -out.dot(side).signum())
    }
    /// How far the body will come to rest in front of the toes of foot `k`.
    fn beyond(s: &Sense, k: usize) -> f32 {
        let toes = s.ankles[k] + s.ahead * 0.16;
        let drift = s.vel * (s.com.y.max(0.3) / 9.81).sqrt();
        (s.com + drift - toes).dot(s.ahead)
    }

    /// Leg that reaches from where the hip should be to its own foot, sole level as
    /// far as the ankle allows.
    fn stand_on(
        s: &Sense,
        w: &PhysicsWorld,
        rig: &Rig,
        goal: &mut [V; N],
        k: usize,
        hip: V,
        foot: V,
        most: f32,
    ) {
        let leg = LEGS[k];
        let [thigh, shin] = pose::leg_ik(s.yaw, s.yaw.inverse() * (foot - hip), 0.25 * s.leg, s.frame.legs());
        goal[leg] = short_arc(s.pelvis.inverse() * thigh);
        goal[leg + 1] = V::X * short_arc(thigh.inverse() * shin).x;
        let now = *w.bodies[rig.body[leg + 1]].rotation();
        goal[leg + 2] = V::X * short_arc(now.inverse() * s.yaw).x.clamp(-most, 0.6);
    }

    fn step(&mut self, s: &Sense, w: &PhysicsWorld, rig: &Rig) -> ([V; N], V, V, f32) {
        let mut goal = [V::ZERO; N];
        self.hands(s, &mut goal, 0.2, 0.);
        goal[WAIST] = V::X * 0.6;
        goal[CHEST] = V::X * 0.45;
        goal[HEAD] = -V::X * 0.3;
        let (k, other) = (self.front, 1 - self.front);
        let side = s.yaw * V::X * if k == 0 { 1. } else { -1. };
        let hip = (s.hips[0].y + s.hips[1].y) * 0.5;
        let lift = (knob(107, 0.6) * s.leg - hip).clamp(-0.05, 0.12);
        // First the hips go up over the toes and the weight leaves the leg, then it
        // comes through under the body.
        let inside = Self::inside(s, s.ankles[other], k, k);
        if self.swing == 0. {
            let clear = hip > knob(109, 0.54) * s.leg && inside > knob(111, 0.05);
            if clear || self.time > knob(154, 1.) {
                self.swing = DT;
                self.from = s.ankles[k];
            }
        } else {
            self.swing += DT;
        }
        let u = (self.swing / self.pass()).clamp(0., 1.);
        Self::stand_on(
            s,
            w,
            rig,
            &mut goal,
            other,
            s.hips[other] + V::Y * lift,
            self.stood[other],
            0.35,
        );
        if self.swing > 0. {
            let mut to = flat(s.com) + side * 0.1 + s.ahead * knob(112, 0.0);
            to.y = ANKLE_Y - 0.03 * smooth(u * 2. - 1.);
            let mut at = self.from.lerp(to, smooth(u));
            at.y += (knob(113, 0.2) - self.much * knob(610, 0.08)) * (std::f32::consts::PI * u).sin();
            Self::stand_on(s, w, rig, &mut goal, k, s.hips[k], at, 0.6);
        } else {
            Self::stand_on(
                s,
                w,
                rig,
                &mut goal,
                k,
                s.hips[k] + V::Y * lift,
                self.stood[k],
                0.35,
            );
        }
        let hands = flat(s.fists[0] + s.fists[1]) * 0.5;
        let foot = flat(s.ankles[other]) - side * knob(106, 0.);
        let center = if u >= 1. {
            // Once the foot is down the weight goes over to it.
            (flat(s.ankles[k]) + s.ahead * 0.1).lerp(hands, knob(145, 0.))
        } else {
            foot.lerp(hands, knob(114, 0.6))
        };
        let mut push = self.toward(s, center);
        push.y = s.weight * (1. + self.steady() * lift - 0.4 * s.vel.y).clamp(0.7, 1.3);
        let spin = self.trunk(s, w, rig, knob(115, 0.65), 0.95, knob(139, 400.));
        (goal, push, spin, knob(119, 1.))
    }

    fn lunge(&mut self, s: &Sense, w: &PhysicsWorld, rig: &Rig) -> ([V; N], V, V, f32) {
        let mut goal = [V::ZERO; N];
        self.front = usize::from(Self::beyond(s, 1) < Self::beyond(s, 0));
        let (k, other) = (self.front, 1 - self.front);
        let hip = (s.hips[0].y + s.hips[1].y) * 0.5;
        // The hands shove the body back over the foot. Up only as fast as the weight
        // really comes over it.
        let sole = flat(s.ankles[k]) + s.ahead * (knob(117, 0.1) - self.much * knob(613, 0.06));
        let over = smooth(1. - Self::beyond(s, k) / knob(134, 0.12));
        let up = smooth((hip - 0.6 * s.leg) / 0.25);
        goal[WAIST] = V::X * 0.6 * (1. - up);
        goal[CHEST] = V::X * 0.45 * (1. - up);
        goal[HEAD] = -V::X * 0.25 * (1. - up);
        self.hands(s, &mut goal, 0.2, 0.);
        // Without haste. Thrown up from the knee the body arrives with a swing that the
        // feet, still far apart, cannot stop.
        let high = if self.settles { knob(393, 0.67) } else { knob(103, 0.75) };
        let aim = (0.62 + (high - 0.62) * over) * s.leg;
        let lift = (aim - hip).clamp(-0.05, 0.15);
        for n in 0..2 {
            Self::stand_on(
                s,
                w,
                rig,
                &mut goal,
                n,
                s.hips[n] + V::Y * lift,
                self.stood[n],
                0.35,
            );
        }
        let back = flat(s.ankles[other]) + s.ahead * 0.15;
        // Fore and aft over the front foot, sideways between the two.
        // The rear foot often carries nothing yet. Then only the front one can.
        let aside = if self.settles { knob(377, 0.25) } else { knob(155, 0.35) };
        let gap = back - sole;
        let across = s.yaw * V::X;
        let center = sole + gap * 0.1 + across * (gap.dot(across) * (aside - 0.1));
        let mut push = self.toward(s, center);
        push.y = s.weight * (1. + self.steady() * lift - 0.4 * s.vel.y).clamp(0.7, 1.3);
        let pitch = knob(120, 0.75) + (knob(121, 0.35) - knob(120, 0.75)) * up;
        let spin = self.trunk(s, w, rig, pitch, 0.95 * (1. - up), knob(139, 400.));
        (goal, push, spin, knob(119, 1.))
    }

    /// How far a foot is behind the center of mass.
    fn behind(s: &Sense, k: usize) -> f32 {
        (s.com - s.ankles[k]).dot(s.ahead) - SOLE_AHEAD
    }

    /// Stuck halfway over, a body with a belly does not push on against it. It swings
    /// back and comes again with the swing. True while it goes back.
    fn rock(&mut self, s: &Sense) -> bool {
        if !self.otherwise() {
            return false;
        }
        let turned = 2. - (s.pelvis * V::Z).y - s.face();
        if self.back > 0. {
            self.back += DT;
            if self.back > 0.45 {
                self.back = 0.;
                self.swings += 1;
                self.wide = false;
                self.began = self.time - 0.25;
                (self.best, self.since) = (turned, self.time + 0.6);
            }
        } else if turned > self.best + 0.03 {
            (self.best, self.since) = (turned, self.since.max(self.time));
        } else if self.time - self.since > 0.5 {
            if s.face() < -0.3 {
                self.over = true;
            } else {
                self.back = DT;
            }
        }
        self.back > 0.
    }

    /// Past its side: how the limbs lie while the trunk comes down onto the front.
    fn over(&self, s: &Sense, goal: &mut [V; N], late: f32) {
        let x = self.side;
        let far = usize::from(x > 0.);
        let near = 1 - far;
        let put = |goal: &mut V, to: V| *goal = goal.lerp(to, late);
        let f = arm_ik(V::new(-x * knob(462, 0.42), knob(463, 0.1), knob(464, 0.1)) * s.arm, &s.frame);
        put(&mut goal[ARMS[far]], f[0]);
        put(&mut goal[ARMS[far] + 1], f[1]);
        let n = arm_ik(V::new(x * knob(465, 0.43), knob(466, 0.04), 0.) * s.arm, &s.frame);
        put(&mut goal[ARMS[near]], n[0]);
        put(&mut goal[ARMS[near] + 1], n[1]);
        put(&mut goal[LEGS[near]], short_arc(Q::from_rotation_z(x * knob(468, 0.1)) * Q::from_rotation_x(knob(469, -0.42))));
        put(&mut goal[LEGS[near] + 1], V::X * knob(470, 0.7));
        put(&mut goal[LEGS[near] + 2], V::X * knob(471, 0.1));
        put(&mut goal[LEGS[far]], short_arc(Q::from_rotation_z(x * knob(472, 0.15))));
        put(&mut goal[LEGS[far] + 1], V::X * knob(474, 0.7));
        put(&mut goal[WAIST], V::new(knob(475, -0.25), 0.15 * x * knob(476, 1.45), 0.));
        put(&mut goal[CHEST], V::new(knob(477, 0.11), 0.4 * x * knob(476, 1.45), 0.));
    }

    fn roll(&mut self, s: &Sense, w: &PhysicsWorld, rig: &Rig) -> ([V; N], V, V, f32) {
        let mut goal = [V::ZERO; N];
        let back = self.rock(s);
        let time = self.time - self.began;
        // How far the hips have come round, 0 on the back, 1 on the side, 2 face down.
        let turned = 1. - (s.pelvis * V::Z).y;
        let far = usize::from(self.side > 0.);
        let near = 1 - far;
        let x = self.side;
        // Under the body a foot only lifts it into a bridge. The far one is set down
        // well out to the side first, there its push turns the hips.
        let across = flat(s.chest * V::Y).normalize_or_zero().cross(V::Y) * x;
        let out = (s.com - s.ankles[far]).dot(across);
        self.wide |= out > self.way(knob(87, 0.43), 0.51) || turned > 0.6 || time > self.way(knob(88, 0.77), 0.85);
        let step = if self.wide { 0. } else { 1. };
        // A flat chest cannot turn, a twist would only push the hips back. So the
        // hips lead, and the chest follows once they have come round.
        let follow = smooth((turned - self.way(knob(93, 0.08), 0.17)) / self.way(knob(94, 0.26), 0.23));
        let lead = if self.wide { self.way(knob(89, -0.8), -1.74) } else { 0. };
        let mut twist = x * (lead + (1. - lead) * follow);
        if back {
            twist = -x;
        }
        goal[WAIST] = V::Y * (0.15 * twist);
        goal[CHEST] = V::Y * (0.4 * twist);
        goal[HEAD] = V::new(0.4, 0.5 * x, 0.);
        // Arm and leg are thrown across, their swing starts the turn.
        let throw = if back { -0.5 } else { smooth((time - 0.45) / 0.25) };
        let reach = arm_ik(V::new(x * (0.45 * throw - 0.1), 0.05, 0.6 - 0.2 * throw) * s.arm, &s.frame);
        goal[ARMS[far]] = reach[0];
        goal[ARMS[far] + 1] = reach[1];
        // The far foot pushes first and then swings across.
        let over = smooth((turned - self.way(knob(77, 0.7321), 0.69)) / 0.35);
        // On the side the body balances on a line. The lower arm comes to the front
        // too, and its weight takes the body over.
        let tip = smooth((turned - self.way(knob(85, 2.0), 2.10)) / 0.3);
        let clear = arm_ik(V::new(x * 0.05, 0.6, 0.12).lerp(V::new(x * 0.1, 0.2, 0.55), tip) * s.arm, &s.frame);
        goal[ARMS[near]] = clear[0];
        goal[ARMS[near] + 1] = clear[1];
        // A bent leg in front would then prop the body up on its side.
        let long = smooth((self.way(knob(84, 0.1188), -0.03) - s.face()) / 0.3);
        // Until then the far foot stays planted and lifts its hip.
        let bridge = smooth((time - 0.3) / 0.25) * (1. - over) * (1. - step);
        let aside = 0.25 * over - self.way(knob(90, 0.58), 0.74) * (1. - over);
        let bend = 0.8 + self.way(knob(92, 0.8), 1.17) * step + 0.6 * over;
        let thigh = Q::from_rotation_z(x * aside)
            * Q::from_rotation_x(self.way(knob(78, 1.0991), 1.89) * bridge + 1.1 * long - bend);
        goal[LEGS[far]] = short_arc(thigh);
        goal[LEGS[far] + 1] = V::X * (1.7 - 0.8 * over - 0.6 * long + 0.2 * step);
        goal[LEGS[near]] = V::X * self.way(knob(86, 0.1528), 0.60);
        goal[LEGS[near] + 1] = V::X * 0.15;
        goal[LEGS[near] + 2] = V::X * 0.4;
        self.late = if self.otherwise() && !back {
            smooth((knob(461, 0.2) - s.face()) / 0.4)
        } else {
            0.
        };
        if self.late > 0. {
            self.over(s, &mut goal, self.late);
        }
        let long = flat(s.chest * V::Y).normalize_or_zero();
        let rate = (w.bodies[rig.body[CHEST]].angvel() + w.bodies[rig.body[PELVIS]].angvel())
            .dot(long)
            * 0.5;
        let pace = if back { -2. } else { self.way(knob(34, 4.5), 4.67) };
        let spin = long * ((x * pace - rate) * self.way(knob(35, 120.0), 185.80));
        let start = smooth((time - 0.2) / 0.3);
        // The floor carries a lying body. A limb that held all of it up would throw
        // it into the air.
        let high = (s.com.y - 0.245).max(0.) * self.way(knob(95, 5.), 0.46) + s.vel.y.max(0.) * 0.93;
        (
            goal,
            V::Y * (s.weight * (1. - high).max(0.) * (1. + (knob(478, 0.25) - 1.) * self.late)),
            spin * start,
            6.,
        )
    }

    /// Thigh `lift` ahead of vertical and the shin flat behind the knee.
    fn kneeling(&self, s: &Sense, goal: &mut [V; N], k: usize, lift: f32) {
        let mut thigh = s.yaw * Q::from_rotation_x(-lift);
        if self.came && self.stage == Stage::Press {
            // A heavy body kneels with its knees apart.
            let out = if k == 0 { 0.3 } else { -0.3 };
            thigh = s.yaw * Q::from_rotation_z(out) * Q::from_rotation_x(-lift);
        }
        goal[LEGS[k]] = short_arc(s.pelvis.inverse() * thigh);
        // The knee stays down and the shin rises just enough to tuck the toes.
        let flat = s.yaw * Q::from_rotation_x(knob(68, 2.1156));
        goal[LEGS[k] + 1] = V::X * short_arc(s.thighs[k].inverse() * flat).x.clamp(0.2, 2.1);
        goal[LEGS[k] + 2] = -V::X * 0.35;
    }
    /// Hands on the floor under the shoulders. A hand that carries stays put, and
    /// the arm stretches to lift the shoulder by `lift`.
    fn hands(&mut self, s: &Sense, goal: &mut [V; N], lift: f32, back: f32) {
        for (k, arm) in ARMS.into_iter().enumerate() {
            let out = s.yaw * V::X * if k == 0 { 1. } else { -1. };
            let under = flat(s.shoulders[k]) + out * 0.07 + s.ahead * (0.04 - back) + V::Y * 0.09;
            let hold = s.load[arm + 2] > 0.04;
            let far = |p: V| flat(p - under).length() > knob(63, 0.2987);
            // The other hand has to stay while this one moves.
            let alone = self.planted[1 - k].is_none();
            self.planted[k] = match self.planted[k] {
                Some(p) if hold && (alone || !far(p)) => Some(p),
                None if hold && !far(s.fists[k]) => Some(s.fists[k]),
                _ => None,
            };
            let mut to = self.planted[k].unwrap_or(under);
            // Higher than this the other hand no longer finds the floor.
            let lift = if self.stage >= Stage::Kneel {
                (knob(125, 0.7) * s.arm - s.shoulders[k].y).clamp(-0.05, lift)
            } else {
                lift
            };
            let mut lift = if self.planted[k].is_some() {
                lift
            } else if self.stage == Stage::Press {
                // A hand without weight reaches for the floor. On the other one alone a
                // heavy body tips back over to the side it came from.
                self.much * knob(635, 0.2)
            } else {
                0.
            };
            if let Some((hand, t, from)) = self.reach
                && hand == k
            {
                let u = (t / knob(71, 0.2596)).min(1.);
                to = from - s.ahead * (knob(72, 0.1103) * smooth(u));
                to.y = 0.09 + 0.09 * (std::f32::consts::PI * u).sin();
                lift = 0.;
            }
            let d = s.chest.inverse() * (to - s.shoulders[k] - V::Y * lift);
            [goal[arm], goal[arm + 1]] = arm_ik(d, &s.frame);
        }
    }
    /// Turn that brings the pelvis to `pitch`, with the back bowed by `round` more.
    fn trunk(&self, s: &Sense, w: &PhysicsWorld, rig: &Rig, pitch: f32, round: f32, kp: f32) -> V {
        let to = |a: f32, now: Q| short_arc(s.yaw * Q::from_rotation_x(a) * now.inverse());
        let lean = (to(pitch, s.pelvis) + to(pitch + round, s.chest)) * 0.5;
        let rate = (w.bodies[rig.body[CHEST]].angvel() + w.bodies[rig.body[PELVIS]].angvel()) * 0.5;
        // Each axis has its own limit, or a large bow leaves nothing against rolling.
        let most = V::splat(if self.stage >= Stage::Step {
            knob(138, 112.)
        } else {
            knob(54, 112.56)
        });
        // Righting a heavy trunk on its hands and knees takes as much more as it weighs.
        let grown = if self.stage < Stage::Step { 1. + (rig.heft - 1.) * self.much * knob(622, 1.) } else { 1. };
        let (kp, most) = (kp * grown, most * grown);
        let turn = (s.yaw.inverse() * lean * kp).clamp(-most, most);
        s.yaw * turn - rate * (kp * 0.12)
    }

    fn press(&mut self, s: &Sense, w: &PhysicsWorld, rig: &Rig) -> ([V; N], V, V, f32) {
        let mut goal = [V::ZERO; N];
        if self.came && self.began == 0. {
            // Half over, a belly holds the trunk up, and pushing now throws it back. It
            // sinks until it lies flat and the upper hand has come down.
            // A very heavy one has to lie really flat, and gives up on it sooner.
            let vast = self.vast();
            let wait = if vast { knob(638, 0.6) } else { knob(485, 2.) };
            let tilt = s.face().max((s.pelvis * V::Z).y + if vast { 0. } else { knob(492, -0.2) });
            let upper = s.fists[usize::from(self.side > 0.)].y;
            if self.time < wait && (tilt > knob(484, -0.85) || upper > 0.2) {
                self.planted = [None; 2];
                self.over(s, &mut goal, 1.);
                goal[HEAD] = V::X * -0.2;
                let long = flat(s.chest * V::Y).normalize_or_zero();
                let rate = (w.bodies[rig.body[CHEST]].angvel()
                    + w.bodies[rig.body[PELVIS]].angvel())
                .dot(long)
                    * 0.5;
                let spin = long * ((self.side * 3. - rate) * 185.8);
                return (goal, V::Y * (s.weight * knob(478, 0.25)), spin, 6.);
            }
            self.began = self.time;
            if vast && self.time >= wait {
                // What does not lie flat by then stays propped on one thigh, and its push
                // nearly always throws it over. It lets go, that lays it flat.
                self.slumps = true;
                return (goal, V::ZERO, V::ZERO, 6.);
            }
            // Flat on its front again. Out of breath it stays there and goes on later.
            self.setback |= self.relapses > 0;
        }
        // Off its side a wide trunk only gets pushed back over. It comes down flat first.
        let tilt = s.face().max((s.pelvis * V::Z).y);
        let settling = !self.came && self.otherwise() && self.time - self.began < 0.3 && tilt > -0.8 && self.time < 1.5;
        if settling {
            self.began = (self.time - 0.28).max(0.);
        }
        let start = smooth((self.time - self.began - if self.came { knob(491, 0.5) } else { 0.3 }) / 0.4);
        self.hands(s, &mut goal, 0.12 * start, 0.);
        if settling {
            // The arm underneath stays stretched past the head, or it props the body up.
            self.planted = [None; 2];
            for k in 0..2 {
                let x = if k == 0 { 1. } else { -1. };
                let low = s.shoulders[k].y < s.shoulders[1 - k].y;
                let to = if low { V::new(x * 0.1, 0.6, 0.12) } else { V::new(x * 0.3, 0.2, 0.45) };
                [goal[ARMS[k]], goal[ARMS[k] + 1]] = arm_ik(to * s.arm, &s.frame);
            }
        }
        goal[HEAD] = -V::X * 0.4;
        for k in 0..2 {
            self.kneeling(s, &mut goal, k, knob(36, -0.1106) * start);
            if start < 0.5 {
                goal[LEGS[k]] = V::ZERO;
                goal[LEGS[k] + 1] = V::X * 0.3;
                if self.came {
                    // Apart, or one knee comes to lie behind the other.
                    let out = if k == 0 { 1. } else { -1. };
                    goal[LEGS[k]] = short_arc(Q::from_rotation_z(out * knob(493, 0.4)));
                }
            }
        }
        if start >= 0.5 {
            // And with its knees further apart.
            goal[LEGS[0]].z += self.much * knob(634, 0.15);
            goal[LEGS[1]].z -= self.much * knob(634, 0.15);
        }
        let center = flat(s.knees[0] + s.knees[1] + s.fists[0] + s.fists[1]) * 0.25;
        let m = s.weight / 9.81;
        let push = V::Y
            * (s.weight + m * start * (8. * (knob(49, 0.3612) - s.com.y) - 3. * s.vel.y))
            + (flat(center - s.com) * 5. - flat(s.vel) * 3.) * (m * start);
        let spin = self.trunk(s, w, rig, 1.3, 0., 150.) * start;
        (goal, push, spin, 1.)
    }

    /// One hand at a time steps back toward the feet while the rest carries.
    fn crawl(&mut self, s: &Sense) {
        if let Some((k, t, _)) = &mut self.reach {
            *t += DT;
            if *t > knob(71, 0.2596) + 0.05 {
                self.planted[*k] = None;
                self.reach = None;
                self.rested = 0.;
            }
            return;
        }
        self.rested += DT;
        let toes = [0, 1].map(|k| (s.ankles[k] - s.com).dot(s.ahead));
        let gap = |k: usize| (s.fists[k] - s.com).dot(s.ahead) - toes[0].max(toes[1]);
        let k = usize::from(gap(1) > gap(0));
        if gap(k) < knob(74, 0.6284) - s.closer() {
            self.next = None;
            return;
        }
        // Lift one once the body is over the other hand and the feet. If the weight
        // will not leave this hand, the other one is the free one.
        let feet = flat(s.ankles[0] + s.ankles[1]) * 0.5;
        let on = |k: usize| {
            let line = flat(s.fists[1 - k]) - feet;
            let off = (flat(s.com) - feet).cross(line.normalize_or_zero()).y;
            off * if k == 0 { -1. } else { 1. }
        };
        let mut k = *self.next.get_or_insert(k);
        if self.rested > knob(81, 0.5) && on(1 - k) < on(k) && gap(1 - k) > knob(82, 0.5403) - s.closer() {
            k = 1 - k;
            self.next = Some(k);
        }
        let sure = on(k);
        if self.rested > 0.1
            && (sure < knob(75, 0.0496) || self.rested > knob(83, 1.055))
            && s.load[ARMS[1 - k] + 2] > 0.1
        {
            tune::trace!(
                "    hand {k} {:.2} s later, side {sure:.2}, from foot {:.2}",
                self.rested,
                gap(k)
            );
            self.reach = Some((k, 0., s.fists[k]));
            self.next = None;
        }
    }

    /// Hands and feet carry, the back is round and the hips are high.
    fn bear(&mut self, s: &Sense, w: &PhysicsWorld, rig: &Rig) -> ([V; N], V, V, f32) {
        let mut goal = [V::ZERO; N];
        // From here on the weight moves back over the feet.
        let part = if self.stage == Stage::Walk {
            smooth(self.time / knob(62, 0.5175))
        } else {
            0.
        };
        if self.stage == Stage::Walk && self.time > 0.6 {
            self.crawl(s);
        }
        self.hands(s, &mut goal, knob(79, 0.3), 0.15 * part);
        goal[WAIST] = V::X * 0.45;
        goal[CHEST] = V::X * knob(80, 0.5369);
        goal[HEAD] = -V::X * 0.3;
        let hip = (s.hips[0].y + s.hips[1].y) * 0.5;
        let lift = (knob(57, 0.8) * s.leg - hip).clamp(-0.05, 0.15);
        for (k, leg) in LEGS.into_iter().enumerate() {
            let up = s.hips[k] + V::Y * lift;
            // A foot without weight reaches for the floor.
            let reach = 0.12 * smooth((0.1 - s.load[leg + 2]) / 0.1);
            let d = s.yaw.inverse() * (s.ankles[k] - V::Y * reach - up);
            let [thigh, shin] = pose::leg_ik(s.yaw, d, 0.3 * s.leg, s.frame.legs());
            goal[leg] = short_arc(s.pelvis.inverse() * thigh);
            goal[leg + 1] = V::X * short_arc(thigh.inverse() * shin).x;
            let now = *w.bodies[rig.body[leg + 1]].rotation();
            // The heel comes up when the shin leans too far for a flat sole.
            goal[leg + 2] = V::X * short_arc(now.inverse() * s.yaw).x.clamp(-0.35, 0.6);
        }
        let hands = match self.reach.map(|r| r.0).or(self.next) {
            Some(k) => flat(s.fists[1 - k]),
            None => flat(s.fists[0] + s.fists[1]) * 0.5,
        };
        let feet = flat(s.ankles[0] + s.ankles[1]) * 0.5 + s.ahead * SOLE_AHEAD;
        let center = hands.lerp(feet, knob(58, 0.5082) + 0.5 * part);
        let mut push = self.toward(s, center);
        push.y = s.weight * (1. + knob(67, 2.0829) * lift - 0.4 * s.vel.y).clamp(0.6, 1.4);
        let spin = self.trunk(s, w, rig, knob(59, 1.647), 0.6, knob(64, 513.4382));
        (goal, push, spin, knob(65, 0.307))
    }
    /// Push that brings the center of mass to rest over `center`.
    fn toward(&self, s: &Sense, center: V) -> V {
        let omega2 = 9.81 / s.com.y.max(0.3);
        let capture = flat(s.com - center) + flat(s.vel) / omega2.sqrt();
        let firm = self.settles && self.stage == Stage::Lunge;
        let wish = capture * if firm { knob(378, 3.) } else { knob(38, 2.439) };
        let up = s.weight * (1. - 0.2 * s.vel.y).clamp(0.5, 1.4);
        // More than this only runs the arms and hips into their limits.
        let mass = s.weight / 9.81;
        V::Y * up
            + ((flat(s.com - center) - wish) * omega2).clamp_length_max(knob(53, 1.8842)) * mass
    }
}
