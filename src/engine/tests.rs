//! The engine's tests: 0.1.0's sound kept, the levels, the latency, distortion, aliasing and
//! stability. `cargo test engine -- --nocapture` prints the measurements.

use super::*;
use crate::analysis::{aliasing_db, db, measured_db_of, thd};
use crate::filter::StereoFilter;
use std::f64::consts::PI;

const FS: f64 = 48_000.0;

/// A small seeded generator.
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

/// What a project of 0.1.0 opens as (the migration): Clean, Drive and Output 0 dB, 1×.
fn as_0_1_0(cutoff: f64, resonance: f64, filter_type: FilterType) -> Settings {
    Settings {
        cutoff,
        resonance,
        filter_type,
        model: Model::Clean,
        drive_db: 0.0,
        output_db: 0.0,
        character: crate::ota::HEADROOM,
    }
}

/// With 0.1.0's settings the engine gives 0.1.0's samples, bit for bit: its filter driven the
/// way 0.1.0's `process` drove it (settings per block, the resonance held at 0.98), with the
/// cutoff, resonance and type changing between blocks.
#[test]
fn a_0_1_0_project_sounds_exactly_as_before() {
    let mut rng = Lcg(11);
    let mut old = StereoFilter::new(FS, 1000.0);
    let mut new = Engine::new(FS, Factor::X1, as_0_1_0(1000.0, 0.0, FilterType::Lowpass));
    old.reset(1000.0);
    new.reset();
    let mut differences = 0;
    for block in 0..400 {
        // Every 20 blocks new settings, knob values as the host gives them (f32).
        let cutoff = (20.0 * 1000.0_f64.powf(rng.next())) as f32;
        let knob = rng.next() as f32;
        let filter_type = FilterType::ALL[block / 20 % 4];
        let (cutoff, knob) = if block % 20 == 0 {
            (cutoff, knob)
        } else {
            (1000.0, 0.99)
        };
        old.set(
            cutoff as f64,
            (knob as f64).clamp(0.0, 1.0 - crate::MIN_DAMPING as f64),
            filter_type,
        );
        new.set(as_0_1_0(cutoff as f64, knob as f64, filter_type));
        for _ in 0..64 {
            let (l, r) = ((rng.next() - 0.5) as f32, (rng.next() - 0.5) as f32);
            let a = old.process(l as f64, r as f64);
            let b = new.process(l as f64, r as f64);
            // Under +6 dBFS the protection does nothing; above it, 0.1.0 had none.
            if a.0.abs() < KNEE && a.1.abs() < KNEE {
                differences += (a != b) as usize;
            }
        }
    }
    assert_eq!(differences, 0);
}

#[test]
fn the_protection_leaves_up_to_6_dbfs_alone_and_never_reaches_9() {
    assert!((db(KNEE) - 6.0).abs() < 1e-9 && (db(CEILING) - 9.0).abs() < 1e-9);
    for y in [0.0, 0.3, -1.0, 1.99, -KNEE] {
        assert_eq!(protect(y), y);
    }
    let mut last = 0.0;
    for i in 0..10_000 {
        let y = KNEE + i as f64 * 0.01;
        let p = protect(y);
        // (At very high levels it rounds to the ceiling itself: never above.)
        assert!(p >= last && p <= CEILING, "{y}: {p}");
        assert_eq!(protect(-y), -p);
        last = p;
    }
    // The same slope at the knee: no corner.
    let slope = (protect(KNEE + 1e-6) - KNEE) / 1e-6;
    assert!((slope - 1.0).abs() < 1e-5);
    assert!(protect(1e9) <= CEILING);
}

