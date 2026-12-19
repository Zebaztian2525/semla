use super::*;

const FS: f64 = 48_000.0;

/// A fixed generator, 0–1.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) as f64 / (1u64 << 31) as f64
    }
}

/// Every step with a gate, on.
fn all_gates() -> Settings {
    Settings {
        on: true,
        pattern: Pattern {
            gates: [true; STEPS],
            ..Pattern::default()
        },
        ..Settings::default()
    }
}

/// A position as the host gives it (CLAP: whole 2⁻³¹ quarter notes).
fn as_clap(beats: f64) -> f64 {
    (beats * 2f64.powi(31)).round() / 2f64.powi(31)
}

/// What happened while it played: the gates (frame, opened) and the step at every frame.
#[derive(Default)]
struct Played {
    gates: Vec<(i64, bool)>,
    steps: Vec<usize>,
    rows: Vec<Rows>,
}

impl Played {
    fn opened(&self) -> Vec<i64> {
        self.gates.iter().filter(|g| g.1).map(|g| g.0).collect()
    }
}

/// Play from frame `from` of the song to frame `to`, at `tempo`, in blocks of `block()` frames.
fn play(
    sequencer: &mut Sequencer,
    fs: f64,
    tempo: f64,
    (from, to): (i64, i64),
    mut block: impl FnMut() -> i64,
) -> Played {
    let mut played = Played::default();
    let mut at = from;
    while at < to {
        let frames = block().min(to - at);
        sequencer.transport(Some(Transport {
            beats: as_clap(at as f64 * tempo / 60.0 / fs),
            tempo,
            loop_range: None,
        }));
        for i in 0..frames {
            if let Some(open) = sequencer.advance() {
                played.gates.push((at + i, open));
            }
            played.steps.push(sequencer.playing_step().unwrap());
            played.rows.push(sequencer.rows());
        }
        at += frames;
    }
    played
}

/// The sample a step `step / per_beat` quarter notes into the song starts on, in whole numbers: the
/// nearest one (of two as near, the earlier).
fn sample_of(step: i64, per_beat: i64, tempo: i64, fs: i64) -> i64 {
    let (num, den) = (step as i128 * 60 * fs as i128, (tempo * per_beat) as i128);
    -(den - 2 * num).div_euclid(2 * den) as i64
}

/// Every step starts on its very sample, at every tempo and rate, whatever the blocks are.
#[test]
fn every_step_starts_on_its_sample_whatever_the_block_size() {
    for fs in [44_100_i64, 48_000, 96_000] {
        for tempo in [90, 120, 174] {
            for rate in Rate::ALL {
                let settings = Settings {
                    rate,
                    ..all_gates()
                };
                let per_beat = rate.per_beat() as i64;
                // Two bars, a hundred bars into the song.
                let first = 400 * per_beat;
                let last = first + 8 * per_beat;
                let want: Vec<i64> = (first..last)
                    .map(|step| sample_of(step, per_beat, tempo, fs))
                    .collect();
                let range = (want[0], sample_of(last, per_beat, tempo, fs));
                let mut rng = Lcg(3);
                let sizes: [Option<i64>; 6] =
                    [Some(1), Some(37), Some(64), Some(480), Some(512), None];
                for size in sizes {
                    // (None: a new size between 1 and 512 for every block.)
                    let mut sequencer = Sequencer::new(fs as f64, &settings);
                    let played = play(&mut sequencer, fs as f64, tempo as f64, range, || {
                        size.unwrap_or_else(|| 1 + (512.0 * rng.next()) as i64)
                    });
                    assert_eq!(
                        played.opened(),
                        want,
                        "{fs} Hz, {tempo} BPM, {rate:?}, blocks of {size:?}"
                    );
                }
            }
        }
    }
}

