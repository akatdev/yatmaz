use super::*;
use crate::pose::{Planner, smooth};

#[derive(Clone)]
pub(crate) struct Character {
    pub rig: Rig,
    pub plan: Planner,
    pub state: State,
    pub health: f32,
    pub balance: f32,
    pub last: Option<Impact>,
    pub age: f32,
    pub shock: f32,
    overreach: f32,
    previous: [Pose; N],
    strength: f32,
    strain: [f32; N],
    brace: reflex::Brace,
    pub tone: tone::Tone,
    holding: bool,
    pub support: support::Support,
    pub stand: Option<balance::Stand>,
    /// What others weigh on it, `crowd.rs`.
    pub weight: crowd::Weight,
    /// How much of its own weight lies on it, and for how long it has waited for that to go.
    pinned: f32,
    waited: f32,
    /// What lately pushed it from outside, in N s, `crowd.rs`. Fades within a moment.
    pub knock: V,
    /// Seconds before it walks on after it ran into something.
    halts: f32,
    /// Which way it looks, for a body in a crowd.
    pub faces: Option<V>,
    /// Where the game wants it to go, `World::walk`.
    pub ask: V,
    /// No pull toward the world in any state, from `untether` on.
    pub free: bool,
    pub rise: Option<rise::Rise>,
    /// Failed tries to get up since it last stood for a while, see `Rise::tries`.
    tries: u32,
    /// Afloat, with nothing to get up from.
    pub swim: Option<swim::Swim>,
    /// Lab: stay down, neither waking nor getting up.
    pub stay: bool,
    /// See `Gait::tire`. What is lost stays lost while the body falls.
    pub tire: f32,
    /// See `World::sits_up`.
    pub sits: bool,
    /// See `World::settles`.
    pub settles: bool,
    /// See `World::catches`.
    pub catches: bool,
    /// See `World::roll_net`.
    pub net: Option<roll::RollNet>,
    tired: f32,
    pub mind: mind::Mind,
    /// Rails and poles it knows it can hold on to.
    pub bars: Vec<balance::Bar>,
    /// Walls, crates and cars it can hold on to while it gets up, `World::helps_itself`.
    pub things: Vec<rise::hold::Thing>,
    pub reaches: bool,
    /// `World::seeks_support`.
    pub seeks: bool,
    /// `World::bleeds_fast`.
    pub bleeds: f32,
    /// `World::rolls_out`.
    pub rolls: bool,
    /// Holds of a hand that went limp while it held on, to be opened next tick.
    limp: Vec<rapier3d::prelude::ImpulseJointHandle>,
    /// How the body lay when it stopped trying to get up. Its muscles let go from
    /// there and not from the stance.
    slump: Option<[Q; N]>,
    /// The hand that did not let go when the body fell, its joint and how much its
    /// fingers have carried since, in N s.
    pub hang: Option<(usize, rapier3d::prelude::ImpulseJointHandle, f32)>,
}

