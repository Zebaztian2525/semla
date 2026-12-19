//! The envelope's tests: its times against the documented definitions, the note stack, Legato, the
//! velocity, Keytrack and the audio trigger. `cargo test envelope -- --nocapture` prints the
//! measurements.

use super::*;

const FS: f64 = 48_000.0;

fn run(envelope: &mut Ahdsr, samples: usize) -> Vec<f64> {
    (0..samples).map(|_| envelope.advance()).collect()
}

/// Samples until `level` first is true, counted from 1 (a straight line between samples isn't
/// needed: the steps are a fraction of a percent).
fn first(levels: &[f64], is: impl Fn(f64) -> bool) -> usize {
    levels.iter().position(|&l| is(l)).expect("reached") + 1
}

/// Attack: the time from 0 to 1. Decay: the time until a thousandth of the way to Sustain is left.
/// Release: until a thousandth of its first level is left. Within 2 % at three sample rates, from
/// the shortest times to long ones. Hold: to the sample. Sustain: exactly.
#[test]
fn the_times_are_as_documented() {
    let mut worst = 0.0_f64;
    for fs in [44_100.0, 48_000.0, 96_000.0] {
        for (attack, hold, decay, sustain, release) in [
            (0.005, 0.0, 0.01, 0.5, 0.01),
            (0.02, 0.05, 0.3, 0.2, 0.5),
            (1.0, 0.2, 2.0, 0.8, 3.0),
            (10.0, 2.0, 10.0, 0.0, 10.0),
        ] {
            let settings = Settings {
                attack,
                hold,
                decay,
                sustain,
                release,
                ..Settings::default()
            };
            let mut envelope = Ahdsr::new(fs, &settings);
            assert_eq!(envelope.advance(), 0.0);
            envelope.trigger();
            let n = ((attack + hold + 2.5 * decay) * fs) as usize + 10;
            let levels = run(&mut envelope, n);
            let mut check = |what: &str, got: f64, want: f64| {
                let off = got / want - 1.0;
                worst = worst.max(off.abs());
                assert!(off.abs() < 0.02, "{what} at {fs}: {got} s, set to {want}");
            };
            let top = first(&levels, |l| l == 1.0);
            check("attack", top as f64 / fs, attack);
            // Hold: at 1 that many samples more.
            let held = levels.iter().filter(|l| **l == 1.0).count() - 1;
            assert!((held as f64 - hold * fs).abs() <= 1.0, "{held}");
            let falling = &levels[top + held..];
            let left = sustain + FALL_REST * (1.0 - sustain);
            check(
                "decay",
                first(falling, |l| l <= left * (1.0 + 1e-9)) as f64 / fs,
                decay,
            );
            assert_eq!(*levels.last().unwrap(), sustain, "sustain is exact");
            assert_eq!(envelope.stage(), Stage::Sustain);
            // Let go at the top, where there is a level whatever Sustain is.
            envelope.reset();
            envelope.trigger();
            run(&mut envelope, top);
            envelope.release();
            let levels = run(&mut envelope, (2.5 * release * fs) as usize);
            check(
                "release",
                first(&levels, |l| l <= FALL_REST * (1.0 + 1e-9)) as f64 / fs,
                release,
            );
            assert_eq!(*levels.last().unwrap(), 0.0);
            assert_eq!(envelope.stage(), Stage::Idle);
        }
    }
    eprintln!("A, D, R: at most {:.3} % from the time set", 100.0 * worst);
}

/// The shortest times are within a sample (at 0.5 ms, 24 samples at 48 kHz).
#[test]
fn the_shortest_times_are_within_a_sample() {
    let settings = Settings {
        attack: 0.0005,
        decay: 0.001,
        sustain: 0.0,
        ..Settings::default()
    };
    let mut envelope = Ahdsr::new(FS, &settings);
    envelope.trigger();
    let levels = run(&mut envelope, 200);
    assert_eq!(first(&levels, |l| l == 1.0), 24);
    let fallen = first(&levels[24..], |l| l <= FALL_REST * (1.0 + 1e-9));
    assert!(fallen.abs_diff(48) <= 1, "{fallen}");
}

