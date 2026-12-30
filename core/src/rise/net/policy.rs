//! The learner and the deployed controller share this exact observation,
//! forward pass and action filter. The body knows what it is trying to do, `PLAN`, but
//! never the name or the measures of the ground.
use super::*;

/// How wide the network of `YATMAZ08` was. Such files are widened when they are read,
/// `widen`, and then do bit for bit what they did before.
mod narrow {
    pub const OBS: usize = super::BODY;
    pub const HIDDEN: usize = 24;
    pub const ACTIONS: usize = super::ACTIONS - 1;
    pub const TRUNK: usize = (OBS + 1) * HIDDEN;
    pub const ACTOR: usize = TRUNK + (HIDDEN + 1) * ACTIONS;
}
pub const OLD_HIDDEN: usize = narrow::HIDDEN;
pub const NARROW: usize = narrow::ACTOR;

pub const GRIP_INPUTS: usize = 2 * 8;
/// What it feels, the whole input of `YATMAZ08`.
pub const BODY: usize = 12 + 6 * (N - 1) + 6 * 4 + 5 + 2 * 8 + GRIP_INPUTS;
/// Where the attempt stands: one of nine stages, seconds in it, how long its goal has
/// held, side, front foot, failed tries.
pub const PLAN: usize = 9 + 6;
pub const OBS: usize = BODY + PLAN;
pub const HIDDEN: usize = 48;
// 15 springs, 37 independent angular axes, one handover, two hands, patience.
const HANDOVER: usize = 15 + 37;
pub const ACTIONS: usize = HANDOVER + 1 + 2 + 1;
/// Action of the first hand.
pub const HANDS: usize = HANDOVER + 1;
const PATIENCE: usize = HANDS + 2;
/// A hand takes hold at a wish of 0.8, see `Rise::take_hold`. Exploration has to get there
/// from 0 now and then, or holding on could never be learned.
const WISH: f32 = 4.;
pub const TRUNK: usize = (OBS + 1) * HIDDEN;
pub const ACTOR: usize = TRUNK + (HIDDEN + 1) * ACTIONS;
const PERIOD: u8 = 12;
pub type InputVec = [f32; OBS];
pub type ActionVec = [f32; ACTIONS];

pub fn linear(row: &[f32], x: &[f32]) -> f32 {
    x.iter().zip(&row[1..]).fold(row[0], |v, (a, b)| v + a * b)
}
pub fn forward(w: &[f32], x: &InputVec) -> ([f32; HIDDEN], ActionVec) {
    let h = std::array::from_fn(|j| {
        let z = linear(&w[j * (OBS + 1)..], x);
        z / (1. + z.abs())
    });
    (
        h,
        std::array::from_fn(|j| linear(&w[TRUNK + j * (HIDDEN + 1)..], &h)),
    )
}

/// The same function in the wider network: what is new gets weight 0, and adding 0 changes
/// no bit of a sum.
pub(super) fn widen(old: &[f32]) -> Vec<f32> {
    assert_eq!(old.len(), narrow::ACTOR);
    let mut new = vec![0.; ACTOR];
    let mut copy = |from: usize, to: usize, n: usize| new[to..to + n].copy_from_slice(&old[from..from + n]);
    for j in 0..narrow::HIDDEN {
        copy(j * (narrow::OBS + 1), j * (OBS + 1), narrow::OBS + 1);
    }
    for j in 0..narrow::ACTIONS {
        copy(narrow::TRUNK + j * (narrow::HIDDEN + 1), TRUNK + j * (HIDDEN + 1), narrow::HIDDEN + 1);
    }
    new
}

fn observe(
    s: &Sense,
    w: &PhysicsWorld,
    rig: &Rig,
    holds: &hold::Holds,
    things: &[hold::Thing],
    plan: &[f32; PLAN],
) -> InputVec {
    let body = |i: usize| &w.bodies[rig.body[i]];
    let local = s.chest.inverse();
    let mut x = [0.; OBS];
    let mut out = x.iter_mut();
    let mut push = |v: V| {
        for a in v.to_array() {
            *out.next().unwrap() = a.clamp(-1., 1.);
        }
    };
    push(local * w.gravity.normalize_or(-V::Y));
    push(s.pelvis.inverse() * w.gravity.normalize_or(-V::Y));
    push(local * s.vel * 0.5);
    push(local * body(CHEST).angvel() * 0.2);
    for i in 1..N {
        push(tissue::angles(w, rig, i) * 0.5);
        let parent = body(PARENT[i]);
        push(parent.rotation().inverse() * (body(i).angvel() - parent.angvel()) * 0.1);
    }
    let limbs = [LEFT_FIST, RIGHT_FIST, 11, 14, LEFT_FOOT, RIGHT_FOOT];
    for i in limbs {
        push(local * body(i).linvel() * 0.5);
    }
    for i in limbs {
        *out.next().unwrap() = s.load[i];
    }
    // Compare with a normal trunk in this very pose, so leaning alone
    // contributes nothing. Include carried mass even when held in a hand.
    let origin = body(CHEST).translation();
    let offset =
        |i: usize, at: [f32; 3]| body(i).translation() - origin + body(i).rotation() * V::from(at);
    let (mut base, mut actual) = (V::ZERO, V::ZERO);
    let (mut normal, mut kilos) = (0., 0.);
    for i in [PELVIS, WAIST, CHEST] {
        base += offset(i, [0.; 3]) * MASS[i];
        normal += MASS[i];
        actual += offset(i, rig.build.center[i]) * rig.build.mass[i];
        kilos += rig.build.mass[i];
    }
    for load in &rig.loads {
        actual += offset(load.part, load.at) * load.kilos;
        kilos += load.kilos;
    }
    let shift = local * (actual / kilos - base / normal);
    // Full scale at 50% weight or strength change, double burden, 10 cm offset.
    for value in [
        (rig.heft - 1.) * 2.,
        (rig.power - 1.) * 2.,
        rig.burden - 1.,
        shift.z * 10.,
        shift.x * 10.,
    ] {
        *out.next().unwrap() = value.clamp(-1., 1.);
    }
    // Anatomical left, then right, independent of the side of the roll.
    for pair in [crate::soil::footing(w, rig, s.yaw), holds.sense(s, w, rig, things)] {
        for value in pair.into_iter().flatten() {
            *out.next().unwrap() = value;
        }
    }
    for (to, value) in out.by_ref().zip(plan) {
        *to = *value;
    }
    debug_assert_eq!(out.len(), 0);
    x
}

