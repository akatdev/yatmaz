//! Clipped PPO on raw Gaussian controls. The actuator (including smoothing
//! and limits) is part of the environment, never part of the density.
//! The critic exists only here. It may know what the network never feels: the ground, the
//! body and the time that is left. So it can tell a hard fall from a bad decision.
use super::Rng;
use yatmaz_core::roll::{OLD_PARAMS, RollNet, policy::*};

pub const FACTS: usize = 64;
const INPUT: usize = OBS + FACTS;
const UNITS: usize = 64;
pub const CRITIC: usize = (INPUT + 1) * UNITS + UNITS + 1;
const SIGMA: f32 = 0.14;
const RHO: f32 = 0.75;
const EPOCHS: usize = 3;
const MINI: usize = 2048;
/// Pieces of a minibatch. Fixed, so that the sum does not depend on the number of workers.
const PIECES: usize = 8;
/// The update aims at this distance from the old policy and stops at twice as far.
const KL: f32 = 0.012;
/// How far the result of a decision is followed before the critic judges the rest: one
/// decision takes 0.1 s, so about 3 s.
const LAMBDA: f32 = 0.97;
/// Steps in which only the critic learns. The starting network comes without one.
pub const WARM: u64 = 2;
/// Pull toward the starting network, against forgetting what it could do.
const ANCHOR: f32 = 0.4;
const SCALE: f32 = 0.1;

pub type Facts = [f32; FACTS];
pub struct Sample {
    x: InputVec,
    facts: Facts,
    pub a: ActionVec,
    old: ActionVec,
    root: ActionVec,
    value: f32,
    first: bool,
    /// What came between this decision and the next, or the end.
    pub reward: f32,
    adv: f32,
    /// Everything that came after it.
    target: f32,
}

/// Generalized advantages without discount. The end of a trial is worth nothing more.
fn judge(path: &mut [Sample]) {
    let (mut adv, mut target, mut next) = (0., 0., 0.);
    for s in path.iter_mut().rev() {
        let r = s.reward * SCALE;
        adv = r + next - s.value + LAMBDA * adv;
        target += r;
        next = s.value;
        (s.adv, s.target) = (adv, target);
    }
}

/// Weights with their Adam state.
pub struct Adam {
    pub w: Vec<f32>,
    pub m: Vec<f32>,
    pub v: Vec<f32>,
    pub t: u64,
}
impl Adam {
    fn new(w: Vec<f32>) -> Self {
        let n = w.len();
        Self { w, m: vec![0.; n], v: vec![0.; n], t: 0 }
    }
    /// Climbs along the sum of `n` gradients.
    fn climb(&mut self, grad: &[f32], n: usize, rate: f32) {
        self.t += 1;
        let t = self.t as f32;
        let rate = rate * (1. - 0.999_f32.powf(t)).sqrt() / (1. - 0.9_f32.powf(t));
        for (i, &sum) in grad.iter().enumerate() {
            let g = sum / n as f32;
            self.m[i] = 0.9 * self.m[i] + 0.1 * g;
            self.v[i] = 0.999 * self.v[i] + 0.001 * g * g;
            self.w[i] = (self.w[i] + rate * self.m[i] / (self.v[i].sqrt() + 1e-8)).clamp(-8., 8.);
        }
    }
}

pub struct Learner {
    /// Where it started. Its first `OLD_PARAMS` weights stay frozen for good.
    pub root: RollNet,
    pub actor: Adam,
    pub critic: Adam,
    /// Mean of the last ten steps or so. This is the network that is handed over.
    pub mean: Vec<f32>,
    pub rate: f32,
}

#[derive(Default)]
pub struct Report {
    pub kl: f32,
    /// Share of what happens that the critic foresaw, before it learned from this step.
    pub foreseen: f32,
    /// Whether two halves of the falls ask for the same change, -1 to 1. At 0 it is noise.
    pub agreement: f32,
}