/// Playing from anywhere lands on the right step at once: its rows from the first frame on (there in
/// 1 ms), and its gate only from the step's very start.
#[test]
fn playing_from_anywhere_is_on_the_right_step_at_once() {
    let mut settings = all_gates();
    settings.pattern.cutoff = std::array::from_fn(|step| step as f32 * 0.25 - 2.0);
    for length in [16, 13, 5] {
        settings.length = length;
        // At 120 BPM a sixteenth is 6000 samples.
        for (from, step, starts) in [
            (0, 0, true),
            (6000 * 1234, 1234, true),
            (6000 * 1234 + 1, 1234, true),
            (6000 * 1234 + 100, 1234, false),
            (6000 * 1234 + 5998, 1234, false),
            (-6000 * 3, -3, true),
        ] {
            let mut sequencer = Sequencer::new(FS, &settings);
            let played = play(&mut sequencer, FS, 120.0, (from, from + 6000), || 256);
            let want = (step as i64).rem_euclid(length as i64) as usize;
            assert_eq!(played.steps[0], want, "from {from}, length {length}");
            let opened = played.opened();
            assert_eq!(
                opened.first() == Some(&from),
                starts,
                "from {from}: {opened:?}"
            );
            // The row's value after 1 ms.
            if !matches!(from % 6000, 5998) {
                let octaves = played.rows[48].octaves;
                assert!(
                    (octaves - settings.pattern.cutoff[want] as f64).abs() < 1e-12,
                    "from {from}: {octaves}"
                );
            }
        }
    }
}

/// Swing moves the odd steps back by 2 · Swing − 1 steps, and leaves the even ones alone.
#[test]
fn swing_moves_the_odd_steps() {
    for (rate, samples) in [(Rate::Sixteenth, 6000.0), (Rate::EighthTriplet, 8000.0)] {
        for swing in [0.5, 0.55, 0.6, 2.0 / 3.0, 0.75] {
            let settings = Settings {
                rate,
                swing,
                ..all_gates()
            };
            let mut sequencer = Sequencer::new(FS, &settings);
            let played = play(&mut sequencer, FS, 120.0, (0, 32 * samples as i64), || 333);
            let want: Vec<i64> = (0..32)
                .map(|k| {
                    let late = if k % 2 == 1 { 2.0 * swing - 1.0 } else { 0.0 };
                    ((k as f64 + late) * samples).round() as i64
                })
                .collect();
            assert_eq!(played.opened(), want, "{rate:?} {swing}");
        }
    }
}

/// One start for each step with a gate, each time round; the gate is open for Gate Length of the
/// step (swing and all); at 100 % it goes on into the next.
#[test]
fn the_gates_open_once_a_step_for_gate_length() {
    let mut settings = all_gates();
    settings.pattern.gates = std::array::from_fn(|i| [0, 3, 4, 10, 15].contains(&i));
    for length in [16, 11] {
        for swing in [0.5, 0.7] {
            for gate in [0.1, 0.5, 1.0] {
                settings = Settings {
                    length,
                    swing,
                    gate,
                    ..settings
                };
                let rounds = 4;
                let steps = (rounds * length) as i64;
                let mut sequencer = Sequencer::new(FS, &settings);
                let played = play(&mut sequencer, FS, 120.0, (0, 6000 * steps), || 512);
                let on = (0..length).filter(|&i| settings.pattern.gates[i]).count();
                assert_eq!(played.opened().len(), rounds * on, "{length}");
                // Every gate's end, from its start.
                let sample = |beats: f64| (beats * 24_000.0).round() as i64;
                let mut want = Vec::new();
                for k in 0..steps {
                    if !settings.pattern.gates[settings.index(k)] {
                        continue;
                    }
                    let (start, end) = (settings.start_of(k), settings.start_of(k + 1));
                    want.push((sample(start), true));
                    let next_goes_on = gate == 1.0 && settings.pattern.gates[settings.index(k + 1)];
                    let close = sample(start + gate * (end - start));
                    if !next_goes_on && close < 6000 * steps {
                        want.push((close, false));
                    }
                }
                assert_eq!(
                    played.gates, want,
                    "length {length}, swing {swing}, gate {gate}"
                );
            }
        }
    }
}

