//! Bodies of different weight, fat and muscle: do they stand, and what pushes them over?
//!   bodies trace        fingerprints of the normal body, to compare two versions
//!   bodies stand        thirty seconds without a push
//!   bodies push         share of pushes that end in a fall, 24 directions per strength
//!   bodies rise         who stands again fourteen seconds after the push
//!   bodies later        when each fallen body first stands again and stays up, within two
//!                       minutes. PUSH=110 pushes softer, SIDE=3 follows one fall,
//!                       TURN=11 shifts the directions, STANCE=1 with the balanced stance after rising
//!   bodies game         what the game counts: within 40 s after the push, who came up and
//!                       stood for 3 s, who stands at the end, and how soon the others fell again.
//!                       NET=web/getup-net.bin with the network, TELL=1 one line per fall
//!                       CLOCK=1 where the seconds go until it has stood for 3 s: lying before the
//!                       first try, getting its breath back, and each stage
//!   bodies frames 0 40  every tenth of a second of one fall as text,
//!                       from second 0 to 40. ONLY=4 SIDE=0 PUSH=150 pick the fall
//!   bodies roll         seconds a body needs from its back onto its front
//!   bodies loads        the normal body puts loads on and off while it stands and is pushed
//!   bodies speed        ms per tick, one body at a time
use yatmaz_core::{World, HZ, State, mind::Persona, rig::*};
use yatmaz_core::build::{Build, Load};

fn print(ready: impl Fn(&mut World)) -> u64 {
    let mut hash = 0xcbf29ce484222325_u64;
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
    for (a, j, pull) in [(0_f32, 50., 0.), (75., 75., 0.), (120., 180., 0.), (10., 185., 0.), (300., 160., 0.), (90., 0., 1.8)] {
        let mut g = start.branch();
        let (z, x) = a.to_radians().sin_cos();
        g.perturb(1, CHEST, [0., 0.075, 0.075], [x * j, 0., z * j]);
        g.carriage([x * pull, z * pull]);
        for _ in 0..9 * HZ {
            g.step();
            let s = g.snapshot(1);
            let n = s.parts.iter().flat_map(|p| p.position.into_iter().chain(p.rotation));
            for x in n.chain([s.state as u8 as f32, s.balance, s.rise]) {
                for b in x.to_bits().to_le_bytes() {
                    hash = (hash ^ u64::from(b)).wrapping_mul(0x100000001b3);
                }
            }
        }
    }
    hash
}

fn cast() -> Vec<(String, Build)> {
    if let Ok(which) = std::env::var("PARTS") {
        // Which part of a build does it? Weight alone, then with one thing more.
        let v: Vec<f32> = which.split(',').map(|x| x.parse().unwrap()).collect();
        let full = Build::person(v[0], v[1]);
        let none = Build { mass: full.mass, muscle: full.muscle, ..Build::default() };
        let only = |parts: &[usize]| {
            let mut b = none.clone();
            for &i in parts {
                (b.size[i], b.shift[i]) = (full.size[i], full.shift[i]);
            }
            b
        };
        return vec![
            ("weight only".into(), none.clone()),
            ("+center".into(), Build { center: full.center, ..none.clone() }),
            ("+legs".into(), only(&[10, 11, 13, 14])),
            ("+arms".into(), only(&[4, 5, 7, 8])),
            ("+pelvis".into(), only(&[0])),
            ("+waist".into(), only(&[1])),
            ("+chest".into(), only(&[2])),
            ("+trunk, center".into(), Build { center: full.center, ..only(&[0, 1, 2]) }),
        ];
    }
    let same = |k: f32| {
        let b = Build::default();
        Build { mass: b.mass.map(|m| m * k), muscle: k, ..b }
    };
    vec![
        ("77 normal".into(), Build::default()),
        ("60 thin".into(), Build::person(60., 0.12)),
        ("110 muscle".into(), Build::person(110., 0.12)),
        ("110 fat".into(), Build::person(110., 0.42)),
        ("180 fat".into(), Build::person(180., 0.47)),
        ("110 scaled".into(), same(110. / 77.4)),
        ("150 fat".into(), Build::person(150., 0.45)),
    ]
}
fn settled(b: &Build) -> World {
    let mut g = World::new();
    assert!(g.build(1, b));
    g.relax(1);
    for t in 0..9 * HZ / 2 {
        if t == 2 * HZ {
            g.alone(1);
            g.untether(1);
            g.settles(1, std::env::var("STANCE").is_ok_and(|v| v == "1"));
            if let Ok(file) = std::env::var("NET") {
                g.taught(1, &std::fs::read(file).unwrap()).unwrap();
            }
        }
        g.step();
    }
    g
}
fn up(g: &World) -> bool {
    matches!(g.snapshot(1).state, State::Standing | State::Stumbling)
}

