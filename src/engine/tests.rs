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
                    mix: 1.0,
                    rate: FS,
                    low_cut: crate::low_cut::OPEN,
                    tone: crate::tone::OPEN,
                    slope: crate::tone::Slope::Db12,
                    tone_model: ToneModel::Clean,
                    tone_res: 0.0,
                    bass_comp: 0.0,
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
            mix: 1.0,
            rate: FS * effective_factor(factor, model).times() as f64,
            low_cut: crate::low_cut::OPEN,
            tone: crate::tone::OPEN,
            slope: crate::tone::Slope::Db12,
            tone_model: ToneModel::Clean,
            tone_res: 0.0,
            bass_comp: 0.0,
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

/// `Engine::process` as Semla 0.3 had it (commit f215006), word for word: no noise, no Mix.
fn process_of_0_3(engine: &mut Engine, left: f64, right: f64) -> (f64, f64) {
    let drive = engine.drive.advance();
    let output = engine.output.advance();
    let times = engine.factor.times();
    let mut high = [[0.0; 4]; 2];
    for (ch, x) in [left, right].into_iter().enumerate() {
        engine.oversamplers[ch].up(engine.factor, x * drive, &mut high[ch]);
    }
    #[allow(clippy::needless_range_loop)]
    for i in 0..times {
        if engine.cutoff.is_moving() {
            let hz = engine.cutoff.advance();
            for channel in &mut engine.channels {
                channel.set_cutoff(hz);
            }
        }
        let mix = engine.mixer.advance();
        for (ch, channel) in engine.channels.iter_mut().enumerate() {
            high[ch][i] = channel.process(high[ch][i], &mix);
        }
    }
    let gain = output / drive;
    let mut out = [0.0; 2];
    for (ch, y) in out.iter_mut().enumerate() {
        *y = protect(engine.oversamplers[ch].down(engine.factor, &high[ch]) * gain);
    }
    (out[0], out[1])
}

/// Every model at every oversampling.
fn models_and_factors() -> impl Iterator<Item = (Model, Factor)> {
    [Model::Clean, Model::Ota]
        .into_iter()
        .flat_map(|model| Factor::ALL.map(|factor| (model, factor)))
}

fn rms_db(x: &[f64]) -> f64 {
    db(crate::analysis::rms(x))
}

/// The filter wide open: a high-pass at 20 Hz without resonance (flat above, unlike the low-pass
/// at 20 kHz, which is 6 dB down there).
fn open(model: Model) -> Settings {
    Settings {
        cutoff: 20.0,
        mode: 1.0,
        model,
        ..Settings::default()
    }
}

/// At Mix 100 % and Noise 0 % the engine gives 0.3's samples, bit for bit: every model and
/// oversampling, with every setting changing as it plays, loud enough to saturate and to reach
/// the protection.
#[test]
fn all_wet_without_noise_is_0_3_exactly() {
    for (model, factor) in models_and_factors() {
        let mut rng = Lcg(21);
        let mut settings = Settings {
            model,
            ..Settings::default()
        };
        let mut new = Engine::new(FS, factor, settings);
        let mut old = new.clone();
        for block in 0..600 {
            if block % 8 == 0 {
                settings = Settings {
                    cutoff: 20.0 * 1000.0_f64.powf(rng.next()),
                    resonance: rng.next(),
                    mode: rng.next(),
                    bp: rng.next() < 0.3,
                    // (The other model now and then.)
                    model: if rng.next() < 0.8 {
                        model
                    } else if model == Model::Ota {
                        Model::Clean
                    } else {
                        Model::Ota
                    },
                    drive_db: 24.0 * rng.next(),
                    output_db: 24.0 * rng.next() - 12.0,
                    character: 1.0 + 2.0 * rng.next(),
                    noise_mode: if rng.next() < 0.5 {
                        NoiseMode::Follow
                    } else {
                        NoiseMode::Free
                    },
                    ..Settings::default()
                };
            }
            new.set(settings);
            old.set(settings);
            for _ in 0..64 {
                let (l, r) = (4.0 * (rng.next() - 0.5), 2.0 * (rng.next() - 0.5));
                let (a, b) = (process_of_0_3(&mut old, l, r), new.process(l, r));
                assert_eq!(
                    (a.0.to_bits(), a.1.to_bits()),
                    (b.0.to_bits(), b.1.to_bits()),
                    "{model:?} {factor:?} block {block}"
                );
            }
        }
    }
}

/// At Mix 0 % the output is the input, delayed by exactly the latency, bit for bit: with full
/// Drive, resonance and noise (none of which is in the dry signal), and at once after a change of
/// oversampling or model.
#[test]
fn all_dry_is_the_delayed_input_exactly() {
    for (model, factor) in models_and_factors() {
        let mut settings = Settings {
            model,
            mix: 0.0,
            noise: 1.0,
            noise_mode: NoiseMode::Free,
            resonance: 1.0,
            drive_db: 24.0,
            ..Settings::default()
        };
        let mut engine = Engine::new(FS, factor, settings);
        let mut rng = Lcg(3);
        let input: Vec<(f64, f64)> = (0..12_000)
            .map(|_| (3.0 * (rng.next() - 0.5), rng.next() - 0.5))
            .collect();
        let mut latencies = vec![];
        for (i, &(l, r)) in input.iter().enumerate() {
            match i {
                3000 => engine.set_factor(Factor::X4),
                6000 => engine.set_factor(Factor::X1),
                9000 => {
                    settings.model = match model {
                        Model::Clean => Model::Ota,
                        Model::Ota => Model::Clean,
                    };
                    engine.set(settings);
                }
                _ => {}
            }
            let latency = engine.latency() as usize;
            if latencies.last() != Some(&latency) {
                latencies.push(latency);
            }
            let want = if i < latency {
                (0.0, 0.0)
            } else {
                input[i - latency]
            };
            let got = engine.process(l, r);
            assert_eq!(
                (got.0.to_bits(), got.1.to_bits()),
                (want.0.to_bits(), want.1.to_bits()),
                "{model:?} {factor:?} sample {i}"
            );
        }
        // (It did change on the way.)
        assert!(
            latencies.contains(&0) && latencies.contains(&76),
            "{latencies:?}"
        );
    }
}

/// Dry and wet are in phase. Through a filter that is flat, the high-pass at 20 Hz, half of each
/// is flat within 0.1 dB from 500 Hz to 15 kHz: a sample's difference in delay would be a hole
/// (checked: the same sum with the dry one sample off). Through the low-pass at 20 kHz, which
/// itself falls (3.4 dB at 15 kHz at 2×), it is what the theory says within 0.1 dB, never below
/// the wet signal alone.
#[test]
fn dry_and_wet_are_in_phase() {
    let frequencies: Vec<f64> = (1..=30).map(|i| 500.0 * i as f64).collect();
    for (model, factor) in models_and_factors() {
        let gains = |settings| {
            crate::analysis::sines_through_engine_db(settings, factor, FS, &frequencies, 1e-5)
        };
        let flat = gains(Settings {
            mix: 0.5,
            ..open(model)
        });
        let worst = flat.iter().fold(0.0_f64, |m, g| m.max(g.abs()));
        assert!(worst < 0.1, "{model:?} {factor:?}: {flat:?}");

        let low_pass = Settings {
            cutoff: 20_000.0,
            model,
            ..Settings::default()
        };
        let curve = Curve {
            model,
            cutoff: 20_000.0,
            resonance: 0.0,
            mode: 0.0,
            bp: false,
            mix: 0.5,
            rate: FS * effective_factor(factor, model).times() as f64,
            low_cut: crate::low_cut::OPEN,
            tone: crate::tone::OPEN,
            slope: crate::tone::Slope::Db12,
            tone_model: ToneModel::Clean,
            tone_res: 0.0,
            bass_comp: 0.0,
        };
        let wet = gains(low_pass);
        let half = gains(Settings {
            mix: 0.5,
            ..low_pass
        });
        let mut off = 0.0_f64;
        for ((hz, half), wet) in frequencies.iter().zip(&half).zip(&wet) {
            off = off.max((half - curve.db_at(*hz)).abs());
            assert!(
                *half >= wet - 0.01,
                "{model:?} {factor:?} {hz}: {half} under {wet}"
            );
        }
        assert!(off < 0.1, "{model:?} {factor:?}: {off}");
        eprintln!(
            "{model:?} {factor:?}, Mix 50 %: high-pass 20 Hz flat within {worst:.4} dB (500 Hz–15 kHz); \
             low-pass 20 kHz {off:.4} dB from the theory, {:.2} dB at 15 kHz (wet alone {:.2})",
            half[29], wet[29]
        );
    }
    // One sample off would show: at 15 kHz the sum of two equal sines is 5 dB down.
    let one_off = db((PI * 15_000.0 / FS).cos());
    assert!(one_off < -5.0, "{one_off}");
}

/// Noise at 100 %, Free, no input, the filter open: −20 dBFS out, as the mapping says, within
/// 0.5 dB, in every model and oversampling; and so at 25, 50 and 75 %.
#[test]
fn free_noise_has_the_documented_level() {
    let level = |settings: Settings, factor| {
        let mut engine = Engine::new(FS, factor, settings);
        let out: Vec<f64> = (0..3 * FS as usize)
            .map(|_| engine.process(0.0, 0.0).0)
            .skip(FS as usize)
            .collect();
        rms_db(&out)
    };
    for (model, factor) in models_and_factors() {
        for noise in [0.25, 0.5, 0.75, 1.0] {
            let settings = Settings {
                noise,
                noise_mode: NoiseMode::Free,
                ..open(model)
            };
            let (got, want) = (level(settings, factor), db(crate::noise::gain(noise)));
            eprintln!("{model:?} {factor:?} Noise {noise}: {got:.2} dBFS (mapping {want:.2})");
            assert!(
                (got - want).abs() < 0.5,
                "{model:?} {factor:?} {noise}: {got}"
            );
        }
    }
    let low_pass = Settings {
        cutoff: 20_000.0,
        noise: 1.0,
        noise_mode: NoiseMode::Free,
        ..Settings::default()
    };
    eprintln!(
        "(low-pass at 20 kHz, OTA 2×: {:.2} dBFS)",
        level(low_pass, Factor::X2)
    );
}

/// In Follow the noise is silent when the input is (under −120 dBFS: from the start exactly 0,
/// and again after a tone), and heard when there is an input; a channel without input has none.
#[test]
fn following_noise_is_heard_only_with_an_input() {
    for (model, factor) in models_and_factors() {
        let settings = Settings {
            noise: 1.0,
            noise_mode: NoiseMode::Follow,
            ..open(model)
        };
        let mut noisy = Engine::new(FS, factor, settings);
        let mut clean = Engine::new(
            FS,
            factor,
            Settings {
                noise: 0.0,
                ..settings
            },
        );
        let second = FS as usize;
        for _ in 0..second {
            assert_eq!(noisy.process(0.0, 0.0), (0.0, 0.0));
            clean.process(0.0, 0.0);
        }
        // A tone on the left only: what the noise adds there, near the envelope's level.
        let (mut left, mut right) = (vec![], vec![]);
        for i in 0..second {
            let x = 0.5 * (2.0 * PI * 1000.0 * i as f64 / FS).sin();
            let (a, b) = (noisy.process(x, 0.0), clean.process(x, 0.0));
            left.push(a.0 - b.0);
            right.push(a.1);
        }
        let heard = rms_db(&left[second / 2..]);
        assert!(
            (-30.0..-24.0).contains(&heard),
            "{model:?} {factor:?}: {heard}"
        );
        assert!(right.iter().all(|y| *y == 0.0));
        // Silence again: 2 s later it is gone.
        let after: Vec<f64> = (0..3 * second).map(|_| noisy.process(0.0, 0.0).0).collect();
        let silent = after[2 * second..]
            .iter()
            .fold(0.0_f64, |m, y| m.max(y.abs()));
        assert!(db(silent) < -120.0, "{model:?} {factor:?}: {}", db(silent));
        eprintln!(
            "{model:?} {factor:?}, Follow 100 %: {heard:.1} dBFS of noise with a −6 dBFS tone, \
             {:.0} dBFS 2 s after it",
            db(silent)
        );
    }
}

/// The noise on the left and on the right, as they come out, are uncorrelated.
#[test]
fn the_noise_is_uncorrelated_left_and_right() {
    for (model, factor) in models_and_factors() {
        let mut engine = Engine::new(
            FS,
            factor,
            Settings {
                noise: 1.0,
                noise_mode: NoiseMode::Free,
                ..open(model)
            },
        );
        let (mut ll, mut rr, mut lr) = (0.0, 0.0, 0.0);
        for _ in 0..5 * FS as usize {
            let (l, r) = engine.process(0.0, 0.0);
            ll += l * l;
            rr += r * r;
            lr += l * r;
        }
        let correlation = lr / (ll * rr).sqrt();
        eprintln!("{model:?} {factor:?}: correlation {correlation:.4}");
        assert!(correlation.abs() < 0.05, "{correlation}");
    }
}

/// The window's curve with Mix in it is what the engine does at a low level, within 0.1 dB.
#[test]
fn the_curve_with_mix_is_what_the_engine_does() {
    let frequencies = [53.0, 211.0, 499.0, 997.0, 1999.0, 4001.0, 9973.0, 17011.0];
    let mut worst = 0.0_f64;
    for (model, factor) in models_and_factors() {
        for mix in [0.25, 0.5, 0.75] {
            for (cutoff, resonance, mode, bp) in [
                (800.0, 0.8, 0.0, false),
                (2000.0, 0.5, 0.3, false),
                (500.0, 0.9, 1.0, false),
                (1200.0, 0.7, 0.5, false),
                (2000.0, 0.8, 0.0, true),
            ] {
                let settings = Settings {
                    cutoff,
                    resonance,
                    model,
                    mode,
                    bp,
                    mix,
                    ..Settings::default()
                };
                let curve = Curve {
                    model,
                    cutoff,
                    resonance,
                    mode,
                    bp,
                    mix,
                    rate: FS * effective_factor(factor, model).times() as f64,
                    low_cut: crate::low_cut::OPEN,
                    tone: crate::tone::OPEN,
                    slope: crate::tone::Slope::Db12,
                    tone_model: ToneModel::Clean,
                    tone_res: 0.0,
                    bass_comp: 0.0,
                };
                let got = crate::analysis::sines_through_engine_db(
                    settings,
                    factor,
                    FS,
                    &frequencies,
                    1e-5,
                );
                // (And what `measure` prints as the small-signal response.)
                let alone = crate::analysis::measured_curve_db(&curve, &frequencies);
                for ((hz, got), alone) in frequencies.iter().zip(got).zip(alone) {
                    let want = curve.db_at(*hz);
                    let off = (got - want).abs().max((alone - want).abs());
                    assert!(off < 0.1, "{curve:?} {hz} Hz: {got}, {alone} vs {want}");
                    worst = worst.max(off);
                }
            }
        }
    }
    eprintln!("the curve with Mix 25/50/75 %: at most {worst:.4} dB off");
}

/// Mix glides over 20 ms and ends exactly there; a jump of it doesn't click.
#[test]
fn mix_glides_over_20_ms() {
    let steps = (0.02 * FS) as usize;
    // The band-pass far above the tone: nearly all of the output is the dry signal.
    let settings = Settings {
        cutoff: 15_000.0,
        bp: true,
        ..Settings::default()
    };
    let mut engine = Engine::new(FS, Factor::X2, settings);
    let tone = |i: usize| 0.5 * (2.0 * PI * 200.0 * i as f64 / FS).sin();
    for i in 0..4800 {
        engine.process(tone(i), 0.0);
    }
    engine.set(Settings {
        mix: 0.0,
        ..settings
    });
    let out: Vec<f64> = (4800..9600)
        .map(|i| engine.process(tone(i), 0.0).0)
        .collect();
    let steady = 0.5 * 2.0 * PI * 200.0 / FS;
    let biggest = out
        .windows(2)
        .fold(0.0_f64, |m, w| m.max((w[1] - w[0]).abs()));
    assert!(biggest < 1.2 * steady, "{biggest} vs {steady}");
    assert_ne!(out[steps - 2], tone(4800 + steps - 2 - 69));
    for (i, y) in out.iter().enumerate().skip(steps - 1) {
        assert_eq!(*y, tone(4800 + i - 69));
    }
}

