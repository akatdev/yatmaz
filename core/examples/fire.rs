//! Burning bodies, `World::ignite`.
//!   fire [NAME]           every scene from 16 sides, what became of it
//!   fire trace NAME SIDE  one of them, every half second
//! WHO=old, 110-muscle, 110, 150 or 180 burns instead of the normal body, SECONDS=60 looks longer.
//! NET=web/getup-net.bin gets up with the network.
use yatmaz_core::{World, HZ, Person, State, build::Build, mind::Persona, rig::*};
use std::{f32::consts::PI, sync::atomic::{AtomicUsize, Ordering::Relaxed}};

struct Scene {
    name: &'static str,
    parts: &'static [usize],
    rolls: bool,
    walks: bool,
    /// Water after so many seconds.
    water: f32,
}
const ALL: [usize; 11] = [PELVIS, WAIST, CHEST, LEFT_ARM, 5, RIGHT_ARM, 8, LEFT_LEG, 11, RIGHT_LEG, 14];
fn scenes() -> Vec<Scene> {
    let s = |name, parts, rolls, walks, water| Scene { name, parts, rolls, walks, water };
    vec![
        s("trouser leg, runs", &[11], false, false, 99.),
        s("trouser leg, rolls", &[11], true, false, 99.),
        s("sleeve, runs", &[8], false, false, 99.),
        s("chest, rolls", &[CHEST], true, false, 99.),
        s("all over, runs", &ALL, false, false, 99.),
        s("all over, rolls", &ALL, true, false, 99.),
        s("all over, water after 6 s", &ALL, false, false, 6.),
        s("trouser leg while walking, runs", &[11], false, true, 99.),
    ]
}
fn begin(side: usize) -> World {
    body(side, &std::env::var("WHO").unwrap_or("normal".into()))
}
fn body(side: usize, who: &str) -> World {
    let facing = PI / 2. + (side as f32 - 7.5) * 0.05;
    let (persona, kilos, fat) = match who {
        "normal" => (Persona::NORMAL, 77.4, 0.18),
        "old" => (Persona::OLD, 77.4, 0.18),
        "110-muscle" => (Persona::NORMAL, 110., 0.12),
        "110" => (Persona::NORMAL, 110., 0.42),
        "150" => (Persona::NORMAL, 150., 0.45),
        "180" => (Persona::NORMAL, 180., 0.47),
        k => panic!("{k}?"),
    };
    let build = if kilos == 77.4 { Build::default() } else { Build::person(kilos, fat) };
    let mut g = World::crowd(&[Person { facing, build, persona, seed: side as u32 + 1, ..Person::default() }]).unwrap();
    g.catches(0, true);
    if let Ok(f) = std::env::var("NET") {
        g.taught(0, &std::fs::read(f).unwrap()).unwrap();
    }
    for _ in 0..side * 7 {
        g.step();
    }
    g
}
fn play(s: &Scene, side: usize, mut see: impl FnMut(f32, &World)) {
    let mut g = begin(side);
    let long: f32 = std::env::var("SECONDS").map_or(30., |s| s.parse().unwrap());
    let facing = PI / 2. + (side as f32 - 7.5) * 0.05;
    g.rolls_out(0, s.rolls);
    if s.walks {
        g.walk(0, [facing.sin() * 1.2, facing.cos() * 1.2]);
        (0..3 * HZ).for_each(|_| g.step());
    }
    assert!(g.ignite(0, s.parts));
    for t in 0..(long * HZ as f32) as u32 {
        if t == (s.water * HZ as f32) as u32 {
            g.douse(0);
        }
        if std::env::var("HEALED").is_ok() && t == 9 * HZ {
            g.heal(0);
        }
        g.step();
        see(t as f32 / HZ as f32, &g);
    }
}
const LAST: yatmaz_core::fire::Burns = yatmaz_core::fire::Burns { flames: [[0.; 4]; N], heat: [[0.; 4]; N], alight: 0., blistered: 0., deep: 0., age: 0., turns: 0. };
fn on(s: State) -> bool {
    matches!(s, State::Standing | State::Stumbling)
}
fn table(only: &str) {
    let all: Vec<_> = scenes().into_iter().filter(|s| s.name.contains(only)).collect();
    let next = AtomicUsize::new(0);
    let mut runs: Vec<(usize, [f32; 9])> = std::thread::scope(|scope| {
        let work: Vec<_> = (0..4).map(|_| scope.spawn(|| {
            let mut own = vec![];
            loop {
                let i = next.fetch_add(1, Relaxed);
                if i >= all.len() * 16 {
                    return own;
                }
                let mut r = [0f32; 9];
                let mut start = None;
                play(&all[i / 16], i % 16, |t, g| {
                    let (p, b) = (g.snapshot(0), g.burns(0).unwrap_or(LAST));
                    assert!(p.center.iter().all(|x| x.is_finite()) && p.center[1] > 0. && p.center[1] < 1.6);
                    let from = *start.get_or_insert(p.center);
                    if r[0] == 0. && !on(p.state) {
                        r[0] = t;
                    }
                    // A last smoulder does not count.
                    if b.alight > 0.01 {
                        r[1] = t;
                    }
                    r[2] = r[2].max(b.alight);
                    (r[3], r[4], r[5]) = (b.blistered, b.deep, b.turns.abs());
                    if r[6] == 0. && matches!(p.state, State::Unconscious | State::Dead) {
                        r[6] = t;
                    }
                    r[7] = f32::from(on(p.state));
                    r[8] = r[8].max((p.center[0] - from[0]).hypot(p.center[2] - from[2]));
                });
                own.push((i, r));
            }
        })).collect();
        work.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    runs.sort_by_key(|r| r.0);
    println!("16 sides: fell (second) | out (second) | most alight | blistered, deep burns | turns | fainted (second) | stands at the end | farthest");
    for (k, s) in all.iter().enumerate() {
        let mine: Vec<_> = runs[k * 16..][..16].iter().map(|r| r.1).collect();
        let count = |j: usize| mine.iter().filter(|r| r[j] > 0.).count();
        let mean = |j: usize| mine.iter().map(|r| r[j]).sum::<f32>() / 16.;
        println!("{:<26} {:>2} ({:.1}) | {:.1} | {:.0}% | {:.0}%, {:.0}% | {:.1} | {:>2} ({:.0}) | {:>2} | {:.1} m", s.name, count(0), mean(0) * 16. / count(0).max(1) as f32, mean(1), mean(2) * 100., mean(3) * 100.,
            mean(4) * 100., mean(5), count(6), mean(6) * 16. / count(6).max(1) as f32, mean(7) * 16., mean(8));
    }
}
fn trace(name: &str, side: usize) {
    let s = scenes().into_iter().find(|s| s.name.contains(name)).unwrap();
    let mut last = -1.;
    play(&s, side, |t, g| {
        if t - last < 0.499 {
            return;
        }
        last = t;
        let (p, h, b) = (g.snapshot(0), g.health(0), g.burns(0).unwrap());
        let parts: Vec<String> = b.flames.iter().map(|f| ((f.iter().sum::<f32>() * 2.25).round() as u8).to_string()).collect();
        println!("{t:>5.1} {:>11?} y {:.2} at {:.1},{:.1} alight {:.0}% blistered {:.0}% deep {:.0}% turns {:.2} pain {:.2} air {:.2} awake {:.2} | {}", p.state, p.center[1], p.center[0], p.center[2],
            b.alight * 100., b.blistered * 100., b.deep * 100., b.turns, h.pain, h.oxygen, h.wake, parts.concat());
        if std::env::var("PARTS").is_ok() {
            let all: Vec<_> = b.flames.iter().enumerate().flat_map(|(i, f)| f.iter().enumerate().filter(|f| *f.1 > 0.).map(move |(k, f)| format!("{i}{}:{f:.2}", ['f', 'l', 'b', 'r'][k]))).collect();
            println!("      {}", all.join(" "));
        }
    });
}
/// Looks for the numbers of the roll (`ROLL` in fire.rs) by random search. A fire that neither
/// spreads nor goes out, so that nothing but the turning counts.
#[cfg(feature = "tune")]
fn search(rounds: usize) {
    use yatmaz_core::tune::KNOBS;
    const LEN: usize = 66;
    let first: Vec<f32> = std::fs::read_to_string(std::env::var("START").unwrap()).unwrap().split_whitespace().map(|x| x.parse().unwrap()).collect();
    let still: Vec<f32> = first.clone();
    let everyone = [(2, "normal"), (5, "normal"), (7, "normal"), (12, "normal"), (4, "old"), (9, "normal"), (6, "110"), (11, "110-muscle")];
    let who = &everyone[..std::env::var("COUNT").map_or(8, |k| k.parse().unwrap())];
    // Everybody is knocked over once and starts from there.
    let fallen = || -> Vec<World> {
        who.iter().map(|&(side, who)| {
            let mut g = body(side, who);
            g.rolls_out(0, true);
            assert!(g.ignite(0, &[[CHEST, 11, PELVIS, 5][side % 4]]));
            while g.snapshot(0).center[1] > 0.38 {
                g.step();
            }
            g
        }).collect()
    };
    let mut downs: Vec<Vec<World>> = (0..4).map(|_| fallen()).collect();
    let score = |x: &[f32], down: &[World]| {
        KNOBS.with_borrow_mut(|v| {
            *v = vec![f32::NAN; 1100];
            for (k, y) in [(880, 0.), (881, 0.), (884, 0.), (886, 1e9), ] {
                v[k] = y;
            }
            v[1000..1064].copy_from_slice(&x[..64]);
            v[899] = x[64];
            v[901] = x[65] * 100.;
        });
        let mut all = vec![];
        let ready: Vec<_> = down.iter().map(World::branch).collect();
        for g in ready {
            let mut g = g;
            let (mut high, mut seen, mut from) = (0f32, 0, 0.);
            let (mut net, mut was) = (0f32, 0.);
            let mut worst = 1f32;
            let mut last = 0.;
            for t in 0..9 * HZ / 2 {
                g.step();
                let p = g.snapshot(0);
                // About its length, whichever way round.
                let [a, b, c, d] = p.parts[CHEST].rotation;
                let now = (-2. * (a * b + c * d)).atan2(2. * (b * c - a * d)) / (2. * PI);
                net += (now - was + 1.5).rem_euclid(1.) - 0.5;
                was = now;
                if t == HZ / 2 {
                    from = net;
                    last = from;
                }
                if t > HZ / 2 {
                    high += (p.center[1] - 0.25).max(0.) + [10, 11, 13, 14].map(|i| (p.parts[i].position[1] - 0.16).max(0.)).iter().sum::<f32>() / 4.;
                    seen += 1;
                    // Every two and a third seconds it has to come on.
                    if (t - HZ / 2) % (2 * HZ) == 0 {
                        let now = net;
                        worst = worst.min((now - last).abs());
                        last = now;
                    }
                }
            }
            all.push((net - from).abs().min(4.) + 2. * worst - 4. * high / seen as f32);
        }
        let far: f32 = x.iter().zip(&still).map(|(a, b)| (a - b).powi(2)).sum();
        (all.iter().sum::<f32>() / who.len() as f32 - 0.03 * far, all)
    };
    // Its own small generator.
    let mut seed = 7u64;
    let mut rand = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 40) as f32 / (1 << 24) as f32).max(1e-6)
    };
    let mut mean = first;
    let mut wide = vec![std::env::var("SPREAD").map_or(0.12f32, |k| k.parse().unwrap()); LEN];
    let mut best = (f32::MIN, mean.clone());
    for r in 0..rounds {
        let mut tries: Vec<Vec<f32>> = (0..20).map(|_| mean.iter().zip(&wide).map(|(m, s)| m + s * (-2. * rand().ln()).sqrt() * (6.2832 * rand()).cos()).collect()).collect();
        tries[0] = mean.clone();
        let next = AtomicUsize::new(0);
        let mut done: Vec<(f32, Vec<f32>, usize)> = std::thread::scope(|s| {
            let work: Vec<_> = downs.iter_mut().map(|down| s.spawn(|| {
                let down = down;
                let mut own = vec![];
                loop {
                    let i = next.fetch_add(1, Relaxed);
                    if i >= tries.len() {
                        return own;
                    }
                    let (a, b) = score(&tries[i], down);
                    own.push((a, b, i));
                }
            })).collect();
            work.into_iter().flat_map(|w| w.join().unwrap()).collect()
        });
        done.sort_by(|a, b| b.0.total_cmp(&a.0));
        if done[0].0 > best.0 {
            best = (done[0].0, tries[done[0].2].clone());
        }
        println!("{r} {:.2} mean {:.2} {:.1?}", done[0].0, done.iter().map(|d| d.0).sum::<f32>() / 20., done[0].1);
        for k in 0..LEN {
            let top: Vec<f32> = done[..5].iter().map(|d| tries[d.2][k]).collect();
            let m = top.iter().sum::<f32>() / 5.;
            let v = (top.iter().map(|x| (x - m).powi(2)).sum::<f32>() / 5.).sqrt();
            mean[k] += 0.7 * (m - mean[k]);
            wide[k] = (0.7 * wide[k] + 0.35 * v).max(0.01);
        }
        std::fs::write("/tmp/roll.txt", best.1.iter().map(|x| format!("{x:.3}")).collect::<Vec<_>>().join(" ")).unwrap();
    }
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("trace") => trace(&args[1], args[2].parse().unwrap()),
        #[cfg(feature = "tune")]
        Some("search") => search(args[1].parse().unwrap()),
        name => table(name.unwrap_or("")),
    }
}