fn rest(what: &str) {
    // ONLY=2,3 runs only these of the list.
    let mut cast = cast();
    if let Ok(only) = std::env::var("ONLY") {
        let mut n = 0..;
        cast.retain(|_| {
            let n = n.next().unwrap();
            only.split(',').any(|x| x.parse() == Ok(n))
        });
    }
    std::thread::scope(|scope| {
        let jobs: Vec<_> = cast.iter().map(|(name, b)| {
            scope.spawn(move || {
                let start = settled(b);
                let mut out = format!("{name:<11} {:5.1} kg muscle {:.2} |", start.kilos(1), b.muscle);
                let fall = |j: f32, k: u32, n: u32, secs: u32| {
                    let mut g = start.branch();
                    let (z, x) = (k as f32 * 360. / n as f32 + 4.).to_radians().sin_cos();
                    g.perturb(1, CHEST, [0., 0.075, 0.075], [x * j, 0., z * j]);
                    let mut fell = false;
                    for _ in 0..secs * HZ {
                        g.step();
                        fell |= !up(&g);
                        if fell && secs < 6 {
                            break;
                        }
                    }
                    (fell, up(&g))
                };
                match what {
                    "stand" => {
                        let mut g = start.branch();
                        let from = g.snapshot(1);
                        let mut when = None;
                        for t in 0..30 * HZ {
                            g.step();
                            if !up(&g) {
                                when.get_or_insert(t as f32 / HZ as f32);
                            }
                        }
                        let s = g.snapshot(1);
                        let feet = [LEFT_FOOT, RIGHT_FOOT].map(|i| s.parts[i].position);
                        out += &format!(
                            " at first {:?}, fell {when:?}, steps {}, slid {:.3} m, center {:.2} m, feet apart {:.2} m",
                            from.state,
                            g.steps(1),
                            (s.center[0] - from.center[0]).hypot(s.center[2] - from.center[2]),
                            s.center[1],
                            (feet[0][0] - feet[1][0]).hypot(feet[0][2] - feet[1][2])
                        );
                    }
                    "push" => {
                        let mut all = 0;
                        for j in [40., 55., 70., 85., 100., 120., 140., 160.] {
                            let n = (0..24).filter(|&k| fall(j, k, 24, 4).0).count();
                            out += &format!(" {j}:{n:2}");
                            all += n;
                        }
                        out += &format!(" | in all {all}/192");
                    }
                    "roll" => {
                        // Falls that end on the back: seconds until it lies on its front.
                        let mut when = vec![];
                        for n in 0..40 {
                            let mut g = start.branch();
                            let (z, x) = (n as f32 * 9. + 4.).to_radians().sin_cos();
                            let push: f32 = std::env::var("PUSH").ok().and_then(|x| x.parse().ok()).unwrap_or(150.);
                            let j = push * start.kilos(1) / 77.4;
                            g.perturb(1, CHEST, [0., 0.075, 0.075], [x * j, 0., z * j]);
                            let mut from = None;
                            for t in 0..18 * HZ {
                                g.step();
                                let s = g.snapshot(1);
                                let q = s.parts[2].rotation;
                                let up = 2. * (q[1] * q[2] - q[3] * q[0]);
                                if from.is_none() && s.state == State::Rising {
                                    if up < 0.4 {
                                        break;
                                    }
                                    from = Some(t);
                                }
                                if from.is_some() && s.rise >= 0.2 {
                                    break;
                                }
                                if let Some(f) = from && t - f > 10 * HZ {
                                    break;
                                }
                            }
                            if let Some(f) = from {
                                when.push(if g.snapshot(1).rise >= 0.2 { (g.tick() - start.tick() - f) as f32 / HZ as f32 } else { 99. });
                            }
                        }
                        when.sort_by(f32::total_cmp);
                        let ok = when.iter().filter(|w| **w < 99.).count();
                        let score = when.iter().map(|w| w.min(12.)).sum::<f32>() / when.len().max(1) as f32;
                        out += &format!(" on its back {}, turned {ok} score {score:.2} | {when:.1?}", when.len());
                    }
                    "game" => {
                        let num = |name: &str, usual: f32| std::env::var(name).ok().and_then(|x| x.parse().ok()).unwrap_or(usual);
                        let tell = std::env::var("TELL").is_ok();
                        let (mut falls, mut stood, mut last) = (0, 0, 0);
                        // How often it came up, and how many seconds later it fell again.
                        let (mut ups, mut again) = (0, vec![]);
                        let mut quick = 0.;
                        for n in 0..16 {
                            let mut g = start.branch();
                            let (z, x) = (n as f32 * 22.5 + num("TURN", 0.)).to_radians().sin_cos();
                            let j = num("PUSH", 150.) * start.kilos(1) / 77.4;
                            g.perturb(1, CHEST, [0., 0.075, 0.075], [x * j, 0., z * j]);
                            let (mut fell, mut since, mut done) = (false, 0, false);
                            let (mut story, mut path) = (String::new(), String::new());
                            let end = (num("SECONDS", 40.) * HZ as f32) as u32;
                            let clock = std::env::var("CLOCK").is_ok();
                            // BRIEF=1 stops there. Quicker, but "stands at the end" then means little.
                            let brief = std::env::var("BRIEF").is_ok();
                            // Name, ticks, and how far the chest faced up at its end.
                            let mut spans: Vec<(&str, u32, f32)> = vec![];
                            for t in 0..end {
                                g.step();
                                let now = up(&g);
                                if !now && since > 0 && fell {
                                    again.push(since as f32 / HZ as f32);
                                    story += &format!("-{:.1}", t as f32 / HZ as f32);
                                }
                                fell |= !now;
                                if now && since == 0 && fell {
                                    ups += 1;
                                    story += &format!(" +{:.1}", t as f32 / HZ as f32);
                                }
                                if tell && t % (HZ / 2) == 0 {
                                    // Every half second: down, how far it is up, standing.
                                    let s = g.snapshot(1);
                                    path.push(match s.state {
                                        State::Rising => char::from(b'0' + (s.rise * 5.).round().min(5.) as u8),
                                        _ if now => '|',
                                        _ => '.',
                                    });
                                }
                                if clock && fell && !done {
                                    let s = g.snapshot(1);
                                    let q = s.parts[CHEST].rotation;
                                    let what = match s.state {
                                        State::Rising => match (s.rise * 100.).round() as u32 {
                                            0 => "turning",
                                            20 => "sitting up",
                                            40 => "knees",
                                            60 => "step",
                                            _ => "lunge",
                                        },
                                        _ if now => "stand",
                                        _ if ups == 0 && !spans.iter().any(|x| x.0 == "turning" || x.0 == "sitting up") => "fall",
                                        _ => "breath",
                                    };
                                    if spans.last().is_none_or(|x| x.0 != what) {
                                        spans.push((what, 0, 0.));
                                    }
                                    let x = spans.last_mut().unwrap();
                                    (x.1, x.2) = (x.1 + 1, 2. * (q[1] * q[2] - q[3] * q[0]));
                                }
                                if brief && (done || !fell && t > 6 * HZ) {
                                    break;
                                }
                                since = if now { since + 1 } else { 0 };
                                if fell && !done && since == 3 * HZ {
                                    done = true;
                                    quick += (end - t) as f32 / end as f32;
                                }
                            }
                            falls += u32::from(fell);
                            stood += u32::from(done);
                            last += u32::from(fell && up(&g));
                            if clock && fell {
                                let line: String = spans.iter().map(|x| format!(" {}:{:.2}:{:.2}", x.0, x.1 as f32 / HZ as f32, x.2)).collect();
                                println!("CLOCK {} {n} {}{line}", num("PUSH", 150.), u8::from(done));
                            }
                            if tell && fell {
                                eprintln!("{name} side {n:2} {path}{story}");
                            }
                        }
                        let soon = |s: f32| again.iter().filter(|x| **x < s).count();
                        out += &format!(
                            " fell {falls}, stood 3 s {stood}, stands at the end {last}, got up {ups}, fell again within 1 s {} 3 s {} ever {}, early {quick:.1}",
                            soon(1.), soon(3.), again.len()
                        );
                    }
                    "later" => {
                        let one: Option<u32> = std::env::var("SIDE").ok().and_then(|x| x.parse().ok());
                        let last = std::env::var("SECONDS").ok().and_then(|x| x.parse().ok()).unwrap_or(120);
                        let mut when = vec![];
                        let mut falls = 0;
                        // Both feet in the air while it gets up: seconds, and falls where that lasts.
                        let (mut kicks, mut kicking) = (0, 0);
                        let turn: f32 = std::env::var("TURN").ok().and_then(|x| x.parse().ok()).unwrap_or(4.);
                        for n in (0..24).filter(|n| one.is_none_or(|o| o == *n)) {
                            let mut g = start.branch();
                            let (z, x) = (n as f32 * 15. + turn).to_radians().sin_cos();
                            let push: f32 = std::env::var("PUSH").ok().and_then(|x| x.parse().ok()).unwrap_or(150.);
                            let j = push * start.kilos(1) / 77.4;
                            g.perturb(1, CHEST, [0., 0.075, 0.075], [x * j, 0., z * j]);
                            let (mut fell, mut since, mut high) = (false, 0, 0);
                            for t in 0..last * HZ {
                                g.step();
                                fell |= !up(&g);
                                let s = g.snapshot(1);
                                if s.state == State::Rising && [LEFT_FOOT, RIGHT_FOOT].iter().all(|&i| s.parts[i].position[1] > 0.3) {
                                    high += 1;
                                }
                                if one.is_some() && t % HZ == 0 {
                                    let s = g.snapshot(1);
                                    eprintln!("  t{:.0} {:?} rise {:.2} worn {:.2}", t / HZ, s.state, s.rise, g.worn(1));
                                }
                                since = if up(&g) { since + 1 } else { 0 };
                                if since == 3 * HZ {
                                    if fell {
                                        when.push((t - 3 * HZ) as f32 / HZ as f32);
                                    }
                                    break;
                                }
                            }
                            falls += u32::from(fell);
                            kicks += high;
                            kicking += u32::from(high > HZ / 5);
                        }
                        when.sort_by(f32::total_cmp);
                        let by = |s: f32| when.iter().filter(|w| **w < s).count();
                        out += &format!(
                            " fell {falls}, up by 14 s {} 30 s {} 60 s {} 120 s {} | {when:.0?} | both feet in the air {:.1} s, in {kicking} falls",
                            by(14.), by(30.), by(60.), by(120.), kicks as f32 / HZ as f32
                        );
                    }
                    _ => {
                        let k = start.kilos(1) / 77.4;
                        let all: Vec<_> = (0..24).map(|n| fall(150. * k.min(1.3) , n, 24, 14)).filter(|f| f.0).collect();
                        out += &format!(" fell {}, got up {}", all.len(), all.iter().filter(|f| f.1).count());
                    }
                }
                out
            })
        }).collect();
        for j in jobs {
            println!("{}", j.join().unwrap());
        }
    });
}