/// Free noise at full resonance, Drive and Output: the filter sings by itself, finite and under
/// the ceiling; with the noise off again it dies out.
#[test]
fn noise_makes_a_resonant_filter_sing() {
    for (model, factor) in models_and_factors() {
        for drive_db in [0.0, 24.0] {
            let settings = Settings {
                resonance: 1.0,
                noise: 1.0,
                noise_mode: NoiseMode::Free,
                drive_db,
                output_db: 12.0,
                ..Settings::default()
            };
            let settings = Settings { model, ..settings };
            let mut engine = Engine::new(FS, factor, settings);
            let out: Vec<f64> = (0..FS as usize)
                .map(|_| engine.process(0.0, 0.0).0)
                .collect();
            assert!(out.iter().all(|y| y.is_finite() && y.abs() <= CEILING));
            assert!(
                rms_db(&out) > -40.0,
                "{model:?} {factor:?}: {}",
                rms_db(&out)
            );
            engine.set(Settings {
                noise: 0.0,
                ..settings
            });
            let last = (0..10 * FS as usize)
                .map(|_| engine.process(0.0, 0.0))
                .last();
            assert_eq!(last, Some((0.0, 0.0)), "{model:?} {factor:?}");
        }
    }
}

/// The envelope's settings with a note that stays at the top.
fn held(amount: f64) -> crate::envelope::Settings {
    crate::envelope::Settings {
        amount,
        sustain: 1.0,
        ..Default::default()
    }
}

/// `Engine::process` as Semla 0.4 had it (commit 9082d7b), word for word: no envelope.
fn process_of_0_4(engine: &mut Engine, left: f64, right: f64) -> (f64, f64) {
    let drive = engine.drive.advance();
    let output = engine.output.advance();
    let mix = engine.mix.advance();
    let noise = engine.noise.next([left, right]);
    let latency = engine.latency() as usize;
    let times = engine.factor.times();
    let mut high = [[0.0; 4]; 2];
    let mut dry = [0.0; 2];
    for (ch, x) in [left, right].into_iter().enumerate() {
        dry[ch] = engine.dry[ch].next(x, latency);
        let mut filtered = x * drive;
        if let Some(noise) = noise {
            filtered += noise[ch];
        }
        engine.oversamplers[ch].up(engine.factor, filtered, &mut high[ch]);
    }
    #[allow(clippy::needless_range_loop)]
    for i in 0..times {
        if engine.cutoff.is_moving() {
            let hz = engine.cutoff.advance();
            for channel in &mut engine.channels {
                channel.set_cutoff(hz);
            }
        }
        let outputs = engine.mixer.advance();
        for (ch, channel) in engine.channels.iter_mut().enumerate() {
            high[ch][i] = channel.process(high[ch][i], &outputs);
        }
    }
    let gain = output / drive;
    let mut out = [0.0; 2];
    for (ch, y) in out.iter_mut().enumerate() {
        let wet = engine.oversamplers[ch].down(engine.factor, &high[ch]) * gain;
        *y = protect(if mix == 1.0 {
            wet
        } else if mix == 0.0 {
            dry[ch] * output
        } else {
            (1.0 - mix) * (dry[ch] * output) + mix * wet
        });
    }
    (out[0], out[1])
}

/// With Env Amount and Keytrack at 0 the engine gives 0.4's samples, bit for bit, whatever notes are
/// played and wherever the envelope's other knobs are: every model and oversampling, every other
/// setting changing as it plays.
#[test]
fn without_amount_and_keytrack_it_is_0_4_exactly() {
    for (model, factor) in models_and_factors() {
        let mut rng = Lcg(77);
        let mut settings = Settings {
            model,
            ..Settings::default()
        };
        let mut new = Engine::new(FS, factor, settings);
        let mut old = new.clone();
        for block in 0..600 {
            if block % 8 == 0 {
                let mut chance = |p: f64| rng.next() < p;
                settings = Settings {
                    bp: chance(0.3),
                    model: if chance(0.8) { model } else { Model::Clean },
                    noise_mode: if chance(0.5) {
                        NoiseMode::Follow
                    } else {
                        NoiseMode::Free
                    },
                    envelope: crate::envelope::Settings {
                        trigger: if chance(0.7) {
                            crate::envelope::Trigger::Note
                        } else {
                            crate::envelope::Trigger::Audio
                        },
                        legato: chance(0.5),
                        attack: 0.0005,
                        sustain: rng.next(),
                        velocity: rng.next(),
                        ..Default::default()
                    },
                    cutoff: 20.0 * 1000.0_f64.powf(rng.next()),
                    resonance: rng.next(),
                    mode: rng.next(),
                    drive_db: 24.0 * rng.next(),
                    output_db: 24.0 * rng.next() - 12.0,
                    character: 1.0 + 2.0 * rng.next(),
                    mix: (1.5 * rng.next()).min(1.0),
                    noise: (rng.next() - 0.3).max(0.0),
                    vintage: 0.0,
                    seed: settings.seed + 1,
                    sequencer: Default::default(),
                    ..Settings::default()
                };
            }
            new.set(settings);
            old.set(settings);
            let note = (128.0 * rng.next()) as u8;
            if block % 3 == 0 {
                new.note_on(0, note, rng.next());
            } else if block % 10 == 0 {
                new.all_notes_off();
            }
            for _ in 0..64 {
                let (l, r) = (4.0 * (rng.next() - 0.5), 2.0 * (rng.next() - 0.5));
                let (a, b) = (process_of_0_4(&mut old, l, r), new.process(l, r));
                assert_eq!(
                    (a.0.to_bits(), a.1.to_bits()),
                    (b.0.to_bits(), b.1.to_bits()),
                    "{model:?} {factor:?} block {block}"
                );
            }
        }
    }
}

/// The small-signal response of an engine with `note` held, at most this far (dB) from the theory
/// at `cutoff`.
fn off_from_theory(
    settings: Settings,
    factor: Factor,
    note: u8,
    velocity: f64,
    cutoff: f64,
) -> f64 {
    let mut engine = Engine::new(FS, factor, settings);
    engine.note_on(0, note, velocity);
    engine_off_from_theory(engine, &settings, cutoff, settings.mode)
}

/// The response of `engine` as it is, at most this far (dB) from the theory with the cutoff and Mode
/// there.
fn engine_off_from_theory(engine: Engine, settings: &Settings, cutoff: f64, mode: f64) -> f64 {
    let frequencies = [53.0, 211.0, 499.0, 997.0, 1999.0, 4001.0, 9973.0, 17011.0];
    let factor = engine.chosen_factor();
    let curve = Curve {
        model: settings.model,
        cutoff,
        resonance: settings.resonance,
        mode,
        bp: settings.bp,
        mix: settings.mix,
        rate: FS * effective_factor(factor, settings.model).times() as f64,
        low_cut: crate::low_cut::OPEN,
        tone: crate::tone::OPEN,
        slope: crate::tone::Slope::Db12,
        tone_model: ToneModel::Clean,
        tone_res: 0.0,
        bass_comp: 0.0,
    };
    crate::analysis::sines_through_db(engine, FS, &frequencies, 1e-5)
        .into_iter()
        .zip(frequencies)
        .fold(0.0, |m, (got, hz)| m.max((got - curve.db_at(hz)).abs()))
}

/// At Sustain 100 % the cutoff is Env Amount octaves from the knob's: the response is that of twice,
/// four times and half the cutoff, within 0.1 dB. Keytrack 100 %: C4 gives twice C3's, with every
/// trigger (in an old project only with Note). Velocity
/// 100 %: half the velocity, half the octaves. And it stops at the filter's range.
#[test]
fn the_cutoff_is_where_the_octaves_put_it() {
    use crate::envelope::Trigger;
    let mut worst = 0.0_f64;
    for (model, factor) in models_and_factors() {
        let base = Settings {
            cutoff: 800.0,
            resonance: 0.8,
            model,
            ..Settings::default()
        };
        let amount = |amount| Settings {
            envelope: held(amount),
            ..base
        };
        let track = Settings {
            envelope: crate::envelope::Settings {
                keytrack: 1.0,
                ..held(0.0)
            },
            ..base
        };
        let triggered = |trigger, keytrack_note_only| {
            let mut settings = track;
            settings.envelope.trigger = trigger;
            settings.envelope.keytrack_note_only = keytrack_note_only;
            settings
        };
        let sensitive = Settings {
            envelope: crate::envelope::Settings {
                velocity: 1.0,
                ..held(2.0)
            },
            ..base
        };
        for (settings, note, velocity, cutoff) in [
            (amount(1.0), 60, 1.0, 1600.0),
            (amount(2.0), 60, 0.3, 3200.0),
            (amount(-1.0), 72, 1.0, 400.0),
            (amount(8.0), 60, 1.0, 20_000.0),
            (track, 60, 1.0, 800.0),
            (track, 72, 1.0, 1600.0),
            (track, 48, 1.0, 400.0),
            (triggered(Trigger::Audio, false), 72, 1.0, 1600.0),
            (triggered(Trigger::Seq, false), 48, 1.0, 400.0),
            (triggered(Trigger::Audio, true), 72, 1.0, 800.0),
            (triggered(Trigger::Seq, true), 48, 1.0, 800.0),
            (sensitive, 60, 0.5, 1600.0),
            (sensitive, 60, 1.0, 3200.0),
        ] {
            let off = off_from_theory(settings, factor, note, velocity, cutoff);
            assert!(off < 0.1, "{model:?} {factor:?} {cutoff} Hz: {off}");
            worst = worst.max(off);
        }
    }
    eprintln!("modulated cutoff against the theory at 2×, 4×, ½ …: at most {worst:.4} dB off");
}

/// A note changes nothing before its sample and the sound from that very sample (Clean at 1×, no
/// filters in between); and at 2× and 4× the cutoff moves when the sound of that sample is in the
/// filter: the octaves' delay is half the latency.
#[test]
fn a_note_starts_on_its_sample() {
    let at = 1234;
    for (model, factor) in models_and_factors() {
        let settings = Settings {
            model,
            envelope: held(4.0),
            ..Settings::default()
        };
        let mut plain = Engine::new(FS, factor, settings);
        let mut noted = plain.clone();
        let mut rng = Lcg(9);
        let mut first_different = None;
        let mut first_moved = None;
        for i in 0..3000 {
            if i == at {
                noted.note_on(0, 60, 1.0);
            }
            let x = rng.next() - 0.5;
            let (a, b) = (plain.process(x, x), noted.process(x, x));
            if a != b {
                first_different.get_or_insert(i);
            }
            if noted.octaves != [0.0; 2] {
                first_moved.get_or_insert(i);
            }
            assert_eq!(noted.modulator().octaves() != 0.0, i >= at, "sample {i}");
        }
        let half = noted.latency() as usize / 2;
        // (At 4× three of the filter's samples lie between the frame before the note's and its own,
        // and are already on the line between the two.)
        let between = (noted.factor() == Factor::X4) as usize;
        assert_eq!(
            first_moved,
            Some(at + half - between),
            "{model:?} {factor:?}"
        );
        if noted.factor() == Factor::X1 {
            assert_eq!(first_different, Some(at));
        }
    }
}

/// The attack isn't blurred by the cutoff's 20 ms glide: 0.5 ms after the note the cutoff is all the
/// way up.
#[test]
fn the_attack_goes_past_the_cutoffs_glide() {
    let mut envelope = held(5.0);
    envelope.attack = 0.0005;
    let mut engine = Engine::new(
        FS,
        Factor::X1,
        Settings {
            model: Model::Clean,
            envelope,
            ..Settings::default()
        },
    );
    engine.note_on(0, 60, 1.0);
    let octaves: Vec<f64> = (0..24)
        .map(|_| {
            engine.process(0.0, 0.0);
            engine.octaves[0]
        })
        .collect();
    assert!(octaves[22] < 5.0);
    assert_eq!(octaves[23], 5.0);
}

/// Fast envelopes at the largest amounts, full resonance and Drive, notes on top of each other:
/// every sample finite, under the ceiling and not subnormal, in both triggers; and silence after.
#[test]
fn wild_envelopes_stay_finite() {
    for (model, factor) in models_and_factors() {
        for trigger in [
            crate::envelope::Trigger::Note,
            crate::envelope::Trigger::Audio,
        ] {
            let mut rng = Lcg(4);
            let mut settings = Settings {
                resonance: 1.0,
                model,
                drive_db: 24.0,
                output_db: 12.0,
                character: 1.0,
                ..Settings::default()
            };
            let mut engine = Engine::new(FS, factor, settings);
            let fine = |(l, r): (f64, f64)| {
                for y in [l, r] {
                    assert!(y.is_finite() && y.abs() <= CEILING, "{y}");
                    assert!(y == 0.0 || y.is_normal(), "{y}");
                }
            };
            for block in 0..1500 {
                if block % 10 == 0 {
                    settings.envelope = crate::envelope::Settings {
                        attack: 0.0005,
                        hold: 0.002 * rng.next(),
                        decay: 0.001 + 0.01 * rng.next(),
                        sustain: rng.next(),
                        release: 0.001 + 0.01 * rng.next(),
                        amount: if rng.next() < 0.5 { 8.0 } else { -8.0 },
                        velocity: rng.next(),
                        keytrack: rng.next(),
                        trigger,
                        threshold_db: -20.0,
                        legato: false,
                        ..Default::default()
                    };
                    settings.cutoff = 20.0 * 1000.0_f64.powf(rng.next());
                }
                engine.set(settings);
                let note = (128.0 * rng.next()) as u8;
                if rng.next() < 0.7 {
                    engine.note_on(0, note, rng.next());
                } else {
                    engine.all_notes_off();
                }
                let loud = (block / 20 % 2) as f64;
                for _ in 0..64 {
                    let x = 2.0 * loud * (rng.next() - 0.5);
                    fine(engine.process(x, -x));
                }
            }
            engine.all_notes_off();
            // (From wherever it was to a cutoff where full resonance dies out in seconds.)
            settings.cutoff = 5000.0;
            settings.envelope.keytrack = 0.0;
            engine.set(settings);
            for _ in 0..5 * FS as usize {
                fine(engine.process(0.0, 0.0));
            }
            assert_eq!(engine.process(0.0, 0.0), (0.0, 0.0), "{model:?} {factor:?}");
            assert_eq!(
                engine.modulator().envelope().stage(),
                crate::envelope::Stage::Idle
            );
        }
    }
}

/// No clicks at notes: what a note adds above 8 kHz to a 110 Hz sine (a step would add a lot
/// there), for a soft attack, notes over each other with other velocities and pitches, and the
/// release, is far under what a step of the cutoff itself gives.
#[test]
fn notes_dont_click() {
    for (model, factor) in models_and_factors() {
        for mode in [0.0, 1.0] {
            let settings = Settings {
                cutoff: 200.0,
                resonance: 0.3,
                model,
                mode,
                envelope: crate::envelope::Settings {
                    attack: 0.005,
                    decay: 0.1,
                    sustain: 0.5,
                    release: 0.05,
                    amount: 3.0,
                    velocity: 1.0,
                    keytrack: 1.0,
                    ..Default::default()
                },
                ..Settings::default()
            };
            // The largest sample of the output through a steep high-pass (8 kHz, four poles).
            let highs = |smooth: bool| {
                let mut engine = Engine::new(FS, factor, settings);
                let mut filters = [(); 2].map(|_| {
                    let mut filter = crate::filter::Svf::new(FS);
                    filter.set_cutoff(8000.0);
                    filter.set_type(FilterType::Highpass);
                    filter.reset();
                    filter
                });
                let mut largest = 0.0_f64;
                for i in 0..48_000 {
                    if i >= 12_000 && i % 2400 == 0 {
                        let n = (i - 12_000) / 2400;
                        let (note, velocity) =
                            (48 + (n * 7 % 24) as u8, 0.3 + 0.1 * (n % 7) as f64);
                        match n % 4 {
                            3 => engine.all_notes_off(),
                            _ => engine.note_on(0, note, velocity),
                        }
                        if !smooth {
                            // The same cutoffs without any smoothing.
                            engine.modulator.jump();
                        }
                    }
                    let x = 0.25 * (2.0 * PI * 110.0 * i as f64 / FS).sin();
                    let mut y = engine.process(x, x).0;
                    for filter in &mut filters {
                        y = filter.process(y);
                    }
                    // (After the tone's own start.)
                    if i > 6000 {
                        largest = largest.max(y.abs());
                    }
                }
                largest
            };
            let (smooth, steps) = (highs(true), highs(false));
            eprintln!(
                "{model:?} {factor:?} Mode {mode}: {:.1} dBFS over 8 kHz at notes ({:.1} with steps)",
                db(smooth),
                db(steps)
            );
            assert!(
                smooth < 0.5 * steps,
                "{model:?} {factor:?}: {smooth} {steps}"
            );
            assert!(db(smooth) < -50.0, "{model:?} {factor:?}: {}", db(smooth));
        }
    }
}

