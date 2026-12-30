//! Active fall response. Every hand/arm impulse has an equal reaction on the torso.
use super::*;
use pose::smooth;

#[derive(Clone, Default)]
pub(crate) struct Brace {
    heading: V,
    forward: Option<f32>,
    backward: f32,
    contact_time: [Option<f32>; 2],
}
impl Brace {
    /// Effort to stay long while falling forward: hips and back straighten so
    /// that the hands and the chest arrive before the head.
    pub fn arch(&self, age: f32) -> f32 {
        self.forward.unwrap_or(0.) * smooth(age / 0.1) * smooth((1.25 - age) / 0.35)
    }
    /// Falling backward, people sit down into it: hips and knees fold so that the
    /// seat lands first and from less height.
    pub fn sit(&self, age: f32) -> f32 {
        self.backward * smooth(age / 0.08) * smooth((0.75 - age) / 0.3)
    }
    pub fn update(&mut self, w: &mut PhysicsWorld, rig: &Rig, velocity: V, age: f32, busy: Option<usize>) {
        let thorax = rig.body[CHEST];
        let c = &w.bodies[thorax];
        let up = *c.rotation() * V::Y;
        let side = *c.rotation() * V::X;
        let fall = flat(velocity + up * 2.6 + c.linvel() * 0.3);
        if fall.length() > 0.16 {
            self.heading = self
                .heading
                .lerp(
                    fall.normalize(),
                    if self.heading == V::ZERO { 1. } else { 0.105 },
                )
                .normalize_or_zero();
        }
        // Classify once, before the chest rolls over or the hands brake the fall.
        let forward = *self.forward.get_or_insert_with(|| {
            let facing = flat(*c.rotation() * V::Z).normalize_or_zero();
            self.backward = smooth((-facing.dot(self.heading) - 0.50) / 0.30);
            smooth((facing.dot(self.heading) - 0.60) / 0.30)
        });
        if age >= 0.86 + forward * 0.54 {
            return;
        }
        let reaction = smooth((age - 0.018) / 0.105) * smooth((0.86 + forward * 0.54 - age) / 0.28);
        // Tuck on the back. Face down, extend the neck to keep the face clear.
        let head = rig.body[HEAD];
        let neck = *c.rotation() * Q::from_rotation_x(0.56 - 0.96 * forward);
        let error = short_arc(neck * w.bodies[head].rotation().inverse());
        let torque =
            (error * 20. + (c.angvel() - w.bodies[head].angvel()) * 1.25).clamp_length_max(24.)
                * (rig.heavy[HEAD] * rig.neck);
        w.bodies[head].apply_torque_impulse(torque * DT * reaction, true);
        w.bodies[thorax].apply_torque_impulse(-torque * DT * reaction, true);

        for (k, arm) in [LEFT_ARM, RIGHT_ARM].into_iter().enumerate() {
            // A hand that still holds on does not reach for the floor.
            if busy == Some(k) {
                continue;
            }
            let sign = if k == 0 { 1. } else { -1. };
            let fist = arm + 2;
            let hand = rig.body[fist];
            let loaded = rig.grounded(w, fist);
            if loaded {
                self.contact_time[k].get_or_insert(age);
            }
            let elapsed = self.contact_time[k].map_or(0., |t| age - t);
            let yield_arm = smooth(elapsed / 0.125);
            let lead = (sign * side.dot(self.heading)).clamp(-1., 1.);
            let gain = reaction * rig.power * rig.hurt.might(fist - 2) * rig.strength(fist) * (1. + 0.23 * lead) * (1. - 0.68 * yield_arm);
            let shoulder = w.bodies[thorax].position().transform_point(rig.frame.anchors(arm).0);
            let v_shoulder = w.bodies[thorax].velocity_at_point(shoulder);
            let pos = w.bodies[hand].translation();
            let time_to_ground =
                ((v_shoulder.y * v_shoulder.y + 19.62 * (shoulder.y - 0.1).max(0.)).sqrt()
                    + v_shoulder.y)
                    / 9.81;
            let urgency = smooth((0.33 - time_to_ground) / 0.25);
            let reach = (0.54 + 0.103 * urgency - 0.16 * yield_arm) * rig.frame.arm();
            let direction = (-V::Y
                + self.heading * (0.71 - 0.35 * urgency)
                + flat(side) * (sign * 0.35)
                + flat(v_shoulder).clamp_length_max(2.) * 0.09)
                .normalize();
            let mut target = shoulder + direction * reach;
            target.y = target.y.max(0.077);
            let dv = v_shoulder.clamp_length_max(2.5) - w.bodies[hand].linvel();
            let mut push = ((target - pos) * 540. + dv * 33.).clamp_length_max(171.) * (gain * DT);
            // A loaded arm compresses under the shoulder. The vertical spring
            // and damper act at the same point on both bodies, with a force
            // limit per hand. No support is available without floor contact.
            if forward > 0. && loaded {
                let compression = 0.39 * rig.frame.arm() - (shoulder.y - pos.y);
                let force = (compression * 800. - v_shoulder.y * 48.).clamp(0., 210.) * rig.build.muscle;
                push.y -= force * DT * forward * reaction * rig.strength(fist);
            }
            w.bodies[hand].apply_impulse(push, true);
            w.bodies[thorax].apply_impulse_at_point(-push, pos, true);
            // Extend before contact and allow elbow flexion while absorbing the load.
            let upper = rig.body[arm];
            let lower = rig.body[arm + 1];
            let b = &w.bodies[upper];
            let axis = *b.rotation() * V::X;
            let rel = b.rotation().inverse() * *w.bodies[lower].rotation();
            let flex = short_arc(rel).x;
            let rate = (w.bodies[lower].angvel() - b.angvel()).dot(axis);
            let desired = -0.34 - 0.84 * yield_arm;
            let j = axis * ((desired - flex) * 15. - rate * 1.12).clamp(-22., 22.) * gain * DT;
            w.bodies[lower].apply_torque_impulse(j, true);
            w.bodies[upper].apply_torque_impulse(-j, true);
        }
    }
}
