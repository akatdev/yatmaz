//! Steps of the untethered body. A step is only a moving target for the joint
//! muscles of the legs: the foot lands where the falling body is going to be.
//! Nothing here touches the world or knows about blows.
use super::*;
use pose::smooth;
use tune::knob;

pub(crate) mod taken;
pub(crate) mod walk;

/// From the ankle to the middle of the sole.
const SOLE_AHEAD: f32 = 0.058;
/// Share of leg strength that a step to regain balance costs after a blow.
pub(crate) const TIRE: f32 = 0.1;
/// Seconds to win back all strength, and the most that steps can take away.
const REST: f32 = 1.5;
/// Slack left in the muscles up to which the body still counts as shaken by a blow.
const SHAKEN: f32 = 0.03;
const MOST: f32 = 0.6;
/// Stances a body feels safe in, as the place of the left foot from the right one:
/// across and ahead. Whoever has just got up goes to the nearest.
const LIKED: [V; 3] = [V::new(0.3, 0., 0.), V::new(0.28, 0., 0.17), V::new(0.28, 0., -0.17)];

#[derive(Clone)]
pub(crate) struct Step {
    /// 0 left, 1 right.
    pub leg: usize,
    pub time: f32,
    from: V,
    to: V,
    /// Height of the ground where the foot left it and where it will land.
    level: [f32; 2],
    /// Detour around the standing leg, sideways or ahead.
    pass: V,
    /// Error of a clumsy foot, in the frame of the body.
    stray: V,
    /// Heading before and after the step.
    turn: [f32; 2],
    /// How far beyond the place that balance asks for, in the world.
    reach: V,
    /// Not to catch a fall: brings the foot back beside the other one.
    tidy: bool,
}
#[derive(Clone)]
pub(crate) struct Gait {
    pub step: Option<Step>,
    /// The feet have left the ordinary stance, so the legs follow them.
    pub on: bool,
    /// Seconds since both feet were planted.
    pub planted: f32,
    pub count: u32,
    pub yaw: Q,
    /// How far the trunk is still bowed on the way up from the floor.
    pub bow: f32,
    /// How much lower than standing the hips still are, in m. Shrinks to zero.
    pub crouch: f32,
    /// How far the knees give because of a wound, `Wounds::dip`.
    pub dip: f32,
    /// Tilt and turn of the pelvis meanwhile, seen from the body, `Wounds::slant`.
    pub slant: V,
    /// A step taken out of fright, `Wounds::startle`: where to, from where the foot stands, and
    /// with which leg. `None` once it is over, so that every hit has one at most.
    pub startle: Option<(V, usize)>,
    startled: bool,
    /// Turn of the trunk out of the upright, away from a fall that it fights against.
    pub tip: V,
    /// Which way the pelvis really faces now, and not where the steps mean to turn it.
    pub facing: f32,
    pub heading: f32,
    urgency: f32,
    /// `TIRE`, or what a lab trial asks for. 0 is off.
    pub tire: f32,
    /// Weight for each bit of strength, `Rig::burden`. More tires sooner.
    pub burden: f32,
    /// Its bones, as the rig has them.
    pub frame: Frame,
    /// What is carried next to one's own weight.
    pub laden: f32,
    /// How weak and slow it is, 0 for the normal character, and how much heavier.
    pub frail: f32,
    pub plump: f32,
    /// 0 to 1: weak or heavy ones keep the knee of a hurt leg straight. Bent it would have to
    /// carry them with muscles that they do not have.
    pub stiff: f32,
    /// Weight that the muscles have not grown along with, `Rig::excess`.
    pub excess: f32,
    /// How much each leg is spared because it hurts, `Wounds::limp`.
    pub limp: [f32; 2],
    /// How much wider than the normal body's two thighs are together, in m.
    pub thick: f32,
    /// How much longer than the normal leg this one takes to swing.
    pub slow: f32,
    /// How deep the feet sink in. They have to be lifted out before they can swing.
    pub deep: f32,
    /// Leg strength lost to such steps so far, 0 when rested.
    pub tired: f32,
    /// Height the pelvis should have over the feet that stand.
    pub height: f32,
    /// Height and slope of the ground under each foot.
    pub floor: [(f32, V); 2],
    /// Where the body would come to rest now.
    pub rest: V,
    /// Where the ankle of the swinging leg should be now, for the trace.
    pub aim: V,
    /// Foot about to be brought beside the other one, and for how long the weight has
    /// been moving off it.
    pub shift: Option<(usize, f32)>,
    /// Seconds that the body has stood quietly.
    quiet: f32,
    /// Up from the floor: it keeps facing one way and looks for one of the stances it
    /// likes. See `World::settles`.
    pub likes: bool,
    /// Fights for its balance with arms, trunk and quicker steps. See `World::catches`.
    pub catches: bool,
    /// Steady pull to one side as in a braking carriage, 0 to 1. There a small lean only grows.
    pub drawn: f32,
    /// On its way somewhere, see `gait/walk.rs`. Steps then follow each other by themselves.
    pub walk: Option<walk::Walk>,
    /// Sums over all landings: how far the foot came down from its place and how late.
    pub landings: [f32; 2],
}

