//! The drift's range, speed and channels, the tolerances, and the seed. `cargo test vintage --
//! --nocapture` prints the measurements.

use super::*;
use crate::analysis::Spectrum;

const FS: f64 = 1000.0;

/// `minutes` of both channels' drift in octaves at `amount`, at [`FS`] frames a second.
fn drift(seed: u32, amount: f64, minutes: usize) -> [Vec<f64>; 2] {
    let mut vintage = Vintage::new(FS, amount, seed);
    let mut out = [vec![], vec![]];
    for _ in 0..minutes * 60 * FS as usize {
        vintage.advance();
        for (ch, out) in out.iter_mut().enumerate() {
            let octaves = vintage.offsets()[ch].octaves;
            // Without the fixed part.
            let fixed = (1.0 + amount * CUTOFF_TOLERANCE * tolerances(seed)[ch].cutoff).log2();
            out.push(octaves - fixed);
        }
    }
    out
}

fn extreme(x: &[f64]) -> f64 {
    x.iter().fold(0.0, |m, x| m.max(x.abs()))
}

fn rms(x: &[f64]) -> f64 {
    crate::analysis::rms(x)
}

/// Over ten minutes: never more than ±0.1 octaves at 100 %, and in proportion to the knob.
#[test]
fn the_drift_stays_in_its_range_and_scales_with_the_knob() {
    let (mut largest, mut all) = (0.0_f64, vec![]);
    for seed in 1..=20 {
        for channel in drift(seed, 1.0, 10) {
            largest = largest.max(extreme(&channel));
            all.push(rms(&channel));
        }
    }
    let typical = rms(&all);
    eprintln!("20 units, 10 minutes: at most ±{largest:.4} octaves, {typical:.4} RMS");
    assert!(largest <= DRIFT_OCTAVES, "{largest}");
    assert!(typical > 0.2 * DRIFT_OCTAVES, "it moves: {typical}");
    let full = drift(3, 1.0, 10);
    for amount in [0.1, 0.5, 0.75] {
        let part = drift(3, amount, 10);
        for ch in 0..2 {
            let off = full[ch]
                .iter()
                .zip(&part[ch])
                .fold(0.0_f64, |m, (full, part)| {
                    m.max((part - amount * full).abs())
                });
            assert!(off < 1e-12, "{amount}: {off}");
        }
    }
    assert!(drift(3, 0.0, 1).iter().flatten().all(|&x| x == 0.0));
    // The limit is the spline's, not luck: the layers' parts and the channels' add up to 1.
    assert!((DRIFT_LAYERS.iter().map(|(_, part)| part).sum::<f64>() - 1.0).abs() < 1e-12);
}

/// Nearly all of the movement is slower than 0.5 Hz, and next to nothing faster than 2 Hz (where a
/// vibrato would be).
#[test]
fn the_drift_is_slow() {
    let mut energy = [0.0; 3];
    for seed in 1..=10 {
        let [left, _] = drift(seed, 1.0, 10);
        let mean = left.iter().sum::<f64>() / left.len() as f64;
        let n = left.len();
        // (A Hann window: the ends don't meet, and that jump is not the drift's.)
        let windowed: Vec<f64> = left
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let w = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / n as f64).cos();
                w * (x - mean)
            })
            .collect();
        let spectrum = Spectrum::of(&windowed, FS);
        let step = FS / n as f64;
        for bin in 1..n / 2 {
            let hz = bin as f64 * step;
            let e = spectrum.amplitude_at(hz).powi(2);
            energy[0] += e;
            if hz > 0.5 {
                energy[1] += e;
            }
            if hz > 2.0 {
                energy[2] += e;
            }
        }
    }
    let (over_half, over_two) = (energy[1] / energy[0], energy[2] / energy[0]);
    eprintln!("The drift's energy over 0.5 Hz: {over_half:.2e} of it, over 2 Hz: {over_two:.2e}");
    assert!(over_half < 0.001, "{over_half}");
    assert!(over_two < 1e-6, "{over_two}");
}

/// No jumps, not in its speed either.
#[test]
fn the_drift_is_smooth() {
    let [left, _] = drift(9, 1.0, 5);
    let speed: Vec<f64> = left.windows(2).map(|w| (w[1] - w[0]) * FS).collect();
    let turn: Vec<f64> = speed.windows(2).map(|w| (w[1] - w[0]) * FS).collect();
    eprintln!(
        "At most {:.3} octaves a second, and {:.3} a second²",
        extreme(&speed),
        extreme(&turn)
    );
    assert!(extreme(&speed) < 0.05 && extreme(&turn) < 0.1);
}

