//! How long the bones are. Everything that plans a movement asks here instead of using the
//! measures of the normal skeleton, so that a short leg gets targets it can reach. At 1 every
//! number comes out bit for bit as it is written in `rig.rs`.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Frame {
    /// Length of each segment next to the normal one, `Build::long`.
    pub long: [f32; N],
    /// Distance between the shoulders and between the hips, `Build::apart`.
    pub apart: [f32; 2],
}
impl Default for Frame {
    fn default() -> Self {
        Self { long: [1.; N], apart: [1.; 2] }
    }
}
impl Frame {
    /// Place of the joint to the parent, on the parent and on the segment itself.
    pub fn anchors(&self, i: usize) -> (V, V) {
        let (mut a, mut b) = anchors(i);
        a.y *= self.long[PARENT[i]];
        match i {
            LEFT_ARM | RIGHT_ARM => a.x *= self.apart[0],
            LEFT_LEG | RIGHT_LEG => a.x *= self.apart[1],
            _ => {}
        }
        // A boot is as high as ever, its length runs from heel to toe.
        if matches!(i, LEFT_FOOT | RIGHT_FOOT) { b.z *= self.long[i] } else { b.y *= self.long[i] }
        (a, b)
    }
    /// Thigh and shin in m. Both legs are taken to be the same.
    pub fn legs(&self) -> [f32; 2] {
        [LEG * self.long[LEFT_LEG], LEG * self.long[LEFT_LEG + 1]]
    }
    /// Upper arm, and elbow to the middle of the fist, in m.
    pub fn arms(&self) -> [f32; 2] {
        let l = &self.long;
        [0.314 * l[LEFT_ARM], 0.348 * (0.787 * l[LEFT_ARM + 1] + 0.213 * l[LEFT_FIST])]
    }
    /// Length of a whole leg next to the normal one, of an arm and of the trunk.
    pub fn leg(&self) -> f32 {
        (self.long[LEFT_LEG] + self.long[LEFT_LEG + 1]) * 0.5
    }
    pub fn arm(&self) -> f32 {
        let [a, b] = self.arms();
        if *self == Self::default() { 1. } else { (a + b) / 0.662 }
    }
    pub fn trunk(&self) -> f32 {
        let l = &self.long;
        l[PELVIS] * 0.2 + l[WAIST] * 0.3 + l[CHEST] * 0.5
    }
    /// How far the hips and the middle of the head of a standing body lie below or above
    /// where the normal one has them. 0 for the normal skeleton.
    pub fn hips(&self) -> f32 {
        2. * LEG * (self.leg() - 1.)
    }
    pub fn neck(&self) -> f32 {
        self.hips() + 0.67 * (self.trunk() - 1.) + 0.149 * (self.long[HEAD] - 1.)
    }
}
