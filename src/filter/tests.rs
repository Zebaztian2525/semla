//! The filter's tests: against the npm package it is ported from, against theory, and for
//! stability. `cargo test filter`.

use super::*;
use crate::analysis::{measured_db, theory_db};
use std::path::Path;

const FS: f64 = 48_000.0;

// --- 1. The port against the package ---------------------------------------------------------

/// Raw little-endian 32-bit floats.
fn read_f32(path: &Path) -> Vec<f32> {
    std::fs::read(path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&b| f32::from_le_bytes(b))
        .collect()
}

/// Every case in tests/reference/cases.json (made by tools/make_reference.mjs from the package)
/// through the port, sample by sample: within 1e-5 of the package's output.
#[test]
fn the_port_matches_the_package() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/reference");
    let Ok(manifest) = std::fs::read_to_string(dir.join("cases.json")) else {
        eprintln!("No tests/reference (made with node, see tools/make_reference.mjs): skipped.");
        return;
    };
    let manifest: serde_json::Value = serde_json::from_str(&manifest).unwrap();
    let sample_rate = manifest["sampleRate"].as_f64().unwrap();
    let cases = manifest["cases"].as_array().unwrap();
    assert!(cases.len() >= 10);
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let input = read_f32(&dir.join(format!("{}.f32", case["input"].as_str().unwrap())));
        let expected = read_f32(&dir.join(format!("{name}.f32")));
        let mut svf = Svf::new(sample_rate);
        svf.set_cutoff(case["fc"].as_f64().unwrap());
        svf.set_resonance(case["resonance"].as_f64().unwrap());
        svf.set_type(FilterType::from_key(case["type"].as_str().unwrap()).unwrap());
        svf.reset();
        let switches: Vec<(usize, FilterType)> = case["switches"]
            .as_array()
            .map(|list| {
                list.iter()
                    .map(|s| {
                        let at = s[0].as_u64().unwrap() as usize;
                        (at, FilterType::from_key(s[1].as_str().unwrap()).unwrap())
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut worst = (0.0_f32, 0);
        for (i, (&x, &want)) in input.iter().zip(&expected).enumerate() {
            if let Some(&(_, filter_type)) = switches.iter().find(|(at, _)| *at == i) {
                svf.set_type(filter_type);
            }
            let got = svf.process(x as f64) as f32;
            let difference = (got - want).abs();
            if difference > worst.0 {
                worst = (difference, i);
            }
        }
        assert!(
            worst.0 <= 1e-5,
            "{name}: sample {} is {} off",
            worst.1,
            worst.0
        );
        eprintln!("{name}: at most {:.1e} off", worst.0);
    }
}

// --- 2. Against theory ---------------------------------------------------------------------------

/// Low-pass, high-pass and band-pass at the cutoff: 1 / (2R), within 0.1 dB; the notch deep.
#[test]
fn at_the_cutoff_the_gain_is_one_over_2r_and_the_notch_is_deep() {
    for resonance in [0.0, 0.3, 0.5, 0.8, 0.95, 0.98] {
        let expected = crate::analysis::db(1.0 / (2.0 * (1.0 - resonance)));
        for filter_type in [
            FilterType::Lowpass,
            FilterType::Highpass,
            FilterType::Bandpass,
        ] {
            let measured = measured_db(filter_type, 1000.0, resonance, FS, 1000.0);
            assert!(
                (measured - expected).abs() <= 0.1,
                "{filter_type:?} r {resonance}: {measured:.3} dB, expected {expected:.3}"
            );
        }
        let notch = measured_db(FilterType::Notch, 1000.0, resonance, FS, 1000.0);
        assert!(notch < -80.0, "notch r {resonance}: {notch:.1} dB");
    }
}

/// Low-pass 12 dB per octave above the cutoff, high-pass 12 dB per octave below it (away from
/// the cutoff, and far from Nyquist, where the bilinear transform bends the curve).
#[test]
fn the_slopes_are_12_db_per_octave() {
    let octave = |filter_type, hz: f64, up: bool| {
        let other = if up { hz * 2.0 } else { hz / 2.0 };
        measured_db(filter_type, 250.0, 0.0, FS, hz)
            - measured_db(filter_type, 250.0, 0.0, FS, other)
    };
    let slope = octave(FilterType::Lowpass, 2000.0, true);
    assert!((slope - 12.0).abs() < 0.5, "low-pass: {slope:.2} dB/octave");
    let slope = octave(FilterType::Highpass, 30.0, false);
    assert!(
        (slope - 12.0).abs() < 0.5,
        "high-pass: {slope:.2} dB/octave"
    );
}

/// The whole response of every type, measured, against theory (within 0.1 dB, except within the
/// notch, where theory is −∞).
#[test]
fn every_type_follows_theory() {
    let frequencies = [
        20.0, 50.0, 100.0, 300.0, 700.0, 1000.0, 1500.0, 3000.0, 7000.0, 12000.0, 20000.0,
    ];
    for filter_type in FilterType::ALL {
        for resonance in [0.0, 0.8] {
            for cutoff in [200.0_f64, 1000.0, 5000.0] {
                for hz in frequencies {
                    if filter_type == FilterType::Notch && (hz / cutoff - 1.0).abs() < 0.05 {
                        continue;
                    }
                    let measured = measured_db(filter_type, cutoff, resonance, FS, hz);
                    let theory = theory_db(filter_type, cutoff, resonance, FS, hz);
                    assert!(
                        (measured - theory).abs() <= 0.1 || (theory < -100.0 && measured < -100.0),
                        "{filter_type:?} fc {cutoff} r {resonance} at {hz} Hz: {measured:.3} dB, \
                         theory {theory:.3}"
                    );
                }
            }
        }
    }
}

// --- 3. Stability --------------------------------------------------------------------------------

/// A small seeded generator for the tests.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Well beyond any level the filter makes from the input below: a sign of instability if reached.
const LIMIT: f64 = 100.0;

fn assert_sane(what: &str, i: usize, y: f64, states: [f64; 2]) {
    assert!(y.is_finite(), "{what}: sample {i} is {y}");
    assert!(y.abs() < LIMIT, "{what}: sample {i} is {y}");
    for value in std::iter::once(y).chain(states) {
        assert!(
            !value.is_subnormal(),
            "{what}: sample {i} denormal {value:e}"
        );
    }
}

/// Maximum resonance (undamped, and the plugin's R = 0.02), a sweep at 10 times full scale, the
/// cutoff jumping every 64 samples (directly, and through the smoothing), then 40 s of silence at
/// the lowest cutoff: no NaN, nothing over the limit, no denormals, and with R = 0.02 down to
/// exactly 0.
#[test]
fn hot_sweeps_and_cutoff_jumps_at_maximum_resonance_stay_finite_and_bounded() {
    for resonance in [1.0, 0.98] {
        for filter_type in FilterType::ALL {
            let mut rng = Lcg(7);
            let mut svf = Svf::new(FS);
            svf.set_resonance(resonance);
            svf.set_type(filter_type);
            let mut stereo = StereoFilter::new(FS, 1000.0);
            let seconds = 2.0;
            let n = (seconds * FS) as usize;
            let mut phase = 0.0;
            let mut biggest = 0.0_f64;
            for i in 0..n {
                if i % 64 == 0 {
                    let hz = 20.0 * 1000.0_f64.powf(rng.next());
                    svf.set_cutoff(hz);
                    stereo.set(hz, resonance, filter_type);
                }
                // A logarithmic sweep 20 Hz → 20 kHz at amplitude 10.
                let hz = 20.0 * 1000.0_f64.powf(i as f64 / n as f64);
                phase += hz / FS;
                let x = 10.0 * (2.0 * PI * phase).sin();
                let y = svf.process(x);
                assert_sane("direct", i, y, svf.states());
                let (l, r) = stereo.process(x, -x);
                assert_sane("smoothed", i, l, stereo.channels[0].states());
                assert_sane("smoothed", i, r, stereo.channels[1].states());
                biggest = biggest.max(y.abs());
            }
            // Silence at the lowest cutoff, the slowest decay: down to exactly 0, never denormal.
            svf.set_cutoff(20.0);
            for i in 0..(40.0 * FS) as usize {
                let y = svf.process(0.0);
                assert_sane("silence", i, y, svf.states());
            }
            // Undamped (R = 0), the filter rings on by itself, held by tanh: the reason the plugin
            // keeps R ≥ 0.02. Damped, it dies out to exactly 0.
            if resonance < 1.0 {
                assert_eq!(svf.states(), [0.0, 0.0], "{filter_type:?} r {resonance}");
            } else {
                let ringing = svf.states()[0].abs().max(svf.states()[1].abs());
                eprintln!("{filter_type:?} undamped: still ringing at {ringing:.2e} after 40 s");
            }
            eprintln!("{filter_type:?} r {resonance}: peak {biggest:.2}");
        }
    }
}

// --- The rest ----------------------------------------------------------------------------------

#[test]
fn the_cutoff_is_held_at_049_of_the_sample_rate() {
    let mut a = Svf::new(FS);
    let mut b = Svf::new(FS);
    a.set_cutoff(30_000.0);
    b.set_cutoff(FS * MAX_CUTOFF_RATIO);
    let (ya, yb): (Vec<f64>, Vec<f64>) = (0..100)
        .map(|i| {
            let x = if i == 0 { 0.5 } else { 0.0 };
            (a.process(x), b.process(x))
        })
        .unzip();
    assert_eq!(ya, yb);
}

#[test]
fn the_cutoff_ramps_in_20_ms_evenly_on_a_log_scale() {
    let mut cutoff = Cutoff::new(FS, 100.0);
    cutoff.set_target(10_000.0);
    let steps = (CUTOFF_SMOOTHING_SECONDS * FS) as usize;
    let values: Vec<f64> = (0..steps + 10).map(|_| cutoff.advance()).collect();
    // Halfway: the geometric middle, 1000 Hz.
    assert!((values[steps / 2 - 1] / 1000.0 - 1.0).abs() < 1e-9);
    assert_eq!(values[steps - 1], 10_000.0);
    assert!(values.windows(2).all(|w| w[1] >= w[0]));
    assert!(!cutoff.is_moving());
    // A new target halfway: from where it is.
    cutoff.set_target(100.0);
    cutoff.advance();
    cutoff.set_target(1000.0);
    let last = (0..steps).map(|_| cutoff.advance()).last().unwrap();
    assert_eq!(last, 1000.0);
}

/// A new type fades over 20 ms; once it is done the output is the new type's.
#[test]
fn a_new_type_fades_in_over_20_ms() {
    let mut fading = Svf::new(FS);
    let mut plain = Svf::new(FS);
    fading.set_resonance(0.5);
    plain.set_resonance(0.5);
    plain.set_type(FilterType::Highpass);
    plain.reset();
    let x = |i: usize| (i as f64 * 0.05).sin() * 0.3;
    // The same states in both (the taps don't change the states), different outputs.
    for i in 0..1000 {
        fading.process(x(i));
        plain.process(x(i));
    }
    fading.set_type(FilterType::Highpass);
    let fade = (FADE_SECONDS * FS) as usize;
    let mut last_jump = 0.0_f64;
    let mut previous: Option<f64> = None;
    for i in 1000..1000 + fade + 100 {
        let (a, b) = (fading.process(x(i)), plain.process(x(i)));
        if let Some(p) = previous {
            last_jump = last_jump.max((a - p).abs());
        }
        previous = Some(a);
        if i >= 1000 + fade {
            assert_eq!(a, b, "sample {i}: done fading");
        }
    }
    assert!(
        last_jump < 0.05,
        "no click: the biggest step is {last_jump}"
    );
}
