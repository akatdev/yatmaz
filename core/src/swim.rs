//! First strokes: a body that floats with nothing to stand on keeps its head out of the
//! water. No stroke is played back. Each limb pushes water down as far as it reaches,
//! as hard as the head is low, and comes back slowly with its narrow side first. What
//! carries is only the drag that `soil.rs` gives back.
use super::*;
use pose::smooth;
use tune::knob;

const ARMS: [usize; 2] = [LEFT_ARM, RIGHT_ARM];
const LEGS: [usize; 2] = [LEFT_LEG, RIGHT_LEG];

#[derive(Clone, Copy)]
struct Stroke {
    pushes: bool,
    time: f32,
}
#[derive(Clone)]
pub(crate) struct Swim {
    /// Arms, then legs.
    strokes: [Stroke; 4],
    rest: [V; N],
    /// How badly the head wants up, 0 to 1.
    pub need: f32,
    /// Seconds it has stood on the bed, and seconds without enough water under it.
    stood: f32,
    dry: f32,
}
#[derive(PartialEq, Eq)]
pub(crate) enum Way {
    Swims,
    /// The feet found the bed and carry the body upright.
    Stands,
    /// Too little water to float in.
    Aground,
}

/// Share of the weight that the water carries, and that the hard ground does.
pub(crate) fn carried(w: &PhysicsWorld, rig: &Rig) -> [f32; 2] {
    let weight = rig.mass(w) * 9.81;
    let wet = rig.earth.as_ref().map_or(0., |e| e.lifted.iter().sum::<f32>());
    [wet / weight, (0..N).map(|i| rig.load(w, i)).sum::<f32>() / weight]
}
/// Does it float free, with nothing under it to get up from?
pub(crate) fn adrift(w: &PhysicsWorld, rig: &Rig) -> bool {
    let Some(earth) = &rig.earth else { return false };
    let [wet, hard] = if earth.lifted[CHEST] > 0. { carried(w, rig) } else { return false };
    // In less water it gets up on hands and knees, `rise.rs`.
    let at = w.bodies[rig.body[CHEST]].translation();
    let deep = earth.water(at).is_some_and(|top| top - effort::ground(w, at).0 > knob(411, 0.9));
    deep && wet > 0.75 && hard < 0.15
}