impl Gait {
    pub fn new(forward: V) -> Self {
        Self {
            step: None,
            on: false,
            planted: 0.,
            count: 0,
            urgency: 0.,
            tire: TIRE,
            burden: 1.,
            frame: Frame::default(),
            laden: 0.,
            frail: 0.,
            plump: 0.,
            stiff: 0.,
            excess: 0.,
            limp: [0.; 2],
            thick: 0.,
            slow: 1.,
            deep: 0.,
            tired: 0.,
            rest: V::ZERO,
            aim: V::ZERO,
            likes: false,
            catches: false,
            drawn: 0.,
            walk: None,
            landings: [0.; 2],
            shift: None,
            quiet: 0.,
            floor: [(0., V::Y); 2],
            height: 1.,
            bow: 0.,
            crouch: 0.,
            dip: 0.,
            slant: V::ZERO,
            startle: None,
            startled: false,
            tip: V::ZERO,
            facing: 0.,
            yaw: Q::from_rotation_y(forward.x.atan2(forward.z)),
            heading: forward.x.atan2(forward.z),
        }
    }
    /// Strength comes back once both feet stand and the body is over them again.
    pub fn recover(&mut self, mind: &mut mind::Mind, outside: V) {
        if self.step.is_none() && self.planted > 0.25 && outside == V::ZERO {
            mind.steady();
            self.tired = (self.tired - DT / REST).max(0.);
        }
    }
    /// Pushed while it stands, and allowed to fight for its balance with the whole body.
    pub fn fights(&self) -> bool {
        self.catches && self.walk.is_none() && self.bow == 0. && self.crouch == 0.
    }
    /// Walks already, or stands quietly with its feet where it likes them.
    pub fn collected(&self) -> bool {
        self.walk.is_some() || !self.on || self.quiet > 1. && self.shift.is_none()
    }
    /// So small a lean, in m, the ankles, the trunk and the arms take back without a step.
    /// Weak or heavy ones cannot take back as much.
    fn spares(&self) -> f32 {
        knob(670, 0.05) * self.frame.leg() * (1. - self.frail) / self.burden.max(1.).powi(2)
    }
    /// 1 for a body strong enough to bring itself back from a foot that carries it alone, 0 for
    /// a weak one.
    fn firm(&self) -> f32 {
        (1. - knob(679, 2.) * self.frail).max(0.)
    }
    /// How the pelvis should be turned.
    pub fn upright(&self) -> Q {
        let up = self.yaw * Q::from_rotation_x(self.bow);
        let up = if self.slant == V::ZERO { up } else { up * Q::from_scaled_axis(self.slant) };
        if self.tip == V::ZERO { up } else { Q::from_scaled_axis(self.tip) * up }
    }
    /// What a leg has left to hold the body up.
    pub fn vigor(&self) -> f32 {
        1. - self.tired
    }
    fn duration(&self) -> f32 {
        if self.step.as_ref().is_some_and(|s| s.tidy) {
            return if self.likes { knob(386, 0.28) } else { knob(351, 0.35) };
        }
        // Low over the feet the body tips faster, so the step has to be quicker.
        let time = if self.likes {
            knob(379, 0.22) - self.excess * knob(601, 0.03)
        } else if self.fights() {
            knob(680, 0.24) + (knob(0, 0.2757) - knob(680, 0.24)) * self.drawn
        } else {
            knob(0, 0.2757)
        };
        // The further off balance, the longer the step takes. Whoever fights for it hurries.
        let hurry = if self.fights() { knob(653, 0.2) } else { knob(29, -0.2234) };
        self.slow * self.frame.leg().sqrt() * time * (1. - hurry * (self.urgency / 0.3).min(1.))
    }

