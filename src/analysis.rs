//! Measuring the filter: its impulse response, the response at a frequency read off an FFT of
//! it, and what the theory says (the analog state-variable filter through the bilinear transform
//! with the cutoff prewarped, which the TPT filter is exactly, for small signals). Used by the
//! filter's tests and by `cargo run --bin measure`.

use crate::filter::{FilterType, Svf};
use rustfft::{num_complex::Complex, FftPlanner};
use std::f64::consts::PI;

/// The level of the impulse: low enough that tanh on the states is linear (tanh x = x − x³/3 …:
/// at 1e-6 the error is 1e-12 of the value), so what is measured is the linear filter.
pub const SMALL_IMPULSE: f64 = 1e-6;

/// The filter's impulse response, `samples` long, scaled back up by the impulse's level.
pub fn impulse_response(
    filter_type: FilterType,
    cutoff: f64,
    resonance: f64,
    sample_rate: f64,
    samples: usize,
) -> Vec<f64> {
    let mut svf = Svf::new(sample_rate);
    svf.set_cutoff(cutoff);
    svf.set_resonance(resonance);
    svf.set_type(filter_type);
    // The type is in force from the first sample: no fade from the default.
    svf.reset();
    (0..samples)
        .map(|i| svf.process(if i == 0 { SMALL_IMPULSE } else { 0.0 }) / SMALL_IMPULSE)
        .collect()
}

/// A response measured with an FFT, one bin per `sample_rate / len` Hz.
pub struct Spectrum {
    bins: Vec<Complex<f64>>,
    hz_per_bin: f64,
}

impl Spectrum {
    pub fn of(signal: &[f64], sample_rate: f64) -> Spectrum {
        let mut bins: Vec<Complex<f64>> = signal.iter().map(|&x| Complex::new(x, 0.0)).collect();
        FftPlanner::new()
            .plan_fft_forward(bins.len())
            .process(&mut bins);
        Spectrum {
            hz_per_bin: sample_rate / signal.len() as f64,
            bins,
        }
    }

    /// The level at `hz` (the nearest bin), in dB.
    pub fn db_at(&self, hz: f64) -> f64 {
        let bin = (hz / self.hz_per_bin).round() as usize;
        db(self.bins[bin.min(self.bins.len() / 2)].norm())
    }
}

/// The filter's response at `hz`, measured: its impulse response one second long, so the FFT has
/// a bin per hertz and every whole frequency is on one.
pub fn measured_db(
    filter_type: FilterType,
    cutoff: f64,
    resonance: f64,
    sample_rate: f64,
    hz: f64,
) -> f64 {
    let response = impulse_response(
        filter_type,
        cutoff,
        resonance,
        sample_rate,
        sample_rate as usize,
    );
    Spectrum::of(&response, sample_rate).db_at(hz)
}

/// The response at `hz` in theory: the analog filter H(s) at s = jΩ with Ω = tan(π·f/fs) /
/// tan(π·fc/fs) (the bilinear transform, prewarped at the cutoff), R = 1 − resonance.
///
/// - low-pass 1 / (s² + 2Rs + 1), high-pass s² / (…), band-pass s / (…), notch (s² + 1) / (…).
pub fn theory_db(
    filter_type: FilterType,
    cutoff: f64,
    resonance: f64,
    sample_rate: f64,
    hz: f64,
) -> f64 {
    let fc = cutoff.min(sample_rate * crate::filter::MAX_CUTOFF_RATIO);
    let w = (PI * hz / sample_rate).tan() / (PI * fc / sample_rate).tan();
    let r = 1.0 - resonance;
    let s = Complex::new(0.0, w);
    let denominator = s * s + 2.0 * r * s + 1.0;
    let numerator = match filter_type {
        FilterType::Lowpass => Complex::new(1.0, 0.0),
        FilterType::Highpass => s * s,
        FilterType::Bandpass => s,
        FilterType::Notch => s * s + 1.0,
    };
    db((numerator / denominator).norm())
}

/// An amplitude in dB (−∞ for 0).
pub fn db(amplitude: f64) -> f64 {
    20.0 * amplitude.log10()
}