/// The rows glide for Smooth of the step, in a straight line; at 0 % they are there in 1 ms. Depth
/// scales them, and a step without a Mode gives the knob back.
#[test]
fn the_rows_glide_for_smooth_of_the_step() {
    let mut settings = Settings {
        on: true,
        length: 4,
        ..Settings::default()
    };
    settings.pattern.cutoff[..4].copy_from_slice(&[0.0, 2.0, -1.0, 4.0]);
    settings.pattern.mode[..4].copy_from_slice(&[None, Some(1.0), Some(0.25), None]);
    for (smooth, glide) in [(0.0, 48), (0.5, 3000), (1.0, 6000)] {
        for depth in [1.0, 0.5] {
            settings = Settings {
                smooth,
                cutoff_depth: depth,
                mode_depth: depth,
                ..settings
            };
            let mut sequencer = Sequencer::new(FS, &settings);
            let played = play(&mut sequencer, FS, 120.0, (0, 48_000), || 100);
            for step in 5..8 {
                let (from, to) = (
                    settings.pattern.cutoff[(step - 1) % 4] as f64 * depth,
                    settings.pattern.cutoff[step % 4] as f64 * depth,
                );
                for i in [0, glide / 2 - 1, glide - 1, 5999] {
                    let part = ((i + 1) as f64 / glide as f64).min(1.0);
                    let got = played.rows[6000 * step + i].octaves;
                    let want = from + part * (to - from);
                    assert!(
                        (got - want).abs() < 1e-9,
                        "{smooth} {step} {i}: {got} {want}"
                    );
                }
            }
            // Mode with the knob at 0.6: the steps' own at the end of each.
            let mode = |step: usize| played.rows[6000 * step + 5999].mode_from(0.6);
            let blend = |value: f64| 0.6 + depth * (value - 0.6);
            for (step, want) in [(4, 0.6), (5, blend(1.0)), (6, blend(0.25)), (7, 0.6)] {
                assert!(
                    (mode(step) - want).abs() < 1e-9,
                    "step {step}: {}",
                    mode(step)
                );
            }
            // And never out of its range on the way.
            assert!(played
                .rows
                .iter()
                .all(|r| (0.25 - 1e-9..=1.0).contains(&r.mode_from(0.6))));
        }
    }
}

/// The host stops, or Seq goes off: the gate closes at once, the rows are at nothing after 20 ms, and
/// then it is as if it had never played.
#[test]
fn stopping_closes_the_gate_and_takes_the_rows_back() {
    let mut settings = all_gates();
    settings.gate = 1.0;
    settings.pattern.cutoff = [3.0; STEPS];
    settings.pattern.mode = [Some(1.0); STEPS];
    for off in [false, true] {
        let mut sequencer = Sequencer::new(FS, &settings);
        play(&mut sequencer, FS, 120.0, (0, 10_000), || 512);
        assert!(sequencer.is_open() && sequencer.is_running() && !sequencer.is_idle());
        if off {
            sequencer.set(&Settings {
                on: false,
                ..settings
            });
        } else {
            sequencer.transport(None);
        }
        assert_eq!(sequencer.advance(), Some(false));
        assert!(!sequencer.is_open() && !sequencer.is_running());
        assert_eq!(sequencer.playing_step(), None);
        let mut last = sequencer.rows().octaves;
        for i in 1..960 {
            assert_eq!(sequencer.advance(), None);
            let now = sequencer.rows().octaves;
            assert!(now <= last && last - now < 0.004, "{i}");
            last = now;
        }
        assert_eq!(sequencer.rows(), Rows::NONE);
        for _ in 0..HISTORY {
            sequencer.advance();
        }
        assert!(sequencer.is_idle());
    }
}

/// Off, or stopped, or with an empty pattern, it does nothing at all.
#[test]
fn off_stopped_or_empty_it_does_nothing() {
    let off = Settings {
        on: false,
        ..all_gates()
    };
    let empty = Settings {
        on: true,
        ..Settings::default()
    };
    for (settings, playing) in [(off, true), (all_gates(), false), (empty, true)] {
        let mut sequencer = Sequencer::new(FS, &settings);
        for block in 0..200 {
            sequencer.transport(playing.then_some(Transport {
                beats: block as f64 * 480.0 / 24_000.0,
                tempo: 120.0,
                loop_range: None,
            }));
            for _ in 0..480 {
                assert_eq!(sequencer.advance(), None);
                assert_eq!(sequencer.rows(), Rows::NONE);
                assert!(sequencer.is_idle());
            }
        }
    }
}