impl Character {
    pub fn spawn(w: &mut PhysicsWorld, id: usize, s: f32) -> Self {
        Self::place(w, id, -V::X * s * 1.06, s * std::f32::consts::FRAC_PI_2)
    }
    pub fn place(w: &mut PhysicsWorld, id: usize, at: V, yaw: f32) -> Self {
        let plan = Planner::new(at, yaw);
        let previous = plan.targets(1., 0.);
        let rig = Rig::spawn(w, id, &previous);
        Self {
            rig,
            plan,
            state: State::Standing,
            health: 100.,
            balance: 1.,
            last: None,
            age: 0.,
            shock: 0.,
            overreach: 0.,
            previous,
            strength: 1.,
            strain: [0.; N],
            brace: reflex::Brace::default(),
            tone: tone::Tone::default(),
            holding: false,
            support: support::Support::default(),
            stand: None,
            weight: Default::default(),
            pinned: 0.,
            waited: 0.,
            knock: V::ZERO,
            halts: 0.,
            faces: None,
            ask: V::ZERO,
            free: false,
            rise: None,
            tries: 0,
            swim: None,
            stay: false,
            tire: gait::TIRE,
            sits: true,
            settles: false,
            catches: false,
            net: None,
            tired: 0.,
            mind: mind::Mind::new(mind::Persona::NORMAL, 0),
            bars: vec![],
            things: vec![],
            reaches: false,
            seeks: false,
            bleeds: 1.,
            rolls: false,
            limp: vec![],
            slump: None,
            hang: None,
        }
    }
    pub fn untether(&mut self, w: &mut PhysicsWorld) {
        if self.state == State::Standing {
            // A 1.2 kg boot carries the whole body. With the default iterations
            // the solver leaves enough error for the feet to creep apart.
            for h in self.rig.body {
                w.bodies[h].set_additional_solver_iterations(12);
            }
            self.free = true;
            // `limits` stops the ankle at 39 degrees, short of its soft end. Then an
            // instep can never lie on the floor and nobody can kneel.
            for foot in [LEFT_FOOT, RIGHT_FOOT] {
                let joint = w.impulse_joints.get_mut(self.rig.link[foot], true).unwrap();
                joint.data.set_limits(AXES[0], [-0.86, 1.5]);
            }
            self.stand = Some(balance::Stand::new(
                w,
                &self.rig,
                &self.previous,
                &self.plan.tall(),
            ));
            self.stand.as_mut().unwrap().gait.tire = self.tire;
        }
    }
    pub fn upright(&self) -> bool {
        matches!(self.state, State::Standing | State::Stumbling)
    }
    pub fn change(&mut self, s: State) {
        self.state = s;
        self.age = 0.;
        self.brace = reflex::Brace::default();
        self.overreach = 0.;
        self.limp.extend(self.rise.take().iter().flat_map(|r| r.holds.joints()));
        self.swim = None;
        self.slump = None;
        if !self.upright() {
            self.balance = 0.;
            self.limp.extend(self.stand.take().iter().flat_map(|s| s.joints()));
        }
    }
    fn down(&self, w: &PhysicsWorld) -> bool {
        let hip = w.bodies[self.rig.body[0]].translation();
        let head = w.bodies[self.rig.body[HEAD]].translation();
        let tilt = (*w.bodies[self.rig.body[CHEST]].rotation() * V::Y).y;
        // Heights count from the ground the body stands on.
        let base = self
            .stand
            .as_ref()
            .map_or(self.rig.base(), |s| s.gait.floor[0].0.min(s.gait.floor[1].0));
        hip.y - base < 0.59 * self.rig.frame.leg() || head.y - base < 0.98 + self.rig.frame.neck() * 0.7 || tilt < 0.35
    }
    fn recovery(&mut self, w: &PhysicsWorld, com: V, vel: V, aim: V) {
        let speed = vel.length();
        let fallen = self.down(w);
        let buried = self.state == State::Fallen && self.buried(w);
        let able = self.state != State::Fallen || self.able();
        match self.state {
            State::Standing | State::Stumbling => {
                if self.age > 3. {
                    self.tries = 0;
                }
                if fallen || self.balance <= 0. {
                    self.change(State::Fallen);
                    return;
                }
                // Capture point relative to the feet. A step can recover a small
                // miss, sustained overreach drains the remaining balance.
                let [a, b] =
                    [LEFT_FOOT, RIGHT_FOOT].map(|i| flat(w.bodies[self.rig.body[i]].translation()));
                let span = b - a;
                let capture = flat(com + (vel - self.plan.walk) * 0.23);
                let t = ((capture - a).dot(span) / span.length_squared().max(0.001)).clamp(0., 1.);
                let miss = (capture - a.lerp(b, t)).length();
                let excess = (miss - 0.25).max(0.);
                // Compare the velocity-projected COM to the furthest
                // foot in the drift direction. Backward steps have less reach.
                // A miss spends balance over time, giving the feet time to move.
                // Sample before the step motor adds its own horizontal velocity.
                if self.state == State::Stumbling && self.age <= DT {
                    let drift = flat(vel - self.plan.walk);
                    let dir = drift.normalize_or_zero();
                    let backward = (-dir.dot(Q::from_rotation_y(self.plan.yaw) * V::Z)).max(0.);
                    let reach = 0.47 - 0.21 * backward;
                    let horizon = (com.y.max(0.1) / 9.81).sqrt();
                    let edge = a.dot(dir).max(b.dot(dir));
                    let need = (com + drift * horizon).dot(dir) - edge - reach;
                    self.overreach = need.max(0.);
                } else {
                    self.overreach *= (-DT * 6.).exp();
                }
                self.balance = (self.balance + DT * (0.245 - 4.6 * excess - 42. * self.overreach))
                    .clamp(0., 1.);
                if miss > 0.48 && self.state == State::Standing {
                    self.change(State::Stumbling);
                }
                if self.state == State::Stumbling
                    && self.age > 0.41
                    && self.balance > 0.46
                    && self.tone.of(CHEST) > 0.6
                    && speed < 1.4
                {
                    self.change(State::Standing);
                }
            }
            State::Unconscious if self.age > 4.3 && !self.stay && !self.rig.hurt.faint() => {
                self.shock = 0.;
                self.change(State::Fallen);
            }
            State::Fallen if self.free && !self.stay && self.age > 0.4 && swim::adrift(w, &self.rig) => {
                self.change(State::Rising);
                self.swim = Some(swim::Swim::new(w, &self.rig));
            }
            State::Fallen if self.free && !self.stay && !buried && able && self.mind.gets_up(self.age, speed) => {
                self.change(State::Rising);
                let mut rise = rise::Rise::new(w, &self.rig, self.sits, self.tries);
                rise.settles = self.settles;
                self.rise = Some(rise);
            }
            State::Fallen if self.age > 1.22 && speed < 0.96 && !self.stay && !self.free => {
                let calm = self.plan.calm;
                self.plan = self.support.begin(w, &self.rig, aim);
                self.plan.calm = calm;
                self.change(State::Rising);
            }
            State::Rising if self.support.progress > 1.79 => {
                if fallen {
                    self.change(State::Fallen)
                } else {
                    self.change(State::Standing);
                    self.balance = 0.78
                }
            }
            _ => {}
        }
    }
    fn command(&mut self, d: V, com: V, vel: V) {
        let stumble = if self.state == State::Stumbling { 1. } else { 0. };
        let aim = d.normalize_or_zero();
        // Keep some room between two bodies that face each other.
        let dir = if d.length() < 0.71 { -aim * ((0.71 - d.length()) * 3.1) } else { V::ZERO };
        self.plan.update(dir, aim, com, vel, stumble);
    }
    pub fn control(&mut self, w: &mut PhysicsWorld, d: V) {
        let (com, vel) = self.rig.center(w);
        self.age += DT;
        for h in self.rig.body {
            w.bodies[h].reset_torques(false);
        }
        self.tone.step();
        if self.rig.fire.is_some() {
            self.burn(w);
        }
        if self.rig.hurt.any {
            self.suffer(w);
        }
        self.rig.flatten(w);
        self.shock = (self.shock - DT * 0.119).max(0.);
        for joint in std::mem::take(&mut self.limp) {
            w.remove_impulse_joint(joint);
        }
        if self.rig.arms.is_some() {
            // Whoever falls or faints lets go of it.
            match &self.stand {
                Some(s) => self.rig.wield(w, s.tending()),
                None => self.rig.drop_it(w),
            }
        }
        if self.stand(w) || self.climb(w) {
            return;
        }
        self.recovery(w, com, vel, d);
        if self.tumble(w) {
            return;
        }
        self.plan.droop = [0, 1].map(|k| self.tone.droop(k));
        let [left, right] = self.tone.legs();
        self.plan.buckle = right - left;
        self.plan.loose = 1. - self.tone.of(CHEST);
        let limp = self.rig.injury[LEFT_LEG..]
            .iter()
            .filter(|i| **i != Injury::Healthy)
            .count()
            .min(2) as f32;
        if self.upright() {
            self.command(d, com, vel)
        }
        let rise = if self.state == State::Rising {
            self.support.advance(w, &self.rig, self.age);
            self.support.rise()
        } else {
            1.
        };
        let active = match self.state {
            State::Standing => 1.,
            State::Stumbling => 0.62 + 0.36 * smooth(self.age / 0.5),
            State::Rising => smooth(self.age / 0.43) * (0.49 + 0.51 * rise),
            _ => 0.,
        };
        let rate = if active < self.strength { 0.37 } else { 0.14 };
        self.strength += rate * (active - self.strength);
        if self.strength < 0.001 {
            self.strength = 0.
        }
        let mut pose = self.plan.targets(rise, limp);
        let mut plant = [false; 2];
        if self.state == State::Rising {
            self.plan.kneel(&mut pose, &self.support);
            plant = [true; 2];
        } else if self.state == State::Stumbling {
            plant = self.plan.planted();
        }
        self.support.grip(w, &self.rig, plant);
        if self.strength > 0. {
            self.drive(w, &pose)
        }
        self.dangle(w);
        self.hold(w, &pose);
        if self.free {
            self.mind.lies(self.state, self.age);
            self.mind.labors(0.);
        }
        if self.state == State::Fallen && self.age < 1.40 && self.slump.is_none() {
            let since = if self.free { self.mind.guards(self.age) } else { Some(self.age) };
            if let Some(since) = since {
                self.brace.update(w, &self.rig, vel, since, self.hang.map(|h| h.0))
            }
        }
        self.passive(w);
        self.previous = pose;
    }

