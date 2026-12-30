//! The filter's frequency response and distortion as tables in the terminal.
//!
//!   cargo run --release --bin measure -- [--mode 0–1] [--bp on|off] [--type lp|bp|hp|notch]
//!       [--fc HZ] [--fine CENTS] [--resonance 0–1] [--model clean|ota] [--drive DB] [--output DB]
//!       [--character 1–3] [--asymmetry 0–100] [--lowcut HZ] [--tone HZ] [--slope 12|24]
//!       [--tone-model clean|ladder] [--tone-res 0–1] [--bass-comp 0–100] [--mix 0–100] [--noise 0–100] [--noise-mode follow|free]
//!       [--oversample 1|2|4] [--level DBFS] [--fs HZ]
//!       [--note C3[,E3,-,G3 …] [--velocity 1–127] [--gate MS]] [--attack MS] [--hold MS] [--decay MS]
//!       [--sustain 0–100] [--release MS] [--env-amount OCT] [--env-velocity 0–100]
//!       [--keytrack 0–100] [--priority last|low|high] [--glide MS]
//!       [--glide-mode always|legato] [--vintage 0–100] [--seed 0–4294967295]
//!       [--pattern STEPS [--bpm BPM] [--start BEATS] [--rate 1/4|1/8|1/8T|1/16|1/16T|1/32]
//!       [--swing 50–75] [--gate-length 10–100] [--cutoff-depth 0–100] [--mode-depth 0–100]
//!       [--smooth 0–100]]
//!
//! Defaults: Mode 0 (low-pass), BP off, 1000 Hz, Cutoff Fine 0 cents, resonance 0, OTA, Drive 0 dB, Output 0 dB,
//! Character 2, Asymmetry 0 %, Low Cut 20 Hz (none), Tone 20000 Hz (none), Clean, 12 dB, Tone Res 0, Bass Comp 0 %, Mix 100 %, Noise 0 % (Follow), 2×, −12 dBFS, 48000 Hz. `--type` is short for a Mode and BP: lp Mode 0, notch
//! 0.5, hp 1, bp BP on.
//!
//! - The response: the small-signal response (the filter alone at the rate it runs at, its
//!   outputs mixed for Mode and BP, Low Cut, Tone, and the dry signal for Mix, measured from its impulse response by FFT), next to the
//!   theory, which is what the window's curve draws (`response`); and the response at `--level`
//!   through the whole engine (Drive, oversampling, Output, the protection), a sine per
//!   frequency.
//! - THD of a 220 Hz sine at `--level` through the whole engine, at Drive 0/6/12/24 dB and at
//!   the `--drive` given.
//! - With `--noise`: the noise's level at the filter's input, and at the output with no input and
//!   with a 220 Hz sine at `--level`. (The table and the THD then have the noise in them too.)
//!
//! - With `--note` (a name, C3 = 60, or a number): instead of the tables above, the envelope over
//!   time through the engine: a note at 0 ms, held for `--gate` (500 ms), and the cutoff it gives;
//!   and the filter's response while it is held at Sustain, against the theory at that cutoff.
//!   Several notes, with commas between: each is played a `--gate` after the one before, while those
//!   are held, and then they are let go in the same order, a `--gate` apart (to see `--priority` and
//!   `--glide`). `-` instead of a note: a pause, all of them let go of a `--gate` after the last (to see
//!   `--glide-mode`).
//!
//! - With `--pattern`: instead of the tables, the sequencer over time through the engine, with the
//!   host playing at `--bpm` (120) from `--start` (0, in quarter notes from the song's start) for one
//!   turn of the pattern, and then stopped: each step's sample, the gate, the envelope (with the
//!   trigger Seq, if the pattern has gates), the cutoff and Mode. STEPS: up to 16, with spaces or
//!   commas between (Length is their number), each `x` (a gate) or `-` (none), then, if wanted, octaves
//!   with their sign and `m` with a Mode: `"x+1 - x-0.5m1 -m0.25"`.
//!
//! - With `--vintage` (and `--seed`, 1 if not given): the unit first: each channel's tolerances, and
//!   its drift over ten minutes. After it, what goes through the engine (the response at `--level`,
//!   THD, `--note`) is the left channel of that unit; the small-signal response and the theory are
//!   the knobs', without Vintage.
//!
//! The resonance is the knob's: each model keeps its least damping (clean R ≥ 0.02, OTA
//! R ≥ 0.005).

