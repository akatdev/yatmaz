//! Policy files. Keep the old controller for paired comparisons with generation 95.
//! The standard way up, see `World::taught`. The weights are in `web/getup-net.bin` and were
//! trained with `examples/train.rs`. Without a file a body gets up the way written by hand.
use super::*;
pub mod policy;

pub const OUTPUT: usize = 4;
const INPUT: usize = 4;
pub const BLOCK: usize = OUTPUT * (INPUT + 1);
pub const MUSCLES: usize = 7 * BLOCK;
pub const GATE: usize = 9;
pub const OLD_PARAMS: usize = MUSCLES + 4 * GATE;
pub const OLD_BYTES: usize = 8 + OLD_PARAMS * 4;
/// YATMAZ09 stores the frozen YATMAZ04 weights first, then the residual actor. YATMAZ08 is
/// the same with a narrower actor.
pub const PARAMS: usize = OLD_PARAMS + policy::ACTOR;
const OLD_MAGIC: &[u8] = b"YATMAZ04";
const NARROW_MAGIC: &[u8] = b"YATMAZ08";
const NARROW_BYTES: usize = 8 + (OLD_PARAMS + policy::NARROW) * 4;
const MAGIC: &[u8] = b"YATMAZ09";
/// Length of an encoded file.
pub const BYTES: usize = MAGIC.len() + PARAMS * 4;

#[derive(Clone)]
pub struct RollNet(std::sync::Arc<[f32]>);

impl RollNet {
    pub fn new(weights: &[f32]) -> Result<Self, &'static str> {
        if weights.len() == policy::ACTOR {
            return Self::new(&[&[0.; OLD_PARAMS][..], weights].concat());
        }
        if !matches!(weights.len(), OLD_PARAMS | PARAMS)
            || weights.iter().any(|v| !v.is_finite() || v.abs() > 8.)
        {
            return Err("invalid network weights");
        }
        Ok(Self(weights.into()))
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = if self.learned() { MAGIC } else { OLD_MAGIC }.to_vec();
        bytes.extend(self.0.iter().flat_map(|v| v.to_le_bytes()));
        bytes
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let magic = match bytes.len() {
            OLD_BYTES => OLD_MAGIC,
            NARROW_BYTES => NARROW_MAGIC,
            BYTES => MAGIC,
            _ => &[u8::MAX],
        };
        let raw = bytes.strip_prefix(magic).ok_or("wrong version or size of the network file")?;
        let mut w: Vec<_> =
            raw.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
        if magic == NARROW_MAGIC {
            let actor = policy::widen(&w.split_off(OLD_PARAMS));
            w.extend(actor);
        }
        Self::new(&w)
    }
    pub(super) fn learned(&self) -> bool {
        self.0.len() == PARAMS
    }
    pub fn weights(&self) -> &[f32] {
        &self.0
    }

    /// Separate timing neurons for rising from one knee and from a squat.
    /// Positive means wait for more sustained support. Sensors are evaluated
    /// anew while the feet carry the body, never after the handover.
    pub(super) fn handover(&self, s: &Sense, stage: Stage) -> f32 {
        let start = MUSCLES + usize::from(stage == Stage::Squat) * 2 * GATE;
        let row = &self.0[start..start + 2 * GATE];
        let v = s.yaw.inverse() * s.vel;
        let [a, b] = s.ankles.map(|foot| s.yaw.inverse() * (foot - s.com));
        let drift = v * 0.28;
        let inputs = [
            s.up(),
            v.y,
            v.z * 2.,
            v.x.abs() * 3.,
            (a.z - b.z).abs() * 2.,
            (0.11 - (drift.z - a.z.max(b.z))) * 10.,
            (drift.x - (a.x + b.x) * 0.5).abs() * 6.,
            (if a.z > b.z { b.y - a.y } else { a.y - b.y }) * 6.,
        ];
        // The first neuron permits an intervention, the second requests
        // its size. Leave the normal handover untouched outside that region.
        let gate = (4. * neuron(row, inputs)).clamp(0., 1.);
        let y = gate * neuron(&row[GATE..], inputs);
        0.08 + y * if y < 0. { 0.06 } else { 0.16 }
    }

    fn forward(&self, group: usize, input: [f32; INPUT]) -> [f32; OUTPUT] {
        std::array::from_fn(|i| {
            let row = &self.0[group * BLOCK + i * (INPUT + 1)..];
            neuron(row, input)
        })
    }
}

fn neuron<const M: usize>(row: &[f32], input: [f32; M]) -> f32 {
    let sum = input
        .iter()
        .zip(&row[1..])
        .fold(row[0], |a, (x, w)| a + x.clamp(-1., 1.) * w);
    sum / (1. + sum.abs())
}

