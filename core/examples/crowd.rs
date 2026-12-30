//! Bodies that run into each other, fall over each other and lie on each other, `World::crowd`.
//!   crowd                         every scene from 16 sides, what became of it
//!   crowd record OUT.json [NAME]  the scenes, as JSON
//!   crowd trace NAME SIDE         one of them, every 0.2 s
//!   crowd speed                   time for one body, two apart, two touching, up to 16
//! NET=web/getup-net.bin gets up with the network. CATCHES=0 without `World::catches`.
use yatmaz_core::{World, HZ, Person, State, build::Build, rig::*};
use std::{f32::consts::PI, sync::atomic::{AtomicUsize, Ordering::Relaxed}, time::Instant};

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
#[derive(Clone, Copy, PartialEq)]
enum Do {
    /// Push a body, in N s for its weight: who, which way in radians, how hard.
    Push(usize, f32, f32),
    /// Knock somebody out for good.
    Out(usize),
    /// Walk this way at this speed.
    Walk(usize, f32, f32),
    /// A blow: whom, at which part, how far over its middle, which way, how hard, seconds.
    Blow(usize, usize, f32, f32, f32, f32),
}
use Do::*;
struct Scene {
    name: &'static str,
    people: Vec<Person>,
    /// Second and what happens.
    acts: Vec<(f32, Do)>,
    seconds: f32,
}
fn person(x: f32, z: f32, facing: f32) -> Person {
    Person { at: [x, z], facing, ..Person::default() }
}
fn heavy(p: Person, kilos: f32, fat: f32) -> Person {
    Person { build: Build::person(kilos, fat), ..p }
}
/// `side` of 16 turns whoever is run into and shifts the time, so that no two are alike.
fn scenes(side: usize) -> Vec<Scene> {
    let turn = side as f32 * PI / 8.;
    // APART=1 moves everybody out of reach, for what the others have to do with it.
    let apart = if std::env::var_os("APART").is_some() { 6. } else { 0. };
    let late = 0.3 + side as f32 * 0.041;
    let e = PI / 2.;
    let mut all = vec![
        Scene { name: "pushed one hits the other", people: vec![person(0., 0., e), person(0.75, 0., turn)],
            acts: vec![(late, Push(0, e, 90.))], seconds: 14. },
        Scene { name: "hard push topples the other", people: vec![person(0., 0., e), person(0.75, 0.05, turn)],
            acts: vec![(late, Push(0, e, 160.))], seconds: 20. },
        Scene { name: "walks into somebody standing", people: vec![person(0., 0., e), person(1.8, 0.05, turn)],
            acts: vec![(late, Walk(0, e, 1.2)), (late + 5., Walk(0, e, 0.))], seconds: 12. },
        Scene { name: "two walk into each other", people: vec![person(0., 0., e), person(3., 0.12, -e)],
            acts: vec![(late, Walk(0, e, 1.2)), (late, Walk(1, -e, 1.2)), (late + 4., Walk(0, e, 0.)), (late + 4., Walk(1, -e, 0.))], seconds: 12. },
        Scene { name: "trips over somebody lying", people: vec![person(0., 0., e), person(1.9, 0.7, 0.2 * (side % 4) as f32)],
            acts: vec![(0., Push(1, PI, 170.)), (0.3, Out(1)), (0.7 + late * 0.3, Walk(0, e, 1.2)), (7., Walk(0, e, 0.))], seconds: 20. },
        Scene { name: "fall on top of each other", people: vec![person(0., 0., e), person(0.6, 0.02, turn)],
            acts: vec![(late, Push(1, e, 120.)), (late + 0.35, Push(0, e, 165.))], seconds: 25. },
        Scene { name: "caught under 180 kg", people: vec![heavy(person(0., 0., e), 180., 0.47), person(0.75, 0., turn)],
            acts: vec![(late, Push(1, e, 130.)), (late + 0.35, Push(0, e, 165.))], seconds: 30. },
        Scene { name: "domino", people: (0..5).map(|i| person(i as f32 * 0.6, 0.03 * (i % 2) as f32, e)).collect(),
            acts: vec![(late, Push(0, e, 165.))], seconds: 20. },
        // Blows from outside, from all sides: `turn` is where the person looks.
        Scene { name: "punch to the head", people: vec![person(0., 0., turn)], acts: vec![(late, Blow(0, HEAD, 0., e, 18., 0.02))], seconds: 9. },
        Scene { name: "club on the shoulder", people: vec![person(0., 0., turn)], acts: vec![(late, Blow(0, LEFT_ARM, 0.08, e, 35., 0.01))], seconds: 9. },
        Scene { name: "kick to the hips", people: vec![person(0., 0., turn)], acts: vec![(late, Blow(0, PELVIS, 0., e, 70., 0.06))], seconds: 9. },
        Scene { name: "club on the knee", people: vec![person(0., 0., turn)], acts: vec![(late, Blow(0, LEFT_LEG + 1, 0.15, e, 30., 0.01))], seconds: 9. },
        // From behind and a little across, so that no two are alike.
        Scene { name: "behind both knees", people: vec![person(0., 0., e + (side as f32 - 7.5) * 0.06)],
            acts: vec![(late, Blow(0, LEFT_LEG + 1, 0.2, e, 40., 0.1)), (late, Blow(0, RIGHT_LEG + 1, 0.2, e, 40., 0.1))], seconds: 9. },
        Scene { name: "behind one knee", people: vec![person(0., 0., e + (side as f32 - 7.5) * 0.06)],
            acts: vec![(late, Blow(0, LEFT_LEG + 1, 0.2, e, 40., 0.1))], seconds: 9. },
        Scene { name: "long push on the chest", people: vec![person(0., 0., turn)], acts: vec![(late, Blow(0, CHEST, 0., e, 80., 0.3))], seconds: 9. },
        Scene { name: "struck while walking", people: vec![person(0., 0., turn)],
            acts: vec![(late, Walk(0, turn, 1.2)), (late + 2.5, Blow(0, CHEST, 0.1, e, 50., 0.03)), (late + 6., Walk(0, turn, 0.))], seconds: 12. },
        Scene { name: "kicked into the one behind", people: vec![person(0., 0., -e), person(0.8, 0.04, turn)],
            acts: vec![(late, Blow(0, CHEST, 0., e, 150., 0.08))], seconds: 20. },
    ];
    for s in &mut all {
        for (i, p) in s.people.iter_mut().enumerate().filter(|_| apart > 0.) {
            // From all sides: the same push from the same side always falls the same way.
            (p.at[1], p.facing) = (p.at[1] + apart * i as f32, turn + i as f32);
        }
    }
    all
}
fn shove(g: &mut World, id: usize, way: f32, j: f32) {
    let (x, z) = way.sin_cos();
    let j = j * g.kilos(id) / 77.4;
    // In two halves, one call takes no more than 165 N s of a normal body.
    for _ in 0..2 {
        g.perturb(id, CHEST, [0., 0.05, 0.], [x * j / 2., 0., z * j / 2.]);
    }
}
/// Where it struck and which way, for a blow.
fn act(g: &mut World, what: Do) -> Option<[f32; 6]> {
    match what {
        Push(id, way, j) => shove(g, id, way, j),
        Out(id) => g.incapacitate(id, true),
        Walk(id, way, v) => g.walk(id, [way.sin() * v, way.cos() * v]),
        Blow(id, part, up, way, j, seconds) => {
            let c = g.snapshot(id).parts[part].position;
            let (x, z) = way.sin_cos();
            // Something else of the same body may be in the way, an arm before the hip.
            let hit = g.first_hit([c[0] - x * 0.6, c[1] + up, c[2] - z * 0.6], [x, 0., z], 1., None).expect("somebody in the way");
            assert!(g.blow(hit.id, hit.part, hit.at, [x * j, 0., z * j], seconds));
            return Some([hit.at[0], hit.at[1], hit.at[2], x, 0., z]);
        }
    }
    None
}
fn begin(s: &Scene) -> World {
    let mut g = World::crowd(&s.people).unwrap();
    let net = std::env::var("NET").ok().map(|f| std::fs::read(f).unwrap());
    for id in 0..s.people.len() {
        g.catches(id, std::env::var("CATCHES").map_or(true, |s| s != "0"));
        if let Some(net) = &net {
            g.taught(id, net).unwrap();
        }
    }
    g
}
fn play(s: &Scene, mut see: impl FnMut(u32, &World)) -> Vec<(u32, [f32; 6])> {
    let (mut g, mut struck) = (begin(s), vec![]);
    for t in 0..(s.seconds * HZ as f32) as u32 {
        for (_, a) in s.acts.iter().filter(|a| (a.0 * HZ as f32) as u32 == t) {
            struck.extend(act(&mut g, *a).map(|h| (t, h)));
        }
        g.step();
        see(t, &g);
    }
    struck
}
fn table(only: &str) {
    let sides: usize = std::env::var("SIDES").map_or(16, |s| s.parse().unwrap());
    let names: Vec<_> = scenes(0).iter().filter(|s| s.name.contains(only)).map(|s| (s.name, s.people.len())).collect();
    let again = AtomicUsize::new(0);
    let runs = each(names.len() * sides, |i| {
        let s = &scenes(if sides > 16 { i % sides } else { i % sides * 16 / sides }).into_iter().find(|s| s.name == names[i / sides].0).unwrap();
        let n = s.people.len();
        // Fell, stood in the end, times down, touched somebody, most weight on it, seconds down,
        // seconds since a touch, the most a knee bent in 0.8 s, in degrees.
        let mut r = vec![[0f32; 8]; n];
        let mut up = vec![true; n];
        play(s, |t, g| {
            for [a, b] in g.touching() {
                (r[a][3], r[b][3], r[a][6], r[b][6]) = (1., 1., 0., 0.);
            }
            for id in 0..n {
                let on = matches!(g.snapshot(id).state, State::Standing | State::Stumbling);
                if up[id] && !on {
                    if r[id][0] > 0. && r[id][6] < 1. {
                        again.fetch_add(1, Relaxed);
                    }
                    r[id][0] = 1.;
                    r[id][2] += 1.;
                }
                up[id] = on;
                r[id][1] = f32::from(on);
                r[id][5] += f32::from(!on) / HZ as f32;
                r[id][6] += 1. / HZ as f32;
                r[id][4] = r[id][4].max(g.piled(id)[0]);
                let after = t as f32 / HZ as f32 - s.acts[0].0;
                if (0. ..0.8).contains(&after) {
                    let long = |i: usize| {
                        let [x, y, z, w] = g.snapshot(id).parts[i].rotation;
                        [2. * (x * y - z * w), 1. - 2. * (x * x + z * z), 2. * (y * z + x * w)]
                    };
                    for leg in [LEFT_LEG, RIGHT_LEG] {
                        let (a, b) = (long(leg), long(leg + 1));
                        let bent = (0..3).map(|k| a[k] * b[k]).sum::<f32>().clamp(-1., 1.).acos().to_degrees();
                        r[id][7] = r[id][7].max(bent);
                    }
                }
                let c = g.snapshot(id).center;
                assert!(c.iter().all(|x| x.is_finite()) && c[1] > 0. && c[1] < 1.6, "{} {i} {t} {c:?}", s.name);
            }
        });
        r
    });
    println!("{sides} trials, for each body: touched / fell / stands at the end | falls | heaviest load on it (median) | time on the floor");
    for (k, (name, n)) in names.iter().enumerate() {
        println!("{name}");
        for id in 0..*n {
            let mine: Vec<_> = runs[k * sides..][..sides].iter().map(|r| r[id]).collect();
            let sum = |j: usize| mine.iter().map(|r| r[j]).sum::<f32>();
            let mut most: Vec<_> = mine.iter().map(|r| r[4]).collect();
            most.sort_by(f32::total_cmp);
            println!("  {id}: {:>2} / {:>2} / {:>2} | {:>2} | {:.0} N | {:.1} s | knee {:.0}°", sum(3), sum(0), sum(1), sum(2), most[sides / 2], sum(5) / sides as f32, sum(7) / sides as f32);
        }
    }
    println!("falls again right after touching: {}", again.into_inner());
}
fn trace(name: &str, side: usize) {
    let s = scenes(side).into_iter().find(|s| s.name.contains(name)).unwrap();
    play(&s, |t, g| {
        if t % (HZ / 5) == 0 {
            let who: Vec<_> = (0..s.people.len())
                .map(|id| {
                    let s = g.snapshot(id);
                    let [a, b] = g.piled(id);
                    format!("{:>9?} {:>5.2},{:.2},{:>5.2} above {a:>4.0} below {b:>4.0} {:?}", s.state, s.center[0], s.center[1], s.center[2], g.choice(id))
                })
                .collect();
            println!("{:>5.1} {}", t as f32 / HZ as f32, who.join(" | "));
        }
    });
}
/// All bodies of a scene in one picture, 60 a second.
fn record(out: &str, only: &str) {
    let side: usize = std::env::var("SIDE").map_or(0, |s| s.parse().unwrap());
    let all: Vec<Scene> = scenes(side).into_iter().filter(|s| s.name.contains(only)).collect();
    let trials = each(all.len(), |i| {
        let s = &all[i];
        let mut frames: Vec<Vec<String>> = vec![vec![]; s.people.len()];
        let mut rooms = vec![];
        let struck = play(s, |t, g| {
            if t == 0 {
                rooms = (0..s.people.len()).map(|id| g.room(id)).collect();
            }
            if t % 2 == 1 {
                for (id, f) in frames.iter_mut().enumerate() {
                    let s = g.snapshot(id);
                    let nums: Vec<String> = s.parts.iter().flat_map(|p| p.position.into_iter().chain(p.rotation)).map(|x| format!("{}", (x * 1e4).round() as i32)).collect();
                    f.push(format!("[{},[{}]]", s.state as u8, nums.join(",")));
                }
            }
        });
        let bodies: Vec<_> = frames.iter().zip(&rooms).map(|(f, r)| format!("{{\"room\":{r:?},\"frames\":[{}]}}", f.join(","))).collect();
        let arrows: Vec<_> = struck.iter().map(|(t, [x, y, z, a, b, c])| format!("[{},{x},{y},{z},{a},{b},{c}]", t / 2)).collect();
        format!("{{\"name\":\"{}\",\"arrows\":[{}],\"bodies\":[{}]}}", s.name, arrows.join(","), bodies.join(","))
    });
    std::fs::write(out, format!("[{}]", trials.join(","))).unwrap();
}
/// Milliseconds for one picture at 60 Hz, two ticks, on one core.
fn speed() {
    println!("one frame (2 ticks), one core, ms: mean / slowest 1%");
    let time = |g: &mut Vec<World>, seconds: u32, mut each: Box<dyn FnMut(u32, &mut Vec<World>)>| {
        let mut ms = vec![];
        for n in 0..seconds * 60 {
            each(n, g);
            let t = Instant::now();
            for g in g.iter_mut() {
                g.step();
                g.step();
            }
            ms.push(t.elapsed().as_secs_f64() * 1e3);
        }
        let mean = ms.iter().sum::<f64>() / ms.len() as f64;
        ms.sort_by(f64::total_cmp);
        format!("{mean:.2} / {:.2}", ms[ms.len() * 99 / 100])
    };
    let row = |n: usize, gap: f32| -> Vec<Person> {
        let side = (n as f32).sqrt().ceil() as usize;
        (0..n).map(|i| person((i % side) as f32 * gap, (i / side) as f32 * gap, i as f32)).collect()
    };
    for n in [1, 2, 4, 8, 16] {
        let push = |hard: f32| move |t: u32, g: &mut Vec<World>| {
            // Everybody once in the first four seconds, toward the middle.
            if t % 15 == 0 && (t / 15) < 16 {
                let i = (t / 15) as usize;
                let many = g.len() > 1;
                let (w, id) = if many { (i, 0) } else { (0, i) };
                if hard > 0. && i < n {
                    shove(&mut g[w], id, i as f32 * 2.4, hard);
                }
            }
        };
        let own = || row(n, 5.).iter().map(|p| World::crowd(std::slice::from_ref(p)).unwrap()).collect::<Vec<_>>();
        println!(
            "{n:>3} bodies | standing: worlds of their own {}, one world apart {}, side by side {} | pushed and falling: own {}, one apart {}, in a heap {}",
            time(&mut own(), 4, Box::new(push(0.))),
            time(&mut vec![World::crowd(&row(n, 5.)).unwrap()], 4, Box::new(push(0.))),
            time(&mut vec![World::crowd(&row(n, 0.55)).unwrap()], 4, Box::new(push(0.))),
            time(&mut own(), 10, Box::new(push(140.))),
            time(&mut vec![World::crowd(&row(n, 5.)).unwrap()], 10, Box::new(push(140.))),
            time(&mut vec![World::crowd(&row(n, 0.55)).unwrap()], 10, Box::new(push(140.))),
        );
    }
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("record") => record(&args[1], args.get(2).map_or("", |s| s)),
        Some("trace") => trace(&args[1], args[2].parse().unwrap()),
        Some("speed") => speed(),
        // COUNT bodies GAP m apart at ease for five seconds, for a profiler.
        Some("still") => {
            let [n, gap] = ["COUNT", "GAP"].map(|k| std::env::var(k).unwrap().parse::<f32>().unwrap());
            let mut g = World::crowd(&(0..n as usize).map(|i| person(i as f32 * gap, 0., 0.)).collect::<Vec<_>>()).unwrap();
            #[cfg(target_arch = "x86_64")]
            if std::env::var_os("FTZ").is_some() {
                #[allow(deprecated)]
                unsafe { std::arch::x86_64::_mm_setcsr(std::arch::x86_64::_mm_getcsr() | 0x8040) };
            }
            let t = Instant::now();
            (0..5 * HZ).for_each(|_| g.step());
            println!("{:.2} ms, touching {:?}", t.elapsed().as_secs_f64() * 1e3 / 300., g.touching());
        }
        name => table(name.unwrap_or("")),
    }
}
