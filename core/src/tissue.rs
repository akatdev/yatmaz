//! Passive joints: how far a joint can go and where it rests without effort.
//!
//! Ranges are the game limits of the shared 16-body skeleton plan (about 90% of
//! AAOS norms). Rest angles are the neutral body posture of NASA-STD-3000
//! (Mount, Whitmore & Stealey 2003, NASA/TM-2003-104805, table 1), with the
//! elbow at 80 and the shoulder's inner turn at 30 degrees as in that plan.
use super::*;
use rapier3d::prelude::MotorModel;

/// Joint angle per axis, `2 asin(q)`. Rapier's angular motors use the same measure.
pub(crate) fn angles(w: &PhysicsWorld, rig: &Rig, i: usize) -> V {
    let q = w.bodies[rig.body[PARENT[i]]].rotation().inverse() * *w.bodies[rig.body[i]].rotation();
    measure(q)
}
fn measure(q: Q) -> V {
    let v = q.xyz() * if q.w < 0. { -1. } else { 1. };
    v.clamp(-V::ONE, V::ONE).map(|x| 2. * x.asin())
}

/// Ordinary range in degrees: flexion/extension, twist, side.
/// +X bows the trunk, bends the knee and points the toes. -X lifts the thigh and
/// the arm forward and bends the elbow. Left limbs open toward +Z.
fn degrees(i: usize) -> [[f32; 2]; 3] {
    let side = |[lo, hi]: [f32; 2]| {
        if matches!(i, 4..=6 | 10..=12) {
            [lo, hi]
        } else {
            [-hi, -lo]
        }
    };
    match i {
        WAIST => [[-13., 36.], [-9., 9.], [-14., 14.]],
        CHEST => [[-9., 27.], [-27., 27.], [-18., 18.]],
        HEAD => [[-40., 40.], [-54., 54.], [-40., 40.]],
        LEFT_ARM | RIGHT_ARM => [[-160., 55.], side([-65., 80.]), side([-45., 160.])],
        5 | 8 => [[-135., 0.], [0., 0.], [0., 0.]],
        LEFT_FIST | RIGHT_FIST => [[-55., 55.], [-20., 20.], [-25., 25.]],
        // With the knee bent a hip folds about 125 degrees.
        LEFT_LEG | RIGHT_LEG => [[-120., 18.], [-40., 40.], side([-18., 36.])],
        11 | 14 => [[0., 125.], [0., 0.], [0., 0.]],
        // The passive ankle may point further than an active one: lying face
        // down needs the instep flat on the floor.
        _ => [[-20., 80.], [-20., 20.], side([-25., 25.])],
    }
}
pub(crate) fn range(i: usize) -> [[f32; 2]; 3] {
    degrees(i).map(|a| a.map(f32::to_radians))
}

pub(crate) fn neutral(i: usize) -> V {
    let s = if matches!(i, 4..=6 | 10..=12) {
        1.
    } else {
        -1.
    };
    let pose = |x: f32, y: f32, z: f32| {
        measure(
            Q::from_rotation_x(x.to_radians())
                * Q::from_rotation_z(z.to_radians())
                * Q::from_rotation_y(y.to_radians()),
        )
    };
    match i {
        HEAD => pose(24., 0., 0.),
        LEFT_ARM | RIGHT_ARM => pose(-36., -30. * s, 50. * s),
        5 | 8 => pose(-80., 0., 0.),
        LEFT_LEG | RIGHT_LEG => pose(-50., 0., 9.25 * s),
        11 | 14 => pose(50., 0., 0.),
        LEFT_FOOT | RIGHT_FOOT => pose(21., 0., 0.),
        _ => V::ZERO,
    }
}
pub(crate) fn axes(i: usize) -> usize {
    if matches!(i, 5 | 8 | 11 | 14) { 1 } else { 3 }
}

/// Where the soft end of the range begins, before the last degrees of it.
const BAND: f32 = 0.262;

