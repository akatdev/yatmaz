//! Procedural reference poses. These are motor targets, never written into the physics world.
use super::*;

pub fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn rx(a: f32) -> Q {
    Q::from_rotation_x(a)
}
fn ry(a: f32) -> Q {
    Q::from_rotation_y(a)
}
fn rz(a: f32) -> Q {
    Q::from_rotation_z(a)
}
fn rest_ankle(k: usize) -> V {
    let s = if k == 0 { 1. } else { -1. };
    V::new(0.207 * s, ANKLE_Y, 0.205 * s)
}

// Solve a two-link leg in a vertical plane through the target ankle.
// `legs` are the lengths of thigh and shin.
pub(crate) fn leg_ik(yaw: Q, delta: V, min_length: f32, legs: [f32; 2]) -> [Q; 2] {
    let [a, b] = legs;
    let length = delta.length().clamp(min_length.max((a - b).abs() + 0.002), a + b - 0.002);
    let tilt = (-delta.z).atan2(-delta.y);
    let plane = yaw * rx(tilt) * rz(delta.x.atan2(delta.y.hypot(delta.z)));
    // Two equal bones bend alike.
    let bend = |a: f32, b: f32| {
        if a == b { length / (2. * a) } else { ((a * a + length * length - b * b) / (2. * a * length)).clamp(-1., 1.) }.acos()
    };
    [plane * rx(-bend(a, b)), plane * rx(bend(b, a))]
}
pub(crate) fn assemble(frame: &Frame, pelvis: V, angles: [Q; N]) -> [Pose; N] {
    let mut pose = [Pose::identity(); N];
    pose[0] = Pose::from_parts(pelvis, angles[0]);
    for i in 1..N {
        let (a, b) = frame.anchors(i);
        pose[i] = Pose::from_parts(
            pose[PARENT[i]].transform_point(a) - angles[i] * b,
            angles[i],
        );
    }
    pose
}
#[derive(Clone)]
pub struct Planner {
    pub base: V,
    pub yaw: f32,
    pub feet: [V; 2],
    swing: usize,
    phase: f32,
    start: V,
    goal: V,
    pub time: f32,
    /// 1 is an ordinary upright stance with the arms down, 0 crouched with the hands up, ready.
    pub calm: f32,
    pub walk: V,
    pub recoil: V,
    pub carry: f32,
    pub lean: V,
    pub lead: usize,
    pub catch: V,
    pub since_hit: f32,
    pub foot_yaw: [f32; 2],
    pub sway: f32,
    pub stress: f32,
    pub drive: V,
    pub droop: [f32; 2],
    /// Slack of the left leg minus the right: the body dips to that side.
    pub buckle: f32,
    /// How loose the trunk is. The hips then chase it instead of the plan.
    pub loose: f32,
    /// Its bones, as the rig has them.
    pub frame: Frame,
    /// How far the floor goes on each way, in m.
    pub half: f32,
}

impl Planner {
    pub fn new(base: V, yaw: f32) -> Self {
        Self {
            base,
            yaw,
            feet: [0, 1].map(|k| base + ry(yaw) * rest_ankle(k)),
            swing: 1,
            phase: 1.,
            start: V::ZERO,
            goal: V::ZERO,
            time: 0.,
            calm: 0.,
            walk: V::ZERO,
            recoil: V::ZERO,
            carry: 0.,
            lean: V::ZERO,
            lead: 0,
            catch: V::ZERO,
            since_hit: 99.,
            foot_yaw: [yaw; 2],
            sway: 0.,
            stress: 0.,
            drive: V::ZERO,
            droop: [0.; 2],
            buckle: 0.,
            loose: 0.,
            frame: Frame::default(),
            half: HALF,
        }
    }