impl Learner {
    pub fn new(mut rng: Rng, root: RollNet) -> Self {
        let mut w = root.weights().get(OLD_PARAMS..).unwrap().to_vec();
        assert_eq!(w.len(), ACTOR, "a network with a learning part is needed to start from");
        // The added units see something from the start, but nobody listens to them yet.
        let units = w[..TRUNK].chunks_exact_mut(OBS + 1).skip(OLD_HIDDEN);
        for row in units.filter(|row| row.iter().all(|&v| v == 0.)) {
            for (i, x) in row.iter_mut().enumerate() {
                *x = if i > BODY { 1. } else { 0.24 } * (rng.unit() - 0.5);
            }
        }
        let mut c = vec![0.; CRITIC];
        for x in &mut c[..(INPUT + 1) * UNITS] {
            *x = 0.24 * (rng.unit() - 0.5);
        }
        Self { root, mean: w.clone(), actor: Adam::new(w), critic: Adam::new(c), rate: 0.00025 }
    }
    fn with(&self, w: &[f32]) -> RollNet {
        RollNet::new(&[&self.root.weights()[..OLD_PARAMS], w].concat()).unwrap()
    }
    /// The network as it learns.
    pub fn net(&self) -> RollNet {
        self.with(&self.actor.w)
    }
    /// The network to use.
    pub fn result(&self) -> RollNet {
        self.with(&self.mean)
    }
    pub fn draw(&self, x: InputVec, facts: Facts, rng: &mut Rng, prev: Option<&Sample>) -> Sample {
        let old = forward(&self.actor.w, &x).1;
        let mut a = old;
        for i in 0..ACTIONS {
            let drift = prev.map_or(0., |p| RHO * (p.a[i] - p.old[i]));
            a[i] += drift + deviation(prev, i) * rng.normal();
        }
        Sample {
            value: value(&self.critic.w, &x, &facts).1,
            root: forward(&self.root.weights()[OLD_PARAMS..], &x).1,
            x,
            facts,
            old,
            a,
            reward: 0.,
            adv: 0.,
            first: prev.is_none(),
            target: 0.,
        }
    }
    /// One step from the falls of this step, each a chain of decisions.
    pub fn learn(&mut self, mut paths: Vec<Vec<Sample>>, mut rng: Rng, step: u64, workers: usize) -> Report {
        paths.iter_mut().for_each(|p| judge(p));
        let halves: Vec<bool> = paths.iter().enumerate().flat_map(|(i, p)| p.iter().map(move |_| i / super::REPEATS % 2 == 0)).collect();
        let mut batch: Vec<_> = paths.into_iter().flatten().collect();
        let mut report = Report::default();
        if batch.is_empty() {
            return report;
        }
        let spread = |f: &dyn Fn(&Sample) -> f32| {
            let mean = batch.iter().map(f).sum::<f32>() / batch.len() as f32;
            (mean, batch.iter().map(|s| (f(s) - mean).powi(2)).sum::<f32>() / batch.len() as f32)
        };
        report.foreseen = 1. - spread(&|s| s.target - s.value).1 / (spread(&|s| s.target).1 + 1e-8);
        let (mean, var) = spread(&|s| s.adv);
        for s in &mut batch {
            s.adv = (s.adv - mean) / (var + 1e-8).sqrt();
        }
        if step >= WARM {
            self.improve(&batch, &halves, &mut rng, workers, &mut report);
        }
        let epochs = if step < WARM { 12 } else { 4 };
        self.foresee(&batch, &mut rng, epochs, workers);
        report
    }
    fn improve(&mut self, batch: &[Sample], halves: &[bool], rng: &mut Rng, workers: usize, report: &mut Report) {
        // A decision is judged given the one before it, whose mean also moves.
        let previous = |i: usize| (!batch[i].first).then(|| &batch[i - 1]);
        let gradient = |w: &[f32], part: &[usize]| {
            sum(part, ACTOR, workers, |&i, g| objective(w, &batch[i], previous(i), g).1)
        };
        let [a, b] = [true, false].map(|half| {
            let part: Vec<_> = (0..batch.len()).filter(|&i| halves[i] == half).collect();
            gradient(&self.actor.w, &part).0
        });
        let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| (a * b) as f64).sum::<f64>();
        report.agreement = (dot(&a, &b) / (dot(&a, &a) * dot(&b, &b)).sqrt().max(1e-30)) as f32;

        let mut order: Vec<_> = (0..batch.len()).collect();
        'epochs: for _ in 0..EPOCHS {
            rng.shuffle(&mut order);
            for part in order.chunks(MINI) {
                let (grad, kl) = gradient(&self.actor.w, part);
                if kl > 2. * KL * part.len() as f32 {
                    break 'epochs;
                }
                self.actor.climb(&grad, part.len(), self.rate);
            }
        }
        // Report the final policy, including the last Adam update.
        report.kl = gradient(&self.actor.w, &order).1 / batch.len() as f32;
        // The next step is as long as this one should have been.
        if report.kl > 1.5 * KL {
            self.rate /= 1.4;
        } else if report.kl < KL / 1.5 {
            self.rate *= 1.4;
        }
        self.rate = self.rate.clamp(0.00003, 0.002);
        for (m, w) in self.mean.iter_mut().zip(&self.actor.w) {
            *m += 0.1 * (w - *m);
        }
    }
    fn foresee(&mut self, batch: &[Sample], rng: &mut Rng, epochs: usize, workers: usize) {
        let mut order: Vec<_> = (0..batch.len()).collect();
        for _ in 0..epochs {
            rng.shuffle(&mut order);
            for part in order.chunks(MINI) {
                let w = &self.critic.w;
                let grad = sum(part, CRITIC, workers, |&i, g| blame(w, &batch[i], g)).0;
                self.critic.climb(&grad, part.len(), 0.001);
            }
        }
    }
}

