//! Input noise: white noise added at the filter's input, after Drive. No nih-plug here, and no
//! allocation.
//!
//! - **The level** ([`gain`]): the knob's position `p` (0–1) is the noise's RMS at the filter's
//!   input, `0.1 · p³`: −20 dBFS at 100 %, −20 + 60·log₁₀(p) dBFS below (75 % −27.5, 50 % −38.1,
//!   25 % −56.1), and exactly none at 0. A cube is a straight line in dB over log p, with fine
//!   steps at the bottom, and it reaches 0 without a jump.
//! - **The mode** ([`NoiseMode`]): Follow scales it by the input's envelope ([`Follower`]), so it is
//!   silent when the input is; Free leaves it constant, in silence too. A change glides.
//! - **The generator** ([`White`]): xorshift64*, even between ±√3 · RMS, with a seed of its own per
//!   channel, so left and right are uncorrelated; the same noise every time after a reset.
//!
//! It is made at the host's rate and goes through the oversampling with the signal, so its level
//! and spectrum are the same at 1×, 2× and 4×.

use crate::engine::Ramp;

/// The noise's RMS at the filter's input with the knob at 100 %: −20 dBFS.
pub const MAX_RMS: f64 = 0.1;
/// How long a change of the level or the mode takes, in seconds.
pub const SMOOTHING_SECONDS: f64 = 0.02;
/// The envelope follower's time constants, in seconds.
pub const ATTACK_SECONDS: f64 = 0.001;
pub const RELEASE_SECONDS: f64 = 0.1;
/// An envelope below this (−240 dBFS) is 0: it ends, instead of reaching subnormal numbers.
const SILENCE: f64 = 1e-12;
/// The channels' seeds (any two different numbers but 0).
const SEEDS: [u64; 2] = [0x9E37_79B9_7F4A_7C15, 0xD1B5_4A32_D192_ED03];

/// What the noise's level does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseMode {
    /// Scaled by the input's envelope: silent when the input is.
    Follow,
    /// Constant.
    Free,
}

/// The noise's RMS at the filter's input (in Free, or in Follow at an envelope of 1), for the
/// knob at `knob` (0–1).
pub fn gain(knob: f64) -> f64 {
    let p = knob.clamp(0.0, 1.0);
    MAX_RMS * p * p * p
}

/// White noise, even between ±√3 (an RMS of 1): xorshift64* (Vigna).
#[derive(Debug, Clone)]
pub struct White(u64);

impl White {
    pub fn new(seed: u64) -> White {
        White(seed.max(1))
    }

    #[inline]
    pub fn sample(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let bits = self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11;
        // 0 to 1 − 2⁻⁵³, to ±√3.
        let even = bits as f64 / (1u64 << 53) as f64;
        (2.0 * even - 1.0) * 3f64.sqrt()
    }
}

/// The input's envelope: its peaks, up with a time constant of 1 ms and down with 100 ms, at most
/// 1 (0 dBFS).
#[derive(Debug, Clone)]
pub struct Follower {
    value: f64,
    up: f64,
    down: f64,
}

impl Follower {
    pub fn new(sample_rate: f64) -> Follower {
        let step = |seconds: f64| 1.0 - (-1.0 / (seconds * sample_rate)).exp();
        Follower {
            value: 0.0,
            up: step(ATTACK_SECONDS),
            down: step(RELEASE_SECONDS),
        }
    }

    #[inline]
    pub fn next(&mut self, x: f64) -> f64 {
        // (`min` also turns a NaN into 1, so the envelope can't get stuck on one.)
        let size = x.abs().min(1.0);
        let step = if size > self.value {
            self.up
        } else {
            self.down
        };
        self.value += step * (size - self.value);
        if self.value < SILENCE {
            self.value = 0.0;
        }
        self.value
    }
}

/// The noise for both channels.
#[derive(Debug, Clone)]
pub struct Noise {
    /// The level, and how free it is of the envelope (0: Follow, 1: Free).
    gain: Ramp,
    free: Ramp,
    white: [White; 2],
    followers: [Follower; 2],
}

impl Noise {
    pub fn new(sample_rate: f64, knob: f64, mode: NoiseMode) -> Noise {
        let steps = (SMOOTHING_SECONDS * sample_rate).round() as u32;
        Noise {
            gain: Ramp::new(steps, gain(knob)),
            free: Ramp::new(steps, freedom(mode)),
            white: SEEDS.map(White::new),
            followers: [Follower::new(sample_rate), Follower::new(sample_rate)],
        }
    }

    /// The knob (0–1) and the mode for the samples that follow.
    pub fn set(&mut self, knob: f64, mode: NoiseMode) {
        self.gain.set(gain(knob));
        self.free.set(freedom(mode));
    }