/// The host's loop, whatever way its blocks go round it: each step once each time round, from the
/// loop's start; also when a block's later parts count the position on past the end (nih-plug, when
/// automation splits a block).
#[test]
fn a_loop_goes_round_on_its_samples() {
    // At 174 BPM the loop's end isn't on a sample. A loop of 10 steps under a pattern of 16, from
    // step 4: steps 4–13 each time round.
    let tempo = 174.0;
    let per_frame = tempo / 60.0 / FS;
    let (start, end) = (1.0, 3.5);
    let settings = all_gates();
    for (split, parts) in [(false, 1), (true, 1), (true, 3)] {
        let mut sequencer = Sequencer::new(FS, &settings);
        let (mut beats, mut steps, mut at) = (start, Vec::new(), Vec::new());
        let (mut rng, mut frame) = (Lcg(8), 0_i64);
        while frame < 400_000 {
            let mut frames = 1 + (511.0 * rng.next()) as i64;
            if !split {
                // A host that ends a block at the loop's end.
                let left = ((end - beats) / per_frame).ceil() as i64;
                frames = frames.min(left.max(1));
            }
            // A block, in parts counted on from its start.
            let mut done = 0;
            for part in 0..parts {
                let len = if part == parts - 1 {
                    frames - done
                } else {
                    (frames - done) / 2
                };
                if len == 0 {
                    continue;
                }
                sequencer.transport(Some(Transport {
                    beats: as_clap(beats + done as f64 * per_frame),
                    tempo,
                    loop_range: Some((start, end)),
                }));
                for i in 0..len {
                    if sequencer.advance() == Some(true) {
                        at.push(frame + done + i);
                        steps.push(sequencer.playing_step().unwrap());
                    }
                }
                done += len;
            }
            frame += frames;
            beats += frames as f64 * per_frame;
            while beats >= end {
                beats -= end - start;
            }
        }
        let want: Vec<usize> = (0..steps.len()).map(|i| 4 + i % 10).collect();
        assert_eq!(steps, want, "split {split}, parts {parts}");
        // Steps evenly apart through every turn, to the sample.
        let step = 0.25 / per_frame;
        for (i, at) in at.iter().enumerate() {
            assert!(
                (*at as f64 - i as f64 * step).abs() <= 1.01,
                "{split} {parts}: {i}"
            );
        }
    }
}

/// A jump starts over at the new place: the gate of the step left closes.
#[test]
fn a_jump_closes_the_gate_and_goes_on_at_the_new_place() {
    let mut settings = all_gates();
    settings.gate = 1.0;
    let mut sequencer = Sequencer::new(FS, &settings);
    play(&mut sequencer, FS, 120.0, (0, 1000), || 500);
    // Into the middle of step 9.
    let played = play(
        &mut sequencer,
        FS,
        120.0,
        (6000 * 9 + 3000, 6000 * 11),
        || 500,
    );
    assert_eq!(played.steps[0], 9);
    assert_eq!(played.gates, [(57_000, false), (60_000, true)]);
}

/// A tempo that moves within the blocks (the host gives each block's first): positions a few samples
/// off the ones expected, and still every step once.
#[test]
fn a_moving_tempo_plays_every_step_once() {
    for (from, to) in [(90.0, 180.0), (180.0, 60.0)] {
        for size in [64_i64, 512, 1024] {
            let mut sequencer = Sequencer::new(FS, &all_gates());
            let (mut beats, mut steps) = (0.0, Vec::new());
            let blocks = (8.0 * FS) as i64 / size;
            for block in 0..blocks {
                let tempo_at = |block: f64| from + (to - from) * block / blocks as f64;
                sequencer.transport(Some(Transport {
                    beats,
                    tempo: tempo_at(block as f64),
                    loop_range: None,
                }));
                for _ in 0..size {
                    if sequencer.advance() == Some(true) {
                        steps.push(sequencer.clock.unwrap().step);
                    }
                }
                beats += size as f64 * tempo_at(block as f64 + 0.5) / 60.0 / FS;
            }
            let want: Vec<i64> = (0..steps.len() as i64).collect();
            assert_eq!(steps, want, "{from}–{to} BPM, blocks of {size}");
            assert!(steps.len() as f64 >= (beats * 4.0).floor());
        }
    }
}