/// Adds up gradients and one number on several threads, bit for bit the same on any number.
fn sum<T: Sync>(part: &[T], size: usize, workers: usize, f: impl Fn(&T, &mut [f32]) -> f32 + Sync) -> (Vec<f32>, f32) {
    let pieces: Vec<_> = part.chunks(part.len().div_ceil(PIECES).max(1)).collect();
    let one = |piece: &[T]| {
        let mut grad = vec![0.; size];
        let extra = piece.iter().map(|s| f(s, &mut grad)).sum::<f32>();
        (grad, extra)
    };
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new((0..pieces.len()).map(|_| None).collect::<Vec<_>>());
    let work = || {
        while let Some((i, piece)) = {
            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            pieces.get(i).map(|p| (i, *p))
        } {
            let row = one(piece);
            done.lock().unwrap()[i] = Some(row);
        }
    };
    std::thread::scope(|s| {
        for _ in 1..workers.min(pieces.len()) {
            s.spawn(work);
        }
        work();
    });
    let mut total = (vec![0.; size], 0.);
    for (grad, extra) in done.into_inner().unwrap().into_iter().flatten() {
        total.0.iter_mut().zip(grad).for_each(|(a, b)| *a += b);
        total.1 += extra;
    }
    total
}

fn value(w: &[f32], x: &InputVec, facts: &Facts) -> ([f32; UNITS], f32) {
    let h = std::array::from_fn(|j| {
        let row = &w[j * (INPUT + 1)..][..INPUT + 1];
        let z = linear(row, x) + facts.iter().zip(&row[OBS + 1..]).map(|(a, b)| a * b).sum::<f32>();
        z / (1. + z.abs())
    });
    (h, linear(&w[(INPUT + 1) * UNITS..], &h))
}
/// Adds the derivative of minus half the squared error.
fn blame(w: &[f32], s: &Sample, grad: &mut [f32]) -> f32 {
    let (h, v) = value(w, &s.x, &s.facts);
    let error = s.target - v;
    let top = (INPUT + 1) * UNITS;
    add(&mut grad[top..], &h, error);
    for j in 0..UNITS {
        let d = error * w[top + 1 + j] * (1. - h[j].abs()).powi(2);
        let row = &mut grad[j * (INPUT + 1)..][..INPUT + 1];
        add(row, &s.x, d);
        row[OBS + 1..].iter_mut().zip(&s.facts).for_each(|(g, a)| *g += a * d);
    }
    -0.5 * error * error
}

/// The hands take hold only at a clear wish and have to try that now and then.
fn deviation(prev: Option<&Sample>, i: usize) -> f32 {
    let sigma = if i == HANDS || i == HANDS + 1 { 0.2 } else { SIGMA };
    if prev.is_some() { sigma * (1. - RHO * RHO).sqrt() } else { sigma }
}

// Given the recorded history, the mean is mu_t + rho*(a_{t-1}-mu_{t-1}).
// Return log ratio, conditional Gaussian KL and the new innovation over its variance.
fn density(
    s: &Sample,
    prev: Option<&Sample>,
    mu: &ActionVec,
    before: Option<&ActionVec>,
) -> (f32, f32, ActionVec) {
    let mut innovation = [0.; ACTIONS];
    let (mut log, mut kl) = (0., 0.);
    for i in 0..ACTIONS {
        let mut old = s.old[i];
        let mut new = mu[i];
        if let Some(p) = prev {
            old += RHO * (p.a[i] - p.old[i]);
            new += RHO * (p.a[i] - before.unwrap()[i]);
        }
        let k = 1. / deviation(prev, i).powi(2);
        let miss = s.a[i] - new;
        innovation[i] = miss * k;
        log += 0.5 * k * ((s.a[i] - old).powi(2) - miss.powi(2));
        kl += 0.5 * k * (new - old).powi(2);
    }
    (log, kl, innovation)
}

