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

/// With the trigger Audio the sound starts and lets go of the envelope and notes don't, but they move
/// Keytrack; a change of trigger lets it go.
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
    assert_eq!(m.octaves(), 1.0);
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

/// Random notes, hits and gates, the same for all the modulators, for a block of up to 200 frames;
/// `heard` gets their octaves at every frame.
fn play_at_random(
    next: &mut dyn FnMut() -> f64,
    notes: bool,
    modulators: &mut [Modulator],
    mut heard: impl FnMut(&[Modulator]),
) {
    let (what, key, velocity) = (next(), (0, 36 + (12.0 * next()) as u8), next());
    let length = (1.0 + 200.0 * next()) as usize;
    let hit = if next() < 0.5 { 0.5 } else { 0.0 };
    for m in modulators.iter_mut() {
        match what {
            x if notes && x < 0.35 => m.note_on(key, velocity),
            x if notes && x < 0.7 => m.note_off(key),
            x if notes && x < 0.72 => m.all_notes_off(),
            x if x > 0.85 => m.gate(x > 0.9),
            _ => {}
        }
    }
    for _ in 0..length {
        for m in modulators.iter_mut() {
            m.advance([hit; 2]);
        }
        heard(modulators);
    }
}

fn at_random(mut state: u64) -> impl FnMut() -> f64 {
    move || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 33) as f64 / (1u64 << 31) as f64
    }
}

/// Keytrack, Note Priority and Glide follow the notes in the same way whatever the trigger is, bit for
/// bit, also while the trigger changes; in an old project they do nothing without the trigger Note.
#[test]
fn keytrack_is_the_same_with_every_trigger() {
    let mut next = at_random(5);
    let triggers = [Trigger::Note, Trigger::Audio, Trigger::Seq];
    let mut settings = Settings::default();
    let of = |settings: Settings, trigger, keytrack_note_only| Settings {
        trigger,
        keytrack_note_only,
        ..settings
    };
    // One for each trigger, one whose trigger changes, and two in an old project.
    let mut all: Vec<Modulator> = (0..6).map(|_| modulator(settings)).collect();
    let mut moved = 0;
    for block in 0..10_000 {
        if block % 20 == 0 {
            settings = Settings {
                keytrack: next(),
                priority: [Priority::Last, Priority::Low, Priority::High][(3.0 * next()) as usize],
                glide: (0.1 * next() - 0.03).max(0.0),
                glide_mode: if next() < 0.5 {
                    GlideMode::Always
                } else {
                    GlideMode::Legato
                },
                legato: next() < 0.5,
                ..settings
            };
        }
        if block % 7 == 0 {
            let any = triggers[(3.0 * next()) as usize];
            for (i, trigger) in triggers.into_iter().chain([any]).enumerate() {
                all[i].set(&of(settings, trigger, false));
            }
            all[4].set(&of(settings, Trigger::Audio, true));
            all[5].set(&of(settings, Trigger::Seq, true));
        }
        play_at_random(&mut next, true, &mut all, |all| {
            let want = all[0].octaves();
            for m in &all[1..4] {
                assert_eq!(m.octaves().to_bits(), want.to_bits(), "block {block}");
                assert_eq!(m.followed(), all[0].followed());
            }
            assert_eq!((all[4].octaves(), all[5].octaves()), (0.0, 0.0));
            moved += (want != 0.0) as usize;
        });
    }
    assert!(moved > 500_000, "{moved}");
}

/// An old project made new while notes are held and glide: nothing before it, then Keytrack is there in
/// 1 ms, without a jump, and from then on it is as if it had always been so.
#[test]
fn an_old_project_made_new_follows_without_a_jump() {
    for trigger in [Trigger::Audio, Trigger::Seq] {
        for glide in [0.0, 0.2] {
            let settings = Settings {
                trigger,
                keytrack: 1.0,
                glide,
                ..Settings::default()
            };
            let mut old = modulator(Settings {
                keytrack_note_only: true,
                ..settings
            });
            let mut new = modulator(settings);
            for (key, frames) in [(72, 5000), (84, 2000)] {
                for m in [&mut old, &mut new] {
                    m.note_on((0, key), 1.0);
                }
                for _ in 0..frames {
                    old.advance([0.0; 2]);
                    new.advance([0.0; 2]);
                    assert_eq!(old.octaves(), 0.0);
                }
            }
            old.set(&settings);
            let mut last = 0.0;
            for i in 0..20_000 {
                old.advance([0.0; 2]);
                new.advance([0.0; 2]);
                assert!((old.octaves() - last).abs() < 2.1 / 48.0, "{i}");
                last = old.octaves();
                if i >= 48 {
                    assert!((last - new.octaves()).abs() < 1e-12, "{i}");
                }
            }
            assert!(last > 1.9, "{last}");
        }
    }
}

