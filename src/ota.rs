//! The OTA model: the same 12 dB state-variable filter as [`crate::filter`], with the saturation
//! where an OTA circuit (the SEM's CA3080s) has it: at the integrators' inputs, on everything
//! summed there, the resonance (damping) feedback included, instead of on the stored states
//! afterwards.
//!
//! An OTA integrator charges its capacitor with a current proportional to tanh of its input
//! voltage, so in continuous time (Zavalishin, *The Art of VA Filter Design*, ch. 6, nonlinear
//! SVFs with the saturators inside the integrators):
//!
//! ```text
//!   hp  = x − 2R·bp − lp           (the summed input of the first OTA)
//!   bp' = ωc · tanh(hp)
//!   lp' = ωc · tanh(bp)
//! ```
//!
//! Discretized with trapezoidal (TPT) integrators, `y = g·v + s`, `s ← 2y − s`, the zero-delay
//! feedback makes it an implicit equation per sample. With `lp = g·tanh(bp) + s₂` substituted, it
//! is one equation in `bp`:
//!
//! ```text
//!   F(bp) = bp − g·tanh(x − 2R·bp − g·tanh(bp) − s₂) − s₁ = 0
//! ```
//!
//! `F' = 1 + g·tanh'(hp)·(2R + g·tanh'(bp)) ≥ 1`: `F` rises everywhere, so the root is unique,
//! and it lies in `[s₁ − g·H, s₁ + g·H]`, H the OTAs' linear range (see [`HEADROOM`]: each OTA is
//! `H·tanh(v/H)`, and `|H·tanh| < H`; the equations above are written for H = 1). It is found by
//! Newton–Raphson, at most [`MAX_ITERATIONS`] steps, kept inside that bracket (a step out of it
//! bisects instead). The first guess comes from the previous sample: the equation with each tanh
//! replaced by its tangent at the previous sample's operating point, which is linear and solved
//! exactly (for small signals it is the answer). No allocation.
//!
//! **Asymmetry.** The two halves of a real OTA's input pair don't match, so its curve isn't quite odd: it
//! is tanh about a point b beside the middle, `tanh(u + b) − tanh(b)`, and gives even harmonics too. Divided
//! by its slope at 0 (so that the cutoff and the damping stay what they are for small signals), that is
//!
//! ```text
//!   H·t / (1 + β·t),      t = tanh(v/H),  β = tanh(b)      (slope (1 − t²) / (1 + β·t)²)
//! ```
//!
//! exactly: the same tanh, and at β = 0 the OTA above to the last bit. Near 0 it is `v − (β/H)·v²`: the second
//! harmonic grows with the level at the OTAs, and so with the resonance and Drive. It still rises
//! everywhere (0 ≤ β < 1) and is 0 at 0, so all of the above holds: `F' ≥ 1`, one root, now in
//! `[s₁ − g·H/(1 − β), s₁ + g·H/(1 + β)]`; and silence is silence, whatever β is. The outputs get a DC part,
//! which [`crate::engine`] takes away.
//!
//! For small signals tanh is the identity and this is exactly the linear TPT filter, the same as
//! the clean model's: the same cutoff, the same peak 1/(2R) (tested within 0.1 dB). Louder, the
//! OTAs slew: the states can change by at most `2g` a sample, so the resonance peak is held by the
//! saturation, and the damping can go further down than in the clean model ([`MIN_DAMPING`]): the
//! real SEM doesn't self-oscillate, and neither does this (R > 0 always: a ring dies out).

use crate::filter::{Fade, FilterType, DENORMAL, MAX_CUTOFF_RATIO};
use std::f64::consts::PI;

/// The least damping in the OTA model: just above self-oscillation (R = 0). A small-signal peak
/// of 1/(2R) = 100 (+40 dB) at the cutoff, which the saturation holds down at any real level.
pub const MIN_DAMPING: f64 = 0.005;
/// The OTAs' linear range, by default: each integrator's input goes through
/// `H · tanh(v / H)`. (In the plugin H is the Character parameter, [`OtaSvf::set_headroom`],
/// 1–3, 2 for new instances; this is the filter's own default, which its tests measure at.)
/// At 1.0 a signal at 0 dBFS (Drive 0 dB) is where the OTAs start to bend. Higher: cleaner and
/// more resonant at a given level; lower: more saturation, the resonance held down sooner. Small
/// signals are not affected (the calibration holds at any value).
pub const HEADROOM: f64 = 1.0;
/// Newton steps per sample, at most.
pub const MAX_ITERATIONS: usize = 4;
/// Close enough: a Newton step smaller than this ends the iteration.
const TOLERANCE: f64 = 1e-12;