fn add(row: &mut [f32], x: &[f32], d: f32) {
    row[0] += d;
    for (v, &a) in row[1..].iter_mut().zip(x) {
        *v += a * d;
    }
}

// Accumulate the derivative of the surrogate to maximize. Returns it and the KL.
fn objective(w: &[f32], s: &Sample, prev: Option<&Sample>, grad: &mut [f32]) -> (f32, f32) {
    let (h, mu) = forward(w, &s.x);
    let before = prev.map(|p| forward(w, &p.x));
    let (log_ratio, kl, innovation) = density(s, prev, &mu, before.as_ref().map(|v| &v.1));
    let ratio = log_ratio.clamp(-15., 15.).exp();
    let gain = ratio * s.adv;
    let cap = ratio.clamp(0.8, 1.2) * s.adv;
    let slope = if gain <= cap && log_ratio.abs() < 15. { gain } else { 0. };
    let mut score = gain.min(cap);
    let mut action_grad = [0.; ACTIONS];
    for i in 0..ACTIONS {
        let away = mu[i] - s.root[i];
        score -= 0.5 * ANCHOR * away * away;
        action_grad[i] = slope * innovation[i] - ANCHOR * away;
    }
    backward(w, &s.x, &h, &action_grad, grad);
    if let (Some(p), Some((ph, _))) = (prev, before) {
        // The previous mean also changes under the candidate policy.
        backward(w, &p.x, &ph, &innovation.map(|v| -RHO * slope * v), grad);
    }
    (score, kl)
}

