//! Quiet standing on ground that gives way: how deep the feet go next to the curve of
//! `Soil::sink`, how much the body trembles and creeps, and what a step costs.
//!   ground [NAME]
use yatmaz_core::{World, HZ, State, build::Build, rig::*, soil::*, terrain::*};
use std::time::Instant;

/// Under one boot, in m2.
const SOLE: f32 = 0.144 * 0.284;

fn standing(kilos: f32) -> World {
    let mut g = World::new();
    g.relax(1);
    for t in 0..4 * HZ {
        if t == 2 * HZ {
            g.alone(1);
            g.untether(1);
            if kilos != 77.4 {
                g.build(1, &Build::person(kilos, 0.25));
            }
        }
        g.step();
    }
    g
}

fn main() {
    let bodies = [55., 77.4, 110., 150.].map(|k| (k, standing(k)));
    let grounds = [
        ("hard", Soil::HARD),
        ("thin snow 5", soils::snow(0.05)),
        ("snow 20", soils::snow(0.2)),
        ("deep snow 60", soils::snow(0.6)),
        ("crusted snow 30", soils::crusted(0.3, 25.)),
        ("mud 10", soils::mud(0.1)),
        ("mud 30", soils::mud(0.3)),
        ("dry sand 10", soils::dry_sand(0.1)),
        ("wet sand 5", soils::wet_sand(0.05)),
        ("water 30", soils::water(0.3)),
        ("water 90", soils::water(0.9)),
        ("grass 3", soils::grass(0.03, 0.4)),
        ("leaves 8", soils::leaves(0.08, 0.35)),
        ("earth 8", soils::earth(0.08)),
        ("mattress 20", soils::mattress(0.2)),
        ("powder snow 130", soils::powder(1.3)),
        ("bog 100", soils::bog(1.)),
        ("water to the chest 130", soils::water(1.3)),
    ];
    println!("ground, kg: sinks cm / curve cm (off by) | foot load/weight | jitter mm/s | creep in 5 s, mm | steps | µs/tick");
    let only = std::env::args().nth(1).unwrap_or_default();
    for (name, soil) in grounds.into_iter().filter(|g| g.0.contains(&only)) {
        for (kilos, start) in &bodies {
            let mut g = start.branch();
            g.terrain(1, Terrain { grip: 0.8, ..Terrain::covered(soil) });
            for _ in 0..3 * HZ {
                g.step();
            }
            let feet = |g: &World| {
                let p = g.snapshot(1).parts;
                [LEFT_FOOT, RIGHT_FOOT].map(|i| p[i].position)
            };
            let from = feet(&g);
            let steps = g.steps(1);
            let (mut shake, mut sink, mut wish, mut load) = (0_f32, 0., 0., 0.);
            let mut last = g.snapshot(1).center;
            let clock = Instant::now();
            let n = 5 * HZ;
            for _ in 0..n {
                g.step();
                let c = g.snapshot(1).center;
                shake += ((c[1] - last[1]) * HZ as f32).powi(2);
                last = c;
                // The solver reads the load a few percent low, so the real weight is shared out.
                let share = kilos * 9.81 / g.prints(1).iter().map(|p| p.force).sum::<f32>().max(1.);
                for foot in [LEFT_FOOT, RIGHT_FOOT] {
                    let on: Vec<_> = g.prints(1).into_iter().filter(|p| p.part == foot).collect();
                    let force: f32 = on.iter().map(|p| p.force).sum();
                    load += force;
                    sink += on.iter().map(|p| p.sunk * p.area).sum::<f32>() / SOLE / 2.;
                    wish += soil.sink(force * share / SOLE / 1000.) / 2.;
                }
            }
            let us = clock.elapsed().as_micros() as f32 / n as f32;
            let n = n as f32;
            let to = feet(&g);
            let creep = (0..2)
                .map(|k| (to[k][0] - from[k][0]).hypot(to[k][2] - from[k][2]))
                .fold(0., f32::max);
            println!(
                "{name:<14} {kilos:>5}: {:>5.1} / {:>5.1} ({:>+4.0}%) | {:.2} | {:>5.1} | {:>5.1} | {} | {us:.0} {}",
                sink / n * 100.,
                wish / n * 100.,
                if wish > 0. { (sink / wish - 1.) * 100. } else { 0. },
                load / n / (kilos * 9.81),
                (shake / n).sqrt() * 1000.,
                creep * 1000.,
                g.steps(1) - steps,
                if g.snapshot(1).state == State::Standing { "" } else { "FELL" },
            );
        }
    }
}
