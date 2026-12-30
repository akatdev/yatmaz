//! Walking where the game asks to go. An example of an ordinary human stride says how
//! the legs, the hips and the arms move, and the muscles follow it. Where the foot comes
//! down and where the pressure under the standing one lies is worked out from the body as
//! it really moves. Nothing carries it: whoever stumbles here falls.
use super::*;
use crate::mind::{Mind, WHIMS};

/// From the ankle down to the sole, and to the tip and the heel of the boot.
const BELOW: f32 = 0.068;
const TIP: f32 = 0.2;
const HEEL: f32 = 0.084;

fn curve(table: &[f32], u: f32) -> f32 {
    let x = u.clamp(0., 1.) * (table.len() - 1) as f32;
    let i = (x as usize).min(table.len() - 2);
    table[i] + (table[i + 1] - table[i]) * (x - i as f32)
}

/// One foot after the other, or any number of them: a foot is only known by the place it
/// stands on and the one it goes to.
#[derive(Clone)]
pub(crate) struct Walk {
    /// Speed over the floor the body is at now on its way to the one asked for.
    pub pace: V,
    /// Foot that carries, or is about to.
    lead: usize,
    /// Seconds since the weight came onto it. Negative while it is still coming, None
    /// before the first step.
    time: Option<f32>,
    /// What `time` was as this step began.
    begun: f32,
    /// Seconds of shifting the weight before the first step.
    ready: f32,
    /// Speed the rest of the feet leave to be made up, see `land`.
    lag: V,
    /// How far off its course the body lately was as a foot took over, outward and ahead.
    /// Landing costs speed, and the feet learn to come down that much shorter.
    miss: V,
    /// Where the hips were as the last step began.
    from: V,
    /// Where the pressure was when the other foot came down.
    left: V,
    /// Steps taken.
    pub steps: u32,
    /// How this step differs from the usual one, `Mind::whims`, in the order of
    /// `taken::SPREAD`, and what the arms and the trunk have made of it by now: the swing
    /// of either arm, and leaning ahead and to the left.
    whim: [f32; WHIMS],
    ease: [f32; 4],
    /// How far each thigh really is ahead and how fast it moves on, in radians and seconds,
    /// as the arms feel it a moment later.
    thighs: [f32; 2],
    moves: [f32; 2],
}

/// Everything about a step that follows from the speed.
#[derive(Clone, Copy)]
struct Beat {
    /// Seconds from one landing to the next, and with both feet down.
    whole: f32,
    both: f32,
    /// Where on the sole the pressure begins and ends, from its middle, and when it is
    /// there: then the heel comes up and the body goes on over the tip.
    from: f32,
    to: f32,
    tip: f32,
}

impl Beat {
    fn of(speed: f32, slow: f32) -> Self {
        // People lengthen and quicken their steps together: 6.5 mm for each step a minute.
        let whole = (0.0065 * 60. / speed.max(0.1)).sqrt().min(knob(501, 0.5799) - knob(548, 0.1) * (speed - knob(549, 0.9)).max(0.)).max(knob(500, 0.4776)) * slow;
        let brisk = (speed / 1.2).min(1.);
        Self {
            whole,
            // The slower, the longer on both feet.
            both: whole * (knob(503, 0.2) + knob(630, 0.1571) * (1. - speed).max(0.) - (knob(695, 0.12) * (speed - 0.8)).clamp(0., 0.1)),
            from: -knob(504, 0.0407) * brisk,
            to: knob(502, 0.0843) * brisk,
            tip: whole * knob(510, 0.7931),
        }
    }
    /// Where the pressure of the lead foot should be `t` seconds after it took over, ahead
    /// of the middle of its sole.
    fn pressure(&self, t: f32) -> f32 {
        self.from + (self.to - self.from) * (t / self.tip).clamp(0., 1.)
    }
    /// Where the body will be heading at `end`, if it is heading for `x` at `t`: it falls
    /// away from the pressure as that rolls on, `omega` is how fast.
    fn falls(&self, omega: f32, x: f32, t: f32, end: f32) -> f32 {
        let turn = end.min(self.tip).max(t);
        let c = if t < self.tip { (self.to - self.from) / (self.tip * omega) } else { 0. };
        // The course is straight as long as the pressure moves at one speed.
        let x = self.pressure(turn) + c + (x - self.pressure(t) - c) * (omega * (turn - t)).exp();
        self.to + (x - self.to) * (omega * (end - turn)).exp()
    }
}

