//! Measuring the filter: its impulse response, the response at a frequency read off an FFT of
//! it, the distortion and the aliasing of a sine through the whole engine, and what the theory says (the analog state-variable filter through the bilinear transform
//! with the cutoff prewarped, which the TPT filter is exactly, for small signals). Used by the
//! filter's tests and by `cargo run --bin measure`.

use crate::engine::{Engine, Mix, Model, Settings};
use crate::filter::{FilterType, Svf};
use crate::low_cut::LowCut;
use crate::ota::OtaSvf;
use crate::oversampling::Factor;
use crate::response::Curve;
use crate::tone::{Tone, ToneModel, OPEN};
use rustfft::{num_complex::Complex, FftPlanner};
use std::f64::consts::PI;

/// The level of the impulse: low enough that tanh on the states is linear (tanh x = x − x³/3 …:
/// at 1e-6 the error is 1e-12 of the value), so what is measured is the linear filter.
pub const SMALL_IMPULSE: f64 = 1e-6;

/// The clean filter's impulse response, `samples` long, scaled back up by the impulse's level.
pub fn impulse_response(
    filter_type: FilterType,
    cutoff: f64,
    resonance: f64,
    sample_rate: f64,
    samples: usize,
) -> Vec<f64> {
    impulse_response_of(
        Model::Clean,
        filter_type,
        cutoff,
        resonance,
        sample_rate,
        samples,
    )
}

/// A model's impulse response (the filter alone, at the resonance given), `samples` long, scaled
/// back up by the impulse's level.
pub fn impulse_response_of(
    model: Model,
    filter_type: FilterType,
    cutoff: f64,
    resonance: f64,
    sample_rate: f64,
    samples: usize,
) -> Vec<f64> {
    let mut clean = Svf::new(sample_rate);
    let mut ota = OtaSvf::new(sample_rate);
    clean.set_cutoff(cutoff);
    clean.set_resonance(resonance);
    clean.set_type(filter_type);
    ota.set_cutoff(cutoff);
    ota.set_resonance(resonance);
    ota.set_type(filter_type);
    // The type is in force from the first sample: no fade from the default.
    clean.reset();
    ota.reset();
    (0..samples)
        .map(|i| {
            let x = if i == 0 { SMALL_IMPULSE } else { 0.0 };
            let y = match model {
                Model::Clean => clean.process(x),
                Model::Ota => ota.process(x),
            };
            y / SMALL_IMPULSE
        })
        .collect()
}

/// The small-signal impulse response the curve stands for: the model's filter alone at `rate`
/// (the rate it runs at), its three outputs mixed as the engine mixes them for Mode and BP, and
/// Low Cut and Tone after them, the input mixed in for Mix (the delays left out: they are the same for both), `samples` long, scaled back up by the impulse's level.
pub fn impulse_response_of_curve(curve: &Curve, samples: usize) -> Vec<f64> {
    let mut clean = Svf::new(curve.rate);
    let mut ota = OtaSvf::new(curve.rate);
    let resonance = 1.0 - curve.damping();
    clean.set_cutoff(curve.cutoff);
    clean.set_resonance(resonance);
    ota.set_cutoff(curve.cutoff);
    ota.set_resonance(resonance);
    let mix = Mix::new(curve.mode, if curve.bp { 1.0 } else { 0.0 });
    let settings = Settings {
        low_cut: curve.low_cut,
        tone: curve.tone,
        slope: curve.slope,
        tone_model: curve.tone_model,
        tone_res: curve.tone_res,
        bass_comp: curve.bass_comp,
        ..Settings::default()
    };
    let mut low_cut = LowCut::new(curve.rate, &settings);
    let mut tone = Tone::new(curve.rate, &settings);
    (0..samples)
        .map(|i| {
            let x = if i == 0 { SMALL_IMPULSE } else { 0.0 };
            let taps = match curve.model {
                Model::Clean => clean.taps(x),
                Model::Ota => ota.taps(x),
            };
            let mut wet = mix.apply(taps);
            if !low_cut.is_open() {
                wet = low_cut.process([wet; 2])[0];
            }
            if !tone.is_open() {
                wet = tone.process([wet; 2], 1.0)[0];
            }
            ((1.0 - curve.mix) * x + curve.mix * wet) / SMALL_IMPULSE
        })
        .collect()
}

/// How many seconds a filter needs to come to rest: half a second, but with Tone's Ladder low, which then
/// rings longer, up to four (at 200 Hz its time constant is a quarter of a second).
fn settling_seconds(tone: f64, model: ToneModel) -> f64 {
    if model == ToneModel::Ladder && tone < OPEN {
        (800.0 / tone).clamp(0.5, 4.0)
    } else {
        0.5
    }
}

/// The curve's response measured: [`impulse_response_of_curve`] one second long (up to four with Tone's Ladder), by
/// FFT, at each of `frequencies` (whole hertz), in dB.
pub fn measured_curve_db(curve: &Curve, frequencies: &[f64]) -> Vec<f64> {
    let seconds = settling_seconds(curve.tone, curve.tone_model).ceil();
    let response = impulse_response_of_curve(curve, (seconds * curve.rate) as usize);
    let spectrum = Spectrum::of(&response, curve.rate);
    frequencies.iter().map(|&hz| spectrum.db_at(hz)).collect()
}

/// Sines through the whole engine at once (each at `amplitude`, on whole hertz, after 0.5 s of
/// settling (up to 4 with Tone's Ladder), one second measured): the gain at each frequency, in dB.
pub fn sines_through_engine_db(
    settings: Settings,
    factor: Factor,
    sample_rate: f64,
    frequencies: &[f64],
    amplitude: f64,
) -> Vec<f64> {
    sines_through_db(
        Engine::new(sample_rate, factor, settings),
        sample_rate,
        frequencies,
        amplitude,
    )
}

