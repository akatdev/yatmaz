//! Walking on flat ground, `World::walk`.
//!   walk [SPEED m/s] [SECONDS]        one line every half second, then it stops
//!   walk table [500=0.5 ...]          a table of speeds for one set of knobs (`--features tune`)
//!   walk search ROUNDS [500=0.5 ...]  random search around those knobs (`--features tune`)
//!   walk trials [word]                starts, stops, turns, other bodies and pushes, 1 line each
//!   walk vary                         how much steps, arms and trunk differ from stride to stride
//!   RECORD=file.json NAME=normal      frames, as JSON
//!   WHO=old KILOS=110                 another character, a fat body of that weight
//!   TRACE=1                           every landing (`--features tune`)
use yatmaz_core::{World, HZ, State, mind::Persona, rig::*};

fn ready() -> World {
    let kilos = std::env::var("KILOS").ok().and_then(|k| k.parse().ok());
    let who = std::env::var("WHO").unwrap_or("normal".into());
    body(kilos.map(|k| (k, 0.42)), &who, 60)
}
type P = yatmaz_core::Part;
/// Where the axis of a part points.
fn axis(p: &P, v: [f32; 3]) -> [f32; 3] {
    let [x, y, z, w] = p.rotation;
    let t = [2. * (y * v[2] - z * v[1]), 2. * (z * v[0] - x * v[2]), 2. * (x * v[1] - y * v[0])];
    [
        v[0] + w * t[0] + y * t[2] - z * t[1],
        v[1] + w * t[1] + z * t[0] - x * t[2],
        v[2] + w * t[2] + x * t[1] - y * t[0],
    ]
}
/// Forward pitch in the plane of walking (along -X), in degrees.
fn pitch(p: &P) -> f32 {
    let up = axis(p, [0., 1., 0.]);
    (-up[0]).atan2(up[1]).to_degrees()
}
#[derive(Clone, Default, Debug)]
struct Walked {
    /// Seconds until it fell, or the whole time.
    stood: f32,
    speed: f32,
    /// Largest speed of the hips across the floor from one step to the next against the mean.
    drift: f32,
    /// Range of the height of the hips, in cm.
    bob: f32,
    /// Forward lean of the trunk: mean and range, in degrees.
    lean: [f32; 2],
    /// Knee: largest bend while it carries early, least bend later, largest in the air.
    knee: [f32; 3],
    /// Bend of the knee as the foot comes down, the mean.
    land: f32,
    /// Slip of loaded soles for each m walked, in cm.
    slip: f32,
    /// Seconds after the stop is asked until it stands still with both feet down.
    halt: f32,
    steps: u32,
    /// Largest pitch of the foot, heel up, while it still carries, in degrees.
    heel: f32,
    /// Share of the time with both feet on the floor.
    both: f32,
}
/// Time in which it gets to its speed, not measured.
const START: f32 = 3.;
fn walk(start: &World, speed: f32, time: f32) -> Walked {
    let mut g = start.branch();
    g.walk(1, [-speed, 0.]);
    let mut r = Walked { stood: time, ..Default::default() };
    let hz = HZ as f32;
    let (mut from, mut heights, mut leans) = ([0.; 3], vec![], vec![]);
    let mut knees: [Vec<(bool, f32, f32)>; 2] = Default::default();
    let mut old: Option<[[f32; 3]; 2]> = None;
    let end = (time * hz) as u32;
    let mut quiet = 0;
    for t in 0..end + 4 * HZ {
        if t == end {
            g.walk(1, [0.; 2]);
            let s = g.snapshot(1);
            r.speed = (from[0] - s.center[0]) / (time - START);
            r.steps = g.steps(1);
            r.drift = (s.center[2] - from[2]).abs();
            r.halt = 4.;
        }
        g.step();
        let s = g.snapshot(1);
        if s.state != State::Standing || s.parts[HEAD].position[1] < 1.2 {
            r.stood = t as f32 / hz;
            return r;
        }
        if t as f32 == START * hz {
            from = s.center;
        }
        if t > end {
            let calm = s.parts[LEFT_FOOT].grounded && s.parts[RIGHT_FOOT].grounded && {
                let v = old.map_or(1., |o| (s.center[0] - o[0][0]).hypot(s.center[2] - o[0][2]) * hz);
                v < 0.12
            };
            quiet = if calm { quiet + 1 } else { 0 };
            if quiet == HZ / 2 {
                r.halt = (t - end) as f32 / hz - 0.5;
            }
            old = Some([s.center, [0.; 3]]);
            continue;
        }
        let feet = [LEFT_FOOT, RIGHT_FOOT].map(|i| s.parts[i].position);
        if t as f32 >= START * hz {
            heights.push(s.parts[PELVIS].position[1] * 100.);
            leans.push(pitch(&s.parts[CHEST]));
            r.both += f32::from(s.parts[LEFT_FOOT].grounded && s.parts[RIGHT_FOOT].grounded);
            for (k, foot) in [LEFT_FOOT, RIGHT_FOOT].into_iter().enumerate() {
                let knee = pitch(&s.parts[foot - 1]) - pitch(&s.parts[foot - 2]);
                let down = s.parts[foot].grounded;
                knees[k].push((down, knee, s.parts[PELVIS].position[0] - s.parts[foot].position[0]));
                let tilt = axis(&s.parts[foot], [0., 0., 1.])[1].asin().to_degrees();
                if down {
                    r.heel = r.heel.max(-tilt);
                    if let Some(o) = old
                        && tilt.abs() < 5.
                    {
                        r.slip += (feet[k][0] - o[k][0]).hypot(feet[k][2] - o[k][2]) * 100.;
                    }
                }
            }
        }
        old = Some(feet);
    }
    let range = |v: &[f32]| v.iter().copied().fold(f32::MIN, f32::max) - v.iter().copied().fold(f32::MAX, f32::min);
    r.both /= heights.len() as f32;
    r.bob = range(&heights);
    r.lean = [leans.iter().sum::<f32>() / leans.len() as f32, range(&leans)];
    r.slip /= (r.speed * (time - START)).max(0.3);
    let lands: Vec<f32> = knees.iter().flat_map(|k| k.windows(2).filter(|w| !w[0].0 && w[1].0 && w[1].2 > 0.05).map(|w| w[1].1)).collect();
    r.land = lands.iter().sum::<f32>() / lands.len().max(1) as f32;
    // `ahead` is how far the hips are behind the foot, positive as the foot lies ahead.
    let all = || knees.iter().flatten();
    let most = |f: &dyn Fn(&(bool, f32, f32)) -> bool| all().filter(|k| f(k)).map(|k| k.1).fold(f32::MIN, f32::max);
    r.knee = [
        most(&|k| k.0 && k.2 > 0.05),
        all().filter(|k| k.0 && k.2 < 0. && k.2 > -0.2).map(|k| k.1).fold(f32::MAX, f32::min),
        most(&|k| !k.0),
    ];
    r
}
fn spread(v: &[f32]) -> (f32, f32) {
    let mean = v.iter().sum::<f32>() / v.len().max(1) as f32;
    (mean, (v.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / v.len().max(1) as f32).sqrt())
}
/// How alike the steps of one long walk are. For arms and trunk: the usual range of the
/// angle over a stride and how far single strides stray from the mean one, in degrees.
fn vary() {
    println!("body     speed step s (spread) length cm (spr.) width cm (spr.) l arm   r arm   trunk turn   trunk fwd  trunk side  head fwd  hip turn");
    for (b, who, name) in [(None, "normal", "normal"), (None, "old", "old"), (Some((110., 0.42)), "normal", "110 kg")] {
        for v in [0.7, 1., 1.3] {
            if std::env::var("ONLY").is_ok_and(|s| !s.split(',').any(|s| s == format!("{name} {v}"))) {
                continue;
            }
            let mut g = body(b, who, 60);
            g.walk(1, [-v, 0.]);
            let (mut strides, mut now): (Vec<Vec<[f32; 7]>>, Vec<[f32; 7]>) = (vec![], vec![]);
            let (mut times, mut longs, mut wides) = (vec![], vec![], vec![]);
            let mut last: Option<(usize, u32, [f32; 3])> = None;
            let mut from = [0.; 3];
            for t in 0..33 * HZ {
                g.step();
                let s = g.snapshot(1);
                if s.state != State::Standing {
                    println!("{name} {v}: fell at {:.1} s", t as f32 / HZ as f32);
                    break;
                }
                if t == 3 * HZ {
                    from = s.center;
                }
                for k in 0..2 {
                    let foot = &s.parts[LEFT_FOOT + 3 * k];
                    if t > 3 * HZ && foot.grounded && last.is_none_or(|l| l.0 != k && t - l.1 > 24 && foot.position[0] < l.2[0] - 0.05) {
                        if let Some((_, at, was)) = last {
                            times.push((t - at) as f32 / HZ as f32);
                            longs.push((was[0] - foot.position[0]) * 100.);
                            wides.push((was[2] - foot.position[2]).abs() * 100.);
                        }
                        last = Some((k, t, foot.position));
                        if k == 0 {
                            strides.push(std::mem::take(&mut now));
                        }
                    }
                }
                let chest = &s.parts[CHEST];
                let ahead = axis(chest, [0., 0., 1.]);
                now.push([
                    pitch(&s.parts[4]), pitch(&s.parts[7]),
                    ahead[2].atan2(-ahead[0]).to_degrees(),
                    pitch(chest),
                    axis(chest, [0., 1., 0.])[2].asin().to_degrees(),
                    pitch(&s.parts[HEAD]),
                    { let n = axis(&s.parts[PELVIS], [0., 0., 1.]); n[2].atan2(-n[0]).to_degrees() },
                ]);
                if t == 33 * HZ - 1 {
                    let speed = (from[0] - s.center[0]) / 30.;
                    // The first steps are for coming up to speed.
                    let ((a, x), (b, y), (c, z)) = (spread(&times[4..]), spread(&longs[4..]), spread(&wides[4..]));
                    print!("{name:7} {speed:4.2}  {a:.2} ({:.1}%)  {b:5.1} ({:.1}%)  {c:4.1} ({z:.1})", x / a * 100., y / b * 100.);
                    for n in 0..7 {
                        // Every stride at the same twenty moments.
                        let table: Vec<(f32, f32)> = (0..20).map(|i| spread(&strides[1..].iter().map(|s| s[i * s.len() / 20][n]).collect::<Vec<_>>())).collect();
                        let top = table.iter().map(|x| x.0).fold(f32::MIN, f32::max) - table.iter().map(|x| x.0).fold(f32::MAX, f32::min);
                        print!("  {top:4.1} ±{:.1}", table.iter().map(|x| x.1).sum::<f32>() / 20.);
                    }
                    println!();
                }
            }
        }
    }
}
/// What the game asks from second to second: from when, how fast and how many degrees to
/// the left of where it faces.
type Plan = Vec<(f32, f32, f32)>;
/// Seconds until it fell out of `time`, and the path over the floor, ahead and to the left.
fn follow(g: World, plan: &Plan, time: f32, push: Option<[f32; 3]>) -> (f32, [f32; 2]) {
    let (stood, way, _) = watch(g, plan, time, push);
    (stood, way)
}
/// Also how unsteady its speed was from the third second on, in m/s.
fn watch(mut g: World, plan: &Plan, time: f32, push: Option<[f32; 3]>) -> (f32, [f32; 2], f32) {
    let from = g.snapshot(1).center;
    let mut old = from;
    let mut speeds: Vec<f32> = vec![];
    let uneven = |v: &[f32]| {
        let mean = v.iter().sum::<f32>() / v.len().max(1) as f32;
        (v.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / v.len().max(1) as f32).sqrt()
    };
    let mut to = from;
    for t in 0..(time * HZ as f32) as u32 {
        for &(at, v, turn) in plan {
            if t == (at * HZ as f32) as u32 {
                let a = turn.to_radians();
                g.walk(1, [-v * a.cos(), v * a.sin()]);
            }
        }
        if t == 6 * HZ
            && let Some(p) = push
        {
            g.impulse(1, CHEST, [0.; 3], p);
        }
        g.step();
        let s = g.snapshot(1);
        to = s.center;
        if t % (HZ / 2) == 0 {
            if t >= 3 * HZ { speeds.push((to[0] - old[0]).hypot(to[2] - old[2]) * 2.); }
            old = to;
        }
        if s.state != State::Standing || s.parts[HEAD].position[1] < 1.2 {
            return (t as f32 / HZ as f32, [from[0] - to[0], to[2] - from[2]], uneven(&speeds));
        }
    }
    (time, [from[0] - to[0], to[2] - from[2]], uneven(&speeds))
}
fn body(b: Option<(f32, f32)>, who: &str, wait: u32) -> World {
    let mut g = World::new();
    if let Some((kilos, fat)) = b {
        assert!(g.build(1, &yatmaz_core::build::Build::person(kilos, fat)));
    }
    g.relax(1);
    g.hall(40.);
    for t in 0..3 * HZ + wait {
        if t == 2 * HZ {
            g.alone(1);
            g.persona(1, Persona::named(who).unwrap(), 1);
            g.untether(1);
            g.settles(1, true);
        }
        g.step();
    }
    g
}
/// How long a trial is watched, in s.
fn lasts(plan: &Plan) -> f32 {
    plan.last().map_or(0., |p| p.0 + 4.).max(13.)
}
fn trials(only: &str) {
    let go = |v: f32| vec![(0., v, 0.), (9., 0., 0.)];
    let mut list: Vec<(String, World, Plan, Option<[f32; 3]>)> = vec![];
    let normal = body(None, "normal", 60);
    for v in [0.4, 0.8, 1.2] {
        for wait in [0, 7, 13, 23, 37, 51, 77, 111] {
            list.push((format!("start {v}"), body(None, "normal", wait), go(v), None));
        }
        for n in 0..8 {
            let at = 0.4 + 0.37 * n as f32;
            list.push((format!("stop early {v}"), normal.branch(), vec![(0., v, 0.), (at, 0., 0.)], None));
        }
        for turn in [-150., -120., -90., -60., -45., -30., -15., 15., 30., 45., 60., 90., 120., 150., 180.] {
            list.push((format!("way {v}"), normal.branch(), vec![(0., v, turn), (9., 0., 0.)], None));
        }
        for (kilos, fat) in [(60., 0.15), (110., 0.15), (110., 0.42), (180., 0.47)] {
            list.push((format!("body {kilos} kg {fat} {v}"), body(Some((kilos, fat)), "normal", 60), go(v), None));
        }
        for who in ["old", "drunk"] {
            for wait in [0, 13, 37, 77] {
                list.push((format!("{who} {v}"), body(None, who, wait), go(v), None));
            }
        }
        for p in [15f32, 30., 60.] {
            for wait in [0, 13, 37] {
                let g = body(None, "normal", wait);
                for turn in (0..8).map(|n| (45. * n as f32).to_radians()) {
                    list.push((format!("push {p} {v}"), g.branch(), go(v), Some([p * turn.cos(), 0., p * turn.sin()])));
                }
            }
        }
    }
    // All around, as the page asks for it, and a stop.
    for (b, who) in [(None, "normal"), (None, "old"), (Some((110., 0.42)), "normal")] {
        let g = body(b, who, 60);
        for v in [0.3, 0.6, 1., 1.4] {
            for turn in (0..8).map(|n| 45. * n as f32) {
                list.push((format!("circle {who}{} {v}", b.map_or("", |_| " 110 kg")), g.branch(), vec![(0., v, turn), (10., 0., 0.)], None));
                if v > 0.3 && turn > 0. {
                    list.push((format!("bend {who}{} {v}", b.map_or("", |_| " 110 kg")), g.branch(), vec![(0., v, 0.), (3., v, turn), (10., 0., 0.)], None));
                }
            }
        }
    }
    for (b, name) in [(None, "normal"), (Some((110., 0.42)), "110 kg")] {
        let mut g = body(b, "normal", 60);
        assert!(g.carry(1, &[yatmaz_core::build::Load { part: CHEST, kilos: 20., at: [0., 0., -0.22] }]));
        for v in [0.6, 1., 1.3] {
            for turn in (0..16).map(|n| 10. + 22.5 * n as f32) {
                list.push((format!("bag {name} {v}"), g.branch(), vec![(0., v, turn), (10., 0., 0.)], None));
            }
        }
    }
    // Stopping at any moment of a step, also after a long walk.
    for (b, who, name) in [(None, "normal", "normal"), (None, "old", "old"), (Some((110., 0.42)), "normal", "110 kg")] {
        let g = body(b, who, 60);
        for n in 0..48 {
            let turn = 20. + 45. * (n % 8) as f32;
            list.push((format!("stop {name}"), g.branch(), vec![(0., [1., 1.4, 0.7][n % 3], turn), (8. + 0.13 * n as f32, 0., 0.)], None));
        }
    }
    list.push(("stop and go".into(), normal.branch(), vec![(0., 1., 0.), (4., 0., 0.), (6., 1., 0.), (9., 0., 0.), (9.5, 0.6, 0.), (11., 0., 0.)], None));
    list.push(("speed changes".into(), normal.branch(), vec![(0., 0.4, 0.), (3., 1.3, 0.), (7., 0.5, 0.), (10., 0., 0.)], None));
    list.push(("turn while walking".into(), normal.branch(), vec![(0., 1., 0.), (4., 1., 20.), (8., 1., -20.), (11., 0., 0.)], None));
    // Half a minute, long enough for the small differences between steps to add up.
    for (b, who, name) in [(None, "normal", "normal"), (None, "old", "old"), (Some((110., 0.42)), "normal", "110 kg")] {
        for v in [0.7, 1., 1.3] {
            for wait in 0..8 {
                list.push((format!("long {name} {v}"), body(b, who, 7 * wait), vec![(0., v, 0.), (27., 0., 0.)], None));
            }
        }
    }
    list.sort_by(|a, b| a.0.starts_with("bend").cmp(&b.0.starts_with("bend")));
    list.retain(|l| only.split(',').any(|o| l.0.contains(o)));
    let knobs = knobs();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(vec![]);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                set(&knobs);
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some((_, g, plan, push)) = list.get(i) else { return };
                    let r = follow(g.branch(), plan, lasts(plan), *push);
                    done.lock().unwrap().push((i, r));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|d| d.0);
    let mut rows: Vec<(&str, usize, usize, String)> = vec![];
    for (i, (stood, way)) in done {
        let name = list[i].0.as_str();
        if rows.last().is_none_or(|r| r.0 != name) {
            rows.push((name, 0, 0, String::new()));
        }
        let r = rows.last_mut().unwrap();
        r.1 += usize::from(stood >= lasts(&list[i].2));
        r.2 += 1;
        r.3 += &if stood < lasts(&list[i].2) { format!("  fell {stood:.1} s") } else if r.3.is_empty() { format!("  way {:.1}, {:+.1} m", way[0], way[1]) } else { String::new() };
    }
    rows.iter().for_each(|r| println!("{:<26} stands {}/{}{}", r.0, r.1, r.2, r.3));
}
const SPEEDS: [f32; 5] = [0.4, 0.7, 1., 1.2, 1.4];
fn all(start: &World) -> Vec<Walked> {
    let knobs = knobs();
    std::thread::scope(|s| {
        let runs: Vec<_> = SPEEDS
            .map(|v| {
                let knobs = knobs.clone();
                s.spawn(move || { set(&knobs); walk(start, v, 9.) })
            })
            .into_iter()
            .collect();
        runs.into_iter().map(|r| r.join().unwrap()).collect()
    })
}
/// What is left to be wished for. The numbers aimed at are those of people walking.
fn cost(v: f32, r: &Walked) -> f32 {
    let over = |x: f32, most: f32| (x - most).max(0.);
    let fell = if r.stood < 9. { 60. + 20. * (9. - r.stood) } else { over(r.halt, 1.2) * 8. };
    if r.stood < 9. {
        return fell;
    }
    fell + 60. * over((r.speed - v).abs(), 0.03)
        + 15. * over(r.drift, 0.1)
        + 2. * over(r.bob, 5.)
        + 3. * over(r.lean[1], 5.)
        // Who leans ahead and never gets off both feet looks old.
        + 3. * over((r.lean[0] - 2.5).abs(), 1.)
        + 150. * over(r.both, 0.4 - 0.1 * v)
        + 1.2 * over(r.knee[0], 19.)
        + 0.8 * over(r.land, 8.)
        + 0.9 * over(r.knee[1], 9.)
        + 0.3 * over((r.knee[2] - 60.).abs(), 5.)
        + 0.3 * over(18. + 10. * v - r.heel, 0.)
        + 2. * over(r.slip, 1.5)
}
#[cfg(feature = "tune")]
fn knobs() -> Vec<f32> { yatmaz_core::tune::KNOBS.with_borrow(Clone::clone) }
#[cfg(feature = "tune")]
fn set(k: &[f32]) { yatmaz_core::tune::KNOBS.with_borrow_mut(|v| *v = k.to_vec()) }
#[cfg(not(feature = "tune"))]
fn knobs() -> Vec<f32> { vec![] }
#[cfg(not(feature = "tune"))]
fn set(_: &[f32]) {}