/// Settings changed while it plays: no step is started twice or from its middle, whatever moves.
#[test]
fn changes_while_it_plays_start_no_step_twice() {
    let mut rng = Lcg(5);
    let mut settings = all_gates();
    let mut sequencer = Sequencer::new(FS, &settings);
    let mut last = f64::NEG_INFINITY;
    for block in 0..20_000_i64 {
        let here = block as f64 * 64.0 / 24_000.0;
        if rng.next() < 0.2 {
            match (5.0 * rng.next()) as usize {
                0 => settings.rate = Rate::ALL[(6.0 * rng.next()) as usize],
                1 => settings.swing = 0.5 + 0.25 * rng.next(),
                2 => settings.length = 1 + (16.0 * rng.next()) as usize,
                3 => settings.gate = 0.1 + 0.9 * rng.next(),
                _ => settings.pattern.cutoff[(16.0 * rng.next()) as usize] = 1.0,
            }
        }
        sequencer.set(&settings);
        sequencer.transport(Some(Transport {
            beats: here,
            tempo: 120.0,
            loop_range: None,
        }));
        for i in 0..64 {
            let now = here + i as f64 / 24_000.0;
            if sequencer.advance() == Some(true) {
                // On a step's start (or, where Swing just moved it, up to half a step after it)…
                let late = (now - sequencer.clock.unwrap().start) * settings.rate.per_beat();
                assert!((-0.01..0.501).contains(&late), "{block}: {late}");
                // …and never twice.
                assert!(now - last > 2.0 / 24_000.0, "{block}: {now} {last}");
                last = now;
            }
        }
    }
    // Rate changed right on a step both have: one start there.
    for before in [false, true] {
        let mut sequencer = Sequencer::new(FS, &all_gates());
        let faster = Settings {
            rate: Rate::ThirtySecond,
            ..all_gates()
        };
        let mut opened = Vec::new();
        let change = if before { 6000 } else { 6001 };
        let mut at = 0;
        for end in [change, 12_000] {
            opened.extend(play(&mut sequencer, FS, 120.0, (at, end), || 4096).opened());
            sequencer.set(&faster);
            at = end;
        }
        assert_eq!(opened, [0, 6000, 9000], "{before}");
    }
}

/// A gate taken away while it is open closes it; one added in the middle of a step waits for the
/// next time round.
#[test]
fn a_gate_edited_while_its_step_plays() {
    let mut settings = all_gates();
    settings.gate = 1.0;
    let mut sequencer = Sequencer::new(FS, &settings);
    play(&mut sequencer, FS, 120.0, (0, 1000), || 1000);
    settings.pattern.gates[0] = false;
    sequencer.set(&settings);
    let played = play(&mut sequencer, FS, 120.0, (1000, 2000), || 1000);
    assert_eq!(played.gates, [(1000, false)]);
    settings.pattern.gates[0] = true;
    sequencer.set(&settings);
    let played = play(&mut sequencer, FS, 120.0, (2000, 12_000), || 1000);
    assert_eq!(played.gates, [(6000, true)]);
}

/// Positions, tempos and loops no host should give don't break it.
#[test]
fn strange_transports_are_harmless() {
    let mut sequencer = Sequencer::new(FS, &all_gates());
    for beats in [f64::NAN, f64::INFINITY, -1e9, 1e9, 0.0] {
        for tempo in [f64::NAN, 0.0, -120.0, 1.0, 999.0] {
            for loop_range in [None, Some((0.0, 0.0)), Some((4.0, 1.0)), Some((0.0, 1e-9))] {
                sequencer.transport(Some(Transport {
                    beats,
                    tempo,
                    loop_range,
                }));
                for _ in 0..100 {
                    sequencer.advance();
                    assert!(sequencer.rows().octaves.is_finite());
                }
            }
        }
    }
}
