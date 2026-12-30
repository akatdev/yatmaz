//! Exams of the passive body.
//! Ignored ones are goals this body does not reach yet, with today's number:
//! `cargo test --release exams -- --ignored --nocapture`
use super::*;

fn deg(x: f32) -> f32 {
    x.to_degrees()
}
/// A settled character 1 in the ordinary stance, the other one out of the way.
fn body() -> World {
    let mut g = World::new();
    g.relax(1);
    for _ in 0..3 * HZ {
        g.step();
    }
    g
}
fn place(g: &mut World, by: V, velocity: V) {
    for h in g.characters[1].rig.body {
        let b = &mut g.world.bodies[h];
        b.set_translation(b.translation() + by, true);
        b.set_linvel(velocity, true);
        b.set_angvel(V::ZERO, true);
    }
}
/// Keep the body out cold: no waking up and no getting up.
fn step(g: &mut World) {
    if g.characters[1].state == State::Unconscious {
        g.characters[1].age = g.characters[1].age.min(4.);
    }
    g.step();
}
/// Largest distance from the neutral posture and past the ordinary range, in degrees.
fn posture(g: &World) -> (f32, f32, usize) {
    let (mut away, mut past, mut worst) = (0_f32, 0_f32, 0);
    for i in 1..N {
        let a = tissue::angles(&g.world, &g.characters[1].rig, i);
        for k in 0..tissue::axes(i) {
            let [lo, hi] = tissue::range(i)[k];
            away = away.max(deg((a[k] - tissue::neutral(i)[k]).abs()));
            let over = deg((lo - a[k]).max(a[k] - hi));
            if over > past {
                (past, worst) = (over, i);
            }
        }
    }
    (away, past, worst)
}
/// Deepest overlap between two parts of the body that share no joint, in mm.
fn overlap(g: &World) -> f32 {
    let mine = |c: u128| {
        (N + 1..=2 * N)
            .contains(&(c as usize))
            .then(|| c as usize - 1 - N)
    };
    let mut deepest = 0_f32;
    for pair in g.world.contact_pairs() {
        let a = mine(g.world.colliders[pair.collider1].user_data);
        let b = mine(g.world.colliders[pair.collider2].user_data);
        if let (Some(a), Some(b)) = (a, b)
            && PARENT[a] != b
            && PARENT[b] != a
            && let Some((_, c)) = pair.find_deepest_contact()
        {
            deepest = deepest.max(-c.dist * 1000.);
        }
    }
    deepest
}

#[test]
fn weightless_body_gathers_into_the_neutral_posture() {
    let run = |dead: bool| {
        let mut g = body();
        g.world.gravity = V::ZERO;
        place(&mut g, V::Y * 1.5, V::ZERO);
        g.incapacitate(1, dead);
        // A dead body keeps the pose it was given, so it is not poked.
        let pokes = [
            (5, V::new(-1., 1.5, 0.5)),
            (8, V::new(0.8, -0.5, -1.)),
            (11, V::new(0., 1., 2.)),
            (HEAD, V::new(0.5, 0., 0.5)),
        ];
        for (i, j) in pokes.into_iter().filter(|_| !dead) {
            let h = g.characters[1].rig.body[i];
            g.world.bodies[h].apply_impulse(j, true);
        }
        for _ in 0..20 * HZ {
            step(&mut g);
        }
        let elbow = deg(-tissue::angles(&g.world, &g.characters[1].rig, 5).x);
        (posture(&g), elbow)
    };
    let ((away, past, at), elbow) = run(false);
    let (_, dead) = run(true);
    println!("g0: away {away:.1} past {past:.1} at {at}, elbow {elbow:.1}, dead elbow {dead:.1}");
    assert!(away < 10. && past < 1., "did not gather");
    assert!(dead.abs() < 15. && elbow > 60.);
}

#[test]
fn fall_down_stairs_leaves_no_broken_pose() {
    let mut g = body();
    let top = bench::STAIRS;
    let x = g.world.bodies[g.characters[1].rig.body[0]].translation().x;
    bench::stairs(&mut g.world, x);
    place(&mut g, V::Y * (top + 0.005), V::new(-2.4, 0., 0.));
    // Tumbling away from the other body, who would be in the way.
    for h in g.characters[0].rig.body {
        g.world.bodies[h].set_translation(V::new(-3.8, 0.5, -3.8), true);
        g.world.bodies[h].set_enabled(false);
    }
    g.characters[1].change(State::Unconscious);
    let (mut deep, mut peak) = (0_f32, 0_f32);
    for _ in 0..10 * HZ {
        step(&mut g);
        deep = deep.max(overlap(&g));
        peak = peak.max(posture(&g).1);
    }
    let (_, past, at) = posture(&g);
    let p = g.snapshot(1).parts[PELVIS].position;
    println!(
        "stairs: past {past:.1} at {at}, peak {peak:.1}, overlap {:.1} worst {deep:.1} mm, pelvis {p:.2?}",
        overlap(&g)
    );
    assert!(p[1] < 1.6, "never fell down the stairs");
    assert!(past < 10., "broken pose, {past} degrees out of range");
    assert!(overlap(&g) < 20. && deep < 35.);
}

#[test]
fn fainting_folds_the_knees_on_the_spot() {
    for dead in [false, true] {
        let mut g = body();
        let at = |g: &World, i: usize| V::from(g.snapshot(1).parts[i].position);
        let start = [LEFT_FOOT, RIGHT_FOOT, PELVIS].map(|i| at(&g, i));
        g.incapacitate(1, dead);
        let (mut slip, mut side, mut knee, mut deep) = (0_f32, 0_f32, 0_f32, 0_f32);
        for t in 0..3 * HZ {
            step(&mut g);
            for (k, i) in [LEFT_FOOT, RIGHT_FOOT].into_iter().enumerate() {
                slip = slip.max(flat(at(&g, i) - start[k]).length());
                knee = knee.max(deg(tissue::angles(&g.world, &g.characters[1].rig, i - 1).x));
            }
            side = side.max((at(&g, PELVIS) - start[2]).z.abs());
            deep = deep.max(overlap(&g));
            if t % 24 == 0 && t < 200 {
                let p = at(&g, PELVIS) - start[2];
                print!("{:.2}s {:.2}/{:.2} ", t as f32 * DT, p.x, p.y);
            }
        }
        let p = at(&g, PELVIS) - start[2];
        let (_, past, i) = posture(&g);
        println!(
            "\nfaint dead={dead}: feet slip {slip:.2}, side {side:.2}, back {:.2}, down {:.2}, knee {knee:.0}, past {past:.1} at {i}, overlap {deep:.1} mm, end {:.1}",
            p.x,
            -p.y,
            overlap(&g)
        );
        assert!(slip < 0.30 && side < 0.30, "did not fold on the spot");
        assert!(knee > 60. && -p.y > 0.25 && p.x > 0.2);
        assert!(deep < 35. && overlap(&g) < 20.);
    }
}

/// The metro exam: brake from 5 m/s with the given deceleration, seen from the car.
fn brake(yaw: usize, a: f32) -> (bool, f32) {
    let mut g = body();
    g.untether(1);
    for _ in 0..2 * HZ {
        g.step();
    }
    let dir = [V::X, -V::X, V::Z, -V::Z][yaw];
    let start = V::from(g.snapshot(1).center);
    let ramp = 0.4;
    let hold = 5. / a - ramp;
    let mut far = 0_f32;
    for t in 0..((hold + 2. * ramp + 1.5) * HZ as f32) as u32 {
        let t = t as f32 * DT;
        let level = (t / ramp).min((hold + 2. * ramp - t) / ramp).clamp(0., 1.);
        g.world.gravity = dir * (a * level) - V::Y * 9.81;
        g.step();
        if g.characters[1].stand.is_none() {
            return (true, far);
        }
        far = far.max(flat(V::from(g.snapshot(1).center) - start).length());
    }
    (false, far)
}