fn table(start: &World) {
    println!("asked  speed stands slip side  bounce trunk mean/range knee landing/load/mid/air    heel   both feet stop steps  cost");
    for (v, r) in SPEEDS.into_iter().zip(all(start)) {
        println!(
            "{v:.1}    {:.2}  {:4.1}   {:4.1}  {:.2}  {:4.1}    {:+4.1} / {:4.1}       {:3.0} / {:3.0} / {:3.0} / {:3.0}        {:3.0}   {:.2}  {:.1}   {:3}   {:.0}",
            r.speed, r.stood, r.slip, r.drift, r.bob, r.lean[0], r.lean[1], r.land, r.knee[0], r.knee[1], r.knee[2], r.heel, r.both, r.halt, r.steps, cost(v, &r)
        );
    }
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let pairs: Vec<(usize, f32)> = args.iter().filter_map(|a| a.split_once('=')).map(|(k, v)| (k.parse().unwrap(), v.parse().unwrap())).collect();
    if !pairs.is_empty() {
        let mut k = vec![f32::NAN; 700];
        pairs.iter().for_each(|&(i, v)| k[i] = v);
        set(&k);
    }
    let start = ready();
    match args.first().map(String::as_str) {
        Some("trials") => return trials(args.get(1).filter(|a| !a.contains('=')).map_or("", |a| a)),
        Some("table") => return table(&start),
        Some("vary") => return vary(),
        #[cfg(feature = "tune")]
        Some("search") => return search(&start, args[1].parse().unwrap(), &pairs),
        _ => {}
    }
    let arg = |n: usize, d: f32| args.get(n).and_then(|a| a.parse().ok()).unwrap_or(d);
    let (speed, time) = (arg(0, 1.2), arg(1, 4.));
    let mut g = start;
    g.walk(1, [-speed, 0.]);
    let mut frames = vec![];
    let mut last = g.snapshot(1).center;
    for t in 1..=((time + 3.) * HZ as f32) as u32 {
        if t == (time * HZ as f32) as u32 {
            g.walk(1, [0.; 2]);
        }
        g.step();
        let s = g.snapshot(1);
        if t.is_multiple_of(2) {
            let v: Vec<String> = s.parts.iter().flat_map(|p| p.position.into_iter().chain(p.rotation)).map(|x| format!("{:.0}", x * 1e4)).collect();
            frames.push(format!("[{},[{}],[]]", s.state as u8, v.join(",")));
        }
        if t.is_multiple_of(HZ / 2) {
            println!(
                "{:4.1} s  speed {:.2}  side {:+.2}  height {:.2}  steps {}  balance {:.2}  {:?}",
                t as f32 / HZ as f32, (last[0] - s.center[0]) * 2., s.center[2], s.parts[0].position[1], g.steps(1), s.balance, s.state
            );
            last = s.center;
        }
    }
    if let Ok(path) = std::env::var("RECORD") {
        std::fs::write(path, format!("[{{\"name\":\"{}\",\"layer\":[0,0],\"ways\":[{{\"room\":{:?},\"frames\":[{}]}}]}}]", std::env::var("NAME").unwrap_or(format!("walk {speed}")), g.room(1), frames.join(","))).unwrap();
    }
}