use semla::analysis::{
    db, harmonics, measured_curve_db, rms, sine_through_engine, sines_through_db, thd,
};
use semla::engine::{
    effective_factor, fine_octaves, modulated_cutoff, Engine, Model, Settings, MAX_FINE_CENTS,
};
use semla::envelope::{GlideMode, Priority, Stage, Trigger};
use semla::filter::FilterType;
use semla::low_cut;
use semla::noise::{self, NoiseMode};
use semla::oversampling::Factor;
use semla::response::Curve;
use semla::sequencer::{self, Pattern, Rate, Transport};
use semla::tone::{self, Slope, ToneModel};
use semla::vintage::{self, Vintage, CHARACTER_TOLERANCE, CUTOFF_TOLERANCE, DAMPING_TOLERANCE};

const FREQUENCIES: [f64; 22] = [
    20.0, 50.0, 100.0, 200.0, 300.0, 400.0, 500.0, 600.0, 700.0, 800.0, 900.0, 1000.0, 1100.0,
    1200.0, 1500.0, 2000.0, 3000.0, 4000.0, 5000.0, 8000.0, 12000.0, 20000.0,
];

fn usage() -> ! {
    eprintln!(
        "usage: measure [--mode 0-1] [--bp on|off] [--type lp|hp|bp|notch] [--fc HZ]\n\
         \x20              [--fine -100-100] [--resonance 0-1] [--model clean|ota] [--drive DB] [--output DB]\n\
         \x20              [--character 1-3] [--asymmetry 0-100] [--lowcut HZ] [--tone HZ] [--slope 12|24]\n\
         \x20              [--tone-model clean|ladder] [--tone-res 0-1] [--bass-comp 0-100]\n\
         \x20              [--mix 0-100] [--noise 0-100]\n\
         \x20              [--noise-mode follow|free] [--oversample 1|2|4] [--level DBFS] [--fs HZ]\n\
         \x20              [--note C3[,E3,-,G3...] [--velocity 1-127] [--gate MS]] [--attack MS] [--hold MS]\n\
         \x20              [--decay MS] [--sustain 0-100] [--release MS] [--env-amount OCT]\n\
         \x20              [--env-velocity 0-100] [--keytrack 0-100] [--priority last|low|high] [--glide MS]\n\
         \x20              [--glide-mode always|legato]\n\
         \x20              [--vintage 0-100] [--seed 0-4294967295]\n\
         \x20              [--pattern \"x+1 - x-0.5m1 -m0.25\" [--bpm BPM] [--start BEATS]\n\
         \x20              [--rate 1/4|1/8|1/8T|1/16|1/16T|1/32] [--swing 50-75]\n\
         \x20              [--gate-length 10-100] [--cutoff-depth 0-100] [--mode-depth 0-100]\n\
         \x20              [--smooth 0-100]]"
    );
    std::process::exit(2)
}

/// A note's MIDI number from its name (C3 = 60, F#2, Bb4, C-2) or number.
fn note_number(text: &str) -> Option<u8> {
    if let Ok(number) = text.parse::<u8>() {
        return (number <= 127).then_some(number);
    }
    let letter = text.chars().next()?.to_ascii_uppercase();
    let step = [
        ('C', 0),
        ('D', 2),
        ('E', 4),
        ('F', 5),
        ('G', 7),
        ('A', 9),
        ('B', 11),
    ]
    .into_iter()
    .find(|(name, _)| *name == letter)?
    .1;
    let rest = &text[1..];
    let (sharp, octave) = if let Some(octave) = rest.strip_prefix('#') {
        (1, octave)
    } else if let Some(octave) = rest.strip_prefix('b') {
        (-1, octave)
    } else {
        (0, rest)
    };
    let number = (octave.parse::<i32>().ok()? + 2) * 12 + step + sharp;
    (0..=127).contains(&number).then_some(number as u8)
}

