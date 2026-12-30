//! What a wound reaches inside the body, and what the body loses by it. A weapon leaves a track;
//! whichever organ lies on that track is hit. From there on three things are counted: the blood
//! that is left, the pressure that the heart makes of it and the air that gets in. The brain
//! lives on all three. When it gets too little the body weakens, reels and faints, so nobody
//! falls here because a table says so.
//! Sources are named where a number has one. Everything else is an estimate and says so.
use super::*;
use pose::smooth;
use tune::knob;

/// What can be hit, in the order of the bits in `Harm::organs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Organ {
    Brain,
    /// The spinal cord. Everything below the place goes limp and stays so.
    Cord,
    Heart,
    /// The aorta and the great vessels at the heart.
    Aorta,
    /// The carotid artery with the jugular vein beside it.
    Carotid,
    Windpipe,
    Lung,
    /// Liver, spleen and kidneys: they bleed inwards, where no hand can press.
    Liver,
    /// The great artery of the thigh, from the groin down.
    Femoral,
    /// The arteries of the arm and behind the knee.
    Limb,
}
use Organ::*;
impl Organ {
    pub const ALL: [Self; 10] = [Brain, Cord, Heart, Aorta, Carotid, Windpipe, Lung, Liver, Femoral, Limb];
    pub fn bit(self) -> u16 {
        1 << self as u8
    }
    /// Blood that runs out of it cut open, in ml/s at full pressure. An open artery is taken to
    /// give three times what it carries at rest, which is an estimate. At rest a common carotid
    /// carries 0.7 l/min (Doppler, 83 adults, PMC6026550), a brachial artery 75 and a popliteal
    /// 114 ml/min (Frontiers in Medicine 2025, 1597404); the femoral with 0.36 l/min, the
    /// jugular and the organs are estimates. Out of the aorta comes all that the heart pumps,
    /// 5 l/min.
    fn pours(self, part: usize) -> f32 {
        match self {
            Brain | Cord | Windpipe => 0.,
            Heart => 25.,
            Aorta => 83.,
            Carotid => 45.,
            Lung => 3.,
            Liver => 8.,
            Femoral => 18.,
            Limb if part >= LEFT_LEG => 6.,
            Limb => 4.,
        }
    }
}
/// Where they lie, each a line with a thickness in the axes of its segment, in m. +X is left.
/// The neck belongs to the lower end of the head. Those with `true` are there on both sides.
const PLACES: [(Organ, usize, [f32; 3], [f32; 3], f32, bool); 19] = [
    (Brain, HEAD, [0., 0.02, -0.02], [0., 0.05, 0.01], 0.06, false),
    (Cord, HEAD, [0., -0.18, -0.022], [0., -0.05, -0.02], 0.007, false),
    (Carotid, HEAD, [0.03, -0.18, 0.012], [0.032, -0.085, 0.01], 0.007, true),
    (Windpipe, HEAD, [0., -0.18, 0.03], [0., -0.09, 0.035], 0.01, false),
    (Cord, CHEST, [0., -0.16, -0.085], [0., 0.155, -0.075], 0.007, false),
    (Heart, CHEST, [-0.005, 0.005, 0.045], [0.045, -0.045, 0.05], 0.037, false),
    (Aorta, CHEST, [-0.005, 0.055, 0.025], [0.015, 0.09, -0.01], 0.014, false),
    (Aorta, CHEST, [0.02, 0.08, -0.045], [0.012, -0.16, -0.05], 0.011, false),
    (Lung, CHEST, [0.095, -0.07, 0.], [0.075, 0.1, 0.], 0.048, true),
    (Liver, CHEST, [-0.08, -0.13, 0.03], [-0.02, -0.13, 0.04], 0.04, false),
    // The aorta and the vena cava beside it.
    (Aorta, WAIST, [0., -0.1, -0.045], [0., 0.1, -0.045], 0.02, false),
    (Cord, WAIST, [0., -0.1, -0.078], [0., 0.1, -0.08], 0.008, false),
    (Liver, WAIST, [-0.09, 0.07, 0.02], [-0.05, 0.07, 0.03], 0.035, false),
    (Liver, WAIST, [0.065, 0.055, -0.05], [0.11, 0.07, -0.04], 0.025, false),
    (Femoral, PELVIS, [0.015, 0.1, -0.02], [0.07, -0.07, 0.055], 0.006, true),
    (Femoral, LEFT_LEG, [-0.02, 0.22, 0.05], [-0.036, 0., 0.01], 0.006, true),
    (Limb, LEFT_LEG, [-0.036, 0., 0.01], [-0.005, -0.2, -0.035], 0.005, true),
    (Limb, LEFT_LEG + 1, [0., 0.22, -0.035], [0., 0.1, -0.025], 0.005, true),
    (Limb, LEFT_ARM, [-0.022, 0.15, 0.], [-0.015, -0.15, 0.015], 0.004, true),
];
/// Below this the head is neck, in the axes of the head.
const THROAT: f32 = -0.09;
pub(crate) fn neck(part: usize, at: V, long: f32) -> bool {
    part == HEAD && at.y < THROAT * long
}

