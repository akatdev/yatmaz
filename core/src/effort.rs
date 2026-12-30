//! Pushing against the floor with real limbs. A wanted push of the whole body is
//! shared out over the points that touch the floor, within friction and without
//! ever pulling. Each share then becomes the torque it needs in every joint
//! between that point and the pelvis. All torques are pairs between neighbouring
//! segments, so the floor alone decides how much of the push really happens.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Contact {
    pub part: usize,
    pub at: V,
    /// Reluctance to use this point, 1 for a sound limb.
    pub cost: f32,
    /// Most it may carry, in N.
    pub most: f32,
    /// Friction it may count on.
    pub grip: f32,
    /// Out of the surface. Zero for something the hand holds: that can also pull.
    pub normal: V,
}

/// Height and slope of the fixed ground under `at`, as far as a leg can feel or
/// the eye can see it. Flat at zero where nothing is found.
pub(crate) fn ground(w: &PhysicsWorld, at: V) -> (f32, V) {
    use rapier3d::prelude::{QueryFilter, Ray};
    let from = V::new(at.x, at.y + 0.45, at.z);
    let ray = Ray::new(from, -V::Y);
    match w.cast_ray_and_get_normal(&ray, 2., false, QueryFilter::only_fixed()) {
        Some((_, hit)) if hit.normal.y > 0.6 => {
            let height = from.y - hit.time_of_impact;
            // The plain floor is exactly flat, not flat up to rounding.
            let level = hit.normal.y > 0.99999;
            (
                if height.abs() < 1e-3 { 0. } else { height },
                if level { V::Y } else { hit.normal },
            )
        }
        _ => (0., V::Y),
    }
}

/// The same where layers may give way and lie at other levels. `foot` asks for the
/// ground under itself.
pub(crate) fn below(w: &PhysicsWorld, rig: &Rig, at: V, foot: Option<usize>) -> (f32, V) {
    match &rig.earth {
        Some(e) => e.under(w, at, foot),
        None => ground(w, at),
    }
}

/// Lowest points of every part that rests on the floor.
pub(crate) fn touching(w: &PhysicsWorld, rig: &Rig) -> Vec<Contact> {
    let mut out = vec![];
    for i in 0..N {
        // Whoever lies on somebody pushes off that body, which feels it as much.
        if rig.among && !matches!(i, LEFT_FOOT | RIGHT_FOOT) {
            out.extend(rig.resting(w, i).into_iter().map(|(at, normal, _)| Contact {
                part: i,
                at,
                cost: if (LEFT_ARM..=RIGHT_FIST).contains(&i) { 3. } else { 1.5 },
                most: rig.heft * 400.,
                grip: 0.35,
                normal,
            }));
        }
        if !rig.grounded(w, i) {
            continue;
        }
        // Centers of the round ends or corners, and their radius.
        let build::Solid { half, round, at: middle } = rig.solid[i];
        let foot = matches!(i, LEFT_FOOT | RIGHT_FOOT);
        let at = w.bodies[rig.body[i]].position();
        for n in 0..8 {
            let sign = |bit: usize, size: f32| {
                if n & bit == 0 {
                    Some(1.)
                } else if size > 0. {
                    Some(-1.)
                } else {
                    None
                }
            };
            let (Some(x), Some(y), Some(z)) = (sign(1, half.x), sign(2, half.y), sign(4, half.z))
            else {
                continue;
            };
            let p = at.transform_point(middle + half * V::new(x, y, z)) - V::Y * round;
            let rests = match &rig.earth {
                Some(e) => e.rests(i, n) || p.y < e.bed(p) + 0.025,
                None => p.y < 0.025,
            };
            if rests {
                out.push(Contact {
                    part: i,
                    at: p,
                    cost: match i {
                        LEFT_ARM..=RIGHT_FIST => 3.,
                        HEAD => 30.,
                        _ => 1.,
                    },
                    most: rig.heft
                        * match i {
                            LEFT_ARM..=RIGHT_FIST => 450.,
                            HEAD => 40.,
                            _ => 1000.,
                        },
                    grip: if foot { 0.7 } else { 0.5 },
                    normal: V::Y,
                });
            }
        }
    }
    out
}

