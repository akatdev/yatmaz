//! Wounds. A weapon gives a body two things: a push, which is worked out like any other blow
//! (`World::blow`), and harm to the part that it meets. Harm takes strength from the muscles
//! around that part and it hurts. Everything else follows from there: a knee that cannot carry
//! gives way, an arm without strength hangs, and whoever still walks spares the leg that hurts.
//! Looking after the wound with a hand and curling up around it are postures the muscles are
//! asked for. Nothing pushes the body from outside but the weapon itself.
//! Without a wound nothing here changes anything.
use super::*;
use pose::smooth;
use tune::knob;
use rapier3d::prelude::{GenericJoint, JointAxesMask};
use vital::{Blood, Organ};

/// What a weapon does to a body with one hit of ordinary strength.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weapon {
    /// In N s, and within how many seconds, as in `World::blow`.
    pub momentum: f32,
    pub seconds: f32,
    /// How much of a limb it destroys, 0 to 1.
    pub harm: f32,
    /// What the torn flesh loses in ml/s, an estimate. Vessels and organs on its way come on
    /// top, see `vital.rs`.
    pub bleeds: f32,
    /// How much it stuns, 0 to 1. Only a blow to the head knocks out.
    pub stuns: f32,
    /// Goes in, and does not only bruise.
    pub pierces: bool,
    /// How far it goes in, how wide a hole it leaves there and how far a cutting edge lies in
    /// it to either side, in m. A club has none of them.
    pub deep: f32,
    pub hole: f32,
    pub edge: f32,
}
impl Weapon {
    /// A bullet by its momentum in N s and its energy in J where it strikes. It pushes no more
    /// than the gun that fires it: nobody is thrown back. What it destroys goes with the energy.
    /// How wide that tears the inside is an estimate.
    pub fn bullet(momentum: f32, energy: f32) -> Self {
        let harm = 1. - (-energy.max(0.) / 900.).exp();
        Self { momentum, seconds: 0., harm, bleeds: 5. * harm, stuns: 0.3 * harm, pierces: true, deep: 0.35, hole: 0.007 + energy.max(0.) / 70000., edge: 0. }
    }
    /// By name, for the lab and for games that do not want to know the numbers. The bullets are
    /// those of Karger and Kneubuehl, "On the physics of momentum in ballistics" (1996), at the
    /// muzzle, and 5.56 by the weight and speed of the bullet. The push of the others comes from
    /// measured people, the harm that they do is an estimate:
    /// - knife: 6 to 10 m/s, up to 800 N (Cranfield, core.ac.uk 42144033), tested on
    ///   vests with 20 to 50 J; 2 E / v of 30 J is 8 N s
    /// - slash: 107 N on average (the same), taken to last 0.08 s
    /// - sword: a blade of 1.17 kg swung at 12.1 m/s gives 14 N s with a peak of 912 N
    ///   (PubMed 39291257), so it is over in 0.025 s
    /// - spear: two hands thrust with a peak of 661 N at 4.65 m/s (Milks 2016), 420 N on
    ///   average, taken to last 0.09 s
    /// - club: a stick of 1 m brings 67 to 311 J (University of Bern), 150 J at 12.5 m/s are 24 N s
    pub fn named(name: &str) -> Option<Self> {
        let hand = |momentum, seconds, harm, bleeds, stuns, pierces, [deep, hole, edge]: [f32; 3]| Self { momentum, seconds, harm, bleeds, stuns, pierces, deep, hole, edge };
        Some(match name {
            ".22" => Self::bullet(0.8, 140.),
            "9mm" => Self::bullet(2.8, 490.),
            ".45" => Self::bullet(3.9, 505.),
            ".44" => Self::bullet(6.9, 1510.),
            "5.56" => Self::bullet(3.7, 1750.),
            ".308" => Self::bullet(7.9, 3270.),
            "12" => Self::bullet(12., 2400.),
            "knife" => hand(8., 0.06, 0.45, 3., 0., true, [0.11, 0.025, 0.]),
            "knife-slash" => hand(5., 0.08, 0.22, 2., 0., false, [0.02, 0.01, 0.06]),
            "sword" => hand(14., 0.025, 0.7, 6., 0.2, false, [0.05, 0.02, 0.07]),
            "spear" => hand(38., 0.09, 0.6, 5., 0., true, [0.18, 0.035, 0.]),
            "club" => hand(24., 0.012, 0.3, 0., 0.8, false, [0., 0., 0.]),
            _ => return None,
        })
    }
    /// What is left of it below so much fat, in m. A blade has less of its length left, a bullet
    /// is slowed down and a club cushioned, both of them estimates. Obese people come away from
    /// stabs and shots in the trunk with less harm ("armor phenomenon", Chen 2022).
    fn through(&self, fat: f32) -> f32 {
        if fat <= 0. {
            1.
        } else if self.shot() {
            1. - 0.5 * (fat / self.deep.max(0.05)).min(1.)
        } else if self.deep > 0. {
            // A swung edge has more behind it than a point.
            let lost = if self.edge > 0. { 0.5 } else { 1. };
            (1. - lost * fat / self.deep).max(0.25)
        } else {
            1. - 0.5 * fat / (fat + 0.06)
        }
    }
    pub(crate) fn shot(&self) -> bool {
        self.pierces && self.seconds <= 0.
    }
}
/// What a hit has done, for the game to show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Harm {
    pub part: usize,
    /// On the skin, in the world.
    pub at: [f32; 3],
    /// How much of the part is destroyed by now, all hits together, 0 to 1.
    pub harm: f32,
    pub pierced: bool,
    /// What this hit has reached inside, one `Organ::bit` each.
    pub organs: u16,
}
impl Harm {
    pub fn reached(&self, organ: Organ) -> bool {
        self.organs & organ.bit() != 0
    }
}
/// How somebody is, `World::health`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Health {
    /// Of each part, 0 sound to 1 destroyed.
    pub harm: [f32; N],
    /// The worst pain right now, 0 to 1. It eases, what is destroyed stays so.
    pub pain: f32,
    /// Share of the blood lost.
    pub lost: f32,
    /// How badly each leg limps, left and right.
    pub limp: [f32; 2],
    /// All of the blood it had, in ml, and how much runs out in a second right now.
    pub blood: f32,
    pub bleeds: f32,
    /// 1 wide awake, 0 out.
    pub wake: f32,
    /// Oxygen left, 1 in a sound body.
    pub oxygen: f32,
    /// Every organ hit so far, one `Organ::bit` each.
    pub organs: u16,
}
/// The place a hand looks after.
#[derive(Clone, Copy)]
pub(crate) struct Spot {
    pub part: usize,
    /// On the skin and out of it, both in the axes of the part.
    at: V,
    out: V,
    pub age: f32,
    harm: f32,
    /// In the neck, which belongs to the head.
    neck: bool,
}
/// The start that a hit gives: what the whole body does in the first second, before anybody
/// has thought about it. All of it are postures and pushes the muscles are asked for.
#[derive(Clone, Copy)]
struct Start {
    spot: Spot,
    /// 0 to 1.
    much: f32,
    /// Which way the weapon went, in the world and level.
    way: V,
}
impl Spot {
    /// 1 on the left, -1 on the right. On the trunk by how far off the middle it is, but nobody
    /// is hit so squarely that both sides do the same.
    fn side(&self) -> f32 {
        match self.part {
            LEFT_ARM..=LEFT_FIST | LEFT_LEG..=LEFT_FOOT => 1.,
            RIGHT_ARM..=RIGHT_FIST | RIGHT_LEG..=RIGHT_FOOT => -1.,
            _ => (self.at.x / 0.1).abs().clamp(0.6, 1.).copysign(self.at.x),
        }
    }
}
#[derive(Clone)]
pub(crate) struct Wounds {
    pub any: bool,
    harm: [f32; N],
    pain: [f32; N],
    /// The first moment, in which a struck limb does nothing at all.
    jar: [f32; N],
    /// The same for the whole body after a bad wound of the trunk.
    shock: f32,
    /// Seconds until the legs let go after a wound of the trunk that is bad, but not bad enough
    /// to fell at once.
    buckles: Option<f32>,
    /// 1 while it walks, and 0 again a moment after. Bent over for air nobody walks on.
    strides: f32,
    /// What fire has done to each part, how it hurts, and how little of that panic lets
    /// through, see `fire.rs`.
    burnt: [f32; N],
    numbed: f32,
    /// Legs that will not carry a burning body any longer.
    pub yields: bool,
    pub blood: Blood,
    /// So heavy for its strength that it needs both legs: shot in one it does not stagger on.
    stops: bool,
    might: [f32; N],
    pub limp: [f32; 2],
    pub spot: Option<Spot>,
    start: Option<Start>,
}
impl Default for Wounds {
    fn default() -> Self {
        Self { any: false, harm: [0.; N], pain: [0.; N], jar: [0.; N], shock: 0., buckles: None, strides: 0., burnt: [0.; N], numbed: 0., yields: false, blood: Blood::default(), stops: false, might: [1.; N], limp: [0.; 2], spot: None, start: None }
    }
}
/// Seconds until most of the pain has gone, and the share of the harm that goes on hurting.
const EASE: f32 = 9.;
const LASTS: f32 = 0.45;
/// Seconds before the first hand is on its way.
const LATE: f32 = 0.2;
/// Nobody puts weight on a leg this bad.
pub(crate) const USELESS: f32 = 0.8;