// Inertia of everything beyond the joint about that joint, in kg m2. It turns
// the stiffness of the posture plan (1/s2) into N m per radian.
fn beyond(i: usize) -> f32 {
    match i {
        WAIST => 5.5,
        CHEST => 3.5,
        HEAD => 0.135,
        LEFT_ARM | RIGHT_ARM => 0.78,
        5 | 8 => 0.14,
        LEFT_FIST | RIGHT_FIST => 0.007,
        LEFT_LEG | RIGHT_LEG => 3.3,
        11 | 14 => 0.5,
        _ => 0.012,
    }
}
// Ligaments of small joints are stronger than the hand or foot they carry,
// because the whole body can lean on them.
fn ligament(i: usize) -> f32 {
    match i {
        HEAD => 0.27,
        LEFT_FIST | RIGHT_FIST => 0.03,
        LEFT_FOOT | RIGHT_FOOT => 0.25,
        _ => beyond(i),
    }
}

/// Largest torque of the passive parts of a joint, in N m.
pub(crate) fn cap(i: usize) -> f32 {
    30. + 90. * ligament(i).min(3.)
}

/// An active muscle acting on a joint. `limit` is its largest torque.
#[derive(Clone, Copy, Default)]
pub(crate) struct Muscle {
    pub spring: f32,
    pub drag: f32,
    pub limit: f32,
    pub target: Q,
}
/// Pull toward the neutral posture, as stiffness and damping per inertia.
#[derive(Clone, Copy, Default)]
pub(crate) struct Tone(pub f32, pub f32);

/// One implicit motor per axis carries the muscle, the neutral posture and the
/// soft end of the range together. All of it is torque inside the body.
pub(crate) fn drive(w: &mut PhysicsWorld, rig: &Rig, i: usize, muscle: Muscle, tone: Tone) {
    let now = angles(w, rig, i);
    let rest = neutral(i);
    let aim = measure(muscle.target);
    let healthy = rig.injury[i] == Injury::Healthy;
    // Fat and muscle load the same joints, so the passive ones grow with the weight.
    let heavy = rig.heavy[i];
    let ligament = heavy * ligament(i) * if healthy { 1. } else { 0.1 };
    let ligament = if rig.soft { ligament } else { 0. };
    let beyond = if healthy && rig.neutral {
        heavy * beyond(i)
    } else {
        0.
    };
    let cap = heavy * cap(i) * if healthy { 1. } else { 0.3 };
    // A large head needs the neck that goes with it.
    let strong = rig.build.muscle * if i == HEAD { rig.neck } else { 1. };
    let (spring, drag) = (muscle.spring * strong, muscle.drag * strong);
    // A hurt muscle is weaker over all of its range and not only at its limit.
    let might = rig.hurt.might(i);
    let (spring, drag) = (spring * might, drag * might);
    let joint = &mut w.impulse_joints.get_mut(rig.link[i], true).unwrap().data;
    for k in 0..axes(i) {
        let [lo, hi] = range(i)[k];
        let band = BAND.min((hi - lo) / 4.);
        let near = now[k].clamp(lo + band, hi - band);
        let depth = (now[k] - near) / band;
        // Resistance grows with the square of the depth, also past the end.
        let stop = 400. * ligament * (depth * depth).min(25.);
        let calm = 2. * (stop * ligament).sqrt();
        let whole = spring + tone.0 * beyond + stop;
        // Rapier reads a motor with neither spring nor drag as a rigid brake.
        let drag = (drag + tone.1 * beyond + calm).max(1e-3 * heavy);
        let target = if whole > 1e-6 * heavy {
            (spring * aim[k] + tone.0 * beyond * rest[k] + stop * near) / whole
        } else {
            now[k]
        };
        joint.set_motor_model(AXES[k], MotorModel::ForceBased);
        joint.set_motor_position(AXES[k], target, whole, drag);
        joint.set_motor_max_force(AXES[k], muscle.limit * (rig.power * if i == HEAD { rig.neck } else { 1. }) * might + cap);
    }
}
pub(crate) fn release(w: &mut PhysicsWorld, rig: &Rig) {
    for i in 1..N {
        let joint = &mut w.impulse_joints.get_mut(rig.link[i], true).unwrap().data;
        for axis in AXES {
            joint.set_motor_position(axis, 0., 0., 0.);
            joint.set_motor_max_force(axis, 0.);
        }
    }
}