#[derive(Clone)]
pub(crate) struct Drive {
    remaining: u8,
    target: ActionVec,
    smooth: ActionVec,
}
impl Default for Drive {
    fn default() -> Self {
        // Rise is created inside a physics tick. The first choice is on the next tick.
        Self {
            remaining: 1,
            target: [0.; ACTIONS],
            smooth: [0.; ACTIONS],
        }
    }
}
impl Drive {
    fn choose(&mut self, a: ActionVec) {
        self.target = a.map(|z| z.clamp(-1., 1.));
        self.remaining = PERIOD;
    }
    pub(in crate::rise) fn step(
        &mut self,
        net: &RollNet,
        s: &Sense,
        w: &PhysicsWorld,
        rig: &Rig,
        holds: &hold::Holds,
        things: &[hold::Thing],
        plan: &[f32; PLAN],
    ) {
        if self.remaining == 0 {
            self.choose(forward(&net.weights()[OLD_PARAMS..], &observe(s, w, rig, holds, things, plan)).1);
        }
        self.remaining -= 1;
        for (y, &a) in self.smooth.iter_mut().zip(&self.target) {
            *y += 0.18 * (a - *y);
        }
    }
    pub(in crate::rise) fn dwell(&self, base: f32) -> f32 {
        let y = self.smooth[HANDOVER];
        // Patience can only add to that. The support test must hold all the while.
        (base + y * if y > 0. { 0.16 } else { 0.06 }).clamp(0.02, 0.24)
            + 0.5 * self.smooth[PATIENCE].max(0.)
    }
    /// Continuous left/right offsets. Zero leaves the core's grip decision intact.
    pub(in crate::rise) fn lean(&self) -> [f32; 2] {
        [1, 2].map(|k| (WISH * self.smooth[HANDOVER + k]).clamp(-1., 1.))
    }
    pub(in crate::rise) fn corrections(&self) -> [(V, f32); N] {
        let mut out = [(V::ZERO, 1.); N];
        let mut j = 0;
        for (i, (angle, scale)) in out.iter_mut().enumerate().skip(1) {
            for axis in 0..tissue::axes(i) {
                angle[axis] = self.smooth[j];
                j += 1;
            }
            *angle = angle.clamp_length_max(1.) * 0.9;
            *scale = 1. + 0.85 * self.smooth[j];
            j += 1;
        }
        debug_assert_eq!(j, HANDOVER);
        out
    }
}
impl Rise {
    pub(in crate::rise) fn plan(&self) -> [f32; PLAN] {
        let mut x = [0.; PLAN];
        x[self.stage as usize] = 1.;
        let steps = matches!(self.stage, Stage::Step | Stage::Lunge);
        x[9..].copy_from_slice(&[
            (self.time * 0.5).min(1.),
            (self.held * 5.).min(1.),
            self.side,
            if !steps { 0. } else if self.front == 0 { 1. } else { -1. },
            (self.tries as f32 * 0.25).min(1.),
            f32::from(self.retry),
        ]);
        x
    }
}
impl World {
    /// Training draws noise outside the game, before the same decision tick.
    pub fn rise_input(&self, id: usize) -> Option<InputVec> {
        let f = &self.characters[id];
        if f.rise.as_ref()?.policy.remaining != 0 || !f.net.as_ref()?.learned() {
            return None;
        }
        Some(observe(
            &Sense::new(&self.world, &f.rig),
            &self.world,
            &f.rig,
            &f.rise.as_ref()?.holds,
            &f.things,
            &f.rise.as_ref()?.plan(),
        ))
    }
    pub fn rise_action(&mut self, id: usize, a: ActionVec) {
        let drive = &mut self.characters[id].rise.as_mut().unwrap().policy;
        assert!(drive.remaining == 0 && a.iter().all(|v| v.is_finite()));
        drive.choose(a);
    }
    pub fn rise_state(&self, id: usize) -> State {
        self.characters[id].state
    }
}