/// What the walk wants to know about the body.
pub(crate) struct Body {
    pub soles: [V; 2],
    pub ankles: [V; 2],
    pub load: [f32; 2],
    pub hip: V,
    pub speed: V,
    /// Where it would come to rest, see `Stand::update`, and how fast it falls.
    pub capture: V,
    pub omega: f32,
}

impl Walk {
    pub fn new(lead: usize, speed: V) -> Self {
        Self {
            pace: speed,
            lead,
            time: None,
            begun: 0.,
            ready: 0.,
            lag: V::ZERO,
            miss: V::new(0., 0., -knob(535, 0.0112)),
            from: V::ZERO,
            left: V::ZERO,
            steps: 0,
            whim: [0.; WHIMS],
            ease: [0.; 4],
            thighs: [0.; 2],
            moves: [0.; 2],
        }
    }
    fn room(&self) -> f32 {
        // Nor in the last steps before it stands, which are taken with care.
        let pace = self.pace.length();
        (1. - knob(594, 1.) * (pace - 0.9).max(0.)) * smooth(pace / knob(627, 0.5))
    }
    /// How far through the step the lead leg is, 0 as it takes the weight, 1 as it hands
    /// it on.
    fn part(&self, beat: Beat) -> f32 {
        self.time.map_or(0., |t| t / beat.whole)
    }
}

