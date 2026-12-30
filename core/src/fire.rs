//! A body whose clothes burn. Fire lives in the cloth on each side of each part: it licks
//! upwards in the world, so a body that stands feeds its own fire and one that lies does not,
//! it eats up the cloth, and it goes out where the floor, water or a hand keeps the air away.
//! What it does to the skin is counted in the heat that got there.
//! What the body does about it is asked of its muscles, as for a wound: it beats at a small
//! fire, runs from a large one with its arms flying, goes down when the legs are done, and
//! thrashes. Or it knows better, drops and rolls, `World::rolls_out`: then the floor turns it
//! over and puts the fire out side by side. Nothing pushes the body from outside.
//! Without a fire nothing here changes anything.
use super::*;
use effort::Contact;
use pose::smooth;
use tune::knob;

/// Front, left, back and right of a part.
pub const SIDES: usize = 4;
const OUT: [V; SIDES] = [V::Z, V::X, V::NEG_Z, V::NEG_X];
/// Ticks between two looks at the flames. They are slower than bodies.
const FEW: u32 = 4;
/// Heat in J/cm2 from which on a burn goes through the outer skin: 8.4 (Stoll, by NBSIR
/// 77-1236), and an estimate for all of the skin.
pub const BLISTERS: f32 = 8.4;
pub const DEEP: f32 = 42.;
/// Heat that a second under full flames brings, in J/cm2. 1.05 to 0.28 make blisters within 8
/// to 60 s there and burning garments gave 8 to 168 in all: this is an estimate in between.
const FLUX: f32 = 2.;
/// Seconds that a piece of cloth burns. Whole garments took up to 120 s (NBSIR 81-2386).
const LASTS: f32 = 40.;

/// Share of the skin that each part has, by the rule of nines, without what lies between them.
const SKIN: [f32; N] = [0.09, 0.09, 0.18, 0.09, 0.04, 0.03, 0.025, 0.04, 0.03, 0.025, 0.095, 0.07, 0.035, 0.095, 0.07, 0.035];
/// What there is to burn on it: hair burns off quickly, hands are bare and boots hardly catch.
fn cloth(part: usize) -> f32 {
    match part {
        HEAD => 0.12,
        LEFT_FIST | RIGHT_FIST => 0.2,
        LEFT_FOOT | RIGHT_FOOT => 0.35,
        _ => 1.,
    }
}
/// Half the length of a part along its Y and how thick it is around that, in m.
fn bulk(part: usize) -> (f32, f32) {
    match part {
        PELVIS => (0.08, 0.13),
        WAIST => (0.09, 0.13),
        CHEST => (0.15, 0.15),
        HEAD => (0.12, 0.1),
        LEFT_FIST | RIGHT_FIST | LEFT_FOOT | RIGHT_FOOT => (0.05, 0.05),
        LEFT_LEG | RIGHT_LEG | 11 | 14 => (0.2, 0.075),
        _ => (0.14, 0.05),
    }
}

/// How somebody burns, `World::burns`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burns {
    /// Flames on the front, left, back and right of each part, 0 to 1.
    pub flames: [[f32; SIDES]; N],
    /// Heat that got to the skin there, in J/cm2.
    pub heat: [[f32; SIDES]; N],
    /// Share of the clothes that is alight, and of the skin that has blisters or worse, and
    /// that is burnt right through.
    pub alight: f32,
    pub blistered: f32,
    pub deep: f32,
    /// Seconds since it caught fire, and how often it has turned over on the floor since.
    pub age: f32,
    pub turns: f32,
}

#[derive(Clone)]
pub(crate) struct Fire {
    flame: [[f32; SIDES]; N],
    /// Cloth that is left, and how near each piece is to catching fire.
    cloth: [[f32; SIDES]; N],
    warm: [[f32; SIDES]; N],
    pub heat: [[f32; SIDES]; N],
    wet: [[bool; SIDES]; N],
    pub age: f32,
    /// Seconds since it was felt, and since the last flame went out.
    felt: Option<f32>,
    pub over: f32,
    /// Share of the clothes that burns, slowly followed.
    alight: f32,
    /// 0 to 1: how much of what it does is panic.
    pub fear: f32,
    /// How long the legs have held out, 1 at the end.
    worn: f32,
    /// Drops and rolls instead of running.
    pub rolls: bool,
    /// Seconds since it began to go down for that.
    drops: Option<f32>,
    /// +1 rolls over its left side. How far it has come round, in turns, and the angle then.
    side: f32,
    pub turns: f32,
    faced: Option<f32>,
    /// Seconds that it has been rolling, and that it has not come on.
    rolled: f32,
    stuck: f32,
    /// Which way it was heading when it began to run.
    course: Option<f32>,
    /// Shifts all rhythms, so that no two bodies do the same.
    whim: f32,
    ticks: u32,
}

