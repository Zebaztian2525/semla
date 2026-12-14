//! The engine's tests: 0.1.0's sound kept, the levels, the latency, distortion, aliasing and
//! stability. `cargo test engine -- --nocapture` prints the measurements.

use super::*;
use crate::analysis::{aliasing_db, db, measured_db_of, thd};
use crate::filter::{FilterType, StereoFilter};
use crate::ota::OtaSvf;
use crate::response::Curve;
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
        model: Model::Clean,
        drive_db: 0.0,
        output_db: 0.0,
        ..Settings::default()
    }
    .with_type(filter_type)
}

/// With 0.1.0's settings the engine gives 0.1.0's samples, bit for bit: its filter driven the
/// way 0.1.0's `process` drove it (settings per block, the resonance held at 0.98), with the
/// cutoff and resonance changing between blocks; each type (as the migration's Mode and BP) on
/// its own. (A change of type itself no longer exists: Mode glides, BP crossfades.)
#[test]
fn a_0_1_0_project_sounds_exactly_as_before() {
    for filter_type in FilterType::ALL {
        a_0_1_0_project_of_one_type_sounds_exactly_as_before(filter_type);
    }
}

fn a_0_1_0_project_of_one_type_sounds_exactly_as_before(filter_type: FilterType) {
    let mut rng = Lcg(11);
    let mut old = StereoFilter::new(FS, 1000.0);
    let mut new = Engine::new(FS, Factor::X1, as_0_1_0(1000.0, 0.0, filter_type));
    old.set(1000.0, 0.0, filter_type);
    old.reset(1000.0);
    new.reset();
    let mut differences = 0;
    for block in 0..400 {
        // Every 20 blocks new settings, knob values as the host gives them (f32).
        let cutoff = (20.0 * 1000.0_f64.powf(rng.next())) as f32;
        let knob = rng.next() as f32;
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
    assert_eq!(differences, 0, "{filter_type:?}");
}

/// Mode 0, 0.5 and 1, and BP, are exactly the old types' outputs (low-pass, notch, high-pass,
/// band-pass), bit for bit, in both models: the mix is the same arithmetic as the old type's.
/// (`tests/state_compat.py --compare` plays 0.2's own build against this one as well.)
#[test]
fn mode_0_half_1_and_bp_are_the_old_types_exactly() {
    for model in [Model::Clean, Model::Ota] {
        for filter_type in FilterType::ALL {
            let mut rng = Lcg(5);
            let (mut by_type, mut by_taps) =
                (crate::filter::Svf::new(FS), crate::filter::Svf::new(FS));
            let (mut ota_type, mut ota_taps) = (OtaSvf::new(FS), OtaSvf::new(FS));
            for f in [&mut by_type, &mut by_taps] {
                f.set_cutoff(700.0);
                f.set_resonance(0.9);
                f.set_type(filter_type);
                f.reset();
            }
            for f in [&mut ota_type, &mut ota_taps] {
                f.set_cutoff(700.0);
                f.set_resonance(0.9);
                f.set_type(filter_type);
                f.reset();
            }
            let settings = Settings::default().with_type(filter_type);
            let mix = Mix::new(settings.mode, if settings.bp { 1.0 } else { 0.0 });
            for _ in 0..20_000 {
                // Loud: the saturation at work.
                let x = 4.0 * (rng.next() - 0.5);
                let (a, b) = match model {
                    Model::Clean => (by_type.process(x), mix.apply(by_taps.taps(x))),
                    Model::Ota => (ota_type.process(x), mix.apply(ota_taps.taps(x))),
                };
                assert_eq!(a.to_bits(), b.to_bits(), "{model:?} {filter_type:?}");
            }
        }
    }
}

/// Mode between its points is the mix `a·LP + b·HP` the response says, at low level: at 0.25
/// and 0.75 the measured response is the theory's within 0.1 dB, in both models.
#[test]
fn mode_between_is_the_theorys_mix() {
    for model in [Model::Clean, Model::Ota] {
        for mode in [0.25, 0.75] {
            for (cutoff, resonance) in [(300.0, 0.0), (1000.0, 0.7), (5000.0, 0.95)] {
                let curve = Curve {
                    model,
                    cutoff,
                    resonance,
                    mode,
                    bp: false,
                    rate: FS,
                };
                let frequencies: Vec<f64> = [0.1, 0.3, 0.7, 0.9, 1.0, 1.1, 1.5, 3.0, 4.0]
                    .iter()
                    .map(|r| (r * cutoff).round())
                    .filter(|&hz| hz < 20_000.0)
                    .collect();
                let measured = crate::analysis::measured_curve_db(&curve, &frequencies);
                for (hz, m) in frequencies.iter().zip(measured) {
                    let theory = curve.db_at(*hz);
                    assert!(
                        (m - theory).abs() < 0.1,
                        "{model:?} mode {mode} fc {cutoff} r {resonance} at {hz}: {m} vs {theory}"
                    );
                }
            }
        }
    }
}

/// Mode swept 0 → 1 → 0 in 10 ms (an LFO at 100 Hz, as the host sends it: a value per 32
/// samples) under a sine doesn't click: the biggest step between two samples is hardly more
/// than with a slow sweep (1 s).
#[test]
fn a_fast_mode_sweep_doesnt_click() {
    let biggest_step = |sweep_seconds: f64, model: Model| {
        let settings = Settings {
            cutoff: 1000.0,
            resonance: 0.5,
            model,
            ..Settings::default()
        };
        let mut engine = Engine::new(FS, Factor::X2, settings);
        let sweep = (sweep_seconds * FS) as usize;
        let mut last: Option<f64> = None;
        let mut biggest = 0.0_f64;
        let mut reached = 0.0_f64;
        // Settle, then sweep up and down, then settle again.
        let n = FS as usize / 2 + sweep + 2400;
        for i in 0..n {
            if i % 32 == 0 {
                let t = i.saturating_sub(FS as usize / 2) as f64 / sweep as f64;
                let mode = if t < 0.5 {
                    2.0 * t
                } else {
                    (2.0 - 2.0 * t).max(0.0)
                };
                engine.set(Settings { mode, ..settings });
            }
            let x = 0.5 * (2.0 * PI * 440.0 * i as f64 / FS).sin();
            let y = engine.process(x, x).0;
            reached = reached.max(engine.mixer.mode.value);
            if i > FS as usize / 4 {
                if let Some(last) = last {
                    biggest = biggest.max((y - last).abs());
                }
            }
            last = Some(y);
        }
        (biggest, reached)
    };
    for model in [Model::Clean, Model::Ota] {
        let ((fast, reached), (slow, _)) = (biggest_step(0.01, model), biggest_step(1.0, model));
        // The glide follows: the fast sweep gets (nearly) all the way.
        assert!(reached > 0.9, "{model:?}: Mode only reached {reached}");
        // Mode jumping 0 → 1 at once (no glide): the click the glide prevents.
        let jump = {
            let settings = Settings {
                cutoff: 1000.0,
                resonance: 0.5,
                model,
                ..Settings::default()
            };
            let mut engine = Engine::new(FS, Factor::X2, settings);
            let mut ys = vec![];
            for i in 0..FS as usize / 2 {
                if i == FS as usize / 4 + 7 {
                    engine.set(Settings {
                        mode: 1.0,
                        ..settings
                    });
                    engine.mixer.jump();
                }
                ys.push(
                    engine
                        .process(0.5 * (2.0 * PI * 440.0 * i as f64 / FS).sin(), 0.0)
                        .0,
                );
            }
            ys.windows(2)
                .skip(FS as usize / 8)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0, f64::max)
        };
        eprintln!(
            "{model:?}: biggest step, Mode 0→1→0 in 10 ms {fast:.4} (Mode reached {reached:.3}), \
             in 1 s {slow:.4}; a jump without the glide {jump:.4}"
        );
        assert!(fast < 1.25 * slow, "{model:?}: {fast} vs {slow}");
        // A jump 0 → 1 with the glide (as the host sends a jump).
        let glided = {
            let settings = Settings {
                cutoff: 1000.0,
                resonance: 0.5,
                model,
                ..Settings::default()
            };
            let mut engine = Engine::new(FS, Factor::X2, settings);
            let mut ys = vec![];
            for i in 0..FS as usize / 2 {
                if i == FS as usize / 4 + 7 {
                    engine.set(Settings {
                        mode: 1.0,
                        ..settings
                    });
                }
                ys.push(
                    engine
                        .process(0.5 * (2.0 * PI * 440.0 * i as f64 / FS).sin(), 0.0)
                        .0,
                );
            }
            ys.windows(2)
                .skip(FS as usize / 8)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0, f64::max)
        };
        eprintln!("{model:?}: a jump 0 → 1 with the glide: biggest step {glided:.4}");
        assert!(glided < 1.25 * slow, "{model:?}: {glided} vs {slow}");
        assert!(
            jump > 2.0 * fast,
            "{model:?}: the test can't see a click ({jump})"
        );
    }
}