/// Drive is taken off again: at a low level (where nothing saturates) +24 dB of Drive changes
/// nothing. Output moves the level by its dB.
#[test]
fn drive_is_compensated_and_output_is_the_level() {
    let level = |drive_db: f64, output_db: f64, factor: Factor| {
        let settings = Settings {
            drive_db,
            output_db,
            cutoff: 2000.0,
            resonance: 0.5,
            ..Settings::default()
        };
        let mut engine = Engine::new(FS, factor, settings);
        let n = FS as usize;
        let peak = (0..n)
            .map(|i| {
                engine
                    .process(1e-4 * (2.0 * PI * 1000.0 * i as f64 / FS).sin(), 0.0)
                    .0
            })
            .skip(n / 2)
            .fold(0.0_f64, |m, y| m.max(y.abs()));
        db(peak / 1e-4)
    };
    for factor in Factor::ALL {
        let plain = level(0.0, 0.0, factor);
        assert!(
            (level(24.0, 0.0, factor) - plain).abs() < 0.01,
            "{factor:?}"
        );
        assert!((level(0.0, -12.0, factor) - plain + 12.0).abs() < 0.01);
        assert!((level(12.0, 6.0, factor) - plain - 6.0).abs() < 0.01);
    }
}

/// Drive and Output glide: a jump of 24 dB is spread over 20 ms, in equal dB steps, no step
/// bigger than 0.03 dB.
#[test]
fn drive_and_output_glide_over_20_ms() {
    let mut level = Level::new(FS, 0.0);
    level.set(24.0);
    let gains: Vec<f64> = (0..(0.03 * FS) as usize).map(|_| level.advance()).collect();
    let steps = (LEVEL_SMOOTHING_SECONDS * FS) as usize;
    assert!((db(gains[steps / 2 - 1]) - 12.0).abs() < 0.01);
    assert_eq!(gains[steps - 1], db_to_gain(24.0));
    let biggest = gains
        .windows(2)
        .map(|w| db(w[1]) - db(w[0]))
        .fold(0.0_f64, f64::max);
    assert!(biggest < 0.03, "{biggest}");
}

/// The delay the engine reports is the delay it has: noise through 1× and through 2× / 4×
/// lines up best at that lag.
#[test]
fn the_reported_latency_is_the_delay() {
    let settings = Settings {
        cutoff: 3000.0,
        model: Model::Clean,
        ..Settings::default()
    };
    let run = |factor: Factor| {
        let mut engine = Engine::new(FS, factor, settings);
        let mut rng = Lcg(5);
        (0..8000)
            .map(|_| engine.process(1e-3 * (rng.next() - 0.5), 0.0).0)
            .collect::<Vec<f64>>()
    };
    let reference = run(Factor::X1);
    for factor in [Factor::X2, Factor::X4] {
        let delayed = run(factor);
        let best = (0..120)
            .max_by(|&a, &b| {
                let c = |lag: usize| -> f64 {
                    (0..7000).map(|i| reference[i] * delayed[i + lag]).sum()
                };
                c(a).total_cmp(&c(b))
            })
            .unwrap();
        let latency = Engine::new(FS, factor, settings).latency() as usize;
        eprintln!("{factor:?}: reports {latency} samples, lines up at {best}");
        assert_eq!(best, latency, "{factor:?}");
    }
}

/// The distortion of a 220 Hz sine at −6 dBFS through the OTA model (low-pass at 1 kHz,
/// resonance 0.5, 2×) grows with Drive. Printed for both models.
///
/// (The OTA model distorts where its OTAs see signal: near and above the cutoff, and more with
/// Drive. Far below the cutoff the integrators follow the input easily and it stays clean. The
/// clean model, with tanh on its states, which are about twice the signal, distorts at any
/// cutoff, already at 0 dB of Drive.)
#[test]
fn distortion_grows_with_drive() {
    let mut last = 0.0;
    for model in [Model::Ota, Model::Clean] {
        last = 0.0;
        for drive_db in [0.0, 6.0, 12.0, 24.0] {
            let settings = Settings {
                cutoff: 1000.0,
                resonance: 0.5,
                model,
                drive_db,
                ..Settings::default()
            };
            let d = thd(settings, Factor::X2, FS, 220.0, 0.5);
            eprintln!(
                "{model:?} Drive {drive_db:>4} dB: THD {:>7.3} % ({:.1} dB)",
                100.0 * d,
                db(d)
            );
            if model == Model::Ota {
                assert!(d > last * 1.5, "{drive_db} dB: {d} after {last}");
            }
            last = d;
        }
    }
    assert!(last > 0.0);
}