/// The unit: its tolerances, and its drift over ten minutes.
fn show_unit(settings: &Settings, fs: f64) {
    let (amount, seed) = (settings.vintage, settings.seed);
    println!("Vintage {} %, seed {seed}", 100.0 * amount);
    println!(
        "{:>14}  {:>8}  {:>9}  {:>9}",
        "tolerances", "cutoff", "damping R", "Character"
    );
    for (name, unit) in ["left", "right"].iter().zip(vintage::tolerances(seed)) {
        let percent = |x: f64| format!("{:+.2} %", 100.0 * amount * x);
        println!(
            "{name:>14}  {:>8}  {:>9}  {:>9}",
            percent(CUTOFF_TOLERANCE * unit.cutoff),
            percent(DAMPING_TOLERANCE * unit.damping),
            percent(CHARACTER_TOLERANCE * unit.character),
        );
    }
    println!(
        "{:>14}  {:>19}  {:>19}",
        "drift, s", "left (oct, Hz)", "right (oct, Hz)"
    );
    let mut unit = Vintage::new(fs, amount, seed);
    let fixed =
        vintage::tolerances(seed).map(|t| (1.0 + amount * CUTOFF_TOLERANCE * t.cutoff).log2());
    let mut largest = [0.0_f64; 2];
    let (seconds, every) = (600, 30);
    for i in 0..=seconds * fs as usize {
        unit.advance();
        let octaves = unit.offsets().map(|o| o.octaves);
        let drift = [octaves[0] - fixed[0], octaves[1] - fixed[1]];
        for (largest, drift) in largest.iter_mut().zip(drift) {
            *largest = largest.max(drift.abs());
        }
        if i % (every * fs as usize) == 0 {
            let show = |ch: usize| {
                let fine = fine_octaves(settings.cutoff_fine);
                let hz = modulated_cutoff(settings.cutoff, octaves[ch] + fine);
                format!("{:+.4}  {hz:>8.1} Hz", drift[ch])
            };
            println!("{:>14}  {}  {}", i / fs as usize, show(0), show(1));
        }
    }
    println!(
        "{:>14}  {:.4} oct left, {:.4} right",
        "at most ±", largest[0], largest[1]
    );
    println!();
}

/// One step: `x` or `-`, then octaves with their sign, then `m` and a Mode.
fn parse_step(text: &str) -> Option<(bool, f32, Option<f32>)> {
    let gate = match text.chars().next()? {
        'x' => true,
        '-' => false,
        _ => return None,
    };
    let (octaves, mode) = match text[1..].split_once('m') {
        Some((octaves, mode)) => (octaves, Some(mode.parse::<f32>().ok()?)),
        None => (&text[1..], None),
    };
    let octaves = match octaves {
        "" => 0.0,
        octaves => octaves.parse::<f32>().ok()?,
    };
    let fits = octaves.abs() <= sequencer::MAX_OCTAVES
        && mode.is_none_or(|mode| (0.0..=1.0).contains(&mode));
    fits.then_some((gate, octaves, mode))
}

/// The steps, and how many they are.
fn parse_pattern(text: &str) -> Option<(Pattern, usize)> {
    let steps: Option<Vec<_>> = text
        .split([' ', ','])
        .filter(|step| !step.is_empty())
        .map(parse_step)
        .collect();
    let steps = steps.filter(|steps| (1..=sequencer::STEPS).contains(&steps.len()))?;
    let mut pattern = Pattern::default();
    for (i, &(gate, octaves, mode)) in steps.iter().enumerate() {
        pattern.gates[i] = gate;
        pattern.cutoff[i] = octaves;
        pattern.mode[i] = mode;
    }
    Some((pattern, steps.len()))
}

