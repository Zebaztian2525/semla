//! The filter's linear (low-level) frequency response in theory, for the curve in the window and
//! for `measure`: what the filter does to a small signal, before any saturation.
//!
//! Both models are, for small signals, the analog state-variable filter through the bilinear
//! transform, prewarped at the cutoff: H(s) at s = jΩ, Ω = tan(π·f/fs) / tan(π·fc/fs), with fs the
//! rate the filter runs at (the oversampled one) and
//!
//! - low-pass 1 / (s² + 2Rs + 1), band-pass s / (…), high-pass s² / (…);
//! - the output Mode's `a·LP + b·HP` ([`mode_weights`]), or with BP on the band-pass;
//! - times Low Cut's high-pass ([`crate::low_cut`]), unless it is open: s² / (s² + √2·s + 1) at its own
//!   corner;
//! - times Tone's low-pass ([`crate::tone`]), unless it is open: 1 / (s² + √2·s + 1) at its own corner, or
//!   at 24 dB the square of it with the corner [`tone::TWO_STAGES`] times higher; or with its Ladder
//!   ([`crate::ladder`]) (1 + c·k) / ((1 + s)⁴ + k), k the feedback of Tone Res and c Bass Comp;
//! - R = 1 − resonance, held at each model's least damping (Clean 0.02, OTA 0.005).
//!
//! With Mix under 1 the dry signal is added, `(1 − Mix) + Mix·H`: it is delayed as the wet one, so
//! what is left between the two is the filter's own phase. Noise is not in it.
//!
//! The half-band filters of the oversampling are flat to 20 kHz (±0.0001 dB), so they are left
//! out. Drive, Output and the protection are not in it: Drive is taken off again after the
//! filter, and at low levels nothing saturates.

use crate::engine::{Model, CLEAN_MIN_DAMPING};
use crate::filter::{mode_weights, MAX_CUTOFF_RATIO};
use crate::low_cut;
use crate::ota;
use crate::tone::{self, Slope, ToneModel};
use rustfft::num_complex::Complex;
use std::f64::consts::PI;

/// What the curve depends on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Curve {
    pub model: Model,
    pub cutoff: f64,
    /// The knob's, 0–1.
    pub resonance: f64,
    pub mode: f64,
    pub bp: bool,
    /// The Mix knob, 0 (dry) to 1 (the filter alone).
    pub mix: f64,
    /// Low Cut in Hz ([`low_cut::OPEN`]: none).
    pub low_cut: f64,
    /// Tone in Hz ([`tone::OPEN`]: none), and how steep.
    pub tone: f64,
    pub slope: Slope,
    /// Tone's model, and its Ladder's Tone Res and Bass Comp, 0–1.
    pub tone_model: ToneModel,
    pub tone_res: f64,
    pub bass_comp: f64,
    /// The rate the filter runs at: the sample rate times the oversampling.
    pub rate: f64,
}

impl Curve {
    /// The damping R the model uses at this resonance.
    pub fn damping(&self) -> f64 {
        let r = 1.0 - self.resonance.clamp(0.0, 1.0);
        match self.model {
            Model::Clean => r.max(CLEAN_MIN_DAMPING),
            Model::Ota => r.max(ota::MIN_DAMPING),
        }
    }

    /// The response at `hz` (below half the rate), as a complex gain.
    pub fn at(&self, hz: f64) -> Complex<f64> {
        let fc = self.cutoff.min(self.rate * MAX_CUTOFF_RATIO);
        let w = (PI * hz / self.rate).tan() / (PI * fc / self.rate).tan();
        let s = Complex::new(0.0, w);
        let denominator = s * s + 2.0 * self.damping() * s + 1.0;
        let numerator = if self.bp {
            s
        } else {
            let (a, b) = mode_weights(self.mode);
            Complex::new(a, 0.0) + b * s * s
        };
        let wet = numerator / denominator * self.low_cut_at(hz) * self.tone_at(hz);
        (1.0 - self.mix) + self.mix * wet
    }

    /// Low Cut's part of it.
    fn low_cut_at(&self, hz: f64) -> Complex<f64> {
        if self.low_cut <= low_cut::OPEN {
            return Complex::new(1.0, 0.0);
        }
        let w = (PI * hz / self.rate).tan() / tone::corner(self.low_cut, self.rate, 1.0);
        let s = Complex::new(0.0, w);
        s * s / (s * s + 2.0 * tone::DAMPING * s + 1.0)
    }

    /// Tone's part of it.
    fn tone_at(&self, hz: f64) -> Complex<f64> {
        if self.tone >= tone::OPEN {
            return Complex::new(1.0, 0.0);
        }
        let stage = |higher: f64| {
            let w = (PI * hz / self.rate).tan() / tone::corner(self.tone, self.rate, higher);
            let s = Complex::new(0.0, w);
            (s * s + 2.0 * tone::DAMPING * s + 1.0).inv()
        };
        if self.tone_model == ToneModel::Ladder {
            let w = (PI * hz / self.rate).tan() / tone::corner(self.tone, self.rate, 1.0);
            let k = tone::feedback(self.tone_res);
            return (1.0 + self.bass_comp * k) / (Complex::new(1.0, w).powu(4) + k);
        }
        match self.slope {
            Slope::Db12 => stage(1.0),
            Slope::Db24 => stage(tone::TWO_STAGES).powu(2),
        }
    }

    /// The response at `hz` in dB (−∞ where it is 0: the notch's bottom).
    pub fn db_at(&self, hz: f64) -> f64 {
        20.0 * self.at(hz).norm().log10()
    }
}

#[cfg(test)]
mod tests;