/// [`sines_through_engine_db`] for an engine as it is (with a note held, say).
pub fn sines_through_db(
    mut engine: Engine,
    sample_rate: f64,
    frequencies: &[f64],
    amplitude: f64,
) -> Vec<f64> {
    let settings = engine.settings();
    let settle = (settling_seconds(settings.tone, settings.tone_model) * sample_rate) as usize;
    let n = sample_rate as usize;
    let output: Vec<f64> = (0..settle + n)
        .map(|i| {
            let t = i as f64 / sample_rate;
            let x: f64 = frequencies
                .iter()
                .map(|hz| amplitude * (2.0 * PI * hz * t).sin())
                .sum();
            engine.process(x, x).0
        })
        .skip(settle)
        .collect();
    let spectrum = Spectrum::of(&output, sample_rate);
    let scale = 2.0 / n as f64 / amplitude;
    frequencies
        .iter()
        .map(|&hz| db(spectrum.amplitude_at(hz) * scale))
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
        db(self.amplitude_at(hz))
    }

    /// The magnitude of the bin nearest `hz`.
    pub fn amplitude_at(&self, hz: f64) -> f64 {
        let bin = (hz / self.hz_per_bin).round() as usize;
        self.bins[bin.min(self.bins.len() / 2)].norm()
    }
}

/// The clean filter's response at `hz`, measured: its impulse response one second long, so the
/// FFT has a bin per hertz and every whole frequency is on one.
pub fn measured_db(
    filter_type: FilterType,
    cutoff: f64,
    resonance: f64,
    sample_rate: f64,
    hz: f64,
) -> f64 {
    measured_db_of(
        Model::Clean,
        filter_type,
        cutoff,
        resonance,
        sample_rate,
        hz,
    )
}

/// A model's small-signal response at `hz`, measured as [`measured_db`].
pub fn measured_db_of(
    model: Model,
    filter_type: FilterType,
    cutoff: f64,
    resonance: f64,
    sample_rate: f64,
    hz: f64,
) -> f64 {
    let response = impulse_response_of(
        model,
        filter_type,
        cutoff,
        resonance,
        sample_rate,
        sample_rate as usize,
    );
    Spectrum::of(&response, sample_rate).db_at(hz)
}

/// A sine through the whole engine (Drive, oversampling, the filter, Output, the protection):
/// its output after 0.5 s of settling (up to 4 with Tone's Ladder), one second long (`sample_rate` samples), so a sine on a
/// whole number of hertz is a whole number of periods and every bin is one hertz.
pub fn sine_through_engine(
    settings: Settings,
    factor: Factor,
    sample_rate: f64,
    hz: f64,
    amplitude: f64,
) -> Vec<f64> {
    let mut engine = Engine::new(sample_rate, factor, settings);
    let settle = (settling_seconds(settings.tone, settings.tone_model) * sample_rate) as usize;
    let n = sample_rate as usize;
    (0..settle + n)
        .map(|i| {
            let x = amplitude * (2.0 * PI * hz * i as f64 / sample_rate).sin();
            engine.process(x, x).0
        })
        .skip(settle)
        .collect()
}

/// The harmonics of a sine at `hz` (a whole number of hertz) in the output of
/// [`sine_through_engine`]: the amplitude of each, from the fundamental up to the Nyquist
/// frequency.
pub fn harmonics(output: &[f64], sample_rate: f64, hz: f64) -> Vec<f64> {
    let spectrum = Spectrum::of(output, sample_rate);
    let scale = 2.0 / output.len() as f64;
    (1..)
        .map(|k| k as f64 * hz)
        .take_while(|&f| f < sample_rate / 2.0)
        .map(|f| spectrum.amplitude_at(f) * scale)
        .collect()
}

/// Total harmonic distortion of a sine through the engine: the harmonics' RMS over the
/// fundamental, as a part (0.01 = 1 %).
pub fn thd(settings: Settings, factor: Factor, sample_rate: f64, hz: f64, amplitude: f64) -> f64 {
    let output = sine_through_engine(settings, factor, sample_rate, hz, amplitude);
    let h = harmonics(&output, sample_rate, hz);
    h[1..].iter().map(|a| a * a).sum::<f64>().sqrt() / h[0]
}

/// Aliasing of a sine through the engine: the energy on every frequency that is not a harmonic
/// of it (nor DC), relative to the fundamental's, in dB. What a nonlinearity makes above the
/// Nyquist frequency folds back onto such frequencies.
pub fn aliasing_db(
    settings: Settings,
    factor: Factor,
    sample_rate: f64,
    hz: f64,
    amplitude: f64,
) -> f64 {
    let output = sine_through_engine(settings, factor, sample_rate, hz, amplitude);
    let spectrum = Spectrum::of(&output, sample_rate);
    let bins = output.len() / 2;
    let (mut fundamental, mut other) = (0.0, 0.0);
    for bin in 1..bins {
        let f = bin as f64 * spectrum.hz_per_bin;
        let power = spectrum.bins[bin].norm_sqr();
        // Within a bin of a harmonic: the harmonic's.
        let nearest = (f / hz).round();
        if nearest >= 1.0 && (f - nearest * hz).abs() <= 1.5 * spectrum.hz_per_bin {
            if nearest == 1.0 {
                fundamental += power;
            }
        } else {
            other += power;
        }
    }
    10.0 * (other / fundamental).log10()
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

/// The RMS of a signal.
pub fn rms(signal: &[f64]) -> f64 {
    (signal.iter().map(|x| x * x).sum::<f64>() / signal.len() as f64).sqrt()
}

/// An amplitude in dB (−∞ for 0).
pub fn db(amplitude: f64) -> f64 {
    20.0 * amplitude.log10()
}