impl Gait {
    /// Walk at `ask`, in m/s over the floor, from where it stands.
    pub fn set_off(&mut self, ask: V, load: [f32; 2]) {
        let Some(walk) = &mut self.walk else {
            if ask != V::ZERO && self.step.is_none() && self.planted > 0.2 {
                // The foot further back goes first, or the one with less on it.
                self.on = true;
                self.shift = None;
                self.walk = Some(Walk::new(usize::from(load[1] > load[0]), V::ZERO));
            }
            return;
        };
        // It walks where it faces, and comes round to where it is asked to go meanwhile.
        // The faster it goes the wider the bend, and the sharper the bend the slower.
        let mut goal = ask;
        if ask != V::ZERO {
            let way = self.yaw.inverse() * ask;
            let off = way.x.atan2(way.z);
            let rate = if walk.steps < knob(539, 1.) as u32 { 0. } else { knob(537, 0.5).min(knob(540, 0.2) / walk.pace.length().max(0.1)) * DT };
            self.heading += off.clamp(-rate, rate);
            self.yaw = Q::from_rotation_y(self.heading);
            let slow = 1. - (off.abs() / knob(538, 3.)).min(1.);
            // Weak legs do not go any faster, however they are asked.
            let ask = ask.length().min(knob(588, 1.7) - knob(589, 1.1) * self.frail);
            let ask = ask * (1. - knob(719, 0.55) * self.limp[0].max(self.limp[1]));
            goal = self.yaw * V::Z * ask.min(0.35 + (ask - 0.35).max(0.) * slow);
            walk.pace = self.yaw * V::Z * walk.pace.length();
        }
        // Weak legs neither push off nor brake as hard.
        let rate = knob(505, 0.7409) * (1. - knob(628, 0.7706) * self.frail.min(1.)) * DT;
        walk.pace += (goal - walk.pace).clamp_length_max(rate);
    }
    fn beat(&self) -> Beat {
        self.beat_on(self.walk.as_ref().map_or(0, |w| w.lead))
    }
    /// The step during which leg `lead` carries.
    fn beat_on(&self, lead: usize) -> Beat {
        let mut beat = Beat::of(self.walk.as_ref().map_or(0., |w| w.pace.length()) / self.frame.leg().sqrt(), self.slow * self.frame.leg().sqrt());
        // Weak legs take shorter and quicker steps, and like heavy ones they stay longer
        // on both feet. A heavy leg would swing slower by itself, but heavy people step as
        // often as others and not as far.
        let whole = (1. + self.whim(0) * knob(560, 0.5) * taken::SPREAD[0]) * (1. - knob(561, 0.08) * self.frail) * (1. - knob(624, 0.25) * self.plump);
        beat.whole *= whole;
        beat.tip *= whole;
        beat.both *= whole * (1. + knob(562, 0.3) * self.frail + knob(563, 0.2422) * self.plump);
        // The leg that hurts carries only as long as the other one needs to come forward, and
        // that one has to make up for it.
        let (own, other) = (self.limp[lead], self.limp[1 - lead]);
        if own + other > 0. {
            let share = 1. - knob(717, 0.3) * (1. - knob(875, 0.5) * self.stiff) * (own - other).max(0.) + knob(718, 0.2) * (other - own).max(0.);
            beat.whole *= share;
            beat.tip *= share;
        }
        beat
    }
    /// How much this step strays from the usual one. In a hurry there is no room for it.
    fn whim(&self, i: usize) -> f32 {
        self.walk.as_ref().map_or(0., |w| w.whim[i] * w.room())
    }
    /// Feel where the legs really are.
    pub fn sense(&mut self, thighs: [Q; 2]) {
        let yaw = self.yaw.inverse();
        let Some(walk) = &mut self.walk else { return };
        // The arm on the other side goes ahead with the leg in the air.
        let (over, room) = (walk.lead, walk.room());
        let left = if over == 0 { -1. } else { 1. };
        let own = |k: usize| if k == over { 4 } else { 5 };
        let to = [
            walk.whim[own(0)] * taken::SPREAD[own(0)],
            walk.whim[own(1)] * taken::SPREAD[own(1)],
            walk.whim[6] * taken::SPREAD[6],
            walk.whim[7] * taken::SPREAD[7] * left,
        ];
        for (now, to) in walk.ease.iter_mut().zip(to) {
            *now += (to * room * knob(580, 0.7) - *now) * DT / knob(620, 0.25);
        }
        for (k, q) in thighs.into_iter().enumerate() {
            let down = yaw * q * -V::Y;
            let late = down.z.atan2(-down.y) - walk.thighs[k];
            let time = knob(565, 0.03);
            walk.thighs[k] += late * DT / time;
            walk.moves[k] += (late / time - walk.moves[k]) * DT / knob(566, 0.04);
        }
    }
    /// How far ahead of the middle of its sole the body has to be heading as the lead foot takes
    /// over, for all steps to be like this one.
    fn ahead(&self, beat: Beat, omega: f32, side: f32) -> V {
        let grow = (omega * beat.whole).exp();
        let pace = self.yaw.inverse() * self.walk.as_ref().map_or(V::ZERO, |w| w.pace + w.lag);
        if self.limp != [0.; 2] {
            // Every other step is like this one, and those between are like each other.
            let after = self.beat_on(usize::from(side < 0.));
            let g = (omega * after.whole).exp();
            let wide = side * (knob(506, 0.2444) + knob(567, 0.08) * self.frail + knob(568, 0.1001) * self.plump);
            let [now, then] = [beat, after].map(|b| pace * b.whole - V::Z * b.falls(omega, 0., 0., b.whole));
            return (V::X * (wide * (g - 1.)) + now * g + then) / (grow * g - 1.);
        }
        let far = pace * beat.whole;
        V::new(
            side * (knob(506, 0.2444) + knob(567, 0.08) * self.frail + knob(568, 0.1001) * self.plump) / (grow + 1.) + far.x / (grow - 1.),
            0.,
            (far.z - beat.falls(omega, 0., 0., beat.whole)) / (grow - 1.),
        )
    }

