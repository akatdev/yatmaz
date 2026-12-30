//! Everything a run needs to go on where it was. One file, replaced only as a whole.
use super::*;
use ppo::Adam;
use std::io::Read;

const MAGIC: &[u8] = b"PPO5";

pub struct Progress {
    pub step: u64,
    pub learner: Learner,
    /// How often it stood up lately on each ground of `COURSE`, noise of exploration
    /// included.
    pub odds: [f32; COURSE.len()],
}

impl Progress {
    pub fn new(root: RollNet) -> Self {
        Self { step: 0, learner: Learner::new(Rng(SEED), root), odds: [0.5; COURSE.len()] }
    }
    /// Share of the falls each ground gets. Most is learned where it sometimes works and
    /// sometimes does not. Where nobody ever stands up or everybody does, a few are enough.
    pub fn shares(&self) -> [f32; COURSE.len()] {
        let mut w: [f32; COURSE.len()] = std::array::from_fn(|k| {
            let p = self.odds[k];
            (0.4 + 4. * p * (1. - p)) * if WEAK.contains(&COURSE[k]) { 1.5 } else { 1. }
        });
        let sum: f32 = w.iter().sum();
        w.iter_mut().for_each(|x| *x /= sum);
        // Plain dry floor is where a player falls most. It keeps an eighth in any case.
        w[0] += 0.125;
        w.map(|x| x / 1.125)
    }
    pub fn saw(&mut self, kind: usize, stayed: usize, n: usize) {
        if n > 0 {
            let n = n as f32;
            self.odds[kind] += (stayed as f32 / n - self.odds[kind]) * n / (n + 100.);
        }
    }
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        let l = &self.learner;
        let mut bytes = MAGIC.to_vec();
        for x in [SEED, self.step, l.actor.t, l.critic.t] {
            bytes.extend(x.to_le_bytes());
        }
        let root = l.root.weights();
        let (a, c) = (&l.actor, &l.critic);
        for part in [root, &a.w, &a.m, &a.v, &c.w, &c.m, &c.v, &l.mean, &[l.rate], &self.odds] {
            for v in part {
                assert!(v.is_finite());
                bytes.extend(v.to_le_bytes());
            }
        }
        atomic(dir, "state", &bytes)
    }
    pub fn load(dir: &Path, start: &Path) -> io::Result<Self> {
        let path = dir.join("state");
        if !path.try_exists()? {
            let bytes = fs::read(start)
                .map_err(|e| io::Error::other(format!("first network {}: {e}", start.display())))?;
            return Ok(Self::new(RollNet::decode(&bytes).map_err(io::Error::other)?));
        }
        let bytes = fs::read(path)?;
        let mut src = bytes.strip_prefix(MAGIC).ok_or_else(|| io::Error::other("a PPO5 state file is needed"))?;
        let mut four = [0; 4].map(|_: u8| 0_u64);
        for x in &mut four {
            let mut b = [0; 8];
            src.read_exact(&mut b)?;
            *x = u64::from_le_bytes(b);
        }
        let [seed, step, actor, critic] = four;
        assert_eq!(seed, SEED, "saved by another run");
        let mut fill = |to: &mut [f32]| -> io::Result<()> {
            for v in to {
                let mut b = [0; 4];
                src.read_exact(&mut b)?;
                *v = f32::from_le_bytes(b);
                assert!(v.is_finite());
            }
            Ok(())
        };
        let mut root = vec![0.; yatmaz_core::roll::PARAMS];
        fill(&mut root)?;
        let mut p = Self::new(RollNet::new(&root).map_err(io::Error::other)?);
        p.step = step;
        let l = &mut p.learner;
        for (part, t) in [(&mut l.actor, actor), (&mut l.critic, critic)] {
            let Adam { w, m, v, t: at } = part;
            *at = t;
            for x in [w, m, v] {
                fill(x)?;
            }
        }
        fill(&mut l.mean)?;
        fill(std::slice::from_mut(&mut l.rate))?;
        fill(&mut p.odds)?;
        assert!(src.is_empty());
        Ok(p)
    }
}