fn metro(pulls: &[f32]) -> usize {
    let mut falls = 0;
    for &a in pulls {
        let r: Vec<_> = (0..4).map(|k| brake(k, a)).collect();
        println!("metro {a}: back, front, left, right {r:.2?}");
        falls += r.iter().filter(|x| x.0).count();
    }
    falls
}

/// The goal: nobody falls up to 1.5 m/s2 and at most one of four at 2.0.
#[test]
#[ignore = "goal, not met: about 3 in 10 brakes end on the floor, most of them sideways"]
fn standing_passenger_in_a_braking_metro() {
    assert_eq!(metro(&[0.5, 1.0, 1.3, 1.5]), 0);
    assert!(metro(&[2.0]) <= 1);
}

/// What works today must not get lost.
#[test]
fn gentle_brakes_are_held_and_hard_ones_mostly_caught() {
    assert_eq!(metro(&[0.5]), 0);
    assert!(metro(&[1.0, 1.3, 1.5, 2.0]) <= 6);
}

/// A push moves a dead body like 75 kg, not like a balloon, and it comes to rest.
#[test]
fn pushed_corpse_slides_a_little_and_stops() {
    let mut g = body();
    g.incapacitate(1, true);
    for _ in 0..6 * HZ {
        step(&mut g);
    }
    let rig = |g: &World| g.characters[1].rig.center(&g.world);
    let start = rig(&g).0;
    let h = g.characters[1].rig.body[CHEST];
    g.world.bodies[h].apply_impulse(V::Z * 150., true);
    let mut fastest = 0_f32;
    for t in 0..5 * HZ {
        step(&mut g);
        if t > 2 {
            fastest = fastest.max(rig(&g).1.length());
        }
    }
    let (end, v) = rig(&g);
    let way = flat(end - start).length();
    println!(
        "corpse: {way:.2} m, fastest {fastest:.2} m/s, last {:.3}",
        v.length()
    );
    assert!((0.05..3.).contains(&way) && fastest < 6. && v.length() < 0.05);
}

/// Two bodies thrown at each other end up on or beside, never inside, each other.
#[test]
fn colliding_bodies_never_pass_through_each_other() {
    let mut g = World::new();
    for _ in 0..HZ {
        g.step();
    }
    for (id, x) in [(0, 2.6), (1, -2.6)] {
        for h in g.characters[id].rig.body {
            g.world.bodies[h].set_linvel(V::new(x, 0., 0.), true);
        }
        g.incapacitate(id, id == 0);
    }
    let whose = |c: u128| (c > 0).then(|| (c as usize - 1) / N);
    let (mut deep, mut touch, mut fastest) = (0_f32, 0, 0_f32);
    for t in 0..4 * HZ {
        step(&mut g);
        for pair in g.world.contact_pairs() {
            let a = whose(g.world.colliders[pair.collider1].user_data);
            let b = whose(g.world.colliders[pair.collider2].user_data);
            if let (Some(a), Some(b)) = (a, b)
                && a != b
                && let Some((_, c)) = pair.find_deepest_contact()
                && c.dist < 0.
            {
                deep = deep.max(-c.dist * 1000.);
                touch += 1;
            }
        }
        if t > 6 {
            for f in &g.characters {
                fastest = fastest.max(f.rig.center(&g.world).1.length());
            }
        }
    }
    println!("pile: {touch} contacts, deepest {deep:.1} mm, fastest {fastest:.2} m/s");
    assert!(touch > 100, "they never met");
    assert!(deep < 35. && fastest < 5.);
}

/// A body on its own muscles, out of reach of the other one.
fn free() -> World {
    let mut g = body();
    g.alone(1);
    g.untether(1);
    for _ in 0..HZ {
        g.step();
    }
    g
}
fn block(g: &mut World, at: V, half: V, turn: V) {
    use rapier3d::prelude::{ColliderBuilder, RigidBodyBuilder};
    g.world.insert(
        RigidBodyBuilder::fixed().translation(at).rotation(turn),
        ColliderBuilder::cuboid(half.x, half.y, half.z).friction(0.85),
    );
}
fn stands(g: &World) -> bool {
    g.characters[1].stand.is_some()
}

/// Shoved toward a wall, the hands get there before the chest and the head.
#[test]
fn hands_meet_a_wall_in_the_way() {
    for (dir, j) in [(-V::X, 55.), (-V::X, 80.), (V::Z, 55.)] {
        let mut g = free();
        let c = V::from(g.snapshot(1).center);
        let size = V::splat(0.1) + (V::ONE - dir.abs()) * 1.1;
        block(&mut g, flat(c) + dir * 0.75 + V::Y * 1.2, size, V::ZERO);
        g.perturb(1, CHEST, [0., 0.03, 0.], (dir * j).to_array());
        let (mut hand, mut head) = (None, None);
        for t in 0..3 * HZ {
            g.step();
            let s = g.snapshot(1);
            let gap = |i: usize| dir.dot(c + dir * 0.65 - V::from(s.parts[i].position));
            if hand.is_none() && gap(LEFT_FIST).min(gap(RIGHT_FIST)) < 0.1 {
                hand = Some(t);
            }
            if head.is_none() && gap(HEAD) < 0.13 {
                head = Some(t);
            }
        }
        println!(
            "wall {dir} {j}: hand {hand:?} head {head:?} stands {}",
            stands(&g)
        );
        assert!(hand.is_some() && stands(&g));
        assert!(head.is_none_or(|h| h > hand.unwrap() + 6));
    }
}

/// The same brake as in the metro exam, with a rail in one hand.
#[test]
fn a_rail_in_the_hand_helps_in_a_braking_metro() {
    let run = |rail: bool, dir: V, a: f32| {
        let mut g = free();
        if rail {
            let at = g.snapshot(1).parts[LEFT_FIST].position;
            assert!(g.hold(1, 0, at));
        }
        let start = V::from(g.snapshot(1).center);
        let mut far = 0_f32;
        for t in 0..((5. / a + 1.9) * HZ as f32) as u32 {
            let t = t as f32 * DT;
            let level = (t / 0.4).min((5. / a + 0.4 - t) / 0.4).clamp(0., 1.);
            g.world.gravity = dir * (a * level) - V::Y * 9.81;
            g.step();
            if !stands(&g) {
                return (false, far);
            }
            far = far.max(flat(V::from(g.snapshot(1).center) - start).length());
        }
        (true, far)
    };
    let mut held = 0;
    for dir in [V::X, -V::X, V::Z, -V::Z] {
        let (with, without) = (run(true, dir, 2.), run(false, dir, 2.));
        println!("rail {dir}: {with:.2?}, free {without:.2?}");
        held += usize::from(with.0 && with.1 < 0.6);
    }
    assert!(held >= 3);
}