/// Knob, its value now and how far it may go.
#[cfg(feature = "tune")]
const RANGES: [(usize, f32, f32, f32); 50] = [
    (541, 0.003, 0., 0.09),
    (500, 0.4776, 0.42, 0.48),
    (501, 0.5799, 0.52, 0.6),
    (502, 0.0843, -0.02, 0.14),
    (503, 0.2, 0.12, 0.26),
    (504, 0.0407, 0., 0.12),
    (506, 0.2444, 0.12, 0.26),
    (508, 0.13, 0.13, 0.2),
    (509, 0.3378, 0., 0.5),
    (510, 0.7931, 0.4, 1.),
    (511, 0.8817, 0.86, 0.888),
    (512, 0.0504, 0., 0.12),
    (514, 0.0048, 0., 0.08),
    (515, 0.0, 0., 0.12),
    (521, 0.1846, 0., 0.6),
    (522, 1.2748, 0.3, 2.),
    (525, 400.0, 400., 4000.),
    (526, 190.5314, 150., 280.),
    (527, 71.2881, 20., 200.),
    (528, 5.2375, 0., 10.),
    (529, 2.4716, 0.6, 2.5),
    (518, -0.0379, -0.1, 0.06),
    (530, 10.6881, 0.2, 20.),
    (531, 0.2728, 0., 1.2),
    (532, 1.4, 0., 1.4),
    (585, 1.0, 0., 1.),
    (553, 0.0215, 0.01, 0.04),
    (556, -0.1474, -0.2, 0.4),
    (557, 1.0266, 0.85, 1.05),
    (558, 0.8375, 0.6, 1.1),
    (577, 90.8289, 40., 160.),
    (535, 0.0112, 0., 0.12),
    (536, 0.2211, 0., 0.8),
    (505, 0.7409, 0.4, 0.9),
    (520, 0.2885, 0.2, 0.5),
    (628, 0.7706, 0., 1.),
    (583, 0.4917, 0.3, 0.5),
    (555, -0.034, -0.12, 0.03),
    (554, 0.4565, 0.1, 0.8),
    (623, 0.027, 0., 0.3),
    (598, -0.1596, -0.3, 0.6),
    (516, 0.0743, 0.03, 0.08),
    (587, 374.2335, 100., 1000.),
    (586, 659.6589, 200., 1200.),
    (576, 600.0, 600., 1600.),
    (568, 0.1001, 0., 0.2),
    (547, 0.0221, 0., 0.8),
    (630, 0.1571, 0., 0.2),
    (550, 0.0385, 0., 0.15),
    (563, 0.2422, 0., 0.6),
];
/// Hill climbing over `RANGES`. The seed is fixed, so it can be repeated.
#[cfg(feature = "tune")]
fn search(start: &World, turns: usize, pairs: &[(usize, f32)]) {
    use std::sync::Mutex;
    let base = {
        let mut k = vec![f32::NAN; 700];
        RANGES.iter().for_each(|r| k[r.0] = r.1);
        pairs.iter().for_each(|&(i, v)| k[i] = v);
        k
    };
    // Everyone walks with the same numbers, starts from other moments of standing, takes a
    // light push and goes round bends.
    let who = |b, who: &str| [0, 25, 61].map(|n| body(b, who, 60 + n));
    let (normal, heavy, old) = (who(None, "normal"), who(Some((110., 0.42)), "normal"), who(None, "old"));
    let mut list: Vec<(World, Plan, Option<[f32; 3]>, f32)> = vec![];
    for i in 0..3 {
        let g = [&normal[i], &heavy[i], &old[i]];
        let n = i as f32;
        for (b, v, last) in [(0, 0.65 + 0.12 * n, 18.), (1, 0.7 + 0.3 * n, 12.), (0, 1.05 + 0.15 * n, 12.), (2, 0.6 + 0.3 * n, 9.)] {
            list.push((g[b].branch(), vec![(0., v, 25. * n)], None, last));
        }
        // Weak legs have the hardest time coming to a halt.
        for k in 0..4 {
            let k = k as f32;
            list.push((g[2].branch(), vec![(0., [1., 1.4][i % 2], 20. + 45. * k + 90. * n), (4. + 0.41 * k + 0.13 * n, 0., 0.)], None, 9.));
        }
        let a = 0.7 + 2.1 * n;
        list.push((g[0].branch(), vec![(0., 1.2 - 0.25 * n, 0.)], Some([20. * a.cos(), 0., 20. * a.sin()]), 9.));
        list.push((g[0].branch(), vec![(0., 0.4 + 0.4 * n, 0.)], Some([-30. * a.cos(), 0., -30. * a.sin()]), 9.));
        list.push((g[2].branch(), vec![(0., 0.3, 70. + 90. * n), (10., 0., 0.)], None, 13.));
        list.push((g[2].branch(), vec![(0., 0.6, 0.), (3., 0.6, 45. + 90. * n), (10., 0., 0.)], None, 14.));
        list.push((g[1].branch(), vec![(0., 0.3, 20. + 100. * n), (10., 0., 0.)], None, 13.));
        list.push((g[1].branch(), vec![(0., 1.2 - 0.2 * n, 0.), (3., 1.2 - 0.2 * n, [90., -135., 60.][i])], None, 9.));
        list.push((g[0].branch(), vec![(0., 1.2 - 0.2 * n, [100., -80., 160.][i])], None, 9.));
    }
    // Stops counting as soon as it is worse than `most`.
    let total = |k: &[f32], most: f32| {
        set(k);
        let mut sum = 0.;
        for (n, (g, plan, push, last)) in list.iter().enumerate() {
            let (stood, _, rough) = watch(g.branch(), plan, *last, *push);
            if stood < *last { sum += 12. + 12. * (last - stood) / last; }
            if n % 15 < 4 { sum += 40. * rough; }
            // How it looks, in between.
            if n % 15 == 3 { let v = [0.7, 1., 1.3][n / 15]; sum += cost(v, &walk(start, v, 9.)).min(100.) * 0.5; }
            if sum > most { return sum; }
        }
        sum
    };
    let best = Mutex::new((total(&base, f32::MAX), base, 0));
    println!("start {:.0}", best.lock().unwrap().0);
    let turn = std::sync::atomic::AtomicUsize::new(0);
    let seed: u32 = std::env::var("SEED").map_or(1, |s| s.parse().unwrap());
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let n = turn.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if n >= turns { break; }
                let mut x = (n as u32 + 1).wrapping_mul(0x9e37_79b9) ^ seed.wrapping_mul(0x85eb_ca6b) | 1;
                let mut chance = || { x ^= x << 13; x ^= x >> 17; x ^= x << 5; (x >> 8) as f32 / (1 << 24) as f32 };
                (0..4).for_each(|_| { chance(); });
                let mut k = best.lock().unwrap().1.clone();
                let wide = [0.08, 0.2, 0.5][(chance() * 3.) as usize % 3];
                for &(i, _, lo, hi) in &RANGES {
                    if chance() < 0.25 {
                        k[i] = (k[i] + (chance() + chance() - 1.) * wide * (hi - lo)).clamp(lo, hi);
                    }
                }
                let most = best.lock().unwrap().0;
                let c = total(&k, most);
                let mut b = best.lock().unwrap();
                if c < b.0 {
                    *b = (c, k, n);
                    let set: Vec<String> = RANGES.iter().map(|r| format!("{}={:.4}", r.0, b.1[r.0])).collect();
                    println!("{n} {c:.0} {}", set.join(" "));
                }
            });
        }
    });
}
