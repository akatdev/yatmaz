//! An ordinary walk, measured: the mean of 56 steps at 0.76 m/s, one every
//! 0.69 s. The muscles have it as their example. Where a foot comes down, when, and the
//! balance over it are not in here, and nothing plays it back.
//!
//! Worked out from "Neutral" in the 100STYLE dataset by Ian Mason,
//! Sebastian Starke and Taku Komura (2022), https://doi.org/10.5281/zenodo.8127870, CC BY 4.0:
//! https://creativecommons.org/licenses/by/4.0/. Averaged and resampled from the original.

/// Speed it was taken at, in m/s.
const PACE: f32 = 0.76;
/// The foot in the air, from leaving the floor to landing: how much of its way it has come,
/// how far the ankle is above where it is with the sole flat, in m, and how far the toes
/// point down, in radians.
pub const ON: [f32; 11] = [0., 0.079, 0.167, 0.269, 0.382, 0.506, 0.638, 0.766, 0.875, 0.954, 1.];
pub const UP: [f32; 11] = [0.111, 0.133, 0.142, 0.132, 0.107, 0.074, 0.045, 0.03, 0.028, 0.03, 0.025];
pub const PITCH: [f32; 11] = [0.938, 1.04, 0.959, 0.826, 0.636, 0.409, 0.171, -0.057, -0.242, -0.32, -0.28];
/// How far the heel is off the floor, as an angle, from taking the weight to leaving.
pub const HEEL: [f32; 21] = [0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0.018, 0.024, 0.031, 0.04, 0.056, 0.087, 0.143, 0.244, 0.432, 0.692, 0.938];

/// What changes from one step to the next, over 62 steps: its time, its length, its width in
/// m, the height of the foot, the swing of the arm on the other side and on the same one, and
/// how far the trunk leans ahead and over the leg that stands, in radians. The usual error
/// of each, as a share of its size where nothing else is said.
pub const SPREAD: [f32; 8] = [0.08, 0.183, 0.058, 0.075, 0.432, 0.424, 0.028, 0.02];
/// They do not change one by one: these three each move all of them at once, by this much of
/// the usual error.
pub const TOGETHER: [[f32; 8]; 3] = [
    [0.648, 0.605, -0.398, 0.716, 0.624, -0.546, -0.28, 0.58],
    [0.641, 0.691, 0.478, -0.289, 0.192, 0.089, 0.586, -0.591],
    [0.042, -0.15, 0.585, 0.451, 0.263, 0.371, -0.476, -0.208],
];

/// How much larger all of it is at another speed. Joints move further in a faster walk, but
/// by less than the speed grows.
pub fn grown(speed: f32) -> f32 {
    let much = speed / PACE;
    much.powf(if much < 1. { super::knob(554, 0.4565) } else { super::knob(556, -0.1474) })
}