/// Aliasing of a 5 kHz sine at −6 dBFS at 44.1 kHz with Drive +24 dB through the OTA model
/// (high-pass at 2 kHz, resonance 0.5: its harmonics pass, and it distorts about as much at every
/// rate): the energy on frequencies that aren't harmonics, at 1×, 2× and 4×. 2× clearly less
/// than 1×, 4× less than 2×.
#[test]
fn oversampling_reduces_aliasing() {
    let rate = 44_100.0;
    let settings = Settings {
        cutoff: 2000.0,
        resonance: 0.5,
        filter_type: FilterType::Highpass,
        drive_db: 24.0,
        ..Settings::default()
    };
    let aliasing: Vec<f64> = Factor::ALL
        .iter()
        .map(|&factor| {
            let a = aliasing_db(settings, factor, rate, 5000.0, 0.5);
            eprintln!("{factor:?}: aliasing {a:.1} dB below the fundamental");
            a
        })
        .collect();
    assert!(aliasing[1] < aliasing[0] - 10.0, "{aliasing:?}");
    assert!(aliasing[2] < aliasing[1] - 10.0, "{aliasing:?}");
}

/// Maximum resonance and maximum Drive, a loud sweep, the cutoff jumping, the type and the model
/// changing, at every oversampling: no NaN, nothing over the protection's ceiling, nothing
/// denormal; then silence, down to exactly 0.
#[test]
fn full_drive_at_full_resonance_stays_finite_and_under_the_ceiling() {
    for factor in Factor::ALL {
        for model in [Model::Ota, Model::Clean] {
            let mut settings = Settings {
                resonance: 1.0,
                drive_db: MAX_DRIVE_DB,
                output_db: MAX_OUTPUT_DB,
                model,
                ..Settings::default()
            };
            let mut engine = Engine::new(FS, factor, settings);
            let mut rng = Lcg(9);
            let n = FS as usize;
            let mut phase = 0.0;
            let mut loudest = 0.0_f64;
            for i in 0..n {
                if i % 64 == 0 {
                    settings.cutoff = 20.0 * 1000.0_f64.powf(rng.next());
                    if i % 4096 == 0 {
                        settings.filter_type = FilterType::ALL[(i / 4096) % 4];
                    }
                    if i % 16384 == 0 && i > 0 {
                        settings.model = match settings.model {
                            Model::Clean => Model::Ota,
                            Model::Ota => Model::Clean,
                        };
                    }
                    engine.set(settings);
                }
                let hz = 20.0 * 1000.0_f64.powf(i as f64 / n as f64);
                phase += hz / FS;
                let x = (2.0 * PI * phase).sin();
                let (l, r) = engine.process(x, -x);
                for y in [l, r] {
                    assert!(y.is_finite(), "{factor:?} {model:?} sample {i}: {y}");
                    assert!(y.abs() <= CEILING, "{factor:?} {model:?} sample {i}: {y}");
                    assert!(!y.is_subnormal());
                }
                loudest = loudest.max(l.abs());
                for channel in &engine.channels {
                    for s in channel
                        .clean
                        .states()
                        .into_iter()
                        .chain(channel.ota.states())
                    {
                        assert!(s.is_finite() && s.abs() < 1e3 && !s.is_subnormal());
                    }
                }
            }
            // Silence, at a cutoff where the ring dies out quickly enough to test.
            settings.cutoff = 2000.0;
            engine.set(settings);
            let mut last = 1.0;
            for _ in 0..(5.0 * FS) as usize {
                let (l, r) = engine.process(0.0, 0.0);
                assert!(!l.is_subnormal() && !r.is_subnormal());
                last = l.abs() + r.abs();
            }
            assert_eq!(last, 0.0, "{factor:?} {model:?}");
            eprintln!(
                "{factor:?} {model:?}: loudest {:.2} ({:.1} dBFS)",
                loudest,
                db(loudest)
            );
        }
    }
}