fn main() {
    let what = std::env::args().nth(1).unwrap_or("stand".into());
    if what == "trace" {
        for (name, p) in [("normal", Persona::NORMAL), ("old", Persona::OLD), ("drunk", Persona::DRUNK)] {
            println!("{name} {:#x}", print(|g| g.persona(1, p, 7)));
        }
        println!("old way {:#x}", print(|g| g.sits_up(1, false)));
        return;
    }
    if what == "frames" {
        return frames();
    }
    if what == "loads" {
        return loads();
    }
        if what == "speed" {
        for (name, b) in cast() {
            let start = settled(&b);
            print!("{name:<11}");
            for j in [0., 185.] {
                let mut g = start.branch();
                g.perturb(1, CHEST, [0., 0.075, 0.075], [j * b.kilos() / 77.4, 0., 0.]);
                let t = std::time::Instant::now();
                (0..10 * HZ).for_each(|_| g.step());
                print!("  push {j}: {:.3} ms/tick", t.elapsed().as_secs_f64() * 1e3 / (10 * HZ) as f64);
            }
            println!();
        }
        return;
    }
    rest(&what);
}

fn frames() {
    let num = |name: &str, usual: f32| std::env::var(name).ok().and_then(|x| x.parse().ok()).unwrap_or(usual);
    let span: Vec<f32> = std::env::args().skip(2).map(|x| x.parse().unwrap()).collect();
    let mut g = settled(&cast()[num("ONLY", 4.) as usize].1);
    let (z, x) = num("DEGREES", num("SIDE", 0.) * 15. + num("TURN", 4.)).to_radians().sin_cos();
    let j = num("PUSH", 150.) * g.kilos(1) / 77.4;
    g.perturb(1, CHEST, [0., 0.075, 0.075], [x * j, 0., z * j]);
    println!("room {}", g.room(1).iter().flatten().map(|x| format!("{x:.3}")).collect::<Vec<_>>().join(" "));
    for t in 0..(span[1] * HZ as f32) as u32 {
        g.step();
        if t % num("EVERY", 12.) as u32 == 0 && t as f32 >= span[0] * HZ as f32 {
            let s = g.snapshot(1);
            print!("{:.1} {:.2} {}", t as f32 / HZ as f32, s.rise, s.state as u8);
            for v in s.parts.iter().flat_map(|p| p.position.iter().chain(&p.rotation)) {
                print!(" {v:.4}");
            }
            println!();
        }
    }
}

