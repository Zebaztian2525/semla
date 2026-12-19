//! Vintage: what makes one analog unit unlike the next, and unlike itself a minute ago. No nih-plug
//! here, and no allocation.
//!
//! - **Drift** ([`Drift`]): the cutoff wanders slowly, at most ±[`DRIFT_OCTAVES`] at Vintage 100 %.
//!   Random points, evenly spread over ±1, every [`DRIFT_LAYERS`]' period, joined by a uniform cubic
//!   B-spline: a low-pass filter whose curve and first two derivatives have no jumps, and which never
//!   leaves the range of its points (so ±1 is a hard limit, not a clamp). Each channel's points are
//!   [`SHARED`] of a common one and the rest of its own.
//! - **Tolerances** ([`Unit`]): fixed deviations, one draw per channel and component, evenly spread
//!   over ± [`CUTOFF_TOLERANCE`], [`DAMPING_TOLERANCE`] and [`CHARACTER_TOLERANCE`] at 100 %.
//! - **The seed** decides all of it: [`random`] is a function of the seed, which value is asked for,
//!   and its number, with no state of its own. So the drift is a function of the seed and the time
//!   since the last reset, the same every time (and at every block size).
//! - Everything scales with the knob, which glides over 20 ms. At 0 the octaves are exactly 0 and the
//!   factors exactly 1: the engine's samples are 0.5's, bit for bit (tested). A new seed glides from
//!   the old unit to the new one over 20 ms.

use crate::engine::Ramp;

/// The drift's limit at Vintage 100 %, in octaves each way. (Change it here to have more or less.)
pub const DRIFT_OCTAVES: f64 = 0.1;
/// The drift's layers: seconds between the random points, and the layer's part of the whole (the
/// parts add up to 1).
pub const DRIFT_LAYERS: [(f64, f64); 2] = [(10.0, 0.6), (2.0, 0.4)];
/// The part of the drift both channels have in common; the rest is each one's own.
pub const SHARED: f64 = 0.7;
/// The tolerances at Vintage 100 %, each way: parts of the cutoff, of the damping R (not of the
/// Resonance knob, where the same part would be next to nothing low down and many dB near the top) and
/// of Character.
pub const CUTOFF_TOLERANCE: f64 = 0.03;
pub const DAMPING_TOLERANCE: f64 = 0.02;
pub const CHARACTER_TOLERANCE: f64 = 0.03;
/// How long a change of the knob or the seed takes, in seconds.
pub const SMOOTHING_SECONDS: f64 = 0.02;
/// The unit of a project from before Vintage.
pub const DEFAULT_SEED: u32 = 1;

/// The random streams: the tolerances, and the drift's (per layer: common, left, right).
const TOLERANCES: u64 = 0;
const DRIFT: u64 = 1;

/// A random number from −1 up to 1, evenly spread: number `index` of `stream` for `seed`. The
/// finalizer of SplitMix64 (Steele, Lea and Flood), applied to the seed and stream, then the index.
pub fn random(seed: u32, stream: u64, index: u64) -> f64 {
    let mix = |z: u64| {
        let z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    let bits = mix(mix((seed as u64) << 32 | stream) ^ index) >> 11;
    2.0 * (bits as f64 / (1u64 << 53) as f64) - 1.0
}

/// One channel's deviations, each from −1 to 1 (of its tolerance).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tolerances {
    pub cutoff: f64,
    pub damping: f64,
    pub character: f64,
}

/// What a channel has instead of the knobs' values: octaves on the cutoff, factors on the damping R
/// and on Character.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Offsets {
    pub octaves: f64,
    pub damping: f64,
    pub character: f64,
}

impl Offsets {
    pub const NONE: Offsets = Offsets {
        octaves: 0.0,
        damping: 1.0,
        character: 1.0,
    };
}

/// The tolerances of the unit with this seed, left and right.
pub fn tolerances(seed: u32) -> [Tolerances; 2] {
    [0, 3].map(|first| Tolerances {
        cutoff: random(seed, TOLERANCES, first),
        damping: random(seed, TOLERANCES, first + 1),
        character: random(seed, TOLERANCES, first + 2),
    })
}

/// The drift of both channels over time, from −1 to 1.
#[derive(Debug, Clone)]
struct Drift {
    seed: u32,
    /// The frames between the points, per layer.
    spacing: [f64; DRIFT_LAYERS.len()],
    /// Per layer: the number of the interval the points are for, and the four points that make
    /// the curve there, for each channel.
    at: [u64; DRIFT_LAYERS.len()],
    points: [[[f64; 4]; 2]; DRIFT_LAYERS.len()],
}

impl Drift {
    fn new(sample_rate: f64, seed: u32) -> Drift {
        let mut drift = Drift {
            seed,
            spacing: DRIFT_LAYERS.map(|(seconds, _)| seconds * sample_rate),
            at: [0; DRIFT_LAYERS.len()],
            points: Default::default(),
        };
        drift.set_seed(seed);
        drift
    }

    fn set_seed(&mut self, seed: u32) {
        self.seed = seed;
        for layer in 0..DRIFT_LAYERS.len() {
            self.draw(layer);
        }
    }

    /// The four points of the interval `layer` is in.
    fn draw(&mut self, layer: usize) {
        let stream = DRIFT + 3 * layer as u64;
        for k in 0..4 {
            let point = |who: u64| random(self.seed, stream + who, self.at[layer] + k as u64);
            let (common, own) = (point(0), [point(1), point(2)]);
            for (points, own) in self.points[layer].iter_mut().zip(own) {
                points[k] = SHARED * common + (1.0 - SHARED) * own;
            }
        }
    }

