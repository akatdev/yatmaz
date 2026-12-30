//! Weapons and wounds, `World::strike`.
//!   wounds                         every scene from 16 sides, what became of it
//!   wounds record OUT.json [NAME]  the scenes, as JSON
//!   wounds trace NAME SIDE         one of them, every 0.2 s
//!   wounds moments [NAME] [SIDE]   the angles of the first moments after the hit
//!   wounds limp [HARM]             how a leg with this much harm walks, next to a sound one
//! WHO=old, 110-muscle, 110, 150 or 180 strikes another body.
//! NET=web/getup-net.bin gets up with the network.
use yatmaz_core::{World, HZ, Person, State, build::Build, mind::Persona, rig::*, vital::Organ, wound::Weapon};
use std::{f32::consts::PI, sync::{OnceLock, atomic::{AtomicUsize, Ordering::Relaxed}}};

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
#[derive(Clone, Copy)]
enum Do {
    Walk(f32),
    /// Weapon, part, how far over its middle, from which side in radians (0 from ahead), force.
    Hit(&'static str, usize, f32, f32, f32),
    /// The same at a place in the axes of the part: left, up, ahead.
    At(&'static str, usize, [f32; 3], f32, f32),
}
use Do::*;
struct Scene {
    name: &'static str,
    acts: Vec<(f32, Do)>,
    seconds: f32,
}
fn scenes() -> Vec<Scene> {
    let hit = |name, weapon, part, up, from| Scene { name, acts: vec![(0.5, Hit(weapon, part, up, from, 1.))], seconds: 12. };
    let walks = |name, weapon, part, up, from| Scene {
        name,
        acts: vec![(0.3, Walk(1.2)), (3., Hit(weapon, part, up, from, 1.)), (14., Walk(0.))],
        seconds: 16.,
    };
    // Beside everything that kills.
    const HEART: [f32; 3] = [0.042, -0.03, 0.];
    const BELLY: [f32; 3] = [0.06, -0.02, 0.];
    const CHEST_SIDE: [f32; 3] = [-0.07, 0.05, 0.];
    let aimed = |name, weapon, part, at, from| Scene { name, acts: vec![(0.5, At(weapon, part, at, from, 1.))], seconds: 12. };
    let struck = |name, weapon, part, at, from| Scene {
        name,
        acts: vec![(0.3, Walk(1.2)), (3., At(weapon, part, at, from, 1.)), (14., Walk(0.))],
        seconds: 16.,
    };
    vec![
        // What the body does without any wound.
        Scene { name: "stands unhurt", acts: vec![], seconds: 12. },
        Scene { name: "walks unhurt", acts: vec![(0.3, Walk(1.2)), (14., Walk(0.))], seconds: 16. },
        hit("9mm, arm", "9mm", LEFT_ARM, 0., 0.),
        aimed(".22, belly", ".22", WAIST, BELLY, 0.),
        aimed("9mm, belly", "9mm", WAIST, BELLY, 0.),
        aimed(".308, chest", ".308", CHEST, CHEST_SIDE, 0.),
        aimed("buckshot, chest", "12", CHEST, CHEST_SIDE, 0.),
        aimed(".44 from behind", ".44", CHEST, CHEST_SIDE, PI),
        hit("9mm, thigh", "9mm", LEFT_LEG, 0., 0.),
        hit("5.56, thigh", "5.56", LEFT_LEG, 0., 0.),
        hit("9mm, shin", "9mm", LEFT_LEG + 1, 0., 0.),
        aimed("knife, belly", "knife", WAIST, BELLY, 0.),
        aimed("knife, back", "knife", CHEST, CHEST_SIDE, PI),
        hit("sword, arm", "sword", LEFT_ARM, 0., PI / 2.),
        hit("sword, thigh", "sword", LEFT_LEG, 0., PI / 4.),
        aimed("spear, belly", "spear", WAIST, BELLY, 0.),
        hit("club, head", "club", HEAD, 0.02, PI / 2.),
        hit("club on the knee", "club", LEFT_LEG + 1, 0.17, PI / 2.),
        hit("9mm, head", "9mm", HEAD, 0.02, 0.),
        walks("walking, .22, thigh", ".22", LEFT_LEG, 0., 0.),
        walks("walking, 9mm, thigh", "9mm", LEFT_LEG, 0., 0.),
        walks("walking, knife, shin", "knife", RIGHT_LEG + 1, 0., PI / 2.),
        struck("walking, 9mm, belly", "9mm", WAIST, BELLY, 0.),
        walks("walking, .45, arm", ".45", RIGHT_ARM, 0., 0.),
        aimed("9mm, chest", "9mm", CHEST, CHEST_SIDE, 0.),
        aimed("9mm, heart", "9mm", CHEST, HEART, 0.),
        aimed("knife, heart", "knife", CHEST, HEART, 0.),
        aimed(".22, heart", ".22", CHEST, HEART, 0.),
        struck("walking, 9mm, heart", "9mm", CHEST, HEART, 0.),
        aimed("knife, carotid", "knife", HEAD, [0.045, -0.13, 0.], 0.),
        aimed("sword, carotid", "sword", HEAD, [0.032, -0.13, 0.], PI / 2.),
        struck("walking, knife, carotid", "knife", HEAD, [0.045, -0.13, 0.], 0.),
        aimed("knife, throat", "knife", HEAD, [0., -0.13, 0.], 0.),
        struck("walking, knife, throat", "knife", HEAD, [0., -0.13, 0.], 0.),
        aimed("9mm, spine at the waist", "9mm", WAIST, [0., 0., 0.], PI),
        aimed("knife, spine from behind", "knife", CHEST, [0., 0., 0.], PI),
        aimed("9mm, nape", "9mm", HEAD, [0., -0.12, 0.], PI),
        struck("walking, 9mm, spine", "9mm", CHEST, [0., 0., 0.], PI),
        aimed("knife, groin", "knife", LEFT_LEG, [-0.03, 0.12, 0.], 0.),
        struck("walking, 9mm, groin", "9mm", LEFT_LEG, [-0.03, 0.12, 0.], 0.),
        aimed("9mm, middle of the belly", "9mm", WAIST, [0., 0., 0.], 0.),
    ]
}
/// WHO=old, 110-muscle, 110, 150 or 180 is struck instead of the normal body.
fn who() -> (Persona, f32, f32) {
    match std::env::var("WHO").as_deref() {
        Err(_) | Ok("normal") => (Persona::NORMAL, 77.4, 0.18),
        Ok("old") => (Persona::OLD, 77.4, 0.18),
        Ok("110-muscle") => (Persona::NORMAL, 110., 0.12),
        Ok("110") => (Persona::NORMAL, 110., 0.42),
        Ok("150") => (Persona::NORMAL, 150., 0.45),
        Ok("180") => (Persona::NORMAL, 180., 0.47),
        Ok(k) => panic!("{k}?"),
    }
}
/// Looks along +X, a little turned for each of 16 sides, and is struck a little elsewhere.
fn begin(side: usize) -> World {
    // Every scene of a side begins at the same moment, so it is worked out only once.
    static READY: [OnceLock<World>; 16] = [const { OnceLock::new() }; 16];
    READY[side].get_or_init(|| settle(side)).branch()
}
fn settle(side: usize) -> World {
    let facing = PI / 2. + (side as f32 - 7.5) * 0.05;
    let (persona, kilos, fat) = who();
    let build = if kilos == 77.4 { Build::default() } else { Build::person(kilos, fat) };
    let mut g = World::crowd(&[Person { facing, build, persona, ..Person::default() }]).unwrap();
    g.catches(0, true);
    // BLEEDS=5 bleeds five times as fast as in life.
    if let Ok(k) = std::env::var("BLEEDS") {
        g.bleeds_fast(0, k.parse().unwrap());
    }
    if let Ok(f) = std::env::var("NET") {
        g.taught(0, &std::fs::read(f).unwrap()).unwrap();
    }
    for _ in 0..side * 7 {
        g.step();
    }
    g
}
fn act(g: &mut World, what: Do, side: usize) -> Option<[f32; 6]> {
    let facing = PI / 2. + (side as f32 - 7.5) * 0.05;
    match what {
        Walk(v) => g.walk(0, [facing.sin() * v, facing.cos() * v]),
        Hit(..) | At(..) => {
            let (weapon, part, [left, up, ahead], from, force) = match what {
                Hit(w, p, up, from, force) => (w, p, [0., up, 0.], from, force),
                At(w, p, at, from, force) => (w, p, at, from, force),
                Walk(_) => unreachable!(),
            };
            let mut c = g.snapshot(0).parts[part].position;
            c[0] += left * facing.cos() + ahead * facing.sin();
            c[2] += ahead * facing.cos() - left * facing.sin();
            // Along the look for a hit from ahead.
            let way = facing + PI + from;
            let (x, z) = way.sin_cos();
            let hit = g.first_hit([c[0] - x * 0.8, c[1] + up, c[2] - z * 0.8], [x, 0., z], 1.2, None).expect("somebody in the way");
            let told = g.strike(0, hit.part, hit.at, [x, 0., z], Weapon::named(weapon).unwrap(), force).unwrap();
            if std::env::var("TRACE").is_ok() {
                println!("struck {told:?} {:?}", g.health(0));
            }
            return Some([hit.at[0], hit.at[1], hit.at[2], x, 0., z]);
        }
    }
    None
}
fn play(s: &Scene, side: usize, mut see: impl FnMut(u32, &World)) -> Vec<(u32, [f32; 6])> {
    let (mut g, mut struck) = (begin(side), vec![]);
    for t in 0..(s.seconds * HZ as f32) as u32 {
        for (_, a) in s.acts.iter().filter(|a| (a.0 * HZ as f32) as u32 == t) {
            struck.extend(act(&mut g, *a, side).map(|h| (t, h)));
        }
        g.step();
        see(t, &g);
    }
    struck
}
fn on(g: &World) -> bool {
    matches!(g.snapshot(0).state, State::Standing | State::Stumbling)
}
fn table(only: &str) {
    // SECONDS=30 looks at how they are after so many seconds.
    let long = std::env::var("SECONDS").ok().map(|s| s.parse().unwrap());
    let all: Vec<_> = scenes().into_iter().filter(|s| s.name.contains(only)).map(|s| Scene { seconds: long.unwrap_or(s.seconds), ..s }).collect();
    let runs = each(all.len() * 16, |i| {
        let s = &all[i / 16];
        let (mut fell, mut at, mut far, mut out) = (0., 0., 0f32, 0.);
        let mut hand = 9f32;
        let mut start = [0f32; 3];
        let (mut from, mut foot) = ([[0f32; 3]; 2], 0f32);
        let (mut last, mut faint, mut hits, mut lost) = (0., 0., 0u16, 0.);
        play(s, i % 16, |t, g| {
            let after = t as f32 / HZ as f32 - s.acts.iter().find(|a| matches!(a.1, Hit(..) | At(..))).map_or(0.5, |a| a.0);
            let snap = g.snapshot(0);
            assert!(snap.center.iter().all(|x| x.is_finite()) && snap.center[1] > 0. && snap.center[1] < 1.6, "{} {i} {t}", s.name);
            if after < 0. {
                start = snap.center;
                from = [LEFT_FOOT, RIGHT_FOOT].map(|i| snap.parts[i].position);
            } else if after < 1.5 {
                let now = [LEFT_FOOT, RIGHT_FOOT].map(|i| snap.parts[i].position);
                foot = (0..2).map(|k| (now[k][0] - from[k][0]).hypot(now[k][2] - from[k][2])).fold(foot, f32::max);
            }
            if after > 0. && fell == 0. && !on(g) {
                (fell, at) = (1., after);
            }
            if after > 0. && faint == 0. && matches!(snap.state, State::Unconscious | State::Dead) {
                faint = after;
            }
            let h = g.health(0);
            (hits, lost) = (h.organs, h.lost);
            if after > 0.4 && after < 2. {
                if let Some(d) = g.tended(0) {
                    hand = hand.min(d);
                }
            }
            far = far.max((snap.center[0] - start[0]).hypot(snap.center[2] - start[2]));
            last = f32::from(on(g));
            out = if matches!(snap.state, State::Unconscious | State::Dead) { 1. } else { 0. };
        });
        [fell, at, far, last, out, if hand < 0.13 { 1. } else { 0. }, foot, faint, lost, f32::from(hits)]
    });
    println!("16 sides: fell (mean second) | stands at the end | out or dead | hand on the wound | farthest | feet within 1.5 s | fainted | blood | organs");
    for (k, s) in all.iter().enumerate() {
        let mine = &runs[k * 16..][..16];
        let sum = |j: usize| mine.iter().map(|r| r[j]).sum::<f32>();
        println!("{:<28} {:>2} ({:.1}) | {:>2} | {:>2} | {:>2} | {:.1} m | {:.2} m | {:.1} | {:.0}% | {}", s.name, sum(0), sum(1) / sum(0).max(1.), sum(3), sum(4), sum(5), sum(2) / 16., sum(6) / 16.,
            sum(7) / mine.iter().filter(|r| r[7] > 0.).count().max(1) as f32, sum(8) / 16. * 100.,
            Organ::ALL.iter().filter_map(|o| match mine.iter().filter(|r| r[9] as u16 & o.bit() != 0).count() { 0 => None, n => Some(format!("{o:?} {n}")) }).collect::<Vec<_>>().join(", "));
    }
}
fn trace(name: &str, side: usize) {
    let s = scenes().into_iter().find(|s| s.name.contains(name)).unwrap();
    play(&s, side, |t, g| {
        if t % (HZ / 5) == 0 {
            let (p, h) = (g.snapshot(0), g.health(0));
            println!("{:>5.1} {:>11?} {:.2},{:.2},{:.2} {:?} {:?} pain {:.2} blood {:.2} awake {:.2} air {:.2} limp {:.2?} hand {:.2?}", t as f32 / HZ as f32, p.state, p.center[0], p.center[1], p.center[2], g.choice(0), g.reason(0), h.pain, h.lost, h.wake, h.oxygen, h.limp, g.tended(0));
        }
    });
}
/// What a viewer reads in the first moments: trunk and head bowed ahead, turned and leaning to
/// the left, both arms raised, both knees bent, in degrees, and the hips in cm. All against the
/// moment of the hit, but for the knees.
fn moments(only: &str, side: usize) {
    const AT: [f32; 9] = [0.05, 0.1, 0.15, 0.2, 0.3, 0.45, 0.6, 0.8, 1.2];
    let turn = |q: [f32; 4], v: [f32; 3]| {
        let [x, y, z, w] = q;
        let c = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let t = c([x, y, z], v).map(|k| 2. * k);
        let u = c([x, y, z], t);
        [0, 1, 2].map(|k| v[k] + w * t[k] + u[k])
    };
    let facing = PI / 2. + (side as f32 - 7.5) * 0.05;
    // Left, up, ahead.
    let seen = |v: [f32; 3]| [v[0] * facing.cos() - v[2] * facing.sin(), v[1], v[0] * facing.sin() + v[2] * facing.cos()];
    println!("{:<6}{}", "s", ["tr.bend", "tr.turn", "tr.side", "nod", "l arm", "r arm", "l elbow", "r elbow", "l knee", "r knee", "hip y", "hip fwd"].map(|n| format!("{n:>9}")).concat());
    for s in scenes().iter().filter(|s| s.name.contains(only)) {
        println!("{}", s.name);
        let hit = s.acts.iter().find(|a| matches!(a.1, Hit(..) | At(..))).unwrap().0;
        let mut first = None;
        play(s, side, |t, g| {
            let after = (t as f32 - (hit * HZ as f32).floor()) / HZ as f32;
            let p = g.snapshot(0).parts;
            let axis = |i: usize, v| seen(turn(p[i].rotation, v));
            let (up, ahead, head) = (axis(CHEST, [0., 1., 0.]), axis(CHEST, [0., 0., 1.]), axis(HEAD, [0., 1., 0.]));
            let between = |a: usize, b: usize| {
                let (a, b) = (axis(a, [0., 1., 0.]), axis(b, [0., 1., 0.]));
                (0..3).map(|k| a[k] * b[k]).sum::<f32>().clamp(-1., 1.).acos()
            };
            // Ahead of the body, below 0 behind it.
            let raised = |i: usize| {
                let v = axis(i, [0., 1., 0.]);
                v[1].clamp(-1., 1.).acos().copysign(-v[2])
            };
            let hips = seen(p[PELVIS].position);
            let now = [
                up[2].atan2(up[1]), ahead[0].atan2(ahead[2]), up[0].atan2(up[1]), head[2].atan2(head[1]), raised(LEFT_ARM), raised(RIGHT_ARM),
                between(LEFT_ARM, LEFT_ARM + 1), between(RIGHT_ARM, RIGHT_ARM + 1), between(LEFT_LEG, LEFT_LEG + 1), between(RIGHT_LEG, RIGHT_LEG + 1),
            ].map(f32::to_degrees);
            let now: Vec<f32> = now.into_iter().chain([hips[1] * 100., hips[2] * 100.]).collect();
            if after < 0. || first.is_none() {
                first = Some(now);
            } else if AT.iter().any(|a| (a - after).abs() < 0.5 / HZ as f32) {
                let from = first.as_ref().unwrap();
                println!("{after:<6.2}{}", now.iter().enumerate().map(|(k, n)| format!("{:>9.0}", n - if (4..10).contains(&k) { 0. } else { from[k] })).collect::<String>());
            }
        });
    }
}
/// How it walks: speed, seconds each foot carries alone, how far the trunk leans over.
fn limp(harm: f32) {
    let rows = each(16, |side| {
        let mut out = [[0f32; 8]; 2];
        for (n, harm) in [0., harm].into_iter().enumerate() {
            let mut g = begin(side);
            if harm > 0. {
                let part = LEFT_LEG;
                let at = g.snapshot(0).parts[part].position;
                g.strike(0, part, at, [-1., 0., 0.], Weapon { momentum: 0.01, seconds: 0., harm, bleeds: 0., stuns: 0., pierces: true, deep: 0., hole: 0., edge: 0. }, 1.).unwrap();
                (0..12 * HZ).for_each(|_| g.step());
            }
            act(&mut g, Walk(1.2), side);
            let r = &mut out[n];
            let mut from = [0.; 3];
            for t in 0..10 * HZ {
                g.step();
                let s = g.snapshot(0);
                if t == 3 * HZ {
                    from = s.center;
                }
                if !on(&g) {
                    r[7] = 1.;
                    break;
                }
                if t > 3 * HZ {
                    let [l, a] = [LEFT_FOOT, RIGHT_FOOT].map(|i| s.parts[i].grounded);
                    if l && !a {
                        r[0] += 1. / HZ as f32;
                    }
                    if a && !l {
                        r[1] += 1. / HZ as f32;
                    }
                    r[2] = (s.center[0] - from[0]).hypot(s.center[2] - from[2]) / (t - 3 * HZ) as f32 * HZ as f32;
                    // Over to the left is positive.
                    let [x, y, z, w] = s.parts[CHEST].rotation;
                    let up = [2. * (x * y - z * w), 2. * (y * z + x * w)];
                    let f = PI / 2. + (side as f32 - 7.5) * 0.05;
                    let lean = (up[0] * f.cos() - up[1] * f.sin()).to_degrees();
                    (r[3], r[4]) = (r[3].max(lean), r[4].min(lean));
                }
            }
        }
        out
    });
    for (n, name) in ["sound", "hurt"].iter().enumerate() {
        let mean = |j: usize| rows.iter().map(|r| r[n][j]).sum::<f32>() / 16.;
        println!("{name}: speed {:.2} m/s | alone on left {:.2} s, right {:.2} s | trunk left {:.0}°, right {:.0}° | falls {}", mean(2), mean(0), mean(1), mean(3), -mean(4), mean(7) * 16.);
    }
}
fn record(out: &str, only: &str) {
    let side: usize = std::env::var("SIDE").map_or(7, |s| s.parse().unwrap());
    let all: Vec<Scene> = scenes().into_iter().filter(|s| s.name.contains(only)).collect();
    let trials = each(all.len(), |i| {
        let s = &all[i];
        let (mut frames, mut room) = (vec![], None);
        let struck = play(s, side, |t, g| {
            room.get_or_insert_with(|| g.room(0));
            if t % 2 == 1 {
                let s = g.snapshot(0);
                let nums: Vec<String> = s.parts.iter().flat_map(|p| p.position.into_iter().chain(p.rotation)).map(|x| format!("{}", (x * 1e4).round() as i32)).collect();
                frames.push(format!("[{},[{}]]", s.state as u8, nums.join(",")));
            }
        });
        let arrows: Vec<_> = struck.iter().map(|(t, [x, y, z, a, b, c])| format!("[{},{x},{y},{z},{a},{b},{c}]", t / 2)).collect();
        format!("{{\"name\":\"{}\",\"arrows\":[{}],\"bodies\":[{{\"room\":{:?},\"frames\":[{}]}}]}}", s.name, arrows.join(","), room.unwrap(), frames.join(","))
    });
    std::fs::write(out, format!("[{}]", trials.join(","))).unwrap();
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("record") => record(&args[1], args.get(2).map_or("", |s| s)),
        Some("trace") => trace(&args[1], args[2].parse().unwrap()),
        Some("moments") => moments(args.get(1).map_or("", |s| s), args.get(2).map_or(7, |s| s.parse().unwrap())),
        Some("limp") => limp(args.get(1).map_or(0.45, |s| s.parse().unwrap())),
        name => table(name.unwrap_or("")),
    }
}