    /// One tick of walking. Returns where the pressure should be and how far the body is
    /// off the course that it should be on.
    pub fn stride(&mut self, b: &Body, mind: &mut Mind) -> (V, V) {
        let beat = self.beat();
        let yaw = self.yaw;
        let lead = self.walk.as_ref().unwrap().lead;
        // The other foot is on this side of the lead one.
        let side = if lead == 0 { -1. } else { 1. };
        let ahead = self.ahead(beat, b.omega, side);
        let next = self.ahead(self.beat_on(1 - lead), b.omega, -side);
        let walk = self.walk.as_mut().unwrap();
        self.planted += DT;
        let Some(t) = walk.time else {
            // The weight goes over to the lead foot before the other one can leave.
            walk.ready += DT;
            let goal = b.soles[lead] + yaw * V::new(ahead.x, 0., ahead.z * 0.5);
            let error = b.capture - goal;
            let local = yaw.inverse() * error;
            if local.x * side < knob(507, 0.02) && walk.ready > 0.15 {
                walk.begun = beat.both * 0.5;
                walk.time = Some(walk.begun);
                walk.from = b.hip;
                walk.left = goal;
                self.lift(lead, b);
            }
            return (goal, error);
        };
        let t = t + DT;
        walk.time = Some(t);
        let here = V::Z * beat.pressure(t);
        // Course of the body while the pressure rolls along the sole.
        let course = V::new(ahead.x * (b.omega * t).exp(), 0., if t < 0. {
            ahead.z + (ahead.z - beat.from) * ((b.omega * t).exp() - 1.)
        } else {
            beat.falls(b.omega, ahead.z, 0., t)
        });
        let mut center = b.soles[lead] + yaw * here;
        let error = b.capture - b.soles[lead] - yaw * course;
        if t < beat.both * 0.5 {
            center = walk.left.lerp(b.soles[lead] + yaw * here, smooth((t / beat.both + 0.5).max(0.)));
        } else if self.step.is_none() {
            let off = yaw.inverse() * error;
            // The slower it goes the more each landing counts for the next.
            walk.miss += V::new(off.x * side, 0., off.z) * knob(536, 0.2211) * (1. - (walk.pace.length() / 1.2).min(1.));
            walk.miss = walk.miss.clamp_length_max(0.15);
            self.lift(lead, b);
        }
        let miss = self.walk.as_ref().unwrap().miss;
        // Where the body will be heading when the next foot has taken over.
        let left = (beat.whole - t).max(0.);
        let local = yaw.inverse() * (b.capture - b.soles[lead]);
        let end = V::new(local.x * (b.omega * left).exp(), 0., beat.falls(b.omega, local.z, t.max(0.), beat.whole.max(t)));
        // The next step begins the same way, mirrored.
        let mut land = end - next + V::new(-miss.x * side, 0., miss.z);
        let hip = yaw.inverse() * (b.hip + b.speed * left - b.soles[lead]);
        // No foot comes down exactly where it was meant to.
        let long = self.walk.as_ref().unwrap().pace.length() * beat.whole;
        land.z += self.whim(1) * knob(569, 0.08) * taken::SPREAD[1] * long;
        land.x += self.whim(2) * side * knob(571, 0.15) * taken::SPREAD[2];
        land.z = land.z.clamp(hip.z - 0.45 * self.frame.leg(), hip.z + 0.5 * self.frame.leg());
        land.x = side * (land.x * side).clamp(knob(508, 0.13), 0.6);
        self.swing(beat, b.soles[lead], land);
        let total = beat.whole - beat.both;
        let Some(s) = &self.step else {
            return (center, error);
        };
        let touching = b.load[s.leg] > 30.;
        if touching && s.time > 0.06 && s.time < total * 0.6 {
            tune::trace!("    scuff {} u {:.2} load {:.0} ankle {:.3} aim {:.3}", s.leg, s.time / total, b.load[s.leg], b.ankles[s.leg].y, self.aim.y);
        }
        if (touching && s.time > total * 0.6) || s.time > total + 0.25 {
            tune::trace!(
                "  walk land {} t {:.2}/{total:.2} aim {:.2?} foot {:.2?} speed {:.2} off {:.2?}",
                s.leg, s.time,
                (s.to + yaw * V::Z * SOLE_AHEAD).to_array(),
                b.soles[s.leg].to_array(),
                b.speed.length(),
                (yaw.inverse() * error).to_array()
            );
            self.landings[0] += flat(b.soles[s.leg] - s.to - yaw * V::Z * SOLE_AHEAD).length();
            self.landings[1] += s.time - total;
            let walk = self.walk.as_mut().unwrap();
            // What the body did over this step against what was asked: the next ones make
            // up for a part of it.
            let real = (b.hip - walk.from) / (t - walk.begun).max(0.2);
            if walk.steps > 1 {
                walk.lag = (walk.lag + (walk.pace - flat(real)) * knob(509, 0.3378) * (1. - knob(547, 0.0221) * ((walk.pace.length() - 0.4) / 0.5).clamp(0., 1.))).clamp_length_max(0.3);
            }
            walk.from = b.hip;
            walk.left = center;
            walk.lead = s.leg;
            // A foot that came down too soon waits for the body, one that is late makes haste:
            // from the wrong moment on, the body would be behind its course all step long.
            // Slow and weak ones rather begin every step anew.
            let early = (t - beat.whole + beat.both * 0.5).clamp(-0.1, 0.05);
            let share = (knob(690, 0.3) + knob(693, 1.4) * (walk.pace.length() - 0.7)).clamp(0., 1.) * (1. - knob(694, 2.5) * self.frail).max(0.);
            walk.begun = early * share - beat.both * 0.5;
            walk.time = Some(walk.begun);
            walk.steps += 1;
            walk.whim = mind.whims();
            self.step = None;
            self.planted = 0.;
            let still = flat(b.speed).length() < knob(520, 0.2885);
            if self.walk.as_ref().is_some_and(|w| w.pace == V::ZERO) && still {
                self.walk = None;
            }
        }
        (center, error)
    }

