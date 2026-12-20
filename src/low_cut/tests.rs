//! Low Cut alone: where its −3 dB is, how steep it is, that it is linear, and that nothing is left of it
//! when it is open. (In the engine: `engine::tests`.)

use super::*;
use crate::analysis::Spectrum;

fn settings(low_cut: f64) -> Settings {
    Settings {
        low_cut,
        ..Settings::default()
    }
}

/// −3 dB at Low Cut, within 0.1 dB, at every rate; flat above, with no bump; 12 dB per octave below.
#[test]
fn it_is_3_db_down_at_low_cut_and_falls_12_db_per_octave() {
    let mut worst = 0.0_f64;
    for rate in [44_100.0, 96_000.0, 192_000.0] {
        for low_cut in [21.0, 40.0, 100.0, 300.0, 1000.0] {
            let mut filter = LowCut::new(rate, &settings(low_cut));
            let response: Vec<f64> = (0..2 * rate as usize)
                .map(|i| filter.process([if i == 0 { 1.0 } else { 0.0 }; 2])[0])
                .collect();
            let spectrum = Spectrum::of(&response, rate);
            let at = spectrum.db_at(low_cut);
            worst = worst.max((at + 3.0).abs());
            assert!((at + 3.0).abs() < 0.1, "{low_cut} at {rate}: {at}");
            for i in 1..=40 {
                let above = spectrum.db_at((low_cut * 1.1_f64.powi(i)).round());
                assert!(above < 0.001, "{low_cut}: no resonance, {above}");
            }
            assert!(spectrum.db_at(10.0 * low_cut).abs() < 0.01);
            if low_cut >= 100.0 {
                let fall = spectrum.db_at(low_cut / 10.0) - spectrum.db_at(low_cut / 20.0);
                assert!((fall - 12.0).abs() < 0.1, "{low_cut}: {fall} dB per octave");
            }
        }
    }
    eprintln!("at Low Cut: at most {worst:.3} dB from −3");
}

/// No saturation: 100 times the input is 100 times the output.
#[test]
fn it_is_linear() {
    let (mut quiet, mut loud) = (
        LowCut::new(96_000.0, &settings(200.0)),
        LowCut::new(96_000.0, &settings(200.0)),
    );
    for i in 0..20_000 {
        let x = (i as f64 * 0.01).sin() + 0.3 * (i as f64 * 0.37).sin();
        let a = quiet.process([x, -x]);
        let b = loud.process([100.0 * x, -100.0 * x]);
        assert!((100.0 * a[0] - b[0]).abs() < 1e-9 && a[0] == -a[1]);
    }
}

/// Open from the start, and again 20 ms after it was closed: nothing runs.
#[test]
fn open_it_isnt_there() {
    let rate = 96_000.0;
    let mut low_cut = LowCut::new(rate, &settings(OPEN));
    assert!(low_cut.is_open());
    low_cut.set(&settings(300.0));
    assert!(!low_cut.is_open());
    for _ in 0..5000 {
        low_cut.process([0.5; 2]);
    }
    low_cut.set(&settings(OPEN));
    let mut left = 0;
    while !low_cut.is_open() {
        low_cut.process([0.5; 2]);
        left += 1;
    }
    assert!((left - 1920_i32).abs() <= 1, "{left}");
}