fn loads() {
    let at = |part, kilos, at| Load { part, kilos, at };
    let hands = |k: f32| vec![at(LEFT_FIST, k, [0., -0.1, 0.]), at(RIGHT_FIST, k, [0., -0.1, 0.])];
    let trials = [
        ("no load", vec![]),
        ("10 kg on the back", vec![at(CHEST, 10., [0., 0., -0.2])]),
        ("20 kg on the back", vec![at(CHEST, 20., [0., 0., -0.22])]),
        ("40 kg on the back", vec![at(CHEST, 40., [0., 0., -0.25])]),
        ("2x10 kg in hands", hands(10.)),
        ("2x25 kg in hands", hands(25.)),
        ("20 kg in one hand", vec![at(LEFT_FIST, 20., [0., -0.1, 0.])]),
        ("25 kg in arms", vec![at(WAIST, 25., [0., 0.05, 0.3])]),
    ];
    let start = settled(&Build::default());
    std::thread::scope(|scope| {
        let start = &start;
        let jobs = trials.map(|(name, l)| {
            scope.spawn(move || {
                let mut g = start.branch();
                assert!(g.carry(1, &l));
                let mut fell = None;
                for t in 0..10 * HZ {
                    g.step();
                    if !up(&g) {
                        fell.get_or_insert(t as f32 / HZ as f32);
                    }
                }
                let steps = g.steps(1);
                let mut off = g.branch();
                assert!(off.carry(1, &[]));
                (0..5 * HZ).for_each(|_| off.step());
                let mut out = format!("{name:<18} fell {fell:?}, steps {steps}, stands once put down {}, falls when pushed", up(&off));
                for j in [40., 60., 80., 100.] {
                    let n = (0..24).filter(|&k| {
                        let mut g = g.branch();
                        let (z, x) = (k as f32 * 15. + 4.).to_radians().sin_cos();
                        g.perturb(1, CHEST, [0., 0.075, 0.075], [x * j, 0., z * j]);
                        (0..4 * HZ).any(|_| { g.step(); !up(&g) })
                    });
                    out += &format!(" {j}:{:2}", n.count());
                }
                out
            })
        });
        for j in jobs {
            println!("{}", j.join().unwrap());
        }
    });
}