    fn lift(&mut self, lead: usize, b: &Body) {
        let leg = 1 - lead;
        self.count += 1;
        self.urgency = 0.;
        self.step = Some(Step {
            reach: V::ZERO,
            stray: V::ZERO,
            turn: [self.heading; 2],
            leg,
            time: 0.,
            from: b.ankles[leg],
            to: b.ankles[leg],
            level: [self.floor[leg].0; 2],
            pass: V::ZERO,
            tidy: false,
        });
    }
    /// Lead the foot in the air to `land`, the middle of its sole from the one that stands.
    fn swing(&mut self, beat: Beat, stand: V, land: V) {
        let yaw = self.yaw;
        if let Some(s) = &mut self.step {
            s.time += DT;
            if beat.whole - beat.both - s.time > 0.05 {
                s.to = stand + yaw * (land - V::Z * SOLE_AHEAD);
            }
        }
    }

    /// Foot `k` still pushes from behind while the other one takes the weight over.
    pub fn pushes_off(&self, k: usize) -> bool {
        self.step.is_none() && self.walk.as_ref().is_some_and(|w| w.lead != k && w.time.is_some())
    }
    /// How far the heel of foot `k` should be up from the floor now, as an angle.
    pub fn heel(&self, k: usize) -> f32 {
        let beat = self.beat();
        let Some(walk) = &self.walk else { return 0. };
        let Some(t) = walk.time else { return 0. };
        // Seconds since this foot took over.
        let t = if k == walk.lead { t } else { t + beat.whole };
        let to = beat.whole + beat.both * 0.5;
        // As good as flat is flat: on the tip alone the foot could not hold the body.
        let flat = knob(623, 0.027);
        let up = (curve(&taken::HEEL, (t + knob(555, -0.034)) / to) - flat).max(0.) / (1. - flat);
        up * taken::grown(walk.pace.length())
    }

