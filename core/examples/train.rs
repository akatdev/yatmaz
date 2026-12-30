//! Offline PPO. Resume by specifying the same directory and a new total.
//! It goes on from `web/getup-net.bin`. `result.bin` is what comes out: the
//! mean of the last ten steps or so. `raw.bin` is the last step itself, for comparison only.
#[path = "train/ppo.rs"]
mod ppo;
#[path = "train/state.rs"]
mod state;
use yatmaz_core::{
    World, HZ, ReturnMeter, State,
    rig::CHEST,
    roll::RollNet,
    terrain::{Condition, Kind},
};
use ppo::{Facts, Learner, Sample};
use state::Progress;
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

const SEED: u64 = 2026122411;
const START: &str = "web/getup-net.bin";
const FALLS: usize = 512;
const REPEATS: usize = 4;
/// Every fourth step the network without noise and the one it started from fall on the same
/// falls, always the same ones, so that the numbers can be compared along the run.
const SCREEN: usize = 228;
const SCREENED: u64 = 4;
/// All of them from the first step on. Powder, Bog, ChestWater and Swim stay out, as
/// nobody stands up from the first two yet, and in the others
/// `swim.rs` moves the body, not the network.
const COURSE: [Kind; 38] = {
    use Kind::*;
    [
        Dry, Gravel, Water, Thin, Tired, Bus, Wet, Ramp, Grass, Strong, Boat, Beam, DrySand, Rocks,
        Mattress, ThinSnow, Loaded, Crate, Wall, Car, Crust, Leaves, Stair, Curb, Change, WetSand, LooseSlope, Split,
        Mud, Slabs, DeepMud, Snow, DeepWater, Steep, Ice, Fat, Stairs, DeepSnow,
    ]
};
/// Where the first network had learned nothing and it showed.
const WEAK: [Kind; 3] = [Kind::Snow, Kind::DeepSnow, Kind::Fat];
/// Deep snow is trained up to here, in m. In 80 trials nobody stood up from more than 0.5, so
/// beyond this there is no success to learn from. The exams go on to 1 m.
const DEEPEST: f32 = 0.6;
/// The exam ends after three seconds on its feet. Training looks on for five more.
const LOOK_ON: u32 = 5;
struct Run {
    start: Instant,
    deadline: Instant,
    workers: usize,
    until: u64,
    dir: PathBuf,
    from: PathBuf,
}
impl Run {
    fn parse() -> Self {
        let start = Instant::now();
        let mut deadline = None;
        let mut workers = 2;
        let mut until = u64::MAX;
        let mut dir = PathBuf::from("target/train");
        let mut from = PathBuf::from(START);
        let mut args = env::args().skip(1);
        while let Some(key) = args.next() {
            let value = args.next().expect("missing value");
            match key.as_str() {
                "--seconds" => deadline = Some(start + Duration::from_secs(value.parse().unwrap())),
                "--steps" => until = value.parse().unwrap(),
                "--workers" => workers = value.parse().unwrap(),
                "--dir" => dir = value.into(),
                "--start" => from = value.into(),
                _ => panic!("unknown option {key}"),
            }
        }
        let most = std::thread::available_parallelism().map_or(4, usize::from);
        assert!((1..=most.max(4)).contains(&workers));
        assert!(
            deadline.is_some() || until < u64::MAX,
            "--steps or --seconds needed"
        );
        let deadline = deadline.unwrap_or(start + Duration::from_secs(31536000));
        Self {
            start,
            deadline,
            until,
            workers,
            dir,
            from,
        }
    }
    fn label(&self, step: u64) -> String {
        if self.until == u64::MAX {
            format!("step={step}")
        } else {
            format!("step={step}/{}", self.until)
        }
    }
    fn stop(&self) -> bool {
        // Leave time to join, flush the last summary and exit.
        Instant::now() + Duration::from_secs(1) >= self.deadline
    }
    fn map<T: Send>(&self, n: usize, f: impl Fn(usize) -> Option<T> + Sync) -> Option<Vec<T>> {
        let next = AtomicUsize::new(0);
        let rows = Mutex::new((0..n).map(|_| None).collect::<Vec<_>>());
        let work = || {
            while !self.stop() {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= n {
                    break;
                }
                let Some(row) = f(i) else { break };
                rows.lock().unwrap()[i] = Some(row);
            }
        };
        // Count the main thread as one worker.
        std::thread::scope(|s| {
            for _ in 1..self.workers {
                s.spawn(&work);
            }
            work();
        });
        rows.into_inner().unwrap().into_iter().collect()
    }
}

