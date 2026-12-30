//! Grounds and conditions from everyday life for trials of getting up. The default is
//! the arena as it always was. Everything comes from the caller's numbers, so the same
//! draw gives the same ground.
use super::*;
use soil::{BANDS, Band, Ground, Soil};
use rapier3d::prelude::{CoefficientCombineRule, ColliderBuilder, RigidBodyBuilder};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Terrain {
    /// The floor never holds better than this, whatever lies on it. 0.85 is dry.
    pub grip: f32,
    /// Slope in radians, downhill along X and Z. Gravity leans instead of the floor.
    pub slope: [f32; 2],
    /// Highest bump, in m.
    pub rough: f32,
    /// A step up beside the body: height, direction in radians and distance in m.
    pub step: Option<[f32; 3]>,
    pub seed: u32,
    /// What covers the floor, in bands across this direction in radians. The first one
    /// has no beginning. The body stands at 0, and the band there has to lie at 0 too.
    pub bands: [Option<Band>; BANDS],
    pub turn: f32,
    /// Slabs that rock under the foot, as far as this in radians.
    pub loose: f32,
}
impl Default for Terrain {
    fn default() -> Self {
        Self { grip: DRY, slope: [0.; 2], rough: 0., step: None, seed: 0, bands: [None; BANDS], turn: 0., loose: 0. }
    }
}
const DRY: f32 = 0.85;
/// Bumps lie on a jittered grid this wide, as far out as the body can fall.
const CELL: f32 = 0.25;
const FIELD: i32 = 7;
/// Width of a loose slab and how many lie on each side of the middle one.
const SLAB: f32 = 0.5;
const SLABS: i32 = 3;
/// Half width of every bed, enough to reach the walls from anywhere.
const WIDE: f32 = 2. * HALF;

impl Terrain {
    /// One layer everywhere.
    pub fn covered(soil: Soil) -> Self {
        Self::default().with(&[Band { from: 0., rise: 0., soil }])
    }
    fn with(mut self, bands: &[Band]) -> Self {
        for (to, b) in self.bands.iter_mut().zip(bands) {
            *to = Some(*b);
        }
        self
    }
}

fn unit(state: &mut u64) -> f32 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / 16_777_216.
}

impl World {
    /// Lab: put this ground under a character who stands. Call it once, before the push.
    pub fn terrain(&mut self, id: usize, t: Terrain) {
        // A seed alone, as every drawn condition has one, does not make another ground.
        if t == (Terrain { seed: t.seed, ..Terrain::default() }) {
            return;
        }
        self.characters.iter_mut().for_each(|f| f.rig.uneven = true);
        let grip = |c: ColliderBuilder| {
            c.friction(t.grip).friction_combine_rule(CoefficientCombineRule::Min)
        };
        if t.grip < DRY {
            for (_, c) in self.world.colliders.iter_mut() {
                if c.user_data == 0 && c.translation().y < 0. {
                    c.set_friction(t.grip);
                    c.set_friction_combine_rule(CoefficientCombineRule::Min);
                }
            }
        }
        let [x, z] = t.slope.map(f32::sin);
        self.down = V::new(x, -(1. - x * x - z * z).max(0.).sqrt(), z) * 9.81;
        self.world.gravity = self.down;
        let rig = &self.characters[id].rig;
        let center = flat(rig.center(&self.world).0);
        let low: Vec<V> = (0..N)
            .map(|i| self.world.bodies[rig.body[i]].translation())
            .filter(|p| p.y < 0.35)
            .collect();
        if t.bands[0].is_some() || t.loose > 0. {
            self.lay(&t, center);
        }
        if t.rough > 0. {
            let ground = self.world.insert_body(RigidBodyBuilder::fixed());
            let mut state = u64::from(t.seed) ^ 0x7E44_A111;
            for i in -FIELD..=FIELD {
                for j in -FIELD..=FIELD {
                    let [a, b, c, d] = std::array::from_fn(|_| unit(&mut state));
                    let at = center
                        + V::new(i as f32 + a - 0.5, 0., j as f32 + b - 0.5) * CELL;
                    let (high, wide) = (t.rough * (0.4 + 0.6 * c), 0.08 + 0.06 * d);
                    // Nothing grows into feet that already stand there.
                    if low.iter().any(|p| flat(*p - at).length() < wide + 0.16) {
                        continue;
                    }
                    // The cap of a ball that lies mostly under the floor.
                    let r = (high * high + wide * wide) / (2. * high);
                    let ball = ColliderBuilder::ball(r).translation(at + V::Y * (high - r));
                    self.world.insert_collider(grip(ball), Some(ground));
                }
            }
        }
        if let Some([high, angle, far]) = t.step {
            let out = V::new(angle.cos(), 0., angle.sin());
            let size = V::new(1.2, high / 2., 1.6);
            self.world.insert(
                RigidBodyBuilder::fixed()
                    .translation(center + out * (far + size.x) + V::Y * size.y)
                    .rotation(V::Y * -angle),
                grip(ColliderBuilder::cuboid(size.x, size.y, size.z)),
            );
        }
    }
}