/// The attack is a capacitor's charge toward 1.2 cut off at 1: halfway through its time it is at
/// 1.2·(1 − 1/√6) = 0.710; and the functions the window draws with are the same curves.
#[test]
fn the_curves_are_rc_curves() {
    let settings = Settings {
        attack: 0.1,
        decay: 0.1,
        sustain: 0.25,
        ..Settings::default()
    };
    let mut envelope = Ahdsr::new(FS, &settings);
    envelope.trigger();
    let levels = run(&mut envelope, 9600);
    assert!((levels[2399] - 1.2 * (1.0 - 1.0 / 6f64.sqrt())).abs() < 1e-9);
    for t in [0.1, 0.5, 0.9] {
        let at = (t * 4800.0) as usize;
        assert!((levels[at - 1] - attack_level(t)).abs() < 1e-9);
        assert!((attack_time(levels[at - 1]) - t).abs() < 1e-9);
        let decay = 0.25 + 0.75 * fall_level(t);
        assert!((levels[4800 + at - 1] - decay).abs() < 1e-9);
    }
}

/// Started again while it sounds it goes on from its level: no step down, and no step up larger
/// than the attack's own.
#[test]
fn a_new_start_goes_on_from_the_level() {
    let settings = Settings {
        attack: 0.01,
        ..Settings::default()
    };
    let mut envelope = Ahdsr::new(FS, &settings);
    let mut last = 0.0;
    let steepest = ATTACK_TARGET * (1.0 - envelope.attack_left);
    for start in 0..20 {
        envelope.trigger();
        for i in 0..1 + 331 * start {
            if i == 200 * start {
                envelope.release();
            }
            let level = envelope.advance();
            assert!(level - last <= steepest + 1e-12, "{last} to {level}");
            last = level;
        }
    }
}

#[test]
fn the_stack_gives_the_latest_key_still_held() {
    let mut stack = NoteStack::new();
    assert_eq!(stack.top(), None);
    for note in [60, 64, 67] {
        stack.press((0, note));
    }
    stack.lift((0, 64));
    assert_eq!(stack.top(), Some((0, 67)));
    stack.lift((0, 67));
    assert_eq!(stack.top(), Some((0, 60)));
    // The same key on another channel is another key; one that isn't held changes nothing.
    stack.lift((1, 60));
    assert_eq!(stack.top(), Some((0, 60)));
    // Pressed twice, held once.
    stack.press((0, 60));
    stack.lift((0, 60));
    assert_eq!(stack.top(), None);
    // More than there is room for: the oldest are forgotten.
    for note in 0..100 {
        stack.press((0, note));
    }
    for note in (100 - NoteStack::ROOM as u8..100).rev() {
        assert_eq!(stack.top(), Some((0, note)));
        stack.lift((0, note));
    }
    assert_eq!(stack.top(), None);
}

fn modulator(settings: Settings) -> Modulator {
    let mut modulator = Modulator::new(FS, &settings);
    modulator.reset();
    modulator
}

fn advance(modulator: &mut Modulator, samples: usize) {
    for _ in 0..samples {
        modulator.advance([0.0; 2]);
    }
}

