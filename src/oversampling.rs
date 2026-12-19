//! Oversampling around the filter: 1×, 2× or 4×, with linear-phase half-band FIR filters up and
//! down (a Kaiser-windowed sinc, cut at a quarter of the higher rate; every other tap is zero).
//!
//! Linear phase makes the delay the same at every frequency and a whole number of samples, so the
//! plugin can report it to the host exactly ([`Factor::latency`]):
//!
//! - 2×: one stage up, one down, [`STAGE1_TAPS`] taps each, delay `M₁ = (taps − 1)/2` samples at
//!   2× in each, so `2·M₁` at 2× = `M₁` at the base rate.
//! - 4×: that stage, then a second, shorter one between 2× and 4× ([`STAGE2_TAPS`]: its images
//!   are far from the audio band), `M₂` samples at 4× each way: `M₁ + M₂/2` at the base rate
//!   (`M₂` is even for that).
//!
//! The first stage passes up to 20 kHz at 44.1 kHz (within 0.01 dB) and stops from 24.1 kHz (the
//! image of 20 kHz) by 100 dB, tested. Its buffers are allocated once, with the plugin;
//! processing allocates nothing.

use std::f64::consts::PI;

/// The first stage (base rate ↔ 2×): taps (4k + 3, so the outermost are not zero) and the Kaiser
/// window's β.
pub const STAGE1_TAPS: usize = 139;
const STAGE1_BETA: f64 = 10.0;
/// The second stage (2× ↔ 4×): taps (4k + 1, so its delay is even) and β.
pub const STAGE2_TAPS: usize = 29;
const STAGE2_BETA: f64 = 9.3;

/// How much the filter is oversampled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Factor {
    X1,
    X2,
    X4,
}

impl Factor {
    pub const ALL: [Factor; 3] = [Factor::X1, Factor::X2, Factor::X4];

    pub fn times(self) -> usize {
        match self {
            Factor::X1 => 1,
            Factor::X2 => 2,
            Factor::X4 => 4,
        }
    }

    /// The delay up and down, in samples at the base rate (the same at every sample rate).
    pub const fn latency(self) -> u32 {
        let m1 = (STAGE1_TAPS - 1) / 2;
        let m2 = (STAGE2_TAPS - 1) / 2;
        match self {
            Factor::X1 => 0,
            Factor::X2 => m1 as u32,
            Factor::X4 => (m1 + m2 / 2) as u32,
        }
    }
}

/// A half-band low-pass: `taps` long, cut at a quarter of its sample rate, DC gain 1.
pub fn half_band(taps: usize, beta: f64) -> Vec<f64> {
    let m = (taps - 1) as f64 / 2.0;
    let mut h: Vec<f64> = (0..taps)
        .map(|k| {
            let t = k as f64 - m;
            let sinc = if t == 0.0 {
                0.5
            } else if (k as i64 - m as i64) % 2 == 0 {
                // Every other tap of a half-band is zero: exactly.
                0.0
            } else {
                (PI * t / 2.0).sin() / (PI * t)
            };
            let w = bessel_i0(beta * (1.0 - (t / m).powi(2)).max(0.0).sqrt()) / bessel_i0(beta);
            sinc * w
        })
        .collect();
    let sum: f64 = h.iter().sum();
    for tap in &mut h {
        *tap /= sum;
    }
    h
}

/// The modified Bessel function of the first kind, order 0 (for the Kaiser window).
fn bessel_i0(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    for k in 1..50 {
        term *= (x / (2.0 * k as f64)).powi(2);
        sum += term;
        if term < 1e-17 * sum {
            break;
        }
    }
    sum
}

/// The last samples of a signal, newest first by [`History::get`].
#[derive(Debug, Clone)]
struct History {
    buffer: Vec<f64>,
    at: usize,
}

impl History {
    fn new(len: usize) -> History {
        History {
            buffer: vec![0.0; len],
            at: 0,
        }
    }

    #[inline]
    fn push(&mut self, x: f64) {
        self.at = if self.at == 0 {
            self.buffer.len() - 1
        } else {
            self.at - 1
        };
        self.buffer[self.at] = x;
    }

    /// The sample `ago` samples back (0: the newest).
    #[inline]
    fn get(&self, ago: usize) -> f64 {
        let i = self.at + ago;
        self.buffer[if i >= self.buffer.len() {
            i - self.buffer.len()
        } else {
            i
        }]
    }

    fn clear(&mut self) {
        self.buffer.iter_mut().for_each(|x| *x = 0.0);
    }
}

/// One stage up: each sample in, two out (zeros between, then the half-band, times 2).
#[derive(Debug, Clone)]
struct Up {
    /// The taps of each output phase: `h[2j]` and `h[2j + 1]`, times 2.
    phases: [Vec<f64>; 2],
    input: History,
}

impl Up {
    fn new(h: &[f64]) -> Up {
        let phase = |p: usize| h.iter().skip(p).step_by(2).map(|t| 2.0 * t).collect();
        Up {
            phases: [phase(0), phase(1)],
            input: History::new(h.len().div_ceil(2)),
        }
    }

    #[inline]
    fn process(&mut self, x: f64) -> [f64; 2] {
        self.input.push(x);
        let mut out = [0.0; 2];
        for (p, taps) in self.phases.iter().enumerate() {
            out[p] = taps
                .iter()
                .enumerate()
                .map(|(j, t)| t * self.input.get(j))
                .sum();
        }
        out
    }
}

/// One stage down: two samples in, one out (the half-band, then every other sample).
#[derive(Debug, Clone)]
struct Down {
    taps: Vec<f64>,
    input: History,
}

impl Down {
    fn new(h: &[f64]) -> Down {
        Down {
            taps: h.to_vec(),
            input: History::new(h.len()),
        }
    }