/// How much of the muscles that move joint `i` lies in `part`, 0 to 1. The thigh stretches
/// the knee and the shin holds the ankle.
fn feels(i: usize, part: usize) -> f32 {
    let limb = |a: usize| (a..a + 3).contains(&i) && (a..a + 3).contains(&part);
    for a in [LEFT_ARM, RIGHT_ARM, LEFT_LEG, RIGHT_LEG] {
        if limb(a) {
            return [[0.9, 0.3, 0.1], [1., 0.5, 0.15], [0.7, 1., 1.]][i - a][part - a];
        }
    }
    match (part, i) {
        (HEAD, HEAD) => 0.4,
        (CHEST, WAIST | CHEST) => 0.4,
        (CHEST, LEFT_ARM..=RIGHT_FIST) => 0.3,
        (WAIST, WAIST | CHEST) => 0.6,
        (WAIST, LEFT_LEG | RIGHT_LEG) => 0.25,
        (PELVIS, WAIST) => 0.4,
        (PELVIS, LEFT_LEG | RIGHT_LEG) => 0.6,
        _ => 0.,
    }
}

impl Start {
    /// 0 to 1: how far it has got, where it arrives `late` s after the rest.
    fn at(&self, late: f32) -> f32 {
        let t = self.spot.age - late;
        smooth((t - 0.03) / knob(736, 0.09)) * (1. - smooth((t - 0.22) / knob(737, 0.5)))
    }
    /// The same for the very first jerk, sharper and sooner over.
    fn snap(&self, late: f32) -> f32 {
        let t = self.spot.age - late;
        smooth(t / knob(752, 0.05)) * (1. - smooth((t - knob(753, 0.13)) / knob(754, 0.25)))
    }
}