/// Without notes Keytrack stays at C3 with every trigger: the octaves are the envelope's alone, as with
/// Keytrack at 0, and as in an old project, bit for bit.
#[test]
fn without_notes_keytrack_changes_nothing() {
    for trigger in [Trigger::Note, Trigger::Audio, Trigger::Seq] {
        let mut next = at_random(6);
        let of = |keytrack, keytrack_note_only| {
            modulator(Settings {
                trigger,
                amount: 3.0,
                keytrack,
                glide: 0.05,
                keytrack_note_only,
                ..Settings::default()
            })
        };
        let mut all = [of(1.0, false), of(0.0, false), of(1.0, true)];
        let mut moved = 0;
        for _ in 0..2000 {
            play_at_random(&mut next, false, &mut all, |all| {
                let octaves = all[0].octaves();
                for m in &all[1..] {
                    assert_eq!(octaves.to_bits(), m.octaves().to_bits(), "{trigger:?}");
                }
                moved += (octaves != 0.0) as usize;
            });
            assert_eq!(all[0].followed(), KEYTRACK_CENTRE);
        }
        assert_eq!(moved > 50_000, trigger != Trigger::Note, "{moved}");
    }
}

/// The [`Modulator`] as Semla 0.7 had it (commit 85a4e31), word for word: no priority, no glide.
#[derive(Debug, Clone)]
struct ModulatorOf07 {
    settings: Settings,
    envelope: Ahdsr,
    notes: NoteStack,
    detector: Detector,
    /// The velocity the envelope was started with, and the note Keytrack follows (the last one,
    /// also after it is let go).
    velocity: f64,
    key: u8,
    amount: Ramp,
    /// The velocity's part of the amount, and the keytrack in octaves.
    depth: Ramp,
    track: Ramp,
    history: History<1>,
}

impl ModulatorOf07 {
    fn new(sample_rate: f64, settings: &Settings) -> ModulatorOf07 {
        let steps = |seconds: f64| (seconds * sample_rate).round() as u32;
        ModulatorOf07 {
            settings: *settings,
            envelope: Ahdsr::new(sample_rate, settings),
            notes: NoteStack::new(),
            detector: Detector::new(sample_rate, settings.threshold_db),
            velocity: 1.0,
            key: KEYTRACK_CENTRE,
            amount: Ramp::new(steps(AMOUNT_SECONDS), settings.amount),
            depth: Ramp::new(steps(NOTE_SECONDS), 1.0),
            track: Ramp::new(steps(NOTE_SECONDS), 0.0),
            history: History::new(),
        }
    }

    fn depth_wanted(&self) -> f64 {
        1.0 - self.settings.velocity.clamp(0.0, 1.0) * (1.0 - self.velocity)
    }

    fn track_wanted(&self) -> f64 {
        match self.settings.trigger {
            Trigger::Note => {
                self.settings.keytrack * (self.key as f64 - KEYTRACK_CENTRE as f64) / 12.0
            }
            Trigger::Audio | Trigger::Seq => 0.0,
        }
    }

    fn set(&mut self, settings: &Settings) {
        if *settings == self.settings {
            return;
        }
        if settings.trigger != self.settings.trigger {
            // Whatever held the envelope open doesn't any more: the next note or hit starts it.
            self.envelope.release();
            self.detector.reset();
        }
        self.settings = *settings;
        self.envelope.set(settings);
        self.detector.set(settings.threshold_db);
        self.amount.set(settings.amount);
        self.depth.set(self.depth_wanted());
        self.track.set(self.track_wanted());
    }

    /// At rest: no notes, the envelope at 0, every glide at its end.
    fn reset(&mut self) {
        self.envelope.reset();
        self.notes.clear();
        self.detector.reset();
        self.velocity = 1.0;
        self.key = KEYTRACK_CENTRE;
        self.amount.jump(self.settings.amount);
        self.depth.jump(self.depth_wanted());
        self.track.jump(self.track_wanted());
        self.history = History::new();
    }

    fn start(&mut self, velocity: f64) {
        self.velocity = velocity.clamp(0.0, 1.0);
        let depth = self.depth_wanted();
        // From rest the depth is right from the first sample (the attack isn't blurred); while the
        // envelope is up it goes there in 1 ms, without a jump.
        if self.envelope.level() == 0.0 {
            self.depth.jump(depth);
        } else {
            self.depth.set(depth);
        }
        self.envelope.trigger();
    }