    /// One tick with its wounds.
    fn suffer(&mut self, w: &PhysicsWorld) {
        let hand = self.rig.hurt.pressed(w, &self.rig).filter(|_| self.state != State::Unconscious);
        let walks = self.stand.as_ref().is_some_and(|s| s.gait.walk.is_some());
        self.rig.hurt.step(self.bleeds, hand, walks);
        self.mind.giddy = self.rig.hurt.blood.giddy();
        if let Some(fire) = &self.rig.fire {
            self.mind.giddy = self.mind.giddy.max(fire.dazed());
        }
        if self.state == State::Dead {
            return;
        }
        if self.rig.hurt.dead() {
            self.health = 0.;
            self.change(State::Dead);
        } else if self.rig.hurt.faint() && self.state != State::Unconscious {
            self.change(State::Unconscious);
        }
    }
    /// Rolls on the floor to put itself out.
    fn tumble(&mut self, w: &mut PhysicsWorld) -> bool {
        if self.state != State::Fallen || !self.rig.fire.as_ref().is_some_and(|f| f.tumbles()) {
            return false;
        }
        // First it has to be down.
        if self.rig.center(w).0.y > tune::knob(905, 0.4) && self.age < 2.5 {
            return false;
        }
        let mut fire = self.rig.fire.take().unwrap();
        fire.tumble(w, &self.rig, &self.tone);
        self.rig.fire = Some(fire);
        self.mind.lies(self.state, self.age);
        self.mind.labors(0.);
        self.strength = 0.;
        self.holding = true;
        self.dangle(w);
        true
    }
    /// Struck by a weapon: whoever walks stops for it.
    pub fn wince(&mut self, harm: f32) {
        // Knees that are to give have to follow the hips and not hold their angles.
        if let Some(stand) = &mut self.stand {
            stand.gait.on = true;
        }
        if let Some(stand) = self.stand.as_mut().filter(|s| s.gait.walk.is_some() && harm > tune::knob(723, 0.3) && self.rig.hurt.reels().is_none()) {
            stand.trip();
        }
        if self.rig.hurt.reels().is_none() {
            self.halts = self.halts.max(3. * harm);
        }
    }
    /// Can it try to get up? Pain keeps it down for a while and a leg that carries nothing
    /// for good.
    fn able(&mut self) -> bool {
        if !self.rig.hurt.any {
            return true;
        }
        // Nobody gets up before it is out, and with this much burnt through nobody at all.
        if let Some(fire) = &self.rig.fire {
            if fire.over < tune::knob(903, 1.5) {
                return false;
            }
            if fire.deep() > tune::knob(904, 0.4) {
                self.mind.reason = mind::Reason::Wound;
                return false;
            }
        }
        if self.rig.hurt.lamed() || self.rig.hurt.spent() {
            self.mind.reason = mind::Reason::Wound;
            return false;
        }
        self.age > 1.2 + 4. * self.rig.hurt.worst()
    }