/// BP on and off fades over 20 ms: no click.
#[test]
fn bp_on_and_off_doesnt_click() {
    for model in [Model::Clean, Model::Ota] {
        let settings = Settings {
            cutoff: 1000.0,
            resonance: 0.5,
            model,
            mode: 1.0,
            ..Settings::default()
        };
        let mut engine = Engine::new(FS, Factor::X2, settings);
        let mut ys = vec![];
        for i in 0..FS as usize {
            if i % 4800 == 0 {
                engine.set(Settings {
                    bp: (i / 4800) % 2 == 1,
                    ..settings
                });
            }
            ys.push(
                engine
                    .process(0.5 * (2.0 * PI * 440.0 * i as f64 / FS).sin(), 0.0)
                    .0,
            );
        }
        let steps: Vec<f64> = ys.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
        let during = steps[100..].iter().cloned().fold(0.0, f64::max);
        let steady_hp = steps[2400..4800].iter().cloned().fold(0.0, f64::max);
        let steady_bp = steps[7200..9600].iter().cloned().fold(0.0, f64::max);
        eprintln!("{model:?}: biggest step with BP switching {during:.4}, steady HP {steady_hp:.4}, BP {steady_bp:.4}");
        assert!(during < 1.1 * steady_hp.max(steady_bp), "{model:?}");
    }
}

