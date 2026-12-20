//! Tone alone: where its −3 dB is, how steep it is, how much it saturates, and that nothing is
//! left of it when it is open. (In the engine: `engine::tests`.)

use super::*;
use crate::analysis::{db, harmonics, Spectrum};

fn settings(tone: f64, slope: Slope) -> Settings {
    Settings {
        tone,
        slope,
        ..Settings::default()
    }
}

/// The response to a small impulse, one second of it, as a spectrum.
fn measured(tone: f64, slope: Slope, rate: f64) -> Spectrum {
    let mut filter = Tone::new(rate, &settings(tone, slope));
    let small = 1e-5;
    let response: Vec<f64> = (0..rate as usize)
        .map(|i| {
            let x = if i == 0 { small } else { 0.0 };
            filter.process([x; 2], 1.0)[0] / small
        })
        .collect();
    Spectrum::of(&response, rate)
}

/// −3 dB at Tone, within 0.1 dB, for both slopes at every rate; flat below, with no bump; and 12 and
/// 24 dB per octave above.
#[test]
fn it_is_3_db_down_at_tone_and_as_steep_as_it_says() {
    let mut worst = 0.0_f64;
    for rate in [44_100.0, 96_000.0, 192_000.0] {
        for (slope, per_octave) in [(Slope::Db12, 12.0), (Slope::Db24, 24.0)] {
            for tone in [200.0, 1000.0, 3000.0, 6000.0, 12_000.0, 19_000.0] {
                let spectrum = measured(tone, slope, rate);
                let at = spectrum.db_at(tone);
                worst = worst.max((at + 3.0).abs());
                assert!((at + 3.0).abs() < 0.1, "{slope:?} {tone} at {rate}: {at}");
                for i in 1..=40 {
                    let hz = (tone * i as f64 / 40.0).round();
                    assert!(
                        spectrum.db_at(hz) < 0.001,
                        "{slope:?} {tone}: no resonance at {hz}"
                    );
                }
                assert!(spectrum.db_at((tone / 10.0).round()).abs() < 0.01);
                // Over the fourth octave above, where that is far under half the rate.
                if 16.0 * tone < 0.04 * rate {
                    let fall = spectrum.db_at(8.0 * tone) - spectrum.db_at(16.0 * tone);
                    eprintln!("{slope:?}, Tone {tone} at {rate}: {fall:.2} dB per octave");
                    assert!((fall - per_octave).abs() < 0.2, "{slope:?} {tone}: {fall}");
                }
            }
        }
    }
    eprintln!("at Tone: at most {worst:.3} dB from −3");
}

#[test]
fn two_stages_are_moved_up_to_be_3_db_down_together() {
    assert!((TWO_STAGES - (2f64.sqrt() - 1.0).powf(-0.25)).abs() < 1e-12);
}

/// The saturation as calibrated: THD and level of a sine, by its frequency (in Tones) and level.
#[test]
fn the_saturation_is_mild() {
    let rate = 96_000.0;
    let tone = 2000.0;
    for slope in [Slope::Db12, Slope::Db24] {
        let distorts = |ratio: f64, level_db: f64| {
            let hz = ratio * tone;
            let amplitude = 10f64.powf(level_db / 20.0);
            let mut filter = Tone::new(rate, &settings(tone, slope));
            let out: Vec<f64> = (0..144_000)
                .map(|i| {
                    let x = amplitude * (2.0 * PI * hz * i as f64 / rate).sin();
                    filter.process([x; 2], 1.0)[0]
                })
                .skip(48_000)
                .collect();
            let all = harmonics(&out, rate, hz);
            let over = all[1..].iter().map(|a| a * a).sum::<f64>().sqrt();
            (100.0 * over / all[0], db(all[0] / amplitude))
        };
        for (level, least, most) in [(-18.0, 0.01, 0.03), (-6.0, 0.15, 0.35), (0.0, 0.6, 1.0)] {
            let (far, _) = distorts(0.1, level);
            let (at, gain) = distorts(1.0, level);
            eprintln!(
                "{slope:?}, {level} dBFS: {far:.3} % a tenth of Tone, {at:.3} % and {gain:.2} dB at it"
            );
            assert!(far < 0.02 && (least..most).contains(&at), "{far} {at}");
        }
    }
}