    /// A note, `velocity` 0–1 (0: the note is let go). It starts the envelope, unless Legato is on
    /// and another note is held.
    fn note_on(&mut self, key: Key, velocity: f64) {
        // (Also a NaN.)
        if velocity.is_nan() || velocity <= 0.0 {
            self.note_off(key);
            return;
        }
        let overlaps = self.notes.top().is_some();
        self.notes.press(key);
        self.key = key.1;
        self.track.set(self.track_wanted());
        if self.settings.trigger == Trigger::Note && !(self.settings.legato && overlaps) {
            self.start(velocity);
        }
    }

    /// A note let go: back to the latest of those still held (no new start), or, with none left,
    /// the envelope's release.
    fn note_off(&mut self, key: Key) {
        let held = self.notes.top().is_some();
        self.notes.lift(key);
        match self.notes.top() {
            Some((_, note)) => {
                self.key = note;
                self.track.set(self.track_wanted());
            }
            None if held => self.let_go(),
            None => {}
        }
    }

    /// Every note let go.
    fn all_notes_off(&mut self) {
        self.notes.clear();
        self.let_go();
    }

    /// The sequencer's gate opens or closes: with the trigger Seq it starts the envelope (at full
    /// velocity) or lets it go.
    fn gate(&mut self, open: bool) {
        if self.settings.trigger != Trigger::Seq {
            return;
        }
        if open {
            self.start(1.0);
        } else {
            self.envelope.release();
        }
    }

    fn let_go(&mut self) {
        if self.settings.trigger == Trigger::Note {
            self.envelope.release();
        }
    }

    /// The next frame at the host's rate (`input`: the sound, before Drive).
    #[inline]
    fn advance(&mut self, input: [f64; 2]) {
        if self.settings.trigger == Trigger::Audio {
            match self.detector.next(input) {
                Some(true) => self.start(1.0),
                Some(false) => self.envelope.release(),
                None => {}
            }
        }
        let level = self.envelope.advance();
        let octaves = self.amount.advance() * self.depth.advance() * level + self.track.advance();
        self.history.push([octaves]);
    }
}

/// The [`Modulator`] against an `$old` one, bit for bit, with random notes, hits, gates and settings
/// (`$more`: the ones the old one doesn't vary for both).
macro_rules! same_as {
    ($old:ident, $more:expr) => {{
        let mut state = 77_u64;
        let mut next = move || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 33) as f64 / (1u64 << 31) as f64
        };
        let mut settings = Settings::default();
        let mut new = Modulator::new(FS, &settings);
        let mut old = $old::new(FS, &settings);
        let mut moved = 0;
        for block in 0..20_000 {
            if block % 20 == 0 {
                settings = Settings {
                    attack: 0.0005 + 0.01 * next(),
                    decay: 0.001 + 0.05 * next(),
                    sustain: next(),
                    release: 0.001 + 0.05 * next(),
                    amount: 16.0 * next() - 8.0,
                    velocity: next(),
                    keytrack: (1.5 * next() - 0.25).clamp(0.0, 1.0),
                    trigger: match (6.0 * next()) as u32 {
                        0 => Trigger::Audio,
                        1 => Trigger::Seq,
                        _ => Trigger::Note,
                    },
                    legato: next() < 0.5,
                    // (As those had it.)
                    keytrack_note_only: true,
                    ..$more(&mut next)
                };
                new.set(&settings);
                old.set(&settings);
            }
            if next() < 0.001 {
                new.reset();
                old.reset();
            }
            let (what, key, velocity) = (next(), (0, 36 + (48.0 * next()) as u8), next());
            if what < 0.3 {
                new.note_on(key, velocity);
                old.note_on(key, velocity);
            } else if what < 0.6 {
                // (One of those held, mostly.)
                let key = old.notes.keys[..old.notes.held]
                    .get((what * 1000.0) as usize % old.notes.held.max(1))
                    .copied()
                    .unwrap_or(key);
                new.note_off(key);
                old.note_off(key);
            } else if what < 0.62 {
                new.all_notes_off();
                old.all_notes_off();
            } else if what < 0.7 {
                new.gate(what < 0.66);
                old.gate(what < 0.66);
            }
            for _ in 0..(1.0 + 200.0 * next()) as usize {
                let x = next() - 0.5;
                new.advance([x, -x]);
                old.advance([x, -x]);
                let octaves = old.history.before(0, 1)[0];
                assert_eq!(new.octaves().to_bits(), octaves.to_bits(), "block {block}");
                moved += (octaves != 0.0) as usize;
            }
        }
        assert!(moved > 500_000, "{moved}");
    }};
}

