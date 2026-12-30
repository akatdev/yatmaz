//! Loaded sole friction and contact-driven stand-up.
use super::*;
use pose::{Planner, smooth};
use rapier3d::prelude::{
    GenericJointBuilder, ImpulseJointHandle, JointAxesMask, JointAxis, MotorModel,
};

/// The sole rests on this block instead of leaning against its side.
fn on_top(
    w: &PhysicsWorld,
    boot: &rapier3d::prelude::RigidBody,
    block: &rapier3d::prelude::Collider,
) -> bool {
    let (height, _) = effort::ground(w, boot.translation());
    height > 0.01 && block.compute_aabb().maxs.y > height - 0.01 && boot.translation().y > height
}

#[derive(Clone)]
struct Plant {
    joint: ImpulseJointHandle,
    world: V,
    local: V,
    level: bool,
}
#[derive(Clone, Default)]
pub(crate) struct Support {
    soles: [Option<Plant>; 2],
    pub lead: usize,
    pub progress: f32,
    pub gather: f32,
    pub fold: f32,
}

impl Support {
    pub fn begin(&mut self, w: &PhysicsWorld, rig: &Rig, aim: V) -> Planner {
        let hip = w.bodies[rig.body[0]].translation();
        let yaw = aim.x.atan2(aim.z);
        let mut plan = Planner::new(flat(hip), yaw);
        let mut best = f32::NEG_INFINITY;
        let mut shift = V::ZERO;
        for (k, i) in [LEFT_FOOT, RIGHT_FOOT].into_iter().enumerate() {
            let b = &w.bodies[rig.body[i]];
            let ankle = b.position().transform_point(rig.frame.anchors(i).1);
            let lead_ankle = plan.feet[k]
                + if k == 1 {
                    Q::from_rotation_y(yaw) * V::Z * 0.41
                } else {
                    V::ZERO
                };
            let delta = flat(ankle - lead_ankle);
            let other = w.bodies[rig.body[[RIGHT_FOOT, LEFT_FOOT][k]]].translation();
            let rear = plan.feet[1 - k]
                - if k == 1 {
                    Q::from_rotation_y(yaw) * V::Z * 0.41
                } else {
                    V::ZERO
                };
            let travel = flat(other - rear - delta.clamp_length_max(0.25)).length();
            // Avoid passing one boot through the other during the turn.
            let crossed = (other - b.translation())
                .dot(aim.normalize_or_zero())
                .max(0.);
            let score = if rig.grounded(w, i) { 0.27 } else { 0. } - travel * 1.2 - crossed * 1.75
                + (*b.rotation() * V::Y).y * 0.25
                - delta.length()
                + rig.strength(i) * 0.34;
            if score > best {
                best = score;
                self.lead = k;
                shift = delta.clamp_length_max(0.31);
            }
        }
        self.progress = 0.;
        self.gather = 0.;
        self.fold = 1.;
        let base = (flat(hip) + shift).clamp(V::splat(-HALF + 0.48), V::splat(HALF - 0.48));
        plan = Planner::new(base, yaw);
        plan.frame = rig.frame;
        // Mirror the half-kneel when the right leg has better purchase.
        plan.lead = self.lead;
        if self.lead == 1 {
            for k in 0..2 {
                plan.feet[k] +=
                    Q::from_rotation_y(yaw) * V::Z * (if k == 0 { -0.41 } else { 0.41 });
            }
        }
        plan
    }
    pub fn advance(&mut self, w: &PhysicsWorld, rig: &Rig, age: f32) {
        // Slow the transition until a real foot carries load. A timeout allows a
        // trapped leg to try the next phase. Unsuccessful rises can retry.
        let [l, r] = [LEFT_FOOT, RIGHT_FOOT].map(|i| rig.grounded(w, i));
        let lead = [l, r][self.lead];
        let rate = if self.progress < 0.68 || lead || age > 1.06 {
            1.
        } else {
            0.14
        };
        let rate = if self.progress > 1.12 && !(l && r) && age < 1.62 {
            0.42
        } else {
            rate
        };
        self.progress += rate * DT;
        self.gather = smooth((self.progress - 0.19) / 0.46);
        self.fold = 1. - smooth((self.progress - 0.72) / 0.49);
    }

