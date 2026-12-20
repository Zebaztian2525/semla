//! The ladder alone, as [`Tone`] runs it: its response against the analytic one, where its peak is, the bass,
//! how much it saturates, that it is always solved, and that everything in it dies out. (In the engine:
//! `engine::tests`.)

use super::*;
use crate::analysis::{db, harmonics, Spectrum};
use crate::tone::{corner, feedback};
use rustfft::num_complex::Complex;
use std::f64::consts::PI;

const RATES: [f64; 3] = [44_100.0, 96_000.0, 192_000.0];

fn at(tone: f64, rate: f64) -> Ladder {
    let mut ladder = Ladder::default();
    ladder.set_corner(corner(tone, rate, 1.0));
    ladder
}

/// What a small impulse gives, a second of it (under 500 Hz, where it rings longer, four), as a spectrum.
fn measured(tone: f64, k: f64, comp: f64, rate: f64) -> Spectrum {
    let mut ladder = at(tone, rate);
    let small = 1e-6;
    let seconds = if tone < 500.0 { 4 } else { 1 };
    let response: Vec<f64> = (0..seconds * rate as usize)
        .map(|i| ladder.process(if i == 0 { small } else { 0.0 }, k, comp) / small)
        .collect();
    Spectrum::of(&response, rate)
}

/// The analytic ladder, through the bilinear transform with the pole frequency prewarped. Written out
/// here on its own, stage by stage, not as the curve has it.
fn theory_db(hz: f64, tone: f64, k: f64, comp: f64, rate: f64) -> f64 {
    let w = (PI * hz / rate).tan() / (PI * tone / rate).tan();
    let stage = Complex::new(1.0, 0.0) / Complex::new(1.0, w);
    let open = stage * stage * stage * stage;
    db(((1.0 + comp * k) * open / (1.0 + k * open)).norm())
}

/// Small signals: the analytic ladder, within 0.1 dB, over Tone, Tone Res and Bass Comp at every rate.
#[test]
fn it_is_the_analytic_ladder() {
    let mut worst = 0.0_f64;
    for rate in RATES {
        for tone in [200.0, 750.0, 3000.0, 19_900.0] {
            for resonance in [0.0, 0.5, 0.9, 1.0] {
                for comp in [0.0, 0.7] {
                    let k = feedback(resonance);
                    let spectrum = measured(tone, k, comp, rate);
                    for hz in [
                        20.0,
                        0.25 * tone,
                        0.7 * tone,
                        0.95 * tone,
                        tone,
                        1.05 * tone,
                        1.5 * tone,
                        3.0 * tone,
                    ] {
                        let hz = hz.round();
                        if hz > 0.45 * rate {
                            continue;
                        }
                        let off = spectrum.db_at(hz) - theory_db(hz, tone, k, comp, rate);
                        worst = worst.max(off.abs());
                        assert!(
                            off.abs() < 0.1,
                            "{tone} Hz, {resonance}, {comp} at {rate}: {off} dB off at {hz} Hz"
                        );
                    }
                }
            }
        }
    }
    eprintln!("the ladder vs the analytic one: at most {worst:.1e} dB off");
}

/// Where the resonance peak is: within 1 % of Tone from Tone Res 0.98, and 12 dB down there without any.
#[test]
fn the_peak_is_at_tone() {
    for (resonance, within) in [(1.0, 0.01), (0.98, 0.01), (0.9, 0.04)] {
        let mut worst = 0.0_f64;
        for rate in RATES {
            for tone in [200.0, 750.0, 3000.0, 12_000.0] {
                let spectrum = measured(tone, feedback(resonance), 0.0, rate);
                let (mut peak, mut hz) = (0.0, 0.0);
                for i in (0.8 * 4.0 * tone) as usize..(1.2 * 4.0 * tone) as usize {
                    let here = spectrum.amplitude_at(i as f64 / 4.0);
                    if here > peak {
                        (peak, hz) = (here, i as f64 / 4.0);
                    }
                }
                worst = worst.max((hz / tone - 1.0).abs());
            }
        }
        eprintln!(
            "Tone Res {resonance}: the peak at most {:.2} % off",
            100.0 * worst
        );
        assert!(worst < within, "{resonance}: {worst}");
    }
    let flat = measured(1000.0, 0.0, 0.0, 96_000.0);
    assert!((flat.db_at(1000.0) + 12.04).abs() < 0.01);
    assert!((flat.db_at(435.0) + 3.01).abs() < 0.01);
}

/// At 0 Hz: 1/(1 + k) without Bass Comp, 1 with all of it, (1 + c·k)/(1 + k) between. With all of it also
/// when it is loud.
#[test]
fn the_bass_falls_as_the_resonance_rises_unless_compensated() {
    let dc = |level: f64, k: f64, comp: f64| {
        let mut ladder = at(1000.0, 96_000.0);
        let mut y = 0.0;
        for _ in 0..2 * 96_000 {
            y = ladder.process(level, k, comp);
        }
        db(y / level)
    };
    let mut worst = 0.0_f64;
    for i in 0..=10 {
        let k = feedback(i as f64 / 10.0);
        for (level, comp, want) in [
            (1e-4, 0.0, -db(1.0 + k)),
            (1e-4, 0.5, db((1.0 + 0.5 * k) / (1.0 + k))),
            (1e-4, 1.0, 0.0),
            (1.0, 1.0, 0.0),
        ] {
            let off = dc(level, k, comp) - want;
            worst = worst.max(off.abs());
            assert!(off.abs() < 0.1, "k {k}, {comp}, {level}: {off}");
        }
    }
    assert!((dc(1e-4, MAX_FEEDBACK, 0.0) + 13.89).abs() < 0.01);
    eprintln!("the bass: at most {worst:.1e} dB off");
}