/// The sequencer over time: the host plays one turn of the pattern, then stops.
fn play_pattern(settings: Settings, factor: Factor, fs: f64, bpm: f64, start: f64) {
    let seq = settings.sequencer;
    println!(
        "{} steps of {:?} at {bpm} BPM from {start} quarter notes, Swing {} %, Gate Length {} %, \
         Cutoff Depth {} %, Mode Depth {} %, Smooth {} %, fc {} Hz, Mode {}",
        seq.length,
        seq.rate,
        100.0 * seq.swing,
        100.0 * seq.gate,
        100.0 * seq.cutoff_depth,
        100.0 * seq.mode_depth,
        100.0 * seq.smooth,
        settings.cutoff,
        settings.mode,
    );
    println!(
        "{:>9}  {:>9}  {:>9}  {:>4}  {:>4}  {:>8}  {:>8}  {:>10}  {:>5}",
        "sample", "ms", "quarter", "step", "gate", "envelope", "octaves", "cutoff", "Mode"
    );
    let mut engine = Engine::new(fs, factor, settings);
    let per_frame = bpm / 60.0 / fs;
    let playing = (seq.length as f64 / seq.rate.per_beat() / per_frame).round() as usize;
    let stopped = ((settings.envelope.release + sequencer::SETTLE_SECONDS) * fs) as usize;
    // A line when a step starts, when the gate closes, and six times a step besides.
    let every = (playing / seq.length / 6).max(1);
    let (mut step, mut open, mut since) = (None, false, 0);
    for i in 0..playing + stopped {
        // (In blocks of 512, as a host does.)
        if i % 512 == 0 || i == playing {
            engine.transport((i < playing).then_some(Transport {
                beats: start + i as f64 * per_frame,
                tempo: bpm,
                loop_range: None,
            }));
        }
        engine.process(0.0, 0.0);
        let now = engine.sequencer();
        since += 1;
        if now.playing_step() == step && now.is_open() == open && since < every {
            continue;
        }
        (step, open, since) = (now.playing_step(), now.is_open(), 0);
        let octaves = octaves_left(&engine);
        println!(
            "{i:>9}  {:>9.3}  {:>9.4}  {:>4}  {:>4}  {:>8.4}  {octaves:>+8.4}  {:>7.1} Hz  {:>5.3}",
            1000.0 * i as f64 / fs,
            start + i as f64 * per_frame,
            step.map_or("–".to_owned(), |step| (step + 1).to_string()),
            if open { "on" } else { "" },
            engine.modulator().envelope().level(),
            modulated_cutoff(settings.cutoff, octaves),
            now.rows().mode_from(settings.mode),
        );
    }
}

/// All the octaves on the left channel's cutoff.
fn octaves_left(engine: &Engine) -> f64 {
    engine.fine()
        + engine.sequencer().rows().octaves
        + engine.modulator().octaves()
        + engine.vintage().offsets()[0].octaves
}