/// `Engine::process` as Semla 0.5 had it (commit eef43cc), word for word (but that the octaves the
/// filters have are kept per channel now): no Vintage.
fn process_of_0_5(engine: &mut Engine, left: f64, right: f64) -> (f64, f64) {
    let drive = engine.drive.advance();
    let output = engine.output.advance();
    let mix = engine.mix.advance();
    let noise = engine.noise.next([left, right]);
    engine.modulator.advance([left, right]);
    let latency = engine.latency() as usize;
    let times = engine.factor.times();
    let way_in = latency * times / 2;
    let mut high = [[0.0; 4]; 2];
    let mut dry = [0.0; 2];
    for (ch, x) in [left, right].into_iter().enumerate() {
        dry[ch] = engine.dry[ch].next(x, latency);
        let mut filtered = x * drive;
        if let Some(noise) = noise {
            filtered += noise[ch];
        }
        engine.oversamplers[ch].up(engine.factor, filtered, &mut high[ch]);
    }
    #[allow(clippy::needless_range_loop)]
    for i in 0..times {
        let octaves = engine
            .modulator
            .octaves_before(way_in - i.min(way_in), times);
        if engine.cutoff.is_moving() || octaves != engine.octaves[0] {
            engine.octaves = [octaves; 2];
            let hz = modulated_cutoff(engine.cutoff.advance(), octaves);
            for channel in &mut engine.channels {
                channel.set_cutoff(hz);
            }
        }
        let outputs = engine.mixer.advance();
        for (ch, channel) in engine.channels.iter_mut().enumerate() {
            high[ch][i] = channel.process(high[ch][i], &outputs);
        }
    }
    let gain = output / drive;
    let mut out = [0.0; 2];
    for (ch, y) in out.iter_mut().enumerate() {
        let wet = engine.oversamplers[ch].down(engine.factor, &high[ch]) * gain;
        *y = protect(if mix == 1.0 {
            wet
        } else if mix == 0.0 {
            dry[ch] * output
        } else {
            (1.0 - mix) * (dry[ch] * output) + mix * wet
        });
    }
    (out[0], out[1])
}

/// At Vintage 0 the engine gives 0.5's samples, bit for bit, whatever the unit is (and while it
/// changes), with the envelope and Keytrack moving the cutoff and without notes; and left and right
/// are the same for the same input.
#[test]
fn at_vintage_0_it_is_0_5_exactly() {
    for (model, factor) in models_and_factors() {
        for notes in [false, true] {
            let mut rng = Lcg(19);
            let mut settings = Settings {
                model,
                ..Settings::default()
            };
            let mut new = Engine::new(FS, factor, settings);
            let mut old = new.clone();
            for block in 0..500 {
                if block % 8 == 0 {
                    let mut chance = |p: f64| rng.next() < p;
                    settings = Settings {
                        bp: chance(0.3),
                        model: if chance(0.8) { model } else { Model::Clean },
                        noise_mode: NoiseMode::Follow,
                        envelope: crate::envelope::Settings {
                            trigger: if chance(0.7) {
                                crate::envelope::Trigger::Note
                            } else {
                                crate::envelope::Trigger::Audio
                            },
                            legato: chance(0.5),
                            attack: 0.002,
                            decay: 0.05,
                            sustain: rng.next(),
                            amount: 16.0 * rng.next() - 8.0,
                            velocity: rng.next(),
                            keytrack: rng.next(),
                            ..Default::default()
                        },
                        cutoff: 20.0 * 1000.0_f64.powf(rng.next()),
                        resonance: rng.next(),
                        mode: rng.next(),
                        drive_db: 24.0 * rng.next(),
                        output_db: 24.0 * rng.next() - 12.0,
                        character: 1.0 + 2.0 * rng.next(),
                        mix: (1.5 * rng.next()).min(1.0),
                        noise: 0.0,
                        vintage: 0.0,
                        seed: (1e6 * rng.next()) as u32,
                        sequencer: Default::default(),
                        ..Settings::default()
                    };
                }
                new.set(settings);
                old.set(settings);
                if notes {
                    let (note, velocity) = ((128.0 * rng.next()) as u8, rng.next());
                    for engine in [&mut new, &mut old] {
                        if block % 3 == 0 {
                            engine.note_on(0, note, velocity);
                        } else if block % 10 == 0 {
                            engine.all_notes_off();
                        }
                    }
                }
                for _ in 0..64 {
                    let x = 4.0 * (rng.next() - 0.5);
                    let (a, b) = (process_of_0_5(&mut old, x, x), new.process(x, x));
                    assert_eq!(
                        (a.0.to_bits(), a.1.to_bits()),
                        (b.0.to_bits(), b.1.to_bits()),
                        "{model:?} {factor:?} block {block}"
                    );
                    assert_eq!(b.0.to_bits(), b.1.to_bits(), "left and right");
                }
            }
        }
    }
}

fn vintage(amount: f64, seed: u32) -> Settings {
    Settings {
        vintage: amount,
        seed,
        ..Settings::default()
    }
}

/// Each channel's cutoff, damping and Character are the knobs' with its drift and tolerances: its
/// small-signal response is the theory's for those, and the two channels differ.
#[test]
fn each_channel_is_the_unit_the_seed_says() {
    use crate::vintage::{tolerances, CHARACTER_TOLERANCE, DAMPING_TOLERANCE};
    let frequencies = [211.0, 499.0, 751.0, 997.0, 1201.0, 1999.0, 4001.0];
    for (model, factor) in models_and_factors() {
        for (seed, amount) in [(1, 1.0), (2, 0.5), (77, 1.0)] {
            let settings = Settings {
                model,
                resonance: 0.8,
                ..vintage(amount, seed)
            };
            let mut engine = Engine::new(FS, factor, settings);
            let unit = tolerances(seed);
            let mut worst = 0.0_f64;
            let mut peaks = [[0.0; 2]; 2];
            // A second of steady tones; the drift moves meanwhile by less than 0.02 octaves, so the
            // theory is taken at the middle of it.
            let (settle, n) = (24_000, 48_000);
            let mut out = [vec![], vec![]];
            let mut octaves = [0.0; 2];
            for i in 0..settle + n {
                let x: f64 = frequencies
                    .iter()
                    .map(|hz| 1e-5 * (2.0 * PI * hz * i as f64 / FS).sin())
                    .sum();
                let (l, r) = engine.process(x, x);
                if i == settle + n / 2 {
                    octaves = engine.vintage().offsets().map(|o| o.octaves);
                }
                if i >= settle {
                    out[0].push(l);
                    out[1].push(r);
                }
            }
            for ch in 0..2 {
                let offsets = engine.vintage().offsets()[ch];
                let want = 1.0 + amount * DAMPING_TOLERANCE * unit[ch].damping;
                assert!((offsets.damping - want).abs() < 1e-12);
                let want = 1.0 + amount * CHARACTER_TOLERANCE * unit[ch].character;
                assert!((offsets.character - want).abs() < 1e-12);
                let curve = Curve {
                    model,
                    cutoff: settings.cutoff * octaves[ch].exp2(),
                    resonance: 1.0 - (1.0 - settings.resonance) * offsets.damping,
                    mode: 0.0,
                    bp: false,
                    mix: 1.0,
                    rate: FS * engine.factor().times() as f64,
                    low_cut: crate::low_cut::OPEN,
                    tone: crate::tone::OPEN,
                    slope: crate::tone::Slope::Db12,
                    tone_model: ToneModel::Clean,
                    tone_res: 0.0,
                    bass_comp: 0.0,
                };
                let spectrum = crate::analysis::Spectrum::of(&out[ch], FS);
                for &hz in &frequencies {
                    let measured = db(spectrum.amplitude_at(hz) * 2.0 / n as f64 / 1e-5);
                    worst = worst.max((measured - curve.db_at(hz)).abs());
                    if hz == 997.0 {
                        peaks[ch] = [measured, offsets.octaves];
                    }
                }
            }
            eprintln!(
                "{model:?} {factor:?} seed {seed} at {amount}: {worst:.3} dB from the theory; L {:.2} dB {:+.4} oct, R {:.2} dB {:+.4} oct",
                peaks[0][0], peaks[0][1], peaks[1][0], peaks[1][1]
            );
            assert!(worst < 0.1, "{model:?} {factor:?}: {worst}");
            assert!(
                (peaks[0][0] - peaks[1][0]).abs() > 0.01,
                "left and right differ"
            );
        }
    }
}

/// The same seed: the same samples, from a new engine, after a reset and at any block size; another
/// seed: others.
#[test]
fn the_seed_decides_every_sample() {
    let play = |engine: &mut Engine, settings: Settings, block: usize| -> Vec<(u64, u64)> {
        let mut rng = Lcg(5);
        (0..72_000)
            .map(|i| {
                if i % block == 0 {
                    engine.set(settings);
                }
                let x = rng.next() - 0.5;
                let (l, r) = engine.process(x, x);
                (l.to_bits(), r.to_bits())
            })
            .collect()
    };
    for (model, factor) in models_and_factors() {
        let settings = Settings {
            model,
            resonance: 0.9,
            drive_db: 6.0,
            ..vintage(0.7, 4711)
        };
        let mut engine = Engine::new(FS, factor, settings);
        let first = play(&mut engine, settings, 64);
        engine.reset();
        assert!(first == play(&mut engine, settings, 64), "after a reset");
        let mut again = Engine::new(FS, factor, settings);
        assert!(first == play(&mut again, settings, 480), "a new engine");
        let other = Settings {
            seed: 4712,
            ..settings
        };
        // Set to the seed before it starts, as a project loaded.
        engine.set(other);
        engine.reset();
        let others = play(&mut engine, other, 64);
        assert!(first != others, "another seed");
        assert!(others == play(&mut Engine::new(FS, factor, other), other, 64));
    }
}

/// No clicks at Vintage 100 %, while it plays, when the unit changes and when the knob is turned:
/// what there is over 8 kHz in a 110 Hz sine, and the largest bend of the output (its second
/// difference) next to the sine's own.
#[test]
fn vintage_doesnt_click() {
    for (model, factor) in models_and_factors() {
        for mode in [0.0, 1.0] {
            let highs = |amount: f64, changes: bool, steps: bool| {
                let mut settings = Settings {
                    cutoff: 200.0,
                    resonance: 0.5,
                    model,
                    mode,
                    ..vintage(amount, 1)
                };
                let mut engine = Engine::new(FS, factor, settings);
                let mut filters = [(); 2].map(|_| {
                    let mut filter = crate::filter::Svf::new(FS);
                    filter.set_cutoff(8000.0);
                    filter.set_type(FilterType::Highpass);
                    filter.reset();
                    filter
                });
                let (mut largest, mut bend, mut last) = (0.0_f64, 0.0_f64, [0.0; 2]);
                for i in 0..144_000 {
                    if changes && i >= 12_000 && i % 4800 == 0 {
                        settings.seed += 1;
                        if i % 14_400 == 0 {
                            settings.vintage = 1.0 - settings.vintage;
                        }
                        engine.set(settings);
                        if steps {
                            // The same without the glide.
                            engine.vintage.jump();
                            engine.set_channels();
                        }
                    }
                    let x = 0.25 * (2.0 * PI * 110.0 * i as f64 / FS).sin();
                    let y = engine.process(x, x).1;
                    let mut high = y;
                    for filter in &mut filters {
                        high = filter.process(high);
                    }
                    if i > 6000 {
                        largest = largest.max(high.abs());
                        bend = bend.max((y - 2.0 * last[0] + last[1]).abs());
                    }
                    last = [y, last[0]];
                }
                (db(largest), bend)
            };
            let none = highs(0.0, false, false);
            let drifting = highs(1.0, false, false);
            let changing = highs(1.0, true, false);
            let jumping = highs(1.0, true, true);
            eprintln!(
                "{model:?} {factor:?} Mode {mode}, over 8 kHz: {:.1} dBFS at 0 %, {:.1} at 100 %, {:.1} with new units, {:.1} if they jumped; bend ×{:.3}, ×{:.3}",
                none.0, drifting.0, changing.0, jumping.0, drifting.1 / none.1, changing.1 / none.1
            );
            assert!(drifting.0 < -90.0 && changing.0 < -70.0);
            assert!(changing.0 < jumping.0 - 6.0);
            assert!(drifting.1 < 1.25 * none.1 && changing.1 < 1.4 * none.1);
        }
    }
}

/// Everything at once: Vintage at 100 % and turned, new units, full resonance and Drive, ±8 octaves
/// of envelope: finite, under the ceiling, no subnormal numbers; and then silence, exactly.
#[test]
fn wild_vintage_stays_finite() {
    for (model, factor) in models_and_factors() {
        let mut rng = Lcg(8);
        let mut settings = Settings {
            resonance: 1.0,
            model,
            drive_db: 24.0,
            output_db: 12.0,
            character: 1.0,
            ..vintage(1.0, 1)
        };
        let mut engine = Engine::new(FS, factor, settings);
        let fine = |(l, r): (f64, f64)| {
            for y in [l, r] {
                assert!(y.is_finite() && y.abs() <= CEILING, "{y}");
                assert!(y == 0.0 || y.is_normal(), "{y}");
            }
        };
        for block in 0..3000 {
            if block % 10 == 0 {
                settings.seed = (1e9 * rng.next()) as u32;
                settings.vintage = if rng.next() < 0.7 { 1.0 } else { rng.next() };
                settings.cutoff = 20.0 * 1000.0_f64.powf(rng.next());
                settings.envelope = crate::envelope::Settings {
                    attack: 0.0005,
                    decay: 0.001 + 0.01 * rng.next(),
                    sustain: rng.next(),
                    release: 0.001 + 0.01 * rng.next(),
                    amount: if rng.next() < 0.5 { 8.0 } else { -8.0 },
                    keytrack: rng.next(),
                    ..Default::default()
                };
            }
            engine.set(settings);
            if rng.next() < 0.5 {
                engine.note_on(0, (128.0 * rng.next()) as u8, rng.next());
            } else {
                engine.all_notes_off();
            }
            let loud = (block / 20 % 2) as f64;
            for _ in 0..64 {
                let x = 2.0 * loud * (rng.next() - 0.5);
                fine(engine.process(x, -x));
            }
        }
        engine.all_notes_off();
        settings.cutoff = 5000.0;
        settings.envelope.keytrack = 0.0;
        settings.vintage = 1.0;
        engine.set(settings);
        for _ in 0..8 * FS as usize {
            fine(engine.process(0.0, 0.0));
        }
        assert_eq!(engine.process(0.0, 0.0), (0.0, 0.0), "{model:?} {factor:?}");
    }
}

fn engine_offsets(seed: u32) -> [Offsets; 2] {
    *Vintage::new(FS, 1.0, seed).offsets()
}