/// The saturation as calibrated: THD of a sine, by its level, at a tenth of Tone and at it.
#[test]
fn the_saturation_is_mild() {
    let (rate, tone) = (96_000.0, 2000.0);
    let distorts = |resonance: f64, comp: f64, ratio: f64, level: f64| {
        let (hz, amplitude) = (ratio * tone, 10f64.powf(level / 20.0));
        let mut ladder = at(tone, rate);
        let out: Vec<f64> = (0..192_000)
            .map(|i| {
                let x = amplitude * (2.0 * PI * hz * i as f64 / rate).sin();
                ladder.process(x, feedback(resonance), comp)
            })
            .skip(96_000)
            .collect();
        let all = harmonics(&out, rate, hz);
        let over = all[1..].iter().map(|a| a * a).sum::<f64>().sqrt();
        (100.0 * over / all[0], db(all[0] / amplitude))
    };
    for (resonance, comp) in [(0.0, 0.0), (0.5, 0.0), (1.0, 0.0), (1.0, 1.0)] {
        let mut before = f64::INFINITY;
        for level in [-60.0, -18.0, -6.0, 0.0] {
            let (low, _) = distorts(resonance, comp, 0.1, level);
            let (half, _) = distorts(resonance, comp, 0.5, level);
            let (peak, gain) = distorts(resonance, comp, 1.0, level);
            eprintln!(
                "Tone Res {resonance}, Bass Comp {comp}, {level} dBFS: {low:.3} % at a tenth of Tone, \
                 {half:.3} % at half, {peak:.3} % and {gain:.2} dB at it"
            );
            assert!(low < 2.5 && half < 8.5 && peak < 1.0);
            // (The peak is held down, the louder the more.)
            assert!(gain < before + 1e-6, "{gain} {before}");
            before = gain;
        }
    }
}

/// Every sample is solved, whatever the settings and however loud: white noise up to +24 dBFS at 2×, and up
/// to +12 dBFS at 1× with Tone near the top, where Newton's steps alone don't get there. And the two ways
/// give the same.
#[test]
fn it_is_solved_at_every_sample() {
    let (mut worst, mut most, mut apart) = (0.0_f64, 0, 0.0_f64);
    for (rate, peak) in [
        (44_100.0, 1.0),
        (44_100.0, 4.0),
        (88_200.0, 16.0),
        (192_000.0, 16.0),
    ] {
        for tone in [200.0, 5000.0, 12_000.0, 19_999.0] {
            for (resonance, comp) in [(0.0, 0.0), (0.5, 0.5), (1.0, 0.0), (1.0, 1.0)] {
                let mut ladder = at(tone, rate);
                let (mut random, mut steps) = (1_u32, 0);
                for i in 0..20_000 {
                    random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    let x = 2.0 * peak * (random as f64 / u32::MAX as f64 - 0.5);
                    let k = feedback(resonance);
                    let other = (i % 100 == 0).then(|| ladder.solve_round(x, k, comp).0[3]);
                    let y = ladder.process(x, k, comp);
                    apart = apart.max(other.map_or(0.0, |other| (other - y).abs()));
                    worst = worst.max(ladder.residual);
                    most = most.max(ladder.iterations);
                    steps += ladder.iterations;
                }
                if tone > 15_000.0 && resonance == 1.0 {
                    eprintln!(
                        "{rate} Hz, up to {peak}, Tone {tone}: {:.2} steps a sample",
                        steps as f64 / 20_000.0
                    );
                }
            }
        }
    }
    eprintln!(
        "the worst residual {worst:.1e}, at most {most} steps, the two ways {apart:.1e} apart"
    );
    assert!(worst < 1e-9 && apart < 1e-9 && most < MAX_ITERATIONS + MAX_HALVINGS);
}

/// It never oscillates by itself: at the most Tone Res what rings dies out, from any level, at the rate the
/// theory says or faster, to exactly nothing, with no subnormal numbers on the way.
#[test]
fn what_rings_dies_out() {
    for rate in RATES {
        for tone in [200.0, 750.0, 12_000.0, 19_999.0] {
            for level in [1e-3, 1.0, 100.0] {
                let mut ladder = at(tone, rate);
                for i in 0..2000 {
                    let x = level * (2.0 * PI * tone * i as f64 / rate).sin();
                    ladder.process(x, MAX_FEEDBACK, 1.0);
                }
                // A tenth of a second at a time, until nothing is left. The poles that ring: s = −1 + k^¼·e^(jπ/4),
                // in units of the pole frequency, and through the bilinear transform.
                let pole =
                    (Complex::from_polar(MAX_FEEDBACK.powf(0.25), PI / 4.0) - 1.0) * ladder.g;
                let a_sample = ((1.0 + pole) / (1.0 - pole)).norm().ln();
                let (mut before, mut tenths) = (f64::INFINITY, 0);
                loop {
                    let mut peak = 0.0_f64;
                    for _ in 0..rate as usize / 10 {
                        let y = ladder.process(0.0, MAX_FEEDBACK, 1.0);
                        peak = peak.max(y.abs());
                        assert!(ladder.s.iter().chain(&ladder.y).all(|v| !v.is_subnormal()));
                    }
                    if peak == 0.0 {
                        break;
                    }
                    let fell = (0.1 * rate * 0.95 * a_sample).exp();
                    assert!(
                        tenths < 2 || peak < before * fell.max(1e-20),
                        "{tone} at {rate}, {level}: {peak} after {before}"
                    );
                    (before, tenths) = (peak, tenths + 1);
                    assert!(tenths < 300, "{tone} at {rate}: still {peak}");
                }
            }
        }
    }
}