/// The envelope over time, from notes through the engine (each a `gate` after the one before, and let
/// go in the same order; `None`: all let go there), and the response with those still held at Sustain.
fn play_notes(
    settings: Settings,
    factor: Factor,
    fs: f64,
    notes: &[Option<u8>],
    velocity: f64,
    gate: f64,
) {
    let e = settings.envelope;
    println!(
        "Note {}, velocity {:.0}, held {:.0} ms: A {} ms, H {} ms, D {} ms, S {} %, R {} ms, \
         Env Amount {} oct, Velocity {} %, Keytrack {} % ({:?}, Glide {} ms {:?}), fc {} Hz",
        notes
            .iter()
            .map(|note| note.map_or("-".to_owned(), |note| note.to_string()))
            .collect::<Vec<_>>()
            .join(", "),
        127.0 * velocity,
        1000.0 * gate * notes.len() as f64,
        1000.0 * e.attack,
        1000.0 * e.hold,
        1000.0 * e.decay,
        100.0 * e.sustain,
        1000.0 * e.release,
        e.amount,
        100.0 * e.velocity,
        100.0 * e.keytrack,
        e.priority,
        1000.0 * e.glide,
        e.glide_mode,
        settings.cutoff,
    );
    println!(
        "{:>10}  {:<8}  {:>9}  {:>7}  {:>8}  {:>10}",
        "ms", "stage", "envelope", "follows", "octaves", "cutoff"
    );
    let mut engine = Engine::new(fs, factor, settings);
    let at = |n: usize| (n as f64 * gate * fs).round() as usize;
    let end = ((gate * (2 * notes.len() - 1) as f64 + 1.1 * e.release) * fs) as usize;
    // A line at every change of stage, and at 30 even steps.
    let every = (end / 30).max(1);
    let mut stage = Stage::Idle;
    for i in 0..=end {
        for (n, &note) in notes.iter().enumerate() {
            match note {
                Some(note) if i == at(n) => engine.note_on(0, note, velocity),
                Some(note) if i == at(notes.len() + n) => engine.note_off(0, note),
                None if i == at(n) => engine.all_notes_off(),
                _ => {}
            }
        }
        engine.process(0.0, 0.0);
        let envelope = engine.modulator().envelope();
        if envelope.stage() != stage || (i + 1) % every == 0 {
            stage = envelope.stage();
            let octaves = octaves_left(&engine);
            println!(
                "{:>10.2}  {:<8}  {:>9.5}  {:>7}  {octaves:>8.4}  {:>7.1} Hz",
                1000.0 * (i + 1) as f64 / fs,
                format!("{stage:?}"),
                envelope.level(),
                engine.modulator().followed(),
                modulated_cutoff(settings.cutoff, octaves),
            );
        }
    }

    // Held until it is at Sustain: the response there.
    let mut engine = Engine::new(fs, factor, settings);
    for &note in notes {
        match note {
            Some(note) => engine.note_on(0, note, velocity),
            None => engine.all_notes_off(),
        }
    }
    for _ in 0..((e.attack + e.hold + 2.5 * e.decay + 3.0 * e.glide) * fs) as usize {
        engine.process(0.0, 0.0);
    }
    let cutoff = modulated_cutoff(settings.cutoff, octaves_left(&engine));
    let curve = Curve {
        cutoff,
        ..curve_of(&settings, factor, fs)
    };
    let frequencies: Vec<f64> = FREQUENCIES
        .into_iter()
        .filter(|&hz| hz < 0.45 * fs)
        .collect();
    println!();
    println!("The response at Sustain, small signal, and the theory at {cutoff:.1} Hz:");
    println!(
        "{:>9}  {:>10}  {:>10}  {:>7}",
        "Hz", "engine", "theory", "diff"
    );
    let measured = sines_through_db(engine, fs, &frequencies, 1e-5);
    for (hz, measured) in frequencies.iter().zip(measured) {
        let measured = measured - settings.output_db;
        let theory = curve.db_at(*hz);
        println!(
            "{hz:>9}  {measured:>7.2} dB  {theory:>7.2} dB  {:>7.3}",
            measured - theory
        );
    }
}

fn curve_of(settings: &Settings, factor: Factor, fs: f64) -> Curve {
    Curve {
        model: settings.model,
        cutoff: modulated_cutoff(settings.cutoff, fine_octaves(settings.cutoff_fine)),
        resonance: settings.resonance,
        mode: settings.mode,
        bp: settings.bp,
        mix: settings.mix,
        low_cut: settings.low_cut,
        tone: settings.tone,
        slope: settings.slope,
        tone_model: settings.tone_model,
        tone_res: settings.tone_res,
        bass_comp: settings.bass_comp,
        rate: fs * effective_factor(factor, settings.model).times() as f64,
    }
}