/// The resonance's tolerance is on the damping R: left and right differ as much in their peaks, in
/// dB, wherever the Resonance knob is, at its top too. Measured on the channels' own filters as the
/// engine has set them (an impulse, the cutoff held at 1 kHz so that the drift isn't in it), on the
/// band-pass, whose top is 1/(2R): the unit with the largest difference of 100 000, and seed 1.
#[test]
fn the_peaks_differ_as_much_at_every_resonance() {
    let difference = |seed: u32| {
        let [l, r] = crate::vintage::tolerances(seed);
        l.damping - r.damping
    };
    let widest = (0..100_000)
        .max_by(|&a, &b| difference(a).abs().total_cmp(&difference(b).abs()))
        .unwrap();
    for (model, factor) in [(Model::Clean, Factor::X1), (Model::Ota, Factor::X2)] {
        for seed in [widest, 1] {
            let mut differences = vec![];
            for resonance in [0.0, 0.5, 0.9, 0.99, 1.0] {
                let settings = Settings {
                    model,
                    resonance,
                    ..vintage(1.0, seed)
                };
                let engine = Engine::new(FS, factor, settings);
                let rate = FS * factor.times() as f64;
                let peaks = engine.channels.clone().map(|mut channel| {
                    channel.set_cutoff(1000.0);
                    let mix = Mix::new(0.0, 1.0);
                    let response: Vec<f64> = (0..rate as usize)
                        .map(|i| channel.process(if i == 0 { 1e-6 } else { 0.0 }, &mix) * 1e6)
                        .collect();
                    db(crate::analysis::Spectrum::of(&response, rate).amplitude_at(1000.0))
                });
                eprintln!(
                    "{model:?} seed {seed} ({:+.3}), Resonance {resonance}: L {:.3} dB, R {:.3} dB, difference {:.3} dB",
                    difference(seed), peaks[0], peaks[1], peaks[0] - peaks[1]
                );
                differences.push(peaks[0] - peaks[1]);
            }
            // What the two dampings come to, the same at each.
            let [l, r] = engine_offsets(seed);
            for difference in differences {
                assert!(
                    (difference - db(r.damping / l.damping)).abs() < 1e-3,
                    "{difference}"
                );
                assert!(difference.abs() < 0.35, "±2 % each way: {difference}");
            }
        }
    }
}

/// `Engine::process` as Semla 0.6 had it (commit 658d17b), word for word: no sequencer.
fn process_of_0_6(engine: &mut Engine, left: f64, right: f64) -> (f64, f64) {
    let drive = engine.drive.advance();
    let output = engine.output.advance();
    let mix = engine.mix.advance();
    let noise = engine.noise.next([left, right]);
    engine.modulator.advance([left, right]);
    if engine.vintage.advance() {
        engine.set_channels();
    }
    let [left_offset, right_offset] = engine.vintage.offsets().map(|o| o.octaves);
    let latency = engine.latency() as usize;
    let times = engine.factor.times();
    // The way into the filter: half the latency, in samples at the filter's rate.
    let way_in = latency * times / 2;
    let mut high = [[0.0; 4]; 2];
    let mut dry = [0.0; 2];
    for (ch, x) in [left, right].into_iter().enumerate() {
        dry[ch] = engine.dry[ch].next(x, latency);
        let mut filtered = x * drive;
        if let Some(noise) = noise {
            filtered += noise[ch];
        }
        engine.oversamplers[ch].up(engine.factor, filtered, &mut high[ch]);
    }
    // (Sample by sample across both channels: the cutoff's glide is shared.)
    #[allow(clippy::needless_range_loop)]
    for i in 0..times {
        // (The envelope's are the sound's, so they wait for it; the drift is too slow to matter.)
        let octaves = engine
            .modulator
            .octaves_before(way_in - i.min(way_in), times);
        let octaves = [octaves + left_offset, octaves + right_offset];
        if engine.cutoff.is_moving() || octaves != engine.octaves {
            engine.octaves = octaves;
            let hz = engine.cutoff.advance();
            for (channel, octaves) in engine.channels.iter_mut().zip(octaves) {
                channel.set_cutoff(modulated_cutoff(hz, octaves));
            }
        }
        let outputs = engine.mixer.advance();
        for (ch, channel) in engine.channels.iter_mut().enumerate() {
            high[ch][i] = channel.process(high[ch][i], &outputs);
        }
    }
    let gain = output / drive;
    let mut out = [0.0; 2];
    for (ch, y) in out.iter_mut().enumerate() {
        // (Output is in both terms, which is the same as after the sum: so that at Mix 1 this is
        // the wet signal alone, and at Mix 0 the dry one, to the last bit.)
        let wet = engine.oversamplers[ch].down(engine.factor, &high[ch]) * gain;
        *y = protect(if mix == 1.0 {
            wet
        } else if mix == 0.0 {
            dry[ch] * output
        } else {
            (1.0 - mix) * (dry[ch] * output) + mix * wet
        });
    }
    (out[0], out[1])
}

/// With Seq off, whatever its other settings and the pattern are, the engine gives 0.6's samples, bit
/// for bit, while the host plays and stops, with notes and without; and so it does with Seq on while
/// the host is stopped, and with an empty pattern.
#[test]
fn without_the_sequencer_it_is_0_6_exactly() {
    use crate::sequencer::{Pattern, Rate, Transport};
    for (model, factor) in models_and_factors() {
        for notes in [false, true] {
            let mut rng = Lcg(31);
            let mut settings = Settings {
                model,
                ..Settings::default()
            };
            let mut new = Engine::new(FS, factor, settings);
            let mut old = new.clone();
            let mut plays = false;
            for block in 0..500 {
                if block % 8 == 0 {
                    let mut chance = |p: f64| rng.next() < p;
                    plays = chance(0.6);
                    // Off; or on, but stopped, or empty.
                    let on = chance(0.5);
                    let empty = on && plays;
                    settings = Settings {
                        bp: chance(0.3),
                        model: if chance(0.8) { model } else { Model::Clean },
                        envelope: crate::envelope::Settings {
                            trigger: if chance(0.7) {
                                crate::envelope::Trigger::Note
                            } else {
                                crate::envelope::Trigger::Audio
                            },
                            legato: chance(0.5),
                            decay: 0.05,
                            sustain: rng.next(),
                            amount: 16.0 * rng.next() - 8.0,
                            keytrack: rng.next(),
                            ..Default::default()
                        },
                        cutoff: 20.0 * 1000.0_f64.powf(rng.next()),
                        resonance: rng.next(),
                        mode: rng.next(),
                        drive_db: 24.0 * rng.next(),
                        mix: (1.5 * rng.next()).min(1.0),
                        noise: (rng.next() - 0.5).max(0.0),
                        vintage: (2.0 * rng.next() - 1.0).max(0.0),
                        seed: (1e6 * rng.next()) as u32,
                        sequencer: crate::sequencer::Settings {
                            on,
                            rate: Rate::ALL[(6.0 * rng.next()) as usize],
                            length: 1 + (16.0 * rng.next()) as usize,
                            swing: 0.5 + 0.25 * rng.next(),
                            smooth: rng.next(),
                            pattern: if empty {
                                Pattern::default()
                            } else {
                                wild_pattern(&mut rng)
                            },
                            ..Default::default()
                        },
                        ..Settings::default()
                    };
                }
                new.set(settings);
                old.set(settings);
                new.transport(plays.then_some(Transport {
                    beats: block as f64 * 64.0 / 24_000.0,
                    tempo: 120.0,
                    loop_range: None,
                }));
                if notes {
                    let (note, velocity) = ((128.0 * rng.next()) as u8, rng.next());
                    for engine in [&mut new, &mut old] {
                        match block % 10 {
                            0 | 3 | 6 => engine.note_on(0, note, velocity),
                            9 => engine.all_notes_off(),
                            _ => {}
                        }
                    }
                }
                for _ in 0..64 {
                    let (l, r) = (4.0 * (rng.next() - 0.5), 4.0 * (rng.next() - 0.5));
                    let (a, b) = (process_of_0_6(&mut old, l, r), new.process(l, r));
                    assert_eq!(
                        (a.0.to_bits(), a.1.to_bits()),
                        (b.0.to_bits(), b.1.to_bits()),
                        "{model:?} {factor:?} block {block}"
                    );
                }
            }
        }
    }
}

/// A pattern with everything in it.
fn wild_pattern(rng: &mut Lcg) -> crate::sequencer::Pattern {
    crate::sequencer::Pattern {
        gates: [(); 16].map(|_| rng.next() < 0.6),
        cutoff: [(); 16].map(|_| 8.0 * rng.next() as f32 - 4.0),
        mode: [(); 16].map(|_| (rng.next() < 0.7).then_some(rng.next() as f32)),
    }
}

/// The host at `beats`, at 120 BPM.
fn host_at(beats: f64) -> Option<crate::sequencer::Transport> {
    Some(crate::sequencer::Transport {
        beats,
        tempo: 120.0,
        loop_range: None,
    })
}

/// The Cutoff row at Depth 100 %: a step with +1, +2 or −1 octaves gives the response of twice, four
/// times or half the cutoff, within 0.1 dB, and at 50 % half the octaves; the Mode row that of its
/// Mode, whatever the knob is, and of the knob where it has none.
#[test]
fn the_rows_put_the_cutoff_and_mode_where_they_say() {
    let mut worst = 0.0_f64;
    for (model, factor) in models_and_factors() {
        let mut pattern = crate::sequencer::Pattern::default();
        pattern.cutoff[..4].copy_from_slice(&[1.0, 2.0, -1.0, 0.0]);
        pattern.mode[..6].copy_from_slice(&[None, None, None, Some(0.5), Some(1.0), Some(0.25)]);
        for (step, depth, cutoff, mode) in [
            (0, 1.0, 1600.0, 0.1),
            (1, 1.0, 3200.0, 0.1),
            (2, 1.0, 400.0, 0.1),
            (1, 0.5, 1600.0, 0.1),
            (3, 1.0, 800.0, 0.5),
            (4, 1.0, 800.0, 1.0),
            (5, 0.5, 800.0, 0.175),
        ] {
            let settings = Settings {
                cutoff: 800.0,
                resonance: 0.8,
                mode: 0.1,
                model,
                sequencer: crate::sequencer::Settings {
                    on: true,
                    rate: crate::sequencer::Rate::Quarter,
                    cutoff_depth: depth,
                    mode_depth: depth,
                    pattern,
                    ..Default::default()
                },
                ..Settings::default()
            };
            let mut engine = Engine::new(FS, factor, settings);
            // (At 10 BPM a step is 6 seconds: room to measure in.)
            engine.transport(Some(crate::sequencer::Transport {
                beats: step as f64,
                tempo: 10.0,
                loop_range: None,
            }));
            let off = engine_off_from_theory(engine, &settings, cutoff, mode);
            assert!(off < 0.1, "{model:?} {factor:?} step {step}: {off}");
            worst = worst.max(off);
        }
    }
    eprintln!("the rows against the theory: at most {worst:.4} dB off");
}

/// With the trigger Seq the gates start the envelope, each on its step's sample, as a note there
/// would; notes and the sound don't, and with the other triggers the gates don't. With BP on the Mode
/// row does nothing.
#[test]
fn the_gates_start_the_envelope_only_with_the_trigger_seq() {
    use crate::envelope::{Stage, Trigger};
    let mut pattern = crate::sequencer::Pattern::default();
    for step in [0, 3, 6, 7] {
        pattern.gates[step] = true;
    }
    for (model, factor) in models_and_factors() {
        let with = |trigger| Settings {
            model,
            envelope: crate::envelope::Settings {
                trigger,
                // (As in an old project: else the notes below move Keytrack, as they should.)
                keytrack: 1.0,
                keytrack_note_only: true,
                ..held(3.0)
            },
            sequencer: crate::sequencer::Settings {
                on: true,
                length: 8,
                pattern,
                ..Default::default()
            },
            ..Settings::default()
        };
        let mut engine = Engine::new(FS, factor, with(Trigger::Seq));
        // The same gates as notes (C3, so Keytrack adds nothing), without the sequencer.
        let mut noted = Engine::new(
            FS,
            factor,
            Settings {
                sequencer: Default::default(),
                ..with(Trigger::Note)
            },
        );
        let mut rng = Lcg(2);
        let mut starts = 0;
        for i in 0..96_000_usize {
            if i % 480 == 0 {
                engine.transport(host_at(i as f64 / 24_000.0));
                // (These do nothing.)
                engine.note_on(0, 80, 1.0);
                engine.all_notes_off();
            }
            let (step, at) = (i / 6000 % 8, i % 6000);
            if pattern.gates[step] && at == 0 {
                noted.note_on(0, 60, 1.0);
                starts += 1;
            } else if pattern.gates[step] && at == 3000 {
                noted.note_off(0, 60);
            }
            let x = rng.next() - 0.5;
            assert_eq!(
                engine.process(x, -x),
                noted.process(x, -x),
                "{model:?} {factor:?} {i}"
            );
        }
        assert_eq!(starts, 8);
        for trigger in [Trigger::Note, Trigger::Audio] {
            let mut engine = Engine::new(FS, factor, with(trigger));
            engine.transport(host_at(0.0));
            for _ in 0..20_000 {
                engine.process(0.0, 0.0);
                assert_eq!(engine.modulator().envelope().stage(), Stage::Idle);
            }
        }
        // BP on: the Mode row changes nothing.
        let mut bp = with(Trigger::Seq);
        bp.bp = true;
        let mut plain = Engine::new(FS, factor, bp);
        bp.sequencer.pattern.mode = [Some(0.9); 16];
        let mut rows = Engine::new(FS, factor, bp);
        plain.transport(host_at(0.0));
        rows.transport(host_at(0.0));
        for _ in 0..20_000 {
            let x = rng.next() - 0.5;
            assert_eq!(plain.process(x, x), rows.process(x, x));
        }
    }
}

/// The host stops in the middle of it all: the envelope is let go and falls to nothing, the rows go
/// back, and once the filter has rung out it is bit for bit an engine that never had a sequencer.
#[test]
fn after_a_stop_nothing_hangs_on() {
    use crate::envelope::Stage;
    let mut rng = Lcg(12);
    for (model, factor) in models_and_factors() {
        let settings = Settings {
            model,
            resonance: 0.5,
            mode: 0.3,
            envelope: crate::envelope::Settings {
                trigger: crate::envelope::Trigger::Seq,
                release: 0.05,
                ..held(3.0)
            },
            sequencer: crate::sequencer::Settings {
                on: true,
                gate: 1.0,
                smooth: 0.7,
                pattern: crate::sequencer::Pattern {
                    gates: [true; 16],
                    cutoff: [(); 16].map(|_| 8.0 * rng.next() as f32 - 4.0),
                    mode: [(); 16].map(|_| Some(rng.next() as f32)),
                },
                ..Default::default()
            },
            ..Settings::default()
        };
        let mut engine = Engine::new(FS, factor, settings);
        let mut plain = engine.clone();
        engine.transport(host_at(0.0));
        for _ in 0..40_000 {
            engine.process(rng.next() - 0.5, 0.0);
        }
        assert_ne!(engine.modulator().envelope().stage(), Stage::Idle);
        assert!(engine.sequencer().is_open() && engine.octaves() != 0.0);
        engine.transport(None);
        engine.process(0.0, 0.0);
        assert_eq!(engine.modulator().envelope().stage(), Stage::Release);
        for _ in 0..FS as usize {
            engine.process(0.0, 0.0);
        }
        assert_eq!(engine.modulator().envelope().stage(), Stage::Idle);
        assert!(engine.sequencer().is_idle() && !engine.sequencer().is_open());
        assert_eq!((engine.octaves(), engine.octaves), (0.0, [0.0; 2]));
        // (Until the last of the ringing is gone, which stops dead under the smallest numbers.)
        while engine.process(0.0, 0.0) != (0.0, 0.0) {}
        for _ in 0..FS as usize {
            engine.process(0.0, 0.0);
        }
        for _ in 0..20_000 {
            let x = rng.next() - 0.5;
            assert_eq!(
                engine.process(x, -x),
                plain.process(x, -x),
                "{model:?} {factor:?}"
            );
        }
    }
}