impl Fire {
    fn new(whim: f32) -> Self {
        Self {
            flame: [[0.; SIDES]; N],
            cloth: std::array::from_fn(|i| [cloth(i); SIDES]),
            warm: [[0.; SIDES]; N],
            heat: [[0.; SIDES]; N],
            wet: [[false; SIDES]; N],
            age: 0.,
            felt: None,
            over: 0.,
            alight: 0.,
            fear: 0.,
            worn: 0.,
            rolls: false,
            drops: None,
            side: 1.,
            turns: 0.,
            faced: None,
            rolled: 0.,
            stuck: 0.,
            course: None,
            whim,
            ticks: 0,
        }
    }
    pub fn burning(&self) -> bool {
        self.flame.iter().flatten().any(|f| *f > 0.)
    }
    /// Share of the skin of which `is` holds.
    fn share(&self, is: impl Fn(usize, usize) -> f32) -> f32 {
        (0..N).map(|i| SKIN[i] * (0..SIDES).map(|k| is(i, k)).sum::<f32>() / SIDES as f32).sum::<f32>() / SKIN.iter().sum::<f32>()
    }
    pub fn deep(&self) -> f32 {
        self.share(|i, k| f32::from(self.heat[i][k] >= DEEP))
    }
    fn catch(&mut self, part: usize, side: usize, flame: f32) {
        if self.cloth[part][side] > 0. {
            self.flame[part][side] = self.flame[part][side].max(flame);
            self.warm[part][side] = 1.;
            self.wet[part][side] = false;
        }
    }
    fn quench(&mut self) {
        self.flame = [[0.; SIDES]; N];
        self.warm = [[0.; SIDES]; N];
        self.wet = [[true; SIDES]; N];
    }
    /// The flames themselves.
    fn spread(&mut self, w: &PhysicsWorld, rig: &Rig, dt: f32) {
        let place = rig.body.map(|h| *w.bodies[h].position());
        let rests: [bool; N] = std::array::from_fn(|i| rig.grounded(w, i));
        let hands = [LEFT_FIST, RIGHT_FIST].map(|i| (place[i].translation, w.bodies[rig.body[i]].linvel().length()));
        // Cloth is loose: rolled over, it is dragged under the part from all around it.
        let chest = &w.bodies[rig.body[CHEST]];
        let long = *chest.rotation() * V::Y;
        let drags = smooth((chest.angvel().dot(long).abs() - 1.) / 2.5) * smooth((0.6 - long.y.abs()) / 0.2);
        let mut spot = [[V::ZERO; SIDES]; N];
        // How much air is kept away, per second.
        let mut chokes = [[0f32; SIDES]; N];
        for i in 0..N {
            let (long, thick) = bulk(i);
            // How near all of the part is to the floor.
            let low = place[i].translation.y - thick - rig.earth.as_ref().map_or(0., |e| e.bed(place[i].translation));
            let lies = if rests[i] { 1. } else { smooth((0.2 - low) / 0.15) };
            for k in 0..SIDES {
                let out = place[i].rotation * OUT[k];
                spot[i][k] = place[i].translation + out * thick;
                let below = smooth((-out.y - 0.2) / 0.45);
                // Under it, or in the gap beside where it lies, there is no air.
                let gap = spot[i][k].y - rig.earth.as_ref().map_or(0., |e| e.bed(spot[i][k]));
                let near = if rests[i] { 1. } else { smooth((0.17 - gap) / 0.11) };
                chokes[i][k] = knob(880, 8.) * (below * near).max(knob(909, 0.35) * drags * lies);
                // A hand that beats down on it, but not on what is behind it.
                for (hand, speed) in hands.into_iter().enumerate().filter(|(n, _)| i != [LEFT_FIST, RIGHT_FIST][*n]).map(|h| h.1) {
                    let up = place[i].rotation * V::Y;
                    let along = (hand - spot[i][k]).dot(up).clamp(-long, long);
                    let far = (hand - spot[i][k] - up * along).length();
                    chokes[i][k] += knob(881, 1.6) * smooth((0.17 - far) / 0.08) * smooth(speed / 0.5);
                }
                if let Some(earth) = &rig.earth {
                    let band = earth.ground.band(spot[i][k]);
                    if !band.soil.bears() && spot[i][k].y < soil::Ground::surface(&band) {
                        self.flame[i][k] = 0.;
                        self.wet[i][k] = true;
                    }
                }
            }
        }
        // How far a part reaches up and to the side of its middle.
        let reach: [[f32; 2]; N] = std::array::from_fn(|i| {
            let up = (place[i].rotation * V::Y) * bulk(i).0;
            [up.y.abs(), flat(up).length()]
        });
        let mut gets = [[0f32; SIDES]; N];
        for j in 0..N {
            for b in 0..SIDES {
                let f = self.flame[j][b];
                if f <= 0.05 {
                    continue;
                }
                for i in 0..N {
                    for a in 0..SIDES {
                        if (i, a) == (j, b) || self.flame[i][a] > 0. || self.wet[i][a] || self.cloth[i][a] <= 0.02 {
                            continue;
                        }
                        let d = spot[i][a] - spot[j][b];
                        let [tall, wide] = [0, 1].map(|n| reach[i][n] + reach[j][n]);
                        // Flames stand up from where they are.
                        let high = (d.y - tall - knob(882, 0.4) * f).max(-d.y - tall).max(0.);
                        let far = (flat(d).length() - wide).max(0.);
                        let near = (-(high * high + far * far) / 0.0144).exp();
                        let up = d.y / (d.length() + 0.05);
                        let way = if up > 0. { knob(883, 0.3) + (1. - knob(883, 0.3)) * up } else { knob(883, 0.3) + (knob(883, 0.3) - 0.05) * up };
                        gets[i][a] += f * near * way;
                    }
                }
            }
        }
        for i in 0..N {
            let catches = match i { LEFT_FOOT | RIGHT_FOOT => 0.2, LEFT_FIST | RIGHT_FIST => 0.4, _ => 1. };
            for k in 0..SIDES {
                let left = self.cloth[i][k];
                let f = &mut self.flame[i][k];
                // What burns heats itself, and pressed down it takes a while to blaze up again.
                let gain = if *f > 0. { knob(908, 0.25) } else { gets[i][k] * catches * knob(884, 0.55) - 0.1 };
                self.warm[i][k] = (self.warm[i][k] + (gain - chokes[i][k]) * dt).clamp(if *f > 0. { 0. } else { -1. }, 1.);
                if *f <= 0. {
                    if self.warm[i][k] >= 1. && left > 0.02 && !self.wet[i][k] {
                        *f = 0.08;
                    }
                } else {
                    let most = (left / cloth(i) * 5.).min(1.);
                    *f += *f * ((1. - *f / most.max(0.01)) * self.warm[i][k] / knob(885, 1.1) - chokes[i][k]) * dt;
                    // Pressed out it is charred and has to catch anew.
                    if *f < 0.03 || left <= 0. {
                        *f = 0.;
                        self.warm[i][k] = -knob(907, 1.);
                    }
                    self.cloth[i][k] = (left - *f * dt / knob(886, LASTS)).max(0.);
                    self.heat[i][k] += *f * dt * knob(887, FLUX);
                }
            }
        }
    }
    /// One tick. `awake` whoever still does something about it.
    pub fn step(&mut self, w: &PhysicsWorld, rig: &Rig, awake: bool, upright: bool, frail: f32) {
        self.age += DT;
        if self.ticks % FEW == 0 {
            self.spread(w, rig, FEW as f32 * DT);
        }
        self.ticks += 1;
        let now = self.share(|i, k| self.flame[i][k]);
        self.alight += (now - self.alight) * (DT / 0.4);
        if self.burning() { self.over = 0. } else { self.over += DT }
        if self.over > 0.3 {
            // Out: the legs are asked to hold again.
            (self.drops, self.worn, self.rolled) = (None, 0., 0.);
        }
        if !awake {
            (self.felt, self.fear) = (None, 0.);
            return;
        }
        // It is felt once the skin gets hot, which is long before it burns.
        if self.felt.is_none() && self.heat.iter().flatten().any(|h| *h > knob(888, 1.)) {
            self.felt = Some(0.);
        }
        let Some(felt) = &mut self.felt else { return };
        *felt += DT;
        // A sleeve is beaten out. Once it does not go out, or a sixth of the body burns, there
        // is no thinking any more.
        let felt = *felt;
        let want = if self.over > 0. { 0. } else { smooth((now - 0.04) / knob(889, 0.14)).max(smooth((felt - 5.) / 4.)) * smooth(felt / 0.5) };
        self.fear += (want - self.fear) * DT / if want > self.fear { 0.35 } else { 1.2 };
        // Legs that burn, hurt and breathe smoke hold out for so long, an estimate.
        if upright {
            self.worn += self.fear * (0.35 + now) * (1. + 0.6 * frail) * DT / knob(890, 9.);
        }
        if self.rolls && felt > knob(891, 0.9) && self.over == 0. {
            *self.drops.get_or_insert(0.) += DT;
        }
        // How far round it is on the floor.
        let chest = *w.bodies[rig.body[CHEST]].rotation();
        let lies = 1. - (chest * V::Y).y.abs() > 0.4;
        let angle = lies.then(|| round(chest));
        if let (Some(a), Some(b)) = (angle, self.faced) {
            let by = ((a - b + 1.5).rem_euclid(1.) - 0.5).abs();
            // Not every tremble is a turn.
            if by > 0.0015 {
                self.turns += by;
            }
        }
        self.faced = angle;
    }
    /// The legs let it down, by themselves or on purpose.
    pub fn sinks(&self) -> bool {
        self.worn >= 1. || self.drops.is_some_and(|t| t > knob(892, 0.55))
    }
    /// How far the knees are bent on the way down, in m, and the trunk, in radians.
    pub fn ducks(&self) -> f32 {
        self.drops.map_or(0., |t| 0.42 * smooth(t / 0.6)).max(0.12 * smooth((self.worn - 0.75) / 0.25))
    }
    /// Rolls on the floor right now, on purpose.
    pub fn tumbles(&self) -> bool {
        self.rolls && self.over < 0.4 && self.felt.is_some()
    }
    /// Which way and how fast it runs, given where the game wants it to go and where it looks.
    pub fn runs(&mut self, ask: V, looks: Q) -> Option<V> {
        if self.fear < 0.35 || self.rolls && self.drops.is_some() {
            return None;
        }
        let ahead = if ask != V::ZERO { ask } else { looks * V::Z };
        let course = *self.course.get_or_insert(ahead.x.atan2(ahead.z));
        let t = self.age + self.whim;
        // Away, but not to anywhere.
        let way = course + knob(893, 0.9) * (0.62 * t).sin() + 0.4 * (1.7 * t).sin();
        Some(V::new(way.sin(), 0., way.cos()) * (FASTEST * smooth((self.fear - 0.3) / 0.4)))
    }
    pub fn dazed(&self) -> f32 {
        knob(894, 0.3) * self.fear
    }
    /// The hottest place that hand `k` gets to, and how it beats down on it: seen from the
    /// shoulder in the axes of the chest.
    pub fn beats(&self, w: &PhysicsWorld, rig: &Rig, k: usize) -> Option<V> {
        self.felt.filter(|t| *t > 0.15 && self.over == 0. && self.fear < 0.6)?;
        let arm = [LEFT_ARM, RIGHT_ARM][k];
        let chest = w.bodies[rig.body[CHEST]].position();
        let shoulder = chest.transform_point(rig.frame.anchors(arm).0);
        let mut best = None;
        let mut most = 0.05;
        for i in (0..N).filter(|i| !(arm..arm + 3).contains(i)) {
            let at = w.bodies[rig.body[i]].position();
            let (long, thick) = bulk(i);
            for s in 0..SIDES {
                // As near to the hand as the burning part comes.
                for y in [-0.6, 0., 0.6] {
                    let p = at.transform_point(V::Y * (y * long) + OUT[s] * (thick + 0.03));
                    let d = chest.rotation.inverse() * (p - shoulder);
                    // Nobody gets to the own back.
                    let near = smooth((0.75 * rig.frame.arm() - d.length()) / 0.12) * if d.z < -0.05 { 0.2 } else { 1. };
                    let hot = self.flame[i][s] * near;
                    if hot > most {
                        (most, best) = (hot, Some((d, chest.rotation.inverse() * (at.rotation * OUT[s]))));
                    }
                }
            }
        }
        best.map(|(d, out)| {
            let t = (self.age + self.whim) * knob(895, 17.) + k as f32 * 2.6;
            (d + out * (0.09 + 0.1 * t.sin())).clamp_length_max(0.64 * rig.frame.arm())
        })
    }
    /// Seen from the outside of the left or right half of the body.
    fn beat(&self, i: usize) -> [f32; 3] {
        let own = if matches!(i, LEFT_ARM..=LEFT_FIST | LEFT_LEG..=LEFT_FOOT) { 0. } else { 2.1 };
        let t = self.age + self.whim;
        // No two swings are alike.
        let quick = 1. + 0.18 * (1.3 * t + own).sin();
        [(knob(896, 11.) * t * 1. + own + quick).sin(), (7.3 * t + 1.7 * own).sin(), (4.1 * t + 2.9 * own).sin()]
    }
    /// On the feet: what panic adds to or makes of joint `i`, and how much of its rest is left.
    pub fn flails(&self, i: usize) -> Option<(V, f32)> {
        if self.felt.is_none() || self.fear < 0.02 && self.over == 0. {
            return None;
        }
        let much = self.fear;
        let own = if matches!(i, LEFT_ARM..=LEFT_FIST) { 1. } else { -1. };
        let [quick, slow, lazy] = self.beat(i);
        let after = smooth((self.over - 0.3) / 0.8) * smooth((self.deep() + 0.4 * self.share(|i, k| f32::from(self.heat[i][k] > BLISTERS)) - 0.02) / 0.2);
        // Afterwards nothing may touch the skin and it cannot stop shaking.
        let shakes = after * 0.05 * (47. * self.age + i as f32).sin();
        Some(match i {
            WAIST => (V::new(0.1 + 0.12 * lazy, 0.14 * slow, 0.12 * lazy) * much + V::X * (0.12 * after + shakes), 1.),
            CHEST => (V::new(0.05 + 0.14 * slow, 0.35 * lazy, 0.16 * slow) * much + V::X * (0.14 * after + shakes), 1.),
            // Away from the flames that rise in front of the face.
            HEAD => (V::new(-0.35 + 0.25 * lazy, 0.6 * slow, 0.15 * quick) * much + V::X * (0.3 * after + 2. * shakes), 1. - 0.6 * much),
            LEFT_ARM | RIGHT_ARM => (
                V::new(-0.75 + 0.75 * quick, 0., own * (1.15 + 0.5 * slow)) * much + V::new(-0.45 + shakes, 0., 0.5 * own) * after,
                1. - much.max(after),
            ),
            5 | 8 => (V::X * ((-0.95 + 0.6 * lazy + 0.25 * quick) * much - 1.1 * after), 1. - much.max(after)),
            LEFT_FIST | RIGHT_FIST => (V::X * (0.5 * quick * much), 1. - much),
            _ => return None,
        })
    }
    /// How much harder the muscles pull in panic.
    pub fn spurs(&self) -> f32 {
        knob(897, 1.6) * self.fear
    }
    /// On the floor, without a plan: every limb for itself. Angle, and how hard.
    pub fn thrashes(&self, i: usize) -> Option<(V, f32)> {
        let hurts = self.share(|i, k| (self.heat[i][k] / BLISTERS).min(1.));
        // As long as it burns with all it has, then less and less.
        let much = self.fear.max(0.55 * smooth(hurts / 0.3) * (1. - smooth((self.over - 2.) / 8.)));
        if much < 0.05 || self.felt.is_none() {
            return None;
        }
        let own = if matches!(i, LEFT_ARM..=LEFT_FIST | LEFT_LEG..=LEFT_FOOT) { 1. } else { -1. };
        let [quick, slow, lazy] = self.beat(i);
        // Over to one side and the other, all of the body together.
        let sway = (2.2 * (self.age + self.whim)).sin();
        Some((
            match i {
                WAIST => V::new(0.15 + 0.15 * slow, 0.15 * sway, 0.12 * lazy),
                CHEST => V::new(0.1 + 0.2 * slow, 0.4 * sway, 0.15 * lazy),
                HEAD => V::new(0.2 * lazy, 0.7 * sway, 0.),
                LEFT_ARM | RIGHT_ARM => V::new(-0.8 + 0.7 * quick - 0.3 * own * sway, 0., own * (0.7 + 0.4 * slow)),
                5 | 8 => V::X * (-1.2 + 0.6 * lazy),
                LEFT_LEG | RIGHT_LEG => V::new(-0.55 + 0.5 * slow - 0.3 * own * sway, 0., 0.1 * own),
                11 | 14 => V::X * (0.9 + 0.7 * (7.3 * (self.age + self.whim) + 2.6 * (1. - own) + 0.9).sin()),
                _ => return None,
            },
            much,
        ))
    }