    /// How far `capture` lies outside the ground both soles span together.
    pub fn outside(&self, soles: [V; 2], boots: [Q; 2], capture: V) -> V {
        let corner = |k: usize, n: usize| {
            let edge = V::new(
                if n.is_multiple_of(2) { 0.055 } else { -0.055 },
                0.,
                if n < 2 { 0.115 } else { -0.115 },
            );
            flat(soles[k] + boots[k] * edge)
        };
        let points: [V; 8] = std::array::from_fn(|i| corner(i / 4, i % 4));
        // An edge of the hull has every point on one side of it.
        let mut nearest: Option<V> = None;
        for a in points {
            for b in points {
                let along = b - a;
                if along.length_squared() < 1e-8 {
                    continue;
                }
                let out = V::new(along.z, 0., -along.x).normalize();
                if points.iter().any(|&p| (p - a).dot(out) > 1e-5) || (capture - a).dot(out) <= 0. {
                    continue;
                }
                let t = ((capture - a).dot(along) / along.length_squared()).clamp(0., 1.);
                let gap = capture - (a + along * t);
                if nearest.is_none_or(|n| gap.length() < n.length()) {
                    nearest = Some(gap);
                }
            }
        }
        nearest.map_or(V::ZERO, flat)
    }

    /// The nearest stance that it likes.
    fn liked(d: V) -> V {
        let far = |s: &V| (d - *s).length();
        LIKED.into_iter().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap()
    }

    /// Nobody stays with the feet wide apart once all is quiet. The weight goes over to
    /// one leg first, and only then can the other foot come beside it. `load` is what
    /// each foot carries, `wait` how long it has to be quiet before.
    pub fn tidy(&mut self, soles: [V; 2], ankles: [V; 2], load: [f32; 2], calm: bool, wait: f32) {
        self.quiet = if calm && self.on && self.step.is_none() {
            self.quiet + DT
        } else {
            0.
        };
        if wait == 0. || self.quiet < wait {
            self.shift = None;
            return;
        }
        let d = self.yaw.inverse() * (soles[0] - soles[1]);
        let Some((leg, time)) = &mut self.shift else {
            let off = if self.likes {
                (d - Self::liked(d)).length() > knob(375, 0.1)
            } else {
                d.z.abs() > knob(352, 0.17) || d.x > knob(353, 0.4) || d.x < 0.1
            };
            if off {
                // The foot with less on it. It is the easier one to free.
                self.shift = Some((usize::from(load[1] < load[0]), 0.));
            }
            return;
        };
        *time += DT;
        let (leg, time) = (*leg, *time);
        let total = (load[0] + load[1]).max(1.);
        let local = self.yaw.inverse() * (self.rest - soles[1 - leg]);
        let over = if self.fights() {
            // Already on its way there. Waiting longer only lets the wide legs slide apart.
            local.length() < knob(686, 0.25) * self.frame.leg()
        } else {
            local.x.abs() < knob(355, 0.09) && local.z.abs() < knob(361, 0.09)
        };
        if (time * HZ as f32) as u32 % 24 == 0 {
            tune::trace!("  side take {leg} t {time:.2} load {load:.0?} rest {:.2} {:.2}", local.x, local.z);
        }
        if load[leg] < total * knob(354, 0.35) && over {
            self.shift = None;
            self.count += 1;
            self.urgency = 0.;
            self.step = Some(Step {
                stray: V::ZERO,
                reach: V::ZERO,
                turn: [self.heading; 2],
                leg,
                time: 0.,
                from: ankles[leg],
                to: ankles[leg],
                level: [self.floor[leg].0; 2],
                pass: V::ZERO,
                tidy: true,
            });
        } else if time > 3. {
            // It does not work out from here. Stay as it is for a while.
            self.shift = None;
            self.quiet = -4.;
        }
    }