/// How near two stretches of line come to each other, and where on the first one, 0 to 1.
fn gap(a: V, b: V, c: V, d: V) -> (f32, f32) {
    let (u, v, w) = (b - a, d - c, a - c);
    let (uu, uv, vv, uw, vw) = (u.dot(u), u.dot(v), v.dot(v).max(1e-9), u.dot(w), v.dot(w));
    let across = uu * vv - uv * uv;
    let s = if across > 1e-12 { ((uv * vw - vv * uw) / across).clamp(0., 1.) } else { 0. };
    let t = ((uv * s + vw) / vv).clamp(0., 1.);
    let s = if uu > 1e-12 { ((uv * t - uw) / uu).clamp(0., 1.) } else { 0. };
    ((a + u * s).distance(c + v * t), s)
}
/// Every organ on the track of `weapon`, which enters `part` at `at` in the world along `way`.
pub(crate) fn reached(w: &PhysicsWorld, rig: &Rig, part: usize, at: V, way: V, weapon: &wound::Weapon, force: f32) -> Vec<(Organ, usize)> {
    let mut out: Vec<(Organ, usize)> = vec![];
    let mut met = vec![];
    if weapon.deep <= 0. {
        return out;
    }
    // Chest and neck are open to each other, everything else keeps to itself.
    let parts: &[usize] = if matches!(part, CHEST | HEAD) { &[HEAD, CHEST] } else { &[part] };
    for &p in parts {
        let body = w.bodies[rig.body[p]].position();
        let turn = body.rotation.inverse();
        let (from, along) = (body.inverse_transform_point(at), turn * way);
        let across = (turn * way.cross(V::Y).normalize_or(V::X)) * weapon.edge;
        let long = rig.frame.long[p];
        // The shape of the head is wider down there than a neck is.
        let deep = weapon.deep * force.max(0.25).sqrt() + if neck(p, from, long) { 0.03 } else { 0. };
        for (organ, home, a, b, thick, both) in PLACES {
            let mirrored = match (home, p) {
                (h, p) if h == p => false,
                (LEFT_ARM | LEFT_LEG | 11, p) if p == home + 3 => true,
                _ => continue,
            };
            let sides: &[f32] = if !both || home >= LEFT_ARM { &[1.] } else { &[1., -1.] };
            for side in sides {
                let place = |v: [f32; 3]| V::new(v[0] * side * if mirrored { -1. } else { 1. }, v[1] * long, v[2]);
                let (a, b) = (place(a), place(b));
                let near = (-4..=4).filter_map(|k| {
                    let from = from + across * (k as f32 * 0.25);
                    let (far, on) = gap(from, from + along * deep, a, b);
                    (far < thick + weapon.hole * 0.5).then_some(on * deep)
                }).min_by(f32::total_cmp);
                // The bone around the cord is open to a blade from behind only, and a small
                // bullet does not break it.
                let guarded = organ == Cord && if weapon.shot() { weapon.hole < 0.012 } else { along.z < 0.3 };
                if let Some(on) = near.filter(|_| !guarded) {
                    met.push((organ, p, on));
                }
            }
        }
    }
    // The spine stops blades and small bullets.
    let ends = met.iter().filter(|m| m.0 == Cord && (!weapon.shot() || weapon.hole < 0.02)).map(|m| m.2).fold(f32::MAX, f32::min);
    for (organ, p, _) in met.into_iter().filter(|m| m.2 <= ends) {
        if !out.contains(&(organ, p)) {
            out.push((organ, p));
        }
    }
    out
}