/// The level is the same whatever Drive has raised it by: Drive is taken off and put on again.
#[test]
fn drive_doesnt_change_it() {
    let set = settings(1500.0, Slope::Db24);
    let (mut plain, mut driven) = (Tone::new(96_000.0, &set), Tone::new(96_000.0, &set));
    for i in 0..5000 {
        let x = 0.9 * (i as f64 * 0.07).sin();
        let a = plain.process([x, -x], 1.0);
        let b = driven.process([16.0 * x, -16.0 * x], 16.0);
        assert_eq!(a.map(|y| 16.0 * y), b);
    }
}

/// The equation is solved at every sample, with Tone anywhere: at 2× for white noise up to +12 dBFS, at
/// 1× up to 0 dBFS.
#[test]
fn it_is_solved_at_every_sample() {
    let mut worst = 0.0_f64;
    for (rate, peak) in [(44_100.0, 1.0), (88_200.0, 4.0), (96_000.0, 4.0)] {
        for slope in [Slope::Db12, Slope::Db24] {
            for tone in [200.0, 5000.0, 12_000.0, 19_900.0] {
                let mut filter = Tone::new(rate, &settings(tone, slope));
                let mut random = 1_u32;
                for _ in 0..20_000 {
                    random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    let x = 2.0 * peak * (random as f64 / u32::MAX as f64 - 0.5);
                    filter.process([x, -x], 1.0);
                    for stage in filter.stages[0].iter().take(1 + slope as usize) {
                        worst = worst.max(stage.residual);
                    }
                }
            }
        }
    }
    eprintln!("white noise: the worst residual {worst:.1e}");
    assert!(worst < 1e-9);
}

/// Open from the start, and again 20 ms after it was closed: nothing runs.
#[test]
fn open_it_isnt_there() {
    let rate = 96_000.0;
    for slope in [Slope::Db12, Slope::Db24] {
        let mut tone = Tone::new(rate, &settings(OPEN, slope));
        assert!(tone.is_open());
        tone.set(&settings(800.0, slope));
        assert!(!tone.is_open());
        for _ in 0..5000 {
            tone.process([0.5; 2], 1.0);
        }
        tone.set(&settings(OPEN, slope));
        let mut left = 0;
        while !tone.is_open() {
            tone.process([0.5; 2], 1.0);
            left += 1;
        }
        assert!((left - 1920_i32).abs() <= 1, "{left}");
    }
}

/// `Tone::process` as Semla 0.10.1 had it (commit d28c48d), word for word: no Ladder.
fn process_of_0_10(tone: &mut Tone, frame: [f64; 2], drive: f64) -> [f64; 2] {
    // Starting from nothing: as if the signal had stood still where it is.
    let starts = tone.on.at == 0.0;
    let second_starts = starts || tone.steep.at == 0.0;
    let moves = tone.cutoff.is_moving() || tone.steep.is_moving();
    tone.cutoff.advance();
    let on = tone.on.advance();
    let steep = tone.steep.advance();
    if moves {
        tone.place_corners();
    }
    let mut out = frame;
    for ((y, x), stages) in out.iter_mut().zip(frame).zip(&mut tone.stages) {
        let x = x / drive;
        if starts {
            stages[0].set_states([0.0, x]);
        }
        let first = stages[0].taps(x)[2];
        let mut filtered = first;
        if steep > 0.0 {
            if second_starts {
                stages[1].set_states([0.0, first]);
            }
            let second = stages[1].taps(first)[2];
            filtered = if steep == 1.0 {
                second
            } else {
                first + steep * (second - first)
            };
        }
        *y = drive
            * if on == 1.0 {
                filtered
            } else {
                x + on * (filtered - x)
            };
    }
    out
}

/// Numbers from 0 to 1, the same every time.
fn random(state: &mut u32) -> f64 {
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    *state as f64 / u32::MAX as f64
}

