//! Native test-only diagnostics. No instrumentation enters the game build.
use super::*;

fn ready() -> World {
    let mut g = World::new();
    for _ in 0..HZ {
        g.step();
    }
    g
}

#[test]
fn compare_carry_at_different_heights() {
    println!("carry,offset_cm,initial_carry,max_horizontal_com_m,peak_backward_deg_0_5s");
    for (label, override_value) in [("normal", None), ("low", Some(0.)), ("high", Some(1.))] {
        for cm in [-9, -6, -3, 0, 3, 6, 9, 12] {
            let mut g = ready();
            let origin = g.snapshot(1);
            let angle = |f: &Snapshot| {
                let v = V::from(f.parts[CHEST].position) - V::from(f.parts[PELVIS].position);
                v.x.atan2(v.y).to_degrees()
            };
            g.perturb(1, CHEST, [0., cm as f32 / 100., 0.], [75., 0., 0.]);
            let carry = &mut g.characters[1].plan.carry;
            if let Some(x) = override_value {
                *carry = x
            }
            let initial = *carry;
            let mut max_dist = 0f32;
            let mut peak = 0f32;
            for tick in 1..=5 * HZ {
                g.step();
                let f = g.snapshot(1);
                let d = flat(V::from(f.center) - V::from(origin.center)).length();
                assert!(d.is_finite());
                max_dist = max_dist.max(d);
                if tick <= HZ / 2 && tick % 2 == 0 {
                    peak = peak.max(angle(&f) - angle(&origin));
                }
            }
            assert_eq!(g.snapshot(1).state, State::Standing);
            println!("{label},{cm},{initial:.4},{max_dist:.5},{peak:.2}");
        }
    }
}

fn floor_loads(g: &World) -> [f32; N] {
    let w = &g.world;
    g.characters[1].rig.body.map(|h| {
        let c = w.bodies[h].colliders()[0];
        w.contact_pairs_with(c)
            .map(|pair| {
                let other = if pair.collider1 == c {
                    pair.collider2
                } else {
                    pair.collider1
                };
                let col = &w.colliders[other];
                if col.user_data == 0 && col.translation().y < 0. {
                    pair.total_impulse().y.abs() / DT
                } else {
                    0.
                }
            })
            .sum()
    })
}

#[test]
fn trace_rising_floor_loads() {
    println!("trial,tick,state,hip_m,com_m,hand_n,forearm_n,shin_n,feet_n,head_n,remaining_n");
    for (name, x, z, harms) in [
        ("back140", 140., 0., false),
        ("back", 74., 7., true),
        ("front", -74., 7., true),
    ] {
        let mut g = ready();
        if harms {
            g.impulse(1, CHEST, [0., 0.075, 0.075], [x, 0., z]);
        } else {
            g.perturb(1, CHEST, [0.; 3], [x, 0., z]);
        }
        let mut started = false;
        for tick in 1..=HZ * 8 {
            g.step();
            let f = g.snapshot(1);
            let load = floor_loads(&g);
            assert!(load.iter().all(|x| x.is_finite() && *x >= 0.));
            let [hands, arms, shins, feet] = [
                [LEFT_FIST, RIGHT_FIST],
                [5, 8],
                [11, 14],
                [LEFT_FOOT, RIGHT_FOOT],
            ]
            .map(|[i, j]| load[i] + load[j]);
            let rest = [
                PELVIS, WAIST, CHEST, LEFT_ARM, RIGHT_ARM, LEFT_LEG, RIGHT_LEG,
            ]
            .map(|i| load[i])
            .iter()
            .sum::<f32>();
            println!(
                "{name},{tick},{:?},{:.5},{:.5},{hands:.2},{arms:.2},{shins:.2},{feet:.2},{:.2},{rest:.2}",
                f.state, f.parts[PELVIS].position[1], f.center[1], load[HEAD]
            );
            started |= f.state == State::Rising;
            if started && f.state == State::Standing {
                break;
            }
        }
        assert!(started);
        assert_eq!(g.snapshot(1).state, State::Standing);
    }
}

#[test]
#[ignore = "prints a trace for tuning"]
fn trace_reaction() {
    for j in [[75., 0., 0.], [-75., 0., 0.], [0., 0., 75.], [0., 0., -75.]] {
        let mut g = ready();
        g.impulse(1, CHEST, [0.; 3], j);
        for t in 1..=100 {
            g.step();
            let f = &g.characters[1];
            let (com, vel) = f.rig.center(&g.world);
            if t % 8 == 0 {
                let p = |i: usize| g.world.bodies[f.rig.body[i]].translation();
                println!(
                    "{j:?} {t} {:?} bal {:.2} com {:.2},{:.2},{:.2} v {:.2},{:.2} hip {:.2},{:.2},{:.2} head {:.2} base {:.2},{:.2} L {:.2},{:.2} R {:.2},{:.2}",
                    f.state,
                    f.balance,
                    com.x,
                    com.y,
                    com.z,
                    vel.x,
                    vel.z,
                    p(0).x,
                    p(0).y,
                    p(0).z,
                    p(3).y,
                    f.plan.base.x,
                    f.plan.base.z,
                    p(12).x,
                    p(12).z,
                    p(15).x,
                    p(15).z
                );
            }
        }
    }
}