/// The curve in the window is what the plugin does at a low level: sines at −80 dBFS through the
/// whole engine (what `measure` prints at `--level -80`) within 0.1 dB of it. (With Drive in the
/// OTA cases: compensated. The clean model saturates its states early, so it gets none.)
#[test]
fn the_curve_is_what_the_engine_does_at_a_low_level() {
    for (model, factor, cutoff, resonance, mode, bp, drive_db) in [
        (Model::Ota, Factor::X2, 800.0, 0.8, 0.0, false, 12.0),
        (Model::Ota, Factor::X1, 2000.0, 0.5, 0.3, false, 12.0),
        (Model::Clean, Factor::X2, 1200.0, 0.6, 0.5, false, 0.0),
        (Model::Clean, Factor::X1, 500.0, 0.9, 0.8, false, 0.0),
        (Model::Ota, Factor::X4, 3000.0, 0.95, 1.0, false, 12.0),
        (Model::Ota, Factor::X2, 600.0, 0.7, 0.5, true, 12.0),
    ] {
        let settings = Settings {
            cutoff,
            resonance,
            model,
            mode,
            bp,
            drive_db,
            ..Settings::default()
        };
        let curve = Curve {
            model,
            cutoff,
            resonance,
            mode,
            bp,
            // (The OTA model at 1× runs at 2×: so does the curve.)
            rate: FS * effective_factor(factor, model).times() as f64,
        };
        let frequencies = [53.0, 211.0, 499.0, 997.0, 1999.0, 4001.0, 9973.0, 17011.0];
        let got =
            crate::analysis::sines_through_engine_db(settings, factor, FS, &frequencies, 1e-4);
        for (hz, got) in frequencies.iter().zip(got) {
            let expected = curve.db_at(*hz);
            // (Deep in a notch or far down a slope the sine is lost among the others' traces:
            // only where the curve is above −40 dB.)
            if expected > -40.0 {
                assert!(
                    (got - expected).abs() < 0.1,
                    "{curve:?} at {hz} Hz: engine {got:.3} dB, curve {expected:.3} dB"
                );
            }
        }
    }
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

/// Aliasing of a 5 kHz sine at −6 dBFS at 44.1 kHz with Drive +24 dB (high-pass at 2 kHz,
/// resonance 0.5: its harmonics pass, and it distorts about as much at every rate): the energy on
/// frequencies that aren't harmonics. The clean model at 1×, 2× and 4×, each clearly less than the
/// one before; the OTA model at 2× and 4× (it never runs at 1×), 4× clearly less.
#[test]
fn oversampling_reduces_aliasing() {
    let rate = 44_100.0;
    for (model, factors) in [
        (Model::Clean, &Factor::ALL[..]),
        (Model::Ota, &[Factor::X2, Factor::X4][..]),
    ] {
        let settings = Settings {
            cutoff: 2000.0,
            resonance: 0.5,
            mode: 1.0,
            drive_db: 24.0,
            model,
            ..Settings::default()
        };
        let aliasing: Vec<f64> = factors
            .iter()
            .map(|&factor| {
                let a = aliasing_db(settings, factor, rate, 5000.0, 0.5);
                eprintln!("{model:?} {factor:?}: aliasing {a:.1} dB below the fundamental");
                a
            })
            .collect();
        for pair in aliasing.windows(2) {
            assert!(pair[1] < pair[0] - 10.0, "{model:?}: {aliasing:?}");
        }
    }
}

/// The OTA model never runs at 1×: chosen at 1× it runs at 2×, with 2×'s latency, sample for
/// sample what 2× gives. The clean model runs at the factor chosen. At 1× a change of model moves
/// the rate and the latency with it, both ways; so does a change of the factor in OTA.
#[test]
fn the_ota_model_runs_at_2x_at_least() {
    assert_eq!(effective_factor(Factor::X1, Model::Ota), Factor::X2);
    for factor in [Factor::X2, Factor::X4] {
        assert_eq!(effective_factor(factor, Model::Ota), factor);
    }
    for factor in Factor::ALL {
        assert_eq!(effective_factor(factor, Model::Clean), factor);
    }
    let ota = Settings {
        cutoff: 5000.0,
        resonance: 0.9,
        drive_db: 18.0,
        model: Model::Ota,
        ..Settings::default()
    };
    let mut at_1x = Engine::new(FS, Factor::X1, ota);
    let mut at_2x = Engine::new(FS, Factor::X2, ota);
    assert_eq!(at_1x.chosen_factor(), Factor::X1);
    assert_eq!(at_1x.factor(), Factor::X2);
    assert_eq!(at_1x.latency(), 69);
    let mut rng = Lcg(7);
    for _ in 0..4800 {
        let x = rng.next() - 0.5;
        let (a, b) = (at_1x.process(x, -x), at_2x.process(x, -x));
        assert_eq!(
            (a.0.to_bits(), a.1.to_bits()),
            (b.0.to_bits(), b.1.to_bits())
        );
    }
    let clean = Settings {
        model: Model::Clean,
        ..ota
    };
    let mut engine = Engine::new(FS, Factor::X1, clean);
    assert_eq!((engine.factor(), engine.latency()), (Factor::X1, 0));
    engine.set(ota);
    assert_eq!((engine.factor(), engine.latency()), (Factor::X2, 69));
    engine.set(clean);
    assert_eq!((engine.factor(), engine.latency()), (Factor::X1, 0));
    engine.set(ota);
    engine.set_factor(Factor::X4);
    assert_eq!((engine.factor(), engine.latency()), (Factor::X4, 76));
    engine.set_factor(Factor::X1);
    assert_eq!(
        (engine.chosen_factor(), engine.factor()),
        (Factor::X1, Factor::X2)
    );
    assert_eq!(engine.latency(), 69);
    // It goes on playing after all that.
    for _ in 0..4800 {
        let x = rng.next() - 0.5;
        let (l, r) = engine.process(x, x);
        assert!(l.is_finite() && r.is_finite() && l.abs() <= CEILING);
    }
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
                        settings.mode = rng.next();
                        settings.bp = (i / 4096) % 3 == 0;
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
    let ota: Vec<f64> = [1.0, 2.0, 3.0].iter().map(|&c| at(Model::Ota, c)).collect();
    eprintln!(
        "OTA THD at Character 1 / 2 / 3: {:.3} / {:.3} / {:.3} %",
        100.0 * ota[0],
        100.0 * ota[1],
        100.0 * ota[2]
    );
    assert!(ota[0] > 2.0 * ota[1] && ota[1] > 1.5 * ota[2], "{ota:?}");
    assert_eq!(at(Model::Clean, 1.0), at(Model::Clean, 3.0));
}