    /// Lies and rolls: long and narrow, over the same side again and again. The limbs are thrown
    /// over and the floor is pushed away underneath, `effort.rs`.
    pub fn tumble(&mut self, w: &mut PhysicsWorld, rig: &Rig, tone: &tone::Tone) {
        let chest = *w.bodies[rig.body[CHEST]].rotation();
        if self.rolled < 0.3 {
            // Over whichever side it already lies lower on.
            self.side = if (chest * V::X).y < 0. { 1. } else { -1. };
        }
        let x = self.side;
        let start = smooth((self.rolled - 0.15) / 0.4);
        self.rolled += DT;
        // 0 on the back, a quarter on the side it turns to, a half face down.
        let now = (round(chest) * x).rem_euclid(1.) * 4.;
        let part = smooth(now.fract());
        let of = |n: usize| {
            let k = |i: usize| knob(1000 + (i % 4) * WAYS + n, ROLL[i % 4][n]);
            k(now as usize) + (k(now as usize + 1) - k(now as usize)) * part
        };
        // The leg and arm of the side it goes over first, and the others.
        let (lead, trail) = if x > 0. { (0, 1) } else { (1, 0) };
        const ARMS: [usize; 2] = [LEFT_ARM, RIGHT_ARM];
        const LEGS: [usize; 2] = [LEFT_LEG, RIGHT_LEG];
        let mut goal = [V::ZERO; N];
        for (n, k) in [lead, trail].into_iter().enumerate() {
            let own = if k == 0 { 1. } else { -1. };
            let n = n * 6;
            goal[LEGS[k]] = V::new(-of(n), 0., -own * of(n + 1));
            goal[LEGS[k] + 1] = V::X * of(n + 2).max(0.05);
            goal[LEGS[k] + 2] = V::X * 0.5;
            let hand = V::new(-own * of(n + 3), of(n + 4), of(n + 5));
            let [a, b] = rise::arm_across(hand * rig.frame.arm(), &rig.frame, own, 0.6);
            goal[ARMS[k]] = a;
            goal[ARMS[k] + 1] = b;
        }
        goal[WAIST] = V::new(of(12), x * of(13), 0.);
        goal[CHEST] = V::new(of(12), x * 2. * of(13), 0.);
        goal[HEAD] = V::new(of(14), x * of(15), 0.);
        for i in 1..N {
            let gain = tone.of(i) * rig.strength(i) * (0.3 + 0.7 * start);
            let (spring, drag, limit) = match i {
                WAIST | CHEST => (420., 40., 110.),
                HEAD => (43., 4., 18.),
                LEFT_ARM | RIGHT_ARM => (90., 8., 50.),
                5 | 8 => (60., 4., 40.),
                LEFT_FIST | RIGHT_FIST => (5., 0.2, 5.),
                LEFT_FOOT | RIGHT_FOOT => (60., 4., 30.),
                _ => (260., 24., 120.),
            };
            let muscle = tissue::Muscle { spring: spring * gain, drag: drag * gain.sqrt(), limit: limit * gain, target: Q::from_scaled_axis(goal[i]) };
            tissue::drive(w, rig, i, muscle, tissue::Tone(0., 2.));
        }
        let (com, vel) = rig.center(w);
        let long = flat(chest * V::Y).normalize_or_zero();
        let rate = [CHEST, PELVIS].map(|i| w.bodies[rig.body[i]].angvel().dot(long)).iter().sum::<f32>() * 0.5;
        let weight = rig.mass(w) * 9.81;
        let pace = x * knob(899, 4.60);
        let most = knob(901, 162.) * rig.heft;
        // Where it does not get over it swings back the other way.
        self.stuck = if rate * x > 1. || self.rolled < 0.6 { 0. } else { self.stuck + DT };
        if self.stuck > knob(906, 0.7) {
            (self.side, self.stuck, self.rolled) = (-x, 0., 0.3);
        }
        let spin = long * (((pace - rate) * knob(900, 110.) * rig.heft).clamp(-most, most) * start);
        // It travels as far as it turns.
        let along = (V::Y.cross(long) * (pace * -0.13) - flat(vel)) * (rig.mass(w) * knob(898, 3.) * start);
        let high = ((com.y - 0.2) * knob(902, 3.)).max(0.) + vel.y.max(0.);
        let push = V::Y * (weight * (1. - high).clamp(0., 1.)) + along;
        let contacts: Vec<Contact> = effort::touching(w, rig);
        if contacts.is_empty() {
            return;
        }
        let mut forces = vec![V::Y * (weight / contacts.len() as f32); contacts.len()];
        effort::share(&contacts, com, push, spin, 6., &mut forces);
        effort::carry(w, rig, &contacts, &forces, |i| tone.of(i) * rig.strength(i) * start);
    }
}
/// What rolling asks of the joints on the back, on the side, face down and on the other side:
/// for the leg and arm of the side that goes over first and then for the others hip bent, leg
/// across, knee bent, hand across, up and out in arm lengths; then trunk bent and twisted, head
/// bent and turned.
const WAYS: usize = 16;
const ROLL: [[f32; WAYS]; 4] = [
    [-0.07, 0.14, 0.11, -0.26, -0.22, 0.67, 0.85, 0.3, 0.89, 0.51, 0.1, 0.43, 0.47, 0.27, 0.64, 0.13],
    [-0.29, 0.13, 0.06, 0.4, 0.42, 0.72, 0.78, -0.31, 1.11, -0.11, 0.06, 0.7, -0.01, -0.06, 0.77, 0.78],
    [0.18, 0.13, 0.85, -0.29, 0.93, 1.13, -0.1, -0.12, 0.38, 0.07, 0.49, 0.07, -0.04, 0.4, -0.19, -0.2],
    [-0.2, 0.16, 0.37, -0.02, 0.36, 0.07, 0.04, -0.32, 0.19, -0.08, -0.1, 0.15, 0.12, -0.06, 0.6, 0.34],
];
/// How far a lying body has turned about its length, in turns: 0 on the back, a quarter on its
/// left side, a half face down.
fn round(chest: Q) -> f32 {
    (-(chest * V::X).y).atan2((chest * V::Z).y) / std::f32::consts::TAU
}

