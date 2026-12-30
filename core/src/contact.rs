//! What a blow from outside does to a body: harm, loosened muscles and a stagger.
use super::*;

pub(crate) struct Blow {
    pub part: usize,
    pub point: V,
    pub j: V,
}

impl Character {
    pub fn receive(&mut self, w: &mut PhysicsWorld, tick: u32, blow: Blow) {
        let Blow {
            part,
            point,
            j,
        } = blow;
        let strength = j.length();
        let dir = j.normalize_or_zero();
        let front = Q::from_rotation_y(self.plan.yaw) * V::Z;
        let side = 1. - dir.dot(front).abs();
        let back = dir.dot(front).max(0.);
        let (pain, stun, topple) = match part {
            HEAD => (0.56, 0.021, 0.019),
            CHEST | WAIST => (0.31, 0.008, 0.016),
            PELVIS => (0.25, 0.005, 0.013),
            LEFT_ARM..=RIGHT_FIST => (0.16, 0.004, 0.0095),
            _ => (0.21, 0.004, 0.021),
        };
        let severity = strength * (1. + 0.26 * side + 0.38 * back);
        let damage = (pain * severity).min(self.health);
        self.last = Some(Impact {
            tick,
            part,
            point: point.to_array(),
            direction: dir.to_array(),
            momentum: strength,
            damage,
        });
        self.rig.overload(w, part, point, j);
        self.health -= damage;
        let braced = self.bracing(w, part, point, dir);
        self.balance = (self.balance - severity / self.rig.heft * topple * (1. - 0.66 * braced)).max(0.);
        self.shock += severity * stun;
        if self.health <= 0. {
            self.change(State::Dead);
            return;
        }
        if self.state == State::Unconscious {
            return;
        }
        if self.shock > 1. {
            self.change(State::Unconscious);
            return;
        }
        self.jolt(part, strength);
        let (strength, severity) = (strength / self.rig.heft, severity / self.rig.heft);
        if !self.upright() || self.stand.is_some() {
            return;
        }
        self.recoil(part, braced, dir, strength, severity);
        if self.balance <= 0. {
            self.change(State::Fallen);
        } else {
            self.stagger(dir, severity);
        }
    }

    /// The heavier a segment, the less the same blow shakes it.
    pub fn jolt(&mut self, part: usize, momentum: f32) {
        self.tone.hit(part, momentum / (self.rig.build.mass[part] / MASS[part]));
    }

    /// Muscles that let go because it hurts do so whatever the segment weighs.
    pub fn startled(&mut self, part: usize, much: f32) {
        self.tone.hit(part, much);
    }

    pub fn perturb(&mut self, w: &PhysicsWorld, part: usize, point: V, j: V) {
        self.jolt(part, j.length());
        if !self.upright() || self.stand.is_some() {
            return;
        }
        let dir = j.normalize_or_zero();
        let strength = j.length() / self.rig.heft;
        let braced = self.bracing(w, part, point, dir);
        self.recoil(part, braced, dir, strength, strength);
        self.stagger(dir, strength);
    }

    fn bracing(&self, w: &PhysicsWorld, part: usize, point: V, dir: V) -> f32 {
        // A braced torso can translate into a step. A glancing hit with
        // leverage about the chest still tips the upper body. Scale with
        // support and perpendicular moment arm, not a fixed hit threshold.
        if part == CHEST {
            let lever = (point - w.bodies[self.rig.body[CHEST]].translation())
                .cross(dir)
                .length();
            let load = match [LEFT_FOOT, RIGHT_FOOT].map(|i| self.rig.grounded(w, i)) {
                [true, true] => 1.,
                [false, false] => 0.,
                _ => 0.83, // a loaded support leg can still redirect a step
            };
            let upright = (*w.bodies[self.rig.body[CHEST]].rotation() * V::Y).y;
            pose::smooth(1. - lever / 0.09) * load * pose::smooth((upright - 0.65) / 0.3)
        } else {
            0.
        }
    }

    fn recoil(&mut self, part: usize, braced: f32, dir: V, strength: f32, severity: f32) {
        self.plan.carry = braced * pose::smooth((strength - 25.) / 45.);
        self.plan.recoil += flat(dir) * (severity * 0.004).min(0.4);
        self.plan.lean +=
            flat(dir) * (severity * 0.0045).min(0.22) * if part >= LEFT_LEG { -0.64 } else { 1. };
    }
    fn stagger(&mut self, dir: V, severity: f32) {
        if severity > 12. {
            self.change(State::Stumbling);
            self.plan.react(dir, severity);
        }
    }
}