/// Overlapping notes: what each does to the envelope (a new start is Attack again) and the gate, in
/// both settings of Legato; and Keytrack follows the note that sounds.
#[test]
fn overlapping_notes_start_and_let_go_as_they_should() {
    use Stage::{Attack, Idle, Release, Sustain};
    enum Do {
        On(u8),
        Off(u8),
        AllOff,
    }
    use Do::{AllOff, Off, On};
    for legato in [false, true] {
        let settings = Settings {
            attack: 0.01,
            decay: 0.01,
            release: 0.05,
            sustain: 0.5,
            keytrack: 1.0,
            legato,
            ..Settings::default()
        };
        let mut m = modulator(settings);
        // Overlapping: a new start without Legato, none with it.
        let again = if legato { Sustain } else { Attack };
        for (step, (what, stage, note)) in [
            (On(60), Attack, 60),
            (On(64), again, 64),
            (On(67), again, 67),
            // Back to the latest held, with no new start.
            (Off(67), Sustain, 64),
            (Off(60), Sustain, 64),
            (On(72), again, 72),
            (Off(72), Sustain, 64),
            // The last one: the release. The cutoff stays at its note.
            (Off(64), Release, 64),
            (Off(64), Idle, 64),
            (On(48), Attack, 48),
            (Off(50), Sustain, 48),
            (On(52), again, 52),
            (AllOff, Release, 52),
            (On(55), Attack, 55),
            (AllOff, Release, 55),
        ]
        .into_iter()
        .enumerate()
        {
            match what {
                On(note) => m.note_on((0, note), 1.0),
                Off(note) => m.note_off((0, note)),
                AllOff => m.all_notes_off(),
            }
            advance(&mut m, 1);
            assert_eq!(m.envelope().stage(), stage, "Legato {legato}, step {step}");
            // (The envelope at its rest again, or Idle, before the next step.)
            advance(&mut m, 4799);
            let track = (note as f64 - 60.0) / 12.0;
            assert_eq!(m.octaves(), track, "Legato {legato}, step {step}");
        }
    }
}

/// A note with velocity 0 is the end of the note.
#[test]
fn velocity_0_lets_the_note_go() {
    let mut m = modulator(Settings::default());
    m.note_on((0, 60), 0.0);
    assert_eq!(m.envelope().stage(), Stage::Idle);
    m.note_on((0, 60), 0.8);
    advance(&mut m, 10);
    m.note_on((0, 60), 0.0);
    assert_eq!(m.envelope().stage(), Stage::Release);
}

/// Velocity 0 %: the whole amount whatever the velocity. 100 %: in proportion to it. 50 %: half of
/// the way. From the first sample of the note, and back up again with a harder note.
#[test]
fn the_velocity_scales_the_amount() {
    for (knob, velocity, part) in [
        (0.0, 0.1, 1.0),
        (0.0, 1.0, 1.0),
        (1.0, 0.25, 0.25),
        (1.0, 0.8, 0.8),
        (1.0, 1.0, 1.0),
        (0.5, 0.5, 0.75),
    ] {
        let settings = Settings {
            amount: 4.0,
            velocity: knob,
            sustain: 1.0,
            ..Settings::default()
        };
        let mut m = modulator(settings);
        m.note_on((0, 60), velocity);
        for _ in 0..1000 {
            m.advance([0.0; 2]);
            let want = 4.0 * part * m.envelope().level();
            assert!((m.octaves() - want).abs() < 1e-12, "{knob} {velocity}");
        }
        assert!((m.octaves() - 4.0 * part).abs() < 1e-12);
        // A harder note over it: there within a millisecond, without a jump.
        let mut last = m.octaves();
        m.note_on((0, 62), 1.0);
        for _ in 0..48 {
            m.advance([0.0; 2]);
            assert!((m.octaves() - last).abs() < 4.0 / 48.0 + 1e-9);
            last = m.octaves();
        }
        assert_eq!(last, 4.0);
    }
}

/// With Env Amount and Keytrack at 0 the octaves are exactly 0 whatever is played.
#[test]
fn nothing_is_moved_at_amount_0() {
    for trigger in [Trigger::Note, Trigger::Audio] {
        let mut m = modulator(Settings {
            trigger,
            velocity: 0.7,
            ..Settings::default()
        });
        for i in 0..20_000 {
            if i % 1000 == 0 {
                m.note_on((0, 40 + (i / 1000) as u8), 0.6);
            }
            m.advance([0.5; 2]);
            assert_eq!(m.octaves(), 0.0);
        }
        assert!(m.envelope().level() > 0.0, "it runs all the same");
    }
}

