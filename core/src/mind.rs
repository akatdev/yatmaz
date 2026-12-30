//! One mind per character. It chooses what the untethered body does next: stand,
//! step, brace, give up, rest or get up. The reflexes and muscles in `balance.rs`,
//! `gait.rs`, `reflex.rs` and `rise.rs` carry the choice out. A mind never pushes
//! the body: characters differ in muscle limits, timing and choices only.
use super::*;
use tune::knob;

/// Most ticks a character can be behind its own balance, a quarter of a second.
pub(crate) const SLOWEST: usize = HZ as usize / 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Persona {
    /// Largest muscle torque, as a share of the normal body's.
    pub power: f32,
    /// Seconds from losing balance to the first answer.
    pub reaction: f32,
    /// Leg strength that each step after a blow costs, `World::tire`.
    pub tiring: f32,
    /// 1 fights for balance to the end. Less lets go once it looks lost, the sooner
    /// the more tired the legs are, and lies longer.
    pub grit: f32,
    /// Error in the sense of balance and in where a foot is put, 0 when sober.
    pub drunk: f32,
    /// How fast getting up wears it out, 1 for the normal body. Work counts as a
    /// share of the strength it has, so a weak body tires sooner by itself. At 0 it
    /// never stays down and starts over at once, as before 23 December 2026.
    pub wearing: f32,
    /// Seconds of quiet before it brings feet that ended up wide apart together again.
    /// At 0 it stays the way it came to rest, as before 23 December 2026.
    pub tidy: f32,
    /// The first version of giving up, kept for comparison.
    pub counting: Option<Counting>,
}
/// Gives up after a fixed number of steps, or with this much of its balance left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Counting {
    pub steps: u32,
    pub margin: f32,
}
/// Why a character let go of its balance on purpose.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Reason {
    #[default]
    None,
    /// Balance is too far gone to be caught.
    Balance,
    /// The legs have nothing left for another try.
    Legs,
    /// `Counting` ran out of steps.
    Count,
    /// Worn out by trying to get up. Lies until some of it has come back.
    Breath,
    /// Hurt too badly to get up.
    Wound,
}
impl Persona {
    pub const NORMAL: Self = Self {
        power: 1.,
        reaction: 0.05,
        tiring: gait::TIRE,
        grit: 1.,
        drunk: 0.,
        wearing: 1.,
        tidy: 0.8,
        counting: None,
    };
    pub const OLD: Self = Self {
        power: 0.6,
        reaction: 0.09,
        tiring: 0.18,
        grit: 0.5,
        drunk: 0.,
        wearing: 1.,
        tidy: 2.,
        counting: None,
    };
    pub const OLD_COUNTING: Self = Self {
        counting: Some(Counting { steps: 7, margin: 0.25 }),
        ..Self::OLD
    };
    /// `normal`, `old`, `old-counting` or `drunk`.
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "normal" => Some(Self::NORMAL),
            "old" => Some(Self::OLD),
            "old-counting" => Some(Self::OLD_COUNTING),
            "drunk" => Some(Self::DRUNK),
            _ => None,
        }
    }
    /// 0 to 1: how much of the strength of its best years is gone, 1 for `OLD`. What goes with
    /// it is less blood, a heart that makes up for less and bones that break sooner.
    pub fn frailty(&self) -> f32 {
        ((0.9 - self.power) / 0.3).clamp(0., 1.)
    }
    pub const DRUNK: Self = Self {
        power: 0.9,
        reaction: 0.11,
        tiring: 0.1,
        grit: 1.,
        drunk: 1.,
        wearing: 1.,
        // Whoever sways is safer on wide feet.
        tidy: 0.,
        counting: None,
    };
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Choice {
    /// Keep the feet where they are.
    #[default]
    Stand,
    Step,
    /// Reach for the floor and guard the head.
    Brace,
    /// Balance cannot be saved. Let go.
    GiveUp,
    /// Lie still before trying to get up.
    Rest,
    Rise,
    /// Nobody there: unconscious or dead.
    Out,
    /// A hand is on its way to a rail or holds it.
    Grab,
}