/// A shoved body reaches for the rail beside it by itself, and only then. It never
/// closes the hand on air, and lets go once it stands safely again.
/// Not met: pushed at 150 degrees it stays up, but still holds on 16 seconds later.
#[test]
#[ignore = "goal, not met: after some pushes it stands but never lets go of the rail"]
fn a_shoved_body_grabs_the_rail_beside_it() {
    use mind::Choice;
    let start = free();
    let run = |grabs: bool, angle: f32| {
        let mut g = start.branch();
        let [a, b] = g.bar_beside(1, 0, grabs).map(V::from);
        for _ in 0..HZ {
            g.step();
            assert!(!g.holding(1) && g.choice(1) != Choice::Grab, "grabbed for nothing");
        }
        let (z, x) = angle.to_radians().sin_cos();
        g.perturb(1, CHEST, [0., 0.075, 0.075], [x * 80., 0., z * 80.]);
        let mut held = false;
        for _ in 0..16 * HZ {
            g.step();
            if !stands(&g) {
                return (false, held);
            }
            if g.holding(1) {
                held = true;
                let along = (b - a).normalize();
                let gap = [LEFT_FIST, RIGHT_FIST].map(|i| {
                    let d = V::from(g.snapshot(1).parts[i].position) - a;
                    (d - along * d.dot(along)).length()
                });
                assert!(gap[0].min(gap[1]) < 0.15, "{gap:?}");
            }
        }
        assert!(!g.holding(1), "still holds on at {angle}");
        (true, held)
    };
    let (mut with, mut without, mut grips) = (0, 0, 0);
    for k in 0..12 {
        let angle = k as f32 * 30.;
        let (up, held) = run(true, angle);
        with += usize::from(up);
        grips += usize::from(held);
        let (up, held) = run(false, angle);
        without += usize::from(up);
        assert!(!held);
    }
    println!("rail: {with}/12 with a hand, {without}/12 without, {grips} grips");
    assert!(grips >= 9 && with >= without + 2);
}

/// Thrown against a rail in front, it takes it with both hands.
#[test]
fn both_hands_take_a_rail_in_front() {
    let mut g = free();
    let [a, b] = g.bar_beside(1, 1, true).map(V::from);
    g.perturb(1, CHEST, [0., 0.075, 0.075], [-80., 0., 0.]);
    for _ in 0..3 * HZ / 2 {
        g.step();
    }
    let along = (b - a).normalize();
    let hands = [LEFT_FIST, RIGHT_FIST].map(|i| V::from(g.snapshot(1).parts[i].position) - a);
    let gap = hands.map(|d| (d - along * d.dot(along)).length());
    assert!(stands(&g) && g.holding(1) && gap[0].max(gap[1]) < 0.15, "{gap:?}");
    assert!((hands[0] - hands[1]).dot(along).abs() > 0.15, "both hands in one place");
}

/// Who goes down with a hand on a pole does not let go at once. The arm slows the
/// fall, the fingers open by themselves, and the body gets on with lying and rising.
/// Fails since the pull in the hand is read right: the fingers are pulled open before the
/// body falls.
#[test]
#[ignore = "goal, not met: the fingers are pulled open before the body falls"]
fn a_falling_body_hangs_on_to_the_pole() {
    let mut g = World::new();
    g.relax(1);
    for t in 0..7 * HZ / 2 {
        if t == 2 * HZ {
            g.alone(1);
            g.persona(1, crate::mind::Persona::OLD, 1);
            g.untether(1);
        }
        g.step();
    }
    let (mut falls, mut slow) = (0, 0);
    for k in 0..9 {
        let mut g = g.branch();
        g.bar_beside(1, 2, true);
        let (z, x) = (90. + k as f32 * 15.).to_radians().sin_cos();
        g.perturb(1, CHEST, [0., 0.075, 0.075], [x * 95., 0., z * 95.]);
        let (mut held, mut before, mut ticks) = (false, State::Standing, 0);
        for _ in 0..6 * HZ {
            g.step();
            let state = g.snapshot(1).state;
            if held && before == State::Standing && state == State::Fallen {
                falls += 1;
                assert!(g.holding(1), "lets go as it falls, direction {k}");
            }
            (held, before) = (g.holding(1), state);
            ticks += u32::from(state == State::Fallen && held);
            assert!(state != State::Rising || !held, "gets up with a stuck hand");
        }
        assert!(ticks < 4 * HZ, "the fingers never tire, direction {k}");
        slow += usize::from(ticks > HZ / 2);
    }
    println!("ZZ pole: {falls} falls with a hand on it, {slow} hang on longer");
    assert!(falls >= 2 && slow >= 1);
}

/// Standing and catching a shove on a ramp and beside a step.
#[test]
fn feet_feel_ramps_and_steps() {
    let ramp = |degrees: f32, along: V, push: f32| {
        let mut g = free();
        let c = flat(V::from(g.snapshot(1).center));
        let a = degrees.to_radians();
        // The top passes 0.6 m over the floor under the body.
        block(
            &mut g,
            c + V::Y * (0.6 - 0.2 / a.cos()),
            V::new(3., 0.2, 3.),
            along * a,
        );
        place(&mut g, V::Y * 0.605, V::ZERO);
        for _ in 0..2 * HZ {
            g.step();
        }
        let still = stands(&g);
        g.perturb(1, CHEST, [0., 0.03, 0.], [push, 0., 0.]);
        for _ in 0..3 * HZ {
            g.step();
        }
        (still, stands(&g))
    };
    let mut up = 0;
    for degrees in [5., 10.] {
        for along in [V::X, -V::X, V::Z, -V::Z] {
            let r = ramp(degrees, along, 45.);
            println!("ramp {degrees} about {along}: {r:?}");
            up += usize::from(r.0) + usize::from(r.1);
        }
    }
    let step = |height: f32, push: f32| {
        let mut g = free();
        let c = flat(V::from(g.snapshot(1).center));
        let dir = V::X * push.signum();
        if height > 0. {
            block(
                &mut g,
                c + dir * 1.45 + V::Y * (height / 2.),
                V::new(1.2, height / 2., 1.2),
                V::ZERO,
            );
        } else {
            // Down from a platform.
            block(
                &mut g,
                c - dir * 0.95 - V::Y * (height / 2.),
                V::new(1.2, -height / 2., 1.2),
                V::ZERO,
            );
            place(&mut g, V::Y * (0.005 - height), V::ZERO);
            for _ in 0..HZ {
                g.step();
            }
        }
        g.perturb(1, CHEST, [0., 0.03, 0.], [push, 0., 0.]);
        for _ in 0..3 * HZ {
            g.step();
        }
        stands(&g)
    };
    let mut caught = 0;
    for height in [0.12, -0.12] {
        for push in [-60., 60.] {
            let r = step(height, push);
            println!("step {height} push {push}: {r}");
            caught += usize::from(r);
        }
    }
    println!("ramps {up} of 16, steps {caught} of 4");
    assert!(up >= 14 && caught >= 3);
}

/// Nobody stays with the feet wide apart after catching a push. Once all is quiet the
/// weight goes over one leg and the other foot comes beside it, without falling for it.
#[test]
fn feet_come_together_once_the_body_is_quiet() {
    let run = |tidy: f32| {
        let start = character(mind::Persona { tidy, ..mind::Persona::NORMAL }, 1);
        let (mut up, mut wide) = (0, 0);
        for k in 0..24 {
            let mut g = start.branch();
            let (z, x) = (k as f32 * 15.).to_radians().sin_cos();
            g.perturb(1, CHEST, [0., 0.075, 0.075], [x * 60., 0., z * 60.]);
            for _ in 0..10 * HZ {
                g.step();
            }
            if stands(&g) {
                up += 1;
                let s = g.snapshot(1);
                let [l, r] = [LEFT_FOOT, RIGHT_FOOT].map(|i| flat(V::from(s.parts[i].position)));
                wide += usize::from(l.distance(r) > 0.42);
            }
        }
        (up, wide)
    };
    let (new, old) = (run(mind::Persona::NORMAL.tidy), run(0.));
    println!("feet: {new:?} standing and wide, {old:?} before");
    assert!(new.0 + 3 >= old.0 && new.1 * 3 < old.1);
}

