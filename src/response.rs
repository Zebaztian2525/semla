//! The filter's linear (low-level) frequency response in theory, for the curve in the window and
//! for `measure`: what the filter does to a small signal, before any saturation.
//!
//! Both models are, for small signals, the analog state-variable filter through the bilinear
//! transform, prewarped at the cutoff: H(s) at s = jΩ, Ω = tan(π·f/fs) / tan(π·fc/fs), with fs the
//! rate the filter runs at (the oversampled one) and
//!
//! - low-pass 1 / (s² + 2Rs + 1), band-pass s / (…), high-pass s² / (…);
//! - the output Mode's `a·LP + b·HP` ([`mode_weights`]), or with BP on the band-pass;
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
use crate::ota;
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
        (1.0 - self.mix) + self.mix * (numerator / denominator)
    }

    /// The response at `hz` in dB (−∞ where it is 0: the notch's bottom).
    pub fn db_at(&self, hz: f64) -> f64 {
        20.0 * self.at(hz).norm().log10()
    }
}

#[cfg(test)]
mod tests;
