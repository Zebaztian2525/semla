//! The OTA model's tests: calibrated against the clean model, the Newton solve, and no
//! self-oscillation. `cargo test ota`.

use super::*;
use crate::analysis::{db, measured_db_of, theory_db};
use crate::engine::Model;
use crate::filter::Svf;

const FS: f64 = 48_000.0;

/// At a low level the OTA model is the clean model: the same response, within 0.1 dB, at the
/// cutoff (1/(2R)) and around it, for several cutoffs and resonances, every type.
#[test]
fn at_a_low_level_ota_has_the_clean_models_response() {
    let mut worst = 0.0_f64;
    for cutoff in [100.0_f64, 1000.0, 5000.0, 15_000.0] {
        for resonance in [0.0, 0.5, 0.8, 0.95, 0.98] {
            for filter_type in FilterType::ALL {
                for ratio in [0.25, 0.5, 0.9, 1.0, 1.1, 2.0, 4.0] {
                    let hz = (cutoff * ratio).round();
                    if hz >= FS / 2.0 || (filter_type == FilterType::Notch && ratio == 1.0) {
                        continue;
                    }
                    let clean =
                        measured_db_of(Model::Clean, filter_type, cutoff, resonance, FS, hz);
                    let ota = measured_db_of(Model::Ota, filter_type, cutoff, resonance, FS, hz);
                    let difference = (ota - clean).abs();
                    worst = worst.max(difference);
                    assert!(
                        difference <= 0.1,
                        "{filter_type:?} fc {cutoff} r {resonance} at {hz} Hz: OTA {ota:.3} dB, \
                         clean {clean:.3}"
                    );
                }
                // At the cutoff, against theory too: 1/(2R).
                if filter_type != FilterType::Notch {
                    let ota =
                        measured_db_of(Model::Ota, filter_type, cutoff, resonance, FS, cutoff);
                    let peak = db(1.0 / (2.0 * (1.0 - resonance)));
                    let theory = theory_db(filter_type, cutoff, resonance, FS, cutoff);
                    assert!((theory - peak).abs() < 1e-9);
                    assert!(
                        (ota - peak).abs() <= 0.1,
                        "{filter_type:?} {cutoff} {resonance}"
                    );
                }
            }
        }
    }
    eprintln!("OTA against clean at a low level: at most {worst:.2e} dB apart");
}

/// The OTA model's own top resonance (R = 0.005): at a low level, the peak 1/(2R) = +40 dB.
#[test]
fn the_highest_resonance_is_a_peak_of_40_db_at_a_low_level() {
    let peak = measured_db_of(Model::Ota, FilterType::Lowpass, 1000.0, 1.0, FS, 1000.0);
    assert!(
        (peak - db(1.0 / (2.0 * MIN_DAMPING))).abs() <= 0.1,
        "{peak}"
    );
}

/// Louder, the saturation holds the peak down: a sine at the cutoff at full scale comes out far
/// below 1/(2R) times it, and the higher the level, the lower the gain.
#[test]
fn the_saturation_holds_the_resonance_peak() {
    let gain_at = |amplitude: f64| {
        let mut svf = OtaSvf::new(FS);
        svf.set_cutoff(1000.0);
        svf.set_resonance(1.0);
        let n = FS as usize;
        let peak = (0..n)
            .map(|i| svf.process(amplitude * (2.0 * PI * 1000.0 * i as f64 / FS).sin()))
            .skip(n / 2)
            .fold(0.0_f64, |m, y| m.max(y.abs()));
        db(peak / amplitude)
    };
    let (quiet, full, hot) = (gain_at(0.001), gain_at(1.0), gain_at(8.0));
    eprintln!("gain at the cutoff, max resonance: {quiet:.1} dB at −60 dBFS, {full:.1} dB at 0 dBFS, {hot:.1} dB at +18 dBFS");
    assert!(quiet > 35.0);
    assert!(full < quiet - 20.0 && hot < full - 10.0);
}