    /// Somebody lies on it. Then it waits until the other one is up, but not forever: after
    /// that it tries as it is, and what it lifts rolls off.
    fn buried(&mut self, w: &PhysicsWorld) -> bool {
        if !self.rig.among {
            return false;
        }
        self.pinned += (self.weight.above / (self.rig.mass(w) * 9.81) - self.pinned) * (DT / 0.25);
        if self.pinned < crate::tune::knob(704, 0.12) {
            return false;
        }
        self.waited += DT;
        self.waited < crate::tune::knob(705, 6.)
    }

    // The untethered trial replaces planning, stepping and the world pull.
    fn stand(&mut self, w: &mut PhysicsWorld) -> bool {
        let Some(stand) = &mut self.stand else {
            return false;
        };
        stand.gait.catches = self.catches;
        let mut ask = self.ask;
        // Nobody hurt sets off again before both feet are back under the body.
        if self.rig.hurt.limp.iter().any(|l| *l > tune::knob(710, 0.52)) || self.rig.hurt.any && !stand.gait.collected() {
            ask = V::ZERO;
        }
        // Struck on its way somewhere a body does not stop dead. It staggers on for a few steps,
        // slower with each, and only then stands.
        let reels = self.rig.hurt.reels().filter(|_| stand.gait.walk.is_some());
        if let Some(share) = reels {
            ask = self.ask * share;
        } else if self.rig.hurt.any {
            ask = if self.rig.hurt.halts() { V::ZERO } else { ask * self.rig.hurt.pace() };
        }
        // On fire nobody goes where the game wants it to.
        if let Some(fire) = &mut self.rig.fire {
            let looks = Q::from_rotation_y(stand.gait.heading);
            ask = fire.runs(self.ask, looks).unwrap_or(ask);
        }
        if self.knock != V::ZERO || self.halts > 0. {
            let knock = flat(self.knock).length() / self.rig.heft;
            self.knock = if knock < 0.01 { V::ZERO } else { self.knock * (1. - DT / 0.15) };
            // Whoever runs into something stops walking and looks after its balance.
            if self.catches && stand.gait.walk.is_some() && knock > crate::tune::knob(702, 10.) {
                stand.trip();
                self.halts = crate::tune::knob(703, 1.5);
            }
            self.halts = if knock > 3. { self.halts.max(0.5) } else { (self.halts - DT).max(0.) };
            if self.halts > 0. && (stand.gait.walk.is_none() || self.rig.hurt.any && reels.is_none()) {
                ask = V::ZERO;
            }
        }
        self.balance = stand
            .update(w, &self.rig, &self.tone, &mut self.support, &mut self.mind, &self.bars, ask)
            .clamp(0., 1.);
        self.tired = stand.gait.tired;
        self.mind.labors(0.);
        self.strength = 0.;
        self.holding = true;
        self.passive(w);
        let bowed = self.stand.as_ref().is_some_and(|s| s.gait.bow > 0. || s.gait.crouch > 0.);
        let hip = w.bodies[self.rig.body[PELVIS]].translation().y - self.rig.base();
        let low = if bowed {
            hip < 0.45 * self.rig.frame.leg()
        } else if self.rig.hurt.any {
            // Doubled up over a wound the head is low, but nobody has fallen yet.
            let upright = (*w.bodies[self.rig.body[CHEST]].rotation() * V::Y).y;
            hip < 0.5 * self.rig.frame.leg() || upright < 0.1 || self.rig.hurt.fails()
        } else {
            self.down(w)
        };
        let stepping = self.stand.as_ref().is_some_and(|s| s.gait.step.is_some());
        let grabs = self.stand.as_ref().is_some_and(|s| s.grab.is_some());
        // Lifted off the bed there is no stance left to keep.
        let sunk = self.age > 1.5 && swim::adrift(w, &self.rig) && {
            let head = w.bodies[self.rig.body[HEAD]].translation();
            self.rig.earth.as_ref().and_then(|e| e.water(head)).is_some_and(|top| head.y < top)
        };
        if sunk || !self.mind.holds_on(self.balance, low, self.tired, stepping, grabs) {
            if let Some(stand) = &mut self.stand {
                if crate::tune::knob(344, 1.) > 0. {
                    self.hang = stand.hold.take().map(|(k, joint)| (k, joint, 0.));
                }
                stand.release(w);
            }
            self.change(State::Fallen);
        }
        true
    }

    // Who falls beside a rail keeps holding it. The arm gives way under the load and
    // slows the body down, the hand slipping when it must, until the fingers are pulled
    // open or tire, or it lies still.
    fn dangle(&mut self, w: &mut PhysicsWorld) {
        let Some((_, joint, carried)) = &mut self.hang else {
            return;
        };
        let pull = balance::grip_pull(w, *joint);
        *carried += pull * DT;
        let most = balance::FINGERS
            * self.rig.power
            * (1. - *carried / (crate::tune::knob(345, 600.) * self.rig.power)).max(0.);
        let still = self.age > 0.5 && self.rig.center(w).1.length() < 0.15;
        if self.state != State::Fallen || still || !balance::brake(w, *joint, &self.bars, most) {
            w.remove_impulse_joint(*joint);
            self.hang = None;
        }
    }

