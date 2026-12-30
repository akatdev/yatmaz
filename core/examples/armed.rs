//! Somebody with a weapon in the hand and somebody in front of it, `World::arm`.
//!   armed                    every scene from 16 sides: what was hit, how it kicked, who fell
//!   armed trace NAME [SIDE]  one of them, tick by tick around the shot or the stroke
//!   armed drop               holders pushed over: how the weapon leaves the hand
//!   armed walk               walking with a weapon, lowered and raised
//! SECONDS=3 stops after 3 s. NET=web/getup-net.bin gets up with the network.
use yatmaz_core::{World, HZ, Person, State, armed::Aim, rig::*};
use std::{f32::consts::PI, sync::atomic::{AtomicUsize, Ordering::Relaxed}};

fn each<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let threads = std::env::var("JOBS").map_or(4, |s| s.parse().unwrap());
    let mut all: Vec<(usize, T)> = std::thread::scope(|s| {
        let work: Vec<_> = (0..threads)
            .map(|_| s.spawn(|| {
                let mut own = vec![];
                loop {
                    let i = next.fetch_add(1, Relaxed);
                    if i >= n {
                        return own;
                    }
                    own.push((i, f(i)));
                }
            }))
            .collect();
        work.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    all.sort_by_key(|a| a.0);
    all.into_iter().map(|a| a.1).collect()
}
struct Scene {
    name: &'static str,
    weapon: &'static str,
    /// How far away the other one stands, and what of them is aimed at.
    far: f32,
    part: usize,
    /// Seconds of the attacks.
    at: &'static [f32],
}
const SCENES: &[Scene] = &[
    Scene { name: "pistol, chest", weapon: "9mm", far: 4., part: CHEST, at: &[1.5] },
    Scene { name: "pistol, three shots", weapon: "9mm", far: 4., part: CHEST, at: &[1.5, 1.9, 2.3] },
    Scene { name: "pistol, thigh", weapon: "9mm", far: 4., part: LEFT_LEG, at: &[1.5] },
    Scene { name: ".22, chest", weapon: ".22", far: 4., part: CHEST, at: &[1.5] },
    Scene { name: ".44, chest", weapon: ".44", far: 4., part: CHEST, at: &[1.5] },
    Scene { name: "rifle 5.56", weapon: "5.56", far: 6., part: CHEST, at: &[1.8] },
    Scene { name: "sniper .308", weapon: ".308", far: 8., part: CHEST, at: &[1.8] },
    Scene { name: "shotgun", weapon: "12", far: 5., part: CHEST, at: &[1.8] },
    Scene { name: "club, head", weapon: "club", far: 1.05, part: HEAD, at: &[1.2] },
    Scene { name: "club, arm", weapon: "club", far: 1.05, part: LEFT_ARM, at: &[1.2] },
    Scene { name: "club, chest", weapon: "club", far: 1.15, part: CHEST, at: &[1.2] },
    Scene { name: "club, head from afar", weapon: "club", far: 1.25, part: HEAD, at: &[1.2] },
    Scene { name: "club, misses", weapon: "club", far: 3., part: CHEST, at: &[1.2] },
    Scene { name: "sword, chest", weapon: "sword", far: 1.15, part: CHEST, at: &[1.2] },
];
/// Seconds of a scene, SECONDS=3 for quicker ones.
fn long() -> f32 {
    std::env::var("SECONDS").map_or(6., |s| s.parse().unwrap())
}
fn play(s: &Scene, side: usize, mut see: impl FnMut(u32, &World)) {
    let turn = (side as f32 - 7.5) * 0.04;
    let person = |x, z, facing| Person { at: [x, z], facing, ..Person::default() };
    let mut g = World::crowd(&[person(0., 0., PI / 2. + turn), person(s.far, 0., -PI / 2. - turn * 0.5)]).unwrap();
    for id in 0..2 {
        g.catches(id, true);
        if let Ok(f) = std::env::var("NET") {
            g.taught(id, &std::fs::read(f).unwrap()).unwrap();
        }
    }
    (0..side * 7).for_each(|_| g.step());
    assert!(g.arm(0, s.weapon));
    for t in 0..(long() * HZ as f32) as u32 {
        if t == HZ / 4 {
            assert!(g.aim(0, Some(Aim::Body(1, s.part))));
        }
        if s.at.iter().any(|a| (a * HZ as f32) as u32 == t) {
            g.attack(0);
        }
        g.step();
        see(t, &g);
    }
}
fn turn([a, b, c, w]: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let cross = |v: [f32; 3]| [b * v[2] - c * v[1], c * v[0] - a * v[2], a * v[1] - b * v[0]];
    let t = cross(v).map(|x| 2. * x);
    let u = cross(t);
    std::array::from_fn(|k| v[k] + w * t[k] + u[k])
}
/// How far up the barrel points, in degrees.
fn rise(g: &World) -> f32 {
    let q = g.wielded(0).unwrap().rotation;
    turn(q, [0., 0., 1.])[1].clamp(-1., 1.).asin().to_degrees()
}
const PARTS: [&str; N] = ["hips", "belly", "chest", "head", "left upper arm", "left forearm", "left hand", "right upper arm", "right forearm", "right hand", "left thigh", "left shin", "left foot", "right thigh", "right shin", "right foot"];
fn up(g: &World, id: usize) -> bool {
    matches!(g.snapshot(id).state, State::Standing | State::Stumbling)
}
fn table(only: &str) {
    let all: Vec<_> = SCENES.iter().filter(|s| s.name.contains(only)).collect();
    let runs = each(all.len() * 16, |i| {
        let s = all[i / 16];
        let (mut fell, mut hit, mut force, mut first, mut kick, mut when, mut held) = ([false; 2], None, 0., 0., 0f32, 0., true);
        let (mut calm, mut back, mut feet, mut off) = (0., 0f32, 0, 0.);
        let mut stood = 0.;
        play(s, i % 16, |t, g| {
            let now = t as f32 / HZ as f32;
            for id in 0..2 {
                fell[id] |= !up(g, id);
            }
            let w = g.wielded(0).unwrap();
            held &= w.held;
            if w.last.is_none() {
                (calm, stood, off) = (rise(g), g.snapshot(0).parts[CHEST].position[0], w.off.unwrap_or(9.).to_degrees());
                feet = g.steps(0);
            }
            if let Some(l) = w.last {
                if first == 0. {
                    (first, force) = (now, l.force);
                    hit = l.hit.map(|h| (h.0, h.1.part));
                }
                if now - first < 0.6 {
                    if rise(g) - calm > kick {
                        (kick, when) = (rise(g) - calm, now - first);
                    }
                    back = back.max(stood - g.snapshot(0).parts[CHEST].position[0]);
                }
            }
            if t as f32 > long() * HZ as f32 - 2. {
                feet = g.steps(0) - feet.min(g.steps(0));
            }
        });
        (fell, hit, force, first, kick, when, held, back, feet, off)
    });
    println!("16 sides: hits | second of the first hit | aim off by | share of the speed | muzzle rise (at second) | chest back | holder: falls, steps | target falls | place hit");
    for (k, s) in all.iter().enumerate() {
        let r = &runs[k * 16..][..16];
        let mean = |f: &dyn Fn(&([bool; 2], Option<(usize, usize)>, f32, f32, f32, f32, bool, f32, u32, f32)) -> f32| r.iter().map(f).sum::<f32>() / 16.;
        let mut parts = std::collections::BTreeMap::new();
        r.iter().filter_map(|r| r.1).for_each(|h| *parts.entry(PARTS[h.1]).or_insert(0) += 1);
        println!("{:<16} {:>2} | {:.2} | {:.1}° | {:.2} | {:.0}° ({:.2}) | {:.1} cm | {}, {:.1} | {} | {:?}", s.name, r.iter().filter(|r| r.1.is_some()).count(), mean(&|r| r.3), mean(&|r| r.9), mean(&|r| r.2), mean(&|r| r.4), mean(&|r| r.5), mean(&|r| r.7) * 100., r.iter().filter(|r| r.0[0]).count(), mean(&|r| r.8 as f32), r.iter().filter(|r| r.0[1]).count(), parts);
    }
}
fn trace(name: &str, side: usize) {
    let s = SCENES.iter().find(|s| s.name.contains(name)).unwrap();
    let every: u32 = std::env::var("EVERY").map_or(6, |s| s.parse().unwrap());
    let mut told = 0;
    let mut was = [0f32; 3];
    play(s, side, |t, g| {
        let w = g.wielded(0).unwrap();
        let p = g.snapshot(0).parts;
        let tip: [f32; 3] = { let d = turn(w.rotation, [0., 0., 0.6]); std::array::from_fn(|k| w.position[k] + d[k]) };
        let fast = (0..3).map(|k| (tip[k] - was[k]).powi(2)).sum::<f32>().sqrt() * HZ as f32;
        was = tip;
        if let Some(l) = w.last && l.tick != told {
            told = l.tick;
            println!("  ** {l:?}");
        }
        if t % every == 0 {
            let r = |a: [f32; 3]| a.map(|x| (x * 100.).round() / 100.);
            println!("{:.2} {:?} grip {:?} tip {:?} {fast:.1} m/s rise {:.0}° off {:?} shoulder {:?} left hand {:?} chest {:?} | {:?}", t as f32 / HZ as f32, g.snapshot(0).state, r(w.position), r(tip), rise(g), w.off.map(|o| o.to_degrees().round()), r(p[RIGHT_ARM].position), r(p[LEFT_FIST].position), r(p[CHEST].position), g.snapshot(1).state);
        }
    });
}
/// Holders of everything pushed over: how fast the weapon leaves the hand and where it ends.
fn dropped() {
    for (weapon, side) in ["9mm", ".308", "12", "club", "sword"].iter().flat_map(|w| [0, 5, 8, 11].map(|s| (*w, s))) {
        let scene = Scene { name: "", weapon, far: 6., part: CHEST, at: &[] };
        let (mut was, mut before, mut after, mut at) = ([0f32; 3], 0., 0f32, None);
        let mut end = [0f32; 3];
        let person = |x, facing| Person { at: [x, 0.], facing, ..Person::default() };
        let mut g = World::crowd(&[person(0., PI / 2.), person(scene.far, -PI / 2.)]).unwrap();
        g.arm(0, weapon);
        g.aim(0, Some(Aim::Body(1, CHEST)));
        for t in 0..HZ * 8 {
            if t == HZ * 3 / 2 {
                let a = side as f32 * PI / 8.;
                (0..2).for_each(|_| g.perturb(0, CHEST, [0.; 3], [90. * a.cos(), 0., 90. * a.sin()]));
            }
            g.step();
            let w = g.wielded(0).unwrap();
            let v = (0..3).map(|k| (w.position[k] - was[k]).powi(2)).sum::<f32>().sqrt() * HZ as f32;
            was = w.position;
            if w.held {
                before = v;
            } else {
                let from = *at.get_or_insert(t);
                if t < from + 12 {
                    after = after.max(v);
                }
            }
            end = w.position;
            if std::env::var("TRACK").is_ok() && at.is_some() && t % 30 == 0 {
                println!("  {:.2} {:.2?} {v:.1} m/s, chest {:.2?}", t as f32 / HZ as f32, w.position, g.snapshot(0).parts[CHEST].position);
            }
        }
        println!("{weapon:<5} side {side:<2} lets go {:.2} s, speed {before:.1} then {after:.1} m/s, ends {:.1} m away, height {:.2}", at.unwrap_or(0) as f32 / HZ as f32, end[0].hypot(end[2]), end[1]);
    }
}
/// Walking with a weapon in the hand, lowered and raised: who falls and who still holds it.
fn walking() {
    let all: Vec<_> = ["", "9mm", ".308", "club"].iter().flat_map(|w| [false, true].map(|up| (*w, up))).filter(|(w, up)| !w.is_empty() || !up).collect();
    let runs = each(all.len() * 8, |i| {
        let (weapon, raised) = all[i / 8];
        let a = i as f32 % 8. * PI / 4.;
        let person = |x, facing| Person { at: [x, 0.], facing, ..Person::default() };
        let mut g = World::crowd(&[person(0., 0.), person(30., 0.)]).unwrap();
        g.catches(0, true);
        if !weapon.is_empty() {
            g.arm(0, weapon);
        }
        let mut fell = false;
        for t in 0..HZ * 10 {
            if t == HZ {
                g.walk(0, [a.cos() * 1.2, a.sin() * 1.2]);
            }
            if raised && t % 12 == 0 {
                let at = g.snapshot(0).parts[CHEST].position;
                g.aim(0, Some(Aim::Point([at[0] + a.cos() * 8., 1.4, at[2] + a.sin() * 8.])));
            }
            g.step();
            fell |= !up(&g, 0);
        }
        let p = g.snapshot(0).parts[PELVIS].position;
        (fell, p[0].hypot(p[2]), g.wielded(0).is_some_and(|w| w.held), g.wielded(0).and_then(|w| w.off).unwrap_or(0.).to_degrees())
    });
    for (k, (weapon, raised)) in all.iter().enumerate() {
        let r = &runs[k * 8..][..8];
        println!("{:<5} {:<9} falls {}/8, mean way {:.1} m, still armed {}, aim off by {:.0}° at the end", if weapon.is_empty() { "empty" } else { weapon }, if *raised { "raised" } else { "lowered" }, r.iter().filter(|r| r.0).count(), r.iter().map(|r| r.1).sum::<f32>() / 8., r.iter().filter(|r| r.2).count(), r.iter().map(|r| r.3).sum::<f32>() / 8.);
    }
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("trace") => trace(&args[1], args.get(2).map_or(7, |s| s.parse().unwrap())),
        Some("drop") => dropped(),
        Some("walk") => walking(),
        name => table(name.unwrap_or("")),
    }
}
