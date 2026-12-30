//! Several bodies in one world, where they run into each other, fall over each other and lie on
//! each other, and blows from outside. The solver works out every touch between two bodies like
//! a touch of the floor, equal and opposite. What is added here is only what a body makes of it:
//! muscles that a hard knock loosens, limbs that may push off somebody underneath, and the
//! patience of somebody who lies under another one.
use super::*;
use rapier3d::prelude::{Collider, ColliderHandle, QueryFilter, Ray};
use tune::knob;

/// Somebody in a crowd.
#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    /// X and Z on the floor, in m.
    pub at: [f32; 2],
    /// Where it looks, in radians: 0 along Z, a quarter turn along X.
    pub facing: f32,
    pub build: build::Build,
    pub persona: mind::Persona,
    pub seed: u32,
}
impl Default for Person {
    fn default() -> Self {
        Self { at: [0.; 2], facing: 0., build: build::Build::default(), persona: mind::Persona::NORMAL, seed: 1 }
    }
}
/// The place where something meets a body, `World::first_hit`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub id: usize,
    pub part: usize,
    /// On the skin, in the world.
    pub at: [f32; 3],
    /// Out of the body.
    pub normal: [f32; 3],
    /// How far it was, in m.
    pub far: f32,
}
#[derive(Clone)]
pub(crate) struct Pressing {
    id: usize,
    part: usize,
    anchor: V,
    per_tick: V,
    left: u32,
}
/// How long a blow lasts at most that shakes the muscles with all of its strength, in s.
const SUDDEN: f32 = 0.03;
/// Half of the floor under a crowd beyond the outermost body, in m.
const ROOM: f32 = 30.;

/// Weight of others, in N.
#[derive(Clone, Copy, Default)]
pub(crate) struct Weight {
    /// Of others on this body.
    pub above: f32,
    /// Of this body on others.
    pub below: f32,
}