    /// Both channels' drift `frame` frames after the start.
    #[inline]
    fn at(&mut self, frame: u64) -> [f64; 2] {
        let mut sum = [0.0; 2];
        for (layer, (_, part)) in DRIFT_LAYERS.into_iter().enumerate() {
            let position = frame as f64 / self.spacing[layer];
            let interval = position as u64;
            if interval != self.at[layer] {
                self.at[layer] = interval;
                self.draw(layer);
            }
            // The uniform cubic B-spline's weights (all positive, their sum 1).
            let u = position - interval as f64;
            let v = 1.0 - u;
            let weights = [
                v * v * v / 6.0,
                (u * u * (3.0 * u - 6.0) + 4.0) / 6.0,
                (v * v * (3.0 * v - 6.0) + 4.0) / 6.0,
                u * u * u / 6.0,
            ];
            for (sum, points) in sum.iter_mut().zip(&self.points[layer]) {
                let curve: f64 = weights.iter().zip(points).map(|(w, p)| w * p).sum();
                *sum += part * curve;
            }
        }
        sum
    }
}

/// The whole: the knob, the unit and the time, to each channel's [`Offsets`].
#[derive(Debug, Clone)]
pub struct Vintage {
    /// The knob, 0–1.
    amount: Ramp,
    seed: u32,
    tolerances: [Tolerances; 2],
    drift: Drift,
    /// Frames since the last reset.
    frame: u64,
    /// After a new seed: where each channel was (the drift, and the tolerances), and how much of the
    /// new unit there is (1: all).
    before: [(f64, Tolerances); 2],
    blend: Ramp,
    /// Each channel's drift and tolerances now, and what they come to with the knob.
    now: [(f64, Tolerances); 2],
    /// The cutoff's tolerance in octaves (a logarithm: only when it changes).
    cutoff_octaves: [f64; 2],
    offsets: [Offsets; 2],
}

impl Vintage {
    pub fn new(sample_rate: f64, amount: f64, seed: u32) -> Vintage {
        let steps = (SMOOTHING_SECONDS * sample_rate).round() as u32;
        let tolerances = tolerances(seed);
        let start = tolerances.map(|t| (0.0, t));
        let mut vintage = Vintage {
            amount: Ramp::new(steps, amount.clamp(0.0, 1.0)),
            seed,
            tolerances,
            drift: Drift::new(sample_rate, seed),
            frame: 0,
            before: start,
            blend: Ramp::new(steps, 1.0),
            now: start,
            cutoff_octaves: [0.0; 2],
            offsets: [Offsets::NONE; 2],
        };
        vintage.reset();
        vintage
    }

    /// The knob (0–1) and the unit for the frames that follow: they glide there.
    pub fn set(&mut self, amount: f64, seed: u32) {
        self.amount.set(amount.clamp(0.0, 1.0));
        if seed != self.seed {
            self.seed = seed;
            self.tolerances = tolerances(seed);
            self.drift.set_seed(seed);
            self.before = self.now;
            self.blend.jump(0.0);
            self.blend.set(1.0);
        }
    }

    /// From the start: the knob and the unit where they are going, the drift at its first frame.
    pub fn reset(&mut self) {
        self.amount.jump(self.amount.target());
        self.blend.jump(1.0);
        self.frame = 0;
        self.update(true);
    }

    /// The knob and the unit at once where they are going, without the glide (for the tests: what
    /// the glide is for). The time stays.
    #[cfg(test)]
    pub(crate) fn jump(&mut self) {
        self.amount.jump(self.amount.target());
        self.blend.jump(1.0);
        self.update(true);
    }

    /// The next frame. Whether the damping's and Character's factors changed.
    #[inline]
    pub fn advance(&mut self) -> bool {
        let changing = self.amount.is_moving() || self.blend.is_moving();
        self.amount.advance();
        self.blend.advance();
        self.update(changing);
        self.frame += 1;
        changing
    }

    #[inline]
    fn update(&mut self, changing: bool) {
        let amount = self.amount.value();
        if amount == 0.0 {
            // (The time goes on, so that the drift doesn't depend on when the knob was turned.)
            self.now = self.tolerances.map(|t| (0.0, t));
            self.offsets = [Offsets::NONE; 2];
            return;
        }
        let drift = self.drift.at(self.frame);
        let e = self.blend.value();
        for ch in 0..2 {
            let mut now = (drift[ch], self.tolerances[ch]);
            if e < 1.0 {
                let (old_drift, old) = self.before[ch];
                let mix = |old: f64, new: f64| old + e * (new - old);
                now = (
                    mix(old_drift, now.0),
                    Tolerances {
                        cutoff: mix(old.cutoff, now.1.cutoff),
                        damping: mix(old.damping, now.1.damping),
                        character: mix(old.character, now.1.character),
                    },
                );
            }
            self.now[ch] = now;
            let (drift, tolerances) = now;
            if changing {
                self.cutoff_octaves[ch] =
                    (1.0 + amount * CUTOFF_TOLERANCE * tolerances.cutoff).log2();
            }
            self.offsets[ch] = Offsets {
                octaves: amount * DRIFT_OCTAVES * drift + self.cutoff_octaves[ch],
                damping: 1.0 + amount * DAMPING_TOLERANCE * tolerances.damping,
                character: 1.0 + amount * CHARACTER_TOLERANCE * tolerances.character,
            };
        }
    }

    /// Each channel's offsets, for the latest frame.
    #[inline]
    pub fn offsets(&self) -> &[Offsets; 2] {
        &self.offsets
    }

    /// The mean of the channels' octaves (for the window, which shows one cutoff).
    pub fn octaves(&self) -> f64 {
        0.5 * (self.offsets[0].octaves + self.offsets[1].octaves)
    }
}

#[cfg(test)]
mod tests;
