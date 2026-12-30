//! Training instrumentation. None of these measurements enters the policy.
use super::*;

#[derive(Default)]
pub struct RollScore {
    pub up: bool,
    pub stayed: bool,
    pub steps: u32,
    /// Conservative superset of the motor and transition rows that could
    /// affect this path, even when the baseline has no network attached.
    pub used: net::Groups,
    stood: u32,
    progress: f32,
    cost: f32,
    last: Option<[V; N]>,
    diff: [V; N],
    air: u32,
}
impl RollScore {
    /// Called once after each physics step, beginning at Rising.
    pub fn sample(&mut self, g: &World, id: usize) -> bool {
        self.steps += 1;
        let w = &g.world;
        let f = &g.characters[id];
        let rig = &f.rig;
        let body = |i: usize| &w.bodies[rig.body[i]];
        let (center, vel) = rig.center(w);
        if !center.is_finite() || !vel.is_finite() {
            self.used.all();
            self.cost = 1000.;
            return true;
        }
        if let Some(r) = &f.rise {
            self.used.observe(r);
            self.progress = self.progress.max(r.progress());
            // Rapier writes back the impulse of the last solver substep.
            let substeps = w.integration_parameters.num_solver_iterations
                + body(PELVIS).additional_solver_iterations();
            let mut saturated = 0;
            for i in 1..N {
                let joint = &w.impulse_joints.get(rig.link[i]).unwrap().data;
                if AXES.iter().take(tissue::axes(i)).any(|&axis| {
                    joint.motor(axis).is_some_and(|m| {
                        m.max_force > 0.
                            && m.impulse.abs() * substeps as f32 >= 0.95 * m.max_force * DT
                    })
                }) {
                    saturated += 1;
                }
            }
            self.cost += DT * (0.06 * saturated as f32 + 0.18 * r.effort);
        }
        // A failed transition can remove Rise immediately after a motor
        // update. Never reuse such a trajectory across differing networks.
        // Standing is different: the handover itself has no motor output,
        // and the sustained-support stage was already observed.
        if !self.up && f.rise.is_none() && f.state != State::Standing {
            self.used.all();
        }
        let spin = rig.body.map(|h| w.bodies[h].angvel());
        if let Some(prev) = self.last {
            for i in 0..N {
                let d = spin[i] - prev[i];
                // Rapid sign reversals in angular acceleration, not smooth rotation.
                let shake = (-d.dot(self.diff[i])).max(0.).sqrt();
                self.cost +=
                    DT * (0.08 * (shake - 0.5).max(0.) + 0.02 * (spin[i].length() - 10.).max(0.));
                self.diff[i] = d;
            }
        }
        self.last = Some(spin);
        self.cost += DT * (2. * (flat(vel).length() - 1.3).max(0.) + 3. * (vel.y - 1.6).max(0.));
        if (0..N).any(|i| rig.grounded(w, i)) {
            self.air = 0;
        } else {
            self.air += 1;
            if self.air > 2 {
                self.cost += DT * 12.;
            }
        }
        if f.state == State::Standing {
            if !self.up {
                self.up = true;
                self.stood = self.steps;
            }
            self.stayed = self.steps - self.stood >= 3 * HZ;
            return self.stayed;
        }
        self.up
    }
    /// Non-overlapping bands even at maximum cost. Losing balance after
    /// the first handover ends the trial, so a later recovery cannot hide it.
    pub fn value(&self) -> f32 {
        let reward = if self.stayed {
            10.
        } else if self.up {
            2.
        } else {
            0.
        };
        reward + 0.2 * self.progress - 0.5 * (self.cost / (2. + self.cost)).min(1.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn costs_and_progress_cannot_reverse_outcomes() {
        let mut score = RollScore {
            progress: 1.,
            ..Default::default()
        };
        let failed = score.value();
        score.progress = 0.;
        score.up = true;
        score.cost = f32::MAX;
        assert!(score.value() > failed);
        score.progress = 1.;
        score.cost = 0.;
        let fell_back = score.value();
        score.progress = 0.;
        score.stayed = true;
        score.cost = f32::MAX;
        assert!(score.value() > fell_back);
    }
}

/// Training only. Use the change in this bounded potential, with no discount.
/// Use load-bearing limbs rather than an assumed floor height on steps.
#[derive(Default)]
pub struct ReturnMeter {
    motion: RollScore,
    slip: f32,
}
impl ReturnMeter {
    pub fn tick(&mut self, g: &World, id: usize) {
        // RollScore's old stopping rule is intentionally ignored. As in the tables of `terrain`,
        // this task allows another attempt within the same 14 second horizon.
        self.motion.sample(g, id);
        let rig = &g.characters[id].rig;
        for i in [LEFT_FOOT, RIGHT_FOOT, LEFT_FIST, RIGHT_FIST] {
            if rig.load(&g.world, i) > 15. {
                let b = &g.world.bodies[rig.body[i]];
                let sole = if i == LEFT_FOOT || i == RIGHT_FOOT {
                    0.05
                } else {
                    0.09
                };
                let v = b.velocity_at_point(b.translation() - V::Y * sole);
                self.slip += DT * (flat(v).length() - 0.12).max(0.);
            }
        }
    }
    pub fn potential(&self, g: &World, id: usize) -> f32 {
        let rig = &g.characters[id].rig;
        let w = &g.world;
        let (center, vel) = rig.center(w);
        let mut load = 0.;
        let mut support = V::ZERO;
        for i in 0..N {
            let f = rig.load(w, i);
            support += w.bodies[rig.body[i]].translation() * f;
            load += f;
        }
        // Penalize average intensity, with a one-second floor for short starts.
        let seconds = (self.motion.steps as f32 * DT).max(1.);
        let cost = (self.motion.cost + 0.7 * self.slip) / seconds;
        let mut out = -0.55 * cost / (2. + cost);
        if load > 10. {
            let gap = center - support / load;
            // Rising all the way is worth a sixth of staying up. With 0.45, as in the run of
            // 24 December, a fall after which nobody stands up taught almost nothing.
            out += 2. * gap.y.clamp(0., 0.7)
                + 0.2 * (1. - flat(gap + vel * 0.25).length() * 2.).max(0.);
        }
        out
    }
}