/// The channels drift together for the most part, and not entirely.
#[test]
fn left_and_right_drift_partly_together() {
    let (mut product, mut squares) = (0.0, [0.0; 2]);
    for seed in 1..=40 {
        let [left, right] = drift(seed, 1.0, 10);
        for (l, r) in left.iter().zip(&right) {
            product += l * r;
            squares[0] += l * l;
            squares[1] += r * r;
        }
    }
    let correlation = product / (squares[0] * squares[1]).sqrt();
    let want = SHARED * SHARED / (SHARED * SHARED + (1.0 - SHARED) * (1.0 - SHARED));
    eprintln!("Left and right: a correlation of {correlation:.3} ({want:.3} in theory)");
    assert!((correlation - want).abs() < 0.05);
}

/// The tolerances are spread evenly over their ranges, each by itself, and fixed.
#[test]
fn the_tolerances_are_spread_evenly_and_fixed() {
    let units = 20_000;
    let mut counts = [[0; 10]; 6];
    let mut product = 0.0;
    for seed in 0..units {
        let [l, r] = tolerances(seed);
        let all = [
            l.cutoff,
            l.damping,
            l.character,
            r.cutoff,
            r.damping,
            r.character,
        ];
        for (count, x) in counts.iter_mut().zip(all) {
            assert!((-1.0..1.0).contains(&x));
            count[((x + 1.0) * 5.0) as usize] += 1;
        }
        product += l.cutoff * r.cutoff;
    }
    for count in counts.iter().flatten() {
        assert!(
            (*count as f64 / (units as f64 / 10.0) - 1.0).abs() < 0.1,
            "{counts:?}"
        );
    }
    assert!(
        (product / units as f64).abs() < 0.01,
        "left and right by themselves"
    );
    // Fixed: the factors are the same a minute later, and what the constants say.
    let mut vintage = Vintage::new(FS, 1.0, 12);
    let before = *vintage.offsets();
    for _ in 0..60_000 {
        assert!(!vintage.advance());
    }
    for (ch, unit) in tolerances(12).iter().enumerate() {
        let now = vintage.offsets()[ch];
        assert_eq!(
            (now.damping, now.character),
            (before[ch].damping, before[ch].character)
        );
        assert_eq!(now.damping, 1.0 + DAMPING_TOLERANCE * unit.damping);
        assert_eq!(now.character, 1.0 + CHARACTER_TOLERANCE * unit.character);
    }
}

/// The drift is the same at another sample rate, and after a reset; another seed gives another.
#[test]
fn the_drift_is_the_seeds() {
    let at = |fs: f64, seed: u32, seconds: f64| {
        let mut vintage = Vintage::new(fs, 1.0, seed);
        for _ in 0..(seconds * fs) as usize + 1 {
            vintage.advance();
        }
        vintage.offsets().map(|o| o.octaves)
    };
    let (a, b) = (at(1000.0, 5, 33.0), at(8000.0, 5, 33.0));
    for ch in 0..2 {
        assert!((a[ch] - b[ch]).abs() < 1e-12);
    }
    assert_ne!(a, at(1000.0, 6, 33.0));
    let mut vintage = Vintage::new(FS, 1.0, 5);
    let mut play = || -> Vec<[Offsets; 2]> {
        vintage.reset();
        (0..30_000)
            .map(|_| {
                vintage.advance();
                *vintage.offsets()
            })
            .collect()
    };
    assert!(play() == play());
}

/// The knob and a new unit glide over 20 ms, also when another comes in the middle of it, and at 0
/// there is exactly nothing.
#[test]
fn the_knob_and_a_new_unit_glide() {
    let fs = 48_000.0;
    let mut vintage = Vintage::new(fs, 1.0, 1);
    let mut last = *vintage.offsets();
    let mut largest = 0.0_f64;
    let mut seed = 1;
    for i in 0..48_000 {
        if i % 1500 == 0 || i % 1500 == 400 {
            seed += 1;
            vintage.set(if i % 4500 == 0 { 0.0 } else { 1.0 }, seed);
        }
        vintage.advance();
        let now = *vintage.offsets();
        for ch in 0..2 {
            largest = largest.max((now[ch].octaves - last[ch].octaves).abs());
        }
        last = now;
    }
    eprintln!("At most {largest:.2e} octaves a sample");
    // (All of the range, ±0.14 octaves, twice over, in 960 steps.)
    assert!(largest < 2.0 * 0.3 / 960.0, "{largest}");
    vintage.set(0.0, 7);
    for _ in 0..960 {
        vintage.advance();
    }
    assert_eq!(*vintage.offsets(), [Offsets::NONE; 2]);
    assert_eq!(vintage.octaves(), 0.0);
}
