//! Fixed perturbation trials for catching, bracing and planted-foot slip.
use yatmaz_core::{DT, World, State, rig::*};
use rapier3d::prelude::{Rotation as Q, Vector as V};

fn main() {
    let detail = std::env::args().nth(1);
    for (name, j) in [
        ("back", [74., 0., 7.]),
        ("front", [-74., 0., 7.]),
        ("left", [0., 0., 76.]),
        ("right", [0., 0., -76.]),
        ("offset", [77., 1., 5.]),
        ("step", [32., 0., 2.]),
        ("side", [0., 0., 33.]),
        ("advance", [-32., 0., 1.]),
    ] {
        if detail.is_some() && detail.as_deref() != Some(name) {
            continue;
        }
        let mut g = World::new();
        for _ in 0..120 {
            g.step();
        }
        let init = g.snapshot(1).parts;
        let mut prev = init;
        let dir = V::from(j).normalize();
        let mut first = [None; 5];
        let mut step = [0_f32; 2];
        let mut slip = [0_f32; 2];
        let mut contact = [0; 2];
        let mut skid = [0_f32; 2];
        let mut reached = false;
        let mut last = State::Standing;
        let r = if name == "offset" {
            [0., 0.05, 0.1]
        } else {
            [0., 0.075, 0.075]
        };
        g.impulse(1, CHEST, r, j);
        for t in 1..=600 {
            g.step();
            let f = g.snapshot(1);
            let p = f.parts;
            let flat = |i: usize| V::from(p[i].position).with_y(0.);
            let bottom = |i: usize| p[i].position[1];
            if detail.is_some() && (t % 12 == 0 || f.state != last) {
                print!(
                    "{:.2} {:?} hip{:.2?} head{:.2} hands{:.2}/{:.2}",
                    t as f32 * DT,
                    f.state,
                    p[0].position,
                    bottom(3),
                    bottom(6),
                    bottom(9)
                );
                for i in [12, 15] {
                    print!(
                        " foot{:.3?} up{:.2}{}",
                        p[i].position,
                        (Q::from_array(p[i].rotation) * V::Y).y,
                        if p[i].grounded { "*" } else { " " }
                    );
                }
                println!(
                    " inj {:?}",
                    p.iter()
                        .enumerate()
                        .filter(|(_, p)| p.injury != yatmaz_core::Injury::Healthy)
                        .map(|(i, _)| i)
                        .collect::<Vec<_>>()
                );
            }
            for (k, i) in [LEFT_FIST, RIGHT_FIST, HEAD, CHEST, PELVIS]
                .into_iter()
                .enumerate()
            {
                if p[i].grounded && f.state == State::Fallen && first[k].is_none() {
                    first[k] = Some(t);
                }
            }
            for (k, i) in [LEFT_FOOT, RIGHT_FOOT].into_iter().enumerate() {
                if t <= 40 {
                    step[k] =
                        step[k].max((flat(i) - V::from(init[i].position).with_y(0.)).dot(dir));
                }
                if f.state == State::Rising
                    && last == State::Rising
                    && p[i].grounded
                    && prev[i].grounded
                {
                    // Horizonal travel of the previous frame's lowest sole point.
                    let q = Q::from_array(prev[i].rotation);
                    let down = q.inverse() * -V::Y;
                    let point = down.signum() * V::new(0.052, 0.036, 0.122) + down * 0.02;
                    let prev_pos = V::from(prev[i].position) + q * point;
                    let pos = V::from(p[i].position) + Q::from_array(p[i].rotation) * point;
                    skid[k] += (pos - prev_pos).with_y(0.).length();
                }
                if f.state == State::Rising
                    && last == State::Rising
                    && p[i].grounded
                    && prev[i].grounded
                    && [prev[i], p[i]]
                        .iter()
                        .all(|b| (Q::from_array(b.rotation) * V::Y).y > 0.95)
                {
                    slip[k] += flat(i).distance(V::from(prev[i].position).with_y(0.));
                    contact[k] += 1;
                }
            }
            reached |= f.state == State::Rising;
            last = f.state;
            if reached && last == State::Standing {
                break;
            }
            prev = p;
        }
        println!(
            "{name}: {last:?} contacts L/R/head/chest/hip {:?} steps [cm] {:.1?} slip [mm] {:.1?} loaded ticks {:?} edges [mm] {:.1?}",
            first,
            step.map(|s| s * 100.),
            slip.map(|s| s * 1000.),
            contact,
            skid.map(|s| s * 1000.)
        );
    }
}
