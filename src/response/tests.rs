//! The curve's theory: at Mode 0 / 0.5 / 1 and BP it is the old types' theory; between, the mix;
//! and what the filters measure is the curve, within 0.1 dB.

use super::*;
use crate::analysis::{measured_curve_db, theory_db};
use crate::filter::FilterType;

const FS: f64 = 48_000.0;

fn curve(model: Model, mode: f64, bp: bool) -> Curve {
    Curve {
        model,
        cutoff: 1000.0,
        resonance: 0.6,
        mode,
        bp,
        mix: 1.0,
        rate: FS,
        low_cut: crate::low_cut::OPEN,
        tone: crate::tone::OPEN,
        slope: crate::tone::Slope::Db12,
        tone_model: crate::tone::ToneModel::Clean,
        tone_res: 0.0,
        bass_comp: 0.0,
    }
}

#[test]
fn the_mode_weights_are_the_sem_mix() {
    assert_eq!(mode_weights(0.0), (1.0, 0.0));
    assert_eq!(mode_weights(0.25), (1.0, 0.5));
    assert_eq!(mode_weights(0.5), (1.0, 1.0));
    assert_eq!(mode_weights(0.75), (0.5, 1.0));
    assert_eq!(mode_weights(1.0), (0.0, 1.0));
    assert_eq!(mode_weights(-1.0), (1.0, 0.0));
    assert_eq!(mode_weights(2.0), (0.0, 1.0));
}

/// Mode 0, 0.5, 1 and BP draw the theory of LP, notch, HP and BP.
#[test]
fn mode_points_and_bp_are_the_old_types_theory() {
    for (mode, bp, filter_type) in [
        (0.0, false, FilterType::Lowpass),
        (0.5, false, FilterType::Notch),
        (1.0, false, FilterType::Highpass),
        (0.3, true, FilterType::Bandpass),
    ] {
        let c = curve(Model::Clean, mode, bp);
        for hz in [30.0, 200.0, 900.0, 1100.0, 5000.0, 19_000.0] {
            let theory = theory_db(filter_type, 1000.0, 0.6, FS, hz);
            assert!(
                (c.db_at(hz) - theory).abs() < 1e-9,
                "{filter_type:?} {hz}: {} vs {theory}",
                c.db_at(hz)
            );
        }
    }
}

/// Each model's least damping: Clean 0.02, OTA 0.005.
#[test]
fn the_damping_is_held_at_each_models_least() {
    let full = |model| Curve {
        resonance: 1.0,
        ..curve(model, 0.0, false)
    };
    assert_eq!(full(Model::Clean).damping(), CLEAN_MIN_DAMPING);
    assert_eq!(full(Model::Ota).damping(), ota::MIN_DAMPING);
    // At the cutoff the low-pass is 1/(2R).
    let peak = full(Model::Ota).db_at(1000.0);
    assert!((peak - 20.0 * (1.0 / (2.0 * ota::MIN_DAMPING)).log10()).abs() < 1e-9);
}

/// The filters, measured (both models, at 1× and 4× rates), are the curve within 0.1 dB, for
/// Mode across its range and for BP.
#[test]
fn the_filters_measure_as_the_curve() {
    let mut worst = 0.0_f64;
    for model in [Model::Clean, Model::Ota] {
        for rate in [FS, 4.0 * FS] {
            for (mode, bp) in [
                (0.0, false),
                (0.25, false),
                (0.5, false),
                (0.75, false),
                (1.0, false),
                (0.4, true),
            ] {
                for (cutoff, resonance) in [(150.0, 0.2), (2500.0, 0.9)] {
                    let c = Curve {
                        model,
                        cutoff,
                        resonance,
                        mode,
                        bp,
                        mix: 1.0,
                        rate,
                        low_cut: crate::low_cut::OPEN,
                        tone: crate::tone::OPEN,
                        slope: crate::tone::Slope::Db12,
                        tone_model: crate::tone::ToneModel::Clean,
                        tone_res: 0.0,
                        bass_comp: 0.0,
                    };
                    let frequencies = [
                        40.0, 140.0, 150.0, 160.0, 1000.0, 2400.0, 2500.0, 2600.0, 9000.0, 19_000.0,
                    ];
                    for (hz, measured) in
                        frequencies.iter().zip(measured_curve_db(&c, &frequencies))
                    {
                        let theory = c.db_at(*hz);
                        // (Not the bottom of a notch.)
                        if theory > -60.0 {
                            worst = worst.max((measured - theory).abs());
                            assert!(
                                (measured - theory).abs() < 0.1,
                                "{c:?} at {hz}: {measured} vs {theory}"
                            );
                        }
                    }
                }
            }
        }
    }
    eprintln!("the filters vs the curve: worst {worst:.2e} dB");
}