#[derive(Clone, Copy)]
struct Leak {
    part: usize,
    /// ml/s at full pressure.
    pours: f32,
    /// Seconds until it has clotted to a third.
    clots: f32,
    /// A hand can press on it.
    outside: bool,
}
/// The blood, the breath and what is left of the nerves of one body.
#[derive(Clone)]
pub(crate) struct Blood {
    /// In ml, known from the first wound on.
    pub volume: f32,
    /// Share of it that is gone.
    pub lost: f32,
    /// How much of a loss vessels and heart make up for, 1 in a grown-up.
    pub reserve: f32,
    leaks: Vec<Leak>,
    /// ml/s right now.
    pub pours: f32,
    /// What the heart still does, the pressure that is left and the blood that finds its way to
    /// the brain, all 1 in a sound body.
    pump: f32,
    pressure: f32,
    feeds: f32,
    /// Share of the breath that gets in, and the oxygen that is left.
    pub air: f32,
    /// Share of it that is smoke or too hot to breathe.
    pub smoke: f32,
    pub oxygen: f32,
    /// What the brain gets, and how long it can still do without: 1 awake, 0 out.
    supply: f32,
    pub wake: f32,
    pub out: bool,
    /// Seconds without anything.
    starved: f32,
    /// Hit in the brain and never coming back.
    pub coma: bool,
    /// Segments without nerves.
    pub numb: [bool; N],
    pub organs: u16,
}
impl Default for Blood {
    fn default() -> Self {
        Self {
            volume: 5000., lost: 0., reserve: 1., leaks: vec![], pours: 0., pump: 1., pressure: 1., feeds: 1., air: 1., smoke: 0., oxygen: 1., supply: 1., wake: 1.,
            out: false, starved: 0., coma: false, numb: [false; N], organs: 0,
        }
    }
}
/// Seconds that somebody stays awake without any blood in the brain: 4 to 10 (Rossen 1943, by
/// Smith 2007).
const AWAKE: f32 = 7.;
/// Seconds without breath until the oxygen is used up, an estimate. Awake for two thirds of it.
const BREATH: f32 = 80.;
/// Seconds without blood in the brain until it is dead, an estimate.
const DIES: f32 = 200.;