    // Getting up without the world pull. Ends in the untethered stance.
    fn climb(&mut self, w: &mut PhysicsWorld) -> bool {
        if self.swim.is_some() {
            return self.tread(w);
        }
        let Some(rise) = &mut self.rise else {
            return false;
        };
        // Still low when somebody comes down on it: no use pushing against that.
        if self.rig.among && rise.stage <= rise::Stage::Press {
            let shape = rise.shape();
            if self.buried(w) && self.pinned > crate::tune::knob(706, 0.35) {
                self.holding = true;
                self.change(State::Fallen);
                self.slump = Some(shape);
                return true;
            }
        }
        let Some(rise) = &mut self.rise else {
            return false;
        };
        if self.age > 0.4 && swim::adrift(w, &self.rig) {
            self.limp.extend(self.rise.take().iter().flat_map(|r| r.holds.joints()));
            self.swim = Some(swim::Swim::new(w, &self.rig));
            return self.tread(w);
        }
        rise.seeks = self.seeks;
        let up = rise.update(w, &self.rig, &self.tone, self.net.as_ref(), &self.things, self.reaches);
        let (effort, setback, slumps, shape) = (rise.effort, rise.setback, rise.slumps, rise.shape());
        self.tries = rise.tries;
        self.mind.lies(State::Rising, 0.);
        self.mind.labors(effort);
        if setback && self.mind.stays_down() || slumps {
            self.holding = true;
            self.change(State::Fallen);
            self.slump = Some(shape);
            return true;
        }
        self.strength = 0.;
        self.holding = true;
        self.passive(w);
        if up {
            self.stand_up(w);
        }
        true
    }
    /// Afloat: until the feet find the bed, or the water gets too low to float.
    fn tread(&mut self, w: &mut PhysicsWorld) -> bool {
        let Some(swim) = &mut self.swim else {
            return false;
        };
        let way = swim.update(w, &self.rig, &self.tone);
        self.mind.lies(State::Rising, 0.);
        self.mind.labors(0.);
        self.strength = 0.;
        self.holding = true;
        self.passive(w);
        match way {
            swim::Way::Swims => {}
            swim::Way::Stands => self.stand_up(w),
            swim::Way::Aground => self.change(State::Fallen),
        }
        true
    }
    /// From here on the untethered stance keeps the balance.
    fn stand_up(&mut self, w: &mut PhysicsWorld) {
        let holds = self.rise.as_mut().map(|r| std::mem::take(&mut r.holds)).unwrap_or_default();
        self.change(State::Standing);
        self.waited = 0.;
        self.balance = 0.5;
        let now = self.rig.body.map(|h| *w.bodies[h].position());
        // Bowed, the pelvis faces the floor. Its side axis still tells the heading.
        let heading = (now[PELVIS].rotation * V::X).cross(V::Y);
        let mut plan = Planner::new(flat(now[PELVIS].translation), heading.x.atan2(heading.z));
        plan.calm = 1.;
        plan.frame = self.rig.frame;
        self.plan = plan;
        let mut stand = balance::Stand::new(w, &self.rig, &now, &self.plan.tall());
        stand.gait.on = true;
        stand.gait.tire = self.tire;
        stand.gait.likes = self.settles;
        let up = now[PELVIS].rotation * V::Y;
        stand.gait.bow = flat(up).length().atan2(up.y);
        stand.gait.crouch = (0.97 + self.rig.frame.hips() - (now[PELVIS].translation.y - self.rig.base())).clamp(0., 0.45);
        stand.keep(w, holds);
        self.stand = Some(stand);
    }