fn backward(w: &[f32], x: &InputVec, h: &[f32; HIDDEN], action_grad: &ActionVec, grad: &mut [f32]) {
    let mut dh = [0.; HIDDEN];
    for (i, &d) in action_grad.iter().enumerate() {
        let off = TRUNK + i * (HIDDEN + 1);
        add(&mut grad[off..off + HIDDEN + 1], h, d);
        for (to, v) in dh.iter_mut().zip(&w[off + 1..]) {
            *to += d * v;
        }
    }
    for j in 0..HIDDEN {
        add(&mut grad[j * (OBS + 1)..][..OBS + 1], x, dh[j] * (1. - h[j].abs()).powi(2));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn learner() -> Learner {
        Learner::new(Rng(9), super::super::test_root())
    }
    const NO_FACTS: Facts = [0.; FACTS];

    #[test]
    fn conditional_ratio_and_kl_stop() {
        let mut p = learner();
        let mut rng = Rng(42);
        let first = p.draw([0.; OBS], NO_FACTS, &mut rng, None);
        let second = p.draw([0.; OBS], NO_FACTS, &mut rng, Some(&first));
        let mut mu = second.old;
        let mut before = first.old;
        before[0] += 0.5;
        mu[0] += RHO * 0.5;
        let (log, kl, _) = density(&second, Some(&first), &mu, Some(&before));
        assert!(log.abs() < 1e-4 && kl < 1e-8, "{log} {kl}");
        // A stale batch must not move the policy, not even by one Adam step, and slows it.
        p.actor.w[TRUNK] += 0.5;
        let rate = p.rate;
        assert!(p.learn(vec![vec![first, second]], rng, WARM, 1).kl > 2. * KL);
        assert_eq!(p.actor.t, 0);
        assert!(p.rate < rate);
    }

    #[test]
    fn credit_goes_to_the_decision_that_earned_it() {
        let p = learner();
        let mut rng = Rng(3);
        let mut path: Vec<Sample> = vec![];
        for reward in [0., 2., 0., 1.] {
            let mut s = p.draw([0.; OBS], NO_FACTS, &mut rng, path.last());
            (s.reward, s.value) = (reward, 0.);
            path.push(s);
        }
        judge(&mut path);
        let near = |a: f32, b: f32| assert!((a - b * SCALE).abs() < 1e-6, "{a} {b}");
        for (s, target) in path.iter().zip([3., 3., 1., 1.]) {
            near(s.target, target);
        }
        near(path[1].adv, 2. + LAMBDA * LAMBDA);
        // What the critic saw coming is nobody's merit.
        for (s, v) in path.iter_mut().zip([3., 3., 1., 1.]) {
            s.value = v * SCALE;
        }
        judge(&mut path);
        path.iter().for_each(|s| near(s.adv, 0.));
    }

    #[test]
    fn gradients() {
        let mut rng = Rng(42);
        let mut p = learner();
        for w in p.actor.w[TRUNK..].iter_mut().chain(&mut p.critic.w[(INPUT + 1) * UNITS..]) {
            *w = (rng.unit() - 0.5) * 0.04;
        }
        let mut some = |n: f32| rng.unit() * n - 0.5 * n;
        let x: [InputVec; 2] = std::array::from_fn(|_| std::array::from_fn(|_| some(1.)));
        let facts: Facts = std::array::from_fn(|_| some(1.));
        let prev = p.draw(x[0], facts, &mut rng, None);
        let mut s = p.draw(x[1], facts, &mut rng, Some(&prev));
        s.adv = 0.7;
        s.target = 0.5;
        let check = |w: &[f32], g: &[f32], at: &[usize], f: &dyn Fn(&[f32]) -> f32| {
            for &i in at {
                let e = 0.0005;
                let [a, b] = [e, -e].map(|e| {
                    let mut w = w.to_vec();
                    w[i] += e;
                    f(&w)
                });
                let diff = ((a - b) / (2. * e) - g[i]).abs() / (1. + g[i].abs());
                assert!(diff < 0.006, "{i}: {diff}");
            }
        };
        for clipped in [false, true] {
            if clipped {
                s.old[0] = s.a[0] + 0.4;
            }
            let mut g = vec![0.; ACTOR];
            objective(&p.actor.w, &s, Some(&prev), &mut g);
            let at = [0, 1, BODY, OBS, OBS + 1, TRUNK - 1, TRUNK, TRUNK + 1, TRUNK + HANDS * (HIDDEN + 1), ACTOR - 1];
            check(&p.actor.w, &g, &at, &|w| objective(w, &s, Some(&prev), &mut vec![0.; ACTOR]).0);
        }
        let mut g = vec![0.; CRITIC];
        blame(&p.critic.w, &s, &mut g);
        let at = [0, 1, OBS, OBS + 1, INPUT, INPUT + 1, (INPUT + 1) * UNITS, CRITIC - 1];
        check(&p.critic.w, &g, &at, &|w| blame(w, &s, &mut vec![0.; CRITIC]));
    }

    /// Thirty decisions, each of which matters by itself, and few chains, so that noise and
    /// not the length of a step is what limits learning. Paid only at the end, as in the
    /// run of 24 December, every decision gets the merit of all the others.
    #[test]
    fn learns_faster_when_credit_is_local() {
        let train = |blurred: bool| {
            let mut p = learner();
            let mut rng = Rng(5);
            // How close the first action comes to a tenth of its cue.
            let miss = |p: &Learner| {
                [-1_f32, 1.].map(|cue| (forward(&p.actor.w, &sight(cue)).1[0] - 0.1 * cue).powi(2)).iter().sum::<f32>()
            };
            let start = miss(&p);
            for step in 0..30 {
                let paths = (0..12).map(|_| {
                    let mut path: Vec<Sample> = vec![];
                    for _ in 0..30 {
                        let cue = if rng.unit() < 0.5 { -1. } else { 1. };
                        let mut s = p.draw(sight(cue), NO_FACTS, &mut rng, path.last());
                        s.reward = 1. - ((s.a[0] - 0.1 * cue) * 10.).powi(2);
                        path.push(s);
                    }
                    if blurred {
                        let all = path.iter().map(|s| s.reward).sum::<f32>();
                        path.iter_mut().for_each(|s| s.reward = 0.);
                        path[29].reward = all;
                    }
                    path
                });
                let paths = paths.collect();
                p.learn(paths, Rng(step), step, 2);
            }
            miss(&p) / start
        };
        let (local, blurred) = (train(false), train(true));
        println!("error left: reward for each decision {local:.3}, outcome only {blurred:.3}");
        assert!(local < 0.2 && local < 0.6 * blurred);
    }
    fn sight(cue: f32) -> InputVec {
        let mut x = [0.; OBS];
        x[0] = cue;
        x
    }

    #[test]
    fn the_number_of_workers_changes_nothing() {
        let after = |workers| {
            let mut p = learner();
            for step in 0..WARM + 2 {
                let mut rng = Rng(step);
                let paths = (0..40).map(|_| {
                    let mut path: Vec<Sample> = vec![];
                    for _ in 0..5 {
                        let x = std::array::from_fn(|_| rng.unit() - 0.5);
                        let mut s = p.draw(x, NO_FACTS, &mut rng, path.last());
                        s.reward = s.a[3];
                        path.push(s);
                    }
                    path
                });
                let paths = paths.collect();
                p.learn(paths, Rng(step), step, workers);
            }
            (p.actor.w, p.critic.w, p.mean)
        };
        assert!(after(1) == after(3));
    }
}