/// With the model Clean it is 0.10.1's Tone, bit for bit, while Tone and the slope are thrown about, and
/// whatever Tone Res and Bass Comp are.
#[test]
fn clean_is_0_10s_tone_exactly() {
    for rate in [48_000.0, 96_000.0, 192_000.0] {
        let mut rng = 7;
        let mut set = settings(OPEN, Slope::Db12);
        let mut new = Tone::new(rate, &set);
        let mut old = new.clone();
        for _ in 0..600 {
            if random(&mut rng) < 0.2 {
                set.tone = (200.0 * 130f64.powf(random(&mut rng))).min(OPEN);
                set.slope = [Slope::Db12, Slope::Db24][usize::from(random(&mut rng) < 0.5)];
            }
            old.set(&set);
            new.set(&Settings {
                tone_res: random(&mut rng),
                bass_comp: random(&mut rng),
                ..set
            });
            assert_eq!(new.is_open(), old.is_open());
            if new.is_open() {
                continue;
            }
            for _ in 0..256 {
                let frame = [0.0; 2].map(|_| 4.0 * (random(&mut rng) - 0.5));
                let want = process_of_0_10(&mut old, frame, 4.0).map(f64::to_bits);
                assert_eq!(new.process(frame, 4.0).map(f64::to_bits), want);
            }
        }
    }
}

/// With the model Ladder it is the ladder ([`crate::ladder`]) and nothing else, whatever the slope; at
/// 20 kHz there is none of it either; and Drive doesn't change it.
#[test]
fn ladder_is_the_ladder() {
    let rate = 96_000.0;
    let set = |slope| Settings {
        tone_model: ToneModel::Ladder,
        tone_res: 0.8,
        bass_comp: 0.3,
        ..settings(900.0, slope)
    };
    let mut tones = [Slope::Db12, Slope::Db24].map(|slope| Tone::new(rate, &set(slope)));
    let mut driven = Tone::new(rate, &set(Slope::Db12));
    let mut alone = Ladder::default();
    alone.set_corner(corner(900.0, rate, 1.0));
    for i in 0..5000 {
        let x = 0.9 * (i as f64 * 0.07).sin();
        let want = alone.process(x, feedback(0.8), 0.3);
        for tone in &mut tones {
            assert_eq!(tone.process([x, -x], 1.0), [want, -want]);
        }
        let got = driven.process([16.0 * x, -16.0 * x], 16.0);
        assert_eq!(got, [16.0 * want, -16.0 * want]);
    }
    let open = Settings {
        tone: OPEN,
        ..set(Slope::Db24)
    };
    assert!(Tone::new(rate, &open).is_open());
}

/// A change of model takes 20 ms, there and back, and then only the one in use runs.
#[test]
fn the_models_fade_over_20_ms() {
    let rate = 96_000.0;
    let clean = settings(900.0, Slope::Db24);
    let ladder = Settings {
        tone_model: ToneModel::Ladder,
        tone_res: 0.9,
        ..clean
    };
    let mut tone = Tone::new(rate, &clean);
    let mut other = Tone::new(rate, &ladder);
    for (set, done) in [(&ladder, 1.0), (&clean, 0.0), (&ladder, 1.0)] {
        tone.set(set);
        let mut frames = 0;
        while tone.ladder.at != done {
            tone.process([0.1; 2], 1.0);
            frames += 1;
        }
        assert!((frames - 1920_i32).abs() <= 1, "{frames}");
        let idle = (tone.stages[0][1].states(), tone.ladders[0].clone());
        tone.process([0.2; 2], 1.0);
        assert_eq!(idle.0 == tone.stages[0][1].states(), done == 1.0);
        assert_eq!(idle.1 == tone.ladders[0], done == 0.0);
    }
    // (And it is then what it would have been all along.)
    for _ in 0..2 * rate as usize {
        tone.process([0.1; 2], 1.0);
        other.process([0.1; 2], 1.0);
    }
    let apart = tone.process([0.1; 2], 1.0)[0] - other.process([0.1; 2], 1.0)[0];
    assert!(apart.abs() < 1e-12, "{apart}");
}
