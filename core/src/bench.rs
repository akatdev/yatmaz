//! A live bench for one body and its joints. Nobody else, no planned stance and
//! no way up: the body stands on its own muscles until it falls and then stays
//! down. Nothing holds it from outside.
use super::*;
use rapier3d::prelude::{ColliderBuilder, RigidBodyBuilder};

const ME: usize = 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mind {
    Awake,
    Out,
    Dead,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scene {
    Floor,
    Stairs,
}
/// One joint now: angle, ordinary range and neutral angle per axis, in degrees.
/// Axes are flexion, twist and side. A hinge has only the first.
#[derive(Clone, Copy, Debug)]
pub struct Joint {
    pub axes: usize,
    pub angle: [f32; 3],
    pub range: [[f32; 2]; 3],
    pub neutral: [f32; 3],
}

pub struct Bench {
    game: World,
    mind: Mind,
    /// Center and half sizes of the steps.
    pub boxes: Vec<[f32; 6]>,
}

/// Twelve steps down along -X with a landing at the top, `x` near its edge.
pub(crate) fn stairs(w: &mut PhysicsWorld, x: f32) -> Vec<[f32; 6]> {
    let mut boxes = vec![];
    let mut slab = |lo: f32, hi: f32, y: f32| {
        let (at, half) = (
            V::new((lo + hi) / 2., y / 2., 0.),
            V::new((hi - lo) / 2., y / 2., 1.2),
        );
        w.insert(
            RigidBodyBuilder::fixed().translation(at),
            ColliderBuilder::cuboid(half.x, half.y, half.z).friction(0.85),
        );
        boxes.push([at.x, at.y, at.z, half.x, half.y, half.z]);
    };
    slab(x - 0.35, x + 1.4, STAIRS);
    for k in 1..12 {
        let edge = x - 0.35 - 0.3 * (k - 1) as f32;
        slab(edge - 0.3, edge, STAIRS - 0.2 * k as f32);
    }
    boxes
}
pub(crate) const STAIRS: f32 = 2.4;

impl Bench {
    pub fn new(scene: Scene, mind: Mind) -> Self {
        let mut game = World::new();
        game.relax(ME);
        game.alone(ME);
        game.characters[ME].stay = true;
        for _ in 0..2 * HZ {
            game.step();
        }
        game.untether(ME);
        let mut bench = Self {
            game,
            mind: Mind::Awake,
            boxes: vec![],
        };
        if scene == Scene::Floor {
            for _ in 0..HZ {
                bench.step();
            }
        } else {
            let game = &mut bench.game;
            let x = game.world.bodies[game.characters[ME].rig.body[PELVIS]]
                .translation()
                .x;
            bench.boxes = stairs(&mut game.world, x);
            for h in game.characters[ME].rig.body {
                let b = &mut game.world.bodies[h];
                b.set_translation(b.translation() + V::Y * (STAIRS + 0.005), true);
                b.set_linvel(V::new(-2.4, 0., 0.), true);
                b.set_angvel(V::ZERO, true);
            }
            game.characters[ME].change(State::Fallen);
        }
        bench.set_mind(mind);
        bench
    }
    pub fn step(&mut self) {
        self.game.step();
    }
    pub fn snapshot(&self) -> Snapshot {
        self.game.snapshot(ME)
    }
    pub fn standing(&self) -> bool {
        self.game.characters[ME].stand.is_some()
    }
    pub fn mind(&self) -> Mind {
        self.mind
    }
    pub fn set_mind(&mut self, mind: Mind) {
        if mind == self.mind {
            return;
        }
        self.mind = mind;
        let f = &mut self.game.characters[ME];
        f.health = if mind == Mind::Dead { 0. } else { 100. };
        match mind {
            Mind::Awake => self.lie(2.),
            Mind::Out => f.change(State::Unconscious),
            Mind::Dead => f.change(State::Dead),
        }
    }
    /// Awake but off its feet. `age` skips the parts of a fall that are over.
    fn lie(&mut self, age: f32) {
        let f = &mut self.game.characters[ME];
        f.change(State::Fallen);
        f.age = age;
    }
    pub fn set_gravity(&mut self, on: bool) {
        let g = if on { -V::Y * 9.81 } else { V::ZERO };
        if self.game.world.gravity == g {
            return;
        }
        self.game.world.gravity = g;
        // There is nothing to stand on without weight. When it comes back the
        // arms still have time to reach for the floor.
        if self.mind == Mind::Awake {
            self.lie(if on { 0.4 } else { 2. });
        }
    }
    pub fn set_soft(&mut self, on: bool) {
        self.game.characters[ME].rig.soft = on;
    }
    pub fn set_neutral(&mut self, on: bool) {
        self.game.characters[ME].rig.neutral = on;
    }
    pub fn push(&mut self, part: usize, momentum: [f32; 3]) {
        self.game.perturb(ME, part, [0.; 3], momentum);
    }
    /// The standing body lifts its left forearm with its own muscle and lets it
    /// go. Returns false when it is not on its feet.
    pub fn drop_forearm(&mut self) -> bool {
        match &mut self.game.characters[ME].stand {
            Some(s) => {
                s.forearm = Some(1.);
                true
            }
            None => false,
        }
    }
    pub fn joints(&self) -> [Joint; N] {
        let rig = &self.game.characters[ME].rig;
        std::array::from_fn(|i| {
            if i == PELVIS {
                return Joint {
                    axes: 0,
                    angle: [0.; 3],
                    range: [[0.; 2]; 3],
                    neutral: [0.; 3],
                };
            }
            Joint {
                axes: tissue::axes(i),
                angle: tissue::angles(&self.game.world, rig, i)
                    .to_array()
                    .map(f32::to_degrees),
                range: tissue::range(i).map(|a| a.map(f32::to_degrees)),
                neutral: tissue::neutral(i).to_array().map(f32::to_degrees),
            }
        })
    }
}
impl Joint {
    /// Degrees past the ordinary range, 0 inside it.
    pub fn past(&self) -> f32 {
        (0..self.axes)
            .map(|k| {
                let [lo, hi] = self.range[k];
                (lo - self.angle[k]).max(self.angle[k] - hi)
            })
            .fold(0., f32::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(b: &mut Bench, seconds: f32) -> f32 {
        let mut peak = 0_f32;
        for _ in 0..(seconds * HZ as f32) as u32 {
            b.step();
            peak = b.joints().iter().map(Joint::past).fold(peak, f32::max);
        }
        peak
    }

    #[test]
    fn dropped_forearm_swings_down_and_stops_softly() {
        let mut b = Bench::new(Scene::Floor, Mind::Awake);
        assert!(b.standing() && b.drop_forearm());
        run(&mut b, 0.9);
        let up = b.joints()[5].angle[0];
        run(&mut b, 0.3);
        let (mut lowest, mut late) = (-180_f32, [0_f32, -180.]);
        for t in 0..3 * HZ {
            b.step();
            let a = b.joints()[5].angle[0];
            lowest = lowest.max(a);
            if t > 2 * HZ {
                late = [late[0].min(a), late[1].max(a)];
            }
        }
        println!("forearm: lifted {up:.0}, straightest {lowest:.1}, rests {late:.1?}");
        assert!(up < -85., "never lifted");
        assert!(lowest < 3., "elbow bent backward");
        assert!(late[0] > -40. && late[1] - late[0] < 3., "still swinging");
        assert!(b.standing(), "lost its balance over an arm");
    }

    #[test]
    fn switches_change_what_they_say() {
        // Without the soft ends a tumble bends the joints further.
        let tumble = |soft: bool| {
            let mut b = Bench::new(Scene::Stairs, Mind::Out);
            b.set_soft(soft);
            run(&mut b, 5.)
        };
        let (soft, bare) = (tumble(true), tumble(false));
        // Weightless: awake and out gather, dead does not.
        let float = |mind: Mind, neutral: bool| {
            let mut b = Bench::new(Scene::Floor, mind);
            b.set_neutral(neutral);
            b.set_gravity(false);
            run(&mut b, 12.);
            b.joints()[5].angle[0]
        };
        let elbows = [
            float(Mind::Awake, true),
            float(Mind::Out, true),
            float(Mind::Dead, true),
            float(Mind::Out, false),
        ];
        println!("stairs past {soft:.1} / {bare:.1}, elbows {elbows:.0?}");
        assert!(bare > soft + 10.);
        assert!(elbows[0] < -60. && elbows[1] < -60.);
        assert!(elbows[2] > -45. && elbows[3] > -45.);
    }

    #[test]
    fn body_stays_down_and_can_be_woken() {
        let mut b = Bench::new(Scene::Floor, Mind::Awake);
        b.push(CHEST, [120., 0., 0.]);
        run(&mut b, 6.);
        assert!(!b.standing() && b.snapshot().state == State::Fallen);
        b.set_mind(Mind::Out);
        run(&mut b, 6.);
        assert_eq!(b.snapshot().state, State::Unconscious);
        b.set_mind(Mind::Awake);
        run(&mut b, 1.);
        assert_eq!(b.snapshot().state, State::Fallen);
    }
}