    /// Two samples in; out, the filtered first of them (the even phase: the delay stays whole).
    #[inline]
    fn process(&mut self, pair: [f64; 2]) -> f64 {
        self.input.push(pair[0]);
        let out = self
            .taps
            .iter()
            .enumerate()
            .filter(|(_, t)| **t != 0.0)
            .map(|(k, t)| t * self.input.get(k))
            .sum();
        self.input.push(pair[1]);
        out
    }
}

/// Up- and down-sampling for one channel, at any of the factors.
#[derive(Debug, Clone)]
pub struct Oversampler {
    up1: Up,
    up2: Up,
    down2: Down,
    down1: Down,
}

impl Default for Oversampler {
    fn default() -> Self {
        let (h1, h2) = (
            half_band(STAGE1_TAPS, STAGE1_BETA),
            half_band(STAGE2_TAPS, STAGE2_BETA),
        );
        Oversampler {
            up1: Up::new(&h1),
            up2: Up::new(&h2),
            down2: Down::new(&h2),
            down1: Down::new(&h1),
        }
    }
}

impl Oversampler {
    pub fn reset(&mut self) {
        for history in [
            &mut self.up1.input,
            &mut self.up2.input,
            &mut self.down2.input,
            &mut self.down1.input,
        ] {
            history.clear();
        }
    }

    /// One sample at the base rate into `factor` samples at the higher rate (`out[..factor]`).
    #[inline]
    pub fn up(&mut self, factor: Factor, x: f64, out: &mut [f64; 4]) {
        match factor {
            Factor::X1 => out[0] = x,
            Factor::X2 => out[..2].copy_from_slice(&self.up1.process(x)),
            Factor::X4 => {
                let [a, b] = self.up1.process(x);
                out[..2].copy_from_slice(&self.up2.process(a));
                out[2..].copy_from_slice(&self.up2.process(b));
            }
        }
    }

    /// `factor` samples at the higher rate (`input[..factor]`) back to one at the base rate.
    #[inline]
    pub fn down(&mut self, factor: Factor, input: &[f64; 4]) -> f64 {
        match factor {
            Factor::X1 => input[0],
            Factor::X2 => self.down1.process([input[0], input[1]]),
            Factor::X4 => {
                let a = self.down2.process([input[0], input[1]]);
                let b = self.down2.process([input[2], input[3]]);
                self.down1.process([a, b])
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::db;

    /// A filter's gain at `f` (a part of its sample rate).
    fn gain_db(h: &[f64], f: f64) -> f64 {
        let (re, im) = h.iter().enumerate().fold((0.0, 0.0), |(re, im), (k, t)| {
            let w = 2.0 * PI * f * k as f64;
            (re + t * w.cos(), im - t * w.sin())
        });
        db((re * re + im * im).sqrt())
    }

    #[test]
    fn the_first_stage_passes_20_khz_and_stops_its_image_at_44_1_khz() {
        let h = half_band(STAGE1_TAPS, STAGE1_BETA);
        let rate = 2.0 * 44_100.0;
        let pass = (0..=200)
            .map(|i| gain_db(&h, i as f64 * 100.0 / rate))
            .fold(0.0_f64, |m, g| m.max(g.abs()));
        let stop = (0..200)
            .map(|i| gain_db(&h, (24_100.0 + i as f64 * 100.0) / rate))
            .fold(f64::MIN, f64::max);
        eprintln!("stage 1: passband ripple {pass:.4} dB, stopband {stop:.1} dB");
        assert!(pass < 0.01, "{pass}");
        assert!(stop < -99.0, "{stop}");
        // Half-band: every other tap is zero, except the middle one.
        let m = (STAGE1_TAPS - 1) / 2;
        assert!((h[m] - 0.5).abs() < 1e-3);
        assert!(
            (1..m).step_by(2).all(|k| h[m + k] != 0.0)
                && (2..m).step_by(2).all(|k| h[m + k] == 0.0)
        );
    }

    #[test]
    fn the_second_stage_stops_the_images_of_the_audio_band() {
        let h = half_band(STAGE2_TAPS, STAGE2_BETA);
        let rate = 4.0 * 44_100.0;
        let pass = (0..=200)
            .map(|i| gain_db(&h, i as f64 * 100.0 / rate))
            .fold(0.0_f64, |m, g| m.max(g.abs()));
        let stop = (0..200)
            .map(|i| gain_db(&h, (88_200.0 - 20_000.0 + i as f64 * 100.0) / rate))
            .fold(f64::MIN, f64::max);
        eprintln!("stage 2: passband ripple {pass:.4} dB, stopband {stop:.1} dB");
        assert!(pass < 0.01, "{pass}");
        assert!(stop < -90.0, "{stop}");
    }

    /// Up and down again: the input, delayed by exactly the latency (a sine well inside the band).
    #[test]
    fn up_and_down_is_a_delay_of_the_reported_latency() {
        for factor in Factor::ALL {
            let mut os = Oversampler::default();
            let latency = factor.latency() as usize;
            let x = |i: usize| (2.0 * PI * 1234.5 * i as f64 / 44_100.0).sin() * 0.7;
            let mut buffer = [0.0; 4];
            let mut worst = 0.0_f64;
            for i in 0..4000 {
                os.up(factor, x(i), &mut buffer);
                let y = os.down(factor, &buffer);
                if i >= latency + 200 {
                    worst = worst.max((y - x(i - latency)).abs());
                }
            }
            eprintln!("{factor:?}: latency {latency}, off by at most {worst:.1e}");
            assert!(worst < 1e-4, "{factor:?}: {worst}");
        }
        assert_eq!(Factor::X1.latency(), 0);
    }
}