/// One channel of the OTA model. The same interface as [`crate::filter::Svf`].
#[derive(Debug, Clone)]
pub struct OtaSvf {
    sample_rate: f64,
    /// The two integrator states: band-pass, low-pass.
    s: [f64; 2],
    g: f64,
    r: f64,
    /// The OTAs' linear range H (see [`HEADROOM`]).
    headroom: f64,
    /// The OTAs' asymmetry β ([`OtaSvf::set_asymmetry`]).
    asymmetry: f64,
    /// The last sample's operating point, the OTAs' inputs (hp and bp): the next sample's first
    /// guess is solved with tanh linearized there.
    last_hp: f64,
    last_bp: f64,
    filter_type: FilterType,
    fade: Fade,
    /// Newton steps per sample, at most ([`MAX_ITERATIONS`]).
    max_iterations: usize,
    /// The last sample's Newton steps, and how far from solved it ended (|F|), for the tests.
    pub iterations: usize,
    pub residual: f64,
}

impl OtaSvf {
    pub fn new(sample_rate: f64) -> OtaSvf {
        let mut svf = OtaSvf {
            sample_rate,
            s: [0.0; 2],
            g: 0.0,
            r: 1.0,
            headroom: HEADROOM,
            asymmetry: 0.0,
            last_hp: 0.0,
            last_bp: 0.0,
            filter_type: FilterType::Lowpass,
            fade: Fade::new(sample_rate),
            max_iterations: MAX_ITERATIONS,
            iterations: 0,
            residual: 0.0,
        };
        svf.set_cutoff(1000.0);
        svf
    }

    pub fn reset(&mut self) {
        self.s = [0.0; 2];
        self.last_hp = 0.0;
        self.last_bp = 0.0;
        self.fade.at = 1.0;
    }

    /// The cutoff in Hz, held at 0.49 of the sample rate (as the clean model).
    pub fn set_cutoff(&mut self, hz: f64) {
        self.g = (PI * hz.min(self.sample_rate * MAX_CUTOFF_RATIO) / self.sample_rate).tan();
    }

    /// The cutoff as the integrators' gain, g = tan(π·fc/fs) (what [`OtaSvf::set_cutoff`] works out).
    pub fn set_corner(&mut self, g: f64) {
        self.g = g;
    }

    /// Resonance 0–1: damping R = 1 − resonance, held at [`MIN_DAMPING`] or more.
    pub fn set_resonance(&mut self, resonance: f64) {
        self.r = (1.0 - resonance).max(MIN_DAMPING);
    }

    /// The damping R times `factor` (after [`OtaSvf::set_resonance`]; 1 changes nothing): the
    /// plugin's Vintage, at most 2 % either way, so R is at least 0.98 · [`MIN_DAMPING`], still over
    /// 0.
    pub fn scale_damping(&mut self, factor: f64) {
        self.r *= factor;
    }

    /// The OTAs' linear range H (positive; small signals are not affected).
    pub fn set_headroom(&mut self, headroom: f64) {
        self.headroom = headroom.max(1e-3);
    }

    /// The OTAs' asymmetry β, 0 (none: exactly the filter without it) to under 1: see the module docs.
    pub fn set_asymmetry(&mut self, asymmetry: f64) {
        self.asymmetry = asymmetry;
    }

    /// Another limit on the Newton steps than [`MAX_ITERATIONS`].
    pub fn set_max_iterations(&mut self, steps: usize) {
        self.max_iterations = steps;
    }

    /// A new type: the output fades over 20 ms (as the clean model).
    pub fn set_type(&mut self, filter_type: FilterType) {
        if filter_type != self.filter_type {
            self.fade.start(self.filter_type);
            self.filter_type = filter_type;
        }
    }

