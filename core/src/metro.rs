//! Standalone accelerating carriage experiment. Car axes: +Z along the track.
use super::*;
use rapier3d::prelude::{ColliderBuilder, Pose, RigidBodyBuilder};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rider {
    Free,
    Pole,
    Forward,
    Backward,
    Side,
}
impl Rider {
    fn yaw(self) -> Q {
        Q::from_rotation_y(match self {
            Self::Backward => std::f32::consts::PI,
            Self::Side => std::f32::consts::FRAC_PI_2,
            _ => 0.,
        })
    }
    fn seated(self) -> bool {
        !matches!(self, Self::Free | Self::Pole)
    }
}

// Smooth acceleration and a shorter, stronger brake with equal speed change.
pub fn profile(t: f32) -> f32 {
    let pulse = |start: f32, duration: f32| {
        let p = ((t - start) / duration).clamp(0., 1.);
        if p > 0. && p < 1. {
            (std::f32::consts::PI * p).sin().powi(2)
        } else {
            0.
        }
    };
    1.0 * pulse(0.5, 3.) - 2.5 * pulse(4.5, 1.2)
}

fn pose(r: Rider) -> [Pose; N] {
    let yaw = r.yaw();
    let rx = Q::from_rotation_x;
    let rz = Q::from_rotation_z;
    let mut q = [yaw; N];
    q[CHEST] = yaw * rx(0.055);
    q[HEAD] = yaw * rx(0.09);
    for (k, s) in [(0, 1.), (3, -1.)] {
        let arm = LEFT_ARM + k;
        let leg = LEFT_LEG + k;
        q[arm] = yaw * rz(0.19 * s) * rx(if r.seated() { -0.4 } else { -0.04 });
        q[arm + 1] = yaw * rz(0.12 * s) * rx(if r.seated() { -1.45 } else { -0.42 });
        if r == Rider::Pole && k == 0 {
            q[arm] = yaw * rz(0.38) * rx(-0.83);
            q[arm + 1] = yaw * rz(0.15) * rx(-2.05);
        }
        q[arm + 2] = q[arm + 1];
        if r.seated() {
            q[leg] = yaw * rx(-1.54);
            q[leg + 1] = yaw * rx(-0.015);
        } else {
            q[leg] = yaw * rz(s * 0.11) * rx(-0.21 - s * 0.165);
            q[leg + 1] = yaw * rz(s * 0.11) * rx(0.21 - s * 0.165);
        }
    }
    pose::assemble(&Frame::default(), V::Y * if r.seated() { 0.588 } else { 0.977 }, q)
}

pub struct Carriage {
    w: PhysicsWorld,
    rig: Rig,
    kind: Rider,
    rest: [Pose; N],
    anchor: V,
    holding: bool,
    pub pole: Option<V>,
    pub grip_force: f32,
    sensed: f32,
    support: support::Support,
    fall_time: f32,
    brace: reflex::Brace,
}