/// Fingerprint of everything a body does: pushes, falls, getting up and a braking
/// carriage. FNV-1a over the bits of every part, every tick.
fn fingerprint(ready: impl Fn(&mut World)) -> u64 {
    let mut start = World::new();
    start.relax(1);
    for t in 0..5 * HZ / 2 {
        if t == 2 * HZ {
            start.alone(1);
            ready(&mut start);
            start.untether(1);
        }
        start.step();
    }
    let mut hash = 0xcbf29ce484222325_u64;
    // Direction, momentum, pull of a carriage.
    for (angle, j, pull) in [
        (0_f32, 50., 0.),
        (75., 75., 0.),
        (200., 60., 0.),
        (120., 180., 0.),
        (10., 185., 0.),
        (90., 0., 1.8),
    ] {
        let mut g = start.branch();
        let (z, x) = angle.to_radians().sin_cos();
        g.perturb(1, CHEST, [0., 0.075, 0.075], [x * j, 0., z * j]);
        g.carriage([x * pull, z * pull]);
        for _ in 0..9 * HZ {
            g.step();
            let s = g.snapshot(1);
            let numbers = s.parts.iter().flat_map(|p| p.position.into_iter().chain(p.rotation));
            for x in numbers.chain([s.state as u8 as f32, s.balance, s.rise]) {
                for b in x.to_bits().to_le_bytes() {
                    hash = (hash ^ u64::from(b)).wrapping_mul(0x100000001b3);
                }
            }
        }
    }
    hash
}
#[test]
fn sitting_rise_is_bit_exact_with_no_network_or_zero_weights() {
    let bare = fingerprint(|g| g.sits_up(1, true));
    // Captured from 3453a46 before changing the controller.
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    assert_eq!(bare, 0xf4a5_5b9f_75e8_7bbb);
    let zero = roll::RollNet::new(&[0.; roll::PARAMS]).unwrap().encode();
    assert_eq!(zero.len(), roll::BYTES);
    let with_zero = fingerprint(|g| {
        g.sits_up(1, true);
        g.roll_net(1, Some(roll::RollNet::decode(&zero).unwrap()));
    });
    assert_eq!(bare, with_zero);
    // The standard is the stance it likes and the network, and nothing else.
    let likes = fingerprint(|g| g.settles(1, true));
    assert_eq!(likes, fingerprint(|g| g.taught(1, &zero).unwrap()));
    // A file it cannot read leaves the body as it was.
    assert_eq!(bare, fingerprint(|g| assert!(g.taught(1, &zero[1..]).is_err())));
}

#[test]
fn a_normal_character_moves_exactly_like_v4_before_minds() {
    // Taken at 2cfbd8f, before `mind.rs` existed. Compilers for the two machines
    // round differently, so each has its own.
    const PRINT: u64 = if cfg!(target_os = "macos") { 0x356f_c207_b62a_54da } else { 0xe077_9d25_9ae8_1002 };
    // Without getting tired on the floor, tidying the feet and sitting up, which came later.
    let normal = mind::Persona { wearing: 0., tidy: 0., ..mind::Persona::NORMAL };
    for seed in [0, 7] {
        let print = fingerprint(|g| {
            g.persona(1, normal, seed);
            g.sits_up(1, false);
        });
        assert_eq!(print, PRINT);
    }
}

fn character(p: mind::Persona, seed: u32) -> World {
    let mut g = World::new();
    g.relax(1);
    for t in 0..4 * HZ {
        if t == 2 * HZ {
            g.alone(1);
            g.persona(1, p, seed);
            g.untether(1);
        }
        g.step();
    }
    g
}
/// The same seed wavers the same way, another one differently, and only the drunk
/// one has any chance in it.
#[test]
fn a_character_repeats_itself_for_the_same_seed() {
    use mind::Persona;
    let after = |p: Persona, seed: u32| {
        let mut g = character(p, seed);
        g.perturb(1, CHEST, [0., 0.03, 0.], [40., 0., 15.]);
        for _ in 0..3 * HZ {
            g.step();
        }
        g.snapshot(1)
    };
    assert_eq!(after(Persona::DRUNK, 5), after(Persona::DRUNK, 5));
    assert_ne!(after(Persona::DRUNK, 5), after(Persona::DRUNK, 6));
    assert_eq!(after(Persona::OLD, 5), after(Persona::OLD, 6));
}
/// Nobody falls or walks off without a push, and the slow ones really answer later.
#[test]
fn characters_stand_alone_and_answer_a_push_in_their_own_time() {
    use mind::{Choice, Persona};
    let mut first = vec![];
    for p in [Persona::NORMAL, Persona::OLD, Persona::DRUNK] {
        let start = character(p, 3);
        let mut g = start.branch();
        let from = g.snapshot(1).center;
        for _ in 0..15 * HZ {
            g.step();
        }
        let s = g.snapshot(1);
        assert_eq!(s.state, State::Standing, "{p:?} fell without a push");
        let way = (s.center[0] - from[0]).hypot(s.center[2] - from[2]);
        assert!(way < 0.3, "{p:?} wandered {way} m");
        let mut g = start.branch();
        g.perturb(1, CHEST, [0., 0.075, 0.075], [75., 0., 0.]);
        let ticks = (0..HZ).take_while(|_| {
            g.step();
            g.choice(1) != Choice::Step
        });
        first.push(ticks.count());
    }
    assert!(first[0] + 3 <= first[1] && first[1] <= first[2], "{first:?}");
}
/// Letting go is a judgment, not a count: it needs a lost balance, says why, and a
/// character with full grit never does it.
#[test]
#[ignore = "goal, not met: the old one gives up only for its balance, never for tired legs"]
fn only_a_character_without_grit_lets_go_and_says_why() {
    use mind::{Choice, Persona, Reason};
    let mut why = vec![];
    for p in [Persona::NORMAL, Persona::OLD, Persona::DRUNK] {
        let start = character(p, 3);
        for k in 0..12 {
            let mut g = start.branch();
            let (z, x) = (k as f32 * 30.).to_radians().sin_cos();
            g.perturb(1, CHEST, [0., 0.075, 0.075], [x * 75., 0., z * 75.]);
            for _ in 0..4 * HZ {
                g.step();
                let reason = g.reason(1);
                if g.choice(1) == Choice::Step || g.choice(1) == Choice::Stand {
                    assert_eq!(reason, Reason::None);
                } else if reason != Reason::None {
                    assert_eq!(p, Persona::OLD, "{p:?} gave up");
                    why.push(reason);
                    break;
                }
            }
        }
    }
    assert!(why.contains(&Reason::Balance) && why.contains(&Reason::Legs), "{why:?}");
    assert!(!why.contains(&Reason::Count));
}

/// Failing to get up wears a body out. It then lies still and tries again once some
/// of its breath is back, the old one later than the normal one.
#[test]
fn whoever_cannot_get_up_rests_and_tries_again() {
    use mind::{Choice, Persona, Reason};
    // Seconds of every rest that ended in another try.
    let rests = |start: &World, angle: f32| {
        let mut g = start.branch();
        let (z, x) = angle.to_radians().sin_cos();
        g.perturb(1, CHEST, [0., 0.075, 0.075], [x * 185., 0., z * 185.]);
        let (mut last, mut worn, mut since, mut rests) = (State::Standing, 0., None, vec![]);
        for t in 0..22 * HZ {
            g.step();
            let state = g.snapshot(1).state;
            if last == State::Rising && state == State::Fallen && g.reason(1) == Reason::Breath {
                (worn, since) = (g.worn(1), Some(t));
            }
            if let Some(from) = since {
                if state == State::Rising {
                    assert!(g.worn(1) < worn * 0.7, "did not rest");
                    rests.push((t - from) as f32 / HZ as f32);
                    since = None;
                } else {
                    assert_eq!(g.choice(1), Choice::Rest);
                    assert!(t - from < 20 * HZ, "never tries again");
                }
            }
            last = state;
        }
        rests
    };
    let [normal, old] = [Persona::NORMAL, Persona::OLD].map(|p| {
        let start = character(p, 3);
        let all: Vec<f32> = std::thread::scope(|scope| {
            // Backward falls, the hardest to get up from.
            let jobs = [300., 315., 330., 345., 0., 15., 30., 45.].map(|a| {
                let g = start.branch();
                scope.spawn(move || rests(&g, a))
            });
            jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
        });
        println!("spells {all:.1?}");
        assert!(!all.is_empty(), "{p:?} never gave up on the floor");
        all.iter().sum::<f32>() / all.len() as f32
    });
    assert!(normal > 2. && old > normal * 1.2, "{normal} {old}");
}