impl Wounds {
    /// What is left of the strength of joint `i`, 1 in a sound body.
    pub fn might(&self, i: usize) -> f32 {
        self.might[i]
    }
    /// A wound of the trunk so bad that the legs do not hold any more, a moment after it.
    pub fn fails(&self) -> bool {
        self.blood.cut_off()
            || self.yields
            || self.shock > 0.4 && self.start.is_some_and(|s| s.spot.age > knob(745, 0.2) && s.spot.age < 1.)
            || self.buckles.is_some_and(|t| t <= 0.)
    }
    /// 0 to 1: a wound of the trunk that nobody stands up to.
    fn heavy(&self) -> f32 {
        smooth((self.shock - 0.1) / 0.3)
    }
    /// What such a wound leaves of the tension that a lying body keeps.
    pub fn slack(&self) -> f32 {
        1. - knob(774, 0.8) * self.heavy()
    }
    /// What blood and breath leave of all muscles.
    pub fn vigor(&self) -> f32 {
        self.blood.vigor()
    }
    pub fn faint(&self) -> bool {
        self.blood.faint()
    }
    pub fn dead(&self) -> bool {
        self.blood.dead()
    }
    /// Too weak to try to get up.
    pub fn spent(&self) -> bool {
        self.blood.cut_off() || self.vigor() < knob(855, 0.6)
    }
    pub fn worst(&self) -> f32 {
        self.pain.iter().copied().fold(0., f32::max)
    }
    /// A leg that carries nothing: no walking and no getting up.
    pub fn lamed(&self) -> bool {
        self.limp[0].max(self.limp[1]) > knob(711, USELESS)
    }
    fn add(&mut self, spot: Spot, harm: f32, way: V, eager: f32) {
        self.any = true;
        let i = spot.part;
        self.harm[i] = 1. - (1. - self.harm[i]) * (1. - harm);
        // Everything hurts more at first than it will later.
        self.pain[i] = 1. - (1. - self.pain[i]) * (1. - harm.sqrt().min(1.));
        if i <= CHEST {
            self.shock = self.shock.max(smooth((harm - 0.4) / 0.45));
            // An estimate: from one second to three, the worse the sooner.
            if (0.55..knob(861, 0.605)).contains(&harm) {
                self.buckles = Some(1. + 40. * (0.605 - harm) + spot.at.x.abs() * 10.);
            }
        } else if spot.neck {
            // The legs only give for a moment.
            self.shock = self.shock.max(0.35 * smooth((harm - 0.4) / 0.45));
        } else if i > HEAD {
            // Beyond 1 it lasts longer, and a limb cut half through is gone for a while.
            self.jar[i] = self.jar[i].max(knob(724, 2.) * harm + knob(727, 14.) * (harm - 0.5).max(0.));
        }
        // A second hit starts it anew, but a scratch does not end a bad one.
        let much = eager * harm.sqrt().min(1.);
        if self.start.is_none_or(|s| much > s.much * s.at(0.)) {
            self.start = Some(Start { spot, much, way: flat(way).normalize_or_zero() });
        }
        // The hand goes to whatever is worst.
        if self.spot.is_none_or(|s| harm >= s.harm * 0.7) {
            self.spot = Some(spot);
        }
        self.weigh();
    }
    /// The first flame on it.
    pub fn scorches(&mut self, kilos: f32, tall: f32, frailty: f32) {
        if !self.any {
            self.blood.fill(kilos, tall, frailty);
        }
        self.any = true;
    }
    /// What fire does in a tick: how far each part is burnt through and how much it hurts, the
    /// share of the breath that is smoke, and how much of the pain drowns in panic.
    pub fn scorch(&mut self, burnt: [f32; N], sears: [f32; N], smoke: f32, numbed: f32) {
        self.burnt = burnt;
        self.numbed = numbed;
        self.blood.smoke += (smoke - self.blood.smoke) * (DT / 1.5);
        for (pain, sear) in self.pain.iter_mut().zip(sears) {
            *pain = pain.max(sear);
        }
        // Once it is out the hands go to the worst of it.
        if self.spot.is_none() && numbed < 0.2 {
            let worst = (0..N).max_by(|a, b| sears[*a].total_cmp(&sears[*b])).unwrap();
            if sears[worst] > 0.25 {
                self.spot = Some(Spot { part: worst, at: V::Z * 0.1, out: V::Z, age: 0., harm: 0.5 * sears[worst], neck: false });
            }
        }
    }
    fn weigh(&mut self) {
        let vigor = self.vigor() * (1. - 0.3 * self.harm[CHEST]);
        // What a bad wound of the trunk takes. One leg goes first, the one on that side, and
        // the body falls over it.
        let gone = |i: usize| {
            let Some(s) = self.start else { return 0.93 * self.shock };
            let near = (LEFT_LEG..=LEFT_FOOT).contains(&i) == (s.spot.side() > 0.);
            let [late, long] = if i < LEFT_LEG { [0., knob(760, 0.2)] } else if near { [0.05, 0.12] } else { [knob(756, 0.2), knob(757, 0.35)] };
            0.93 * self.shock * smooth((s.spot.age - late) / long)
        };
        // Pain alone keeps a muscle from giving all it has.
        // Burnt skin leaves the muscle below it alone for the most part.
        let hurt: [f32; N] = std::array::from_fn(|p| (0.95 * self.harm[p]).max(knob(712, 0.6) * self.pain[p] * (1. - self.numbed)).max(0.5 * self.burnt[p] * (1. - 0.6 * self.numbed)).max(self.jar[p]).min(1.));
        self.might = std::array::from_fn(|i| {
            let worst = (0..N).map(|p| feels(i, p) * hurt[p]).fold(0., f32::max);
            if self.blood.numb[i] {
                return 0.01;
            }
            (1. - worst).max(0.06) * vigor * (1. - gone(i))
        });
        self.limp = [LEFT_LEG, RIGHT_LEG].map(|a| {
            hurt[a..a + 3].iter().copied().fold(0.45 * hurt[PELVIS], f32::max)
        });
    }
    /// `fast` and `hand` as in `Blood::step`.
    pub fn step(&mut self, fast: f32, hand: Option<usize>, walks: bool) {
        self.strides = if walks { 1. } else { (self.strides - DT / knob(865, 0.8)).max(0.) };
        for (pain, harm) in self.pain.iter_mut().zip(self.harm) {
            let rest = LASTS * harm;
            *pain += (rest - *pain) * (DT / EASE);
        }
        for jar in &mut self.jar {
            *jar *= 1. - DT / knob(725, 0.5);
        }
        self.shock *= 1. - DT / knob(726, 4.);
        self.buckles = self.buckles.map(|t| t - DT).filter(|t| *t > -0.5);
        self.blood.step(fast, hand);
        if let Some(s) = &mut self.spot {
            s.age += DT;
        }
        if let Some(s) = &mut self.start {
            s.spot.age += DT;
        }
        self.weigh();
    }
    /// What the first jerk adds to joint `i`, and how hard its muscles pull whatever else they
    /// have lost. It goes where the weapon went and differs with the place: the struck side is
    /// taken along, the head stays behind, and only then does the body close around the wound.
    pub fn flinch(&self, i: usize) -> (V, f32) {
        let Some(s) = self.start.filter(|s| s.spot.age < 0.6) else { return (V::ZERO, 0.) };
        let part = s.spot.part;
        // The nearest muscles first, the hands last.
        let now = s.much.sqrt() * s.snap(match i { HEAD => 0.02, LEFT_ARM..=RIGHT_FIST if part != i => 0.03, _ => 0. });
        if now == 0. {
            return (V::ZERO, 0.);
        }
        if self.blood.numb[i] {
            return (V::ZERO, 0.);
        }
        let own = if matches!(i, LEFT_ARM..=LEFT_FIST | LEFT_LEG..=LEFT_FOOT) { 1. } else { -1. };
        let side = s.spot.side();
        let behind = s.spot.out.z < -0.5;
        // From ahead the struck side goes back, from behind it comes forward.
        let twist = side * if behind { -1. } else { 1. };
        let near = own == side.signum();
        let bend = match (part, i) {
            (LEFT_ARM..=RIGHT_FIST, WAIST) => V::new(0., 0.25 * twist, 0.05 * side),
            (LEFT_ARM..=RIGHT_FIST, CHEST) => V::new(-0.1, 0.7 * twist, 0.1 * side),
            (LEFT_ARM..=RIGHT_FIST, HEAD) => V::new(0.15, -0.3 * twist, 0.25 * side),
            // The arm itself is flung along, the forearm trails.
            (LEFT_ARM..=RIGHT_FIST, LEFT_ARM | RIGHT_ARM) if near => V::new(if behind { -0.9 } else { 0.8 }, 0., 0.5 * own),
            (LEFT_ARM..=RIGHT_FIST, 5 | 8) if near => V::X * -0.7,
            (LEFT_ARM..=RIGHT_FIST, LEFT_ARM | RIGHT_ARM) => V::new(-0.5, 0., 0.3 * own),
            (LEFT_ARM..=RIGHT_FIST, 5 | 8) => V::X * -1.1,
            // A leg gives and the trunk falls over to it, the arms go out for balance.
            (LEFT_LEG.., WAIST) => V::new(0.1, 0.1 * side, -0.2 * side),
            (LEFT_LEG.., CHEST) => V::new(0.1, 0.2 * side, -0.25 * side),
            (LEFT_LEG.., HEAD) => V::new(0.3, 0.2 * side, 0.),
            (LEFT_LEG.., LEFT_ARM | RIGHT_ARM) => if near { V::new(-0.3, 0., 0.3 * own) } else { V::new(0.1, 0., 0.9 * own) },
            (LEFT_LEG.., 5 | 8) => V::X * if near { -0.9 } else { -0.4 },
            (HEAD, HEAD) => V::new(if behind { 0.4 } else { -0.4 }, 0.4 * twist, 0.),
            // The back is hollowed, the head thrown up and the elbows go back.
            (_, WAIST) if behind => V::new(-0.25, 0.15 * twist, 0.),
            (_, CHEST) if behind => V::new(-0.4, 0.4 * twist, 0.1 * side),
            (_, HEAD) if behind => V::new(-0.5, 0., 0.),
            (_, LEFT_ARM | RIGHT_ARM) if behind => V::new(if near { 0.7 } else { 0.3 }, 0., own * if near { 0.7 } else { 0.45 }),
            // The belly is pulled in: the only place that folds the body at once.
            (WAIST | PELVIS, WAIST) => V::new(0.4, 0.2 * twist, -0.15 * side),
            (WAIST | PELVIS, CHEST) => V::new(0.3, 0.3 * twist, -0.15 * side),
            (WAIST | PELVIS, HEAD) => V::new(-0.1, 0., 0.),
            (_, WAIST) => V::new(-0.2, 0.2 * twist, 0.05 * side),
            (_, CHEST) => V::new(-0.25, 0.6 * twist, 0.1 * side),
            (_, HEAD) => V::new(0.4, -0.2 * twist, 0.),
            // Struck this badly the elbows bend and stay with the ribs: arms flung ahead fly on
            // by themselves once the strength has gone, and land as props.
            (CHEST, LEFT_ARM | RIGHT_ARM) if self.heavy() > 0. => V::new(knob(772, 0.2), 0., if near { 0.5 } else { 0.25 } * own),
            (CHEST, 5 | 8) if !behind && self.heavy() > 0. => V::X * (knob(773, -2.) + if near { 0.3 } else { 0. }),
            (_, LEFT_ARM | RIGHT_ARM) => if near { V::new(0.15, 0., 0.6 * own) } else { V::new(-0.35, 0., 0.25 * own) },
            (_, 5 | 8) => V::X * if near { -0.6 } else { -1.1 },
            _ => V::ZERO,
        };
        (bend * (now * knob(729, 1.)), now)
    }
    /// How far the knees give, in m: at once with the start, a little as long as a trunk or an
    /// arm hurts, and all the way under a body that has no strength left. On a hurt leg lasting
    /// bent knees made most bodies fall seconds later.
    pub fn dip(&self) -> f32 {
        let Some(s) = self.start else { return 0. };
        let first = s.much * s.at(0.03) * if s.spot.part >= LEFT_LEG { knob(730, 0.13) } else { knob(731, 0.09) };
        // A leg shot to pieces folds as well.
        let legs = [LEFT_LEG, RIGHT_LEG].iter().flat_map(|a| &self.harm[*a..a + 2]).fold(0f32, |a, b| a.max(*b));
        let folds = smooth((legs - 0.6) / 0.25) * (1. - smooth((s.spot.age - 1.) / 1.));
        let gone = knob(732, 0.4) * self.shock.max(folds) * smooth(s.spot.age / knob(750, 0.6));
        let lasts = if s.spot.part >= LEFT_LEG { 0. } else { knob(733, 0.05) * self.worst() };
        first.max(lasts * smooth(s.spot.age / 0.3)).max(gone).max(knob(859, 0.14) * self.fades())
    }
    /// How the pelvis tilts and turns with it: the hip of a shot leg drops, a struck trunk turns
    /// the struck side away.
    pub fn slant(&self) -> V {
        let Some(s) = self.start else { return V::ZERO };
        let (now, side) = (s.much * s.at(0.), s.spot.side());
        let ahead = if s.spot.out.z < -0.5 { -1. } else { 1. };
        let first = if s.spot.part >= LEFT_LEG {
            V::new(0.15, -0.15 * side, -0.25 * side)
        } else {
            V::new(0., 0.2 * side * ahead, -0.06 * side)
        };
        // Struck in the chest or the back it leans away from there on its hips as well.
        let lean = if ahead > 0. { -knob(758, 0.1) } else { knob(761, 0.15) };
        let back = if s.spot.part == CHEST { V::X * (lean * s.much * s.snap(0.)) } else { V::ZERO };
        let folds = V::new(if ahead > 0. { 0. } else { knob(759, 0.2) }, 0.3 * side, -0.4 * side) * (self.shock * smooth(s.spot.age / 0.4));
        let lasts = if s.spot.part >= LEFT_LEG { V::Z * (-0.1 * side * self.care()) } else { V::ZERO };
        first * (now * knob(744, 1.)) + back + folds + lasts + V::Z * (0.05 * self.rhythm()[0] * self.care())
    }
    /// The step away from it, if it was bad enough for one but leaves the legs under the body.
    /// The foot on the struck side goes, a shot leg only a little.
    pub fn startle(&self) -> Option<(V, usize)> {
        let s = self.start.filter(|s| s.much > 0.5 && self.shock < 0.4 && (0.12..0.4).contains(&s.spot.age))?;
        let far = if s.spot.part >= LEFT_LEG { knob(747, 0.1) } else { knob(748, 0.35) };
        Some((s.way * (far * s.much), usize::from(s.spot.side() < 0.)))
    }
    /// Which way the legs push the body off, away from what struck it, in m of the soles.
    pub fn flees(&self) -> V {
        let Some(s) = self.start else { return V::ZERO };
        let t = (s.spot.age - 0.05) / knob(735, 0.3);
        if !(0. ..1.).contains(&t) {
            return V::ZERO;
        }
        s.way * (s.much * knob(734, 0.1) * (4. * t * (1. - t)))
    }
    /// Struck while walking: the share of its speed at which it staggers on. None once that is
    /// over, or if there is nothing left to stagger with.
    pub fn reels(&self) -> Option<f32> {
        let shin = |p: usize| p > LEFT_LEG && p != RIGHT_LEG;
        let s = self.start.filter(|s| !(self.stops && s.spot.part >= LEFT_LEG && s.spot.harm > 0.3)).filter(|s| s.spot.age < knob(762, 1.) && self.shock < 0.4 && !shin(s.spot.part))?;
        // The first moment takes the most of it.
        Some(knob(763, 0.7) * (1. - knob(764, 0.5) * s.spot.age / knob(762, 1.)) * (1. - knob(770, 0.7) * s.snap(0.)))
    }
    /// Nobody walks on without air, or once the legs are about to go.
    pub fn halts(&self) -> bool {
        self.blood.chokes() > 0.5 || self.fades() > knob(862, 0.7)
    }
    /// Share of the speed asked for that pain in the trunk leaves.
    pub fn pace(&self) -> f32 {
        ((1. - 0.7 * self.blood.chokes()) * (1. - 0.6 * self.fades()) - (knob(765, 0.7) * self.pain[..=CHEST].iter().copied().fold(0., f32::max)).max(knob(767, 0.5) * self.worst())).max(0.)
    }
    /// How hard the body holds on to the wound: quickly there, and it lets go as the pain eases.
    fn care(&self) -> f32 {
        self.spot.map_or(0., |s| {
            let hurts = smooth((self.pain[s.part] - 0.12) / 0.3);
            // Nobody lets go of the own throat, or of a wound that pours.
            let holds = if s.neck { 1. } else { smooth((self.blood.pours - 5.) / 5.) };
            smooth((s.age - knob(768, LATE)) / 0.25) * hurts.max(holds)
        })
    }
    /// Where hand `k` should be to look after the wound, seen from the shoulder in the axes of
    /// the chest, if that hand does it at all.
    pub fn tends(&self, w: &PhysicsWorld, rig: &Rig, k: usize) -> Option<V> {
        let s = self.spot.filter(|_| self.care() > 0.05)?;
        let side = if k == 0 { 1. } else { -1. };
        let arm = [LEFT_ARM, RIGHT_ARM][k];
        // A hand without strength looks after nothing, and none reaches its own arm.
        if self.might[arm] < 0.35 || self.might[arm + 1] < 0.35 || (arm..arm + 3).contains(&s.part) {
            return None;
        }
        if s.neck {
            return self.throttles(w, rig, k, s);
        }
        // The hand that gets there best goes first. In front of the chest that is the one from
        // the other side. Nobody gets to the own back.
        let first = match s.part {
            LEFT_ARM..=RIGHT_FIST => true,
            WAIST | PELVIS => s.out.z > -0.5 && (k == 0) == (s.at.x > 0.03),
            CHEST => s.out.z > -0.5 && (k == 1) == (s.at.x > -0.03),
            HEAD => (k == 0) == (s.at.x > 0.),
            // The knee and what is below it are too far down for whoever stands.
            LEFT_LEG | RIGHT_LEG => (s.part == LEFT_LEG) == (k == 0),
            _ => false,
        };
        // On the belly the other one follows and lies below it.
        // Around a big belly it would cost a walking body its balance.
        let free = self.strides < 1. || rig.paunch() < 0.12;
        let second = !first && free && s.part == WAIST && s.out.z > -0.5 && s.age > knob(738, 0.45);
        if !first && !second {
            return None;
        }
        let body = w.bodies[rig.body[s.part]].position();
        let chest = w.bodies[rig.body[CHEST]].position();
        // The hand lies on the skin, not in it. Bent over, it would slip down off the belly.
        let up = if s.part == WAIST { 0.05 } else { 0. };
        let beside = if second {
            V::new(0.07 * side, -0.09, 0.)
        } else if matches!(s.part, LEFT_LEG | RIGHT_LEG) {
            // Nobody reaches over a big belly down to the front of the thigh, but past it.
            V::new(knob(872, 1.) * side, knob(873, 1.), -knob(874, 0.5)) * rig.paunch()
        } else {
            V::ZERO
        };
        let at = body.transform_point(s.at + s.out * 0.05 + V::Y * up + beside);
        let shoulder = chest.transform_point(rig.frame.anchors(arm).0);
        let d = chest.rotation.inverse() * (at - shoulder);
        // The middle of the thigh is just out of reach, and the hand presses as near as it gets.
        let far = if matches!(s.part, LEFT_LEG | RIGHT_LEG) { 0.85 } else { 0.68 };
        (d.length() < far * rig.frame.arm()).then(|| d.clamp_length_max(0.63 * rig.frame.arm()))
    }
    /// Both hands on the own neck, one after the other: on the throat side by side. The side of
    /// the neck is too near for the hand on that side, so the other one goes there and this one
    /// lies over the throat.
    fn throttles(&self, w: &PhysicsWorld, rig: &Rig, k: usize, s: Spot) -> Option<V> {
        let side = if k == 0 { 1. } else { -1. };
        let near = (k == 0) == (s.at.x > 0.);
        if near && s.age < knob(856, 0.4) {
            return None;
        }
        // Behind the neck there is nothing to hold.
        if s.out.z < -0.7 {
            return None;
        }
        let beside = s.at.x.abs() > 0.02;
        let (x, y) = if !beside { (0.04 * side, knob(863, -0.14)) } else { (if near { 0. } else { s.at.x.signum() * knob(866, 0.1) }, knob(867, -0.22)) };
        let at = V::new(x, y * rig.frame.long[HEAD], knob(864, 0.09));
        let head = w.bodies[rig.body[HEAD]].position();
        let chest = w.bodies[rig.body[CHEST]].position();
        let shoulder = chest.transform_point(rig.frame.anchors([LEFT_ARM, RIGHT_ARM][k]).0);
        Some(chest.rotation.inverse() * (head.transform_point(at) - shoulder))
    }
    /// Both hands are on their way to the own neck.
    pub fn throttled(&self) -> bool {
        self.spot.is_some_and(|s| s.neck && s.out.z > -0.7 && s.age > LATE)
    }
    /// The segment whose worst wound a hand presses on, if one does.
    pub fn pressed(&self, w: &PhysicsWorld, rig: &Rig) -> Option<usize> {
        let s = self.spot.filter(|s| s.age > 0.3)?;
        let at = w.bodies[rig.body[s.part]].position().transform_point(s.at);
        let there = |arm: usize| !(arm..arm + 3).contains(&s.part) && self.might[arm] > 0.35 && w.bodies[rig.body[arm + 2]].translation().distance(at) < if s.neck { 0.18 } else { 0.15 };
        (there(LEFT_ARM) || there(RIGHT_ARM)).then_some(s.part)
    }
    /// 0 to 1: how far it has faded, shown by a head that sinks and knees that give.
    fn fades(&self) -> f32 {
        smooth((1. - self.blood.vigor()) / 0.5)
    }
    /// How far a joint of the trunk bends around the wound.
    pub fn curl(&self, i: usize) -> V {
        let Some(s) = self.spot else { return V::ZERO };
        // Weak from the loss of blood everything hangs, and whoever gets no air heaves for it.
        let (faded, choked) = (self.fades(), self.blood.chokes());
        let sinks = if faded > 0. || choked > 0. {
            let gasp = (knob(857, 6.5) * s.age).sin() * choked;
            match i {
                HEAD => V::X * (0.45 * faded - 0.3 * gasp),
                CHEST => V::X * (0.12 * faded + 0.16 * gasp + knob(858, 0.15) * choked * (1. - self.strides)),
                _ => V::X * (0.1 * faded + 0.06 * gasp + knob(858, 0.15) * choked * (1. - self.strides)),
            }
        } else {
            V::ZERO
        };
        if s.neck {
            let side = if s.at.x.abs() > 0.02 { s.at.x.signum() } else { 0. };
            let much = self.care();
            return sinks + match i {
                // The chin comes down on the hands, or the ear on the shoulder.
                HEAD => V::new(0.35, 0., -0.35 * side),
                _ => V::new(if side == 0. { 0.14 * (1. - self.strides) } else { 0.08 }, 0., -0.08 * side),
            } * much;
        }
        let much = self.care() * self.pain[s.part];
        sinks + self.folds(s, i, much)
    }
    fn folds(&self, s: Spot, i: usize, much: f32) -> V {
        let far = match (s.part, i) {
            (WAIST | PELVIS, WAIST | CHEST) => knob(713, 0.5),
            (CHEST, WAIST | CHEST) => 0.28,
            // Limping it leans on it more, that steadies the steps.
            (LEFT_LEG | RIGHT_LEG, WAIST | CHEST) => 0.2 + knob(769, 0.2) * smooth((s.age - 1.) / 1.5),
            (LEFT_ARM..=RIGHT_FIST, WAIST | CHEST) => 0.12,
            (HEAD, WAIST | CHEST) => 0.15,
            // It looks at the wound first and then up again at where that came from, and the
            // head sinks and comes up with the pain.
            (_, HEAD) => {
                let up = smooth((s.age - 0.8) / 0.5);
                let [slow, breath] = self.rhythm();
                return V::new(0.45 - 0.6 * up + (0.14 * slow + 0.05 * breath) * up, 0.35 * s.side() * (1. - up) + 0.12 * slow * up, 0.) * much.max(0.4 * self.care());
            }
            _ => return V::ZERO,
        };
        // Around the wound and not only forward: over to the side it is on, and away with a
        // back that was struck.
        let side = match s.part {
            LEFT_ARM..=LEFT_FIST | LEFT_LEG..=LEFT_FOOT => 0.7,
            RIGHT_ARM..=RIGHT_FIST | RIGHT_LEG..=RIGHT_FOOT => -0.7,
            _ => s.out.x,
        };
        let ahead = if s.part <= CHEST && s.out.z < -0.5 { -0.5 } else { 1. - 0.5 * side.abs() };
        // In pain nobody holds still: it heaves with the breath and rocks slowly.
        let [slow, breath] = self.rhythm();
        let heave = if i == CHEST { knob(740, 0.09) * breath } else { knob(741, 0.08) * slow };
        V::new(ahead * far + heave, 0., -0.6 * side * far + 0.5 * knob(741, 0.08) * slow) * much
    }
    /// Two slow waves, -1 to 1: the rocking and the breath. They depend on the wound alone, so
    /// the same hit gives the same body.
    fn rhythm(&self) -> [f32; 2] {
        let Some(s) = self.spot else { return [0.; 2] };
        let t = s.age + 3. * s.harm + 7. * s.at.x;
        [(1.7 * t).sin() * 0.7 + (2.9 * t + 1.).sin() * 0.3, (4.4 * t).sin()]
    }
    /// How far the weight wanders between the feet meanwhile, as a share of their distance.
    pub fn restless(&self) -> f32 {
        self.rhythm()[0] * self.care() * self.worst() * knob(742, 0.3)
    }
    /// Lying awake with it: the leg on the hurt side is drawn up and stretched again, the other
    /// one less and at other times. Angle, and how hard the muscles pull.
    pub fn writhe(&self, i: usize) -> Option<(V, f32)> {
        if !matches!(i, LEFT_LEG | RIGHT_LEG | 11 | 14) {
            return None;
        }
        let s = self.spot?;
        let own = (if i < RIGHT_LEG { 1. } else { -1. }) == s.side().signum();
        let [slow, breath] = self.rhythm();
        if self.blood.numb[i] {
            return None;
        }
        let much = self.care() * self.pain[s.part] * (1. - self.shock).max(0.25);
        let up = if own { 0.6 + 0.4 * slow } else { 0.2 - 0.2 * slow + 0.08 * breath };
        Some((V::X * if matches!(i, 11 | 14) { 1.7 * up } else { -1.1 * up }, much))
    }
    /// How far out the elbow goes when a hand looks after the wound. To get to the other arm
    /// it has to come around in front of the chest.
    pub fn elbow(&self, rig: &Rig) -> f32 {
        if self.spot.is_some_and(|s| s.neck) {
            knob(860, 1.5)
        } else if self.spot.is_some_and(|s| matches!(s.part, LEFT_ARM..=RIGHT_FIST)) { knob(743, 1.7) } else {
            // And further out around a wide belly to what is below it.
            let around = self.spot.is_some_and(|s| s.part != CHEST);
            knob(722, 1.1) + if around { knob(871, 5.) * rig.paunch() } else { 0. }
        }
    }
    /// A hurt arm is held bent in front of the body, where the other hand gets to it. With a
    /// wound elsewhere the arm that has nothing to do is only a little tense.
    pub fn nurse(&self, i: usize) -> V {
        let Some(s) = self.spot.filter(|_| i >= LEFT_ARM) else { return V::ZERO };
        let own = if i < RIGHT_ARM { 1. } else { -1. };
        let mine = matches!(s.part, LEFT_ARM..=RIGHT_FIST) && (s.part < RIGHT_ARM) == (i < RIGHT_ARM);
        let much = self.care() * self.pain[s.part].max(0.3);
        match i {
            LEFT_ARM | RIGHT_ARM if mine => V::new(-0.7, -0.5 * own, 0.1 * own) * much,
            5 | 8 if mine => V::X * (-2.2 * much),
            LEFT_ARM | RIGHT_ARM => V::new(-0.1, 0., 0.25 * own) * much,
            5 | 8 => V::X * (-0.8 * much),
            _ => V::ZERO,
        }
    }
}