    pub fn react(&mut self, dir: V, strength: f32) {
        self.catch = flat(dir).normalize_or_zero() * (strength * 0.008).clamp(0.11, 0.405);
        self.since_hit = 0.;
    }
    pub fn planted(&self) -> [bool; 2] {
        [0, 1].map(|k| k != self.swing || self.phase >= 1.)
    }
    fn stance(&self, k: usize) -> V {
        let mut v = rest_ankle(k);
        if self.lead == 1 {
            v.z = -v.z
        }
        v.x *= 1. - 0.42 * self.calm;
        v.z *= 1. - 0.80 * self.calm;
        self.base + ry(self.yaw) * v
    }
    pub fn update(&mut self, dir: V, aim: V, com: V, vel: V, stumble: f32) {
        self.time += DT;
        self.since_hit += DT;
        self.stress += (stumble - self.stress) * if stumble > 0. { 0.13 } else { 0.022 };
        let facing = ry(-self.yaw) * aim;
        self.yaw += facing.x.atan2(facing.z).clamp(-5. * DT, 5. * DT);
        self.walk += (dir - self.walk) * (DT * 14.);
        let speed = self.walk + self.recoil;
        self.drive += (ry(-self.yaw) * speed - self.drive) * 0.082;
        // Let translational momentum carry a recovery into a second step.
        self.recoil *= (-DT * (4.1 - self.carry * 1.38)).exp();
        self.carry *= (-DT * 1.35).exp();
        self.lean *= (-DT * 3.9).exp();
        self.base += speed * DT;
        // Hips and feet go where the loosened trunk is actually drifting.
        let drift = flat(com + vel * 0.06 - self.base);
        self.base += drift * (1. - (-DT * 8. * self.loose).exp());
        // The balance reference can only get a short distance ahead of the real mass.
        let offset = flat(self.base - com);
        self.base = flat(com) + offset.clamp_length_max(0.24);
        self.base = self
            .base
            .clamp(V::splat(-self.half + 0.42), V::splat(self.half - 0.42));
        // Place a catch step along the projected drift, then bring the trailing
        // foot under the body. Keep the opposite foot loaded throughout swing.
        let capture = flat(com - self.base + (vel - self.walk) * (com.y.max(0.1) / 9.81).sqrt());
        let reach = stumble * (0.34 + 0.5 * self.loose);
        let predict = (speed * 0.14 + capture * reach).clamp_length_max(0.31 + 0.16 * self.loose);
        let goals = [0, 1].map(|k| self.stance(k) + predict);
        let recovering = self.catch.length_squared() > 0.001;
        if self.phase >= 1. && (!recovering || self.since_hit >= 0.05) {
            let mut k = 1 - self.swing;
            if recovering {
                // The foot on the side of the disturbance steps first.
                k = usize::from((self.feet[1] - self.feet[0]).dot(self.catch) > 0.);
            } else if self.feet[k].distance(goals[k]) < 0.075 {
                k = 1 - k
            }
            if recovering || self.feet[k].distance(goals[k]) > 0.087 {
                self.swing = k;
                self.start = self.feet[k];
                let target = if recovering {
                    // Land past the point the body is really falling toward.
                    // The planned step is only a minimum for small pushes.
                    let along = self.catch.normalize_or_zero();
                    let fall = flat(com + vel * (com.y.max(0.1) / 9.81).sqrt() - self.start);
                    let need = fall.dot(along) + 0.06;
                    let step = along * need.clamp(self.catch.length(), 0.62)
                        + capture.clamp_length_max(0.25) * 0.42;
                    self.catch = V::ZERO;
                    self.start + step.clamp_length_max(0.66)
                } else {
                    goals[k]
                };
                let offset = flat(target - self.start).clamp_length_max(0.66);
                self.goal =
                    (self.start + offset).clamp(V::splat(-self.half + 0.2), V::splat(self.half - 0.2));
                self.phase = 0.;
            }
        }
        if self.phase < 1. {
            let k = self.swing;
            self.phase =
                (self.phase + DT * (4.65 + speed.length() * 1.17 + 0.54 * stumble)).min(1.);
            let lift = (self.phase * std::f32::consts::PI).sin();
            self.feet[k] = self.start.lerp(self.goal, smooth(self.phase))
                + V::Y * lift * (0.065 + 0.043 * stumble);
            self.foot_yaw[k] += (self.yaw - self.foot_yaw[k]) * lift * 0.41;
        }
        let weight =
            (self.phase * std::f32::consts::PI).sin() * if self.swing == 0 { -1. } else { 1. };
        self.sway += (weight - self.sway) * 0.16;
    }