fn main() {
    let mut settings = Settings::default();
    let (mut factor, mut level_db, mut fs) = (Factor::X2, -12.0, 48000.0);
    let (mut notes, mut velocity, mut gate) = (Vec::new(), 100.0, 0.5);
    let (mut pattern, mut bpm, mut start) = (false, 120.0, 0.0);
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let value = args.next().unwrap_or_else(|| usage());
        let number = || value.parse::<f64>().unwrap_or_else(|_| usage());
        match flag.as_str() {
            "--type" => {
                settings = settings.with_type(match value.as_str() {
                    "lp" => FilterType::Lowpass,
                    "hp" => FilterType::Highpass,
                    "bp" => FilterType::Bandpass,
                    "notch" => FilterType::Notch,
                    _ => usage(),
                })
            }
            "--mode" => settings.mode = number(),
            "--bp" => {
                settings.bp = match value.as_str() {
                    "on" => true,
                    "off" => false,
                    _ => usage(),
                }
            }
            "--fc" => settings.cutoff = number(),
            "--resonance" => settings.resonance = number(),
            "--model" => {
                settings.model = match value.as_str() {
                    "clean" => Model::Clean,
                    "ota" => Model::Ota,
                    _ => usage(),
                }
            }
            "--drive" => settings.drive_db = number(),
            "--output" => settings.output_db = number(),
            "--character" => settings.character = number(),
            "--lowcut" => settings.low_cut = number().clamp(low_cut::OPEN, low_cut::MAX_LOW_CUT),
            "--tone" => settings.tone = number().clamp(tone::MIN_TONE, tone::OPEN),
            "--slope" => {
                settings.slope = match value.as_str() {
                    "12" => Slope::Db12,
                    "24" => Slope::Db24,
                    _ => usage(),
                }
            }
            "--tone-model" => {
                settings.tone_model = match value.as_str() {
                    "clean" => ToneModel::Clean,
                    "ladder" => ToneModel::Ladder,
                    _ => usage(),
                }
            }
            "--tone-res" => settings.tone_res = number(),
            "--bass-comp" => settings.bass_comp = number() / 100.0,
            "--fine" => settings.cutoff_fine = number(),
            "--asymmetry" => settings.asymmetry = number() / 100.0,
            "--mix" => settings.mix = number() / 100.0,
            "--noise" => settings.noise = number() / 100.0,
            "--noise-mode" => {
                settings.noise_mode = match value.as_str() {
                    "follow" => NoiseMode::Follow,
                    "free" => NoiseMode::Free,
                    _ => usage(),
                }
            }
            "--oversample" => {
                factor = match value.as_str() {
                    "1" => Factor::X1,
                    "2" => Factor::X2,
                    "4" => Factor::X4,
                    _ => usage(),
                }
            }
            "--note" => {
                let numbers: Option<_> = value
                    .split(',')
                    .map(|text| match text {
                        "-" => Some(None),
                        text => note_number(text).map(Some),
                    })
                    .collect();
                notes = numbers.unwrap_or_else(|| usage());
            }
            "--velocity" => velocity = number(),
            "--gate" => gate = number() / 1000.0,
            "--attack" => settings.envelope.attack = number() / 1000.0,
            "--hold" => settings.envelope.hold = number() / 1000.0,
            "--decay" => settings.envelope.decay = number() / 1000.0,
            "--sustain" => settings.envelope.sustain = number() / 100.0,
            "--release" => settings.envelope.release = number() / 1000.0,
            "--env-amount" => settings.envelope.amount = number(),
            "--env-velocity" => settings.envelope.velocity = number() / 100.0,
            "--keytrack" => settings.envelope.keytrack = number() / 100.0,
            "--priority" => {
                settings.envelope.priority = match value.as_str() {
                    "last" => Priority::Last,
                    "low" => Priority::Low,
                    "high" => Priority::High,
                    _ => usage(),
                }
            }
            "--glide-mode" => {
                settings.envelope.glide_mode = match value.as_str() {
                    "always" => GlideMode::Always,
                    "legato" => GlideMode::Legato,
                    _ => usage(),
                }
            }
            "--glide" => settings.envelope.glide = number() / 1000.0,
            "--vintage" => settings.vintage = number() / 100.0,
            "--seed" => settings.seed = value.parse().unwrap_or_else(|_| usage()),
            "--pattern" => {
                let (steps, length) = parse_pattern(&value).unwrap_or_else(|| usage());
                settings.sequencer.on = true;
                settings.sequencer.pattern = steps;
                settings.sequencer.length = length;
                if steps.gates.contains(&true) {
                    settings.envelope.trigger = Trigger::Seq;
                }
                pattern = true;
            }
            "--bpm" => bpm = number(),
            "--start" => start = number(),
            "--rate" => {
                settings.sequencer.rate = match value.to_uppercase().as_str() {
                    "1/4" => Rate::Quarter,
                    "1/8" => Rate::Eighth,
                    "1/8T" => Rate::EighthTriplet,
                    "1/16" => Rate::Sixteenth,
                    "1/16T" => Rate::SixteenthTriplet,
                    "1/32" => Rate::ThirtySecond,
                    _ => usage(),
                }
            }
            "--swing" => settings.sequencer.swing = number() / 100.0,
            "--gate-length" => settings.sequencer.gate = number() / 100.0,
            "--cutoff-depth" => settings.sequencer.cutoff_depth = number() / 100.0,
            "--mode-depth" => settings.sequencer.mode_depth = number() / 100.0,
            "--smooth" => settings.sequencer.smooth = number() / 100.0,
            "--level" => level_db = number(),
            "--fs" => fs = number(),
            _ => usage(),
        }
    }
    let envelope = settings.envelope;
    let seq = settings.sequencer;
    if !(settings.cutoff > 0.0
        && settings.cutoff_fine.abs() <= MAX_FINE_CENTS
        && (0.0005..=10.0).contains(&envelope.attack)
        && (0.0..=2.0).contains(&envelope.hold)
        && (0.001..=10.0).contains(&envelope.decay)
        && (0.0..=1.0).contains(&envelope.sustain)
        && (0.001..=10.0).contains(&envelope.release)
        && (-8.0..=8.0).contains(&envelope.amount)
        && (0.0..=1.0).contains(&envelope.velocity)
        && (0.0..=1.0).contains(&envelope.keytrack)
        && (0.0..=1.0).contains(&envelope.glide)
        && (1.0..=127.0).contains(&velocity)
        && (0.0..=60.0).contains(&gate)
        && (0.0..=1.0).contains(&settings.resonance)
        && (0.0..=24.0).contains(&settings.drive_db)
        && (-12.0..=12.0).contains(&settings.output_db)
        && (0.0..=1.0).contains(&settings.mode)
        && (1.0..=3.0).contains(&settings.character)
        && (0.0..=1.0).contains(&settings.asymmetry)
        && (0.0..=1.0).contains(&settings.mix)
        && (0.0..=1.0).contains(&settings.tone_res)
        && (0.0..=1.0).contains(&settings.bass_comp)
        && (0.0..=1.0).contains(&settings.noise)
        && (0.0..=1.0).contains(&settings.vintage)
        && (sequencer::MIN_SWING..=sequencer::MAX_SWING).contains(&seq.swing)
        && (sequencer::MIN_GATE..=1.0).contains(&seq.gate)
        && (0.0..=1.0).contains(&seq.cutoff_depth)
        && (0.0..=1.0).contains(&seq.mode_depth)
        && (0.0..=1.0).contains(&seq.smooth)
        && (1.0..=999.0).contains(&bpm)
        && start.abs() <= 1e6
        && level_db <= 6.0
        && fs >= 8000.0)
    {
        usage();
    }
    if settings.vintage > 0.0 {
        show_unit(&settings, fs);
    }
    if pattern {
        play_pattern(settings, factor, fs, bpm, start);
        return;
    }
    if !notes.is_empty() {
        play_notes(settings, factor, fs, &notes, velocity / 127.0, gate);
        return;
    }
    let curve = curve_of(&settings, factor, fs);
    let amplitude = 10f64.powf(level_db / 20.0);
    let model = match settings.model {
        Model::Clean => "clean",
        Model::Ota => "OTA",
    };
    println!(
        "{model}, {}, fc {} Hz {:+} cents, resonance {} (R = {:.3}), Drive {} dB, Output {} dB, \
         Character {}, Asymmetry {} %, Mix {} %, Noise {} % ({:?}), {}×, fs {fs} Hz",
        if settings.bp {
            "BP".to_owned()
        } else {
            format!("Mode {}", settings.mode)
        },
        settings.cutoff,
        settings.cutoff_fine,
        settings.resonance,
        curve.damping(),
        settings.drive_db,
        settings.output_db,
        settings.character,
        100.0 * settings.asymmetry,
        100.0 * settings.mix,
        100.0 * settings.noise,
        settings.noise_mode,
        if effective_factor(factor, settings.model) == factor {
            format!("{}", factor.times())
        } else {
            format!(
                "{} (OTA runs at 2× at least)",
                effective_factor(factor, settings.model).times()
            )
        },
    );
    println!(
        "{:>9}  {:>10}  {:>10}  {:>7}  {:>14}",
        "Hz",
        "small sig.",
        "theory",
        "diff",
        format!("at {level_db} dBFS")
    );
    let show = |db: f64| {
        if db < -200.0 {
            format!("{:>7}   ", "-inf")
        } else {
            format!("{db:>7.2} dB")
        }
    };
    let frequencies: Vec<f64> = FREQUENCIES
        .into_iter()
        .filter(|&hz| hz < fs / 2.0)
        .collect();
    let small_signal = measured_curve_db(&curve, &frequencies);
    for (&hz, measured) in frequencies.iter().zip(small_signal) {
        let theory = curve.db_at(hz);
        let diff = if theory < -200.0 {
            "".to_owned()
        } else {
            // (Rounded first, so a difference of nothing shows as 0.000, not −0.000.)
            let diff = ((measured - theory) * 1000.0).round() / 1000.0 + 0.0;
            format!("{diff:>7.3}")
        };
        // The level of the sine's own frequency in the engine's output.
        let output = sine_through_engine(settings, factor, fs, hz, amplitude);
        let n = output.len() as f64;
        let (re, im) = output
            .iter()
            .enumerate()
            .fold((0.0, 0.0), |(re, im), (i, y)| {
                let w = 2.0 * std::f64::consts::PI * hz * i as f64 / fs;
                (re + y * w.cos(), im - y * w.sin())
            });
        let at_level = db(2.0 * (re * re + im * im).sqrt() / n / amplitude);
        println!(
            "{hz:>9}  {}  {}  {diff:>7}  {:>14}",
            show(measured),
            show(theory),
            show(at_level)
        );
    }
    println!();
    println!("THD, a 220 Hz sine at {level_db} dBFS through the engine:");
    let mut drives = vec![0.0, 6.0, 12.0, 24.0];
    if !drives.contains(&settings.drive_db) {
        drives.push(settings.drive_db);
    }
    for drive_db in drives {
        let d = thd(
            Settings {
                drive_db,
                ..settings
            },
            factor,
            fs,
            220.0,
            amplitude,
        );
        println!(
            "  Drive {drive_db:>5.1} dB: {:>8.3} %  ({:>6.1} dB)",
            100.0 * d,
            db(d)
        );
    }
    if settings.noise > 0.0 {
        println!();
        println!(
            "Noise {} %: {:.2} dBFS RMS at the filter's input (Follow: times the envelope)",
            100.0 * settings.noise,
            db(noise::gain(settings.noise))
        );
        let silent = rms(&sine_through_engine(settings, factor, fs, 220.0, 0.0));
        println!("  out with no input: {}", show(db(silent)).trim());
        // With the sine: what is left without its harmonics.
        let output = sine_through_engine(settings, factor, fs, 220.0, amplitude);
        let tone: f64 = harmonics(&output, fs, 220.0)
            .iter()
            .map(|a| a * a / 2.0)
            .sum();
        let rest = (rms(&output).powi(2) - tone).max(0.0).sqrt();
        println!("  out with the sine, besides it: {}", show(db(rest)).trim());
    }
}
