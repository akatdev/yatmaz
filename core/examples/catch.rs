//! Pushed while it stands: does the body catch itself, and how.
//!   catch                                 without and with `World::catches`
//!   catch 641=3 641=8,642=1.5             the same with these settings, one line each (`--features tune`)
//!   catch trace ANGLE PUSH                what it does every 0.1 s (0 back, 90 left, 180 forward)
//!   catch record OUT.json 0:70 90:55:old  both side by side, as JSON
//!   catch search 600 1                    random search for that many seconds, with a seed
//! WHO=normal,old,drunk,110-muscle,110,180 bodies. TURN=5 shifts the directions, for pushes the
//! settings have not seen. PUSH=40,55 strengths in N s for 77.4 kg, others get theirs by
//! weight. SECONDS=12 watches that long, also a body at rest. JOBS=4 threads.
//! WHERE=page,chest-side,hips,shoulder where it is pushed instead of the chest.
use yatmaz_core::{World, HZ, State, build::Build, mind::Persona, rig::*};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// SECONDS=12 watches that long and to the end, also a body that has come to rest.
fn seconds() -> (u32, bool) {
    std::env::var("SECONDS").map_or((7, false), |s| (s.parse().unwrap(), true))
}

fn set_knobs(s: &str) {
    #[cfg(feature = "tune")]
    {
        let mut v = vec![f32::NAN; 740];
        for (k, x) in s.split(',').filter_map(|p| p.split_once('=')) {
            v[k.parse::<usize>().unwrap()] = x.parse().unwrap();
        }
        yatmaz_core::tune::KNOBS.with_borrow_mut(|k| *k = v);
    }
    #[cfg(not(feature = "tune"))]
    assert!(s.is_empty(), "settings need --features tune");
}
fn words(name: &str, usual: &str) -> Vec<String> {
    std::env::var(name).unwrap_or(usual.into()).split(',').map(Into::into).collect()
}
fn each<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let threads: usize = words("JOBS", "4")[0].parse().unwrap();
    let mut all: Vec<(usize, T)> = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let mut own = vec![];
                    loop {
                        let i = next.fetch_add(1, Relaxed);
                        if i >= n {
                            return own;
                        }
                        own.push((i, f(i)));
                    }
                })
            })
            .collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    });
    all.sort_by_key(|a| a.0);
    all.into_iter().map(|a| a.1).collect()
}
/// Standing at ease with the arms down. `later` moves the moment of the push.
fn ready(who: &str, catches: bool, later: u32) -> World {
    let mut g = World::new();
    let build = match who {
        "110-muscle" => Some(Build::person(110., 0.12)),
        "110" => Some(Build::person(110., 0.42)),
        "180" => Some(Build::person(180., 0.47)),
        _ => None,
    };
    if let Some(b) = build {
        assert!(g.build(1, &b));
    }
    g.relax(1);
    for t in 0..9 * HZ / 2 + later {
        if t == 2 * HZ {
            g.alone(1);
            g.persona(1, Persona::named(who).unwrap_or(Persona::NORMAL), 1 + later);
            g.untether(1);
            g.catches(1, catches);
            if std::env::var_os("NARROW").is_none() {
                g.hall(30.);
            }
        }
        g.step();
    }
    g
}
fn push(g: &mut World, place: &str, angle: f32, j: f32) {
    let (z, x) = angle.to_radians().sin_cos();
    let j = j * g.kilos(1) / 77.4;
    let (part, at) = match place {
        "hips" => (PELVIS, [0., 0.05, 0.]),
        // Where the page pushes: high and a little to the left.
        "page" => (CHEST, [0., 0.075, 0.075]),
        // On the surface it comes from.
        "chest-side" => (CHEST, [-0.1 * x, 0.03, -0.12 * z]),
        "shoulder" => (CHEST, [0., 0.12, 0.16]),
        _ => (CHEST, [0., 0.05, 0.]),
    };
    // One call takes no more than 165 N s of a normal body.
    let calls = if j > 160. * g.kilos(1) / 77.4 { 2 } else { 1 };
    for _ in 0..calls {
        g.perturb(1, part, at, [x * j / calls as f32, 0., z * j / calls as f32]);
    }
}
#[derive(Clone, Copy, Default)]
struct Run {
    stood: bool,
    steps: u32,
    way: f32,
    /// Seconds until the center of mass has come to rest.
    rest: f32,
    /// Largest lean of the trunk and lift of an elbow away from hanging down, in degrees.
    lean: f32,
    arm: f32,
    /// When it fell, in s.
    fell: f32,
    /// How far apart the feet are in the end, in m.
    apart: f32,
}
fn tilt(q: [f32; 4]) -> f32 {
    (1. - 2. * (q[0] * q[0] + q[2] * q[2])).clamp(-1., 1.).acos().to_degrees()
}
fn run(start: &World, place: &str, angle: f32, j: f32) -> Run {
    let mut g = start.branch();
    let first = g.steps(1);
    push(&mut g, place, angle, j);
    let mut last = g.snapshot(1).center;
    let from = last;
    let mut r = Run { stood: true, ..Run::default() };
    let (seconds, whole) = seconds();
    for t in 0..seconds * HZ {
        g.step();
        let s = g.snapshot(1);
        if s.state != State::Standing {
            r.stood = false;
            r.fell = (t + 1) as f32 / HZ as f32;
            break;
        }
        let c = s.center;
        if (c[0] - last[0]).hypot(c[2] - last[2]) * HZ as f32 > 0.12 {
            r.rest = (t + 1) as f32 / HZ as f32;
        } else if !whole && t as f32 / HZ as f32 > r.rest + 1.8 {
            // Nothing more will happen: bringing the feet together starts before that.
            break;
        }
        r.lean = r.lean.max(tilt(s.parts[CHEST].rotation));
        r.arm = r.arm.max(tilt(s.parts[LEFT_ARM].rotation)).max(tilt(s.parts[RIGHT_ARM].rotation));
        last = c;
    }
    let [a, b] = [LEFT_FOOT, RIGHT_FOOT].map(|i| g.snapshot(1).parts[i].position);
    r.apart = (a[0] - b[0]).hypot(a[2] - b[2]);
    r.steps = g.steps(1) - first;
    r.way = (last[0] - from[0]).hypot(last[2] - from[2]);
    r
}
fn table(name: &str, knobs: &str, who: &str, catches: bool) {
    let shift: f32 = words("TURN", "0")[0].parse().unwrap();
    let pushes: Vec<f32> = words("PUSH", "40,55,70,85,100,115").iter().map(|x| x.parse().unwrap()).collect();
    let places = words("WHERE", "chest");
    let starts = each(2, |i| {
        set_knobs(knobs);
        std::sync::Mutex::new(ready(who, catches, i as u32 * 37))
    });
    const WAYS: usize = 24;
    let all = each(places.len() * pushes.len() * WAYS, |i| {
        set_knobs(knobs);
        let (way, rest) = (i % WAYS, i / WAYS);
        let start = starts[way % 2].lock().unwrap().branch();
        run(&start, &places[rest / pushes.len()], way as f32 * 15. + shift, pushes[rest % pushes.len()])
    });
    let stood: Vec<&Run> = all.iter().filter(|r| r.stood).collect();
    let mean = |f: fn(&Run) -> f32| stood.iter().map(|r| f(r)).sum::<f32>() / stood.len().max(1) as f32;
    let row: Vec<_> = (0..pushes.len())
        .map(|p| {
            let n = all.iter().enumerate().filter(|(i, r)| i / WAYS % pushes.len() == p && r.stood).count();
            format!("{n:>3}")
        })
        .collect();
    // Which way: back, left, forward, right, a quarter each.
    let ways: Vec<_> = (0..4)
        .map(|q| all.iter().enumerate().filter(|(i, r)| (i % WAYS + 3) / 6 % 4 == q && r.stood).count())
        .collect();
    // Fell in the first second, the second one, the next two, later.
    let mut when = [0; 4];
    for r in all.iter().filter(|r| !r.stood) {
        when[[1., 2., 4.].iter().filter(|t| r.fell > **t).count()] += 1;
    }
    if std::env::var_os("LIST").is_some() {
        for (p, line) in all.chunks(WAYS).enumerate() {
            let marks: Vec<_> = line.iter().map(|r| if r.stood { format!("  {}.", r.steps) } else { format!("{:.1} ", r.fell) }).collect();
            println!("{:>4}: {}", pushes[p % pushes.len()], marks.join(""));
        }
    }
    println!(
        "{who:>7} {:>4}/{} | {} | side {ways:?} | fell {when:?} | steps {:.1} way {:.2} m time {:.1} s trunk {:.0}° arms {:.0}° feet {:.2} m wide {} | {name}",
        stood.len(), all.len(), row.join(" "),
        mean(|r| r.steps as f32), mean(|r| r.way), mean(|r| r.rest), mean(|r| r.lean), mean(|r| r.arm),
        mean(|r| r.apart), stood.iter().filter(|r| r.apart > 0.6).count()
    );
}
/// Settings to search, with where they start, how far one try goes and their limits.
const SPACE: [(usize, f32, f32, f32, f32); 12] = [
    (641, 6., 2., 0., 14.), (642, 1., 0.3, 0., 2.), (644, 0.4, 0.2, 0., 1.), (645, 25., 10., 6., 80.),
    (646, 4., 2., 1., 14.), (647, 0.7, 0.3, 0., 1.6), (648, 0.4, 0.25, -0.8, 1.2), (649, 0.3, 0.1, 0.05, 0.6),
    (653, 0.2, 0.15, -0.4, 0.5), (666, 1., 0.4, 0., 2.), (667, 0.25, 0.08, 0.1, 0.5), (668, 2., 1., 0., 6.),
];
/// Random search over `SPACE`. Every candidate meets half of the pushes, the good ones
/// both halves. Prints what is better than all before.
fn search(seconds: u64, seed: u32) {
    let mut x = seed.wrapping_mul(0x9e37_79b9) | 1;
    let mut chance = move || {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        (x >> 8) as f32 / (1 << 23) as f32 - 1.
    };
    let text = |p: &[f32]| SPACE.iter().zip(p).map(|(s, v)| format!("{}={v:.4}", s.0)).collect::<Vec<_>>().join(",");
    let who = words("WHO", "normal,old,110");
    let pushes = [45., 65., 85., 105.];
    let score = |set: &[Vec<f32>], shift: f32| -> Vec<f32> {
        let starts = each(who.len(), |i| std::sync::Mutex::new(ready(&who[i], true, 0)));
        const WAYS: usize = 16;
        let cases = who.len() * pushes.len() * WAYS;
        let all = each(set.len() * cases, |i| {
            set_knobs(&text(&set[i / cases]));
            let i = i % cases;
            let start = starts[i % who.len()].lock().unwrap().branch();
            let i = i / who.len();
            let r = run(&start, "chest", (i % WAYS) as f32 * 22.5 + shift, pushes[i / WAYS]);
            if r.stood { 1. - 0.02 * r.steps as f32 } else { 0.05 * r.fell }
        });
        all.chunks(cases).map(|c| c.iter().sum::<f32>() / cases as f32).collect()
    };
    let mut best: Vec<f32> = SPACE.iter().map(|s| s.1).collect();
    if let Ok(s) = std::env::var("KNOBS") {
        for (k, v) in s.split(',').filter_map(|p| p.split_once('=')) {
            if let Some(n) = SPACE.iter().position(|s| s.0.to_string() == k) {
                best[n] = v.parse().unwrap();
            }
        }
    }
    let halves = |set: &[Vec<f32>]| [score(set, 3.), score(set, 14.)];
    let [a, b] = halves(&[best.clone()]);
    let (mut first, mut top) = (a[0], (a[0] + b[0]) / 2.);
    println!("start {top:.3}");
    let clock = std::time::Instant::now();
    while clock.elapsed().as_secs() < seconds {
        let set: Vec<Vec<f32>> = (0..6)
            .map(|_| {
                best.iter()
                    .zip(SPACE)
                    .map(|(v, (.., step, lo, hi))| {
                        if chance() > -0.5 { *v } else { (v + (chance() + chance()) * 1.3 * step).clamp(lo, hi) }
                    })
                    .collect()
            })
            .collect();
        let a = score(&set, 3.);
        let n = (0..set.len()).max_by(|&i, &j| a[i].total_cmp(&a[j])).unwrap();
        if a[n] < first - 0.01 {
            continue;
        }
        let both = (a[n] + score(&set[n..=n], 14.)[0]) / 2.;
        if both > top {
            (first, top, best) = (a[n], both, set[n].clone());
            println!("{:>4} s {top:.3} {}", clock.elapsed().as_secs(), text(&best));
        }
    }
}
fn trace(angle: f32, j: f32) {
    let who = &words("WHO", "normal")[0];
    for catches in [false, true] {
        if !catches && std::env::var_os("NEW").is_some() {
            continue;
        }
        println!("--- {}", if catches { "new" } else { "old" });
        let mut g = ready(who, catches, 0);
        let from = g.snapshot(1).center;
        push(&mut g, &words("WHERE", "chest")[0], angle, j);
        let (z, x) = angle.to_radians().sin_cos();
        // Along the push, and to the left of it.
        let at = |p: [f32; 3]| {
            let d = [p[0] - from[0], p[2] - from[2]];
            format!("{:.2},{:.2}", d[0] * x + d[1] * z, d[0] * z - d[1] * x)
        };
        for t in 0..7 * HZ {
            g.step();
            if t % 12 == 11 {
                let s = g.snapshot(1);
                let p = |i: usize| s.parts[i].position;
                println!(
                    "{:.1} {:?} com {} h {:.2} left {} {:.2} right {} {:.2} chest {:.0} pelvis {:.0} arms {:.0} {:.0} steps {}",
                    (t + 1) as f32 / HZ as f32, s.state, at(s.center), s.center[1],
                    at(p(LEFT_FOOT)), p(LEFT_FOOT)[1], at(p(RIGHT_FOOT)), p(RIGHT_FOOT)[1],
                    tilt(s.parts[CHEST].rotation), tilt(s.parts[PELVIS].rotation),
                    tilt(s.parts[LEFT_ARM].rotation), tilt(s.parts[RIGHT_ARM].rotation), g.steps(1)
                );
                if s.state != State::Standing {
                    break;
                }
            }
        }
    }
}
/// Both ways side by side, 60 frames a second. Each case is
/// ANGLE:PUSH, ANGLE:PUSH:BODY or ANGLE:PUSH:BODY:PLACE.
fn film(cases: &[String]) -> String {
    let all = each(cases.len(), |i| {
        set_knobs(&std::env::var("KNOBS").unwrap_or_default());
        let part: Vec<&str> = cases[i].split(':').collect();
        let who = part.get(2).copied().unwrap_or("normal");
        let ways = [false, true].map(|catches| {
            let mut g = ready(who, catches, 0);
            let room = g.room(1);
            let mut frames = vec![];
            for t in 0..8 * HZ {
                if t == HZ / 2 {
                    push(&mut g, part.get(3).unwrap_or(&"chest"), part[0].parse().unwrap(), part[1].parse().unwrap());
                }
                g.step();
                if t % 2 == 1 {
                    let s = g.snapshot(1);
                    let pose = s.parts.iter().flat_map(|p| p.position.into_iter().chain(p.rotation));
                    let pose: Vec<_> = pose.map(|x| format!("{:.0}", x * 1e4)).collect();
                    frames.push(format!("[{},[{}],[]]", s.state as u8, pose.join(",")));
                }
            }
            format!("{{\"room\":{room:?},\"frames\":[{}]}}", frames.join(","))
        });
        format!("{{\"name\":\"{}\",\"layer\":[0,0],\"slope\":[0,0],\"ways\":[{}]}}", cases[i].replace(':', " "), ways.join(","))
    });
    format!("[{}]", all.join(",\n"))
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let knobs = std::env::var("KNOBS").unwrap_or_default();
    set_knobs(&knobs);
    match args.first().map(String::as_str) {
        Some("trace") => trace(args[1].parse().unwrap(), args[2].parse().unwrap()),
        Some("record") => std::fs::write(&args[1], film(&args[2..])).unwrap(),
        Some("search") => search(args[1].parse().unwrap(), args[2].parse().unwrap()),
        _ => {
            for who in words("WHO", "normal") {
                if std::env::var_os("NEW").is_none() {
                    table("old", "", &who, false);
                }
                table("new", &knobs, &who, true);
                for k in &args {
                    table(k, &format!("{knobs},{k}"), &who, true);
                }
            }
        }
    }
}