    /// Joint targets while walking, as in `legs`.
    pub fn stride_legs(
        &mut self,
        pelvis: &Pose,
        speed: V,
        shins: [Q; 2],
        boots: [Q; 2],
        ankles: [V; 2],
    ) -> [[Q; 3]; 2] {
        let yaw = self.yaw;
        let beat = self.beat();
        let swing = self.step.as_ref().map(|s| s.leg);
        let here = flat(pelvis.translation);
        let hips = [LEFT_LEG, RIGHT_LEG].map(|leg| yaw * self.frame.anchors(leg).0);
        let long = knob(511, 0.8817) * self.frame.leg();
        let reach = |k: usize| {
            let across = flat(here + hips[k] - ankles[k]).length_squared();
            ankles[k].y - hips[k].y + (long * long - across).max(0.25 * self.frame.leg().powi(2)).sqrt()
        };
        // A knee that hurts stays bent, and the body dips each time it comes over that leg.
        let reach = |k: usize| reach(k) - knob(720, 0.05) * (1. - self.stiff) * self.limp[k] * self.frame.leg();
        // The leg behind is about to leave and may rise onto its toes: the one in front
        // says how high the hips are.
        let spare = |k: usize| if self.pushes_off(k) { knob(541, 0.003) } else { 0. };
        self.height = (0..2).filter(|&k| swing != Some(k)).map(|k| reach(k) + spare(k)).fold(f32::MAX, f32::min);
        let laden = (self.laden / 0.15).min(1.);
        std::array::from_fn(|k| {
            let hip = pelvis.transform_point(self.frame.anchors(LEFT_LEG + 3 * k).0);
            if let Some(s) = self.step.as_ref().filter(|s| s.leg == k) {
                let total = beat.whole - beat.both;
                let u = (s.time + knob(512, 0.0504)) / total;
                let start = s.from.y - s.level[0];
                let grown = taken::grown(self.walk.as_ref().unwrap().pace.length());
                let pitch = curve(&taken::PITCH, u) * grown;
                let mut ankle = s.from.lerp(s.to, curve(&taken::ON, u / knob(557, 1.0266)));
                let high = (1. + knob(572, 1.2) * taken::SPREAD[3] * self.whim(3)).max(0.5);
                // Wherever the example says, neither tip nor heel may drag.
                let low = BELOW * pitch.cos() + if pitch > 0. { TIP * pitch.sin() } else { -HEEL * pitch.sin() };
                let clear = knob(553, 0.0215) * (u * 8.).min(1.).min((1. - u) * 8.).max(0.);
                let lift = (BELOW + curve(&taken::UP, u) * knob(558, 0.8375) * grown * high).max(low + clear);
                ankle.y = s.level[0] + start + (lift - start) * smooth(u / 0.25)
                    - (s.time - total).max(0.) * 0.8;
                // Around the standing leg, not through it.
                let side = if k == 0 { 1. } else { -1. };
                let past = yaw.inverse() * (ankle - ankles[1 - k]);
                let near = smooth((knob(523, 0.4) - past.z.abs()) / 0.15);
                ankle += yaw * V::X * side * (knob(524, 0.19) - past.x * side).max(0.) * near;
                self.aim = ankle;
                // The leg keeps up with the hips as they move on. Under a load it is ahead of
                // them and lands more bent, ready to take the weight.
                let hip = hip + speed * (knob(514, 0.0048) + knob(550, 0.0385) * laden);
                let [thigh, shin] = pose::leg_ik(yaw, yaw.inverse() * (ankle - hip), 0.3 * self.frame.leg(), self.frame.legs());
                return [
                    pelvis.rotation.inverse() * thigh,
                    thigh.inverse() * shin,
                    shins[k].inverse() * yaw * Q::from_rotation_x(pitch),
                ];
            }
            let hip = flat(hip + speed * knob(515, 0.)) + V::Y * (self.height + hips[k].y);
            let toe = boots[k] * V::Z;
            let boot = Q::from_rotation_y(toe.x.atan2(toe.z));
            let mid = yaw.slerp(boot, 0.5);
            let [thigh, shin] = pose::leg_ik(mid, mid.inverse() * (ankles[k] - hip), 0.3 * self.frame.leg(), self.frame.legs());
            [
                pelvis.rotation.inverse() * thigh,
                thigh.inverse() * shin,
                shins[k].inverse()
                    * Q::from_rotation_arc(V::Y, self.floor[k].1)
                    * boot
                    * Q::from_rotation_x(self.heel(k)),
            ]
        })
    }

