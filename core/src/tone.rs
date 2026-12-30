//! Muscle tone per segment. A blow loosens the struck segment at once and runs
//! outward from it, later and weaker at every joint. Tone stays low for a
//! moment and then eases back.
use super::*;
use pose::smooth;

// Share of slack passed on across each segment's joint to its parent. A blow to
// the head or a leg stays mostly there. The trunk hands more on to the arms.
const PASS: [f32; N] = [
    0., 0.8, 0.8, 0.45, 0.8, 0.8, 0.8, 0.8, 0.8, 0.8, 0.55, 0.8, 0.8, 0.55, 0.8, 0.8,
];

const LAG: f32 = 0.030; // seconds for the wave to cross one joint
const ONSET: f32 = 0.035;

#[derive(Clone, Copy, Default)]
struct Slack {
    from: f32,
    peak: f32,
    /// Negative until the wave arrives.
    time: f32,
    struck: bool,
}
impl Slack {
    fn hold(self) -> f32 {
        0.05 + 0.20 * self.peak
    }
    fn ease(self) -> f32 {
        0.40 + 0.90 * self.peak
    }
    fn now(self) -> f32 {
        let rise = if self.struck {
            1.
        } else {
            smooth(self.time / ONSET)
        };
        let peak = self.from + (self.peak - self.from) * rise;
        peak * (1. - smooth((self.time - self.hold()) / self.ease()))
    }
}

#[derive(Clone, Default)]
pub(crate) struct Tone {
    slack: [Slack; N],
}

/// Share of slack at `a` that reaches `b` along the skeleton, and joints crossed.
fn spread(mut a: usize, mut b: usize) -> (f32, u8) {
    let mut share = 1.;
    let mut joints = 0;
    // Parents always have a smaller index than their children.
    while a != b {
        let end = if a > b { &mut a } else { &mut b };
        share *= PASS[*end];
        *end = PARENT[*end];
        joints += 1;
    }
    (share, joints)
}

impl Tone {
    /// `momentum` is what the body actually received, in N s.
    pub fn hit(&mut self, part: usize, momentum: f32) {
        // Momentum that loosens a segment to 1/e. Light parts need less.
        let scale = match part {
            HEAD => 9.,
            PELVIS..=CHEST => 32.,
            LEFT_ARM..=RIGHT_FIST => 13.,
            _ => 21.,
        };
        let peak = 0.94 * (1. - (-momentum / scale).exp());
        for (i, s) in self.slack.iter_mut().enumerate() {
            let (share, joints) = spread(part, i);
            let add = peak * share;
            let now = s.now();
            if add > 0.02 {
                *s = Slack {
                    from: now,
                    peak: now + (0.94 - now).max(0.) * add,
                    time: -LAG * joints as f32,
                    struck: joints == 0,
                };
            }
        }
    }
    pub fn step(&mut self) {
        for s in &mut self.slack {
            s.time += DT;
        }
    }
    /// 1 at rest, near 0 when the muscles around this segment have let go.
    pub fn of(&self, i: usize) -> f32 {
        1. - self.slack[i].now()
    }
    /// How far one arm sinks, 0 to 1.
    pub fn droop(&self, k: usize) -> f32 {
        smooth(1.7 * (1. - self.of(LEFT_ARM + 3 * k)))
    }
    /// Tone of each leg, limited by its weaker segment.
    pub fn legs(&self) -> [f32; 2] {
        [LEFT_LEG, RIGHT_LEG].map(|hip| self.of(hip).min(self.of(hip + 1)))
    }
}