/// The way of getting up. Pushed over backwards the old way hardly ever stands,
/// the new one sits up, pushes off its hands and mostly does.
#[test]
fn sitting_up_first_gets_a_body_off_its_back() {
    let stands = |sits: bool| {
        std::thread::scope(|scope| {
            let jobs = [300., 315., 330., 345., 0., 15., 30., 45.].map(|a: f32| {
                scope.spawn(move || {
                    let mut g = character(mind::Persona::NORMAL, 3);
                    g.sits_up(1, sits);
                    let (z, x) = a.to_radians().sin_cos();
                    g.perturb(1, CHEST, [0., 0.075, 0.075], [x * 185., 0., z * 185.]);
                    let mut fell = false;
                    (0..8 * HZ).any(|_| {
                        g.step();
                        let state = g.snapshot(1).state;
                        fell |= state == State::Fallen;
                        fell && state == State::Standing
                    })
                })
            });
            jobs.into_iter().map(|j| j.join().unwrap()).filter(|&up| up).count()
        })
    };
    let (old, new) = (stands(false), stands(true));
    println!("old {old}/8, new {new}/8");
    assert!(new >= old + 2, "old {old}, new {new}");
}

#[test]
fn the_default_ground_changes_nothing_and_a_drawn_one_repeats() {
    use terrain::*;
    let bare = fingerprint(|_| {});
    assert_eq!(bare, fingerprint(|g| g.terrain(1, Terrain::default())));
    for kind in [Kind::WetRamp, Kind::Rocks, Kind::Stair] {
        let print = || fingerprint(|g| Condition::draw(kind, 5).begin(g, 1));
        let [once, again] = std::thread::scope(|s| {
            [s.spawn(print), s.spawn(print)].map(|h| h.join().unwrap())
        });
        assert_eq!(once, again, "{kind:?}");
        assert_ne!(once, bare, "{kind:?}");
    }
}

/// Stands untethered for two and a half seconds with this build.
fn built(b: &build::Build) -> World {
    let mut g = World::new();
    assert!(g.build(1, b));
    g.relax(1);
    for t in 0..9 * HZ / 2 {
        if t == 2 * HZ {
            g.alone(1);
            g.untether(1);
        }
        g.step();
    }
    g
}
fn upright(g: &World) -> bool {
    matches!(g.snapshot(1).state, State::Standing | State::Stumbling)
}
/// Falls among pushes of this strength from every side.
fn falls(start: &World, j: f32) -> usize {
    (0..24)
        .filter(|k| {
            let mut g = start.branch();
            let (z, x) = (*k as f32 * 15. + 9.).to_radians().sin_cos();
            g.perturb(1, CHEST, [0., 0.075, 0.075], [x * j, 0., z * j]);
            (0..4 * HZ).any(|_| {
                g.step();
                !upright(&g)
            })
        })
        .count()
}

#[test]
fn the_normal_build_changes_no_bit() {
    use build::{Build, Load};
    let plain = fingerprint(|_| ());
    assert_eq!(plain, fingerprint(|g| assert!(g.build(1, &Build::default()))));
    assert_eq!(plain, fingerprint(|g| assert!(g.build(1, &Build::person(77.4, 0.18)))));
    // A bag taken up and put down again within the same moment leaves nothing behind.
    assert_eq!(plain, fingerprint(|g| {
        assert!(g.carry(1, &[Load { part: CHEST, kilos: 20., at: [0., 0., -0.2] }]));
        assert!(g.carry(1, &[]));
    }));
}
/// Twice the weight with twice the muscle under twice the push is the same movement.
/// Doubling is exact in binary, so a single constant that forgot the weight shows.
#[test]
fn weight_and_muscle_grow_together_without_a_trace() {
    grows_without_a_trace(false);
}
#[test]
fn fighting_for_balance_knows_the_weight() {
    grows_without_a_trace(true);
}
fn grows_without_a_trace(catches: bool) {
    use build::Build;
    let b = Build::default();
    let double = Build { mass: b.mass.map(|m| m * 2.), muscle: 2., ..b.clone() };
    let mut pair = [built(&b), built(&double)];
    pair.iter_mut().for_each(|g| g.catches(1, catches));
    for (angle, j) in [(0_f32, 45.), (80., 60.), (200., 150.)] {
        let mut now = pair.each_mut().map(|g| g.branch());
        let (z, x) = angle.to_radians().sin_cos();
        for (g, k) in now.iter_mut().zip([1., 2.]) {
            g.perturb(1, CHEST, [0., 0.075, 0.075], [x * j * k, 0., z * j * k]);
        }
        for t in 0..8 * HZ {
            for g in &mut now {
                g.step();
            }
            let [a, b] = now.each_ref().map(|g| g.snapshot(1));
            assert_eq!(a.state, b.state, "{angle} deg after {t} ticks");
            assert_eq!(a.parts.map(|p| p.position), b.parts.map(|p| p.position), "{angle} deg after {t} ticks");
        }
    }
}
/// Arms and trunk save it from pushes that throw it over otherwise, and a hard one still
/// throws it over.
#[test]
fn a_pushed_body_catches_itself_with_arms_and_trunk() {
    let count = std::thread::scope(|s| {
        [false, true]
            .map(|on| {
                s.spawn(move || {
                    let mut g = built(&build::Build::default());
                    g.catches(1, on);
                    [40., 55., 70., 85., 100., 160.].map(|j| falls(&g, j))
                })
            })
            .map(|j| j.join().unwrap())
    });
    println!("falls of 24, before and with it: {count:?}");
    let [before, with] = count.map(|c| c[..5].iter().sum::<usize>());
    assert!(with + 8 <= before);
    assert!(count[1][5] > 12);
}
#[test]
fn fat_is_easier_to_push_over_than_muscle_of_the_same_weight() {
    use build::Build;
    let [fat, lean] = std::thread::scope(|s| {
        [0.42, 0.12]
            .map(|share| {
                s.spawn(move || {
                    let g = built(&Build::person(110., share));
                    assert!((g.kilos(1) - 110.).abs() < 0.1);
                    [60., 85., 110., 135., 160.].map(|j| falls(&g, j))
                })
            })
            .map(|j| j.join().unwrap())
    });
    println!("fat {fat:?}, muscle {lean:?}");
    assert!(fat.iter().sum::<usize>() > lean.iter().sum::<usize>() + 8);
}
/// Not at once and not every time, but a heavy body does not stay down for good.
#[test]
fn heavy_bodies_get_up_in_the_end() {
    use build::Build;
    let up: [usize; 2] = std::thread::scope(|s| {
        [(110., 0.42), (180., 0.47)]
            .map(|(kilos, share)| {
                s.spawn(move || {
                    let start = built(&Build::person(kilos, share));
                    (0..8)
                        .filter(|k| {
                            let mut g = start.branch();
                            let (z, x) = (*k as f32 * 45. + 4.).to_radians().sin_cos();
                            let j = 150. * kilos / 77.4;
                            g.perturb(1, CHEST, [0., 0.075, 0.075], [x * j, 0., z * j]);
                            let (mut fell, mut since) = (false, 0);
                            (0..60 * HZ).any(|_| {
                                g.step();
                                fell |= !upright(&g);
                                since = if upright(&g) { since + 1 } else { 0 };
                                fell && since > 3 * HZ
                            })
                        })
                        .count()
                })
            })
            .map(|j| j.join().unwrap())
    });
    println!("up again within a minute, of 8: 110 kg {}, 180 kg {}", up[0], up[1]);
    assert!(up[0] >= 5 && up[1] >= 5);
}
#[test]
fn a_body_of_180_kg_stands_by_itself() {
    use build::Build;
    let person = Build::person(180., 0.47);
    // Also with no more strength than the normal body.
    let weak = Build { muscle: 1., ..person.clone() };
    for b in [person, weak] {
        let mut g = built(&b);
        let from = g.snapshot(1).center;
        for _ in 0..30 * HZ {
            g.step();
        }
        let to = g.snapshot(1).center;
        assert!(upright(&g));
        assert!((to[0] - from[0]).hypot(to[2] - from[2]) < 0.1);
    }
}
/// A bag on the back moves the weight back, the body leans forward against it and
/// straightens once the bag is gone.
#[test]
fn a_bag_can_be_put_on_and_taken_off_while_standing() {
    use build::Load;
    let mut g = built(&build::Build::default());
    // How far the middle of a segment, or the whole weight, is in front of the soles.
    // Character 1 looks along -X.
    let ahead = |g: &World| {
        let s = g.snapshot(1);
        let [l, r] = [LEFT_FOOT, RIGHT_FOOT].map(|i| s.parts[i].position[0]);
        [s.parts[CHEST].position[0], s.parts[PELVIS].position[0], s.center[0]].map(|x| (l + r) * 0.5 - x)
    };
    let wait = |g: &mut World| {
        for _ in 0..12 * HZ {
            g.step();
            assert!(upright(g));
        }
        ahead(g)
    };
    let before = wait(&mut g);
    assert!(g.carry(1, &[Load { part: CHEST, kilos: 20., at: [0., 0., -0.22] }]));
    assert!((g.kilos(1) - 97.4).abs() < 0.01);
    let with = wait(&mut g);
    assert!(g.carry(1, &[]));
    let after = wait(&mut g);
    println!("chest, hips, weight: {before:.3?} {with:.3?} {after:.3?}");
    assert!(with[0] > before[0] + 0.01 && with[1] > before[1] + 0.01);
    assert!((after[0] - before[0]).abs() < 0.01);
}
#[test]
fn impossible_builds_are_refused() {
    use build::{Build, Load};
    let mut g = World::new();
    let b = Build::default();
    let mut no_mass = b.clone();
    no_mass.mass[3] = 0.;
    let mut nan = b.clone();
    nan.center[1][2] = f32::NAN;
    for bad in [no_mass, nan, Build { muscle: 0., ..b.clone() }] {
        assert!(!g.build(1, &bad));
    }
    assert!(!g.build(2, &b) && !g.carry(1, &[Load { part: N, kilos: 1., at: [0.; 3] }]));
    assert!((g.kilos(1) - 77.4).abs() < 1e-3);
}
/// The game may reshape somebody who is already standing there.
#[test]
fn another_build_can_be_given_to_a_standing_body() {
    use build::Build;
    let mut g = built(&Build::default());
    for b in [Build::person(110., 0.42), Build::person(180., 0.47), Build::default()] {
        assert!(g.build(1, &b));
        assert!((g.kilos(1) - b.kilos()).abs() < 0.1);
        for t in 0..8 * HZ {
            g.step();
            assert!(upright(&g), "{} kg fell after {t} ticks", b.kilos());
        }
    }
}