/// The real SEM doesn't self-oscillate, nor does this: at the highest resonance, after a loud
/// burst, silence dies out to exactly 0 (slowly at low cutoffs: the time constant is
/// 1/(R·2π·fc), 0.16 s at 200 Hz). (The clean model at R = 0 rings on: see `filter`.)
#[test]
fn at_the_highest_resonance_a_ring_dies_out() {
    for cutoff in [200.0, 1000.0, 8000.0] {
        let mut svf = OtaSvf::new(FS);
        svf.set_cutoff(cutoff);
        svf.set_resonance(1.0);
        for i in 0..(0.2 * FS) as usize {
            svf.process(4.0 * (2.0 * PI * cutoff * i as f64 / FS).sin());
        }
        let mut silent_at = None;
        for i in 0..(30.0 * FS) as usize {
            let y = svf.process(0.0);
            assert!(!y.is_subnormal());
            if svf.states() == [0.0, 0.0] && silent_at.is_none() {
                silent_at = Some(i as f64 / FS);
            }
        }
        let at = silent_at.unwrap_or_else(|| panic!("{cutoff} Hz still ringing after 30 s"));
        eprintln!("{cutoff} Hz: silent {at:.2} s after the burst");
    }
}

/// The Newton solve: at most 4 steps, with a hot signal (+24 dB, as at full Drive) and the
/// cutoff jumping about: solved to the last bits at 2× and 4× (any cutoff) and at 1× up to
/// 10 kHz. At 1× near the top (g = tan(π·fc/fs) up to 6.5 at 20 kHz) 4 steps are not always
/// enough with such a signal: that is measured and printed, not required (the stability test
/// covers it).
#[test]
fn newton_solves_each_sample_within_4_steps() {
    for (rate, top, required) in [
        (44_100.0, 10_000.0, true),
        (88_200.0, 20_000.0, true),
        (176_400.0, 20_000.0, true),
        (44_100.0, 20_000.0, false),
    ] {
        let mut worst = 0.0_f64;
        let mut steps = [0usize; MAX_ITERATIONS + 1];
        let mut svf = OtaSvf::new(rate);
        svf.set_resonance(1.0);
        let n = rate as usize;
        let mut seed = 3u64;
        for i in 0..n {
            if i % 256 == 0 {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                let hz = 20.0 * (top / 20.0_f64).powf((seed >> 11) as f64 / (1u64 << 53) as f64);
                svf.set_cutoff(hz);
            }
            // A sweep at +24 dB (as with full Drive).
            let hz = 20.0 * 1000.0_f64.powf(i as f64 / n as f64);
            let x = 16.0 * (2.0 * PI * hz * i as f64 / rate).sin();
            let y = svf.process(x);
            assert!(y.is_finite());
            assert!(svf.iterations <= MAX_ITERATIONS);
            steps[svf.iterations] += 1;
            worst = worst.max(svf.residual);
        }
        eprintln!(
            "{rate} Hz, cutoff up to {top} Hz: samples taking 1/2/3/4 steps {:?}, largest |F| \
             {worst:.1e}",
            &steps[1..]
        );
        if required {
            assert!(worst < 1e-9, "{rate}: {worst}");
        }
    }
}

/// The OTA model's first guess and bracket don't matter at a low level: one step solves it.
#[test]
fn a_low_level_takes_one_or_two_steps() {
    let mut svf = OtaSvf::new(FS);
    svf.set_resonance(0.9);
    let mut clean = Svf::new(FS);
    clean.set_resonance(0.9);
    for i in 0..1000 {
        let x = 1e-4 * (i as f64 * 0.1).sin();
        let (a, b) = (svf.process(x), clean.process(x));
        assert!(svf.iterations <= 2);
        // (tanh x − x ≈ x³/3: 1e-10 at these levels.)
        assert!((a - b).abs() < 1e-9, "{}", (a - b).abs());
    }
}