#[derive(Clone)]
pub(crate) struct Mind {
    pub persona: Persona,
    pub choice: Choice,
    /// Set when it lets go on purpose, until it stands again.
    pub reason: Reason,
    random: u32,
    /// Steps since the body last stood over its feet.
    steps: u32,
    spent: bool,
    /// Let go on purpose, so the hands are ready at once.
    ready: bool,
    /// What its walking does by itself: a slow drift for each of the ways its steps vary,
    /// and which arm it swings more.
    mood: [f32; 3],
    pub handed: f32,
    /// Wrong feeling of where the body is, wandering slowly.
    sway: V,
    /// 0 fresh, 1 worn out from getting up.
    pub worn: f32,
    /// Reels like a drunk one because of its wounds, `Blood::giddy`.
    pub giddy: f32,
}
/// What varies from step to step, in the order of `taken::SPREAD`.
pub(crate) const WHIMS: usize = 8;
impl Mind {
    pub fn new(persona: Persona, seed: u32) -> Self {
        Self {
            persona,
            choice: Choice::Stand,
            reason: Reason::None,
            random: seed.wrapping_mul(0x9e37_79b9) | 1,
            steps: 0,
            spent: false,
            ready: false,
            sway: V::ZERO,
            mood: [0.; 3],
            handed: if seed.wrapping_mul(0x9e37_79b9) & 0x100 == 0 { 1. } else { -1. },
            worn: 0.,
            giddy: 0.,
        }
    }
    /// What sets this one apart from others, 0 to 6, without drawing from its chances.
    pub fn whim(&self) -> f32 {
        (self.random >> 8 & 0xff) as f32 / 42.5
    }
    /// -1 to 1, the same sequence for the same seed.
    fn chance(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        (self.random >> 8) as f32 / (1 << 23) as f32 - 1.
    }
    /// Ticks between a loss of balance and the first answer to it.
    pub fn delay(&self) -> usize {
        ((self.persona.reaction * HZ as f32).round() as usize).clamp(1, SLOWEST)
    }
    fn reels(&self) -> f32 {
        self.persona.drunk.max(self.giddy)
    }
    /// Where the body believes it is heading.
    pub fn feel(&mut self, truth: V) -> V {
        if self.reels() == 0. {
            return truth;
        }
        let kick = V::new(self.chance(), 0., self.chance());
        self.sway += self.sway * (-DT / WANDER) + kick * (SWAY * self.reels());
        truth + self.sway
    }
    /// Is `miss`, how far balance lies outside the feet, worth a step?
    pub fn steps(&mut self, miss: f32, planted: f32) -> bool {
        if miss < knob(1, 0.013) + knob(43, 0.05) * (1. - planted / 0.25).max(0.) {
            return false;
        }
        if self.persona.counting.is_some_and(|c| self.steps >= c.steps) {
            self.spent = true;
            return false;
        }
        true
    }
    /// A step begins. Returns how far from its aim the foot will land.
    pub fn stepped(&mut self) -> V {
        self.steps += 1;
        if self.reels() == 0. {
            return V::ZERO;
        }
        V::new(self.chance(), 0., self.chance()) * (STRAY * self.reels())
    }
    /// A walking body takes its next step. No two are alike: nerves and muscles are never
    /// exact, and what is a little off stays so for some steps. Each of them about 1 in
    /// size, half of it slow.
    pub fn whims(&mut self) -> [f32; WHIMS] {
        use gait::taken::TOGETHER;
        // Two draws are closer to how people err than one.
        let moods = std::array::from_fn::<f32, 3, _>(|i| {
            let new = (self.chance() + self.chance()) * 1.22;
            self.mood[i] += (new * 2.1 - self.mood[i]) * 0.2;
            self.mood[i] + (self.chance() + self.chance()) * 0.85
        });
        std::array::from_fn(|i| {
            let shared: f32 = (0..3).map(|n| TOGETHER[n][i] * moods[n]).sum();
            let known: f32 = (0..3).map(|n| TOGETHER[n][i] * TOGETHER[n][i]).sum();
            shared + (1. - known).max(0.).sqrt() * (self.chance() + self.chance()) * 1.22
        })
    }
    /// Both feet stand and the body is over them.
    pub fn steady(&mut self) {
        self.steps = 0;
    }
    /// How little of the reach may be left before it lets go, with legs that have
    /// lost `tired` of their strength. Weak legs cannot catch a body that is far out,
    /// so the same loss of balance looks worse to them.
    fn doubt(&self, tired: f32) -> f32 {
        (1. - self.persona.grit) * (knob(150, DOUBT) + knob(151, WEARY) * tired)
    }
    /// Is it worth going on?
    fn judges(&self, margin: f32, tired: f32) -> Reason {
        if let Some(c) = self.persona.counting {
            return if self.spent {
                Reason::Count
            } else if margin < c.margin {
                Reason::Balance
            } else {
                Reason::None
            };
        }
        if margin >= self.doubt(tired) {
            Reason::None
        } else if knob(151, WEARY) * tired > knob(150, DOUBT) {
            // The legs weighed more in it than the loss of balance itself.
            Reason::Legs
        } else {
            Reason::Balance
        }
    }
    /// Go on fighting for balance? `margin` is what is left of the reach, `low` a
    /// body that has already sunk too far, `tired` the leg strength lost to steps.
    pub fn holds_on(&mut self, margin: f32, low: bool, tired: f32, stepping: bool, grabs: bool) -> bool {
        self.reason = Reason::None;
        self.choice = if margin <= 0. || low {
            Choice::GiveUp
        } else if !(grabs && knob(348, 1.) > 0.) && self.judges(margin, tired) != Reason::None {
            self.reason = self.judges(margin, tired);
            Choice::Brace
        } else if stepping {
            Choice::Step
        } else if grabs {
            Choice::Grab
        } else {
            Choice::Stand
        };
        self.ready = self.choice == Choice::Brace;
        matches!(self.choice, Choice::Step | Choice::Stand | Choice::Grab)
    }
    /// Falling: how long the hands have been on their way, none before they start.
    /// Whoever let go on purpose is ready at once, a slow mind is late.
    pub fn guards(&self, age: f32) -> Option<f32> {
        let late = self.persona.reaction - Persona::NORMAL.reaction;
        let since = if self.ready || late <= 0. {
            age
        } else {
            age - late
        };
        (since > 0.).then_some(since)
    }
    /// One tick of work on the way up, `effort::carry`, or of rest with none.
    pub fn labors(&mut self, effort: f32) {
        self.worn += (effort * knob(160, WORK) * self.persona.wearing - self.worn / knob(161, BREATH)) * DT;
        self.worn = self.worn.clamp(0., 1.);
    }
    /// A try to get up has just failed. Lie down and rest before the next one?
    /// Whoever has less grit stays down earlier.
    pub fn stays_down(&mut self) -> bool {
        let quits = self.worn > knob(162, ENOUGH) * (0.4 + 0.6 * self.persona.grit);
        if quits {
            (self.reason, self.choice) = (Reason::Breath, Choice::Rest);
        }
        quits
    }
    /// Lying: try to get up now?
    pub fn gets_up(&self, age: f32, speed: f32) -> bool {
        // The stubborn one tries again before all of its breath is back.
        let rested = self.reason != Reason::Breath || self.worn < knob(163, AGAIN) * self.persona.grit;
        age > 1.22 * (2. - self.persona.grit) && speed < 0.4 && rested
    }
    /// What it is doing off its feet. `age` is the time in this state.
    pub fn lies(&mut self, state: State, age: f32) {
        self.steps = 0;
        self.spent = false;
        self.choice = match state {
            State::Rising => Choice::Rise,
            State::Unconscious | State::Dead => Choice::Out,
            State::Fallen if age > 0.86 || self.reason == Reason::Breath => Choice::Rest,
            State::Fallen if self.guards(age).is_some_and(|t| t > 0.05) => Choice::Brace,
            _ => return,
        };
    }
}
/// Share of the reach at which a character without any grit gives up on fresh legs,
/// and how much more per share of leg strength lost.
const DOUBT: f32 = 0.5;
const WEARY: f32 = 1.5;
/// Share worn away per second of full effort, and seconds until most of it is back.
const WORK: f32 = 1.;
const BREATH: f32 = 6.;
/// How worn a character with full grit is when it stays down, and when it tries again.
const ENOUGH: f32 = 0.5;
const AGAIN: f32 = 0.25;
/// Seconds the false feeling takes to wander off, and its push per tick in m.
const WANDER: f32 = 0.7;
const SWAY: f32 = 0.0075;
/// Largest error of a foot's landing place, in m.
const STRAY: f32 = 0.18;
