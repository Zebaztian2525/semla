//! The filter's frequency response and distortion as tables in the terminal.
//!
//!   cargo run --release --bin measure -- [--type lp|bp|hp|notch] [--fc HZ] [--resonance 0–1]
//!       [--model clean|ota] [--drive DB] [--output DB] [--character 0.25–4] [--oversample 1|2|4]
//!       [--level DBFS] [--fs HZ]
//!
//! Defaults: low-pass, 1000 Hz, resonance 0, OTA, Drive 0 dB, Output 0 dB, 2×, −12 dBFS,
//! 48000 Hz.
//!
//! - The response: the small-signal response (the filter alone, measured from its impulse
//!   response by FFT, next to the theory), and the response at `--level` through the whole
//!   engine (Drive, oversampling, Output, the protection), a sine per frequency.
//! - THD of a 220 Hz sine at `--level` through the whole engine, at Drive 0/6/12/24 dB and at
//!   the `--drive` given.
//!
//! The resonance is the knob's: each model keeps its least damping (clean R ≥ 0.02, OTA
//! R ≥ 0.005).

use semla::analysis::{db, measured_db_of, sine_through_engine, thd, theory_db};
use semla::engine::{Model, Settings, CLEAN_MIN_DAMPING};
use semla::filter::FilterType;
use semla::ota;
use semla::oversampling::Factor;

const FREQUENCIES: [f64; 22] = [
    20.0, 50.0, 100.0, 200.0, 300.0, 400.0, 500.0, 600.0, 700.0, 800.0, 900.0, 1000.0, 1100.0,
    1200.0, 1500.0, 2000.0, 3000.0, 4000.0, 5000.0, 8000.0, 12000.0, 20000.0,
];

fn usage() -> ! {
    eprintln!(
        "usage: measure [--type lp|hp|bp|notch] [--fc HZ] [--resonance 0-1] [--model clean|ota]\n\
         \x20              [--drive DB] [--output DB] [--character 0.25-4] [--oversample 1|2|4]\n\
         \x20              [--level DBFS] [--fs HZ]"
    );
    std::process::exit(2)
}

fn main() {
    let mut settings = Settings::default();
    let (mut factor, mut level_db, mut fs) = (Factor::X2, -12.0, 48000.0);
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let value = args.next().unwrap_or_else(|| usage());
        let number = || value.parse::<f64>().unwrap_or_else(|_| usage());
        match flag.as_str() {
            "--type" => {
                settings.filter_type = match value.as_str() {
                    "lp" => FilterType::Lowpass,
                    "hp" => FilterType::Highpass,
                    "bp" => FilterType::Bandpass,
                    "notch" => FilterType::Notch,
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
            "--oversample" => {
                factor = match value.as_str() {
                    "1" => Factor::X1,
                    "2" => Factor::X2,
                    "4" => Factor::X4,
                    _ => usage(),
                }
            }
            "--level" => level_db = number(),
            "--fs" => fs = number(),
            _ => usage(),
        }
    }
    if !(settings.cutoff > 0.0
        && (0.0..=1.0).contains(&settings.resonance)
        && (0.0..=24.0).contains(&settings.drive_db)
        && (-12.0..=12.0).contains(&settings.output_db)
        && (0.25..=4.0).contains(&settings.character)
        && level_db <= 6.0
        && fs >= 8000.0)
    {
        usage();
    }
    // The resonance the model's filter gets.
    let resonance = match settings.model {
        Model::Clean => settings.resonance.min(1.0 - CLEAN_MIN_DAMPING),
        Model::Ota => settings.resonance.min(1.0 - ota::MIN_DAMPING),
    };
    let amplitude = 10f64.powf(level_db / 20.0);
    let model = match settings.model {
        Model::Clean => "clean",
        Model::Ota => "OTA",
    };
    println!(
        "{model} {} fc {} Hz, resonance {} (R = {:.3}), Drive {} dB, Output {} dB, Character {}, \
         {}×, fs {fs} Hz",
        settings.filter_type.key(),
        settings.cutoff,
        settings.resonance,
        1.0 - resonance,
        settings.drive_db,
        settings.output_db,
        settings.character,
        factor.times(),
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
    for hz in FREQUENCIES.into_iter().filter(|&hz| hz < fs / 2.0) {
        let measured = measured_db_of(
            settings.model,
            settings.filter_type,
            settings.cutoff,
            resonance,
            fs,
            hz,
        );
        let theory = theory_db(settings.filter_type, settings.cutoff, resonance, fs, hz);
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
}