/// A drum loop: a kick (a decaying 55 Hz sine), a snare (decaying noise) and hats (short noise,
/// under the threshold), at 120 to the minute, over a noise floor. One start per kick and snare, on
/// its first sample over the threshold, and the gate closes before the next.
#[test]
fn each_hit_of_a_drum_loop_starts_the_envelope_once() {
    let beat = 24_000;
    let mut seed = 1u64;
    let mut noise = || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as f64 / (1u64 << 30) as f64 - 1.0
    };
    let hits = 32;
    let sound: Vec<f64> = (0..hits * beat)
        .map(|i| {
            let (hit, t) = (i / beat, (i % beat) as f64 / FS);
            let drum = if hit % 2 == 0 {
                0.8 * (-t / 0.1).exp() * (2.0 * std::f64::consts::PI * 55.0 * t).cos()
            } else {
                0.6 * (-t / 0.05).exp() * noise()
            };
            // Hats on the eighths, −30 dBFS.
            let hat = 0.03 * (-(((i + beat / 2) % beat) as f64) / FS / 0.02).exp() * noise();
            drum + hat + 0.001 * noise()
        })
        .collect();
    for threshold_db in [-24.0, -18.0, -12.0] {
        let mut detector = Detector::new(FS, threshold_db);
        let (mut opened, mut closed) = (vec![], vec![]);
        for (i, &x) in sound.iter().enumerate() {
            match detector.next([x, 0.7 * x]) {
                Some(true) => opened.push(i),
                Some(false) => closed.push(i),
                None => {}
            }
        }
        assert_eq!(opened.len(), hits, "{threshold_db} dB: {opened:?}");
        assert_eq!(closed.len(), hits, "{threshold_db} dB");
        let threshold = 10f64.powf(threshold_db / 20.0);
        for (hit, &at) in opened.iter().enumerate() {
            let over = sound[hit * beat..]
                .iter()
                .position(|x| x.abs() >= threshold);
            assert_eq!(
                at,
                hit * beat + over.unwrap(),
                "{threshold_db} dB, hit {hit}"
            );
        }
        for (open, close) in opened.iter().zip(&closed) {
            assert!(close - open >= (MIN_GATE_SECONDS * FS) as usize);
        }
        let latest = opened.iter().enumerate().map(|(i, at)| at - i * beat).max();
        eprintln!(
            "threshold {threshold_db} dB: {} starts for {hits} hits, at most {} samples into the hit",
            opened.len(),
            latest.unwrap()
        );
    }
}

/// A level that hovers around the threshold (±2 dB) opens the gate once, not over and over; and a
/// tone as low as 30 Hz holds it open.
#[test]
fn the_audio_trigger_doesnt_flutter() {
    for hz in [30.0, 55.0, 440.0] {
        let mut detector = Detector::new(FS, -20.0);
        let mut changes = 0;
        for i in 0..5 * 48_000 {
            let t = i as f64 / FS;
            let db = -20.0 + 2.0 * (2.0 * std::f64::consts::PI * 3.0 * t).sin();
            let x = 10f64.powf(db / 20.0) * (2.0 * std::f64::consts::PI * hz * t).sin();
            changes += detector.next([x, x]).is_some() as usize;
        }
        assert_eq!(changes, 1, "{hz} Hz");
    }
}

/// With the trigger Audio the sound starts and lets go of the envelope, notes don't, and Keytrack
/// is out; a change of trigger lets it go.
#[test]
fn the_audio_trigger_runs_the_envelope() {
    let settings = Settings {
        trigger: Trigger::Audio,
        keytrack: 1.0,
        amount: 1.0,
        ..Settings::default()
    };
    let mut m = modulator(settings);
    m.note_on((0, 72), 1.0);
    advance(&mut m, 100);
    assert_eq!(m.envelope().stage(), Stage::Idle);
    assert_eq!(m.octaves(), 0.0);
    m.advance([0.0, 0.5]);
    assert_eq!(m.envelope().stage(), Stage::Attack);
    m.all_notes_off();
    assert_eq!(m.envelope().stage(), Stage::Attack);
    advance(&mut m, 9600);
    assert_eq!(m.envelope().stage(), Stage::Release);
    m.advance([0.5, 0.0]);
    m.set(&Settings {
        trigger: Trigger::Note,
        ..settings
    });
    assert_eq!(m.envelope().stage(), Stage::Release);
}