/// With Note Priority Last and Glide 0 the octaves are 0.7's, bit for bit, whatever the notes, the
/// hits, the gates and the other settings do.
#[test]
fn last_without_glide_is_0_7_exactly() {
    same_as!(ModulatorOf07, |_: &mut dyn FnMut() -> f64| {
        Settings::default()
    });
}

/// The [`Modulator`] as Semla 0.8 had it (commit b3e8d63), word for word: every note glides.
#[derive(Debug, Clone)]
struct ModulatorOf08 {
    settings: Settings,
    envelope: Ahdsr,
    notes: NoteStack,
    detector: Detector,
    /// The velocity the envelope was started with, and the note Keytrack follows (the last one,
    /// also after it is let go).
    velocity: f64,
    key: u8,
    /// A note has been played since the last reset: there is one to glide from.
    played: bool,
    amount: Ramp,
    /// The velocity's part of the amount; the keytrack in octaves, where it is going; the knob (0
    /// without the trigger Note), and how far the glide is behind, which it scales.
    depth: Ramp,
    track: Ramp,
    keytrack: Ramp,
    glide: Glide,
    history: History<1>,
}

impl ModulatorOf08 {
    fn new(sample_rate: f64, settings: &Settings) -> ModulatorOf08 {
        let steps = |seconds: f64| (seconds * sample_rate).round() as u32;
        ModulatorOf08 {
            settings: *settings,
            envelope: Ahdsr::new(sample_rate, settings),
            notes: NoteStack::new(),
            detector: Detector::new(sample_rate, settings.threshold_db),
            velocity: 1.0,
            key: KEYTRACK_CENTRE,
            played: false,
            amount: Ramp::new(steps(AMOUNT_SECONDS), settings.amount),
            depth: Ramp::new(steps(NOTE_SECONDS), 1.0),
            track: Ramp::new(steps(NOTE_SECONDS), 0.0),
            keytrack: Ramp::new(steps(NOTE_SECONDS), keytrack_of(settings)),
            glide: Glide::new(sample_rate, settings.glide),
            history: History::new(),
        }
    }

    fn depth_wanted(&self) -> f64 {
        1.0 - self.settings.velocity.clamp(0.0, 1.0) * (1.0 - self.velocity)
    }

    fn track_wanted(&self) -> f64 {
        match self.settings.trigger {
            Trigger::Note => {
                self.settings.keytrack * (self.key as f64 - KEYTRACK_CENTRE as f64) / 12.0
            }
            Trigger::Audio | Trigger::Seq => 0.0,
        }
    }

    /// Keytrack follows the note the priority picks of those held: over Glide, or (at 0, and for the
    /// first note there is) in 1 ms. With none held it stays where it is.
    fn follow(&mut self) {
        let Some((_, key)) = self.notes.pick(self.settings.priority) else {
            return;
        };
        let first = !std::mem::replace(&mut self.played, true);
        if key == self.key {
            return;
        }
        let pitch = |key: u8| (key as f64 - KEYTRACK_CENTRE as f64) / 12.0;
        let (old, new) = (pitch(self.key), pitch(key));
        self.key = key;
        if first || self.settings.glide <= 0.0 {
            self.track.set(self.track_wanted());
            return;
        }
        // The glide has the whole way between the notes, so that nothing moves now. (Where the track
        // was still on its way, after the knob or a note without a glide, it goes on in 1 ms.)
        let knob = self.keytrack.value();
        self.track.jump(self.track.value() + knob * (new - old));
        self.track.set(self.track_wanted());
        self.glide.start(old + self.glide.behind - new);
    }

    fn set(&mut self, settings: &Settings) {
        if *settings == self.settings {
            return;
        }
        if settings.trigger != self.settings.trigger {
            // Whatever held the envelope open doesn't any more: the next note or hit starts it.
            self.envelope.release();
            self.detector.reset();
        }
        self.settings = *settings;
        self.envelope.set(settings);
        self.detector.set(settings.threshold_db);
        self.amount.set(settings.amount);
        self.depth.set(self.depth_wanted());
        self.track.set(self.track_wanted());
        self.keytrack.set(keytrack_of(settings));
        self.glide.set(settings.glide);
        // (With another priority.)
        self.follow();
    }

