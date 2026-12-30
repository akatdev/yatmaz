//! Fighting for balance with more than the feet. The trunk holds back against the fall and
//! the arms swing round the way the body falls. What turns them presses the floor the other
//! way, and that slows the fall down while the next foot is still in the air. All of it
//! follows from how far balance is felt to lie outside the feet and to which side. There is
//! no pose to play and nothing pushes the body from outside.
use super::*;
use tune::knob;

#[derive(Clone, Default)]
pub(crate) struct Catch {
    /// Where to and how far the body is felt to fall past its feet, in m for legs of normal
    /// length. Follows a loss of balance at once and fades slowly.
    alarm: V,
}

impl Catch {
    /// `felt` is how far balance lay outside the feet one reaction time ago.
    pub fn feel(&mut self, felt: V) {
        let pace = if felt.length() > self.alarm.length() { knob(645, 25.) } else { knob(646, 4.) };
        self.alarm += (felt - self.alarm) * (DT * pace).min(1.);
    }
    /// How far the trunk holds back, as a turn in the world. Bowing into the fall slows it as
    /// well, but then more of them ended on the floor.
    pub fn tip(&self) -> V {
        V::Y.cross(self.alarm * -knob(648, 0.4)).clamp_length_max(knob(649, 0.3))
    }
    /// Shoulder and elbow of arm `k`, seen from the trunk, where they would hang at `rest`.
    /// Up in front of a body that falls back, out to the side away from a fall sideways.
    pub fn arm(&self, k: usize, chest: Q, rest: [V; 2]) -> [V; 2] {
        let side = if k == 0 { 1. } else { -1. };
        let turn = chest.inverse() * V::Y.cross(self.alarm);
        let far = turn.length();
        if far < 1e-4 {
            return rest;
        }
        let need = pose::smooth(far / 0.25);
        let swing = turn * ((far * knob(641, 4.)).min(knob(642, 0.8)) / far);
        // Nobody swings an arm through the trunk or far behind the back.
        let out = swing.z * side;
        let out = if out < 0. { -0.5 * out } else { out } + knob(644, 0.4) * need;
        let shoulder = V::new(swing.x.min(0.7), 0., out * side);
        [rest[0] + shoulder, rest[1] - V::X * (knob(647, 0.7) * need)]
    }
}