    /// A hand that holds on can keep the body from turning the way its steps meant to.
    /// Then the feet follow the hips that are, not the ones that were planned.
    pub fn face(&mut self, pelvis: Q, pace: f32) {
        let ahead = self.yaw.inverse() * (pelvis * V::X).cross(V::Y);
        let off = ahead.x.atan2(ahead.z) * (DT * pace).min(1.);
        if self.step.is_none() {
            self.heading += off;
            self.yaw = Q::from_rotation_y(self.heading);
        } else if let Some(s) = &mut self.step {
            s.turn = s.turn.map(|t| t + off);
        }
    }

    /// Decide whether to step and with which leg.
    pub fn plan(
        &mut self,
        mind: &mut mind::Mind,
        soles: [V; 2],
        ankles: [V; 2],
        load: [f32; 2],
        weak: [f32; 2],
        shaken: f32,
        outside: V,
    ) {
        self.planted += DT;
        // Startled it steps away although it has not lost its balance.
        self.startled &= self.startle.is_some();
        let startle = self.startle.filter(|_| {
            !self.startled && self.step.is_none() && outside.length() < 0.05 && load[0].min(load[1]) > 0.
        });
        let outside = if let Some(s) = startle {
            s.0.normalize_or_zero() * 0.02
        } else if self.step.is_some()
            || (self.on && self.planted < knob(8, 0.0135))
            || self.fights() && outside.length() < self.spares()
            || !mind.steps(outside.length(), self.planted)
        {
            return;
        } else {
            outside
        };
        let dir = outside.normalize();
        let total = (load[0] + load[1]).max(1.);
        let score = [0, 1].map(|k: usize| {
            let out = self.yaw * V::X * if k == 0 { 1. } else { -1. };
            // The foot on the side of the fall, the one left behind, the one
            // with less weight on it and the weaker one make the better swing leg.
            dir.dot(out) * (knob(22, 0.8002) + self.excess * knob(603, 0.4))
                + (soles[1 - k] - soles[k]).dot(dir) * 3.
                + (load[1 - k] - load[k]) / total * 0.6
                + (weak[k] - weak[1 - k]) * 0.3
        });
        let mut leg = usize::from(score[1] > score[0]);
        // All the weight is on that one and the other hangs free: then it has to be the
        // free one, even across.
        if self.likes && load[1 - leg] < knob(382, 20.) && load[leg] > knob(31, 146.1676) {
            leg = 1 - leg;
        }
        if let Some(s) = startle {
            leg = s.1;
        }
        // Nothing to step from while the other foot is still taking up the body.
        if load[1 - leg] < knob(31, 146.1676) {
            return;
        }
        self.on = true;
        self.startled |= self.startle.is_some();
        self.count += 1;
        // Steps that finish getting up are not a stumble.
        // Neither are steps in a swaying carriage: only a body whose muscles were
        // shaken a moment ago tires.
        if self.bow == 0. && self.crouch == 0. && shaken > SHAKEN {
            self.tired = (1. - (1. - self.tired) * (1. - self.tire * self.burden).max(0.)).min(MOST);
        }
        tune::trace!(
            "  lift {leg} out {:.2?} load {load:.0?} rest {:.2?} feet {:.2?} {:.2?}",
            outside.to_array(),
            self.rest.to_array(),
            soles[0].to_array(),
            soles[1].to_array()
        );
        self.urgency = outside.length();
        // Falling past the standing leg, the body turns into the fall. That brings
        // the swing leg around instead of across. Fresh from the floor it is too slow for
        // that: the hips lag behind, the legs end up crossed and the body falls over them.
        let local = self.yaw.inverse() * dir;
        let side = local.x.atan2(local.z);
        let across = local.x * if leg == 0 { -1. } else { 1. };
        let turn = if startle.is_none() && !self.likes && across > 0.5 && side.abs() < 2.4 && self.urgency > knob(47, 0.0) {
            // A little off balance is no reason to turn far: the hips would not get there in
            // time, and the leg pushes against the standing one until the body falls over it.
            // Weak legs have nothing else to catch themselves with and turn sooner.
            let far = self.urgency / self.frame.leg();
            let share = if self.fights() {
                smooth((far - knob(681, 0.1) * self.firm()) / knob(682, 0.1)).max(self.drawn)
            } else {
                1.
            };
            side.clamp(-knob(23, 1.6), knob(23, 1.6)) * share
        } else {
            0.
        };
        self.step = Some(Step {
            stray: mind.stepped(),
            reach: startle.map_or(V::ZERO, |s| s.0),
            turn: [self.heading, self.heading + turn],
            leg,
            time: 0.,
            from: ankles[leg],
            to: ankles[leg],
            level: [self.floor[leg].0; 2],
            pass: V::ZERO,
            tidy: false,
        });
        self.shift = None;
    }