    /// From the start: the same noise again, the envelopes at rest.
    pub fn reset(&mut self) {
        self.gain.jump(self.gain.target());
        self.free.jump(self.free.target());
        self.white = SEEDS.map(White::new);
        for follower in &mut self.followers {
            follower.value = 0.0;
        }
    }

    /// The next frame's noise for the input `x` (before Drive); `None` when there is none, so
    /// that nothing is added at all.
    #[inline]
    pub fn next(&mut self, x: [f64; 2]) -> Option<[f64; 2]> {
        let gain = self.gain.advance();
        let free = self.free.advance();
        // The envelopes run on with the noise off, so that it comes in where the input is.
        let envelopes = [self.followers[0].next(x[0]), self.followers[1].next(x[1])];
        if gain == 0.0 {
            return None;
        }
        Some([0, 1].map(|ch| {
            let follow = envelopes[ch] + free * (1.0 - envelopes[ch]);
            gain * follow * self.white[ch].sample()
        }))
    }
}

fn freedom(mode: NoiseMode) -> f64 {
    match mode {
        NoiseMode::Follow => 0.0,
        NoiseMode::Free => 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FS: f64 = 48_000.0;

    fn rms(x: &[f64]) -> f64 {
        (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt()
    }

    /// The knob's mapping as documented: −20 dBFS at 100 %, 60 dB per factor of ten below.
    #[test]
    fn the_knob_is_a_cube() {
        for (knob, dbfs) in [(1.0, -20.0), (0.75, -27.5), (0.5, -38.06), (0.25, -56.12)] {
            let got = 20.0 * gain(knob).log10();
            eprintln!("Noise {:>3.0} %: {got:.2} dBFS", 100.0 * knob);
            assert!((got - dbfs).abs() < 0.01, "{knob}: {got}");
        }
        assert_eq!(gain(0.0), 0.0);
        assert_eq!(gain(2.0), MAX_RMS);
    }

    /// The generator: RMS 1, no DC, white (no correlation with itself a sample on), and left and
    /// right uncorrelated.
    #[test]
    fn the_noise_is_white_and_different_left_and_right() {
        let n = 200_000;
        let [a, b] = SEEDS.map(|seed| {
            let mut white = White::new(seed);
            (0..n).map(|_| white.sample()).collect::<Vec<f64>>()
        });
        let mean = |x: &[f64], y: &[f64]| {
            x.iter().zip(y).map(|(a, b)| a * b).sum::<f64>() / x.len().min(y.len()) as f64
        };
        for x in [&a, &b] {
            assert!((rms(x) - 1.0).abs() < 0.01, "{}", rms(x));
            assert!((x.iter().sum::<f64>() / n as f64).abs() < 0.01);
            for lag in [1, 2, 7] {
                assert!(mean(&x[lag..], &x[..n - lag]).abs() < 0.01, "lag {lag}");
            }
            assert!(x.iter().all(|v| v.abs() <= 3f64.sqrt()));
        }
        assert!(mean(&a, &b).abs() < 0.01);
    }

    /// The envelope's times: up to 1 − 1/e of a step in 1 ms, down to 1/e in 100 ms; never over 1,
    /// and down to exactly 0.
    #[test]
    fn the_envelope_rises_in_1_ms_and_falls_in_100() {
        let e = std::f64::consts::E;
        let mut follower = Follower::new(FS);
        let risen = (0..48).map(|_| follower.next(0.5)).last().unwrap();
        assert!((risen - 0.5 * (1.0 - 1.0 / e)).abs() < 1e-6, "{risen}");
        let held = (0..4800).map(|_| follower.next(-0.5)).last().unwrap();
        assert!((held - 0.5).abs() < 1e-6);
        let fallen = (0..4800).map(|_| follower.next(0.0)).last().unwrap();
        assert!((fallen - 0.5 / e).abs() < 1e-6, "{fallen}");
        let end = (0..5 * 48_000).map(|_| follower.next(0.0)).last().unwrap();
        assert_eq!(end, 0.0);
        assert!((0..4800).all(|_| follower.next(10.0) <= 1.0));
        follower.next(f64::NAN);
        assert!(follower.next(0.0).is_finite());
    }

    /// The same noise again after a reset.
    #[test]
    fn a_reset_starts_the_same_noise_again() {
        let mut noise = Noise::new(FS, 0.8, NoiseMode::Free);
        let take = |noise: &mut Noise| {
            (0..100)
                .map(|_| noise.next([0.0; 2]).unwrap())
                .collect::<Vec<_>>()
        };
        let first = take(&mut noise);
        assert_ne!(first, take(&mut noise));
        noise.reset();
        assert_eq!(first, take(&mut noise));
    }
}