    // Losing balance ends the pull toward the stance, not the muscles. Joint
    // motors keep the body's shape and let go region by region. What stays is
    // passive: the neutral posture and the soft end of every joint. They act in
    // equal and opposite pairs, so they cannot hold a falling body up.
    fn hold(&mut self, w: &mut PhysicsWorld, pose: &[Pose; N]) {
        let (pace, tone) = match self.state {
            State::Fallen => (1., tissue::Tone(15., 8.)),
            State::Unconscious => (0.4, tissue::Tone(9., 6.)),
            State::Dead => (0.4, tissue::Tone(0., 1.5)),
            _ => {
                if self.holding {
                    self.holding = false;
                    tissue::release(w, &self.rig);
                }
                return;
            }
        };
        self.holding = true;
        for i in 1..N {
            let (spring, drag, limit, time) = match i {
                WAIST | CHEST => (700., 55., 110., 0.34),
                HEAD => (43., 2.6, 18., 0.12),
                LEFT_ARM | RIGHT_ARM => (57., 4., 36., 0.12),
                5 | 8 => (26., 1.8, 24., 0.12),
                LEFT_FIST | RIGHT_FIST => (5., 0.18, 5., 0.30),
                LEFT_FOOT | RIGHT_FOOT => (150., 8., 45., 0.40),
                _ => (900., 60., 120., 0.36),
            };
            let gain =
                (1. - smooth(self.age / (time * pace))) * self.tone.of(i) * self.rig.strength(i);
            let gain = gain * if self.free && i >= LEFT_LEG { 1. - self.tired } else { 1. };
            let mut muscle = tissue::Muscle {
                spring: spring * gain,
                drag: drag * gain.sqrt(),
                limit: limit * gain,
                target: self
                    .slump
                    .map_or_else(|| pose[PARENT[i]].rotation.inverse() * pose[i].rotation, |s| s[i]),
            };
            let arch = match (self.state, i) {
                (State::Fallen, WAIST | CHEST | LEFT_LEG | RIGHT_LEG) => {
                    self.brace.arch(self.age) * self.tone.of(i) * self.rig.strength(i) * 0.8 * self.rig.hurt.might(i)
                }
                _ => 0.,
            };
            if arch > gain {
                muscle = tissue::Muscle {
                    spring: spring * arch,
                    drag: drag * arch.sqrt(),
                    limit: limit * arch,
                    target: Q::from_rotation_x(if i <= CHEST { -0.05 } else { 0.05 }),
                };
            }
            let sit = match (self.state, i) {
                (State::Fallen, LEFT_LEG | RIGHT_LEG | 11 | 14) if self.free => {
                    self.brace.sit(self.age) * self.tone.of(i) * self.rig.strength(i) * 0.6
                }
                _ => 0.,
            };
            if sit > gain {
                muscle = tissue::Muscle {
                    spring: spring * sit,
                    drag: drag * sit.sqrt(),
                    limit: limit * sit,
                    target: Q::from_rotation_x(if matches!(i, 11 | 14) { 1.5 } else { -1.2 }),
                };
            }
            // The arm that holds on pulls the shoulder toward the hand.
            let grip = self.hang.map(|h| [LEFT_ARM, RIGHT_ARM][h.0]);
            if let Some(arm) = grip.filter(|&a| i == a || i == a + 1) {
                let chest = *w.bodies[self.rig.body[CHEST]].position();
                let shoulder = chest.transform_point(self.rig.frame.anchors(arm).0);
                let fist = w.bodies[self.rig.body[arm + 2]].translation();
                let d = chest.rotation.inverse() * (fist - shoulder);
                let bend = rise::arm_ik(d * crate::tune::knob(346, 0.7), &self.rig.frame)[i - arm];
                let gain = self.tone.of(i) * self.rig.strength(i) * self.rig.power;
                muscle = tissue::Muscle {
                    spring: 160. * gain,
                    drag: 12. * gain.sqrt(),
                    limit: crate::tune::knob(347, 50.) * gain,
                    target: Q::from_scaled_axis(bend),
                };
            }
            // Whoever is awake looks after the wound once it lies.
            if self.state == State::Fallen && self.rig.hurt.any && self.age > 0.9 {
                let much = smooth((self.age - 0.9) / 0.5) * self.rig.power * self.tone.of(i);
                let arm = if i >= RIGHT_ARM { RIGHT_ARM } else { LEFT_ARM };
                if matches!(i, 4 | 5 | 7 | 8)
                    && let Some(d) = self.rig.hurt.tends(w, &self.rig, usize::from(arm == RIGHT_ARM))
                {
                    let bend = rise::arm_across(d, &self.rig.frame, if arm == LEFT_ARM { 1. } else { -1. }, self.rig.hurt.elbow(&self.rig))[i - arm];
                    muscle = tissue::Muscle { spring: 70. * much, drag: 7. * much.sqrt(), limit: 40. * much, target: Q::from_scaled_axis(bend) };
                } else if matches!(i, WAIST | CHEST) {
                    muscle = tissue::Muscle { spring: 250. * much, drag: 30. * much.sqrt(), limit: 60. * much, target: Q::from_scaled_axis(self.rig.hurt.curl(i)) };
                } else if let Some((bend, hard)) = self.rig.hurt.writhe(i) {
                    muscle = tissue::Muscle { spring: 90. * hard * much, drag: 14. * (hard * much).sqrt(), limit: 70. * hard * much, target: Q::from_scaled_axis(bend) };
                }
            }
            if self.state == State::Fallen
                && let Some((bend, hard)) = self.rig.fire.as_ref().and_then(|f| f.thrashes(i))
            {
                let much = hard * smooth((self.age - 0.5) / 0.5) * self.rig.power * self.tone.of(i) * self.rig.hurt.might(i).sqrt();
                if much > 0.05 {
                    let [spring, drag, limit] = match i {
                        WAIST | CHEST => [420., 40., 90.],
                        HEAD => [43., 3., 18.],
                        LEFT_ARM..=RIGHT_FIST => [70., 5., 45.],
                        _ => [170., 16., 100.],
                    };
                    muscle = tissue::Muscle { spring: spring * much, drag: drag * much.sqrt(), limit: limit * much, target: Q::from_scaled_axis(bend) };
                }
            }
            // Someone awake first reaches for the floor and then goes limp.
            let late = if self.state != State::Fallen {
                smooth(self.age / 0.3)
            } else if (HEAD..=RIGHT_FIST).contains(&i) {
                smooth((self.age - 0.9) / 0.5)
            } else {
                smooth((self.age - 0.3) / 0.6)
            };
            // Joints that are being thrown about resist by themselves from the start.
            let flesh = if self.state == State::Fallen { 1.5 } else { 0. };
            // Without nerves there is no tone either.
            let numb = self.rig.hurt.blood.numb[i];
            let slack = if numb { 0. } else { self.rig.hurt.slack() };
            let tone = tissue::Tone(tone.0 * late * slack, (tone.1 * late + flesh * (1. - late)) * if numb { 0.1 } else { 1. });
            tissue::drive(w, &self.rig, i, muscle, tone);
        }
    }