    /// Move the swing foot on. `capture` is where the body is heading, `omega`
    /// the rate at which it falls away from the standing foot.
    pub fn advance(
        &mut self,
        ground: impl Fn(V) -> f32,
        soles: [V; 2],
        hip: V,
        speed: V,
        capture: V,
        omega: f32,
        touching: bool,
    ) -> bool {
        let total = self.duration();
        let leg = self.frame.leg();
        // How long a foot may be on its way beyond that before it counts as standing.
        let late = if self.likes { knob(381, 0.6) } else { 0.2 };
        let (fights, firm) = (self.fights(), self.firm());
        let Some(s) = &mut self.step else {
            return false;
        };
        s.time += DT;
        let part = smooth(s.time / (total * 0.8));
        self.heading = s.turn[0] + (s.turn[1] - s.turn[0]) * part;
        self.yaw = Q::from_rotation_y(self.heading);
        // The landing is planned for the body as it will face then.
        let yaw = Q::from_rotation_y(s.turn[1]);
        let mut left = (total - s.time).max(0.);
        if self.likes && !s.tidy {
            // Not down yet: the foot goes on looking for the floor under the falling body.
            left = left.max(knob(383, 0.08));
        }
        if left > 0.06 {
            let side = if s.leg == 0 { 1. } else { -1. };
            let stand = soles[1 - s.leg];
            // The pressure under the standing foot can only reach its edge.
            let local = yaw.inverse() * (capture - stand);
            let edge = V::new(0.04, 0., 0.10);
            let pivot = local.clamp(-edge, edge);
            let mut land = pivot + (local - pivot) * (omega * left).exp();
            // Past the point of rest, or the new foot could only hold and not brake.
            land += (land - pivot).clamp_length_max(1.) * if self.likes { knob(388, 0.05) } else { knob(2, 0.0971) };
            // On its own side of the standing foot and within reach.
            // Nor further from the hips than the leg can open.
            // They fall away from the standing foot like a pendulum meanwhile.
            let (lean, push) = (yaw.inverse() * (hip - stand), yaw.inverse() * speed);
            let swing = omega * left;
            let hip = pivot + (lean - pivot) * swing.cosh() + push * (swing.sinh() / omega);
            land.z = land.z.clamp(hip.z - knob(15, 0.2) * leg, hip.z + knob(16, 0.3) * leg);
            let from = yaw.inverse() * (flat(s.from) - stand) + V::Z * SOLE_AHEAD;
            let (start, mut end) = (from.x * side, land.x * side);
            // Nobody fighting for balance gets a leg past the other one in time: it catches
            // on it. That foot comes down close beside the standing one and the next one goes
            // out wide. All land a little further out than balance asks, or the body tips
            // slowly over the outer edge of a foot that carries it alone. A weak one could
            // not bring itself back from there, and does better with a leg that crosses over.
            let mut short = false;
            if fights {
                end += knob(678, 0.05) * leg * firm;
                let near = knob(674, 0.) - knob(683, 0.3) * leg * (1. - firm);
                short = end < near;
                end = end.max(near);
            }
            // Two boots side by side need width. One ahead of the other does not.
            // Crossing over, thick thighs would catch on each other with the foot still
            // in the air. They need to pass further ahead or behind.
            let clear = knob(20, 0.2917) + self.excess * self.thick * knob(600, 2.);
            if !short && land.z.abs() < clear {
                if end > knob(18, 0.0176) {
                    end = end.max(if self.likes { knob(387, 0.24) + self.excess * knob(602, 0.07) } else { 0.17 });
                } else {
                    land.z = if land.z > -0.05 { clear } else { -clear };
                }
            }
            end = end.clamp(-0.28 * leg, 0.75 * leg);
            land.x = side * end;
            // An unhurried foot goes to its ordinary place, unless the body starts to
            // fall after all.
            if s.tidy {
                if (local - pivot).length() < knob(356, 0.05) {
                    // From far away it takes two.
                    let home = if self.likes {
                        Self::liked(from * side) * side
                    } else {
                        V::X * (side * knob(357, 0.24))
                    };
                    land = from + (home - from).clamp_length_max(knob(362, 0.2));
                } else {
                    s.tidy = false;
                }
            }
            if fights && !s.tidy {
                // The hips turn slower than the step would like, and a thigh does not cross
                // the other one far. A foot that is sent beyond that only hangs in the air.
                let off = (s.turn[1] - self.facing).sin().atan2((s.turn[1] - self.facing).cos());
                let late = off - off.clamp(-1., 1.) * off.abs().min(knob(668, 2.) * left);
                let faces = Q::from_rotation_y(-late);
                let own = hip + faces * V::X * (side * 0.105);
                let mut r = faces.inverse() * (land - own);
                r.x = side * (r.x * side).clamp(-knob(667, 0.25) * leg, knob(669, 0.65) * leg);
                land = (own + faces * r).with_y(land.y);
            }
            if s.reach != V::ZERO {
                land += yaw.inverse() * s.reach;
            }
            if s.stray != V::ZERO {
                land += s.stray;
            }
            // Swing out where the foot passes beside the standing leg, or ahead of
            // it where it crosses over.
            s.pass = V::ZERO;
            if from.z * land.z < 0. {
                let u = from.z / (from.z - land.z);
                let wide = (knob(19, 0.2262) - (start + (end - start) * u)).clamp(0., 0.2);
                s.pass = V::X * side * wide;
            } else if start * end < 0. {
                let u = start / (start - end);
                let z = from.z + (land.z - from.z) * u;
                let sign = if land.z >= 0. { 1. } else { -1. };
                s.pass = V::Z * sign * (clear - z * sign).clamp(0., 0.3);
            }
            s.to = stand + yaw * (land - V::Z * SOLE_AHEAD);
            // Clear the edge of a step with the whole sole.
            let high = s.level[0].max(self.floor[1 - s.leg].0);
            s.level[1] = ground(stand + yaw * land + V::Y * high);
        }
        if (touching && s.time > total * knob(10, 0.6651)) || s.time > total + late {
            tune::trace!(
                "  land {} t {:.2} aim {:.2?} foot {:.2?} rest {:.2?}",
                s.leg,
                s.time,
                (s.to + yaw * V::Z * SOLE_AHEAD).to_array(),
                soles[s.leg].to_array(),
                capture.to_array()
            );
            self.landings[0] += flat(soles[s.leg] - s.to - yaw * V::Z * SOLE_AHEAD).length();
            self.landings[1] += s.time - total;
            self.step = None;
            self.planted = 0.;
            return true;
        }
        false
    }