impl Carriage {
    pub fn new(kind: Rider) -> Self {
        let mut w = arena();
        let rest = pose(kind);
        let anchor = rest[LEFT_FIST].translation;
        let pole = (kind == Rider::Pole).then_some(anchor + V::Z * 0.113);
        if let Some(p) = pole {
            w.insert(
                RigidBodyBuilder::fixed().translation(p.with_y(1.2)),
                ColliderBuilder::cylinder(1.2, 0.022).friction(0.55),
            );
        }
        if kind.seated() {
            for (at, size) in [
                (V::new(0., 0.38, 0.077), V::new(0.30, 0.045, 0.233)),
                (V::new(0., 0.77, -0.19), V::new(0.30, 0.36, 0.035)),
            ] {
                w.insert(
                    RigidBodyBuilder::fixed()
                        .rotation(V::Y * kind.yaw().to_scaled_axis().y)
                        .translation(kind.yaw() * at),
                    ColliderBuilder::cuboid(size.x, size.y, size.z).friction(0.69),
                );
            }
        }
        let rig = Rig::spawn(&mut w, 0, &rest);
        Self {
            w,
            rig,
            kind,
            rest,
            anchor,
            pole,
            holding: pole.is_some(),
            grip_force: 0.,
            sensed: 0.,
            support: Default::default(),
            fall_time: 0.,
            brace: Default::default(),
        }
    }
    pub fn positions(&self) -> [V; N] {
        self.rig.body.map(|h| self.w.bodies[h].translation())
    }
    pub fn center(&self) -> V {
        self.rig.center(&self.w).0
    }
    pub fn holding(&self) -> bool {
        self.holding
    }
    pub fn step(&mut self, acceleration: f32) {
        let a = if acceleration.is_finite() {
            acceleration.clamp(-14., 14.)
        } else {
            0.
        };
        // Nonrotating train frame. The inertial force is -mass * acceleration
        // on every part. Contact reactions come from the floor and furniture.
        self.w.gravity = V::new(0., -9.81, -a);
        self.sensed += (a - self.sensed) * DT * 6.;
        let bodies = self.rig.body;
        let hip = bodies[0];
        let (com, vel) = self.rig.center(&self.w);
        let seated = self.kind.seated();
        let ground = [LEFT_FOOT, RIGHT_FOOT].map(|i| self.rig.grounded(&self.w, i));
        if !seated && !self.holding && (self.fall_time > 0. || com.y < 0.90 && vel.y < -0.35) {
            self.fall_time += DT;
            self.brace
                .update(&mut self.w, &self.rig, vel, self.fall_time, None);
        }
        let release = pose::smooth(self.fall_time / 0.125);
        if !seated {
            // The soles hold no better than the load on them allows.
            let raw = [LEFT_FOOT, RIGHT_FOOT].map(|i| self.rig.load(&self.w, i));
            let weight = self.rig.mass(&self.w) * 9.81;
            let share = weight / (raw[0] + raw[1]).max(1.);
            let load = raw.map(|x| if release > 0.5 { 0. } else { x * share });
            self.support.stick(&mut self.w, &self.rig, load);
        }
        let mut targets = self.rest.map(|p| p.rotation);
        let lean = Q::from_rotation_x((self.sensed * 0.047).clamp(-0.21, 0.21));
        targets[1] = lean * targets[1];
        targets[2] = lean * targets[2];
        // Paired internal torques keep the rest joint angles. No world-space
        // position drives. Only the loaded feet may develop ankle torque.
        for i in 1..N {
            let k = PARENT[i];
            let ankle = matches!(i, LEFT_FOOT | RIGHT_FOOT);
            let (spring, drag, limit) = match i {
                1 | 2 => (960., 65., 125.),
                3 => (43., 2.6, 18.),
                4 if self.holding => (200., 11., 80.),
                5 if self.holding => (90., 5., 55.),
                4 | 7 => (57., 4., 36.),
                5 | 8 => (26., 1.8, 24.),
                6 | 9 => (5., 0.18, 5.),
                _ if ankle => (210., 10., 60.),
                _ => (1600., 85., 155.),
            };
            let v = short_arc(targets[k].inverse() * targets[i]);
            let joint = &mut self
                .w
                .impulse_joints
                .get_mut(self.rig.link[i], true)
                .unwrap()
                .data;
            for (axis, value) in AXES.into_iter().zip(v.to_array()) {
                joint.set_motor_model(axis, rapier3d::prelude::MotorModel::ForceBased);
                let tone = 1. - release * if i <= RIGHT_FIST { 0.98 } else { 0.965 };
                joint.set_motor_position(axis, value, spring * tone, drag * tone.sqrt());
                joint.set_motor_max_force(axis, limit);
                if matches!(i, 5 | 8 | 11 | 14) {
                    break;
                }
            }
        }
        if release == 0. && !seated && ground.contains(&true) && com.y > 0.68 {
            let [l, r] = [LEFT_FOOT, RIGHT_FOOT].map(|i| self.w.bodies[bodies[i]].translation());
            let error = flat(com - (l + r) * 0.5) + V::Z * (0.025 - self.sensed * 0.042);
            let correction = V::Y
                .cross(-error * 1450. - flat(vel) * 275.)
                .clamp_length_max(85.);
            for (k, i) in [LEFT_FOOT, RIGHT_FOOT].into_iter().enumerate() {
                if ground[k] {
                    let j = correction * (0.5 * DT);
                    self.w.bodies[hip].apply_torque_impulse(j, true);
                    self.w.bodies[bodies[i]].apply_torque_impulse(-j, true);
                }
            }
        }
        self.grip_force = 0.;
        if self.holding {
            let hand = &mut self.w.bodies[bodies[LEFT_FIST]];
            let error = self.anchor - hand.translation();
            if error.length() > 0.14 {
                self.holding = false
            } else {
                let f = (error * 4600. - hand.linvel() * 83.).clamp_length_max(325.);
                self.grip_force = f.length();
                hand.apply_impulse(f * DT, true);
            }
        }
        self.w.step();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(kind: Rider, scale: f32) -> Carriage {
        let mut c = Carriage::new(kind);
        for _ in 0..HZ {
            c.step(0.)
        }
        for t in 0..7 * HZ {
            c.step(scale * profile(t as f32 * DT));
            assert!(
                c.positions()
                    .iter()
                    .all(|v| v.is_finite() && v.y > 0. && v.length() < 4.5)
            );
            assert!(c.grip_force <= 325.01);
            if t < 4 * HZ {
                assert!(c.center().y > if kind.seated() { 0.63 } else { 0.9 });
            }
        }
        c
    }

    #[test]
    fn stop_profile_returns_to_rest_and_grip_has_a_limit() {
        let dv: f32 = (0..7 * HZ).map(|t| profile(t as f32 * DT) * DT).sum();
        assert!(dv.abs() < 0.001);
        assert!(run(Rider::Free, 0.).center().y > 0.95);
        assert!(run(Rider::Free, 1.).center().y < 0.5);
        let held = run(Rider::Pole, 1.);
        assert!(held.holding() && held.center().y > 0.80);
        assert!(!run(Rider::Pole, 1.25).holding());
    }

    #[test]
    fn seat_support_is_stable_in_three_orientations() {
        for r in [Rider::Forward, Rider::Backward, Rider::Side] {
            let c = run(r, 1.);
            assert!((0.52..0.64).contains(&c.positions()[PELVIS].y));
            assert!(c.positions()[HEAD].y > 1.18);
            assert_eq!(c.positions(), run(r, 1.).positions());
        }
    }
}