/// A change of model crossfades: no click on a steady tone.
#[test]
fn a_change_of_model_doesnt_click() {
    for (from, to) in [(Model::Clean, Model::Ota), (Model::Ota, Model::Clean)] {
        let mut settings = Settings {
            cutoff: 800.0,
            resonance: 0.8,
            drive_db: 12.0,
            model: from,
            ..Settings::default()
        };
        let mut engine = Engine::new(FS, Factor::X2, settings);
        let x = |i: usize| 0.5 * (2.0 * PI * 110.0 * i as f64 / FS).sin();
        let mut previous = 0.0;
        let mut steady = 0.0_f64;
        let mut at_change = 0.0_f64;
        for i in 0..(0.6 * FS) as usize {
            if i == (0.4 * FS) as usize {
                settings.model = to;
                engine.set(settings);
            }
            let y = engine.process(x(i), x(i)).0;
            let step = (y - previous).abs();
            previous = y;
            if i > (0.2 * FS) as usize && i < (0.4 * FS) as usize {
                steady = steady.max(step);
            } else if i >= (0.4 * FS) as usize {
                at_change = at_change.max(step);
            }
        }
        eprintln!("{from:?} → {to:?}: biggest step {at_change:.4} (steady {steady:.4})");
        assert!(at_change < 1.5 * steady + 0.01, "{at_change} vs {steady}");
    }
}

/// The OTA model at a low level through the whole engine (2×) has the clean model's response at
/// the cutoff, 1/(2R), within 0.1 dB.
#[test]
fn through_the_engine_ota_is_calibrated_too() {
    for (cutoff, resonance) in [(500.0, 0.0), (1000.0, 0.8), (4000.0, 0.95)] {
        let settings = Settings {
            cutoff,
            resonance,
            drive_db: 24.0,
            ..Settings::default()
        };
        let mut engine = Engine::new(FS, Factor::X2, settings);
        let n = FS as usize;
        let amplitude = 1e-5;
        let peak = (0..n)
            .map(|i| {
                engine
                    .process(amplitude * (2.0 * PI * cutoff * i as f64 / FS).sin(), 0.0)
                    .0
            })
            .skip(n / 2)
            .fold(0.0_f64, |m, y| m.max(y.abs()));
        let expected = measured_db_of(
            Model::Clean,
            FilterType::Lowpass,
            cutoff,
            resonance,
            FS,
            cutoff,
        );
        let got = db(peak / amplitude);
        assert!(
            (got - expected).abs() < 0.1,
            "{cutoff} {resonance}: {got} vs {expected}"
        );
    }
}

/// Character (the OTA's linear range) changes only the OTA model: less of it, more distortion;
/// the clean model is the same at any value.
#[test]
fn character_changes_only_the_ota_model() {
    let at = |model: Model, character: f64| {
        let settings = Settings {
            cutoff: 1000.0,
            resonance: 0.5,
            model,
            drive_db: 6.0,
            character,
            ..Settings::default()
        };
        thd(settings, Factor::X2, FS, 220.0, 0.5)
    };
    let ota: Vec<f64> = [0.25, 1.0, 4.0]
        .iter()
        .map(|&c| at(Model::Ota, c))
        .collect();
    eprintln!(
        "OTA THD at Character 0.25 / 1 / 4: {:.3} / {:.3} / {:.3} %",
        100.0 * ota[0],
        100.0 * ota[1],
        100.0 * ota[2]
    );
    assert!(ota[0] > 2.0 * ota[1] && ota[1] > 2.0 * ota[2], "{ota:?}");
    assert_eq!(at(Model::Clean, 0.25), at(Model::Clean, 4.0));
}