impl World {
    /// A world with all of these people in it, at ease on their own muscles and close enough to
    /// touch if they are placed so. They are numbered as given. The floor has no walls.
    /// Everything else is asked for one by one, as for a body on its own. None if somebody has
    /// a build no body can have, or stands nowhere.
    pub fn crowd(people: &[Person]) -> Option<Self> {
        let sound = |p: &Person| p.at.iter().chain([&p.facing]).all(|x| x.is_finite());
        if !people.iter().all(sound) {
            return None;
        }
        let mut g = Self::with(arena(), vec![]);
        g.hall(people.iter().flat_map(|p| p.at).fold(0., |a: f32, x| a.max(x.abs())) + ROOM);
        for (id, p) in people.iter().enumerate() {
            let mut f = Character::place(&mut g.world, id, V::new(p.at[0], 0., p.at[1]), p.facing);
            f.faces = Some(Q::from_rotation_y(p.facing) * V::Z * 5.);
            f.rig.among = true;
            f.plan.half = f32::MAX;
            g.characters.push(f);
            if !g.build(id, &p.build) {
                return None;
            }
            g.relax(id);
        }
        for t in 0..4 * HZ {
            if t == 2 * HZ {
                for (id, p) in people.iter().enumerate() {
                    g.persona(id, p.persona, p.seed);
                    g.untether(id);
                }
            }
            g.step();
        }
        Some(g)
    }
    /// How many bodies there are.
    pub fn people(&self) -> usize {
        self.characters.len()
    }
    /// The first body in the way of something that moves from `from` along `direction`, up to
    /// `far` m. `except` is whoever swings it. A wall or the floor in between stops it.
    pub fn first_hit(&self, from: [f32; 3], direction: [f32; 3], far: f32, except: Option<usize>) -> Option<Hit> {
        let (from, way) = (V::from(from), V::from(direction));
        if !from.is_finite() || !way.is_finite() || way.length() < 1e-6 || !far.is_finite() {
            return None;
        }
        let way = way.normalize();
        let owner = |c: &Collider| (c.user_data as usize).checked_sub(1).map(|n| (n / N, n % N));
        let meets = |_: ColliderHandle, c: &Collider| (c.user_data as usize) < armed::MARK && owner(c).is_none_or(|(id, _)| Some(id) != except);
        let filter = QueryFilter::new().predicate(&meets);
        let (c, hit) = self.world.cast_ray_and_get_normal(&Ray::new(from, way), far, true, filter)?;
        let (id, part) = owner(&self.world.colliders[c])?;
        Some(Hit {
            id,
            part,
            at: (from + way * hit.time_of_impact).to_array(),
            normal: hit.normal.to_array(),
            far: hit.time_of_impact,
        })
    }
    /// A blow from outside: `momentum` in N s, given to `part` at `at` in the world within
    /// `seconds`. 0.01 is a stick, 0.03 a fist, 0.2 a shove, 0 everything at once. The place
    /// stays with the body while it turns. A sudden blow also loosens the muscles around it, a
    /// slow one only pushes. It does no harm and plays nothing: what the body does about it is
    /// up to its muscles and its balance.
    /// False, and nothing happens, for impossible numbers.
    pub fn blow(&mut self, id: usize, part: usize, at: [f32; 3], momentum: [f32; 3], seconds: f32) -> bool {
        let (at, j) = (V::from(at), V::from(momentum));
        if id >= self.characters.len() || part >= N || !at.is_finite() || !j.is_finite() || !seconds.is_finite() {
            return false;
        }
        let rig = &self.characters[id].rig;
        let j = j.clamp_length_max((165. * rig.heft).min(rig.build.mass[part] * 35.));
        let body = self.world.bodies[rig.body[part]].position();
        let middle = body.translation;
        let at = middle + (at - middle).clamp_length_max(0.35);
        let anchor = body.inverse_transform_point(at);
        let ticks = ((seconds.clamp(0., 2.) * HZ as f32).round() as u32).max(1);
        // Quiet legs hold no more than the weight on them, and what comes against one is over
        // before the thigh is awake. So a leg lets go sooner, and of slower pushes too.
        let (sudden, more) = if part >= LEFT_LEG { (knob(707, 0.2), knob(708, 2.)) } else { (SUDDEN, 1.) };
        self.characters[id].perturb(&self.world, part, at, j * more * (sudden / seconds.max(sudden)));
        self.blows.push(Pressing { id, part, anchor, per_tick: j / ticks as f32, left: ticks });
        true
    }
    pub(crate) fn press_on(&mut self) {
        let mut knocks = vec![];
        for b in &mut self.blows {
            let body = &mut self.world.bodies[self.characters[b.id].rig.body[b.part]];
            let at = body.position().transform_point(b.anchor);
            knocks.push((b.id, b.per_tick));
            body.apply_impulse_at_point(b.per_tick, at, true);
            b.left -= 1;
        }
        self.blows.retain(|b| b.left > 0);
        knocks.into_iter().for_each(|(id, j)| self.characters[id].knock += j);
    }
    /// What the bodies of a crowd feel of each other after a step.
    pub(crate) fn collide(&mut self) {
        if !self.characters.iter().any(|f| f.rig.among) {
            return;
        }
        for f in &mut self.characters {
            f.weight = Weight::default();
        }
        let mut knocks = vec![];
        for pair in self.world.contact_pairs() {
            let [a, b] = [pair.collider1, pair.collider2].map(|c| self.world.colliders[c].user_data as usize);
            if a == 0 || b == 0 || a.max(b) >= armed::MARK || (a - 1) / N == (b - 1) / N {
                continue;
            }
            let push = pair.total_impulse();
            if push == V::ZERO {
                continue;
            }
            for (who, push) in [(a - 1, -push), (b - 1, push)] {
                knocks.push((who, push));
            }
        }
        // The order of the pairs must not matter.
        knocks.sort_by_key(|k| k.0);
        for (who, push) in knocks {
            let f = &mut self.characters[who / N];
            let y = push.y / DT;
            f.weight.above += (-y).max(0.);
            f.weight.below += y.max(0.);
            f.knock += push;
            // Leaning and lying on each other is no knock.
            let sudden = push.length() - knob(701, 4.) * f.rig.heft;
            if sudden > 0. {
                f.jolt(who % N, sudden);
            }
        }
    }
    /// Weight in N that others have on this body, and that it has on others.
    pub fn piled(&self, id: usize) -> [f32; 2] {
        let w = &self.characters[id].weight;
        [w.above, w.below]
    }
    /// Who touches whom right now, the lower number first.
    pub fn touching(&self) -> Vec<[usize; 2]> {
        let mut out: Vec<_> = self
            .world
            .contact_pairs()
            .filter(|p| p.has_any_active_contact())
            .filter_map(|p| {
                let [a, b] = [p.collider1, p.collider2].map(|c| self.world.colliders[c].user_data as usize);
                if a.max(b) >= armed::MARK {
                    return None;
                }
                let [a, b] = [a.checked_sub(1)? / N, b.checked_sub(1)? / N];
                (a != b).then_some([a.min(b), a.max(b)])
            })
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(gap: f32) -> World {
        let at = |x, facing| Person { at: [x, 0.], facing, ..Person::default() };
        World::crowd(&[at(0., 1.5708), at(gap, -1.5708)]).unwrap()
    }
    fn momentum(g: &World) -> V {
        let bodies = g.characters.iter().flat_map(|f| f.rig.body).map(|h| &g.world.bodies[h]);
        bodies.map(|b| b.linvel() * b.mass()).sum()
    }
    fn shape(g: &World) -> Vec<[f32; 3]> {
        (0..g.people()).flat_map(|id| g.snapshot(id).parts.map(|p| p.position)).collect()
    }

    #[test]
    fn one_body_pushes_another_and_twice_the_same_way() {
        let run = || {
            let mut g = pair(0.7);
            let before = g.snapshot(1).center[0];
            assert!(g.touching().is_empty());
            assert!(g.blow(0, CHEST, g.snapshot(0).parts[CHEST].position, [120., 0., 0.], 0.1));
            let mut met = false;
            for _ in 0..HZ {
                g.step();
                met |= g.touching() == [[0, 1]];
            }
            assert!(met && g.snapshot(1).center[0] > before + 0.05, "{} {before}", g.snapshot(1).center[0]);
            shape(&g)
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn bodies_in_the_air_only_share_the_momentum_they_have() {
        // The air takes the same from both, whether they meet or not.
        let [meet, miss] = [0.7, 9.].map(|gap| {
            let (mut g, mut met) = (pair(gap), false);
            g.world.gravity = V::ZERO;
            for f in &g.characters {
                for h in f.rig.body {
                    let b = &mut g.world.bodies[h];
                    b.set_translation(b.translation() + V::Y * 3., true);
                }
            }
            for h in g.characters[0].rig.body {
                g.world.bodies[h].set_linvel(V::X * 3., true);
            }
            for _ in 0..HZ {
                g.step();
                met |= !g.touching().is_empty();
            }
            assert_eq!(met, gap < 1.);
            momentum(&g)
        });
        assert!(meet.x > 150. && meet.distance(miss) < 1.5, "{meet} {miss}");
    }

    #[test]
    fn a_blow_gives_what_it_says_where_it_lands() {
        let mut g = pair(3.);
        let c = g.snapshot(1).center;
        let hit = g.first_hit([1.5, c[1], c[2]], [1., 0., 0.], 3., None).unwrap();
        assert!(hit.id == 1 && hit.normal[0] < -0.3 && hit.far < 1.5, "{hit:?}");
        assert!(g.first_hit([1.5, c[1], c[2]], [1., 0., 0.], 3., Some(1)).is_none());
        let before = momentum(&g);
        assert!(g.blow(1, hit.part, hit.at, [20., 0., 0.], 0.));
        g.step();
        let got = momentum(&g) - before;
        assert!((got.x - 20.).abs() < 4., "{got}");
        for (part, at, j, s) in [(N, [0.; 3], [1.; 3], 0.), (0, [f32::NAN; 3], [1.; 3], 0.), (0, [0.; 3], [1.; 3], f32::INFINITY)] {
            assert!(!g.blow(1, part, at, j, s));
        }
        assert!(!g.blow(2, 0, [0.; 3], [1.; 3], 0.));
        assert!(World::crowd(&[Person { facing: f32::NAN, ..Person::default() }]).is_none());
    }
}