    /// How the hips are turned and how fast they are turning, and what the trunk and the
    /// arms do meanwhile: angles of waist, chest, both shoulders and both elbows.
    /// `handed` is 1 for the left arm swinging more, -1 for the right.
    pub fn carriage(&self, handed: f32) -> (Q, f32, [(usize, V); 6]) {
        let beat = self.beat();
        let Some(walk) = &self.walk else { return (self.yaw, 0., [(0, V::ZERO); 6]) };
        let pace = walk.pace.length() / 1.2;
        let brisk = pace.min(1.3) * walk.time.map_or(0., |_| smooth((walk.steps as f32 + walk.part(beat).max(0.)) / 1.5));
        let grown = (brisk * 1.6).min(1.);
        // 1 as the left leg is far ahead, -1 with the right one.
        let sign = if walk.lead == 0 { 1. } else { -1. };
        // A wave that is highest `late` steps after the left foot has taken over.
        let part = std::f32::consts::PI * walk.part(beat).clamp(-0.2, 1.1);
        let wave = |late: f32| sign * (part - std::f32::consts::PI * late).cos();
        let carry = sign * (std::f32::consts::PI * walk.part(beat).clamp(0., 1.)).sin();
        // The hips turn the way the legs swing, and drop a little on the side in the air.
        let late = knob(598, -0.1596);
        let turn = -knob(516, 0.0743) * (1. - knob(625, 1.8) * self.frail.min(1.)) * grown;
        let rate = -turn * sign * (part - std::f32::consts::PI * late).sin() * std::f32::consts::PI / beat.whole;
        let turn = turn * wave(late);
        let list = knob(517, 0.02) * carry * brisk;
        let bow = knob(518, -0.0379) * brisk;
        let hips = self.yaw * Q::from_rotation_y(turn) * Q::from_rotation_z(list) * Q::from_rotation_x(bow);
        let free = 1. - knob(578, 0.9) * self.frail.min(1.);
        let arm = |k: usize| {
            // Along with the other leg, as far as that one really goes. The rest of the
            // swing is the arm's own weight. Everyone has an arm that swings more.
            let s = if k == 0 { 1. } else { -1. };
            let much = free * (1. + s * handed * knob(579, 0.12) + walk.ease[k]).max(0.2);
            // An arm is slow to follow, so it is sent where the leg is about to be.
            let soon = |k: usize| walk.thighs[k] + walk.moves[k] * knob(595, 0.18);
            let ahead = (soon(1 - k) - soon(k)) * knob(581, 0.68) * pace.min(1.2).powf(knob(599, 0.4)) * much;
            let raise = -(knob(519, 0.3) * ahead + knob(626, -0.05) * brisk);
            let bend = -(0.2 + 0.18 * brisk + knob(582, 0.15) * ahead.max(-0.6));
            (V::new(raise, 0., s * knob(533, 0.15)), V::new(bend, 0., 0.))
        };
        let ((l, a), (r, b)) = (arm(0), arm(1));
        let bow = bow + knob(583, 0.4917) * self.frail;
        // The shoulders come round after the hips, and the chest leans over to the leg that
        // carries.
        let twist = V::new(
            bow * 0.3 + walk.ease[2] * 0.5,
            knob(584, 0.03) * grown * wave(knob(615, 0.12)),
            -list * 0.6 - knob(629, 0.028) * grown * wave(knob(616, -0.2)) + walk.ease[3] * 0.5,
        );
        // The trunk goes over the leg that hurts as it carries: the hip then has less to hold.
        let twist = twist - V::Z * (knob(721, 0.14) * self.limp[walk.lead] * carry);
        (hips, rate, [(WAIST, twist), (CHEST, twist), (LEFT_ARM, l), (5, a), (RIGHT_ARM, r), (8, b)])
    }
}
