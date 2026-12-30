//! Fingerprint of every condition of `terrain.rs`, to compare two versions bit by bit.
//!   fingerprint > once.txt ... change ... fingerprint | diff once.txt -
//!   CONDITION=ice  only conditions whose name contains this
//!   STANCE=0       without the balanced stance after rising
use yatmaz_core::{World, HZ, rig::*, terrain::*};

fn main() {
    let only = std::env::var("CONDITION").unwrap_or_default();
    let mut start = World::new();
    start.relax(1);
    for t in 0..5 * HZ / 2 {
        if t == 2 * HZ {
            start.alone(1);
            start.untether(1);
            start.settles(1, std::env::var("STANCE").map_or(true, |v| v != "0"));
        }
        start.step();
    }
    let mut lines: Vec<(usize, String)> = std::thread::scope(|s| {
        let runs: Vec<_> = Kind::ALL
            .into_iter()
            .enumerate()
            .filter(|(_, k)| k.1.contains(&only))
            .map(|(i, (kind, name))| {
                let g = start.branch();
                s.spawn(move || (i, format!("{name:<24} {:016x}", print(&g, kind))))
            })
            .collect();
        runs.into_iter().map(|r| r.join().unwrap()).collect()
    });
    lines.sort();
    for (_, line) in lines {
        println!("{line}");
    }
}

fn print(start: &World, kind: Kind) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for seed in 0..3_u64 {
        let mut g = start.branch();
        let c = Condition::draw(kind, seed);
        c.begin(&mut g, 1);
        let (z, x) = (seed as f32 * 2.1).sin_cos();
        let j = 90. * c.heft();
        for t in 0..10 * HZ {
            if t == 60 + c.settling() {
                for _ in 0..2 {
                    g.perturb(1, CHEST, [0., 0.07, 0.03], [x * j, 0., z * j]);
                }
            }
            c.step(&mut g, t);
            g.step();
            let s = g.snapshot(1);
            let parts = s.parts.iter().flat_map(|p| p.position.into_iter().chain(p.rotation));
            for x in parts.chain([s.state as u8 as f32, s.balance, s.rise]) {
                for b in x.to_bits().to_le_bytes() {
                    hash = (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
                }
            }
        }
    }
    hash
}