    pub fn targets(&self, rise: f32, limp: f32) -> [Pose; N] {
        let yaw = ry(self.yaw);
        let breath = (self.time * 3.6).sin();
        let bob = (self.phase * std::f32::consts::PI).sin();
        let low = 1. - rise;
        let lean = yaw.inverse() * self.lean;
        let pace = self.walk.length();
        let rock = (self.time * 2.48).sin();
        let lower = self.stress * (0.041 + 0.044 * self.lean.length());
        let height = 0.937 + breath * 0.007
            - lower
            - 0.026 * bob
            - 0.019 * pace
            - 0.041 * limp
            - 0.57 * low
            - 0.07 * self.buckle.abs()
            + 0.043 * self.calm
            + self.frame.hips();
        let pelvis = self.base
            + yaw
                * V::new(
                    0.028 * self.sway + 0.009 * rock,
                    height,
                    -0.023 + 0.009 * breath,
                );
        let twist = -0.36 + 0.032 * rock - 0.068 * self.sway;
        let bow = 0.165
            + 0.055 * self.drive.z
            + lean.z
            + 0.024 * breath
            + 0.43 * low;
        let bow = bow + 0.26 * self.buckle.abs();
        let roll = -0.20 * self.buckle - lean.x - 0.043 * self.drive.x
            + 0.028 * self.sway;
        let twist = twist + 0.36 * self.calm;
        let bow = bow - 0.13 * self.calm;
        let mut angles = [Q::IDENTITY; N];
        angles[0] = yaw * rz(0.021 * self.sway - 0.24 * self.buckle) * ry(twist * 0.26);
        angles[1] = yaw * rz(roll * 0.55) * rx(bow * 0.58) * ry(twist * 0.53);
        angles[2] = yaw * rz(roll) * rx(bow) * ry(twist);
        angles[3] =
            yaw * rz(roll * 0.50) * rx(0.165 * (1. - self.calm) + 0.27 * bow);
        for (k, s) in [(0, 1.), (1, -1.)] {
            let arm = LEFT_ARM + k * 3;
            let leg = LEFT_LEG + k * 3;
            let upper = if k == 0 { -0.84 } else { -0.50 };
            let fore = if k == 0 { -2.83 } else { -2.95 };
            let spread = self.stress * (0.19 + self.lean.length() * 0.39);
            let out = 0.173 + spread + 0.21 * low;
            // A loosened arm sinks and comes back with its tone.
            let droop = self.droop[k];
            let local = ry(-s * 0.22) * rz(s * out);
            let a = upper + 0.04 * s * rock - 0.05 * s * self.sway
                + 0.033 * breath
                + low * 0.07
                + 0.86 * droop;
            let b = fore + spread * 1.48 + 0.06 * s * breath
                + low * 1.96
                + 1.55 * droop;
            angles[arm] = yaw * local * rx(a);
            angles[arm + 1] = yaw * local * rx(b);
            angles[arm + 2] = angles[arm + 1] * rx(0.18);
            if self.calm > 0. {
                let hang = yaw * rz(s * (0.13 + spread));
                angles[arm] = angles[arm].slerp(hang * rx(0.03), self.calm);
                angles[arm + 1] = angles[arm + 1].slerp(hang * rx(-0.22), self.calm);
                angles[arm + 2] = angles[arm + 2].slerp(hang * rx(-0.27), self.calm);
            }
            let hip = pelvis + angles[0] * self.frame.anchors(leg).0;
            let delta = yaw.inverse() * (self.feet[k] - hip);
            [angles[leg], angles[leg + 1]] = leg_ik(yaw, delta, 0.15, self.frame.legs());
            angles[leg + 2] = ry(self.foot_yaw[k] + s * 0.14);
        }
        assemble(&self.frame, pelvis, angles)
    }