impl World {
    /// The standard way up: sits up, goes to a stance it likes once it stands, and the
    /// network in `file` corrects its muscles on the way. It was trained with exactly that.
    /// Changes nothing if the file cannot be used.
    pub fn taught(&mut self, id: usize, file: &[u8]) -> Result<(), &'static str> {
        let net = RollNet::decode(file)?;
        self.sits_up(id, true);
        self.settles(id, true);
        self.roll_net(id, Some(net));
        Ok(())
    }
    /// None restores the original controller, including in a branched replay.
    pub fn roll_net(&mut self, id: usize, net: Option<RollNet>) {
        let f = &mut self.characters[id];
        f.net = net;
        if let Some(rise) = &mut f.rise {
            rise.feedback = [0.; OUTPUT];
            rise.policy = policy::Drive::default();
        }
    }
}

impl Rise {
    pub(super) fn corrections(&mut self, net: &RollNet, s: &Sense) -> Option<[(V, f32); N]> {
        let x = self.side;
        let far = usize::from(x > 0.);
        let near = 1 - far;
        let face = (s.pelvis * V::Z).y;
        let legs = (s.ankles[far] - s.ankles[near]).dot(s.pelvis * V::Z);
        let feet = s.load[LEFT_FOOT] + s.load[RIGHT_FOOT];
        let (group, input) = match self.stage {
            Stage::Roll | Stage::Press if self.retry => {
                (0, [s.face(), face, 3. * legs, s.knee_load()])
            }
            Stage::Sit if self.retry => (1, [s.face(), s.up(), face, feet]),
            // The upper leg may be trapped before the first push. Detect
            // a tilted pelvis or crossed ankles, also on a prone start.
            Stage::Roll | Stage::Press => {
                let width = (s.ankles[0] - s.ankles[1]).dot(s.pelvis * V::X);
                if self.stage == Stage::Press
                    && face < -0.72
                    && width > 0.08
                    && self.feedback == [0.; OUTPUT]
                {
                    return None;
                }
                (3, [s.face(), face, 3. * legs, width * 4.])
            }
            Stage::Kneel | Stage::Step => {
                let drift =
                    s.yaw.inverse() * (s.com + s.vel * 0.24 - (s.knees[0] + s.knees[1]) * 0.5);
                let sideways = s.vel.dot(s.yaw * V::X);
                if self.stage == Stage::Step && self.swing == 0. {
                    return None;
                }
                if self.stage == Stage::Kneel
                    && !self.retry
                    && sideways.abs() < 0.27
                    && drift.x.abs() < 0.14
                    && self.feedback == [0.; OUTPUT]
                {
                    return None;
                }
                let k = if self.stage == Stage::Step {
                    self.front
                } else {
                    far
                };
                let sign = if k == 0 { 1. } else { -1. };
                (
                    if self.stage == Stage::Kneel {
                        4
                    } else if self.restepping {
                        6
                    } else {
                        5
                    },
                    [
                        sign * drift.x * 5.,
                        sign * sideways * 3.,
                        drift.z * 3.,
                        s.knee_load(),
                    ],
                )
            }
            // When transferring to standing, correct drift relative to the feet.
            Stage::Squat | Stage::Lunge => {
                let v = s.yaw.inverse() * s.vel;
                let drift =
                    s.yaw.inverse() * (s.com - (s.ankles[0] + s.ankles[1]) * 0.5) + v * 0.28;
                let risk = (drift.x.abs() - 0.15).max(drift.z - 0.30);
                if !self.retry && (feet < 0.55 || risk < 0.) && self.feedback == [0.; OUTPUT] {
                    return None;
                }
                (2, [drift.x * 5., drift.z * 4., v.x, v.z])
            }
            _ => return None,
        };
        let next = net.forward(group, input);
        for (prev, y) in self.feedback.iter_mut().zip(next) {
            *prev += (y - *prev) * 0.16;
        }
        let [a, b, c, d] = self.feedback;
        let mut delta = [(V::ZERO, 1.); N];
        match group {
            0 | 3 => {
                delta[LEGS[far]] = (V::new(0.34 * a, 0., x * 0.26 * b), 1. + 0.25 * d);
                delta[LEGS[near]].0.x = -0.24 * a;
                delta[LEGS[far] + 1].0.x = 0.35 * c;
                delta[LEGS[near] + 1].0.x = -0.20 * c;
                delta[CHEST].0.y = x * 0.18 * d;
            }
            1 => {
                delta[CHEST].0.x = 0.14 * a;
                for k in 0..2 {
                    delta[ARMS[k]] = (V::X * (0.19 * b), 1. + 0.2 * d);
                    delta[LEGS[k]].0.x = 0.19 * c;
                }
            }
            4..=6 => {
                let k = if group == 4 { far } else { self.front };
                let sign = if k == 0 { 1. } else { -1. };
                delta[LEGS[k]].0 = V::new(0.16 * a, 0., sign * 0.13 * b);
                delta[LEGS[k] + 1] = (V::X * (0.18 * c), 1. + 0.15 * d);
                delta[WAIST].0.z = sign * 0.09 * d;
                delta[ARMS[1 - k]].1 = 1. + 0.14 * c;
            }
            _ => {
                delta[WAIST].0 = V::new(0.10 * a, 0., 0.10 * b);
                for leg in LEGS {
                    delta[leg].0 = V::new(0.09 * c, 0., 0.09 * d);
                    delta[leg + 1].1 = 1. + 0.12 * c;
                }
            }
        }
        Some(delta)
    }
}