/// What the game draws and picks with, measured against the shapes that really touch.
#[test]
fn shapes_are_the_ones_that_touch() {
    use build::Build;
    // How far a shape reaches in every direction says all about a convex one.
    let exact = |g: &World, when: &str| {
        for (i, s) in g.shapes(1).iter().enumerate() {
            let b = &g.world.bodies[g.characters[1].rig.body[i]];
            assert_eq!(b.colliders().len(), 1);
            let c = &g.world.colliders[b.colliders()[0]];
            let (pose, touches) = (c.position_wrt_parent().unwrap(), c.shape().as_support_map().unwrap());
            for k in 0..400 {
                let (turn, tall) = (k as f32 * 2.4, 1. - (k as f32 + 0.5) / 200.);
                let ring = (1. - tall * tall).sqrt();
                let way = V::new(ring * turn.cos(), tall, ring * turn.sin());
                let real = (*pose * touches.local_support_point(pose.rotation.inverse() * way)).dot(way);
                let ours = (V::from(s.shift) + V::from(s.half) * way.signum()).dot(way) + s.radius;
                assert!((ours - real).abs() < 1e-5, "{when}, part {i}: {ours} instead of {real}");
            }
        }
    };
    let normal = built(&Build::default());
    let table = normal.shapes(1);
    for (i, s) in table.iter().enumerate() {
        let solid = build::solid(i);
        let off = (V::from(s.half) - solid.half).abs().max_element();
        assert!(off < 1e-6 && s.radius == solid.round && s.shift == [0.; 3], "part {i}: {s:?}");
    }
    exact(&normal, "normal");
    for (kilos, fat) in [(60., 0.15), (110., 0.12), (110., 0.42), (180., 0.47)] {
        let mut g = normal.branch();
        assert!(g.build(1, &Build::person(kilos, fat)));
        assert_ne!(g.shapes(1), table);
        exact(&g, "changed while it stands");
        // On its face the belly is pressed flat and the shape follows.
        let full = g.shapes(1);
        let front = |s: &[build::Shape; N]| s[WAIST].half[2] + s[WAIST].radius + s[WAIST].shift[2];
        g.perturb(1, CHEST, [0., 0.075, 0.], [-150. * kilos / 77.4, 0., 0.]);
        let mut pressed = 0_f32;
        for t in 0..6 * HZ {
            g.step();
            pressed = pressed.max(front(&full) - front(&g.shapes(1)));
            if t % 60 == 0 {
                exact(&g, "falling and lying");
            }
        }
        println!("{kilos} kg, {fat}: belly pressed by {:.1} cm", pressed * 100.);
        assert!(fat < 0.4 || pressed > 0.005);
        assert!(g.build(1, &Build::default()));
        g.step();
        assert_eq!(g.shapes(1), table);
    }
}