    pub fn states(&self) -> [f64; 2] {
        self.s
    }

    /// Take over the integrator states of another filter (a change of model).
    pub fn set_states(&mut self, s: [f64; 2]) {
        self.s = s;
        self.last_hp = 0.0;
        self.last_bp = s[0];
    }

    /// One sample: the output of the type set.
    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let [hp, bp, lp] = self.taps(x);
        let taps = self.filter_type.taps();
        if self.fade.at < 1.0 {
            self.fade.output(taps, [hp, bp, lp])
        } else {
            match self.filter_type {
                FilterType::Bandpass => bp,
                FilterType::Highpass => hp,
                FilterType::Notch => hp + lp,
                FilterType::Lowpass => lp,
            }
        }
    }

    /// One sample, all three outputs: [high-pass, band-pass, low-pass]. The type and its fade
    /// are not used.
    #[inline]
    pub fn taps(&mut self, x: f64) -> [f64; 3] {
        let (g, r, headroom, beta) = (self.g, self.r, self.headroom, self.asymmetry);
        let [s1, s2] = self.s;
        // F(bp) and F'(bp), and what they are made of.
        // The OTA: H·t/(1 + β·t) with t = tanh(v/H), and its slope.
        let ota = |v: f64| {
            let t = (v / headroom).tanh();
            let skew = 1.0 + beta * t;
            (headroom * t / skew, (1.0 - t * t) / (skew * skew))
        };
        let solve = |bp: f64| {
            let (tb, db) = ota(bp);
            let lp = g * tb + s2;
            let hp = x - 2.0 * r * bp - lp;
            let (th, dh) = ota(hp);
            let f = bp - g * th - s1;
            let df = 1.0 + g * dh * (2.0 * r + g * db);
            (f, df)
        };
        // The first guess: the equation with each tanh replaced by its tangent at the last
        // sample's operating point (tanh v ≈ a + k·v), which is linear and solved exactly.
        let tangent = |v: f64| {
            let (t, k) = ota(v);
            (t - k * v, k)
        };
        let (a_h, k_h) = tangent(self.last_hp);
        let (a_b, k_b) = tangent(self.last_bp);
        let guess =
            (g * a_h + g * k_h * (x - g * a_b - s2) + s1) / (1.0 + g * k_h * (2.0 * r + g * k_b));
        // The root is in [s1 − g·H/(1 − β), s1 + g·H/(1 + β)] (what an OTA can give); Newton from the guess, inside
        // that bracket. (A hair wider: when tanh saturates to exactly 1.0 the root is on the
        // edge, and a Newton step onto it may land an ulp outside.)
        let reach = g * headroom;
        let (down, up) = (reach / (1.0 - beta), reach / (1.0 + beta));
        let margin = 1e-9 * (down + s1.abs());
        let (mut low, mut high) = (s1 - down - margin, s1 + up + margin);
        let mut bp = guess.clamp(low, high);
        let mut iterations = 0;
        while iterations < self.max_iterations {
            iterations += 1;
            let (f, df) = solve(bp);
            if f == 0.0 {
                break;
            }
            if f > 0.0 {
                high = bp;
            } else {
                low = bp;
            }
            let mut next = bp - f / df;
            // A Newton step out of the bracket: bisect instead. (Inclusive: a converged step can
            // land on the bracket's edge, which is then the root.)
            if !(next >= low && next <= high) {
                next = 0.5 * (low + high);
            }
            let step = (next - bp).abs();
            bp = next;
            if step < TOLERANCE * (1.0 + bp.abs()) {
                break;
            }
        }
        let lp = g * ota(bp).0 + s2;
        let hp = x - 2.0 * r * bp - lp;
        self.iterations = iterations;
        self.residual = (bp - g * ota(hp).0 - s1).abs();
        self.last_hp = hp;
        self.last_bp = bp;
        // The trapezoidal integrators' new states.
        let mut s = [2.0 * bp - s1, 2.0 * lp - s2];
        if s[0].abs() + s[1].abs() < DENORMAL {
            s = [0.0; 2];
            self.last_hp = 0.0;
            self.last_bp = 0.0;
        }
        self.s = s;
        [hp, bp, lp]
    }
}

#[cfg(test)]
mod tests;