// SplitMix64. Streams for validation, training and exploration are separate.
struct Rng(u64);
impl Rng {
    fn new(seed: u64, generation: u64, index: usize) -> Self {
        let mut rng = Self(seed ^ generation.rotate_left(32) ^ index as u64);
        Self(rng.next())
    }
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / 16777216.
    }

    fn shuffle(&mut self, order: &mut [usize]) {
        for i in (1..order.len()).rev() {
            order.swap(i, self.next() as usize % (i + 1));
        }
    }
    fn normal(&mut self) -> f32 {
        (-2. * (1. - self.unit()).ln()).sqrt() * (std::f32::consts::TAU * self.unit()).cos()
    }
}
fn atomic(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let tmp = dir.join(format!("{name}.tmp"));
    let mut f = fs::File::create(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    fs::rename(tmp, dir.join(name))
}

fn ready() -> Mutex<World> {
    let mut g = World::new();
    g.relax(1);
    for t in 0..5 * HZ / 2 {
        if t == 2 * HZ {
            g.alone(1);
            g.untether(1);
            // Once up it goes into a stance it likes, the state of 23 December.
            g.settles(1, true);
        }
        g.step();
    }

    Mutex::new(g)
}
#[derive(Default)]
struct Episode {
    fell: bool,
    stayed: bool,
    /// Also for the five seconds after that.
    kept: bool,
    path: Vec<Sample>,
}
/// What the critic may know about a trial and the network may not.
fn facts(c: &Condition, kind: Kind, impulse: f32) -> Facts {
    let mut x = [0.; ppo::FACTS];
    x[COURSE.iter().position(|&k| k == kind).unwrap()] = 1.;
    let t = &c.terrain;
    let soil = t.bands[0].map_or(yatmaz_core::soil::Soil::HARD, |b| b.soil);
    let [kilos, fat] = c.person.unwrap_or([77.4, 0.18]);
    x[COURSE.len()..COURSE.len() + 14].copy_from_slice(&[
        impulse / c.heft() / 50. - 3.5,
        kilos / 40. - 2.,
        fat * 4. - 0.7,
        c.power * 2. - 2.,
        c.load.map_or(0., |l| l.kilos / 20.),
        t.grip.min(soil.grip) * 2. - 1.,
        soil.depth * 2.,
        soil.firm / 60.,
        t.slope[0].hypot(t.slope[1]) * 6.,
        t.rough * 30.,
        t.step.map_or(0., |s| s[0] * 6.),
        t.loose * 8.,
        c.sway.map_or(0., |s| s[0]),
        c.prop.map_or(0., |p| 1. - p.2),
    ]);
    x
}
/// Places in the facts that change along a trial: time left, whether it has been up, and
/// the potential.
const LIVE: usize = COURSE.len() + 14;
fn unit(seed: u64, k: u64) -> f32 {
    let mut z = (seed ^ k << 40).wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / 16_777_216.
}

fn episode(
    run: &Run,
    start: &Mutex<World>,
    kind: Kind,
    seed: u64,
    net: RollNet,
    learn: Option<(&Learner, u64)>,
) -> Option<Episode> {
    let mut g = start.lock().unwrap().branch();
    let mut exploration = learn.map(|(p, noise)| (p, Rng(noise)));
    let mut meter = ReturnMeter::default();
    g.roll_net(1, Some(net));
    let c = Condition::draw(kind, seed);
    c.begin(&mut g, 1);
    let push = 30 + (unit(seed, 1) * 90.) as u32 + c.settling();
    let (z, x) = (unit(seed, 2) * 360.).to_radians().sin_cos();
    let j = (150. + 55. * unit(seed, 3)) * c.heft();
    let at = [
        0.1 * unit(seed, 4) - 0.05,
        0.02 + 0.1 * unit(seed, 5),
        0.16 * unit(seed, 6) - 0.08,
    ];
    let mut known = facts(&c, kind, j);
    let mut r = Episode::default();
    let (mut stood, mut up) = (0, false);
    // Paid out once each: 1 for standing, 6 for three seconds of it and 0.6 for every
    // second after them. The rest is the change of the potential.
    let (mut earned, mut before) = (0., 0.);
    let end = push + 14 * HZ;
    for t in 0..end + LOOK_ON * HZ {
        if t == push {
            // The core caps one push at 165 N*s, two halves at once deliver all of it.
            for _ in 0..2 {
                g.perturb(1, CHEST, at, [x * j / 2., 0., z * j / 2.]);
            }
        }
        c.step(&mut g, t);

        if t % 32 == 0 && run.stop() {
            return None;
        }
        if let Some((p, rng)) = &mut exploration {
            if let Some(x) = g.rise_input(1) {
                let now = meter.potential(&g, 1);
                if let Some(last) = r.path.last_mut() {
                    last.reward = earned + now - before;
                }
                (earned, before) = (0., now);
                known[LIVE..LIVE + 3].copy_from_slice(&[
                    end.saturating_sub(t) as f32 / (14 * HZ) as f32,
                    f32::from(up),
                    now,
                ]);
                let s = p.draw(x, known, rng, r.path.last());
                g.rise_action(1, s.a);
                r.path.push(s);
            }
        }
        g.step();
        let state = g.rise_state(1);
        if !r.fell && state == State::Rising {
            c.lying(&mut g, 1);
        }
        r.fell |= state == State::Rising;
        if r.fell {
            meter.tick(&g, 1);
        }
        if r.fell && state == State::Standing {
            earned += if up { 0. } else { 1. };
            up = true;
            stood += 1;
            if r.stayed {
                earned += 0.6 / HZ as f32;
            } else if stood > 3 * HZ && t < end {
                r.stayed = true;
                earned += 6.;
            }
            if r.stayed && stood > (3 + LOOK_ON) * HZ {
                r.kept = true;
                break;
            }
        } else {
            stood = 0;
            if r.stayed {
                break;
            }
        }
        if t >= end && !r.stayed {
            break;
        }
    }
    if let Some(last) = r.path.last_mut() {
        last.reward = earned + meter.potential(&g, 1) - before;
    }
    Some(r)
}

// Distinct input words to a bijection keep the streams disjoint.
fn trial_seed(stream: u64, step: u64, i: usize) -> u64 {
    assert!(stream < 6 && step < 1 << 40 && i < 1 << 20);
    Rng(SEED ^ (stream << 60) ^ (step << 20) ^ i as u64).next()
}

/// A fall of this ground that is worth training on.
fn drawn(kind: Kind, seed: u64) -> u64 {
    let mut rng = Rng(seed);
    let mut seed = seed;
    while kind == Kind::DeepSnow
        && Condition::draw(kind, seed).terrain.bands[0].is_some_and(|b| b.soil.depth > DEEPEST)
    {
        seed = rng.next();
    }
    seed
}

struct Lab {
    start: Mutex<World>,
    /// How the starting network did on the falls of the screening.
    root: OnceLock<Vec<[bool; 2]>>,
}
impl Lab {
    fn new() -> Self {
        Self { start: ready(), root: OnceLock::new() }
    }
    fn train(&self, run: &Run, p: &mut Progress, falls: usize) -> Option<String> {
        let net = p.learner.net();
        let total = falls * REPEATS;
        let shares = p.shares();
        // Evenly spread over the shares, so that no ground is left out by chance.
        let kinds = (0..falls).map(|i| {
            let mut at = (i as f32 + Rng(trial_seed(3, p.step, i)).unit()) / falls as f32;
            shares.iter().position(|w| { at -= w; at < 0. }).unwrap_or(0)
        });
        let kinds: Vec<usize> = kinds.collect();
        let rows = run.map(total, |j| {
            let i = j / REPEATS;
            let kind = COURSE[kinds[i]];
            episode(
                run,
                &self.start,
                kind,
                drawn(kind, trial_seed(0, p.step, i)),
                net.clone(),
                Some((&p.learner, trial_seed(4, p.step, j))),
            )
        })?;
        let count = |f: fn(&Episode) -> bool| rows.iter().filter(|r| f(r)).count();
        let (stayed, kept) = (count(|r| r.stayed), count(|r| r.kept));
        for k in 0..COURSE.len() {
            let of = || rows.iter().enumerate().filter(|(j, r)| r.fell && kinds[j / REPEATS] == k);
            p.saw(k, of().filter(|(_, r)| r.stayed).count(), of().count());
        }
        let decisions: usize = rows.iter().map(|r| r.path.len()).sum();
        let paid: f32 = rows.iter().flat_map(|r| &r.path).map(|s| s.reward).sum();
        assert!(decisions > 0, "no decision to get up");
        let rng = Rng::new(SEED ^ (1 << 63), p.step, 0);
        let paths = rows.into_iter().map(|r| r.path).collect();
        let told = p.learner.learn(paths, rng, p.step, run.workers);
        p.step += 1;
        Some(format!(
            "decisions={decisions} reward={:.3} up={stayed}/{total} kept={kept} foreseen={:.2} fit={:.2} KL={:.4} rate={:.5}",
            paid / total as f32,
            told.foreseen,
            told.agreement,
            told.kl,
            p.learner.rate,
        ))
    }

    /// `n` falls, the same number on every ground.
    fn screen(&self, run: &Run, net: &RollNet, n: usize) -> Option<Vec<[bool; 2]>> {
        run.map(n, |i| {
            let kind = COURSE[i % COURSE.len()];
            episode(run, &self.start, kind, trial_seed(1, 0, i), net.clone(), None).map(|r| [r.stayed, r.kept])
        })
    }
    fn evaluate(&self, run: &Run, p: &Progress, n: usize) -> Option<String> {
        if p.step % SCREENED != 0 {
            return Some(String::new());
        }
        if self.root.get().is_none() {
            let _ = self.root.set(self.screen(run, &p.learner.root, n)?);
        }
        let (now, root) = (self.screen(run, &p.learner.result(), n)?, self.root.get().unwrap());
        let of = |k: usize| {
            let count = |a: &[[bool; 2]], b: &[[bool; 2]]| a.iter().zip(b).filter(|(a, b)| a[k] && !b[k]).count();
            format!("+{}/-{}", count(&now, root), count(root, &now))
        };
        let odds: Vec<_> = p.odds.iter().map(|x| format!("{:.0}", x * 100.)).collect();
        Some(format!(" survey n={n} 3s {} 8s {} percent {}", of(0), of(1), odds.join(" ")))
    }
}

fn main() -> io::Result<()> {
    let run = Run::parse();
    fs::create_dir_all(&run.dir)?;
    let mut p = Progress::load(&run.dir, &run.from)?;
    let lab = Lab::new();
    while !run.stop() && p.step < run.until {
        let Some(train) = lab.train(&run, &mut p, FALLS) else { break };
        let Some(info) = lab.evaluate(&run, &p, SCREEN) else {
            // The checkpoint covers only fully evaluated steps.
            p = Progress::load(&run.dir, &run.from)?;
            break;
        };
        p.save(&run.dir)?;
        println!("{} time={:.1}s {train}{info}", run.label(p.step), run.start.elapsed().as_secs_f32());
    }
    atomic(&run.dir, "raw.bin", &p.learner.net().encode())?;
    atomic(&run.dir, "result.bin", &p.learner.result().encode())
}

#[cfg(test)]
fn test_root() -> RollNet {
    // Always the same made-up weights, so that the tests do not depend on what was trained.
    let mut w = vec![0.; yatmaz_core::roll::PARAMS];
    w[..yatmaz_core::roll::OLD_PARAMS].fill(0.2);
    RollNet::new(&w).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use yatmaz_core::roll::policy::{BODY, GRIP_INPUTS, PLAN, forward};

    #[test]
    fn learning_starts_from_exactly_the_given_network() {
        let start = ready().into_inner().unwrap();
        let p = Progress::new(test_root());
        for (kind, narrow) in [(Kind::Dry, test_root()), (Kind::Snow, test_root()), (Kind::Crate, test_root())] {
            let [mut base, mut agent] = [0, 1].map(|_| start.branch());
            base.roll_net(1, Some(narrow));
            agent.roll_net(1, Some(p.learner.net()));
            let c = Condition::draw(kind, SEED);
            let push = 60 + c.settling();
            let (mut decisions, mut ground, mut stages) = (0, false, [false; PLAN]);
            for g in [&mut base, &mut agent] {
                c.begin(g, 1);
            }
            let mut lies = false;
            for t in 0..push + 10 * HZ {
                for g in [&mut base, &mut agent] {
                    for _ in 0..if t == push { 2 } else { 0 } {
                        g.perturb(1, CHEST, [0., 0.08, 0.], [96. * c.heft(), 0., 0.]);
                    }
                    c.step(g, t);
                }
                if let Some(x) = agent.rise_input(1) {
                    let hands = BODY - GRIP_INPUTS;
                    ground |= x[hands - 16..hands].iter().any(|&v| v != 0.);
                    assert_eq!(x[BODY..BODY + 9].iter().sum::<f32>(), 1.);
                    stages.iter_mut().zip(&x[BODY..]).for_each(|(s, &v)| *s |= v > 0.);
                    // Alternate injected decisions with the deployed forward pass.
                    if decisions % 2 == 0 {
                        agent.rise_action(1, forward(&p.learner.actor.w, &x).1);
                    }
                    decisions += 1;
                }
                base.step();
                agent.step();
                if !lies && base.rise_state(1) == State::Rising {
                    lies = true;
                    c.lying(&mut base, 1);
                    c.lying(&mut agent, 1);
                }
                let (a, b) = (base.snapshot(1), agent.snapshot(1));
                assert_eq!(a.state, b.state);
                for (a, b) in a.parts.iter().zip(&b.parts) {
                    assert_eq!(a.position.map(f32::to_bits), b.position.map(f32::to_bits));
                    assert_eq!(a.rotation.map(f32::to_bits), b.rotation.map(f32::to_bits));
                }
            }
            assert!(decisions > 1 && stages[..9].iter().filter(|s| **s).count() > 1);
            assert_eq!(ground, kind == Kind::Snow);
        }
    }
    #[test]
    fn every_ground_gets_falls_and_the_open_ones_get_more() {
        let mut p = Progress::new(test_root());
        let at = |k: Kind| COURSE.iter().position(|&c| c == k).unwrap();
        for (k, stayed) in [(Kind::Thin, 100), (Kind::Mud, 50), (Kind::DeepSnow, 0)] {
            (0..20).for_each(|_| p.saw(at(k), stayed, 100));
        }
        let w = p.shares();
        assert!((w.iter().sum::<f32>() - 1.).abs() < 1e-5);
        assert!(w[at(Kind::Mud)] > 2. * w[at(Kind::Thin)] && w[at(Kind::DeepSnow)] > 0.005);
        assert!(w[0] > 0.11);
        for i in 0..200 {
            let c = Condition::draw(Kind::DeepSnow, drawn(Kind::DeepSnow, i));
            assert!(c.terrain.bands[0].unwrap().soil.depth <= DEEPEST);
        }
        assert_eq!(drawn(Kind::Mud, 5), 5);
    }
    // What the learner sees and what the game does must be one and the same, also with a
    // hand on something.
    #[test]
    fn training_and_play_feel_the_same_and_a_hand_takes_hold() {
        use yatmaz_core::roll::{OLD_PARAMS, policy::*};
        let start = ready().into_inner().unwrap();
        let mut rng = Rng(7);
        let mut held = 0;
        for seed in 0..6 {
            let mut p = Progress::new(test_root());
            for v in &mut p.learner.actor.w[TRUNK..ACTOR] {
                *v = 0.08 * (rng.unit() - 0.5);
            }
            for k in 0..2 {
                p.learner.actor.w[TRUNK + (HANDS + k) * (HIDDEN + 1)] = 0.4;
            }
            let net = p.learner.net();
            assert_eq!(net.weights()[OLD_PARAMS..], p.learner.actor.w);
            let c = Condition::draw(Kind::Crate, seed);
            let [mut play, mut train] = [0, 1].map(|_| {
                let mut g = start.branch();
                g.roll_net(1, Some(net.clone()));
                c.begin(&mut g, 1);
                g
            });
            let push = 60 + c.settling();
            let mut lies = false;
            for t in 0..push + 9 * HZ {
                for g in [&mut play, &mut train] {
                    if t == push {
                        for _ in 0..2 {
                            g.perturb(1, CHEST, [0., 0.08, 0.], [85. * c.heft(), 0., 20.]);
                        }
                    }
                }
                if let Some(x) = train.rise_input(1) {
                    let a = forward(&p.learner.actor.w, &x).1;
                    train.rise_action(1, a);
                }
                play.step();
                train.step();
                if !lies && play.rise_state(1) == State::Rising {
                    lies = true;
                    c.lying(&mut play, 1);
                    c.lying(&mut train, 1);
                }
                held += u32::from(play.holding(1));
                for (a, b) in play.snapshot(1).parts.iter().zip(&train.snapshot(1).parts) {
                    assert_eq!(a.position.map(f32::to_bits), b.position.map(f32::to_bits), "{seed} {t}");
                }
            }
        }
        assert!(held > 0, "no hand ever took hold");
    }

    #[test]
    fn a_run_goes_on_exactly_where_it_stopped() {
        let dir = env::temp_dir().join(format!("yatmaz-train-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let mut run = Run {
            start: Instant::now(),
            deadline: Instant::now() + Duration::from_secs(300),
            workers: 2,
            until: u64::MAX,
            dir,
            from: "none".into(),
        };
        assert_eq!(run.label(2), "step=2");
        assert!(Progress::load(&run.dir, &run.from).is_err());
        let step = |lab: &Lab, run: &Run, p: &mut Progress| {
            let report = lab.train(run, p, 2).unwrap();
            println!("{} {report}{}", run.label(p.step), lab.evaluate(run, p, 2).unwrap());
            p.save(&run.dir).unwrap();
        };
        let lab = Lab::new();
        let mut p = Progress::new(test_root());
        // As if the critic had warmed up. The fourth step also screens.
        p.step = ppo::WARM;
        step(&lab, &run, &mut p);
        let mut resumed = Progress::load(&run.dir, &run.from).unwrap();
        assert_eq!(resumed.learner.root.encode(), test_root().encode());
        assert!(p.learner.actor.t > 0 && p.learner.critic.t > 0);
        assert!(p.learner.result().encode() != p.learner.net().encode());
        step(&lab, &run, &mut p);
        let expected = fs::read(run.dir.join("state")).unwrap();
        run.workers = 1;
        step(&Lab::new(), &run, &mut resumed);
        assert!(fs::read(run.dir.join("state")).unwrap() == expected);
        fs::remove_file(run.dir.join("state")).unwrap();
        fs::remove_dir(run.dir).unwrap();
    }
}