/// Every ground that gives way, on an untethered body of this weight.
fn sunk(kilos: f32, soil: soil::Soil, seconds: u32) -> World {
    let mut g = if kilos == 77.4 { free() } else { built(&build::Build::person(kilos, 0.25)) };
    g.terrain(1, terrain::Terrain::covered(soil));
    for _ in 0..seconds * HZ {
        step(&mut g);
    }
    g
}
/// Mean depth of both soles and the depth that the curve gives. The solver reads the
/// load of a standing body a few percent low, so its real weight is shared out.
fn soles(g: &World, soil: soil::Soil) -> [f32; 2] {
    const SOLE: f32 = 0.144 * 0.284;
    let whole = g.prints(1).iter().map(|p| p.force).sum::<f32>().max(1.);
    let share = g.kilos(1) * 9.81 / whole;
    let mut out = [0.; 2];
    for foot in [LEFT_FOOT, RIGHT_FOOT] {
        let on: Vec<_> = g.prints(1).into_iter().filter(|p| p.part == foot).collect();
        let force = on.iter().map(|p| p.force).sum::<f32>() * share;
        out[0] += on.iter().map(|p| p.sunk * p.area).sum::<f32>() / SOLE / 2.;
        out[1] += soil.sink(force / SOLE / 1000.) / 2.;
    }
    out
}
#[test]
fn a_standing_body_sinks_along_the_curve_and_a_heavy_one_deeper() {
    use terrain::soils::*;
    let grounds = [
        snow(0.05), snow(0.2), snow(0.6), mud(0.1), mud(0.3), dry_sand(0.1), wet_sand(0.05),
        leaves(0.08, 0.35), earth(0.08), powder(1.3), bog(1.),
    ];
    // Early and late, or a slow creep would go unseen.
    for seconds in [1, 6] {
        for soil in grounds {
            let mut last = 0.;
            for kilos in [55., 77.4, 110., 150.] {
                let mut g = sunk(kilos, soil, seconds);
                assert!(upright(&g), "{soil:?} {kilos}");
                // Over half a second, the load goes from foot to foot.
                let mut sum = [0.; 2];
                for _ in 0..HZ / 2 {
                    step(&mut g);
                    let now = soles(&g, soil);
                    (0..2).for_each(|i| sum[i] += now[i] / (HZ / 2) as f32);
                }
                let [deep, curve] = sum;
                let off = (deep / curve - 1.) * 100.;
                println!("{seconds} s {:.2} m {kilos} kg: {deep:.4} m, curve {curve:.4} {off:+.1}%", soil.depth);
                assert!(off.abs() < 10., "{soil:?} {kilos} kg {seconds} s: {deep} not {curve}");
                assert!(deep > last);
                last = deep;
            }
        }
    }
}
#[test]
fn a_body_on_soft_ground_stands_still() {
    use terrain::soils::*;
    let grounds = [
        snow(0.05), snow(0.2), snow(0.6), crusted(0.3, 25.), mud(0.1), mud(0.3), dry_sand(0.1),
        wet_sand(0.05), water(0.3), water(0.9), grass(0.03, 0.4), leaves(0.08, 0.35), earth(0.08),
        mattress(0.2),
    ];
    for soil in grounds {
        let mut g = sunk(77.4, soil, 3);
        let feet = |g: &World| [LEFT_FOOT, RIGHT_FOOT].map(|i| V::from(g.snapshot(1).parts[i].position));
        let (from, steps) = (feet(&g), g.steps(1));
        let mut last = g.snapshot(1).center[1];
        let mut shake = 0.;
        for _ in 0..4 * HZ {
            step(&mut g);
            let y = g.snapshot(1).center[1];
            shake += ((y - last) / DT).powi(2) / (4 * HZ) as f32;
            last = y;
        }
        let to = feet(&g);
        let creep = (0..2).map(|k| flat(to[k] - from[k]).length()).fold(0., f32::max);
        println!("{soil:?}: {:.4} m/s, {creep:.4} m", shake.sqrt());
        assert!(upright(&g) && g.steps(1) == steps, "{soil:?}");
        assert!(shake.sqrt() < 0.005 && creep < 0.01, "{soil:?} {} {creep}", shake.sqrt());
    }
}
#[test]
fn soft_ground_only_takes_energy() {
    use terrain::soils::*;
    for soil in [snow(0.3), snow(0.9), mud(0.3), dry_sand(0.1), mattress(0.2)] {
        let mut g = free();
        g.terrain(1, terrain::Terrain::covered(soil));
        // A limp body: nothing but the ground can push it.
        g.incapacitate(1, true);
        let energy = |g: &World| -> f32 {
            g.characters[1]
                .rig
                .body
                .iter()
                .map(|&h| {
                    let b = &g.world.bodies[h];
                    b.kinetic_energy() + b.mass() * 9.81 * b.translation().y
                })
                .sum()
        };
        place(&mut g, V::Y * 0.8, V::new(1.5, 0., 0.5));
        let start = energy(&g);
        let mut least = start;
        for _ in 0..5 * HZ {
            step(&mut g);
            let now = energy(&g);
            // A mattress gives back what it stored, never more than there was.
            let most = if soil.rebound > 0.5 { start } else { least + 25. };
            assert!(now < most + 2., "{soil:?} {now} J after {least} J");
            least = least.min(now);
        }
        let speed = g.characters[1].rig.center(&g.world).1.length();
        assert!(speed < 0.05, "{soil:?} still moves at {speed}");
    }
}
#[test]
fn the_ground_answers_for_every_place() {
    use soil::*;
    use terrain::*;
    let mut g = free();
    let plain = g.spot(0.3, 0.4);
    assert_eq!((plain.height, plain.normal, plain.soil), (0., [0., 1., 0.], Soil::HARD));
    assert_eq!(g.footing(1), [[0.; FOOTING]; 2]);
    // Ice under one foot, snow under the other.
    let ice = Soil { grip: 0.15, ..Soil::HARD };
    let mut t = Terrain { turn: std::f32::consts::FRAC_PI_2, ..Terrain::covered(ice) };
    t.bands[1] = Some(Band { from: 0., rise: 0., soil: soils::snow(0.2) });
    g.terrain(1, t);
    let c = g.snapshot(1).center;
    let [a, b] = [-0.2, 0.2].map(|z| g.spot(c[0], c[2] + z).soil);
    assert_eq!((a.depth, a.grip), (0., 0.15));
    assert_eq!(b, soils::snow(0.2));
    for _ in 0..HZ {
        step(&mut g);
    }
    let feet = g.footing(1).map(|f| f[4]);
    assert!(feet[0].min(feet[1]) == 0. && feet[0].max(feet[1]) > 0.05, "{feet:?}");
    let press: f32 = g.prints(1).iter().map(|p| p.force).sum();
    assert!((0.7..1.4).contains(&(press / 759.)), "{press}");
}
/// There is no walking yet. What can be told is that the same pull moves the same limp
/// body less far, and that nothing but the drag of the layer does it.
#[test]
fn deep_snow_slows_the_same_pull() {
    let far = |soil| {
        let mut g = free();
        g.terrain(1, terrain::Terrain::covered(soil));
        g.incapacitate(1, true);
        for _ in 0..3 * HZ {
            step(&mut g);
        }
        let from = V::from(g.snapshot(1).center);
        for _ in 0..2 * HZ {
            g.perturb(1, CHEST, [0.; 3], [600. * DT, 0., 0.]);
            step(&mut g);
        }
        flat(V::from(g.snapshot(1).center) - from).length()
    };
    use terrain::soils::*;
    let [hard, thin, deep, mud] = [soil::Soil::HARD, snow(0.05), snow(0.8), mud(0.3)].map(far);
    println!("hard {hard:.2} m, 5 cm of snow {thin:.2}, 80 cm {deep:.2}, mud {mud:.2}");
    assert!(deep < hard * 0.7 && deep < thin && mud < hard * 0.7);
}
#[test]
fn soft_ground_repeats_itself() {
    use terrain::*;
    for kind in [Kind::DeepSnow, Kind::DeepMud, Kind::DeepWater, Kind::Slabs, Kind::Boat, Kind::Stairs] {
        let print = || fingerprint(|g| Condition::draw(kind, 5).begin(g, 1));
        let [once, again] = std::thread::scope(|s| {
            [s.spawn(print), s.spawn(print)].map(|h| h.join().unwrap())
        });
        assert_eq!(once, again, "{kind:?}");
    }
}