impl World {
    /// The clothes of `id` catch fire at these parts. From there it spreads by itself. Only for
    /// grown-ups on their own muscles, `untether` or `crowd`. False if nothing has caught.
    pub fn ignite(&mut self, id: usize, parts: &[usize]) -> bool {
        let Some(f) = self.characters.get_mut(id) else { return false };
        // Children do not burn here.
        if f.rig.frame != Frame::default() || !f.free || parts.is_empty() || parts.iter().any(|p| *p >= N) {
            return false;
        }
        if let Some(stand) = &mut f.stand {
            stand.gait.on = true;
        }
        let whim = f.mind.whim() + parts[0] as f32 * 0.7 + id as f32 * 2.4;
        let fire = f.rig.fire.get_or_insert_with(|| Box::new(Fire::new(whim)));
        fire.rolls = f.rolls;
        for &p in parts {
            (0..SIDES).for_each(|k| fire.catch(p, k, if parts.len() > 8 { 0.3 } else { 0.18 }));
        }
        f.rig.hurt.scorches(f.rig.build.kilos(), 1.75 + f.rig.frame.neck(), f.mind.persona.frailty());
        fire.burning()
    }
    /// Off by default, as most people run (1126 cases, Buchbinder, by NBSIR 81-2386): on fire
    /// it drops to the floor and rolls until it is out.
    pub fn rolls_out(&mut self, id: usize, on: bool) {
        if let Some(f) = self.characters.get_mut(id) {
            f.rolls = on;
            if let Some(fire) = &mut f.rig.fire {
                fire.rolls = on;
            }
        }
    }
    /// Somebody pours water over it: out at once, and too wet to burn again.
    pub fn douse(&mut self, id: usize) {
        if let Some(fire) = self.characters.get_mut(id).and_then(|f| f.rig.fire.as_mut()) {
            fire.quench();
        }
    }
    /// How it burns, once it has caught fire.
    pub fn burns(&self, id: usize) -> Option<Burns> {
        let f = self.characters[id].rig.fire.as_ref()?;
        let share = |least: f32| f.share(|i, k| f32::from(f.heat[i][k] >= least));
        Some(Burns { flames: f.flame, heat: f.heat, alight: f.share(|i, k| f.flame[i][k]), blistered: share(BLISTERS), deep: share(DEEP), age: f.age, turns: f.turns })
    }
}