impl Swim {
    pub fn new(w: &PhysicsWorld, rig: &Rig) -> Self {
        let stroke = |pushes| Stroke { pushes, time: 0. };
        Self {
            // One leg pushes while the other comes back.
            strokes: [stroke(true), stroke(true), stroke(true), stroke(false)],
            rest: std::array::from_fn(|i| if i == 0 { V::ZERO } else { tissue::angles(w, rig, i) }),
            need: 0.,
            stood: 0.,
            dry: 0.,
        }
    }
    pub fn update(&mut self, w: &mut PhysicsWorld, rig: &Rig, tone: &tone::Tone) -> Way {
        let at = |i: usize| *w.bodies[rig.body[i]].position();
        let (chest, pelvis, head) = (at(CHEST), at(PELVIS), at(HEAD).translation);
        let Some(top) = rig.earth.as_ref().and_then(|e| e.water(head)) else {
            return Way::Aground;
        };
        let [wet, hard] = carried(w, rig);
        self.dry = if wet < 0.5 { self.dry + DT } else { 0. };
        let upright = (chest.rotation * V::Y).y;
        let speed = rig.center(w).1;
        // The mouth clear of the water, a little sooner if it is on its way down.
        let low = top + knob(400, 0.1) - head.y - 0.3 * w.bodies[rig.body[HEAD]].linvel().y;
        self.need += ((low / knob(401, 0.15)).clamp(0., 1.) - self.need) * (DT / 0.1);

        // Can the feet reach the bed? Then they go for it instead of pushing water.
        let bed = effort::ground(w, pelvis.translation).0;
        let hips = pelvis.translation.y - bed;
        let reaches = hips < 1.05;
        let soles = (at(LEFT_FOOT).translation + at(RIGHT_FOOT).translation) * 0.5;
        let miss = flat(rig.center(w).0 - soles).length();
        let over = miss < knob(404, 0.6);
        // Bowed over the feet is enough, `balance.rs` straightens up from there.
        let height = [LEFT_FOOT, RIGHT_FOOT].map(|i| at(i).translation.y - bed);
        let feet = height[0].max(height[1]) < knob(407, 0.3);
        let stands = reaches && over && upright > knob(405, 0.1) && hips > 0.6 && feet
            && top - bed < 1.55 && speed.length() < 0.6;
        tune::trace!("   face up {upright:.2} hips {hips:.2} above {:.2} foot {height:.2?} speed {:.2} face {:.2}", miss, speed.length(), (chest.rotation * V::Z).y);
        self.stood = if stands { self.stood + DT } else { 0. };
        if self.stood > 0.25 {
            return Way::Stands;
        }
        if self.dry > 0.5 || hard > 0.6 && !reaches {
            return Way::Aground;
        }

        let (up, face) = (chest.rotation * V::Y, chest.rotation * V::Z);
        let ahead = (flat(up) * -face.y + flat(face) * up.y).normalize_or(V::Z);
        let yaw = Q::from_rotation_y(ahead.x.atan2(ahead.z));
        let mut goal = [V::ZERO; N];
        // The neck looks for the horizon.
        goal[HEAD] = V::X * (-face.y - up.y.min(0.)).clamp(-0.5, 0.3) * -1.;
        let mut force = [1.; N];
        // Fast down and slow back: water gives four times as much at twice the speed.
        let mut pace = [14.; N];
        for (k, arm) in ARMS.into_iter().enumerate() {
            let side = if k == 0 { 1. } else { -1. };
            let shoulder = chest.transform_point(rig.frame.anchors(arm).0);
            let hand = yaw.inverse() * (at(arm + 2).translation - shoulder);
            let hand = V::new(hand.x * side, hand.y, hand.z);
            // On the back the hands push beside the shoulders, else in front. Both bring the
            // head end up.
            let front = if face.y > 0. { upright.clamp(0., 1.) } else { 1. };
            let (high, deep) = (V::new(0.3, -knob(416, 0.2), knob(417, 0.4) * front), V::new(0.22, -0.55, knob(418, 0.22) * front));
            let s = &mut self.strokes[k];
            s.time += DT;
            let there = if s.pushes { hand.y < deep.y + 0.1 } else { hand.y > high.y - 0.08 };
            if there || s.time > if s.pushes { knob(413, 0.6) } else { knob(414, 1.2) } {
                *s = Stroke { pushes: !s.pushes, time: 0. };
            }
            let to = if s.pushes {
                deep
            } else if hand.y < -0.3 {
                // Up along the body, the forearm slides through its own water.
                V::new(0.06, -0.2, 0.22)
            } else {
                high
            };
            // At ease the hands only lie on the water.
            let to = V::new(0.35, -0.25, 0.25).lerp(to, smooth(self.need / 0.3));
            let to = chest.rotation.inverse() * (yaw * V::new(to.x * side, to.y, to.z));
            [goal[arm], goal[arm + 1]] = rise::arm_ik(to * rig.frame.arm(), &rig.frame);
            let hard = if s.pushes { knob(412, 2.) * (0.4 + 0.6 * self.need) } else { knob(402, 1.) };
            let rate = if s.pushes { knob(403, 30.) } else { knob(415, 4.) };
            pace[arm] = rate;
            pace[arm + 1] = rate;
            force[arm] = hard;
            force[arm + 1] = hard;
        }
        for (k, leg) in LEGS.into_iter().enumerate() {
            let side = if k == 0 { 1. } else { -1. };
            // The thighs hang down whichever way the trunk lies, and their weight rights it.
            let hang = |swing: f32| {
                let thigh = yaw * Q::from_rotation_z(side * 0.12) * Q::from_rotation_x(swing);
                let mut a = short_arc(pelvis.rotation.inverse() * thigh);
                a.x = a.x.clamp(-2., 0.6);
                a
            };
            let knee = tissue::angles(w, rig, leg + 1).x;
            let s = &mut self.strokes[2 + k];
            s.time += DT;
            if reaches {
                *s = Stroke { pushes: k == 0, time: 0. };
                // Under the weight, where they can carry it.
                let hip = pelvis.transform_point(rig.frame.anchors(leg).0);
                let spot = flat(rig.center(w).0) + yaw * V::X * (side * 0.12) + V::Y * (bed + ANKLE_Y);
                let to = spot - hip;
                let [thigh, shin] = pose::leg_ik(yaw, yaw.inverse() * to, 0.4 * rig.frame.leg(), rig.frame.legs());
                goal[leg] = short_arc(pelvis.rotation.inverse() * thigh);
                goal[leg].x = goal[leg].x.clamp(-2., 0.6);
                // Standing on it, the hips straighten and bring the trunk up.
                let foot = at(leg + 2).translation;
                let near = 1. - smooth((foot.y - bed - ANKLE_Y - 0.02) / 0.1);
                let under = smooth(((at(leg).rotation * V::Y).y - 0.5) / 0.4);
                goal[leg] *= 1. - near * under * (1. - smooth((miss - 0.15) / 0.2)) * knob(406, 0.8);
                goal[leg + 1] = V::X * short_arc(thigh.inverse() * shin).x.clamp(0.05, 2.1);
                let sole = short_arc(shin.inverse() * yaw).x;
                goal[leg + 2] = V::X * sole.clamp(-0.6, 0.5);
                // While the trunk lies, the legs stay drawn in. Feet on the bed would only prop
                // the hips up. The air in the chest then turns the trunk upright.
                let lies = 1. - smooth((upright - knob(408, 0.3)) / 0.3);
                goal[leg] = goal[leg].lerp(V::new(-knob(409, 1.2), 0., side * 0.12), lies);
                goal[leg + 1] = goal[leg + 1].lerp(V::X * knob(410, 1.9), lies);
                force[leg] = 0.5;
                force[leg + 1] = 0.5;
                continue;
            }
            let there = if s.pushes { knee < 0.45 } else { knee > 1.35 };
            if there || s.time > if s.pushes { knob(413, 0.6) } else { knob(414, 1.2) } {
                *s = Stroke { pushes: !s.pushes, time: 0. };
            }
            let bent = if s.pushes { 0. } else { 1. } * smooth(self.need / 0.3);
            goal[leg] = hang(-0.2 - 0.9 * bent);
            goal[leg + 1] = V::X * (0.25 + 1.35 * bent);
            // The sole pushes flat and comes back with the toes pointed.
            goal[leg + 2] = V::X * if s.pushes { -0.1 } else { 0.55 };
            let hard = if s.pushes { knob(412, 2.) * (0.4 + 0.6 * self.need) } else { knob(402, 1.) };
            let rate = if s.pushes { knob(403, 30.) } else { knob(415, 4.) };
            pace[leg] = rate;
            pace[leg + 1] = rate;
            force[leg] = hard;
            force[leg + 1] = hard;
        }
        for i in 1..N {
            self.rest[i] += (goal[i] - self.rest[i]) * (DT * pace[i]).min(1.);
            let (spring, drag, limit) = match i {
                WAIST | CHEST => (400., 40., 125.),
                HEAD => (43., 2.6, 18.),
                LEFT_ARM | RIGHT_ARM => (160., 9., 60.),
                5 | 8 => (120., 6., 50.),
                LEFT_FIST | RIGHT_FIST => (30., 1., 15.),
                LEFT_FOOT | RIGHT_FOOT => (100., 6., 45.),
                LEFT_LEG | RIGHT_LEG => (400., 30., 160.),
                _ => (300., 20., 160.),
            };
            let gain = tone.of(i) * rig.strength(i) * force[i];
            let muscle = tissue::Muscle {
                spring: spring * gain,
                drag: drag * gain.sqrt(),
                // Quicker, but never stronger than the muscle is.
                limit: limit * gain.min(tone.of(i) * rig.strength(i)),
                target: Q::from_scaled_axis(self.rest[i]),
            };
            tissue::drive(w, rig, i, muscle, tissue::Tone::default());
        }
        Way::Swims
    }
}