/// No clicks where the rows jump (Smooth 0) or glide: what they add above 8 kHz to a 110 Hz sine is
/// far under what the same steps without the 1 ms glide give.
#[test]
fn the_rows_dont_click() {
    for (model, factor) in models_and_factors() {
        let mut cutoff = crate::sequencer::Pattern::default();
        let mut mode = crate::sequencer::Pattern::default();
        for i in 0..16 {
            cutoff.cutoff[i] = [0.0, 3.0, -1.0, 4.0, 1.0][i % 5];
            mode.mode[i] = [Some(0.0), Some(1.0), None, Some(0.5), Some(1.0)][i % 5];
        }
        for (row, pattern) in [("Cutoff", cutoff), ("Mode", mode)] {
            let highs = |smooth: f64, steps: bool| {
                let settings = Settings {
                    cutoff: 200.0,
                    resonance: 0.3,
                    model,
                    sequencer: crate::sequencer::Settings {
                        on: true,
                        smooth,
                        pattern,
                        ..Default::default()
                    },
                    ..Settings::default()
                };
                let mut engine = Engine::new(FS, factor, settings);
                let mut filters = [(); 2].map(|_| {
                    let mut filter = crate::filter::Svf::new(FS);
                    filter.set_cutoff(8000.0);
                    filter.set_type(FilterType::Highpass);
                    filter.reset();
                    filter
                });
                let mut largest = 0.0_f64;
                // (Steps of 2477 samples, so that they come everywhere in the sine.)
                let per_frame = 0.25 / 2477.0;
                for i in 0..96_000 {
                    if i == 12_000 {
                        engine.transport(Some(crate::sequencer::Transport {
                            beats: 0.0,
                            tempo: per_frame * 60.0 * FS,
                            loop_range: None,
                        }));
                    }
                    if steps && i > 12_000 && (i - 12_000) % 2477 == 1 {
                        engine.sequencer.jump();
                    }
                    let x = 0.25 * (2.0 * PI * 110.0 * i as f64 / FS).sin();
                    let mut y = engine.process(x, x).0;
                    for filter in &mut filters {
                        y = filter.process(y);
                    }
                    if i > 6000 {
                        largest = largest.max(y.abs());
                    }
                }
                db(largest)
            };
            let (jump, glide, steps) = (highs(0.0, false), highs(0.6, false), highs(0.0, true));
            eprintln!(
                "{model:?} {factor:?} {row}: over 8 kHz {jump:.1} dBFS at Smooth 0, {glide:.1} at \
                 60 %, {steps:.1} without the glide"
            );
            assert!(
                jump < steps - 12.0 && jump < -50.0,
                "{model:?} {factor:?} {row}: {jump} {steps}"
            );
            assert!(
                glide <= jump + 1.0,
                "{model:?} {factor:?} {row}: {glide} {jump}"
            );
        }
    }
}

/// All the rows, the envelope, Vintage, full resonance and Drive at once, at every Rate, with
/// settings, transport and tempo changing: finite, under the ceiling, and silent once it stops.
#[test]
fn a_wild_sequencer_stays_finite() {
    for (model, factor) in models_and_factors() {
        let mut rng = Lcg(6);
        let mut settings = Settings {
            model,
            resonance: 1.0,
            drive_db: 24.0,
            output_db: 12.0,
            character: 1.0,
            vintage: 1.0,
            seed: 7,
            ..Settings::default()
        };
        let mut engine = Engine::new(FS, factor, settings);
        let fine = |(l, r): (f64, f64)| {
            for y in [l, r] {
                assert!(y.is_finite() && y.abs() <= CEILING, "{y}");
                assert!(y == 0.0 || y.is_normal(), "{y}");
            }
        };
        let mut beats = 0.0;
        for block in 0..3000 {
            if block % 10 == 0 {
                settings.cutoff = 20.0 * 1000.0_f64.powf(rng.next());
                settings.envelope = crate::envelope::Settings {
                    attack: 0.0005,
                    decay: 0.001 + 0.01 * rng.next(),
                    sustain: rng.next(),
                    release: 0.001 + 0.01 * rng.next(),
                    amount: if rng.next() < 0.5 { 8.0 } else { -8.0 },
                    trigger: crate::envelope::Trigger::Seq,
                    ..Default::default()
                };
                settings.sequencer = crate::sequencer::Settings {
                    on: rng.next() < 0.9,
                    rate: crate::sequencer::Rate::ALL[(6.0 * rng.next()) as usize],
                    length: 1 + (16.0 * rng.next()) as usize,
                    swing: 0.5 + 0.25 * rng.next(),
                    gate: 0.1 + 0.9 * rng.next(),
                    smooth: rng.next(),
                    cutoff_depth: rng.next(),
                    mode_depth: rng.next(),
                    pattern: wild_pattern(&mut rng),
                };
                if rng.next() < 0.1 {
                    beats = 100.0 * rng.next() - 10.0;
                }
            }
            let tempo = 60.0 + 400.0 * rng.next();
            engine.set(settings);
            engine.transport((rng.next() < 0.95).then_some(crate::sequencer::Transport {
                beats,
                tempo,
                loop_range: Some((1.0, 1.7)),
            }));
            beats += 64.0 * tempo / 60.0 / FS;
            let loud = (block / 20 % 2) as f64;
            for _ in 0..64 {
                let x = 2.0 * loud * (rng.next() - 0.5);
                fine(engine.process(x, -x));
            }
        }
        // (To a cutoff where full resonance dies out in seconds.)
        settings.cutoff = 5000.0;
        engine.set(settings);
        engine.transport(None);
        for _ in 0..5 * FS as usize {
            fine(engine.process(0.0, 0.0));
        }
        assert_eq!(engine.process(0.0, 0.0), (0.0, 0.0), "{model:?} {factor:?}");
        assert!(engine.sequencer().is_idle());
    }
}

/// No clicks from Keytrack, at any Glide, and no more from Glide Mode Legato's notes after a pause than
/// at Glide 0: what notes two octaves apart add above 8 kHz to a 110 Hz
/// sine is far under what the same steps of the cutoff give.
#[test]
fn the_glide_doesnt_click() {
    for (model, factor) in models_and_factors() {
        let highs = |glide: f64, steps: bool, pauses: bool| {
            let settings = Settings {
                cutoff: 400.0,
                resonance: 0.3,
                model,
                envelope: crate::envelope::Settings {
                    keytrack: 1.0,
                    glide,
                    glide_mode: match pauses {
                        true => crate::envelope::GlideMode::Legato,
                        false => crate::envelope::GlideMode::Always,
                    },
                    ..Default::default()
                },
                ..Settings::default()
            };
            let mut engine = Engine::new(FS, factor, settings);
            let mut filters = [(); 2].map(|_| {
                let mut filter = crate::filter::Svf::new(FS);
                filter.set_cutoff(8000.0);
                filter.set_type(FilterType::Highpass);
                filter.reset();
                filter
            });
            let mut largest = 0.0_f64;
            for i in 0..72_000 {
                if pauses && i % 2477 == 2400 {
                    engine.all_notes_off();
                }
                if i >= 12_000 && i % 2477 == 0 {
                    engine.note_on(0, [48, 72][i / 2477 % 2], 1.0);
                    if steps {
                        engine.modulator.jump();
                    }
                }
                let x = 0.25 * (2.0 * PI * 110.0 * i as f64 / FS).sin();
                let mut y = engine.process(x, x).0;
                for filter in &mut filters {
                    y = filter.process(y);
                }
                if i > 6000 {
                    largest = largest.max(y.abs());
                }
            }
            db(largest)
        };
        let steps = highs(0.0, true, false);
        let glides = [0.0, 0.001, 0.005, 0.05, 1.0].map(|glide| highs(glide, false, false));
        let (at_0, legato) = (highs(0.0, false, true), highs(0.1, false, true));
        eprintln!(
            "{model:?} {factor:?}: over 8 kHz {glides:.1?} dBFS at Glide 0, 1, 5, 50, 1000 ms; \
             {steps:.1} with steps; after a pause {at_0:.2} at Glide 0, {legato:.2} with Legato, 100 ms"
        );
        assert!((legato - at_0).abs() < 0.1, "{model:?}: {legato} {at_0}");
        for glide in glides {
            assert!(
                glide < steps - 12.0 && glide < -50.0,
                "{model:?}: {glide} {steps}"
            );
        }
    }
}

/// `Engine::process` as Semla 0.9 had it (commit 0459d60), word for word: no Low Cut, no Tone.
fn process_of_0_9(engine: &mut Engine, left: f64, right: f64) -> (f64, f64) {
    let drive = engine.drive.advance();
    let output = engine.output.advance();
    let mix = engine.mix.advance();
    let noise = engine.noise.next([left, right]);
    if let Some(open) = engine.sequencer.advance() {
        engine.modulator.gate(open);
    }
    engine.modulator.advance([left, right]);
    if engine.vintage.advance() {
        engine.set_channels();
    }
    let [left_offset, right_offset] = engine.vintage.offsets().map(|o| o.octaves);
    let latency = engine.latency() as usize;
    let times = engine.factor.times();
    // The way into the filter: half the latency, in samples at the filter's rate.
    let way_in = latency * times / 2;
    let mut high = [[0.0; 4]; 2];
    let mut dry = [0.0; 2];
    for (ch, x) in [left, right].into_iter().enumerate() {
        dry[ch] = engine.dry[ch].next(x, latency);
        let mut filtered = x * drive;
        if let Some(noise) = noise {
            filtered += noise[ch];
        }
        engine.oversamplers[ch].up(engine.factor, filtered, &mut high[ch]);
    }
    // (Sample by sample across both channels: the cutoff's glide is shared.)
    #[allow(clippy::needless_range_loop)]
    for i in 0..times {
        // (The envelope's are the sound's, so they wait for it; the drift is too slow to matter.)
        let back = way_in - i.min(way_in);
        let rows = engine.sequencer.before(back, times);
        let octaves = engine.modulator.octaves_before(back, times) + rows.octaves;
        let octaves = [octaves + left_offset, octaves + right_offset];
        if engine.cutoff.is_moving() || octaves != engine.octaves {
            engine.octaves = octaves;
            let hz = engine.cutoff.advance();
            for (channel, octaves) in engine.channels.iter_mut().zip(octaves) {
                channel.set_cutoff(modulated_cutoff(hz, octaves));
            }
        }
        let outputs = engine.mixer.advance_with(&rows);
        for (ch, channel) in engine.channels.iter_mut().enumerate() {
            high[ch][i] = channel.process(high[ch][i], &outputs);
        }
    }
    let gain = output / drive;
    let mut out = [0.0; 2];
    for (ch, y) in out.iter_mut().enumerate() {
        // (Output is in both terms, which is the same as after the sum: so that at Mix 1 this is
        // the wet signal alone, and at Mix 0 the dry one, to the last bit.)
        let wet = engine.oversamplers[ch].down(engine.factor, &high[ch]) * gain;
        *y = protect(if mix == 1.0 {
            wet
        } else if mix == 0.0 {
            dry[ch] * output
        } else {
            (1.0 - mix) * (dry[ch] * output) + mix * wet
        });
    }
    (out[0], out[1])
}

/// Every setting at random, the sequencer and Tone's slope too, and Low Cut and Tone open.
fn wild_settings(rng: &mut Lcg, model: Model) -> Settings {
    use crate::envelope::{GlideMode, Priority, Trigger};
    Settings {
        cutoff_fine: 0.0,
        asymmetry: 0.0,
        bp: rng.next() < 0.3,
        model: if rng.next() < 0.8 {
            model
        } else {
            Model::Clean
        },
        envelope: crate::envelope::Settings {
            trigger: [Trigger::Note, Trigger::Audio, Trigger::Seq][(3.0 * rng.next()) as usize],
            legato: rng.next() < 0.5,
            decay: 0.05,
            sustain: rng.next(),
            amount: 16.0 * rng.next() - 8.0,
            keytrack: rng.next(),
            glide: 0.1 * rng.next(),
            glide_mode: if rng.next() < 0.5 {
                GlideMode::Always
            } else {
                GlideMode::Legato
            },
            priority: [Priority::Last, Priority::Low, Priority::High][(3.0 * rng.next()) as usize],
            ..Default::default()
        },
        cutoff: 20.0 * 1000.0_f64.powf(rng.next()),
        resonance: rng.next(),
        mode: rng.next(),
        drive_db: 24.0 * rng.next(),
        output_db: 24.0 * rng.next() - 12.0,
        character: 1.0 + 2.0 * rng.next(),
        mix: (1.5 * rng.next()).min(1.0),
        noise: (rng.next() - 0.5).max(0.0),
        noise_mode: NoiseMode::Free,
        vintage: (2.0 * rng.next() - 1.0).max(0.0),
        seed: (1e6 * rng.next()) as u32,
        sequencer: crate::sequencer::Settings {
            on: rng.next() < 0.6,
            rate: crate::sequencer::Rate::ALL[(6.0 * rng.next()) as usize],
            length: 1 + (16.0 * rng.next()) as usize,
            smooth: rng.next(),
            pattern: wild_pattern(rng),
            ..Default::default()
        },
        slope: if rng.next() < 0.5 {
            Slope::Db12
        } else {
            Slope::Db24
        },
        low_cut: low_cut::OPEN,
        tone: tone::OPEN,
        tone_model: if rng.next() < 0.5 {
            ToneModel::Clean
        } else {
            ToneModel::Ladder
        },
        tone_res: (1.5 * rng.next()).min(1.0),
        bass_comp: (1.5 * rng.next()).min(1.0),
    }
}

/// Notes and the host's place for block `block` of 64 frames, the same for all the `engines`.
fn wild_block(rng: &mut Lcg, block: usize, engines: &mut [&mut Engine]) {
    let (note, velocity) = ((128.0 * rng.next()) as u8, rng.next());
    for engine in engines {
        engine.transport((block % 64 < 48).then_some(crate::sequencer::Transport {
            beats: block as f64 * 64.0 / 24_000.0,
            tempo: 120.0,
            loop_range: None,
        }));
        match block % 10 {
            0 | 3 | 6 => engine.note_on(0, note, velocity),
            9 => engine.all_notes_off(),
            _ => {}
        }
    }
}

/// With Low Cut at 20 Hz and Tone at 20 kHz the engine gives 0.9's samples, bit for bit, whatever everything else is; and so
/// it does again once they have been in use and are back there (after its 20 ms, and the oversampling's
/// memory).
#[test]
fn with_low_cut_and_tone_open_it_is_0_9_exactly() {
    for (model, factor) in models_and_factors() {
        let mut rng = Lcg(41);
        let mut settings = wild_settings(&mut rng, model);
        let mut new = Engine::new(FS, factor, settings);
        let mut old = new.clone();
        let mut after = new.clone();
        let mut different = 0;
        for block in 0..1200 {
            if block % 8 == 0 {
                settings = wild_settings(&mut rng, model);
            }
            new.set(settings);
            old.set(settings);
            // In use for 100 of every 200 blocks; a block is 1.33 ms.
            let used = block % 200 < 100;
            after.set(Settings {
                low_cut: if used { 300.0 } else { low_cut::OPEN },
                tone: if used { 500.0 } else { tone::OPEN },
                ..settings
            });
            wild_block(&mut rng, block, &mut [&mut new, &mut old, &mut after]);
            for _ in 0..64 {
                let (l, r) = (4.0 * (rng.next() - 0.5), 4.0 * (rng.next() - 0.5));
                let want = process_of_0_9(&mut old, l, r);
                let bits = |(l, r): (f64, f64)| (l.to_bits(), r.to_bits());
                let at = format!("{model:?} {factor:?} block {block}");
                assert_eq!(bits(new.process(l, r)), bits(want), "{at}");
                let got = after.process(l, r);
                if block % 200 >= 120 {
                    assert_eq!(bits(got), bits(want), "{at}, Tone used before");
                } else if used {
                    different += usize::from(got != want);
                }
            }
        }
        assert!(different > 20_000, "Tone does something: {different}");
    }
}

/// Nothing moves Low Cut and Tone but their own knobs: with the envelope, Keytrack, Vintage and the sequencer all at
/// work, what comes out is what came out without it through a Low Cut and a Tone by themselves. (At 1×, where nothing
/// comes after it.)
#[test]
fn only_their_own_knobs_move_low_cut_and_tone() {
    for (slope, tone_model) in [
        (Slope::Db12, ToneModel::Clean),
        (Slope::Db24, ToneModel::Clean),
        (Slope::Db12, ToneModel::Ladder),
    ] {
        let mut rng = Lcg(42);
        let mut settings = Settings::default();
        let mut engines: Vec<Engine> = Vec::new();
        let mut alone = None;
        for block in 0..600 {
            if block % 8 == 0 {
                settings = Settings {
                    model: Model::Clean,
                    drive_db: 0.0,
                    output_db: 0.0,
                    noise: 0.0,
                    mix: 1.0,
                    resonance: 0.5 * rng.next(),
                    slope,
                    tone_model,
                    tone_res: 0.6,
                    bass_comp: 0.5,
                    ..wild_settings(&mut rng, Model::Clean)
                };
            }
            let toned = Settings {
                low_cut: 250.0,
                tone: 1500.0,
                ..settings
            };
            if engines.is_empty() {
                engines = [settings, toned]
                    .map(|s| Engine::new(FS, Factor::X1, s))
                    .into();
                alone = Some((LowCut::new(FS, &toned), Tone::new(FS, &toned)));
            }
            let [plain, with] = &mut engines[..] else {
                unreachable!()
            };
            plain.set(settings);
            with.set(toned);
            wild_block(&mut rng, block, &mut [&mut *plain, &mut *with]);
            for _ in 0..64 {
                let (l, r) = (0.5 * (rng.next() - 0.5), 0.5 * (rng.next() - 0.5));
                let (a, b) = plain.process(l, r);
                assert!(a.abs() < KNEE && b.abs() < KNEE);
                let (low_cut, tone) = alone.as_mut().unwrap();
                let want = tone.process(low_cut.process([a, b]), 1.0);
                assert_eq!(with.process(l, r), (want[0], want[1]), "block {block}");
            }
        }
    }
}