impl control::Character {
    /// One tick on fire.
    pub(crate) fn burn(&mut self, w: &PhysicsWorld) {
        let Some(mut fire) = self.rig.fire.take() else { return };
        let awake = !matches!(self.state, State::Unconscious | State::Dead);
        fire.step(w, &self.rig, awake, self.upright(), self.mind.persona.frailty());
        let skin = |i: usize, least: f32| fire.heat[i].iter().map(|h| (h / least).min(1.)).sum::<f32>() / SIDES as f32;
        let burnt: [f32; N] = std::array::from_fn(|i| skin(i, DEEP));
        // What is burnt through hurts no more, the edge around it all the more.
        let sears: [f32; N] = std::array::from_fn(|i| {
            let hot = fire.flame[i].iter().copied().fold(0., f32::max);
            (0.75 * skin(i, BLISTERS) * (1. - 0.3 * burnt[i])).max(0.8 * hot)
        });
        // Smoke and hot air, where flames stand around the face.
        let face = [CHEST, HEAD].iter().flat_map(|&i| fire.flame[i]).sum::<f32>() / 8.;
        let low = w.bodies[self.rig.body[HEAD]].translation().y - self.rig.base() < 0.5;
        let smoke = smooth(face / knob(911, 0.35)) * if low { knob(910, 0.85) } else { 1. };
        self.rig.hurt.scorch(burnt, sears, smoke, if fire.over > 0. { fire.fear } else { fire.fear.max(if fire.drops.is_some() { 0.9 } else { 0.5 }) });
        self.rig.hurt.yields = awake && self.upright() && fire.sinks();
        self.rig.fire = Some(fire);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [usize; 11] = [PELVIS, WAIST, CHEST, LEFT_ARM, 5, RIGHT_ARM, 8, LEFT_LEG, 11, RIGHT_LEG, 14];
    fn one(seed: u32) -> World {
        World::crowd(&[Person { seed, ..Person::default() }]).unwrap()
    }
    fn run(g: &mut World, seconds: f32) {
        (0..(seconds * HZ as f32) as u32).for_each(|_| g.step());
    }

    #[test]
    fn fire_climbs_from_the_leg_and_brings_the_body_down() {
        let mut g = one(1);
        assert!(g.ignite(0, &[11]));
        run(&mut g, 4.);
        let b = g.burns(0).unwrap();
        let side = |i: usize| b.flames[i].iter().sum::<f32>();
        assert!(side(LEFT_LEG) > 0.5, "it does not climb: {b:?}");
        assert_eq!(side(HEAD), 0., "it is everywhere at once");
        run(&mut g, 16.);
        let b = g.burns(0).unwrap();
        assert!(b.alight > 0.2 && b.blistered > 0.2, "{b:?}");
        assert_eq!(g.snapshot(0).state, State::Fallen);
    }
    #[test]
    fn rolling_puts_most_of_it_out() {
        let burnt = |rolls: bool| {
            (0..3).map(|seed| {
                let mut g = one(seed + 1);
                g.rolls_out(0, rolls);
                assert!(g.ignite(0, &[CHEST]));
                run(&mut g, 20.);
                g.burns(0).unwrap()
            }).fold([0.; 3], |s, b| [s[0] + b.blistered, s[1] + b.alight, s[2] + b.turns])
        };
        let (runs, rolls) = (burnt(false), burnt(true));
        assert!(rolls[2] > 3., "it does not turn over: {rolls:?}");
        assert!(rolls[0] < 0.6 * runs[0] && rolls[1] < 0.4 * runs[1], "{rolls:?} {runs:?}");
    }
    #[test]
    fn water_ends_it_and_it_does_not_come_back() {
        let mut g = one(2);
        assert!(g.ignite(0, &ALL));
        run(&mut g, 2.);
        g.douse(0);
        run(&mut g, 8.);
        let b = g.burns(0).unwrap();
        assert!(b.flames.iter().flatten().all(|f| *f == 0.), "{b:?}");
        assert_eq!(b.deep, 0.);
    }
    #[test]
    fn burning_repeats_exactly() {
        let last = || {
            let mut g = one(3);
            g.ignite(0, &[8]);
            run(&mut g, 9.);
            (g.snapshot(0).center, g.burns(0))
        };
        assert_eq!(last(), last());
    }
    #[test]
    fn who_does_not_burn() {
        let mut g = one(1);
        assert!(g.burns(0).is_none());
        assert!(!g.ignite(0, &[]) && !g.ignite(0, &[N]) && !g.ignite(7, &[CHEST]));
        // Nothing of that changes how it stands, and water on a dry body neither.
        let mut same = one(1);
        g.douse(0);
        g.rolls_out(0, true);
        run(&mut g, 2.);
        run(&mut same, 2.);
        assert_eq!(g.snapshot(0).center, same.snapshot(0).center);
        // Healed is healed.
        g.ignite(0, &[CHEST]);
        g.heal(0);
        assert!(g.burns(0).is_none());
    }
    #[test]
    fn a_child_never_burns() {
        let mut b = build::Build::person(20., 0.18);
        b.long[LEFT_LEG] = 0.8;
        b.long[RIGHT_LEG] = 0.8;
        let mut g = World::new();
        assert!(g.build(1, &b));
        g.untether(1);
        assert!(!g.ignite(1, &[CHEST]) && g.burns(1).is_none());
    }
}