    pub fn rise(&self) -> f32 {
        smooth((self.progress - 0.68) / 1.06)
    }

    /// Static friction for the untethered body. Solver friction has no memory of
    /// where a sole stood, so a standing body creeps. The same springs hold the
    /// spot, but with at most a fifth of the load that sole really carries.
    pub fn stick(&mut self, w: &mut PhysicsWorld, rig: &Rig, load: [f32; 2]) {
        self.grip(w, rig, load.map(|n| n > 40. * rig.heft));
        for (sole, n) in self.soles.iter().zip(load) {
            if let Some(sole) = sole
                && let Some(joint) = w.impulse_joints.get_mut(sole.joint, true)
            {
                for axis in [JointAxis::LinX, JointAxis::LinZ] {
                    joint.data.set_motor_max_force(axis, 0.2 * n);
                }
                joint.data.set_motor_max_force(JointAxis::AngY, 0.02 * n);
            }
        }
    }

    // Short-lived planar springs supplement Coulomb friction on loaded soles.
    // They cannot lift the foot or prevent it from rolling. No body is teleported.
    pub fn grip(&mut self, w: &mut PhysicsWorld, rig: &Rig, plant: [bool; 2]) {
        for (k, i) in [LEFT_FOOT, RIGHT_FOOT].into_iter().enumerate() {
            let h = rig.body[i];
            let b = &w.bodies[h];
            let up = (*b.rotation() * V::Y).y;
            let active = plant[k] && rig.grounded(w, i);
            let level = up > 0.945;
            if let Some(sole) = &self.soles[k] {
                let at = b.position().transform_point(sole.local);
                if !active
                    || (!sole.level
                        && at.y
                            > if sole.world.y > 0.05 {
                                sole.world.y
                            } else {
                                0.
                            } + 0.013)
                    || flat(at - sole.world).length() > 0.045
                    || (level != sole.level)
                {
                    let joint = sole.joint;
                    w.remove_impulse_joint(joint);
                    self.soles[k] = None;
                } else {
                    continue;
                }
            }
            if !active {
                continue;
            }
            let b = &w.bodies[h];
            let c = b.colliders()[0];
            let floor = w.contact_pairs_with(c).find_map(|pair| {
                let other = if pair.collider1 == c {
                    pair.collider2
                } else {
                    pair.collider1
                };
                let col = &w.colliders[other];
                if col.user_data == 0 && (col.translation().y < 0. || on_top(w, b, col)) {
                    col.parent()
                } else {
                    None
                }
            });
            let Some(floor) = floor else { continue };
            // An edge may pivot about the contact point. Once flat, load the
            // middle of the sole and resist twisting instead of fixing yaw.
            let down = b.rotation().inverse() * -V::Y;
            let local = if level {
                V::ZERO
            } else {
                let sign = down.map(|x| if x.abs() < 0.055 { 0. } else { x.signum() });
                sign * V::new(0.052, 0.036, 0.122) + down * 0.02
            };
            let world = b.position().transform_point(local);
            let anchor = w.bodies[floor].position().inverse_transform_point(world);
            let mut joint = GenericJointBuilder::new(JointAxesMask::empty())
                .local_anchor1(anchor)
                .local_anchor2(local)
                .contacts_enabled(true);
            for axis in [JointAxis::LinX, JointAxis::LinZ] {
                joint = joint
                    .motor_model(axis, MotorModel::ForceBased)
                    .motor_position(axis, 0., 205000. * rig.heft, 1650. * rig.heft)
                    .motor_max_force(axis, rig.heft * if level { 980. } else { 225. });
            }
            if level {
                joint = joint
                    .motor_model(JointAxis::AngY, MotorModel::ForceBased)
                    .motor_velocity(JointAxis::AngY, 0., 62. * rig.heft)
                    .motor_max_force(JointAxis::AngY, 32. * rig.heft);
            }
            let joint = w.insert_impulse_joint(floor, h, joint);
            self.soles[k] = Some(Plant {
                joint,
                world,
                local,
                level,
            });
        }
    }
}