    /// At rest: no notes, the envelope at 0, every glide at its end.
    fn reset(&mut self) {
        self.envelope.reset();
        self.notes.clear();
        self.detector.reset();
        self.velocity = 1.0;
        self.key = KEYTRACK_CENTRE;
        self.played = false;
        self.amount.jump(self.settings.amount);
        self.depth.jump(self.depth_wanted());
        self.track.jump(self.track_wanted());
        self.keytrack.jump(keytrack_of(&self.settings));
        self.glide.start(0.0);
        self.history = History::new();
    }

    fn start(&mut self, velocity: f64) {
        self.velocity = velocity.clamp(0.0, 1.0);
        let depth = self.depth_wanted();
        // From rest the depth is right from the first sample (the attack isn't blurred); while the
        // envelope is up it goes there in 1 ms, without a jump.
        if self.envelope.level() == 0.0 {
            self.depth.jump(depth);
        } else {
            self.depth.set(depth);
        }
        self.envelope.trigger();
    }

    /// A note, `velocity` 0–1 (0: the note is let go). It starts the envelope, unless Legato is on
    /// and another note is held.
    fn note_on(&mut self, key: Key, velocity: f64) {
        // (Also a NaN.)
        if velocity.is_nan() || velocity <= 0.0 {
            self.note_off(key);
            return;
        }
        let overlaps = self.notes.top().is_some();
        self.notes.press(key);
        self.follow();
        if self.settings.trigger == Trigger::Note && !(self.settings.legato && overlaps) {
            self.start(velocity);
        }
    }

    /// A note let go: back to the one the priority picks of those still held (no new start), or, with
    /// none left, the envelope's release.
    fn note_off(&mut self, key: Key) {
        let held = self.notes.top().is_some();
        self.notes.lift(key);
        match self.notes.top() {
            Some(_) => self.follow(),
            None if held => self.let_go(),
            None => {}
        }
    }

    /// Every note let go.
    fn all_notes_off(&mut self) {
        self.notes.clear();
        self.let_go();
    }

    /// The sequencer's gate opens or closes: with the trigger Seq it starts the envelope (at full
    /// velocity) or lets it go.
    fn gate(&mut self, open: bool) {
        if self.settings.trigger != Trigger::Seq {
            return;
        }
        if open {
            self.start(1.0);
        } else {
            self.envelope.release();
        }
    }

    fn let_go(&mut self) {
        if self.settings.trigger == Trigger::Note {
            self.envelope.release();
        }
    }

    /// The next frame at the host's rate (`input`: the sound, before Drive).
    #[inline]
    fn advance(&mut self, input: [f64; 2]) {
        if self.settings.trigger == Trigger::Audio {
            match self.detector.next(input) {
                Some(true) => self.start(1.0),
                Some(false) => self.envelope.release(),
                None => {}
            }
        }
        let level = self.envelope.advance();
        let mut octaves =
            self.amount.advance() * self.depth.advance() * level + self.track.advance();
        let keytrack = self.keytrack.advance();
        if self.glide.behind != 0.0 {
            octaves += keytrack * self.glide.advance();
        }
        self.history.push([octaves]);
    }
}

/// With Glide Mode Always the octaves are 0.8's, bit for bit, at any priority and glide.
#[test]
fn always_is_0_8_exactly() {
    same_as!(ModulatorOf08, |next: &mut dyn FnMut() -> f64| Settings {
        priority: [Priority::Last, Priority::Low, Priority::High][(3.0 * next()) as usize],
        glide: (next() - 0.2).max(0.0).powi(4),
        ..Settings::default()
    });
}

/// Keytrack alone, all of it, with this priority and glide.
fn keytracked(priority: Priority, glide: f64) -> Modulator {
    modulator(Settings {
        keytrack: 1.0,
        priority,
        glide,
        sustain: 0.5,
        ..Settings::default()
    })
}