impl Blood {
    /// Blood of a body in ml: 70 ml/kg at a body mass index of 22 and less for each kilogram of
    /// fat, 70 / sqrt(index / 22) (Lemmens 2006).
    pub fn volume(kilos: f32, tall: f32) -> f32 {
        let index = kilos / (tall * tall);
        kilos * 70. / (index / 22.).max(0.5).sqrt()
    }
    /// An older body has less blood, 4.7 litres next to 6.2 in young men (scilit
    /// e2d3436ed56274d68616c0a189538789), and is in danger at a pressure of 110 like others
    /// at 90 (PubMed 25757122). How much less of a loss it makes up for is an estimate.
    pub fn fill(&mut self, kilos: f32, tall: f32, frailty: f32) {
        self.volume = Self::volume(kilos, tall) * (1. - knob(868, 0.24) * frailty);
        self.reserve = 1. - knob(869, 0.2) * frailty;
    }
    /// The flesh around the wound bleeds as well.
    pub fn open(&mut self, part: usize, flesh: f32, organs: &[(Organ, usize)], hole: f32) {
        self.leaks.push(Leak { part, pours: flesh, clots: 60., outside: part > CHEST });
        for &(organ, at) in organs {
            // A second bullet through the same heart or lung changes little.
            let again = self.organs & organ.bit() != 0 && !matches!(organ, Carotid | Femoral | Limb);
            self.organs |= organ.bit();
            let wide = (hole / 0.012).clamp(0.4, 1.);
            let outside = matches!(organ, Carotid | Femoral | Limb);
            if organ.pours(at) > 0. && !again {
                self.leaks.push(Leak { part: at, pours: organ.pours(at) * wide, clots: if outside { 300. } else { 600. }, outside });
            }
            match organ {
                // Stabbed hearts with holes of 7 to 10 mm left people active for 2 to 10
                // minutes, with 14 to 20 mm for about 10 seconds (Karger 1999).
                Heart => self.pump = self.pump.min(1. - 0.95 * smooth((hole - 0.008) / 0.008)),
                Aorta => self.pump = self.pump.min(1. - 0.7 * wide),
                // One of four arteries to the brain. With the vertebral artery cut as well
                // somebody stayed active for 10 seconds (Karger 1999), others walked on.
                Carotid => self.feeds *= if hole > 0.03 { 0.5 } else { 0.58 },
                Windpipe => self.air = self.air.min(1. - 0.95 * smooth((hole - 0.004) / 0.018)),
                Lung if !again => self.air -= 0.25,
                Cord => {
                    let below = |i: usize| match at {
                        HEAD => i != HEAD,
                        // The arms are led from the neck.
                        CHEST => i <= WAIST || i >= LEFT_LEG,
                        _ => i >= LEFT_LEG,
                    };
                    (0..N).filter(|i| below(*i)).for_each(|i| self.numb[i] = true);
                    // So is the breath.
                    if at == HEAD {
                        self.air = 0.;
                    }
                }
                _ => {}
            }
        }
        self.air = self.air.max(0.);
    }
    pub fn shut(&mut self) {
        self.leaks.clear();
    }
    /// What the pressure does as blood is lost: vessels tighten and hold it up to about a third
    /// (Montgomery 2025), from 30 to 40% on it falls (classes III and IV of ATLS).
    fn held(lost: f32) -> f32 {
        const AT: [[f32; 2]; 6] = [[0., 1.], [0.25, 1.], [0.32, 0.88], [0.4, 0.55], [0.5, 0.25], [0.65, 0.05]];
        let k = AT.iter().rposition(|a| lost >= a[0]).unwrap_or(0);
        let Some([x, y]) = AT.get(k + 1) else { return AT[k][1] };
        AT[k][1] + (y - AT[k][1]) * (lost - AT[k][0]) / (x - AT[k][0])
    }
    /// `fast` is how much quicker than in life blood and breath run out, `hand` the segment that
    /// a hand presses on.
    pub fn step(&mut self, fast: f32, hand: Option<usize>) {
        if self.organs == 0 && self.leaks.is_empty() && self.lost == 0. && self.smoke < 0.01 && self.oxygen == 1. {
            return;
        }
        let dt = DT * fast;
        self.pours = 0.;
        for l in &mut self.leaks {
            // How much of it a hand holds back is an estimate.
            let pressed = if l.outside && hand == Some(l.part) { knob(850, 0.5) } else { 1. };
            self.pours += l.pours * pressed * self.pressure;
            l.pours *= 1. - dt / l.clots;
        }
        self.lost = (self.lost + self.pours * dt / self.volume).min(1.);
        // A heart that stops leaves the arteries full for a moment, an estimate.
        self.pressure += (self.pump * Self::held(self.lost / self.reserve) - self.pressure) * (DT / knob(851, 2.));
        // At rest half of the breath is enough.
        self.oxygen = (self.oxygen + (self.breath() - 0.5) * 2. * dt / BREATH).clamp(0., 1.);
        // The brain evens out what it gets down to about 60% of the pressure. At a third there
        // is nothing left of it.
        let flows = ((self.pressure * self.feeds - 0.35) / 0.25).clamp(0., 1.);
        self.supply = flows.min(smooth((self.oxygen - 0.15) / 0.35));
        self.wake = (self.wake + self.supply * DT / 5. - (1. - self.supply) * DT / AWAKE).clamp(0., 1.);
        if self.wake <= 0. {
            self.out = true;
        } else if self.wake > 0.6 {
            self.out = false;
        }
        if self.supply < 0.1 { self.starved += dt } else { self.starved = (self.starved - dt).max(0.) }
    }
    pub fn faint(&self) -> bool {
        self.out || self.coma
    }
    pub fn dead(&self) -> bool {
        // Nobody comes back from a heart like that.
        self.starved > DIES || self.out && self.pump < 0.4 && self.starved > 10.
    }
    /// What all of it leaves of the strength of every muscle. Up to 15% lost nobody feels much
    /// (class I of ATLS), the rest of the curve is an estimate.
    pub fn vigor(&self) -> f32 {
        if self.organs == 0 && self.lost == 0. && self.oxygen == 1. {
            return 1.;
        }
        let blood = 1. - knob(852, 0.4) * smooth((self.lost / self.reserve - 0.1) / 0.3);
        blood * (1. - knob(853, 0.35) * (1. - self.supply)) * (1. - knob(854, 0.55) * (1. - self.wake)) * (0.7 + 0.3 * smooth((self.oxygen - 0.1) / 0.6))
    }
    /// 0 to 1: how much it reels, as if it were drunk.
    pub fn giddy(&self) -> f32 {
        (1.2 * (1. - self.wake).max(1. - self.supply) + 0.6 * smooth((self.lost / self.reserve - 0.2) / 0.2)).min(1.)
    }
    /// Share of a whole breath that is of any use. Smoke is worse than no air, as it takes the
    /// place of the oxygen in the blood: how much worse is an estimate.
    fn breath(&self) -> f32 {
        self.air * (1. - knob(912, 1.8) * self.smoke)
    }
    /// 0 to 1: how it struggles for air.
    pub fn chokes(&self) -> f32 {
        if self.faint() { 0. } else { smooth((0.8 - self.breath()) / 0.6).max(1. - self.oxygen) }
    }
    /// No legs to stand on.
    pub fn cut_off(&self) -> bool {
        self.numb[LEFT_LEG]
    }
}