    /// Joint targets of both legs as thigh, shin and foot relative to their parent.
    pub fn legs(
        &mut self,
        pelvis: &Pose,
        shins: [Q; 2],
        boots: [Q; 2],
        ankles: [V; 2],
        soles: [V; 2],
    ) -> [[Q; 3]; 2] {
        let yaw = self.yaw;
        let settle = if self.step.is_some() {
            0.
        } else {
            smooth(self.planted / knob(3, 0.35))
        };
        let here = flat(pelvis.translation);
        // Back over the middle of the feet, slowed by the speed it already has.
        // Or over the one foot that is to carry it alone.
        let mut over = (soles[0] + soles[1]) * 0.5;
        if let Some((leg, time)) = self.shift {
            over = over.lerp(soles[1 - leg], smooth(time / knob(358, 0.8)));
        }
        let wish = here + (over - self.rest) * (settle * knob(25, 0.9728));
        let hips = [LEFT_LEG, RIGHT_LEG].map(|leg| yaw * self.frame.anchors(leg).0);
        let swing = self.step.as_ref().map(|s| s.leg);
        let long = if swing.is_some() {
            knob(4, 0.8622)
        } else {
            0.865
        } * self.frame.leg();
        let reach = |k: usize| {
            let across = flat(wish + hips[k] - ankles[k]).length_squared();
            ankles[k].y - hips[k].y + (long * long - across).max(0.25 * self.frame.leg().powi(2)).sqrt()
        };
        let mut height =
            (0..2).filter(|&k| swing != Some(k)).map(reach).fold(f32::MAX, f32::min);
        // The leg that is about to come after lets go of the floor. If it did not, the body
        // would sink between feet that are far apart.
        if let (true, Some((leg, time))) = (self.likes, self.shift) {
            let wide = smooth(((soles[0] - soles[1]).length() - knob(384, 0.65)) / knob(385, 0.2));
            height += (reach(1 - leg) - height) * smooth(time / knob(358, 0.8)) * wide;
        }
        // After a push the feet can be very far apart. Sinking to where both still reach, they
        // would lose their grip and slide away.
        if let (true, Some((leg, _))) = (self.fights(), self.shift) {
            height = height.max(reach(1 - leg) - knob(685, 0.1) * self.frame.leg());
        }
        // Out of a crouch the legs stretch at their own pace. Straight at once
        // they would throw the body off the floor.
        let height = height - self.crouch - self.dip;
        self.height = height;
        std::array::from_fn(|k| {
            if let Some(s) = &self.step
                && s.leg == k
            {
                let total = self.duration();
                // Muscles lag their target, so aim a little ahead.
                let t = ((s.time + 0.04) / total).min(1.);
                let mut ankle = s.from.lerp(s.to, smooth(t / knob(17, 0.95)));
                ankle += Q::from_rotation_y(s.turn[1]) * s.pass * (std::f32::consts::PI * t).sin();
                let climb = (s.level[1] - s.level[0]).max(0.);
                ankle.y = ANKLE_Y
                    + s.level[0]
                    + (s.level[1] - s.level[0]) * smooth(t / if climb > 0. { 0.5 } else { 1. })
                    + (if s.tidy { knob(363, 0.1) } else { knob(5, 0.2) } + 0.15 * s.pass.length() + 0.8 * self.deep.min(0.25))
                        * smooth(t / 0.35)
                        * smooth((1. - t) / knob(14, 0.2908))
                    - (s.time - total).max(0.) * 0.6;
                self.aim = ankle;
                let hip = pelvis.transform_point(self.frame.anchors(LEFT_LEG + 3 * k).0);
                let [thigh, shin] = pose::leg_ik(yaw, yaw.inverse() * (ankle - hip), 0.3 * self.frame.leg(), self.frame.legs());
                return [
                    pelvis.rotation.inverse() * thigh,
                    thigh.inverse() * shin,
                    // The sole stays level whatever the shin does, toes a little up.
                    shins[k].inverse() * yaw * Q::from_rotation_x(-knob(9, 0.1686)),
                ];
            }
            let hip = wish + V::Y * height + hips[k];
            // A planted boot keeps its own direction. The knee points between it
            // and the pelvis.
            let toe = boots[k] * V::Z;
            let boot = Q::from_rotation_y(toe.x.atan2(toe.z));
            let mid = yaw.slerp(boot, knob(24, 0.611));
            let [thigh, shin] = pose::leg_ik(mid, mid.inverse() * (ankles[k] - hip), 0.3 * self.frame.leg(), self.frame.legs());
            [
                self.upright().inverse() * thigh,
                thigh.inverse() * shin,
                shin.inverse() * Q::from_rotation_arc(V::Y, self.floor[k].1) * boot,
            ]
        })
    }
}