impl World {
    /// Take the plain floor away and put the bands or the slabs in its place.
    fn lay(&mut self, t: &Terrain, center: V) {
        let ground =
            Ground { center, out: V::new(t.turn.cos(), 0., t.turn.sin()), bands: t.bands, grip: t.grip };
        let bands: Vec<Band> = t.bands.iter().flatten().copied().collect();
        let deepest = bands.iter().map(Ground::bed).fold(0., f32::min) - 0.1;
        for (_, c) in self.world.colliders.iter_mut() {
            if c.user_data == 0 && c.translation().y < 0. {
                c.set_position_wrt_parent(Pose::from_translation(V::Y * deepest));
            }
        }
        let bed = self.world.insert_body(RigidBodyBuilder::fixed());
        for (n, b) in bands.iter().enumerate() {
            let from = if n == 0 { -WIDE } else { b.from };
            let to = bands.get(n + 1).map_or(WIDE, |b| b.from);
            let top = Ground::bed(b);
            let size = V::new((to - from) * 0.5, (top - deepest) * 0.5, WIDE);
            let at = center + ground.out * ((from + to) * 0.5) + V::Y * (top - size.y);
            self.world.insert_collider(
                ColliderBuilder::cuboid(size.x, size.y, size.z)
                    .translation(at)
                    .rotation(V::Y * -t.turn)
                    .friction(b.soil.grip)
                    .friction_combine_rule(CoefficientCombineRule::Min),
                Some(bed),
            );
        }
        if t.loose > 0. {
            self.slabs(t, center, bed);
        }
        self.ground = Some(ground);
        for f in &mut self.characters {
            f.rig.earth = Some(Box::new(soil::Earth::new(&mut self.world, ground)));
        }
    }

    /// Stones or boards that each rest on one point and tip until an edge touches.
    fn slabs(&mut self, t: &Terrain, center: V, bed: rapier3d::prelude::RigidBodyHandle) {
        use rapier3d::prelude::{GenericJointBuilder, JointAxesMask, JointAxis};
        use rapier3d::prelude::{Group, InteractionGroups, InteractionTestMode};
        const THICK: f32 = 0.03;
        // The slabs do not rub against each other.
        let apart = InteractionGroups::new(Group::GROUP_2, !Group::GROUP_2, InteractionTestMode::And);
        let mut state = u64::from(t.seed) ^ 0x51AB_0E57;
        let ground = |c: ColliderBuilder| {
            c.friction(t.grip).friction_combine_rule(CoefficientCombineRule::Min)
        };
        for i in -SLABS..=SLABS {
            for j in -SLABS..=SLABS {
                let most = t.loose * (0.4 + 0.6 * unit(&mut state));
                let at = center + V::new(i as f32, 0., j as f32) * SLAB - V::Y * THICK;
                let half = SLAB * 0.5 - 0.005;
                let (slab, _) = self.world.insert(
                    RigidBodyBuilder::dynamic().translation(at).angular_damping(2.).can_sleep(false),
                    ground(ColliderBuilder::cuboid(half, THICK, half))
                        .density(2000.)
                        .collision_groups(apart),
                );
                let mut joint = GenericJointBuilder::new(
                    JointAxesMask::LIN_AXES | JointAxesMask::ANG_Y,
                )
                .local_anchor1(at)
                .contacts_enabled(false);
                for axis in [JointAxis::AngX, JointAxis::AngZ] {
                    // It lies almost level by itself and barely resists a foot.
                    joint = joint.limits(axis, [-most, most]).motor_position(axis, 0., 40., 6.);
                }
                self.world.insert_impulse_joint(bed, slab, joint);
            }
        }
        // Firm ground around them.
        let (inner, r) = ((SLABS as f32 + 0.5) * SLAB, WIDE * 0.5);
        for (x, z) in [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)] {
            let size = V::new(if x == 0. { WIDE } else { r }, 0.05, if x == 0. { r } else { inner });
            let at = center + V::new(x, 0., z) * (inner + r) - V::Y * size.y;
            self.world.insert_collider(
                ground(ColliderBuilder::cuboid(size.x, size.y, size.z)).translation(at),
                Some(bed),
            );
        }
    }
}