/// D3 held, A3 added: Low stays on the D, High and Last go to the A. And back, whichever is let go
/// first; and chords let go of in every order. The notes start the envelope all the same.
#[test]
fn the_priority_picks_the_note() {
    const D: u8 = 62;
    const A: u8 = 69;
    let octaves = |note: u8| (note as f64 - 60.0) / 12.0;
    let on = |m: &mut Modulator, note| {
        m.note_on((0, note), 1.0);
        advance(m, 100);
        assert_eq!(m.envelope().stage(), Stage::Decay, "it started");
    };
    let off = |m: &mut Modulator, note| {
        m.note_off((0, note));
        advance(m, 100);
    };
    for (priority, both) in [(Priority::Low, D), (Priority::High, A), (Priority::Last, A)] {
        for first_off in [D, A] {
            let mut m = keytracked(priority, 0.0);
            on(&mut m, D);
            assert_eq!(m.octaves(), octaves(D));
            on(&mut m, A);
            assert_eq!(m.octaves(), octaves(both), "{priority:?}: D, then A");
            off(&mut m, first_off);
            let left = D + A - first_off;
            assert_eq!(m.octaves(), octaves(left), "{priority:?}: {left} is left");
            off(&mut m, left);
            assert_eq!(m.octaves(), octaves(left), "it stays at the last one");
            assert_eq!(m.envelope().stage(), Stage::Release);
        }
    }
    // Four notes pressed in one order, let go in every order.
    let pressed = [64, 60, 71, 67];
    for order in 0..24 {
        let mut rest = pressed.to_vec();
        let mut left = order;
        let released: Vec<u8> = (1..=4)
            .rev()
            .map(|n| {
                let note = rest.remove(left % n);
                left /= n;
                note
            })
            .collect();
        for priority in [Priority::Last, Priority::Low, Priority::High] {
            let mut m = keytracked(priority, 0.0);
            let mut held = Vec::new();
            let pick = |held: &[u8]| match priority {
                Priority::Last => *held.last().unwrap(),
                Priority::Low => *held.iter().min().unwrap(),
                Priority::High => *held.iter().max().unwrap(),
            };
            for note in pressed {
                on(&mut m, note);
                held.push(note);
                assert_eq!(m.octaves(), octaves(pick(&held)), "{priority:?} {held:?}");
            }
            for note in &released[..3] {
                off(&mut m, *note);
                held.retain(|n| n != note);
                assert_eq!(m.octaves(), octaves(pick(&held)), "{priority:?} {held:?}");
            }
        }
    }
    // Another priority while they are held moves it there.
    let mut m = keytracked(Priority::Last, 0.0);
    on(&mut m, D);
    on(&mut m, A);
    m.set(&Settings {
        priority: Priority::Low,
        ..m.settings
    });
    advance(&mut m, 100);
    assert_eq!(m.octaves(), octaves(D));
}

/// What starts the envelope is the same with every priority, Legato or not.
#[test]
fn the_priority_leaves_the_envelope_alone() {
    for legato in [false, true] {
        let levels = [Priority::Last, Priority::Low, Priority::High].map(|priority| {
            let mut m = modulator(Settings {
                legato,
                priority,
                velocity: 0.7,
                glide: 0.2,
                ..Settings::default()
            });
            let mut levels = vec![];
            for (note, velocity) in [(60, 0.5), (72, 1.0), (48, 0.2), (72, 0.0), (60, 0.0)] {
                m.note_on((0, note), velocity);
                for _ in 0..3000 {
                    m.advance([0.0; 2]);
                    levels.push((m.envelope().level(), m.depth.value()));
                }
            }
            levels
        });
        assert!(levels[0] == levels[1] && levels[0] == levels[2]);
    }
}

/// Glide: 63.2 % of the way after T/4.605 and 99 % after T, within 2 %, for small and large
/// intervals up and down, at three sample rates; it ends exactly on the note, and the keytrack scales
/// all of it.
#[test]
fn the_glide_takes_its_time() {
    let mut worst = 0.0_f64;
    for fs in [44_100.0, 48_000.0, 96_000.0] {
        for glide in [0.005, 0.02, 0.1, 0.5, 1.0] {
            for (from, to) in [(60, 61), (60, 72), (48, 84), (84, 36), (67, 64)] {
                for keytrack in [1.0, 0.4] {
                    let settings = Settings {
                        keytrack,
                        glide,
                        ..Settings::default()
                    };
                    let mut m = Modulator::new(fs, &settings);
                    // (The first note there is has none to glide from.)
                    m.note_on((0, from), 1.0);
                    advance(&mut m, (0.0011 * fs) as usize);
                    let octaves = |note: i32| keytrack * (note as f64 - 60.0) / 12.0;
                    let (start, end) = (octaves(from as i32), octaves(to as i32));
                    assert_eq!(m.octaves(), start);
                    m.note_on((0, to), 1.0);
                    let way: Vec<f64> = (0..(4.0 * glide * fs) as usize)
                        .map(|_| {
                            m.advance([0.0; 2]);
                            (m.octaves() - start) / (end - start)
                        })
                        .collect();
                    assert!(way.windows(2).all(|w| w[1] >= w[0] - 1e-12), "one way");
                    let time = |part: f64| first(&way, |w| w >= part * (1.0 - 1e-9)) as f64 / fs;
                    for (part, want) in
                        [(1.0 - (-1.0_f64).exp(), glide / 100f64.ln()), (0.99, glide)]
                    {
                        // (To the sample it is: at 1 ms a sample is 2 %.)
                        let off = ((time(part) - want).abs() - 1.0 / fs).max(0.0) / want;
                        worst = worst.max(off);
                        assert!(off < 0.02, "{fs} {glide} {from}→{to}: {part} off {off}");
                    }
                    assert_eq!(m.octaves(), end, "{fs} {glide} {from}→{to}");
                }
            }
        }
    }
    eprintln!(
        "the glide's times: at most {:.3} % off (and a sample)",
        100.0 * worst
    );
}