/// Forces that add up to `push` and turn the body about `com` with `spin`, as far
/// as the points allow. `strict` is how much a missed turn matters next to a
/// missed push. `forces` holds the last answer and starts the search.
pub(crate) fn share(contacts: &[Contact], com: V, push: V, spin: V, strict: f32, forces: &mut [V]) {
    let arms: Vec<V> = contacts.iter().map(|c| c.at - com).collect();
    let mut miss = push - forces.iter().sum::<V>();
    let mut turn = spin
        - arms
            .iter()
            .zip(forces.iter())
            .map(|(r, f)| r.cross(*f))
            .sum::<V>();
    for _ in 0..24 {
        for ((c, r), f) in contacts.iter().zip(&arms).zip(forces.iter_mut()) {
            let old = *f;
            // Least squares for this point alone with the others held.
            let pull = miss + turn.cross(*r) * strict - old * (0.02 * c.cost);
            // (1 + s r^2 + e) I - s r r^T has a simple inverse.
            let a = 1. + strict * r.length_squared() + 0.02 * c.cost;
            let b = a - strict * r.length_squared();
            let step = (pull + *r * (strict * r.dot(pull) / b)) / a;
            let mut new = old + step;
            if c.normal == V::ZERO {
                new = new.clamp_length_max(c.most);
            } else {
                let press = new.dot(c.normal).clamp(0., c.most);
                let side = new - c.normal * new.dot(c.normal);
                new = c.normal * press + side.clamp_length_max(c.grip * press);
            }
            *f = new;
            miss -= *f - old;
            turn -= r.cross(*f - old);
        }
    }
}

/// Largest torque of a joint's muscles, in N m.
fn most(i: usize) -> f32 {
    match i {
        WAIST | CHEST => 180.,
        LEFT_ARM | RIGHT_ARM => 90.,
        5 | 8 => 70.,
        LEFT_LEG | RIGHT_LEG => 190.,
        11 | 14 => 210.,
        LEFT_FOOT | RIGHT_FOOT => 140.,
        _ => 20.,
    }
}

/// Joint torques that hold every segment still while the floor pushes back with
/// `forces`. `gain` scales a joint's muscles. Returns how hard that is: the mean
/// square share of its full strength that each joint gives.
pub(crate) fn carry(
    w: &mut PhysicsWorld,
    rig: &Rig,
    contacts: &[Contact],
    forces: &[V],
    gain: impl Fn(usize) -> f32,
) -> f32 {
    let mut hard = 0.;
    // The weight and the acceleration that these forces give, per kilogram.
    let heavy = -forces.iter().sum::<V>() / rig.mass(w);
    let place = rig.body.map(|h| w.bodies[h].center_of_mass());
    let mass = rig.body.map(|h| w.bodies[h].mass());
    // Force on and moment about the origin of everything beyond each joint.
    let mut force: [V; N] = std::array::from_fn(|i| heavy * mass[i]);
    let mut moment: [V; N] = std::array::from_fn(|i| place[i].cross(force[i]));
    if let Some(h) = rig.arms.as_ref().and_then(|a| a.carried()) {
        let f = heavy * w.bodies[h].mass();
        force[RIGHT_FIST] += f;
        moment[RIGHT_FIST] += w.bodies[h].center_of_mass().cross(f);
    }
    for (c, f) in contacts.iter().zip(forces) {
        force[c.part] += *f;
        moment[c.part] += c.at.cross(*f);
    }
    for i in (1..N).rev() {
        let p = PARENT[i];
        let (f, m) = (force[i], moment[i]);
        force[p] += f;
        moment[p] += m;
        let body = &w.bodies[rig.body[i]];
        let joint = body.position().transform_point(rig.frame.anchors(i).1);
        let mut torque = m - joint.cross(f);
        if tissue::axes(i) == 1 {
            let axis = *body.rotation() * V::X;
            torque = axis * torque.dot(axis);
        }
        // Spread over the solver's substeps. As one impulse per tick the same
        // torque shakes the light boots and makes them creep.
        let full = most(i) * rig.power * if i == HEAD { rig.neck } else { 1. } * rig.hurt.might(i);
        hard += (torque.length_squared() / (full * full)).min(1.) / (N - 1) as f32;
        let torque = torque.clamp_length_max(full) * gain(i);
        w.bodies[rig.body[p]].add_torque(torque, true);
        w.bodies[rig.body[i]].add_torque(-torque, true);
    }
    hard
}
