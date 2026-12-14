//! What the window shows under the oscilloscope, from the scope's samples: where the trace
//! starts (a rising zero crossing, so the waveform stands still), the input's fundamental
//! (the normalized autocorrelation, by FFT) and RMS levels. On the window's thread, never the audio thread.

use rustfft::{num_complex::Complex, FftPlanner};

/// Below this RMS level (dB) a signal counts as silence: no pitch, and "–".
pub const SILENCE_DB: f32 = -90.0;
/// The fundamentals the meter looks for, in Hz.
pub const MIN_PITCH: f32 = 20.0;
pub const MAX_PITCH: f32 = 4000.0;
/// How alike a period must be to the next (normalized autocorrelation) to count as a pitch.
const PERIODIC: f64 = 0.5;

/// Where to start showing `show` samples of `signal` so the waveform stands still: the latest
/// rising zero crossing that leaves `show` samples after it (and that came from below −`hold`,
/// so noise around zero doesn't trigger). The latest `show` samples if there is none.
pub fn trigger(signal: &[f32], show: usize, hold: f32) -> usize {
    let Some(last_start) = signal.len().checked_sub(show) else {
        return 0;
    };
    // Back from the latest possible start: a crossing, with the signal under −hold before it.
    let mut start = last_start;
    while start > 1 {
        if signal[start - 1] < 0.0 && signal[start] >= 0.0 {
            let came_from_below = signal[..start].iter().rev().take(show).any(|&x| x < -hold);
            if came_from_below {
                return start;
            }
        }
        start -= 1;
    }
    last_start
}

/// The signal's level, dB (−∞ for silence).
pub fn rms_db(signal: &[f32]) -> f32 {
    if signal.is_empty() {
        return f32::NEG_INFINITY;
    }
    let mean_square =
        signal.iter().map(|&x| (x as f64) * (x as f64)).sum::<f64>() / signal.len() as f64;
    (10.0 * mean_square.log10()) as f32
}

/// The fundamental of `signal` in Hz, if it has one between [`MIN_PITCH`] and [`MAX_PITCH`]:
/// the first strong peak of its normalized square difference function (McLeod and Wyvill, "A
/// smarter way to find pitch", 2005: the autocorrelation, computed with an FFT, over the energy of
/// the overlapping parts), refined between samples by a parabola. None for silence and for noise.
pub fn fundamental(signal: &[f32], sample_rate: f32) -> Option<f32> {
    if rms_db(signal) < SILENCE_DB {
        return None;
    }
    let n = signal.len();
    let shortest = ((sample_rate / MAX_PITCH).floor() as usize).max(1);
    let longest = ((sample_rate / MIN_PITCH).ceil() as usize).min(n / 2);
    if longest <= shortest + 2 {
        return None;
    }
    let mean = signal.iter().map(|&x| x as f64).sum::<f64>() / n as f64;
    let x: Vec<f64> = signal.iter().map(|&v| v as f64 - mean).collect();
    // Autocorrelation by FFT: zero-padded to twice the length, so it doesn't wrap.
    let size = (2 * n).next_power_of_two();
    let mut bins: Vec<Complex<f64>> = x
        .iter()
        .map(|&v| Complex::new(v, 0.0))
        .chain(std::iter::repeat(Complex::new(0.0, 0.0)))
        .take(size)
        .collect();
    let mut planner = FftPlanner::new();
    planner.plan_fft_forward(size).process(&mut bins);
    for bin in bins.iter_mut() {
        *bin = Complex::new(bin.norm_sqr(), 0.0);
    }
    planner.plan_fft_inverse(size).process(&mut bins);
    // The energy of x[0..n−τ] and of x[τ..n], from running sums of squares.
    let mut squares = vec![0.0; n + 1];
    for (i, v) in x.iter().enumerate() {
        squares[i + 1] = squares[i] + v * v;
    }
    let nsdf = |lag: usize| {
        let energy = squares[n - lag] + (squares[n] - squares[lag]);
        if energy <= 0.0 {
            0.0
        } else {
            2.0 * bins[lag].re / size as f64 / energy
        }
    };
    let r: Vec<f64> = (0..=longest + 1).map(nsdf).collect();
    // The peaks, the best one, then the first peak nearly as good (so an octave below doesn't
    // win).
    let peaks: Vec<usize> = (shortest..=longest)
        .filter(|&lag| r[lag] > r[lag - 1] && r[lag] >= r[lag + 1])
        .collect();
    let best = peaks.iter().map(|&lag| r[lag]).fold(f64::MIN, f64::max);
    if best < PERIODIC {
        return None;
    }
    let lag = *peaks.iter().find(|&&lag| r[lag] >= 0.9 * best)?;
    // A parabola through the peak and its neighbours.
    let (a, b, c) = (r[lag - 1], r[lag], r[lag + 1]);
    let shift = 0.5 * (a - c) / (a - 2.0 * b + c);
    let period = lag as f64 + if shift.is_finite() { shift } else { 0.0 };
    Some((sample_rate as f64 / period) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FS: f32 = 48_000.0;

    fn sine(hz: f32, n: usize, amplitude: f32) -> Vec<f32> {
        (0..n)
            .map(|i| amplitude * (std::f32::consts::TAU * hz * i as f32 / FS).sin())
            .collect()
    }

    fn saw(hz: f32, n: usize) -> Vec<f32> {
        (0..n).map(|i| ((i as f32 * hz / FS) % 1.0) - 0.5).collect()
    }

    #[test]
    fn the_fundamental_of_sines_and_saws_within_a_tenth_of_a_percent() {
        for hz in [27.5, 55.0, 110.0, 261.63, 440.0, 1000.0, 3000.0] {
            for (what, signal) in [("sine", sine(hz, 8192, 0.3)), ("saw", saw(hz, 8192))] {
                let found = fundamental(&signal, FS).unwrap_or_else(|| panic!("{what} {hz}"));
                assert!(
                    (found / hz - 1.0).abs() < 0.001,
                    "{what} {hz} Hz: found {found}"
                );
            }
        }
    }

    #[test]
    fn silence_and_noise_have_no_fundamental() {
        assert_eq!(fundamental(&[0.0; 8192], FS), None);
        assert_eq!(fundamental(&sine(440.0, 8192, 1e-6), FS), None);
        let mut seed = 1u32;
        let noise: Vec<f32> = (0..8192)
            .map(|_| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5
            })
            .collect();
        assert_eq!(fundamental(&noise, FS), None);
    }

    #[test]
    fn rms_of_a_full_scale_sine_is_minus_3_db() {
        assert!((rms_db(&sine(1000.0, 48_000, 1.0)) + 3.0103).abs() < 0.01);
        assert_eq!(rms_db(&[0.0; 10]), f32::NEG_INFINITY);
    }

    #[test]
    fn the_trace_starts_on_a_rising_zero_crossing() {
        let signal = sine(110.0, 4000, 0.5);
        let show = 960;
        let start = trigger(&signal, show, 0.01);
        assert!(start + show <= signal.len());
        assert!(signal[start - 1] < 0.0 && signal[start] >= 0.0);
        // The latest one: less than a period before the latest possible start.
        assert!(signal.len() - show - start < (FS / 110.0) as usize + 1);
        // Silence: the latest samples.
        assert_eq!(trigger(&[0.0; 4000], show, 0.01), 4000 - show);
        assert_eq!(trigger(&[0.0; 100], show, 0.01), 0);
    }
}