/// No jump anywhere, however short the glide is, with notes before the glide is done, the knobs and
/// the trigger moving: never faster than the whole range in 1 ms. And a new note in the middle of a
/// glide goes on from where it is, in the same time.
#[test]
fn the_glide_never_jumps() {
    for (glide, glide_mode) in [0.0, 0.0001, 0.001, 0.003, 0.05, 1.0]
        .into_iter()
        .flat_map(|glide| [(glide, GlideMode::Always), (glide, GlideMode::Legato)])
    {
        let mut settings = Settings {
            keytrack: 1.0,
            glide,
            glide_mode,
            ..Settings::default()
        };
        let mut m = modulator(settings);
        let mut last = 0.0;
        let mut biggest = 0.0_f64;
        let mut outside = 0;
        for i in 0..4000 {
            // (From C1 to C5: 4 octaves.)
            m.note_on((0, 36 + (i * 31 % 49) as u8), 1.0);
            // (Now and then a pause before the next.)
            if i % 4 == 1 {
                m.all_notes_off();
            }
            if i % 3 == 0 {
                settings.keytrack = [1.0, 0.3, 0.0, 0.8][i / 3 % 4];
                settings.glide = if i % 7 == 0 { 0.0 } else { glide };
                settings.trigger = if i % 33 == 0 {
                    Trigger::Seq
                } else {
                    Trigger::Note
                };
                m.set(&settings);
            }
            for _ in 0..(i * 17 % 90) {
                m.advance([0.0; 2]);
                biggest = biggest.max((m.octaves() - last).abs());
                last = m.octaves();
                // (The knob and a note moving in the same 1 ms, each in its own straight line, can
                // take it a little outside the notes' range, for less than that 1 ms.)
                outside = if last.abs() > 2.0 + 1e-9 {
                    outside + 1
                } else {
                    0
                };
                assert!(last.abs() <= 2.25 && outside < 48, "{last} {outside}");
            }
        }
        // (The pitch and the knob may both move.)
        assert!(biggest <= 1.01 * 2.0 * 4.0 / 48.0, "{glide}: {biggest}");
    }
    let mut m = keytracked(Priority::Last, 0.1);
    m.note_on((0, 48), 1.0);
    advance(&mut m, 100);
    m.note_on((0, 72), 1.0);
    advance(&mut m, 1042);
    let halfway = m.octaves();
    assert!((halfway - 0.264).abs() < 0.01, "{halfway}");
    m.note_on((0, 60), 1.0);
    advance(&mut m, 4800);
    assert!((m.octaves() / halfway - 0.01).abs() < 1e-4);
}

/// Keytrack alone, gliding for 100 ms only between overlapping notes.
fn legato(priority: Priority) -> Modulator {
    let always = keytracked(priority, 0.1);
    modulator(Settings {
        glide_mode: GlideMode::Legato,
        ..always.settings
    })
}

/// How far `m` has come, from `from` to `to`, after these samples.
fn way(m: &mut Modulator, from: u8, to: u8, samples: usize) -> f64 {
    advance(m, samples);
    let octaves = |note: u8| (note as f64 - 60.0) / 12.0;
    (m.octaves() - octaves(from)) / (octaves(to) - octaves(from))
}