    // Inertia-scaled world PD servos. The aggregate linear command is projected
    // onto a bounded support reaction. In free flight only internal forces remain.
    fn drive(&self, w: &mut PhysicsWorld, pose: &[Pose; N]) {
        let mut forces = [V::ZERO; N];
        let mut torques = [V::ZERO; N];
        let mut net = V::ZERO;
        let mut mass = 0.;
        let mut support = false;
        // Slack segments ride along with the segment that carries them.
        let ride: [V; N] = std::array::from_fn(|i| {
            let p = w.bodies[self.rig.body[i]].translation();
            w.bodies[self.rig.body[PARENT[i]]].velocity_at_point(p)
        });
        // They also aim relative to the real shoulder or neck. Otherwise a hand
        // reaches for the spot where the hands were before the torso moved.
        let chest = *w.bodies[self.rig.body[CHEST]].position();
        let shift: [V; N] = std::array::from_fn(|i| {
            let root = match i {
                HEAD => HEAD,
                LEFT_ARM..=LEFT_FIST => LEFT_ARM,
                RIGHT_ARM..=RIGHT_FIST => RIGHT_ARM,
                _ => return V::ZERO,
            };
            let at = self.rig.frame.anchors(root).0;
            (chest.transform_point(at) - pose[CHEST].transform_point(at))
                * smooth(3. * (1. - self.tone.of(root)))
        });
        let [l, r] = self.tone.legs();
        let legs = 0.4 * l.min(r) + 0.6 * l.max(r);
        for (i, &h) in self.rig.body.iter().enumerate() {
            let b = &mut w.bodies[h];
            // Its weight next to that of the normal body.
            let part = self.rig.build.mass[i] / MASS[i];
            let q = *b.rotation();
            let p = b.translation();
            let foot = matches!(i, LEFT_FOOT | RIGHT_FOOT);
            if (foot || self.state == State::Rising) && p.y < 0.25 {
                let collider = b.colliders()[0];
                support |= w.narrow_phase.contact_pairs_with(collider).any(|pair| {
                    pair.has_any_active_contact()
                        && pair
                            .manifolds()
                            .iter()
                            .any(|m| m.data.normal.y.abs() > 0.68)
                        && (w.colliders[pair.collider1].user_data == 0
                            || w.colliders[pair.collider2].user_data == 0)
                });
            }
            let active = self.strength * self.rig.strength(i);
            let hz = if foot {
                38.
            } else if i <= HEAD {
                22.
            } else {
                30.
            };
            // Slack muscles track the stance slowly instead of snapping to it.
            // Scaling the frequency keeps the return damped.
            let tone = self.tone.of(i).max(if foot { 0.6 } else { 0. });
            let hz = hz * (0.08 + 0.92 * tone * tone.sqrt());
            let v = ((pose[i].translation - self.previous[i].translation) / DT)
                .clamp_length_max(3.4);
            let omega = (short_arc(pose[i].rotation * self.previous[i].rotation.inverse()) / DT)
                .clamp_length_max(16.);
            let v = v.lerp(ride[i], if i == PELVIS { 0. } else { 1. - tone });
            let mut error = pose[i].translation + shift[i] - p;
            let lower = i >= LEFT_LEG && self.state == State::Rising;
            let replant = foot && lower;
            if replant {
                // Free a rolled boot before pulling it under the body. Avoid
                // sweeping the outside edge along the mat.
                let upright = (q * V::Y).y;
                let lift = smooth((0.97 - upright) / 0.42);
                error.y += lift * 0.099;
                error.y += smooth((0.85 - upright) / 0.7) * 0.035;
            }
            let acceleration = error * (hz * hz) + (v - b.linvel()) * (1.58 * hz);
            // On its feet, the legs hold the trunk up even while it is loose.
            let bear = if i <= CHEST && self.upright() {
                tone.max(legs)
            } else {
                tone
            };
            let g = if foot { -11. } else { 9.81 * bear };
            let limit = if replant {
                252.
            } else if foot {
                115.
            } else {
                48.
            };
            forces[i] = (acceleration + V::Y * g).clamp_length_max(limit) * (b.mass() * active);
            if replant {
                // Stagger toe clearance so the lead leg carries the push-off.
                let lift = smooth((0.95 - (q * V::Y).y) / 0.36);
                let lead = (i == LEFT_FOOT) == (self.support.lead == 0);
                let t = self.support.progress;
                let release = if lead {
                    smooth((t - 0.12) / 0.16) * smooth((0.61 - t) / 0.18)
                } else {
                    smooth((t - 0.32) / 0.21) * smooth((1.37 - t) / 0.29)
                };
                let clearance = (0.22 - p.y).max(0.);
                let lift_force =
                    ((clearance * 4000. - b.linvel().y * 75.).clamp(0., 550.)) * release * part;
                forces[i].y += lift * lift_force * self.rig.strength(i);
            }
            net += forces[i];
            mass += b.mass();
            let rot = short_arc(pose[i].rotation * q.inverse());
            let freq = if lower {
                if foot { 60. } else { 42. }
            } else {
                hz + 6. * tone
            };
            let alpha = rot * (freq * freq) + (omega - b.angvel()) * (1.52 * freq);
            let inertia = b.mass_properties().effective_angular_inertia();
            let max = part * if i <= CHEST {
                165.
            } else if i >= LEFT_LEG {
                115.
            } else {
                54.
            };
            let torque = (inertia * alpha.clamp_length_max(if replant { 2800. } else { 1250. }))
                .clamp_length_max(max);
            torques[i] = torque * active;
            if lower {
                torques[i] += (rot * 18. - b.angvel() * 0.83).clamp_length_max(32.) * active * part;
            }
        }
        // Project out rigid rotation as well as translation in free flight.
        // The remaining servo impulses can change shape, but cannot rotate
        // the system by adding angular momentum from outside.
        if !support {
            self.cancel_free_torque(w, &mut forces, &mut torques);
        }
        // Loose legs carry less than body weight, so the body sags with them.
        let carry = if self.upright() {
            mass * (4.5 + 19.5 * legs * legs)
        } else {
            mass * 24.
        };
        let reaction = if support {
            flat(net).clamp_length_max(mass * 10.) + V::Y * net.y.clamp(0., carry)
        } else {
            V::ZERO
        };
        for (i, &h) in self.rig.body.iter().enumerate() {
            let b = &mut w.bodies[h];
            let share = (net - reaction) * (b.mass() / mass);
            b.apply_impulse((forces[i] - share) * DT, true);
            b.apply_torque_impulse(torques[i] * DT, true);
        }
    }

