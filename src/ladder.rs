//! Tone's Ladder: a resonant low-pass of 24 dB per octave after the transistor ladder, four one-pole
//! stages in a row with the last one's output fed back, inverted, to the first one's input.
//!
//! In continuous time (Huovilainen; Zavalishin, *The Art of VA Filter Design*, ch. 5–6), with
//! `T(v) = H·tanh(v/H)`, H the stages' linear range ([`HEADROOM`]), k the feedback and c the Bass Comp:
//!
//! ```text
//!   u   = x − k·T(y₄ − c·x)
//!   yᵢ' = ωc · (T(yᵢ₋₁) − T(yᵢ))        i = 1…4, y₀ = u
//! ```
//!
//! **For small signals** T is the identity, and with s = jΩ at the (prewarped) pole frequency
//!
//! ```text
//!   H(s) = (1 + c·k) / ((1 + s)⁴ + k)
//! ```
//!
//! - **The frequency** is the poles': ωc is where each of the four stages alone is 3 dB down, so at Tone
//!   Res 0 the filter is 12 dB down there (and 3 dB down at 0.435 times it), not 3 as Tone's Clean is.
//!   As the resonance rises its peak comes to the pole frequency: there the four stages together turn the
//!   phase half round, which is where the feedback adds.
//! - **The resonance** is k = [`MAX_FEEDBACK`] · Tone Res. At k = 4 the ladder oscillates by itself; the
//!   most here is a little under, so everything that rings dies out.
//! - **The bass** is (1 + c·k)/(1 + k) at 0 Hz: at c = 0 it falls as the resonance rises, as it does in the
//!   real one; at c = 1 the input is taken from what is fed back, so only what the filter has changed is,
//!   and the bass stands still at every k. (Also when it is loud: a slow signal has y₄ = x, and nothing is
//!   fed back.)
//!
//! **The saturation** can only lower the loop's gain (T's slope is 1 at most), so a loud sound rings
//! less than a soft one, never more: it holds the peak down, and nothing makes it oscillate.
//!
//! **Solved per sample.** Trapezoidal (TPT) integrators, `y = g·v + s`, `s ← 2y − s`, make it four
//! equations in the four outputs, with no delay in the feedback:
//!
//! ```text
//!   Fᵢ = yᵢ + g·(T(yᵢ) − T(yᵢ₋₁)) − sᵢ = 0,   g = tan(π·fc/fs)
//! ```
//!
//! Newton–Raphson on all four, from the previous sample's outputs (so the first step is the equations with
//! every tanh replaced by its tangent at the previous sample's operating point, which for small signals is
//! the answer). Each equation has only its own output and the one before it, and the first one the last:
//! so a step is worked out directly, every change as a line in the last one's, with no matrix. y₄ as a
//! function of itself round the loop only falls (every stage rises with its input, and the feedback is
//! inverted), so there is one solution, and the step's denominator is 1 at least. A step keeps every
//! output in the range it can have, `|yᵢ − sᵢ| ≤ 2·g·H`.
//!
//! That takes 3 to 5 steps, but with the pole frequency near half the sample rate (g large: at 1×, from about
//! 15 kHz) and a loud sound it can jump back and forth between the ends of the tanh. After
//! [`MAX_ITERATIONS`] steps the sample is therefore solved another way, which can't fail: one equation in y₄
//! alone, the way round the loop, `R(y₄) = φ(y₄) − y₄ = 0`, with each stage's `y + g·T(y) = r` solved on the
//! way ([`Ladder::stage`]). R falls everywhere, with a slope of −1 at least, so the root is kept between two
//! bounds, by Newton's steps or by halving; at most [`MAX_HALVINGS`] of them. No allocation.

use crate::filter::DENORMAL;

/// The most feedback (Tone Res at 1): at 4 it would oscillate by itself. A peak of 1/(4 − k) = 20
/// (+26 dB) at the pole frequency, and of 99 (+40 dB) with Bass Comp at 100 %: about the OTA model's.
pub const MAX_FEEDBACK: f64 = 3.95;

/// The stages' linear range (full scale is 1; see `ota::HEADROOM`), calibrated to be mild but heard: without
/// resonance a sine a tenth of Tone gets 0.6 % distortion at −6 dBFS and 2.3 % at 0 dBFS.
pub const HEADROOM: f64 = 2.0;

/// Newton steps per sample at most.
const MAX_ITERATIONS: usize = 8;
/// And steps of the other way, where those weren't enough.
const MAX_HALVINGS: usize = 60;
/// Close enough: when no output moves more than this, the iteration ends.
const TOLERANCE: f64 = 1e-12;

/// T and its slope.
#[inline]
fn bend(v: f64) -> (f64, f64) {
    let t = (v / HEADROOM).tanh();
    (HEADROOM * t, 1.0 - t * t)
}

/// One channel of it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ladder {
    g: f64,
    /// The integrators' states, and the stages' outputs at the last sample.
    s: [f64; 4],
    y: [f64; 4],
    /// The last sample's Newton steps, and how far from solved it ended, for the tests.
    pub iterations: usize,
    #[cfg(test)]
    pub residual: f64,
}

impl Ladder {
    /// The pole frequency as the integrators' gain, g = tan(π·fc/fs).
    pub fn set_corner(&mut self, g: f64) {
        self.g = g;
    }