/// The window's curve with Low Cut and Tone in it is what the engine does at a low level, and what `measure` prints
/// as the small-signal response, within 0.1 dB.
#[test]
fn the_curve_with_low_cut_and_tone_is_what_the_engine_does() {
    let frequencies = [53.0, 211.0, 499.0, 997.0, 1999.0, 4001.0, 9973.0, 17011.0];
    let mut worst = 0.0_f64;
    for (model, factor) in models_and_factors() {
        for (slope, tone_model, tone_res, bass_comp) in [
            (Slope::Db12, ToneModel::Clean, 0.0, 0.0),
            (Slope::Db24, ToneModel::Clean, 0.7, 0.5),
            (Slope::Db12, ToneModel::Ladder, 0.5, 1.0),
            (Slope::Db24, ToneModel::Ladder, 1.0, 0.3),
        ] {
            for (cutoff, resonance, mode, bp, low_cut, tone, mix) in [
                (800.0, 0.7, 0.3, false, 120.0, 4000.0, 1.0),
                (2000.0, 0.5, 0.0, false, 1000.0, tone::OPEN, 1.0),
                (500.0, 0.8, 0.5, false, 50.0, 12_000.0, 1.0),
                (1200.0, 0.7, 0.0, true, low_cut::OPEN, 800.0, 1.0),
                (1000.0, 0.6, 0.3, false, 300.0, 5000.0, 0.5),
                (1000.0, 0.6, 0.3, false, 20.5, 19_900.0, 1.0),
                (900.0, 0.4, 0.25, false, low_cut::OPEN, 997.0, 1.0),
            ] {
                // (Tone's model makes no difference with Tone open.)
                if tone_model == ToneModel::Ladder && tone == tone::OPEN {
                    continue;
                }
                let settings = Settings {
                    cutoff,
                    resonance,
                    model,
                    mode,
                    bp,
                    mix,
                    low_cut,
                    tone,
                    slope,
                    tone_model,
                    tone_res,
                    bass_comp,
                    ..Settings::default()
                };
                let curve = Curve {
                    model,
                    cutoff,
                    resonance,
                    mode,
                    bp,
                    mix,
                    low_cut,
                    tone,
                    slope,
                    tone_model,
                    tone_res,
                    bass_comp,
                    rate: FS * effective_factor(factor, model).times() as f64,
                };
                let got = crate::analysis::sines_through_engine_db(
                    settings,
                    factor,
                    FS,
                    &frequencies,
                    1e-5,
                );
                let alone = crate::analysis::measured_curve_db(&curve, &frequencies);
                for ((hz, got), alone) in frequencies.iter().zip(got).zip(alone) {
                    let want = curve.db_at(*hz);
                    // (Far down the slopes a sine is lost among the others' traces.)
                    if want > -70.0 {
                        let off = (got - want).abs().max((alone - want).abs());
                        assert!(off < 0.1, "{curve:?} {hz} Hz: {got}, {alone} vs {want}");
                        worst = worst.max(off);
                    }
                }
            }
        }
    }
    eprintln!("the curve with Low Cut and Tone: at most {worst:.4} dB off");
}

/// No clicks: Tone swept and thrown from end to end and into and out of 20 kHz, and the slope switched.
/// What that adds above 8 kHz to a 110 Hz sine is far under what the same changes give without the
/// glides and fades.
#[test]
fn tone_doesnt_click() {
    let set = |engine: &mut Engine, settings: Settings, steps: bool| {
        engine.set(settings);
        if steps {
            engine.tone = Tone::new(engine.tone.rate(), &settings);
        }
    };
    for (model, factor) in models_and_factors() {
        // The highs, while `at` says Tone and the slope for each frame.
        let highs = |steps: bool, at: &dyn Fn(usize) -> (f64, Slope)| {
            let settings = Settings {
                cutoff: 3000.0,
                model,
                ..Settings::default()
            };
            let mut engine = Engine::new(FS, factor, settings);
            let mut filters = [(); 2].map(|_| {
                let mut filter = crate::filter::Svf::new(FS);
                filter.set_cutoff(8000.0);
                filter.set_type(FilterType::Highpass);
                filter.reset();
                filter
            });
            let mut now = (tone::OPEN, Slope::Db12);
            let mut largest = 0.0_f64;
            for i in 0..72_000 {
                if i >= 12_000 && at(i) != now {
                    now = at(i);
                    let (tone, slope) = now;
                    set(
                        &mut engine,
                        Settings {
                            tone,
                            slope,
                            ..settings
                        },
                        steps,
                    );
                }
                let x = 0.25 * (2.0 * PI * 110.0 * i as f64 / FS).sin();
                let mut y = engine.process(x, x).0;
                for filter in &mut filters {
                    y = filter.process(y);
                }
                if i > 6000 {
                    largest = largest.max(y.abs());
                }
            }
            db(largest)
        };
        use Slope::{Db12, Db24};
        // (2477: the changes come all over the sine.)
        let thrown = |i: usize| ([200.0, tone::OPEN][i / 2477 % 2], Db12);
        let steep = |i: usize| ([200.0, tone::OPEN][i / 2477 % 2], Db24);
        let inside = |i: usize| ([300.0, 15_000.0][i / 2477 % 2], Db24);
        let switched = |i: usize| (300.0, [Db12, Db24][i / 2477 % 2]);
        let hurried = |i: usize| ([200.0, tone::OPEN][i / 331 % 2], [Db12, Db24][i / 487 % 2]);
        // A new value every 64 frames: an LFO at 5 Hz over the whole range, the top too.
        let swept = |i: usize| {
            let lfo = (2.0 * PI * 5.0 * (i / 64 * 64) as f64 / FS).sin();
            let hz = 200.0 * 100f64.powf((0.5 + 0.55 * lfo).clamp(0.0, 1.0));
            (if hz > 19_999.0 { tone::OPEN } else { hz }, Db24)
        };
        let still = highs(false, &|_| (tone::OPEN, Db12));
        let jumps = highs(true, &thrown);
        type Course<'a> = &'a dyn Fn(usize) -> (f64, Slope);
        let all: [(&str, Course); 6] = [
            ("thrown", &thrown),
            ("at 24 dB", &steep),
            ("not to the top", &inside),
            ("slope", &switched),
            ("hurried", &hurried),
            ("swept", &swept),
        ];
        let got = all.map(|(name, at)| (name, highs(false, at)));
        eprintln!(
            "{model:?} {factor:?}: over 8 kHz {got:.1?} dBFS; still {still:.1}, jumps {jumps:.1}"
        );
        for (name, level) in got {
            assert!(level < jumps - 12.0 && level < -50.0, "{name}: {level}");
        }
    }
}

/// With Low Cut and Tone anywhere, everything at random and a hot input: finite, under the ceiling, and silent
/// after.
#[test]
fn a_wild_low_cut_and_tone_stay_finite() {
    for (model, factor) in models_and_factors() {
        let mut rng = Lcg(43);
        let mut settings = Settings::default();
        let mut engine = Engine::new(FS, factor, settings);
        for block in 0..1500 {
            if block % 4 == 0 {
                settings = Settings {
                    low_cut: (15.0 * 80f64.powf(rng.next())).clamp(low_cut::OPEN, 1000.0),
                    tone: (200.0 * 130f64.powf(rng.next())).min(tone::OPEN),
                    ..wild_settings(&mut rng, model)
                };
            }
            engine.set(settings);
            wild_block(&mut rng, block, &mut [&mut engine]);
            for _ in 0..64 {
                let (l, r) = engine.process(8.0 * (rng.next() - 0.5), 8.0 * (rng.next() - 0.5));
                assert!(l.abs() <= CEILING && r.abs() <= CEILING, "{l} {r}");
            }
        }
        engine.all_notes_off();
        engine.set(Settings {
            low_cut: 1000.0,
            tone: 200.0,
            model,
            ..Settings::default()
        });
        engine.transport(None);
        for _ in 0..3 * FS as usize {
            engine.process(0.0, 0.0);
        }
        assert_eq!(engine.process(0.0, 0.0), (0.0, 0.0), "{model:?} {factor:?}");
    }
}

/// No clicks: Low Cut swept and thrown from end to end and into and out of 20 Hz, as Tone is above.
#[test]
fn low_cut_doesnt_click() {
    for (model, factor) in models_and_factors() {
        let highs = |steps: bool, at: &dyn Fn(usize) -> f64| {
            let settings = Settings {
                cutoff: 3000.0,
                model,
                ..Settings::default()
            };
            let mut engine = Engine::new(FS, factor, settings);
            let mut filters = [(); 2].map(|_| {
                let mut filter = crate::filter::Svf::new(FS);
                filter.set_cutoff(8000.0);
                filter.set_type(FilterType::Highpass);
                filter.reset();
                filter
            });
            let mut now = low_cut::OPEN;
            let mut largest = 0.0_f64;
            for i in 0..72_000 {
                if i >= 12_000 && at(i) != now {
                    now = at(i);
                    let settings = Settings {
                        low_cut: now,
                        ..settings
                    };
                    engine.set(settings);
                    if steps {
                        // As if it had always been there, without the glide and the fade.
                        let mut settled = LowCut::new(engine.low_cut.rate(), &settings);
                        let rate = settled.rate();
                        for k in (0..(0.2 * rate) as usize).rev() {
                            let t = i as f64 / FS - k as f64 / rate;
                            settled.process([0.25 * (2.0 * PI * 110.0 * t).sin(); 2]);
                        }
                        engine.low_cut = settled;
                    }
                }
                let x = 0.25 * (2.0 * PI * 110.0 * i as f64 / FS).sin();
                let mut y = engine.process(x, x).0;
                for filter in &mut filters {
                    y = filter.process(y);
                }
                if i > 6000 {
                    largest = largest.max(y.abs());
                }
            }
            db(largest)
        };
        let thrown = |i: usize| [1000.0, low_cut::OPEN][i / 2477 % 2];
        let inside = |i: usize| [30.0, 1000.0][i / 2477 % 2];
        let hurried = |i: usize| [1000.0, low_cut::OPEN][i / 331 % 2];
        let swept = |i: usize| {
            let lfo = (2.0 * PI * 5.0 * (i / 64 * 64) as f64 / FS).sin();
            20.0 * 50f64.powf((0.5 + 0.55 * lfo).clamp(0.0, 1.0))
        };
        let still = highs(false, &|_| low_cut::OPEN);
        let jumps = highs(true, &thrown);
        let all: [(&str, &dyn Fn(usize) -> f64); 4] = [
            ("thrown", &thrown),
            ("not to the bottom", &inside),
            ("hurried", &hurried),
            ("swept", &swept),
        ];
        let got = all.map(|(name, at)| (name, highs(false, at)));
        eprintln!(
            "{model:?} {factor:?}: over 8 kHz {got:.1?} dBFS; still {still:.1}, jumps {jumps:.1}"
        );
        for (name, level) in got {
            assert!(level < jumps - 12.0 && level < -50.0, "{name}: {level}");
        }
    }
}

/// No clicks with Ladder: Tone swept and thrown at a high Tone Res, Tone Res and Bass Comp thrown and swept, and
/// the model switched. What that adds above 8 kHz to a 110 Hz sine is far under what the same changes give
/// without the glides and fades (a Tone that has always been there).
#[test]
fn ladder_doesnt_click() {
    for (model, factor) in models_and_factors() {
        let base = Settings {
            cutoff: 3000.0,
            model,
            tone: 700.0,
            tone_model: ToneModel::Ladder,
            tone_res: 0.9,
            ..Settings::default()
        };
        let highs = |steps: bool, at: &dyn Fn(usize) -> Settings| {
            let mut engine = Engine::new(FS, factor, at(0));
            let mut filters = [(); 2].map(|_| {
                let mut filter = crate::filter::Svf::new(FS);
                filter.set_cutoff(8000.0);
                filter.set_type(FilterType::Highpass);
                filter.reset();
                filter
            });
            let mut now = at(0);
            let mut largest = 0.0_f64;
            for i in 0..72_000 {
                if i >= 12_000 && at(i) != now {
                    now = at(i);
                    engine.set(now);
                    if steps {
                        // As if it had always been so.
                        let rate = engine.tone.rate();
                        let mut settled = Tone::new(rate, &now);
                        for k in (0..(0.2 * rate) as usize).rev() {
                            let t = i as f64 / FS - k as f64 / rate;
                            settled.process([0.25 * (2.0 * PI * 110.0 * t).sin(); 2], 1.0);
                        }
                        engine.tone = settled;
                    }
                }
                let x = 0.25 * (2.0 * PI * 110.0 * i as f64 / FS).sin();
                let mut y = engine.process(x, x).0;
                for filter in &mut filters {
                    y = filter.process(y);
                }
                if i > 6000 {
                    largest = largest.max(y.abs());
                }
            }
            db(largest)
        };
        let lfo = |i: usize| 0.5 + 0.5 * (2.0 * PI * 5.0 * (i / 64 * 64) as f64 / FS).sin();
        let turn = |i: usize, every: usize| (i / every % 2) as f64;
        let thrown = |i: usize| Settings {
            tone: 200.0 * 50f64.powf(turn(i, 2477)),
            ..base
        };
        let open = |i: usize| Settings {
            tone: [300.0, tone::OPEN][i / 2477 % 2],
            ..base
        };
        let swept = |i: usize| Settings {
            tone: 200.0 * 75f64.powf(lfo(i)),
            ..base
        };
        let resonance = |i: usize| Settings {
            tone_res: turn(i, 2477),
            ..base
        };
        let resonance_swept = |i: usize| Settings {
            tone_res: lfo(i),
            ..base
        };
        let bass = |i: usize| Settings {
            bass_comp: turn(i, 2477),
            ..base
        };
        let switched = |every: usize| {
            move |i: usize| Settings {
                tone_model: [ToneModel::Ladder, ToneModel::Clean][i / every % 2],
                ..base
            }
        };
        let (slowly, hurried) = (switched(2477), switched(331));
        type Course<'a> = &'a dyn Fn(usize) -> Settings;
        let still = highs(false, &|_| base);
        let jumps: [(&str, Course); 3] = [
            ("Tone", &thrown),
            ("Tone Res", &resonance),
            ("model", &slowly),
        ];
        let jumps = jumps
            .map(|(_, at)| highs(true, at))
            .into_iter()
            .fold(0.0, f64::min);
        let all: [(&str, Course); 8] = [
            ("Tone thrown", &thrown),
            ("to 20 kHz", &open),
            ("Tone swept", &swept),
            ("Tone Res thrown", &resonance),
            ("Tone Res swept", &resonance_swept),
            ("Bass Comp thrown", &bass),
            ("model", &slowly),
            ("model, hurried", &hurried),
        ];
        let got = all.map(|(name, at)| (name, highs(false, at)));
        eprintln!(
            "{model:?} {factor:?}: over 8 kHz {got:.1?} dBFS; still {still:.1}, jumps at least {jumps:.1}"
        );
        for (name, level) in got {
            assert!(level < jumps - 12.0 && level < -50.0, "{name}: {level}");
        }
    }
}

