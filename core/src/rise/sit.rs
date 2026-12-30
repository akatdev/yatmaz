//! From flat on the back over sitting onto the feet. The trunk curls up on the elbows
//! and the hands, the feet come down in front of the seat, the hands push from behind
//! until the weight is over the soles, and the legs lift. Rolling over first crosses
//! the legs, and the upper one gets caught on the lower.
use super::*;

/// Thigh and shin of a leg that puts the knee and then the ankle toward these
/// points, relative to the pelvis and to the thigh. The knee is a hinge, so the
/// ankle decides how the thigh is turned about its own axis.
fn folded(s: &Sense, k: usize, knee: V, ankle: V) -> [V; 2] {
    let down = (knee - s.hips[k]).normalize_or(-V::Y);
    let shin = (ankle - knee).normalize_or(-V::Y);
    // A bent knee brings the shin behind the thigh: its axis is across both.
    let x = down.cross(shin).normalize_or(s.pelvis * V::X);
    let y = -down;
    let thigh = Q::from_mat3(&rapier3d::glamx::Mat3::from_cols(x, y, x.cross(y)));
    [
        short_arc(s.pelvis.inverse() * thigh),
        V::X * down.dot(shin).clamp(-1., 1.).acos().clamp(0.05, 2.15),
    ]
}

impl Rise {
    /// Up from the back until the trunk stands over the seat.
    pub(super) fn sit(&mut self, s: &Sense, w: &PhysicsWorld, rig: &Rig) -> ([V; N], V, V, f32) {
        let mut goal = [V::ZERO; N];
        let up = s.up();
        let pull = smooth(self.time / knob(301, 0.381));
        let round = self.side * knob(287, 0.5) * smooth((up - 0.2) / 0.4);
        goal[WAIST] = V::new(0.6 * pull, 0.15 * round, 0.);
        goal[CHEST] = V::new(0.45 * pull, 0.45 * round, 0.);
        goal[HEAD] = V::X * (0.5 * (1. - smooth(up / 0.7)));
        // The hips fold toward the legs. The legs are only held down by their weight.
        let pitch = knob(302, 0.1);
        let trunk = s.yaw * Q::from_rotation_x(pitch);
        let slow = smooth((self.time - knob(303, 0.217)) / 0.4);
        // Upright, it lets the feet down in front of the seat.
        let high = smooth((up - knob(331, 0.75)) / 0.2);
        let pulled = s.pelvis.slerp(trunk, knob(329, 0.311) * slow);
        for (k, leg) in LEGS.into_iter().enumerate() {
            let out = s.yaw * V::X * if k == 0 { 1. } else { -1. };
            let mut foot = flat(s.hips[k]) + s.ahead * (knob(304, 0.48) * s.leg) + out * 0.03;
            foot.y = ANKLE_Y - 0.02;
            let reach = (foot - s.hips[k]).length().clamp(0.3 * s.leg, 0.86 * s.leg);
            let lift = ((0.438 * s.leg).powi(2) - reach * reach / 4.).max(0.).sqrt();
            let knee = (s.hips[k] + foot) * 0.5 + V::Y * lift;
            let [thigh, shin] = folded(s, k, knee, foot);
            let bent = s.pelvis * Q::from_scaled_axis(thigh);
            goal[leg] = short_arc(pulled.inverse() * s.thighs[k].slerp(bent, high));
            goal[leg].x = goal[leg].x.max(-1.8);
            goal[leg + 1] = (V::X * 0.4).lerp(shin, high);
            goal[leg + 2] = V::ZERO;
        }
        // First the elbows push the chest up, then the hands behind the seat.
        let hand = smooth((up - knob(305, 0.35)) / 0.25);
        for (k, arm) in ARMS.into_iter().enumerate() {
            let x = if k == 0 { 1. } else { -1. };
            let elbow = [
                short_arc(Q::from_rotation_z(x * 0.35) * Q::from_rotation_x(knob(280, 0.9) * pull)),
                -V::X * 1.5,
            ];
            let out = s.yaw * V::X * x;
            let under = flat(s.shoulders[k]) + out * 0.12 - s.ahead * knob(281, 0.047);
            let to = under + V::Y * (0.09 * high - knob(282, 0.083) * (1. - high));
            let straight = arm_ik(s.chest.inverse() * (to - s.shoulders[k]), &s.frame);
            goal[arm] = elbow[0].lerp(straight[0], hand);
            goal[arm + 1] = elbow[1].lerp(straight[1], hand);
        }
        let seat = flat(s.hips[0] + s.hips[1]) * 0.5 + s.ahead * knob(283, 0.1);
        let m = s.weight / 9.81;
        let push = V::Y * s.weight + (flat(seat - s.com) * 4. - flat(s.vel) * 2.) * (m * 0.5);
        let spin = self.trunk(s, w, rig, pitch, 0.9, knob(310, 300.)) * slow;
        (goal, push, spin, knob(284, 3.))
    }