/// Grounds that give way. Firmness of snow and mud follows the game, the rest are
/// estimates.
pub mod soils {
    use super::Soil;
    pub const fn snow(depth: f32) -> Soil {
        Soil { depth, firm: 24., grip: 0.4, hold: 2., thick: 1.5, rebound: 0.08, damp: 1., ..Soil::HARD }
    }
    pub const fn crusted(depth: f32, crust: f32) -> Soil {
        Soil { crust, ..snow(depth) }
    }
    pub const fn mud(depth: f32) -> Soil {
        Soil { depth, firm: 90., grip: 0.35, hold: 4., thick: 6., rebound: 0.05, damp: 1., suction: 4., ..Soil::HARD }
    }
    /// Fresh and loose: a body goes in to the waist and deeper.
    pub const fn powder(depth: f32) -> Soil {
        Soil { depth, firm: 7., grip: 0.35, hold: 1., thick: 0.8, rebound: 0.05, damp: 1., ..Soil::HARD }
    }
    /// Half water. The deeper a leg goes, the harder it comes out.
    pub const fn bog(depth: f32) -> Soil {
        Soil { depth, firm: 10., grip: 0.3, hold: 2., thick: 5., rebound: 0.05, damp: 1., suction: 3., ..Soil::HARD }
    }
    pub const fn dry_sand(depth: f32) -> Soil {
        Soil { depth, firm: 60., grip: 0.6, hold: 6., thick: 2., rebound: 0.03, damp: 1., ..Soil::HARD }
    }
    pub const fn wet_sand(depth: f32) -> Soil {
        Soil { depth, firm: 120., grip: 0.7, hold: 8., thick: 4., rebound: 0.05, damp: 1., suction: 1., ..Soil::HARD }
    }
    pub const fn water(depth: f32) -> Soil {
        Soil { depth, grip: 0.5, thick: 0.5, lift: 1000., ..Soil::HARD }
    }
    pub const fn grass(depth: f32, grip: f32) -> Soil {
        Soil { depth, firm: 30., grip, hold: 0.2, thick: 0.1, rebound: 0.6, damp: 0.6, ..Soil::HARD }
    }
    pub const fn leaves(depth: f32, grip: f32) -> Soil {
        Soil { depth, firm: 8., grip, hold: 0.3, thick: 0.2, rebound: 0.4, damp: 1., ..Soil::HARD }
    }
    pub const fn earth(depth: f32) -> Soil {
        Soil { depth, firm: 70., grip: 0.5, hold: 5., thick: 2., rebound: 0.05, damp: 1., ..Soil::HARD }
    }
    pub const fn mattress(depth: f32) -> Soil {
        Soil { depth, firm: 20., grip: 0.7, hold: 0.5, thick: 0.3, rebound: 0.95, damp: 1., ..Soil::HARD }
    }
}