/// A drawn condition on the plain floor must feel like the floor of the game.
#[test]
fn feet_feel_nothing_on_the_plain_floor_of_a_drawn_condition() {
    use terrain::*;
    for kind in [Kind::Dry, Kind::Fat] {
        let mut g = built(&build::Build::default());
        let c = Condition::draw(kind, 9);
        c.begin(&mut g, 1);
        for t in 0..5 * HZ {
            if t == 200 {
                g.perturb(1, CHEST, [0., 0.08, 0.], [150., 0., 30.]);
            }
            g.step();
            assert_eq!(g.footing(1), [[0.; soil::FOOTING]; 2], "{kind:?} {t}");
        }
    }
}
/// Pushed over in water this deep, and what the head and the state did in 15 s.
fn overboard(depth: f32, turn: f32, limp: bool) -> (World, f32, bool) {
    let mut g = sunk(77.4, terrain::soils::water(depth), 1);
    let push = 45. * V::new(turn.cos(), 0., turn.sin());
    for _ in 0..2 {
        g.perturb(1, CHEST, [0., 0.08, 0.], push.to_array());
    }
    if limp {
        g.characters[1].stay = true;
        g.characters[1].change(State::Fallen);
    }
    let (mut head, mut stood) = (0., false);
    for t in 0..15 * HZ {
        step(&mut g);
        let s = g.snapshot(1);
        if t >= 7 * HZ {
            head += (s.parts[HEAD].position[1] - depth) / (8 * HZ) as f32;
        }
        stood |= t > HZ && s.state == State::Standing;
    }
    (g, head, stood)
}
#[test]
fn strokes_keep_the_head_at_the_surface_and_nothing_else_does() {
    for turn in [0.1, 2.1, 4.2] {
        let (g, swims, stood) = overboard(2.5, turn, false);
        let (still, drifts, _) = overboard(2.5, turn, true);
        // Water alone never keeps a body moving.
        let speed = still.characters[1].rig.center(&still.world).1.length();
        assert!(speed < 0.05, "{turn}: a limp body still moves at {speed}");
        println!("{turn}: {swims:.3} m, limp {drifts:.3} m");
        assert!(!stood && g.snapshot(1).state == State::Rising);
        assert!(swims > -0.03, "{turn}: {swims}");
        assert!(swims > drifts + 0.05, "{turn}: {swims} {drifts}");
    }
}
#[test]
fn a_body_finds_its_feet_again_in_chest_deep_water() {
    let stood = [0.1, 1.3, 2.5, 3.7, 4.9].iter().filter(|&&turn| overboard(1.2, turn, false).2).count();
    assert!(stood >= 4, "{stood} of 5");
}
#[test]
fn swimming_repeats_itself() {
    let run = || overboard(2.5, 1., false).0.snapshot(1).parts.map(|p| p.position.map(f32::to_bits));
    assert_eq!(run(), run());
}
/// The pull in a closed hand is what really hangs on it: a ball of known weight, and the
/// whole body, whose solver takes more substeps, held up by one fist alone.
#[test]
fn a_hand_feels_the_whole_weight_that_hangs_on_it() {
    use rapier3d::prelude::*;
    for extra in [0, 12] {
        let mut w = rig::arena();
        let top = w.insert_body(RigidBodyBuilder::fixed().translation(V::Y * 3.));
        let ball = w.insert_body(
            RigidBodyBuilder::dynamic()
                .translation(V::Y * 2.5)
                .additional_mass(2.)
                .additional_solver_iterations(extra)
                .can_sleep(false),
        );
        let joint = w.insert_impulse_joint(
            top,
            ball,
            SphericalJointBuilder::new().local_anchor2(V::Y * 0.5),
        );
        for _ in 0..2 * HZ {
            w.step();
        }
        let pull = balance::grip_pull(&w, joint);
        assert!((pull - 19.62).abs() < 0.5, "{extra} more substeps: {pull}");
    }
    let mut g = free();
    let fist = g.characters[1].rig.body[LEFT_FIST];
    let at = g.world.bodies[fist].translation() + V::Y * 1.5;
    let bar = g.world.insert_body(RigidBodyBuilder::fixed().translation(at));
    place(&mut g, V::Y * 1.5, V::ZERO);
    let joint = g.world.insert_impulse_joint(bar, fist, SphericalJointBuilder::new());
    let mass = g.characters[1].rig.mass(&g.world);
    g.incapacitate(1, true);
    for _ in 0..6 * HZ {
        step(&mut g);
    }
    // Over a while it carries the weight and what the swinging body changes in speed.
    let speed = |g: &World| g.characters[1].rig.center(&g.world).1.y;
    let (from, mut sum) = (speed(&g), 0.);
    for _ in 0..HZ {
        step(&mut g);
        sum += balance::grip_pull(&g.world, joint) / HZ as f32;
    }
    let want = mass * (9.81 + speed(&g) - from);
    println!("hangs {sum:.0} N of {want:.0} N");
    assert!((sum / want - 1.).abs() < 0.08, "{sum} N, not {want}");
}
/// A weight on a hand that holds 400 N. Lighter ones hang still. A heavier one slides down
/// a pole against 400 N, never more and with no energy out of nothing, and falls off below
/// its end. From a rail it pulls the fingers open within a few centimetres.
#[test]
fn a_hand_that_cannot_hold_brakes() {
    use rapier3d::prelude::*;
    let most = balance::FINGERS;
    let run = |kilos: f32, pole: bool| {
        let mut w = rig::arena();
        let body = w.insert_body(RigidBodyBuilder::fixed());
        let (from, to) = if pole { (V::Y * 2., V::Y * 6.) } else { (V::new(-1., 5., 0.), V::new(1., 5., 0.)) };
        let bar = balance::Bar { body, from, to };
        let ball = w.insert_body(
            RigidBodyBuilder::dynamic()
                .translation(V::Y * 5.)
                .additional_mass(kilos)
                .additional_solver_iterations(12)
                .can_sleep(false),
        );
        let joint = w.insert_impulse_joint(body, ball, SphericalJointBuilder::new().local_anchor1(V::Y * 5.));
        let (mut held, mut sum, mut peak) = (0, 0., 0_f32);
        let mut least = f32::MAX;
        while held < HZ && balance::brake(&mut w, joint, &[bar], most) {
            w.step();
            held += 1;
            let pull = balance::grip_pull(&w, joint);
            (sum, peak) = (sum + pull, peak.max(pull));
            let b = &w.bodies[ball];
            let energy = kilos * (b.linvel().length_squared() / 2. + 9.81 * b.translation().y);
            assert!(energy < least + 0.05, "{energy} J after {least} J");
            least = least.min(energy);
        }
        let b = &w.bodies[ball];
        let (down, speed) = (5. - b.translation().y, -b.linvel().y);
        println!("{kilos} kg, pole {pole}: {held} ticks, mean {:.0} N, peak {peak:.0} N, {down:.3} m, {speed:.2} m/s", sum / held as f32);
        assert!(peak <= most * 1.001, "{peak}");
        (held, sum / held as f32, down, speed)
    };
    for pole in [true, false] {
        let (held, mean, down, _) = run(35., pole);
        assert!(held == HZ && down < 0.002 && (mean / (35. * 9.81) - 1.).abs() < 0.02, "{mean} N, {down} m");
    }
    // Half as much again as the hand can hold.
    let kilos = 1.5 * most / 9.81;
    let (held, mean, down, speed) = run(kilos, true);
    assert!(held == HZ && mean > 0.93 * most, "{held} ticks, {mean} N");
    assert!((speed / 9.81 - 1. / 3.).abs() < 0.04 && (down / 1.63 - 1.).abs() < 0.12, "{speed} m/s, {down} m");
    let (held, .., down, _) = run(kilos, false);
    assert!(held < HZ / 3 && (0.04..0.08).contains(&down), "{held} ticks, {down} m");
}