/// Training-only record of which groups can have influenced a trajectory.
/// A mutation outside all these groups provably gives the same trajectory.
#[derive(Clone, Copy, Default)]
pub struct Groups(u16);

impl Groups {
    pub(super) fn all(&mut self) {
        self.0 = u16::MAX;
    }

    pub(super) fn observe(&mut self, r: &Rise) {
        self.0 |= match r.stage {
            Stage::Roll | Stage::Press if r.retry => 1,
            Stage::Roll | Stage::Press => 1 << 3,
            Stage::Sit if r.retry => 1 << 1,
            Stage::Squat => (1 << 2) | (1 << 8),
            Stage::Lunge => (1 << 2) | (1 << 7),
            Stage::Kneel => 1 << 4,
            Stage::Step if r.restepping => 1 << 6,
            Stage::Step => 1 << 5,
            _ => 0,
        };
    }

    pub fn unchanged(self, from: Option<&RollNet>, to: &RollNet) -> bool {
        if to.learned() || from.is_some_and(RollNet::learned) {
            return false; // A residual can act in every group.
        }
        let old = from.map_or(&[0.; OLD_PARAMS][..], RollNet::weights);
        (0..9).all(|i| {
            if self.0 & (1 << i) == 0 {
                return true;
            }
            let range = group_range(i);
            old[range.clone()] == to.weights()[range]
        })
    }
}

pub fn group_range(group: usize) -> std::ops::Range<usize> {
    if group < 7 {
        group * BLOCK..(group + 1) * BLOCK
    } else {
        let at = MUSCLES + (group - 7) * 2 * GATE;
        at..at + 2 * GATE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_version_size_and_finite_weights_are_required() {
        let bytes = RollNet::new(&[0.25; PARAMS]).unwrap().encode();
        assert!(bytes.starts_with(b"YATMAZ09"));
        assert_eq!(RollNet::decode(&bytes).unwrap().encode(), bytes);
        let mut legacy = [0; 712];
        legacy[..8].copy_from_slice(b"YATMAZ04");
        assert_eq!(RollNet::decode(&legacy).unwrap().encode(), legacy);
        assert!(RollNet::decode(&bytes[..BYTES - 1]).is_err());
        let mut old = bytes.clone();
        old[..8].copy_from_slice(b"YATMAZ04");
        assert!(RollNet::decode(&old).is_err());
        let mut invalid = bytes;
        invalid[8..12].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(RollNet::decode(&invalid).is_err());
    }

    /// The network of 24 December still thinks bit for bit the same after widening.
    #[test]
    fn a_narrow_network_is_read_as_the_same_function() {
        use policy::*;
        const H: usize = OLD_HIDDEN;
        let mut state = 1_u32;
        let mut unit = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / 16_777_216. - 0.5
        };
        let old: Vec<f32> = (0..OLD_PARAMS + NARROW).map(|_| unit()).collect();
        let mut bytes = NARROW_MAGIC.to_vec();
        bytes.extend(old.iter().flat_map(|v| v.to_le_bytes()));
        let net = RollNet::decode(&bytes).unwrap();
        assert_eq!(net.weights()[..OLD_PARAMS], old[..OLD_PARAMS]);
        let old = &old[OLD_PARAMS..];
        for _ in 0..50 {
            let x: InputVec = std::array::from_fn(|_| unit() * 2.);
            let (_, y) = forward(&net.weights()[OLD_PARAMS..], &x);
            let h: [f32; H] = std::array::from_fn(|j| {
                let z = linear(&old[j * (BODY + 1)..], &x[..BODY]);
                z / (1. + z.abs())
            });
            for (j, y) in y[..ACTIONS - 1].iter().enumerate() {
                let z = linear(&old[H * (BODY + 1) + j * (H + 1)..], &h);
                assert_eq!(y.to_bits(), z.to_bits());
            }
            assert_eq!(y[ACTIONS - 1], 0.);
        }
        let again = RollNet::decode(&net.encode()).unwrap();
        assert_eq!(again.weights(), net.weights());
        assert!(RollNet::decode(&bytes[..bytes.len() - 4]).is_err());
    }
}