    /// From sitting forward over the feet and up. The hands push behind the seat until
    /// the weight has come over the soles.
    pub(super) fn squat(&mut self, s: &Sense, w: &PhysicsWorld, rig: &Rig) -> ([V; N], V, V, f32) {
        let mut goal = [V::ZERO; N];
        let hip = (s.hips[0].y + s.hips[1].y) * 0.5;
        let feet = flat(s.ankles[0] + s.ankles[1]) * 0.5;
        // How far the body will come to rest behind the middle of the soles.
        let drift = s.vel * (s.com.y.max(0.3) / 9.81).sqrt();
        let sole = feet + s.ahead * knob(340, 0.091);
        let behind = (sole - s.com - drift).dot(s.ahead);
        let over = smooth(1. - behind / knob(341, 0.178));
        let up = smooth((hip - 0.45 * s.leg) / 0.4);
        goal[WAIST] = V::X * (0.6 * (1. - up));
        goal[CHEST] = V::X * (0.45 * (1. - up));
        goal[HEAD] = -V::X * (0.4 * (1. - up));
        let pitch = knob(346, 0.862) * (1. - up) + 0.3 * up;
        let fold = s.pelvis.slerp(s.yaw * Q::from_rotation_x(pitch), knob(335, 0.678) * (1. - over)).inverse() * s.pelvis;
        let aim = knob(342, 0.191) + (knob(343, 0.818) * s.leg - knob(342, 0.191)) * over;
        let lift = (aim - hip).clamp(-0.05, 0.15);
        for k in 0..2 {
            let to = s.hips[k] + V::Y * lift + s.ahead * (behind.clamp(0., knob(298, 0.201)) * (1. - up));
            Self::stand_on(s, w, rig, &mut goal, k, to, s.ankles[k], 0.6);
            // The hips fold until the weight is over the feet.
            // The shins lean forward, that brings the knees over the toes.
            goal[LEGS[k] + 2].x -= knob(299, 0.215) * (behind / 0.15).clamp(0., 1.);
            goal[LEGS[k]] = short_arc(fold * Q::from_scaled_axis(goal[LEGS[k]]));
        }
        for (k, arm) in ARMS.into_iter().enumerate() {
            let out = s.yaw * V::X * if k == 0 { 1. } else { -1. };
            // Behind the seat and down, as long as that helps.
            let back = flat(s.shoulders[k]) + out * 0.12 - s.ahead * knob(344, -0.18) - V::Y * 0.1;
            let push = arm_ik(s.chest.inverse() * (back - s.shoulders[k]), &s.frame);
            let front = arm_ik(V::new(0., -0.35 - 0.2 * up, 0.45 * (1. - up) + 0.08) * s.arm, &s.frame);
            for i in 0..2 {
                goal[arm + i] = push[i].lerp(front[i], over);
            }
        }
        let mut push = V::ZERO;
        let omega = (9.81 / s.com.y.max(0.3)).sqrt();
        let want = flat(sole - s.com - s.vel / omega) * knob(336, 13.66) - flat(s.vel) * 0.5;
        push += want.clamp_length_max(knob(337, 5.713)) * (s.weight / 9.81);
        push.y = s.weight * (1. + knob(345, 3.007) * lift - 0.4 * s.vel.y).clamp(0.7, 1.4);
        let spin = self.trunk(s, w, rig, pitch, 0.95 * (1. - up), knob(347, 337.2));
        #[cfg(feature = "tune")]
        if (self.time * HZ as f32) as u32 % 12 == 0 {
            let f = |p: V| format!("{:.2}^{:.2}", (p - feet).dot(s.ahead), p.y);
            tune::trace!(
                "   C {:.1} behind {behind:.2} above {over:.2} com {} speed {:.2} {:.2} hips {} knee {} hand {} {} | pelvis {:.2} chest {:.2} | {}",
                self.time, f(s.com), s.vel.dot(s.ahead), s.vel.y, f((s.hips[0] + s.hips[1]) * 0.5),
                f((s.knees[0] + s.knees[1]) * 0.5), f(s.fists[0]), f(s.fists[1]),
                (s.pelvis * V::Y).y, s.up(),
                (0..N).filter(|&i| s.load[i] > 0.03).map(|i| format!("{i}:{:.0}", s.load[i] * 100.)).collect::<Vec<_>>().join(" ")
            );
        }
        (goal, push, spin, knob(348, 2.464))
    }

    /// Whether it sits and has stopped swinging.
    pub(super) fn seated(s: &Sense) -> bool {
        s.up() > knob(285, 0.541)
            && (s.pelvis * V::Y).y > knob(325, 0.6)
            && s.vel.length() < knob(332, 0.881)
            && s.ankles[0].y.max(s.ankles[1].y) < knob(296, 0.197)
    }
}
