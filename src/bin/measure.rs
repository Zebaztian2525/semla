//! The filter's frequency response as a table in the terminal: measured (an FFT of the impulse
//! response at a level where tanh is linear) and in theory.
//!
//!   cargo run --bin measure -- [--type lp|hp|bp|notch] [--fc HZ] [--resonance 0–1] [--fs HZ]
//!
//! Defaults: low-pass, 1000 Hz, resonance 0, 48000 Hz. The resonance is the filter's own (R =
//! 1 − resonance); the plugin keeps it at 0.98 or less.

use semla::analysis::{measured_db, theory_db};
use semla::filter::FilterType;

const FREQUENCIES: [f64; 22] = [
    20.0, 50.0, 100.0, 200.0, 300.0, 400.0, 500.0, 600.0, 700.0, 800.0, 900.0, 1000.0, 1100.0,
    1200.0, 1500.0, 2000.0, 3000.0, 4000.0, 5000.0, 8000.0, 12000.0, 20000.0,
];

fn usage() -> ! {
    eprintln!("usage: measure [--type lp|hp|bp|notch] [--fc HZ] [--resonance 0-1] [--fs HZ]");
    std::process::exit(2)
}

fn main() {
    let (mut filter_type, mut fc, mut resonance, mut fs) =
        (FilterType::Lowpass, 1000.0, 0.0, 48000.0);
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let value = args.next().unwrap_or_else(|| usage());
        let number = || value.parse::<f64>().unwrap_or_else(|_| usage());
        match flag.as_str() {
            "--type" => {
                filter_type = match value.as_str() {
                    "lp" => FilterType::Lowpass,
                    "hp" => FilterType::Highpass,
                    "bp" => FilterType::Bandpass,
                    "notch" => FilterType::Notch,
                    _ => usage(),
                }
            }
            "--fc" => fc = number(),
            "--resonance" => resonance = number(),
            "--fs" => fs = number(),
            _ => usage(),
        }
    }
    if !(fc > 0.0 && (0.0..=1.0).contains(&resonance) && fs >= 8000.0) {
        usage();
    }
    println!(
        "{} fc {fc} Hz, resonance {resonance} (R = {:.2}), fs {fs} Hz",
        filter_type.key(),
        1.0 - resonance
    );
    println!(
        "{:>9}  {:>10}  {:>10}  {:>7}",
        "Hz", "measured", "theory", "diff"
    );
    for hz in FREQUENCIES.into_iter().filter(|&hz| hz < fs / 2.0) {
        let measured = measured_db(filter_type, fc, resonance, fs, hz);
        let theory = theory_db(filter_type, fc, resonance, fs, hz);
        let show = |db: f64| {
            if db < -200.0 {
                format!("{:>7}   ", "-inf")
            } else {
                format!("{db:>7.2} dB")
            }
        };
        let diff = if theory < -200.0 {
            "".to_owned()
        } else {
            // (Rounded first, so a difference of nothing shows as 0.000, not −0.000.)
            let diff = ((measured - theory) * 1000.0).round() / 1000.0 + 0.0;
            format!("{diff:>7.3}")
        };
        println!("{hz:>9}  {}  {}  {diff}", show(measured), show(theory));
    }
}