/// What a body can meet when it falls, from easy to hard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Dry,
    Tired,
    Wet,
    Ice,
    Ramp,
    Steep,
    Gravel,
    Rocks,
    Curb,
    Stair,
    Bus,
    /// Bodies of other weight and strength, `build.rs`, and one that carries something.
    Thin,
    Strong,
    Fat,
    Loaded,
    /// Kept out of training, to see whether what was learned carries over.
    WetRamp,
    TiredGravel,
    FatRamp,
    /// Ground that gives way, `soil.rs`.
    ThinSnow,
    Snow,
    DeepSnow,
    Crust,
    Mud,
    DeepMud,
    DrySand,
    WetSand,
    Water,
    DeepWater,
    Grass,
    Leaves,
    LooseSlope,
    Mattress,
    /// Ground that moves, or is not the same everywhere.
    Slabs,
    Boat,
    Split,
    Change,
    Beam,
    Stairs,
    /// Kept out of training too.
    SnowRamp,
    LoadedMud,
    SnowIce,
    TiredSand,
    /// Something to hold on to stands beside the lying body, `rise/hold.rs`.
    Wall,
    Crate,
    Car,
    /// Kept out of training too.
    IceCrate,
    TiredWall,
    /// Up to the chest, and water over the head.
    Powder,
    Bog,
    ChestWater,
    Swim,
}
impl Kind {
    pub const ALL: [(Self, &str); 51] = [
        (Self::Dry, "dry and flat"),
        (Self::Tired, "weak body"),
        (Self::Wet, "wet tiles"),
        (Self::Ice, "ice"),
        (Self::Ramp, "ramp 2-5°"),
        (Self::Steep, "steep ramp 5-10°"),
        (Self::Gravel, "gravel 1-2 cm"),
        (Self::Rocks, "bumps 2-4 cm"),
        (Self::Curb, "curb 8-12 cm"),
        (Self::Stair, "step 14-18 cm"),
        (Self::Bus, "moving vehicle"),
        (Self::Thin, "thin 50-65 kg"),
        (Self::Strong, "muscular 90-120 kg"),
        (Self::Fat, "fat 95-150 kg"),
        (Self::Loaded, "bag, load 5-25 kg"),
        (Self::WetRamp, "wet ramp *"),
        (Self::TiredGravel, "weak, gravel *"),
        (Self::FatRamp, "fat, ramp *"),
        (Self::ThinSnow, "thin snow 2-10 cm"),
        (Self::Snow, "snow 10-35 cm"),
        (Self::DeepSnow, "deep snow 35-100 cm"),
        (Self::Crust, "crusted snow"),
        (Self::Mud, "mud 5-15 cm"),
        (Self::DeepMud, "deep mud 15-40 cm"),
        (Self::DrySand, "dry sand"),
        (Self::WetSand, "wet sand"),
        (Self::Water, "water 10-50 cm"),
        (Self::DeepWater, "water 50-95 cm"),
        (Self::Grass, "wet grass"),
        (Self::Leaves, "cover of leaves"),
        (Self::LooseSlope, "loose earth slope"),
        (Self::Mattress, "mattress, cushion"),
        (Self::Slabs, "loose slabs, boards"),
        (Self::Boat, "rocking boat"),
        (Self::Split, "each foot different"),
        (Self::Change, "ground changes"),
        (Self::Beam, "beam, top of a wall"),
        (Self::Stairs, "stairs"),
        (Self::SnowRamp, "snowy ramp *"),
        (Self::LoadedMud, "loaded, mud *"),
        (Self::SnowIce, "thin snow on ice *"),
        (Self::TiredSand, "weak, sand *"),
        (Self::Wall, "beside a wall"),
        (Self::Crate, "beside a crate"),
        (Self::Car, "beside a car"),
        (Self::IceCrate, "on ice, crate *"),
        (Self::TiredWall, "weak, wall *"),
        (Self::Powder, "powder snow 80-140 cm"),
        (Self::Bog, "bog 60-120 cm"),
        (Self::ChestWater, "water 95-140 cm"),
        (Self::Swim, "water overhead"),
    ];
    /// Never to be trained on.
    pub fn held_out(self) -> bool {
        matches!(
            self,
            Self::WetRamp
                | Self::TiredGravel
                | Self::FatRamp
                | Self::SnowRamp
                | Self::LoadedMud
                | Self::SnowIce
                | Self::TiredSand
                | Self::IceCrate
                | Self::TiredWall
        )
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Condition {
    /// Weight in kg and share of fat, unless the body is the normal one.
    pub person: Option<[f32; 2]>,
    pub load: Option<build::Load>,
    pub terrain: Terrain,
    /// Share of the normal muscle strength.
    pub power: f32,
    /// The floor sways as in a bus: strongest pull in m/s2, direction, seconds per
    /// swing and where in it the trial begins.
    pub sway: Option<[f32; 4]>,
    /// It also sways across that and heaves, this much in m/s2.
    pub heave: f32,
    /// What stands beside the body once it lies: where, in degrees, and how far from its
    /// nearest part, in m.
    pub prop: Option<(Prop, f32, f32)>,
}
impl Condition {
    pub fn draw(kind: Kind, seed: u64) -> Self {
        let mut state = seed ^ 0x51ED_270B;
        let mut within = |a: f32, b: f32| a + (b - a) * unit(&mut state);
        let mut c = Self {
            person: None,
            load: None,
            terrain: Terrain::default(),
            power: 1.,
            sway: None,
            heave: 0.,
            prop: None,
        };
        let t = &mut c.terrain;
        let turn = within(0., std::f32::consts::TAU);
        let lean = |deg: f32| [turn.cos(), turn.sin()].map(|x| x * deg.to_radians());
        match kind {
            Kind::Dry => {}
            Kind::Tired => c.power = within(0.6, 0.85),
            Kind::Wet => t.grip = within(0.3, 0.45),
            Kind::Ice => t.grip = within(0.1, 0.2),
            Kind::Ramp => t.slope = lean(within(2., 5.)),
            Kind::Steep => t.slope = lean(within(5., 10.)),
            Kind::Gravel => t.rough = within(0.01, 0.02),
            Kind::Rocks => t.rough = within(0.02, 0.04),
            Kind::Curb => t.step = Some([within(0.08, 0.12), turn, within(0.25, 0.7)]),
            Kind::Stair => t.step = Some([within(0.14, 0.18), turn, within(0.25, 0.7)]),
            Kind::Bus => {
                c.sway = Some([within(0.5, 1.5), turn, within(3., 7.), within(0., 1.)]);
            }
            Kind::Thin => c.person = Some([within(50., 65.), within(0.08, 0.16)]),
            Kind::Strong => c.person = Some([within(90., 120.), within(0.1, 0.17)]),
            Kind::Fat => c.person = Some([within(95., 150.), within(0.3, 0.45)]),
            Kind::Loaded => {
                // A bag on the back, or something in one hand.
                let (bag, hand) = (within(0., 1.) < 0.6, within(0., 1.) < 0.5);
                let kilos = within(5., 25.);
                c.load = Some(if bag {
                    build::Load { part: CHEST, kilos, at: [0., -0.05, -0.2] }
                } else {
                    let part = if hand { LEFT_FIST } else { RIGHT_FIST };
                    build::Load { part, kilos: kilos * 0.5, at: [0., -0.1, 0.] }
                });
            }
            Kind::FatRamp => {
                c.person = Some([within(95., 130.), within(0.3, 0.42)]);
                t.slope = lean(within(2., 6.));
            }
            Kind::WetRamp => {
                t.grip = within(0.3, 0.45);
                t.slope = lean(within(2., 6.));
            }
            Kind::ThinSnow => *t = Terrain::covered(soils::snow(within(0.02, 0.1))),
            Kind::Snow => *t = Terrain::covered(soils::snow(within(0.1, 0.35))),
            Kind::DeepSnow => *t = Terrain::covered(soils::snow(within(0.35, 1.))),
            // A quiet stance on both feet holds, a step or a fall breaks through.
            Kind::Crust => {
                *t = Terrain::covered(soils::crusted(within(0.12, 0.4), within(16., 40.)));
            }
            Kind::Mud => *t = Terrain::covered(soils::mud(within(0.05, 0.15))),
            Kind::DeepMud => *t = Terrain::covered(soils::mud(within(0.15, 0.4))),
            Kind::DrySand => *t = Terrain::covered(soils::dry_sand(within(0.06, 0.15))),
            Kind::WetSand => *t = Terrain::covered(soils::wet_sand(within(0.03, 0.08))),
            Kind::Water => *t = Terrain::covered(soils::water(within(0.1, 0.5))),
            Kind::DeepWater => *t = Terrain::covered(soils::water(within(0.5, 0.95))),
            Kind::Powder => *t = Terrain::covered(soils::powder(within(0.8, 1.4))),
            Kind::Bog => *t = Terrain::covered(soils::bog(within(0.6, 1.2))),
            Kind::ChestWater => *t = Terrain::covered(soils::water(within(0.95, 1.4))),
            Kind::Swim => *t = Terrain::covered(soils::water(within(1.7, 3.))),
            Kind::Grass => {
                *t = Terrain::covered(soils::grass(within(0.02, 0.04), within(0.3, 0.45)));
            }
            Kind::Leaves => {
                *t = Terrain::covered(soils::leaves(within(0.04, 0.12), within(0.3, 0.4)));
            }
            Kind::LooseSlope => {
                *t = Terrain::covered(soils::earth(within(0.04, 0.1)));
                t.slope = lean(within(5., 12.));
            }
            Kind::Mattress => *t = Terrain::covered(soils::mattress(within(0.12, 0.25))),
            Kind::Slabs => t.loose = within(2., 7.).to_radians(),
            Kind::Boat => {
                c.sway = Some([within(0.5, 1.4), turn, within(2.5, 5.), within(0., 1.)]);
                c.heave = within(0.3, 1.);
            }
            Kind::Split | Kind::Change => {
                let mut pick = |hard: bool| match (within(0., if hard { 2. } else { 5. })) as u32 {
                    0 => Soil::HARD,
                    1 => Soil { grip: within(0.1, 0.2), ..Soil::HARD },
                    2 => soils::snow(within(0.05, 0.3)),
                    3 => soils::mud(within(0.05, 0.2)),
                    _ => soils::dry_sand(within(0.06, 0.15)),
                };
                let (here, mut there) = (pick(kind == Kind::Change), pick(false));
                if there == here {
                    there = soils::snow(0.15);
                }
                // The line runs between the feet, or some way off where it will fall.
                // The characters look along X, so their feet stand apart along Z.
                let (from, across) = if kind == Kind::Split {
                    (0., std::f32::consts::FRAC_PI_2)
                } else {
                    (within(0.25, 0.7), turn)
                };
                *t = Terrain::default().with(&[
                    Band { from: 0., rise: 0., soil: here },
                    Band { from, rise: 0., soil: there },
                ]);
                t.turn = across;
            }
            Kind::Beam => {
                // Along the way it looks, or across it under both soles.
                let along = within(0., 1.) < 0.5;
                let half = if along { within(0.22, 0.32) } else { within(0.17, 0.27) };
                let low = -within(0.1, 0.4);
                *t = Terrain::default().with(&[
                    Band { from: 0., rise: low, soil: Soil::HARD },
                    Band { from: -half, rise: 0., soil: Soil::HARD },
                    Band { from: half, rise: low, soil: Soil::HARD },
                ]);
                t.turn = if along { std::f32::consts::FRAC_PI_2 } else { 0. };
            }
            Kind::Stairs => {
                // It stands on one step, with some above and some below it.
                let (high, deep) = (within(0.14, 0.18), within(0.32, 0.4));
                let start = 3 + (within(0., 3.) as usize);
                let bands: [Band; BANDS] = std::array::from_fn(|n| Band {
                    from: (n as f32 - start as f32 - 0.5) * deep,
                    rise: (n as f32 - start as f32) * high,
                    soil: Soil::HARD,
                });
                *t = Terrain::default().with(&bands);
                t.turn = if within(0., 1.) < 0.5 { 0. } else { std::f32::consts::PI };
            }
            Kind::SnowRamp => {
                *t = Terrain::covered(soils::snow(within(0.05, 0.3)));
                t.slope = lean(within(3., 9.));
            }
            Kind::LoadedMud => {
                *t = Terrain::covered(soils::mud(within(0.08, 0.3)));
                c.load = Some(build::Load { part: CHEST, kilos: within(8., 25.), at: [0., -0.05, -0.2] });
            }
            Kind::SnowIce => {
                let snow = soils::snow(within(0.02, 0.06));
                *t = Terrain::covered(Soil { grip: within(0.1, 0.2), ..snow });
            }
            Kind::TiredSand => {
                c.power = within(0.6, 0.85);
                *t = Terrain::covered(soils::dry_sand(within(0.06, 0.15)));
            }
            Kind::Wall | Kind::Crate | Kind::Car | Kind::IceCrate | Kind::TiredWall => {
                let prop = match kind {
                    Kind::Wall | Kind::TiredWall => Prop::Wall,
                    Kind::Car => Prop::Car,
                    _ => Prop::Crate,
                };
                c.prop = Some((prop, turn.to_degrees(), within(0.05, 0.4)));
                match kind {
                    Kind::IceCrate => t.grip = within(0.1, 0.2),
                    Kind::TiredWall => c.power = within(0.6, 0.85),
                    // Who needs help most: a third of them are heavy.
                    _ if within(0., 1.) < 0.33 => {
                        c.person = Some([within(95., 140.), within(0.3, 0.42)]);
                    }
                    _ => {}
                }
            }
            Kind::TiredGravel => {
                c.power = within(0.6, 0.85);
                t.rough = within(0.01, 0.02);
            }
        }
        t.seed = seed as u32 ^ (seed >> 32) as u32;
        c
    }
    /// Call it once for a body that stands untethered.
    pub fn begin(&self, g: &mut World, id: usize) {
        if self.power < 1. {
            g.persona(id, mind::Persona { power: self.power, ..mind::Persona::NORMAL }, 0);
        }
        if let Some([kilos, fat]) = self.person {
            assert!(g.build(id, &build::Build::person(kilos, fat)));
        }
        if let Some(load) = self.load {
            assert!(g.carry(id, &[load]));
        }
        g.terrain(id, self.terrain);
    }
    /// Call it once, when the body starts to rise for the first time. Before that nobody
    /// knows where it will lie.
    pub fn lying(&self, g: &mut World, id: usize) {
        let Some((prop, bearing, gap)) = self.prop else { return };
        let (z, x) = bearing.to_radians().sin_cos();
        let s = g.snapshot(id);
        let far = s
            .parts
            .iter()
            .map(|p| (p.position[0] - s.center[0]) * x + (p.position[2] - s.center[2]) * z)
            .fold(0., f32::max);
        g.prop_beside(id, prop, bearing, far + gap, true);
    }
    /// Steps a body needs to get used to another weight before it is pushed.
    pub fn settling(&self) -> u32 {
        let soft = self.terrain.bands[0].is_some() || self.terrain.loose > 0.;
        if self.person.is_some() || self.load.is_some() || soft { 3 * HZ / 2 } else { 0 }
    }
    /// How much harder a push must be to do the same to this body.
    pub fn heft(&self) -> f32 {
        self.person.map_or(1., |p| p[0] / 77.4)
    }
    /// Call it before every step, `t` steps after `begin`.
    pub fn step(&self, g: &mut World, t: u32) {
        if let Some([most, turn, period, from]) = self.sway {
            let a = most
                * ((t as f32 / HZ as f32 / period + from) * std::f32::consts::TAU).sin();
            if self.heave == 0. {
                g.carriage([a * turn.cos(), a * turn.sin()]);
                return;
            }
            let wave = |share: f32, pace: f32| {
                share * ((t as f32 / HZ as f32 / period * pace + from) * std::f32::consts::TAU).cos()
            };
            let (b, up) = (wave(most * 0.5, 0.73), wave(self.heave, 1.31));
            g.deck([a * turn.cos() - b * turn.sin(), up, a * turn.sin() + b * turn.cos()]);
        }
    }
}