/// Ladder at its worst: the most Tone Res, the most Drive, the filter at its most resonant, the envelope and the
/// sequencer at work and a hot input. Everything is finite and under the ceiling, and when the input stops, the sound dies
/// out to exactly nothing: no oscillation of its own, no subnormal numbers.
#[test]
fn ladder_at_its_worst_stays_in_hand() {
    use crate::envelope::Trigger;
    for (model, factor) in models_and_factors() {
        for (bass_comp, trigger) in [(0.0, Trigger::Note), (1.0, Trigger::Seq)] {
            let mut rng = Lcg(44);
            let mut settings = Settings {
                model,
                cutoff: 500.0,
                resonance: 1.0,
                drive_db: 24.0,
                output_db: 12.0,
                character: 3.0,
                vintage: 1.0,
                tone_model: ToneModel::Ladder,
                tone_res: 1.0,
                bass_comp,
                envelope: crate::envelope::Settings {
                    trigger,
                    amount: 5.0,
                    keytrack: 1.0,
                    ..Default::default()
                },
                sequencer: crate::sequencer::Settings {
                    on: true,
                    pattern: wild_pattern(&mut rng),
                    ..Default::default()
                },
                ..Settings::default()
            };
            let mut engine = Engine::new(FS, factor, settings);
            for block in 0..1500 {
                if block % 16 == 0 {
                    settings.tone = 200.0 * 99f64.powf(rng.next());
                }
                engine.set(settings);
                wild_block(&mut rng, block, &mut [&mut engine]);
                for i in 0..64 {
                    let at = (block * 64 + i) as f64 / FS;
                    // (A saw, noise, and Tone's own frequency.)
                    let x = 2.0 * ((110.0 * at) % 1.0 - 0.5)
                        + 2.0 * (rng.next() - 0.5)
                        + 4.0 * (2.0 * PI * settings.tone * at).sin();
                    let (l, r) = engine.process(x, -x);
                    assert!(l.abs() <= CEILING && r.abs() <= CEILING, "{l} {r}");
                }
            }
            engine.all_notes_off();
            engine.transport(None);
            // (The filter before it at rest: at the most resonance and a low cutoff it rings on for seconds
            // by itself. At 200 Hz Ladder rings longest: once is enough.)
            let lowest = factor == Factor::X2 && bass_comp == 1.0;
            for (tone, seconds) in [(750.0, 6), (200.0, 22)] {
                if tone == 200.0 && !lowest {
                    continue;
                }
                settings.tone = tone;
                settings.resonance = 0.5;
                settings.envelope.amount = 0.0;
                settings.envelope.keytrack = 0.0;
                settings.sequencer.on = false;
                engine.set(settings);
                // (A sound to ring after.)
                for i in 0..4800 {
                    let x = (2.0 * PI * tone * i as f64 / FS).sin();
                    engine.process(x, x);
                }
                let mut peaks = Vec::new();
                for _ in 0..seconds {
                    let mut peak = 0.0_f64;
                    for _ in 0..FS as usize {
                        let (l, r) = engine.process(0.0, 0.0);
                        assert!(!l.is_subnormal() && !r.is_subnormal());
                        peak = peak.max(l.abs()).max(r.abs());
                    }
                    peaks.push(peak);
                }
                assert!(peaks.windows(2).all(|p| p[1] <= 0.5 * p[0]), "{peaks:?}");
                assert_eq!(
                    peaks[seconds - 1],
                    0.0,
                    "{model:?} {factor:?} {tone}: {peaks:?}"
                );
            }
        }
    }
}

/// `Engine::process` as Semla 0.11.2 had it (commit cc71a93), word for word: no Cutoff Fine.
fn process_of_0_11_2(engine: &mut Engine, left: f64, right: f64) -> (f64, f64) {
    let drive = engine.drive.advance();
    let output = engine.output.advance();
    let mix = engine.mix.advance();
    let noise = engine.noise.next([left, right]);
    if let Some(open) = engine.sequencer.advance() {
        engine.modulator.gate(open);
    }
    engine.modulator.advance([left, right]);
    if engine.vintage.advance() {
        engine.set_channels();
    }
    let [left_offset, right_offset] = engine.vintage.offsets().map(|o| o.octaves);
    let latency = engine.latency() as usize;
    let times = engine.factor.times();
    // The way into the filter: half the latency, in samples at the filter's rate.
    let way_in = latency * times / 2;
    let mut high = [[0.0; 4]; 2];
    let mut dry = [0.0; 2];
    for (ch, x) in [left, right].into_iter().enumerate() {
        dry[ch] = engine.dry[ch].next(x, latency);
        let mut filtered = x * drive;
        if let Some(noise) = noise {
            filtered += noise[ch];
        }
        engine.oversamplers[ch].up(engine.factor, filtered, &mut high[ch]);
    }
    // (Sample by sample across both channels: the cutoff's glide is shared.)
    #[allow(clippy::needless_range_loop)]
    for i in 0..times {
        // (The envelope's are the sound's, so they wait for it; the drift is too slow to matter.)
        let back = way_in - i.min(way_in);
        let rows = engine.sequencer.before(back, times);
        let octaves = engine.modulator.octaves_before(back, times) + rows.octaves;
        let octaves = [octaves + left_offset, octaves + right_offset];
        if engine.cutoff.is_moving() || octaves != engine.octaves {
            engine.octaves = octaves;
            let hz = engine.cutoff.advance();
            for (channel, octaves) in engine.channels.iter_mut().zip(octaves) {
                channel.set_cutoff(modulated_cutoff(hz, octaves));
            }
        }
        let outputs = engine.mixer.advance_with(&rows);
        for (ch, channel) in engine.channels.iter_mut().enumerate() {
            high[ch][i] = channel.process(high[ch][i], &outputs);
        }
        if !engine.low_cut.is_open() {
            [high[0][i], high[1][i]] = engine.low_cut.process([high[0][i], high[1][i]]);
        }
        if !engine.tone.is_open() {
            [high[0][i], high[1][i]] = engine.tone.process([high[0][i], high[1][i]], drive);
        }
    }
    let gain = output / drive;
    let mut out = [0.0; 2];
    for (ch, y) in out.iter_mut().enumerate() {
        // (Output is in both terms, which is the same as after the sum: so that at Mix 1 this is
        // the wet signal alone, and at Mix 0 the dry one, to the last bit.)
        let wet = engine.oversamplers[ch].down(engine.factor, &high[ch]) * gain;
        *y = protect(if mix == 1.0 {
            wet
        } else if mix == 0.0 {
            dry[ch] * output
        } else {
            (1.0 - mix) * (dry[ch] * output) + mix * wet
        });
    }
    (out[0], out[1])
}

/// Cutoff Fine at 0: 0.11.2's samples, bit for bit, whatever the other settings are.
#[test]
fn at_cutoff_fine_0_it_is_0_11_2_exactly() {
    for (model, factor) in models_and_factors() {
        let mut rng = Lcg(113);
        let mut settings = wild_settings(&mut rng, model);
        let mut new = Engine::new(FS, factor, settings);
        let mut old = new.clone();
        let mut beats = 0.0;
        for block in 0..600 {
            if block % 8 == 0 {
                settings = wild_settings(&mut rng, model);
            }
            let transport = (block % 50 < 40).then_some(crate::sequencer::Transport {
                beats,
                tempo: 140.0,
                loop_range: None,
            });
            beats += 64.0 * 140.0 / 60.0 / FS;
            let (note, velocity) = ((128.0 * rng.next()) as u8, rng.next());
            for engine in [&mut new, &mut old] {
                engine.set(settings);
                engine.transport(transport);
                if block % 3 == 0 {
                    engine.note_on(0, note, velocity);
                } else if block % 10 == 0 {
                    engine.all_notes_off();
                }
            }
            for _ in 0..64 {
                let (l, r) = (rng.next() - 0.5, rng.next() - 0.5);
                let (a, b) = (process_of_0_11_2(&mut old, l, r), new.process(l, r));
                assert_eq!(
                    (a.0.to_bits(), a.1.to_bits()),
                    (b.0.to_bits(), b.1.to_bits()),
                    "{model:?} {factor:?} block {block}"
                );
            }
        }
    }
}

/// The cutoff is where the cents put it, 1200 to the octave: exactly in the coefficients, together with
/// the envelope's octaves too, and in the response, which is the theory's at that cutoff.
#[test]
fn cutoff_fine_moves_the_cutoff_by_cents() {
    assert_eq!(fine_octaves(0.0).to_bits(), 0.0_f64.to_bits());
    assert_eq!(fine_octaves(100.0), 1.0 / 12.0);
    assert_eq!(fine_octaves(-100.0), -1.0 / 12.0);
    assert_eq!(fine_octaves(250.0), 1.0 / 12.0, "no further");
    let semitone = 2f64.powf(1.0 / 12.0);
    assert!((modulated_cutoff(1000.0, fine_octaves(100.0)) / 1000.0 - semitone).abs() < 1e-12);
    // A4 up a semitone is A#4.
    assert!((modulated_cutoff(440.0, fine_octaves(100.0)) - 466.163_761_518).abs() < 1e-6);
    let mut worst = 0.0_f64;
    for (model, factor) in models_and_factors() {
        for cents in [-100.0, -37.5, 25.0, 100.0] {
            let settings = Settings {
                cutoff: 1000.0,
                cutoff_fine: cents,
                resonance: 0.9,
                model,
                ..Settings::default()
            };
            let moved = Settings {
                cutoff: 1000.0 * (cents / 1200.0).exp2(),
                cutoff_fine: 0.0,
                ..settings
            };
            let (mut fine, mut knob) = (
                Engine::new(FS, factor, settings),
                Engine::new(FS, factor, moved),
            );
            let mut rng = Lcg(3);
            for _ in 0..20_000 {
                let x = 0.2 * (rng.next() - 0.5);
                worst = worst.max((fine.process(x, x).0 - knob.process(x, x).0).abs());
            }
        }
    }
    eprintln!("Cutoff Fine against the Cutoff knob at the same place: {worst:.1e} at most");
    assert!(worst < 1e-12, "{worst}");
}

/// The sum is held to 20 Hz–20 kHz after Cutoff Fine is added, not before: at the ends of the range it
/// goes no further, and it still counts when something else has moved the cutoff past an end.
#[test]
fn cutoff_fine_comes_before_the_clamp() {
    assert_eq!(modulated_cutoff(20.0, fine_octaves(-100.0)), MIN_CUTOFF);
    assert_eq!(modulated_cutoff(20_000.0, fine_octaves(100.0)), MAX_CUTOFF);
    assert!(modulated_cutoff(20_000.0, fine_octaves(-100.0)) < 18_900.0);
    // Env Amount and Keytrack at most, notes at random, Cutoff at both ends: never out of the range, so
    // finite; and the same as the knob where nothing is held.
    let mut rng = Lcg(29);
    for (model, factor) in models_and_factors() {
        let mut engine = Engine::new(FS, factor, Settings::default());
        for block in 0..1500 {
            if block % 5 == 0 {
                engine.set(Settings {
                    cutoff: [20.0, 1000.0, 20_000.0][(3.0 * rng.next()) as usize],
                    cutoff_fine: 200.0 * rng.next() - 100.0,
                    ..wild_settings(&mut rng, model)
                });
                engine.note_on(0, (128.0 * rng.next()) as u8, rng.next());
            }
            for _ in 0..64 {
                let x = 2.0 * (rng.next() - 0.5);
                let (l, r) = engine.process(x, -x);
                assert!(l.is_finite() && r.is_finite());
                assert!(l.abs() <= CEILING && r.abs() <= CEILING);
            }
        }
    }
    // With 0.5 octaves of envelope at the top, −100 cents reaches the ceiling still; 1 cent under a
    // cutoff that is just at it doesn't.
    let hz = |cutoff: f64, octaves: f64, cents: f64| {
        modulated_cutoff(cutoff, octaves + fine_octaves(cents))
    };
    assert_eq!(hz(20_000.0, 0.5, -100.0), MAX_CUTOFF);
    assert!(hz(10_000.0, 1.0, -1.0) < MAX_CUTOFF);
}

/// It glides as Cutoff does, 20 ms at every oversampling, whatever the host's blocks are; no steps.
#[test]
fn cutoff_fine_glides_as_the_cutoff_does() {
    for (model, factor) in models_and_factors() {
        let settings = Settings {
            model,
            ..Settings::default()
        };
        let mut engine = Engine::new(FS, factor, settings);
        engine.process(0.0, 0.0);
        engine.set(Settings {
            cutoff: 2000.0,
            cutoff_fine: 100.0,
            ..settings
        });
        let frames = (CUTOFF_SMOOTHING_SECONDS * FS) as usize;
        let mut last = 0.0;
        for i in 1..=frames {
            assert!(engine.cutoff.is_moving() && engine.fine.is_moving(), "{i}");
            engine.process(0.0, 0.0);
            let step = engine.fine() - last;
            let want = 1.0 / 12.0 / frames as f64;
            assert!((step - want).abs() < 1e-9, "{i}: {step} {want}");
            last = engine.fine();
        }
        assert!(!engine.cutoff.is_moving() && !engine.fine.is_moving());
        assert_eq!(engine.fine(), 1.0 / 12.0);
        // Another oversampling in the middle of a glide goes on from where it is; a reset is there.
        engine.set(settings);
        for _ in 0..frames / 2 {
            engine.process(0.0, 0.0);
        }
        let half = engine.fine();
        engine.set_factor(if factor == Factor::X4 {
            Factor::X2
        } else {
            Factor::X4
        });
        assert_eq!(engine.fine(), half);
        engine.reset();
        assert_eq!(engine.fine(), 0.0);
    }
}

/// No clicks from it: what jumps between −100 and +100 cents add above 8 kHz to a 110 Hz sine is far
/// under what the same jumps give without the glide.
#[test]
fn cutoff_fine_doesnt_click() {
    for (model, factor) in models_and_factors() {
        let highs = |jumps: bool, steps: bool| {
            let mut settings = Settings {
                cutoff: 400.0,
                cutoff_fine: 100.0,
                resonance: 0.5,
                model,
                ..Settings::default()
            };
            let mut engine = Engine::new(FS, factor, settings);
            let mut filters = [(); 2].map(|_| {
                let mut filter = crate::filter::Svf::new(FS);
                filter.set_cutoff(8000.0);
                filter.set_type(FilterType::Highpass);
                filter.reset();
                filter
            });
            let mut largest = 0.0_f64;
            for i in 0..48_000 {
                if jumps && i % 1237 == 0 {
                    settings.cutoff_fine = -settings.cutoff_fine;
                    engine.set(settings);
                    if steps {
                        engine.fine.jump(fine_octaves(settings.cutoff_fine));
                    }
                }
                let x = 0.25 * (2.0 * PI * 110.0 * i as f64 / FS).sin();
                let mut y = engine.process(x, x).0;
                for filter in &mut filters {
                    y = filter.process(y);
                }
                if i > 6000 {
                    largest = largest.max(y.abs());
                }
            }
            db(largest)
        };
        let (still, glides, steps) = (highs(false, false), highs(true, false), highs(true, true));
        eprintln!(
            "{model:?} {factor:?}: over 8 kHz {glides:.1} dBFS, {steps:.1} without the glide, {still:.1} with no jumps"
        );
        assert!(
            glides < steps - 12.0 && glides < -80.0,
            "{model:?}: {glides} {steps}"
        );
    }
}

/// `Engine::process` as Semla 0.11.3 had it (commit 21e7213), word for word: no Asymmetry, no DC block.
fn process_of_0_11_3(engine: &mut Engine, left: f64, right: f64) -> (f64, f64) {
    let drive = engine.drive.advance();
    let output = engine.output.advance();
    let mix = engine.mix.advance();
    let noise = engine.noise.next([left, right]);
    if let Some(open) = engine.sequencer.advance() {
        engine.modulator.gate(open);
    }
    engine.modulator.advance([left, right]);
    if engine.vintage.advance() {
        engine.set_channels();
    }
    let [left_offset, right_offset] = engine.vintage.offsets().map(|o| o.octaves);
    let latency = engine.latency() as usize;
    let times = engine.factor.times();
    // The way into the filter: half the latency, in samples at the filter's rate.
    let way_in = latency * times / 2;
    let mut high = [[0.0; 4]; 2];
    let mut dry = [0.0; 2];
    for (ch, x) in [left, right].into_iter().enumerate() {
        dry[ch] = engine.dry[ch].next(x, latency);
        let mut filtered = x * drive;
        if let Some(noise) = noise {
            filtered += noise[ch];
        }
        engine.oversamplers[ch].up(engine.factor, filtered, &mut high[ch]);
    }
    // (Sample by sample across both channels: the cutoff's glide is shared.)
    #[allow(clippy::needless_range_loop)]
    for i in 0..times {
        // (The envelope's are the sound's, so they wait for it; the drift is too slow to matter.)
        let back = way_in - i.min(way_in);
        let rows = engine.sequencer.before(back, times);
        let octaves = engine.modulator.octaves_before(back, times) + rows.octaves;
        let fine = engine.fine.advance();
        let octaves = [octaves + left_offset + fine, octaves + right_offset + fine];
        if engine.cutoff.is_moving() || octaves != engine.octaves {
            engine.octaves = octaves;
            let hz = engine.cutoff.advance();
            for (channel, octaves) in engine.channels.iter_mut().zip(octaves) {
                channel.set_cutoff(modulated_cutoff(hz, octaves));
            }
        }
        let outputs = engine.mixer.advance_with(&rows);
        for (ch, channel) in engine.channels.iter_mut().enumerate() {
            high[ch][i] = channel.process(high[ch][i], &outputs);
        }
        if !engine.low_cut.is_open() {
            [high[0][i], high[1][i]] = engine.low_cut.process([high[0][i], high[1][i]]);
        }
        if !engine.tone.is_open() {
            [high[0][i], high[1][i]] = engine.tone.process([high[0][i], high[1][i]], drive);
        }
    }
    let gain = output / drive;
    let mut out = [0.0; 2];
    for (ch, y) in out.iter_mut().enumerate() {
        // (Output is in both terms, which is the same as after the sum: so that at Mix 1 this is
        // the wet signal alone, and at Mix 0 the dry one, to the last bit.)
        let wet = engine.oversamplers[ch].down(engine.factor, &high[ch]) * gain;
        *y = protect(if mix == 1.0 {
            wet
        } else if mix == 0.0 {
            dry[ch] * output
        } else {
            (1.0 - mix) * (dry[ch] * output) + mix * wet
        });
    }
    (out[0], out[1])
}