/// Glide Mode Legato: overlapping notes glide sample for sample as with Always, back to a held note
/// too; a note after a pause is there in 1 ms, also in the middle of a glide and on the same key.
#[test]
fn legato_glides_only_between_overlapping_notes() {
    // (99 % after 4800 samples, 63.2 % after 1042.)
    let glides = |m: &mut Modulator, from, to| {
        assert!(
            (way(m, from, to, 1042) - 0.632).abs() < 0.005,
            "{from}→{to}"
        );
        assert!((way(m, from, to, 3758) - 0.99).abs() < 1e-4, "{from}→{to}");
        advance(m, 14_400);
    };
    for (priority, back) in [(Priority::Last, 48), (Priority::High, 60)] {
        let mut m = legato(priority);
        m.note_on((0, 48), 1.0);
        assert_eq!(way(&mut m, 60, 48, 48), 1.0, "the first note");
        m.note_on((0, 60), 1.0);
        glides(&mut m, 48, 60);
        m.note_on((0, 72), 1.0);
        glides(&mut m, 60, 72);
        // Back to one that is held (Last: the 60 is let go of before, which moves nothing).
        if back == 48 {
            m.note_off((0, 60));
            assert_eq!(way(&mut m, 48, 72, 100), 1.0);
        }
        m.note_off((0, 72));
        glides(&mut m, 72, back);
        // After a pause, however short: there at once.
        m.all_notes_off();
        assert_eq!(way(&mut m, 72, back, 1), 1.0, "let go, it stays");
        m.note_on((0, 84), 1.0);
        let half = way(&mut m, back, 84, 24);
        assert!((half - 0.5).abs() < 1e-9, "in a straight line: {half}");
        assert_eq!(way(&mut m, back, 84, 24), 1.0, "and there after 1 ms");
    }
    // Low: a note over the bass moves nothing, one under it glides, and back up.
    let mut m = legato(Priority::Low);
    m.note_on((0, 62), 1.0);
    advance(&mut m, 48);
    m.note_on((0, 69), 1.0);
    assert_eq!(way(&mut m, 60, 62, 100), 1.0);
    m.note_on((0, 50), 1.0);
    glides(&mut m, 62, 50);
    m.note_off((0, 50));
    glides(&mut m, 50, 62);

    // In the middle of a glide: let go, the glide goes on; the next note, also the one it was on its
    // way to, is there after 1 ms.
    for next in [72, 55] {
        let mut m = legato(Priority::Last);
        m.note_on((0, 48), 1.0);
        advance(&mut m, 48);
        m.note_on((0, 72), 1.0);
        let part = way(&mut m, 48, 72, 500);
        m.all_notes_off();
        assert!(way(&mut m, 48, 72, 100) > part + 0.05, "it goes on");
        m.note_on((0, next), 1.0);
        assert_eq!(way(&mut m, 48, next, 48), 1.0);
    }
    // A chord after a pause, all on one frame: at its note at once, whatever order it comes in. (A
    // frame later a note overlaps.)
    for chord in [[48, 52, 67], [67, 48, 52], [52, 67, 48]] {
        for (priority, note) in [(Priority::Low, 48), (Priority::High, 67)] {
            let mut m = legato(priority);
            m.note_on((0, 80), 1.0);
            advance(&mut m, 48);
            m.note_off((0, 80));
            advance(&mut m, 48);
            for key in chord {
                m.note_on((0, key), 1.0);
            }
            assert_eq!(way(&mut m, 80, note, 48), 1.0, "{chord:?} {priority:?}");
        }
    }
}

/// The two legatos have nothing to do with each other: the envelope does the same in either Glide
/// Mode, and the keytrack the same with Env Legato on or off.
#[test]
fn the_two_legatos_are_apart() {
    let run = |legato, glide_mode| {
        let mut m = modulator(Settings {
            keytrack: 1.0,
            glide: 0.05,
            legato,
            glide_mode,
            ..Settings::default()
        });
        let (mut levels, mut tracks) = (vec![], vec![]);
        for (note, velocity) in [(48, 1.0), (60, 1.0), (60, 0.0), (48, 0.0), (72, 1.0)] {
            m.note_on((0, note), velocity);
            for _ in 0..3000 {
                m.advance([0.0; 2]);
                levels.push(m.envelope().level());
                // (Env Amount is 0: the keytrack alone.)
                tracks.push(m.octaves());
            }
        }
        (levels, tracks)
    };
    use GlideMode::{Always, Legato};
    let [a, b, c, d] = [
        run(false, Always),
        run(false, Legato),
        run(true, Always),
        run(true, Legato),
    ];
    assert!(a.0 == b.0 && c.0 == d.0 && a.0 != c.0);
    assert!(a.1 == c.1 && b.1 == d.1 && a.1 != b.1);
    // The same until the pause.
    assert!(a.1[..12_000] == b.1[..12_000]);
}