    /// As if `x` had stood still for long: every stage where it then is (for small signals).
    pub fn settle(&mut self, x: f64, feedback: f64, comp: f64) {
        let y = x * (1.0 + comp * feedback) / (1.0 + feedback);
        self.s = [y; 4];
        self.y = [y; 4];
    }

    /// A stage's output: the y where `y + g·T(y) = r`. Newton from under it (in size): the left side bends
    /// down all the way there, so every step is toward the root and none past it.
    #[inline]
    fn stage(&self, r: f64) -> f64 {
        let (g, size) = (self.g, r.abs());
        let mut y = (size / (1.0 + g)).max(size - g * HEADROOM);
        for _ in 0..MAX_HALVINGS {
            let (t, slope) = bend(y);
            let step = (size - y - g * t) / (1.0 + g * slope);
            y += step;
            if step.abs() < TOLERANCE * (1.0 + y) {
                break;
            }
        }
        y.copysign(r)
    }

    /// All four outputs by the last one alone, between bounds (see the module docs).
    #[cold]
    fn solve_round(&self, x: f64, k: f64, comp: f64) -> ([f64; 4], usize) {
        let (g, s) = (self.g, self.s);
        let reach = 2.0 * g * HEADROOM;
        let (mut low, mut high) = (s[3] - reach, s[3] + reach);
        let mut last = self.y[3].clamp(low, high);
        let mut y = [0.0; 4];
        let mut before_last = f64::INFINITY;
        for step in 1..=MAX_HALVINGS {
            let (back, back_slope) = bend(last - comp * x);
            let (mut before, slope) = bend(x - k * back);
            let mut round = -k * back_slope * slope;
            for i in 0..4 {
                y[i] = self.stage(s[i] + g * before);
                let (t, slope) = bend(y[i]);
                round *= g / (1.0 + g * slope) * if i < 3 { slope } else { 1.0 };
                before = t;
            }
            let off = y[3] - last;
            if off > 0.0 {
                low = last;
            } else {
                high = last;
            }
            let mut next = last + off / (1.0 - round);
            // (Out of the bounds, or getting there too slowly: halve.)
            if !(next >= low && next <= high && (next - last).abs() <= 0.5 * before_last) {
                next = 0.5 * (low + high);
            }
            let moved = (next - last).abs();
            before_last = moved;
            last = next;
            if moved < TOLERANCE * (1.0 + last.abs()) {
                return (y, step);
            }
        }
        (y, MAX_HALVINGS)
    }

    /// One sample, with the feedback k (0 to [`MAX_FEEDBACK`]) and Bass Comp c (0–1).
    #[inline]
    pub fn process(&mut self, x: f64, feedback: f64, comp: f64) -> f64 {
        let (g, k, s) = (self.g, feedback, self.s);
        let reach = 2.0 * g * HEADROOM;
        // The equations at `y`: the Fᵢ, the slopes at y₁…y₄, and the first one's by y₄.
        let equations = |y: &[f64; 4]| {
            let (back, back_slope) = bend(y[3] - comp * x);
            let (mut before, u_slope) = bend(x - k * back);
            let (mut f, mut slopes) = ([0.0; 4], [0.0; 4]);
            for i in 0..4 {
                let (t, slope) = bend(y[i]);
                f[i] = y[i] + g * (t - before) - s[i];
                slopes[i] = slope;
                before = t;
            }
            (f, slopes, g * u_slope * k * back_slope)
        };
        let mut y = self.y;
        let mut solved = false;
        self.iterations = 0;
        while !solved && self.iterations < MAX_ITERATIONS {
            self.iterations += 1;
            let (f, slopes, loops) = equations(&y);
            // Every output's change as p + q·(the last one's).
            let own = 1.0 + g * slopes[0];
            let mut line = [(-f[0] / own, -loops / own); 4];
            for i in 1..4 {
                let own = 1.0 + g * slopes[i];
                let from = g * slopes[i - 1];
                line[i] = (
                    (from * line[i - 1].0 - f[i]) / own,
                    from * line[i - 1].1 / own,
                );
            }
            let last = line[3].0 / (1.0 - line[3].1);
            let mut step = 0.0_f64;
            for i in 0..4 {
                let next = y[i] + line[i].0 + line[i].1 * last;
                // (The whole step: held at the edge of the range it isn't solved.)
                step = step.max((next - y[i]).abs());
                y[i] = next.clamp(s[i] - reach, s[i] + reach);
            }
            solved = step < TOLERANCE * (1.0 + y[3].abs());
        }
        if !solved {
            let steps;
            (y, steps) = self.solve_round(x, k, comp);
            self.iterations += steps;
        }
        #[cfg(test)]
        {
            self.residual = equations(&y)
                .0
                .iter()
                .fold(0.0, |most, f| f.abs().max(most));
        }
        self.y = y;
        for i in 0..4 {
            self.s[i] = 2.0 * y[i] - s[i];
        }
        if self.s.iter().chain(&y).map(|v| v.abs()).sum::<f64>() < DENORMAL {
            self.s = [0.0; 4];
            self.y = [0.0; 4];
        }
        y[3]
    }
}

#[cfg(test)]
mod tests;