/// Asymmetry at 0: 0.11.3's samples, bit for bit, whatever the other settings are, Cutoff Fine too.
#[test]
fn at_asymmetry_0_it_is_0_11_3_exactly() {
    for (model, factor) in models_and_factors() {
        let mut rng = Lcg(127);
        let mut settings = wild_settings(&mut rng, model);
        let mut new = Engine::new(FS, factor, settings);
        let mut old = new.clone();
        let mut beats = 0.0;
        for block in 0..600 {
            if block % 8 == 0 {
                settings = wild_settings(&mut rng, model);
                settings.cutoff_fine = 200.0 * rng.next() - 100.0;
            }
            let transport = (block % 50 < 40).then_some(crate::sequencer::Transport {
                beats,
                tempo: 140.0,
                loop_range: None,
            });
            beats += 64.0 * 140.0 / 60.0 / FS;
            let (note, velocity) = ((128.0 * rng.next()) as u8, rng.next());
            for engine in [&mut new, &mut old] {
                engine.set(settings);
                engine.transport(transport);
                if block % 3 == 0 {
                    engine.note_on(0, note, velocity);
                } else if block % 10 == 0 {
                    engine.all_notes_off();
                }
            }
            for _ in 0..64 {
                let (l, r) = (rng.next() - 0.5, rng.next() - 0.5);
                let (a, b) = (process_of_0_11_3(&mut old, l, r), new.process(l, r));
                assert_eq!(
                    (a.0.to_bits(), a.1.to_bits()),
                    (b.0.to_bits(), b.1.to_bits()),
                    "{model:?} {factor:?} block {block}"
                );
            }
        }
    }
}

/// A sine at 440 Hz, the cutoff, at the input level that puts the fundamental at `out_db`: the harmonics from the
/// fundamental on and the DC, relative to the fundamental, in dB; and that input level.
fn harmonics_at(settings: Settings, factor: Factor, out_db: f64) -> ([f64; 4], f64, f64) {
    let run = |level: f64| {
        let mut engine = Engine::new(FS, factor, settings);
        let (settle, n) = (FS as usize * 3 / 5, FS as usize / 10);
        let mut sums = [[0.0; 2]; 5];
        for i in 0..settle + n {
            let w = 2.0 * PI * 440.0 * i as f64 / FS;
            let y = engine.process(10f64.powf(level / 20.0) * w.sin(), 0.0).0;
            if i >= settle {
                for (k, [re, im]) in sums.iter_mut().enumerate() {
                    *re += y * (k as f64 * w).cos();
                    *im += y * (k as f64 * w).sin();
                }
            }
        }
        sums.map(|[re, im]| 2.0 * re.hypot(im) / n as f64)
    };
    let (mut low, mut high) = (-72.0, 0.0);
    for _ in 0..8 {
        let middle = 0.5 * (low + high);
        if db(run(middle)[1]) > out_db {
            high = middle;
        } else {
            low = middle;
        }
    }
    let h = run(low);
    let relative = |k: usize| db(h[k] / h[1]);
    ([1, 2, 3, 4].map(relative), relative(0) - db(2.0), low)
}

/// Even harmonics, in both models: none at 0; at 50 % the second is about 50 dB under a fundamental of −14 dBFS at
/// much resonance (what was asked for); it grows with the level, the resonance and Asymmetry. No DC.
#[test]
fn asymmetry_gives_even_harmonics() {
    let settings = |model, asymmetry, resonance| Settings {
        cutoff: 440.0,
        model,
        asymmetry,
        resonance,
        ..Settings::default()
    };
    std::thread::scope(|scope| {
        for model in [Model::Ota, Model::Clean] {
            scope.spawn(move || {
                let at = |asymmetry, resonance, level| {
                    let (h, dc, input) =
                        harmonics_at(settings(model, asymmetry, resonance), Factor::X2, level);
                    eprintln!(
                        "{model:?}, Asymmetry {:.0} %, Resonance {resonance}, out {level} dBFS (in {input:.1}): \
                         2nd {:.1}, 3rd {:.1}, 4th {:.1} dB, DC {dc:.0} dB",
                        100.0 * asymmetry, h[1], h[2], h[3]
                    );
                    assert!(dc < -80.0, "{model:?}: DC {dc}");
                    h[1]
                };
                // (At R = 0.005 the filter is still settling a little.)
                assert!(at(0.0, 0.81, -14.0) < -80.0 && at(0.0, 1.0, -14.0) < -80.0);
                for resonance in [0.81, 1.0] {
                    let middle = at(0.5, resonance, -14.0);
                    assert!((middle + 50.0).abs() < 2.0, "{middle}");
                    assert!((at(1.0, resonance, -14.0) - middle - 6.0).abs() < 1.0);
                    // (The clean model's is up against its own saturation at −14 dBFS.)
                    let quiet = at(0.5, resonance, -26.0);
                    assert!(quiet < middle - if model == Model::Ota { 10.0 } else { 4.0 });
                }
                assert!(at(0.5, 0.0, -14.0) < at(0.5, 1.0, -14.0) - 3.0);
            });
        }
    });
}

/// It is the same at every oversampling, within 1.5 dB (the clean model saturates its states once per sample, so this is not
/// a matter of course), and adds little aliasing.
#[test]
fn asymmetry_is_the_same_at_every_oversampling() {
    for model in [Model::Ota, Model::Clean] {
        let seconds = Factor::ALL.map(|factor| {
            let settings = Settings {
                cutoff: 440.0,
                model,
                asymmetry: 1.0,
                resonance: 0.81,
                ..Settings::default()
            };
            let y = crate::analysis::sine_through_engine(settings, factor, FS, 440.0, 0.06);
            let h = crate::analysis::harmonics(&y, FS, 440.0);
            // (Relative to the fundamental's square: the clean model holds that down a little more the higher
            // the rate, with or without asymmetry.)
            db(h[1] / (h[0] * h[0]))
        });
        eprintln!(
            "{model:?}: the 2nd at 1×, 2×, 4×, for the fundamental squared: {seconds:.2?} dB"
        );
        for second in seconds {
            assert!((second - seconds[0]).abs() < 1.5, "{model:?} {seconds:?}");
        }
        let [without, with] = [0.0, 1.0].map(|asymmetry| {
            let settings = Settings {
                cutoff: 5000.0,
                model,
                asymmetry,
                resonance: 0.9,
                drive_db: 12.0,
                ..Settings::default()
            };
            aliasing_db(settings, Factor::X2, FS, 4999.0, 0.25)
        });
        eprintln!("{model:?}: aliasing {without:.1} dB, with Asymmetry 100 % {with:.1} dB");
        assert!(with < without.max(-90.0) + 6.0);
    }
}

/// The whole engine at full Asymmetry, Resonance and Drive, the lowest Character and Vintage 100 %, at each
/// oversampling, the cutoff swept over its range: every sample's equation is solved.
#[test]
fn full_asymmetry_is_solved_in_the_engine() {
    for factor in Factor::ALL {
        let mut settings = Settings {
            resonance: 1.0,
            drive_db: 24.0,
            character: 1.0,
            asymmetry: 1.0,
            vintage: 1.0,
            ..Settings::default()
        };
        let mut engine = Engine::new(FS, factor, settings);
        let (mut residual, mut steps) = (0.0_f64, 0);
        for i in 0..3 * FS as usize / 2 {
            if i % 64 == 0 {
                settings.cutoff = 20.0 * 1000.0_f64.powf(0.5 - 0.5 * (i as f64 / 5000.0).cos());
                engine.set(settings);
            }
            let x = (2.0 * PI * 110.0 * i as f64 / FS).sin();
            engine.process(x, -x);
            for channel in &engine.channels {
                residual = residual.max(channel.ota.residual);
                steps = steps.max(channel.ota.iterations);
            }
        }
        eprintln!("{factor:?}: largest |F| {residual:.1e}, at most {steps} steps");
        assert!(residual < 1e-9, "{factor:?}: {residual}");
    }
}

/// No DC comes out, in any Mode, with BP, with Tone's Ladder after it and wherever Low Cut is, though the filter makes some. (Not at
/// the highest resonance with a hot signal: that wanders slowly by itself, without asymmetry too, and what
/// a second of it adds up to is not DC.)
#[test]
fn asymmetry_gives_no_dc() {
    std::thread::scope(|scope| {
        for (model, factor) in models_and_factors() {
            scope.spawn(move || {
                let (mut worst, mut made) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
                for (mode, bp, ladder, low_cut) in [
                    (0.0, false, false, low_cut::OPEN),
                    (0.5, false, false, low_cut::OPEN),
                    (1.0, false, false, low_cut::OPEN),
                    (0.0, true, false, low_cut::OPEN),
                    (0.0, false, true, low_cut::OPEN),
                    (0.0, false, false, 21.0),
                    (0.0, false, false, 1000.0),
                    (1.0, false, true, 200.0),
                ] {
                    let settings = Settings {
                        cutoff: 440.0,
                        mode,
                        bp,
                        low_cut,
                        model,
                        resonance: 0.8,
                        drive_db: 12.0,
                        asymmetry: 1.0,
                        tone: if ladder { 2000.0 } else { tone::OPEN },
                        tone_model: if ladder { ToneModel::Ladder } else { ToneModel::Clean },
                        tone_res: 0.5,
                        ..Settings::default()
                    };
                    let dc = |blocked: bool| {
                        let mut engine = Engine::new(FS, factor, settings);
                        let (mut sum, mut square) = (0.0, 0.0);
                        let n = FS as usize / 10;
                        for i in 0..10 * n {
                            if !blocked {
                                engine.dc_block.gain = 0.0;
                            }
                            let x = 0.2 * (2.0 * PI * 440.0 * i as f64 / FS).sin();
                            let y = engine.process(x, x).0;
                            if i >= 9 * n {
                                sum += y;
                                square += y * y;
                            }
                        }
                        db(sum.abs() / n as f64 / (square / n as f64).sqrt())
                    };
                    worst = worst.max(dc(true));
                    if low_cut == low_cut::OPEN {
                        made = made.max(dc(false));
                    }
                }
                eprintln!("{model:?} {factor:?}: DC at most {worst:.0} dB under the RMS, {made:.0} without the block");
                assert!(worst < -80.0 && made > -50.0, "{model:?} {factor:?}: {worst} {made}");
            });
        }
    });
}

/// No DC of its own: after a loud burst at full Asymmetry and Resonance, silence goes to exactly 0, also at the
/// lowest cutoffs, where an asymmetric saturation of the clean model's states could hold it up.
#[test]
fn asymmetry_doesnt_hold_the_filter_up() {
    std::thread::scope(|scope| {
        for (model, factor) in models_and_factors() {
            for (cutoff, resonance) in [
                (20.0, 0.0),
                (20.0, 0.8),
                (110.0, 0.95),
                (1000.0, 1.0),
                (20_000.0, 1.0),
            ] {
                scope.spawn(move || {
                    let mut settings = Settings {
                        cutoff,
                        resonance,
                        model,
                        drive_db: 24.0,
                        asymmetry: 1.0,
                        ..Settings::default()
                    };
                    for sign in [1.0, -1.0] {
                        let mut engine = Engine::new(FS, factor, settings);
                        for i in 0..FS as usize / 2 {
                            // (A half with DC, to push it as far aside as it goes.)
                            let x = sign * (0.5 + (2.0 * PI * cutoff * i as f64 / FS).sin());
                            engine.process(x, x);
                        }
                        // (100 frames in a row at 0: more than all the delays.)
                        let mut silent = 0;
                        for _ in 0..12 * FS as usize {
                            let out = engine.process(0.0, 0.0);
                            silent = if out == (0.0, 0.0) { silent + 1 } else { 0 };
                            if silent == 100 {
                                break;
                            }
                        }
                        assert_eq!(silent, 100, "{model:?} {factor:?} {cutoff} {resonance}");
                        settings.drive_db = 0.0;
                    }
                });
            }
        }
    });
}

/// Turned on, off and about in the middle of a sound, with the other settings at random: finite and held; and it
/// doesn't click: over 8 kHz far under what a jump without the glide gives, and quiet.
#[test]
fn asymmetry_can_be_automated() {
    std::thread::scope(|scope| {
        for (model, factor) in models_and_factors() {
            scope.spawn(move || {
                let mut rng = Lcg(41);
                let mut engine = Engine::new(FS, factor, Settings::default());
                for block in 0..3000 {
                    if block % 6 == 0 {
                        engine.set(Settings {
                            asymmetry: (2.0 * rng.next() - 0.5).clamp(0.0, 1.0),
                            ..wild_settings(&mut rng, model)
                        });
                        engine.note_on(0, (128.0 * rng.next()) as u8, rng.next());
                    }
                    if block % 100 == 0 {
                        engine.set_factor(Factor::ALL[(3.0 * rng.next()) as usize]);
                    }
                    for _ in 0..64 {
                        let (l, r) = engine.process(2.0 * rng.next() - 1.0, 2.0 * rng.next() - 1.0);
                        assert!(l.abs() <= CEILING && r.abs() <= CEILING, "{model:?} {l} {r}");
                    }
                }
                let highs = |jumps: bool, steps: bool| {
                    let mut settings = Settings {
                        cutoff: 400.0,
                        resonance: 0.8,
                        model,
                        asymmetry: 1.0,
                        ..Settings::default()
                    };
                    let mut engine = Engine::new(FS, factor, settings);
                    let mut filters = [(); 2].map(|_| {
                        let mut filter = crate::filter::Svf::new(FS);
                        filter.set_cutoff(8000.0);
                        filter.set_type(FilterType::Highpass);
                        filter.reset();
                        filter
                    });
                    let mut largest = 0.0_f64;
                    for i in 0..48_000 {
                        if jumps && i % 2237 == 0 {
                            settings.asymmetry = 1.0 - settings.asymmetry;
                            engine.set(settings);
                            if steps {
                                let beta = asymmetry_of(&settings);
                                engine.asymmetry.jump(beta);
                                for channel in &mut engine.channels {
                                    channel.set_asymmetry(beta);
                                }
                            }
                        }
                        let x = 0.25 * (2.0 * PI * 110.0 * i as f64 / FS).sin();
                        let mut y = engine.process(x, x).0;
                        for filter in &mut filters {
                            y = filter.process(y);
                        }
                        if i > 6000 {
                            largest = largest.max(y.abs());
                        }
                    }
                    db(largest)
                };
                let (still, glides, steps) = (highs(false, false), highs(true, false), highs(true, true));
                eprintln!(
                    "{model:?} {factor:?}: over 8 kHz {glides:.1} dBFS while it jumps 0 ↔ 100 %, {steps:.1} without \
                     the glide, {still:.1} at 100 %"
                );
                assert!(glides < -80.0 && glides <= steps.max(still + 6.0));
            });
        }
    });
}