    fn cancel_free_torque(&self, w: &PhysicsWorld, forces: &mut [V; N], torques: &mut [V; N]) {
        let center = self.rig.center(w).0;
        let mut total = V::ZERO;
        let mut columns = [V::ZERO; 3];
        for (i, h) in self.rig.body.iter().enumerate() {
            let b = &w.bodies[*h];
            let r = b.center_of_mass() - center;
            total += torques[i] + r.cross(forces[i]);
            let inertia = b.mass_properties().effective_angular_inertia();
            // Parallel-axis theorem in world coordinates.
            for (col, axis) in columns.iter_mut().zip([V::X, V::Y, V::Z]) {
                *col += inertia * axis + r.cross(axis.cross(r)) * b.mass();
            }
        }
        let [x, y, z] = columns;
        let det = x.dot(y.cross(z));
        if det < 1e-6 {
            return;
        }
        let alpha = V::new(
            total.dot(y.cross(z)),
            total.dot(z.cross(x)),
            total.dot(x.cross(y)),
        ) / det;
        for (i, h) in self.rig.body.iter().enumerate() {
            let b = &w.bodies[*h];
            forces[i] -= alpha.cross(b.center_of_mass() - center) * b.mass();
            torques[i] -= b.mass_properties().effective_angular_inertia() * alpha;
        }
    }

    pub(crate) fn passive(&mut self, w: &mut PhysicsWorld) {
        // Opposite joint torques preserve total angular momentum.
        let (spring, damping) = match self.state {
            // `hold` has the passive joints of a body that is down.
            State::Unconscious | State::Dead | State::Fallen => (0., 0.),
            _ => (0., 0.72),
        };
        for (i, &parent) in PARENT.iter().enumerate().skip(1) {
            let (a, b) = (self.rig.body[parent], self.rig.body[i]);
            let (p, c) = (&w.bodies[a], &w.bodies[b]);
            let q = (*p.rotation()).inverse() * *c.rotation();
            let angle = short_arc(q);
            let wrel = c.angvel() - p.angvel();
            let rest = match i {
                5 | 8 => -0.55,
                11 | 14 => 0.36,
                _ => 0.,
            };
            let stretch = *p.rotation() * (angle - V::X * rest);
            let inertia = c.mass_properties().effective_angular_inertia();
            let heavy = self.rig.heavy[i];
            let scale = if self.rig.injury[i] == Injury::Healthy {
                1.
            } else {
                0.18
            };
            let mut torque = inertia * (stretch * spring + wrel * damping);
            // Shoulder end-stop resistance begins before the hard solver row.
            // This prevents the arm wrapping behind the back during a post.
            if matches!(i, LEFT_ARM | RIGHT_ARM) && scale == 1. && damping > 0. {
                let local_rate = p.rotation().inverse() * wrel;
                let mut end_stop = V::ZERO;
                for (k, [lo, hi]) in limits(i).into_iter().enumerate() {
                    let a = angle[k];
                    let error = a - a.clamp(lo + 0.20, hi - 0.20);
                    if error != 0. {
                        end_stop[k] = error * 78. + local_rate[k] * 3.6;
                    }
                }
                torque += *p.rotation() * end_stop * heavy;
            }
            let j = torque.clamp_length_max(heavy * if matches!(i, LEFT_ARM | RIGHT_ARM) {
                87.
            } else {
                19.
            }) * (DT * scale);
            w.bodies[a].apply_torque_impulse(j, true);
            w.bodies[b].apply_torque_impulse(-j, true);
            // Use swing components for injury to avoid false positives near a twist singularity.
            if i > HEAD && scale == 1. {
                let axis = (q.xyz() * q.w.signum()).clamp(-V::ONE, V::ONE);
                let over = limits(i).iter().zip(axis.to_array()).any(|([lo, hi], v)| {
                    let a = 2. * v.asin();
                    a < lo - 0.38 || a > hi + 0.38
                });
                self.strain[i] = if over {
                    self.strain[i] + DT
                } else {
                    (self.strain[i] - 2. * DT).max(0.)
                };
                if self.strain[i] >= 0.085 {
                    self.rig.injure(w, i, Injury::Dislocation)
                }
            }
        }
    }
}