    /// Ordinary standing on the feet where they are: nearly straight knees and
    /// the hips over the middle of the soles. The planner's own stance crouches.
    pub fn tall(&self) -> [Pose; N] {
        let yaw = ry(self.yaw);
        let mut angles = self.targets(1., 0.).map(|p| p.rotation);
        for a in &mut angles[..=HEAD] {
            *a = yaw;
        }
        let sole = V::new(0., 0., 0.058);
        let middle = (0..2)
            .map(|k| flat(self.feet[k] + angles[LEFT_FOOT + 3 * k] * sole))
            .sum::<V>()
            * 0.5;
        let hips = [LEFT_LEG, RIGHT_LEG].map(|leg| yaw * self.frame.anchors(leg).0);
        let height = (0..2)
            .map(|k| {
                let across = flat(middle + hips[k] - self.feet[k]).length_squared();
                self.feet[k].y - hips[k].y + ((0.873 * self.frame.leg()).powi(2) - across).sqrt()
            })
            .fold(f32::MAX, f32::min);
        let pelvis = middle + V::Y * height;
        for k in 0..2 {
            let delta = yaw.inverse() * (self.feet[k] - pelvis - hips[k]);
            let leg = LEFT_LEG + 3 * k;
            [angles[leg], angles[leg + 1]] = leg_ik(yaw, delta, 0.15, self.frame.legs());
        }
        assemble(&self.frame, pelvis, angles)
    }

    pub fn kneel(&self, pose: &mut [Pose; N], support: &support::Support) {
        let yaw = ry(self.yaw);
        let rise = support.rise();
        let low = 1. - rise;
        let side = if support.lead == 0 { 1. } else { -1. };
        let fold = support.fold;
        let shift = side * (0.083 * support.gather * low - 0.06 * fold);
        let y = 0.34 + 0.105 * support.gather;
        let pelvis = self.base
            + yaw
                * V::new(
                    shift,
                    y * (1. - rise) + pose[0].translation.y * rise + 0.57 * rise * low,
                    0.086 * fold,
                );
        let mut angles = pose.map(|p| p.rotation);
        let turn = 0.34 * side * fold;
        let bend = 1.02 - 0.19 * support.gather;
        for (i, flex) in [0.24, 0.62, bend, 0.72].into_iter().enumerate() {
            angles[i] = angles[i].slerp(yaw * rz(side * 0.26 * fold) * rx(flex) * ry(turn), low);
        }
        for (k, s) in [(0, 1.), (1, -1.)] {
            let leg = LEFT_LEG + 3 * k;
            let arm = LEFT_ARM + 3 * k;
            let rear = k != support.lead;
            let hip = pelvis + angles[0] * self.frame.anchors(leg).0;
            let mut ankle = self.feet[k];
            if rear {
                ankle += yaw
                    * V::new(
                        0.035 * s,
                        0.14 * fold + 0.108 * (fold * std::f32::consts::PI).sin(),
                        -0.155 * fold,
                    );
            }
            let delta = yaw.inverse() * (ankle - hip);
            [angles[leg], angles[leg + 1]] = leg_ik(yaw, delta, 0.235, self.frame.legs());
            if rear {
                angles[leg + 2] = yaw * ry(s * 0.14) * rx(1.05 * fold)
            }
            // One arm posts beside the knee while the other comes back up.
            let brace = if rear { low } else { fold };
            angles[arm] = angles[arm].slerp(yaw * rz(s * 0.28) * rx(0.16), brace);
            angles[arm + 1] = angles[arm + 1].slerp(yaw * rz(s * 0.21) * rx(-0.26), brace);
            angles[arm + 2] = angles[arm + 2].slerp(yaw * rx(-0.22), brace);
        }
        *pose = assemble(&self.frame, pelvis, angles);
    }
}