impl World {
    /// `weapon` meets `part` at `at` in the world, going along `direction`. `force` is how hard
    /// it is used, 1 as usual and up to 2. The push, the harm and what the body does about both
    /// begin at once. Only for bodies on their own muscles, `untether` or `crowd`.
    /// None, and nothing happens, for impossible numbers.
    pub fn strike(&mut self, id: usize, part: usize, at: [f32; 3], direction: [f32; 3], weapon: Weapon, force: f32) -> Option<Harm> {
        let way = V::from(direction);
        if !way.is_finite() || way.length() < 1e-6 || !force.is_finite() || !weapon.harm.is_finite() {
            return None;
        }
        let (way, force) = (way.normalize(), force.clamp(0., 2.));
        if !self.blow(id, part, at, (way * weapon.momentum * force).to_array(), weapon.seconds) {
            return None;
        }
        let f = &mut self.characters[id];
        let frailty = f.mind.persona.frailty();
        let body = self.world.bodies[f.rig.body[part]].position();
        let fat = f.rig.padding(part, body.inverse_transform_point(V::from(at)));
        let through = weapon.through(fat);
        // Nothing of an old bone but its toughness is known to be 40% lower, up to 99 years
        // (Berkeley Lab, newscenter.lbl.gov ?p=1193). Only what breaks bones feels it.
        let brittle = if weapon.pierces || weapon.deep > 0. { 1. } else { 1. + knob(870, 0.4) * frailty };
        let harm = (weapon.harm * force * through * brittle).clamp(0., 0.98);
        let organs = vital::reached(&self.world, &f.rig, part, V::from(at), way, &weapon, force);
        let neck = vital::neck(part, body.inverse_transform_point(V::from(at)), f.rig.frame.long[HEAD]);
        let (mut on, out) = (body.inverse_transform_point(V::from(at)), body.rotation.inverse() * -way);
        if neck {
            // The skin of the neck lies deeper than the shape of the head.
            let ahead = flat(out).normalize_or(V::Z);
            let beside = (flat(on) - ahead * flat(on).dot(ahead)).clamp_length_max(0.045);
            on = V::Y * on.y + beside + ahead * (0.0025 - beside.length_squared()).sqrt();
        }
        let spot = Spot { part, at: on, out, age: 0., harm, neck };
        if neck && f.rig.throat.is_empty() {
            for (hand, own) in [(LEFT_FIST, HEAD), (LEFT_FIST, CHEST), (RIGHT_FIST, HEAD), (RIGHT_FIST, CHEST), (RIGHT_FIST, LEFT_FIST), (LEFT_FIST, RIGHT_ARM + 1), (RIGHT_FIST, LEFT_ARM + 1)] {
                let mut joint = GenericJoint::new(JointAxesMask::empty());
                joint.set_contacts_enabled(false);
                let joint = self.world.insert_impulse_joint(f.rig.body[own], f.rig.body[hand], joint);
                f.rig.throat.push(joint);
            }
        }
        // In the middle of a stride a shin has less to spare for it.
        let walks = f.stand.as_ref().is_some_and(|s| s.gait.walk.is_some());
        let eager = if walks && !matches!(part, LEFT_LEG | RIGHT_LEG) && part > RIGHT_FIST { knob(728, 0.7) } else { 1. };
        if !f.rig.hurt.any {
            f.rig.hurt.blood.fill(f.rig.build.kilos(), 1.75 + f.rig.frame.neck(), frailty);
            f.rig.hurt.stops = f.rig.burden > knob(876, 1.15);
        }
        f.rig.hurt.add(spot, harm, way, eager);
        f.rig.hurt.blood.open(part, weapon.bleeds * force * through, &organs, weapon.hole);
        f.rig.hurt.weigh();
        let told = Harm { part, at, harm: f.rig.hurt.harm[part], pierced: weapon.pierces, organs: organs.iter().fold(0, |all, o| all | o.0.bit()) };
        if matches!(f.state, State::Dead) {
            return Some(told);
        }
        let stun = weapon.stuns * force;
        if told.reached(Organ::Brain) {
            if weapon.pierces && harm > 0.35 {
                f.health = 0.;
                f.change(State::Dead);
            } else {
                f.rig.hurt.blood.coma = true;
                f.change(State::Unconscious);
            }
            return Some(told);
        }
        if part == HEAD && !neck && (stun > 0.6 || weapon.shot()) {
            f.change(State::Unconscious);
            return Some(told);
        }
        // The limb lets go of what it does before anybody has thought about it.
        f.startled(part, knob(714, 90.) * harm);
        if part == HEAD {
            f.startled(CHEST, 40. * stun);
        }
        // A wound this bad in the trunk takes the legs away as well.
        if part <= CHEST && harm > 0.55 {
            let much = knob(715, 200.) * (harm - 0.5);
            [LEFT_LEG, RIGHT_LEG].into_iter().for_each(|leg| f.startled(leg, much));
        }
        // In the middle of a stride the knees give for a moment as well.
        if part <= CHEST && walks {
            let much = knob(771, 28.) * harm;
            [LEFT_LEG, LEFT_LEG + 1, RIGHT_LEG, RIGHT_LEG + 1].into_iter().for_each(|leg| f.startled(leg, much));
        }
        f.wince(harm);
        Some(told)
    }
    /// How somebody is.
    pub fn health(&self, id: usize) -> Health {
        let h = &self.characters[id].rig.hurt;
        let b = &h.blood;
        Health { harm: h.harm, pain: h.worst(), lost: b.lost, limp: h.limp, blood: b.volume, bleeds: b.pours, wake: b.wake, oxygen: b.oxygen, organs: b.organs }
    }
    /// Lab: how far the nearer hand is from the worst wound, in m.
    pub fn tended(&self, id: usize) -> Option<f32> {
        let rig = &self.characters[id].rig;
        let s = rig.hurt.spot?;
        let at = self.world.bodies[rig.body[s.part]].position().transform_point(s.at);
        [LEFT_FIST, RIGHT_FIST].into_iter().filter(|&i| i != s.part).map(|i| self.world.bodies[rig.body[i]].translation().distance(at)).min_by(f32::total_cmp)
    }
    /// Somebody has bandaged it: no more blood is lost.
    pub fn bandage(&mut self, id: usize) {
        if let Some(f) = self.characters.get_mut(id) {
            f.rig.hurt.blood.shut();
        }
    }
    /// How much faster than in life `id` bleeds and runs out of breath, 1 as in life. A cut
    /// artery of the thigh takes minutes, which is long for a game.
    pub fn bleeds_fast(&mut self, id: usize, times: f32) {
        if let Some(f) = self.characters.get_mut(id).filter(|_| times.is_finite()) {
            f.bleeds = times.clamp(0., 100.);
        }
    }
    /// As if nothing had ever happened to it. The dead stay dead.
    pub fn heal(&mut self, id: usize) {
        if let Some(f) = self.characters.get_mut(id) {
            for joint in f.rig.throat.drain(..) {
                self.world.remove_impulse_joint(joint);
            }
            f.rig.hurt = Wounds::default();
            f.rig.fire = None;
            f.mind.giddy = 0.;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    /// Looks along +X, struck from ahead.
    fn someone() -> World {
        let mut g = World::crowd(&[Person { facing: FRAC_PI_2, ..Person::default() }]).unwrap();
        g.catches(0, true);
        run(&mut g, 0.5);
        g
    }
    fn run(g: &mut World, seconds: f32) {
        for _ in 0..(seconds * HZ as f32) as u32 {
            g.step();
            assert!(g.snapshot(0).center.iter().all(|x| x.is_finite()));
        }
    }
    fn hit(g: &mut World, name: &str, part: usize) -> Harm {
        let c = g.snapshot(0).parts[part].position;
        let at = g.first_hit([c[0] + 0.8, c[1], c[2]], [-1., 0., 0.], 1.2, None).expect("in the way");
        assert_eq!(at.part, part);
        g.strike(0, part, at.at, [-1., 0., 0.], Weapon::named(name).unwrap(), 1.).unwrap()
    }

    #[test]
    fn a_larger_bullet_destroys_more_and_none_throws_anybody_back() {
        let harms = [".22", "9mm", ".44", ".308"].map(|n| hit(&mut someone(), n, CHEST).harm);
        assert!(harms.is_sorted() && harms[0] < 0.2 && harms[3] > 0.9, "{harms:?}");
        let mut g = someone();
        let from = g.snapshot(0).center[0];
        hit(&mut g, ".308", CHEST);
        run(&mut g, 0.3);
        assert!((g.snapshot(0).center[0] - from).abs() < 0.12);
        run(&mut g, 2.);
        assert!(matches!(g.snapshot(0).state, State::Fallen | State::Rising | State::Unconscious), "it collapses");
    }
    #[test]
    fn a_shot_arm_is_weak_and_the_other_one_holds_it() {
        let mut g = someone();
        hit(&mut g, "9mm", LEFT_ARM);
        let far = g.tended(0).unwrap();
        run(&mut g, 1.);
        let hurt = &g.characters[0].rig.hurt;
        assert!(hurt.might(LEFT_ARM) < 0.7 && hurt.might(RIGHT_ARM) > 0.9 && hurt.might(LEFT_LEG) > 0.9);
        assert!(g.tended(0).unwrap() < far - 0.15, "{far} {:?}", g.tended(0));
        assert_eq!(g.snapshot(0).state, State::Standing);
    }
    #[test]
    fn a_wounded_leg_limps_and_walks_slower() {
        let way = |wounded: bool| {
            let mut g = someone();
            if wounded {
                hit(&mut g, "9mm", LEFT_LEG);
            }
            run(&mut g, 4.);
            let from = g.snapshot(0).center[0];
            g.walk(0, [1.2, 0.]);
            run(&mut g, 6.);
            assert_eq!(g.snapshot(0).state, State::Standing);
            (g.snapshot(0).center[0] - from, g.health(0).limp)
        };
        let ((sound, none), (hurt, limp)) = (way(false), way(true));
        assert_eq!(none, [0.; 2]);
        assert!(limp[0] > 0.2 && limp[1] == 0., "{limp:?}");
        assert!(hurt > 1. && hurt < 0.9 * sound, "{hurt} of {sound}");
    }
    #[test]
    fn a_club_knocks_out_for_a_while_and_a_bullet_in_the_head_for_good() {
        let mut g = someone();
        hit(&mut g, "club", HEAD);
        assert_eq!(g.snapshot(0).state, State::Unconscious);
        run(&mut g, 6.);
        assert_ne!(g.snapshot(0).state, State::Unconscious);
        let mut g = someone();
        hit(&mut g, "9mm", HEAD);
        run(&mut g, 6.);
        assert_eq!(g.snapshot(0).state, State::Dead);
    }
    #[test]
    fn a_stab_bleeds_until_it_is_bandaged_and_healing_takes_all_of_it_back() {
        let mut g = someone();
        hit(&mut g, "knife", WAIST);
        run(&mut g, 3.);
        let h = g.health(0);
        // 80 kg carry about 5.5 litres. A stab beside the vessels costs a few ml a second.
        assert!((5000. ..6000.).contains(&h.blood) && (1. ..20.).contains(&h.bleeds), "{h:?}");
        assert!((0.0005..0.01).contains(&h.lost) && h.organs == 0, "{h:?}");
        g.bandage(0);
        run(&mut g, 2.);
        assert_eq!(g.health(0).lost, h.lost);
        g.heal(0);
        let h = g.health(0);
        assert_eq!((h.harm, h.pain, h.lost, h.limp), ([0.; N], 0., 0., [0.; 2]));
        assert_eq!((h.bleeds, h.wake, h.oxygen, h.organs), (0., 1., 1., 0));
    }
    /// Strikes `part` at `at` in its own axes: left, up, ahead.
    fn aimed(g: &mut World, name: &str, part: usize, at: [f32; 3], behind: bool) -> Harm {
        let body = *g.world.bodies[g.characters[0].rig.body[part]].position();
        let way = body.rotation * V::Z * if behind { 1. } else { -1. };
        let on = body.transform_point(V::from(at)) - way * 0.8;
        let hit = g.first_hit(on.to_array(), way.to_array(), 1.2, None).expect("in the way");
        assert_eq!(hit.part, part);
        g.strike(0, part, hit.at, way.to_array(), Weapon::named(name).unwrap(), 1.).unwrap()
    }
    const INTO_THE_HEART: [f32; 3] = [0.042, -0.03, 0.];
    fn down(g: &World) -> bool {
        matches!(g.snapshot(0).state, State::Fallen | State::Rising | State::Unconscious | State::Dead)
    }

    #[test]
    fn a_shot_heart_leaves_seconds_on_the_feet_and_a_shot_lung_all_of_them() {
        let mut g = someone();
        assert!(aimed(&mut g, "9mm", CHEST, INTO_THE_HEART, false).reached(Organ::Heart));
        run(&mut g, 2.);
        assert_eq!(g.snapshot(0).state, State::Standing);
        run(&mut g, 10.);
        assert!(g.health(0).wake == 0. && matches!(g.snapshot(0).state, State::Unconscious | State::Dead));
        let mut g = someone();
        let told = aimed(&mut g, "9mm", CHEST, [-0.07, 0.05, 0.], false);
        assert!(told.reached(Organ::Lung) && !told.reached(Organ::Heart));
        run(&mut g, 3.);
        assert_eq!(g.snapshot(0).state, State::Standing);
        run(&mut g, 9.);
        assert!(g.health(0).wake > 0.95);
    }
    #[test]
    fn hands_go_to_a_cut_neck_and_the_blood_runs_out_step_by_step() {
        let mut g = someone();
        g.bleeds_fast(0, 5.);
        assert!(aimed(&mut g, "knife-slash", HEAD, [0.045, -0.13, 0.], false).reached(Organ::Carotid));
        run(&mut g, 2.);
        assert!(g.tended(0).unwrap() < 0.25, "{:?}", g.tended(0));
        assert!(!down(&g) && g.health(0).lost < 0.2);
        let strong = g.characters[0].rig.hurt.blood.vigor();
        run(&mut g, 10.);
        assert!(g.characters[0].rig.hurt.blood.vigor() < strong - 0.1);
        run(&mut g, 28.);
        let h = g.health(0);
        assert!(down(&g) && h.wake < 0.2 && h.lost > 0.35, "{h:?}");
    }
    #[test]
    fn without_a_windpipe_the_breath_runs_out_and_not_the_blood() {
        let mut g = someone();
        g.bleeds_fast(0, 5.);
        let told = aimed(&mut g, "knife", HEAD, [0., -0.13, 0.], false);
        assert!(told.reached(Organ::Windpipe) && !told.reached(Organ::Brain));
        run(&mut g, 4.);
        assert!(g.snapshot(0).state != State::Dead && g.health(0).oxygen < 0.9);
        run(&mut g, 26.);
        let h = g.health(0);
        assert!(down(&g) && h.oxygen < 0.3 && h.wake == 0. && h.lost < 0.3, "{h:?}");
    }
    #[test]
    fn a_cut_spine_takes_the_legs_and_nothing_else() {
        let mut g = someone();
        assert!(aimed(&mut g, "9mm", CHEST, [0., -0.05, 0.], true).reached(Organ::Cord));
        run(&mut g, 8.);
        let hurt = &g.characters[0].rig.hurt;
        assert!(hurt.might(LEFT_LEG) < 0.05 && hurt.might(RIGHT_LEG + 1) < 0.05 && hurt.might(LEFT_ARM) > 0.5);
        // Awake, and never up again.
        assert_eq!(g.snapshot(0).state, State::Fallen);
        assert!(g.health(0).wake > 0.95);
    }
    fn somebody(build: build::Build, persona: mind::Persona) -> World {
        let mut g = World::crowd(&[Person { facing: FRAC_PI_2, build, persona, ..Person::default() }]).unwrap();
        g.catches(0, true);
        run(&mut g, 0.5);
        g
    }
    #[test]
    fn fat_keeps_a_blade_from_the_bowels_and_the_hand_still_gets_there() {
        let harm = [77.4, 110., 180.].map(|kilos| {
            let fat = match kilos { 77.4 => 0.18, 110. => 0.42, _ => 0.47 };
            let mut g = somebody(build::Build::person(kilos, fat), mind::Persona::NORMAL);
            let told = aimed(&mut g, "knife", WAIST, [0.06, -0.02, 0.], false);
            run(&mut g, 1.8);
            assert!(g.tended(0).unwrap() < 0.17, "{kilos} {:?}", g.tended(0));
            told.harm
        });
        assert!(harm[0] == 0.45 && harm[1] < 0.35 && harm[2] < harm[1] && harm[2] > 0.1, "{harm:?}");
        // Muscle is no such cushion.
        let mut g = somebody(build::Build::person(110., 0.12), mind::Persona::NORMAL);
        assert_eq!(aimed(&mut g, "knife", WAIST, [0.06, -0.02, 0.], false).harm, 0.45);
    }
    #[test]
    fn the_old_have_less_blood_and_faint_sooner() {
        let [(blood, grown), (less, old)] = [mind::Persona::NORMAL, mind::Persona::OLD].map(|p| {
            let mut g = somebody(build::Build::default(), p);
            g.bleeds_fast(0, 10.);
            assert!(aimed(&mut g, "knife", HEAD, [0.045, -0.13, 0.], false).reached(Organ::Carotid));
            let mut until = 0;
            while g.health(0).wake > 0. && until < 60 * HZ {
                g.step();
                until += 1;
            }
            (g.health(0).blood, until)
        });
        assert!(less < 0.8 * blood && old < grown, "{less} {blood} {old} {grown}");
    }
    #[test]
    fn who_weighs_more_has_more_blood_but_less_for_each_kilo() {
        let (light, usual, heavy) = (Blood::volume(55., 1.75), Blood::volume(80., 1.75), Blood::volume(180., 1.75));
        assert!(light < usual && usual < heavy);
        assert!(heavy / 180. < 0.75 * usual / 80.);
    }
    #[test]
    fn how_fast_it_bleeds_changes_when_and_not_what() {
        let until = |times: f32| {
            let mut b = Blood::default();
            b.volume = 5500.;
            b.open(HEAD, 6., &[(Organ::Carotid, HEAD)], 0.02);
            let ticks = (0..HZ * 200).take_while(|_| {
                b.step(times, None);
                !b.faint()
            }).count();
            (ticks as f32 / HZ as f32, b.lost)
        };
        let ((slow, much), (quick, same)) = (until(1.), until(3.));
        assert!((15. ..90.).contains(&slow) && quick < 0.65 * slow, "{slow} {quick}");
        assert!((much - same).abs() < 0.12, "{much} {same}");
    }
    #[test]
    fn the_same_strike_gives_the_same_body_and_nonsense_none() {
        let mut a = someone();
        let mut b = a.branch();
        for g in [&mut a, &mut b] {
            hit(g, "spear", WAIST);
            run(g, 4.);
        }
        assert_eq!(a.snapshot(0), b.snapshot(0));
        let w = Weapon::named("9mm").unwrap();
        assert!(a.strike(0, CHEST, [0.; 3], [0.; 3], w, 1.).is_none());
        assert!(a.strike(0, CHEST, [f32::NAN; 3], [1., 0., 0.], w, 1.).is_none());
        assert!(a.strike(7, CHEST, [0.; 3], [1., 0., 0.], w, 1.).is_none());
        assert!(Weapon::named("top").is_none());
    }
}
