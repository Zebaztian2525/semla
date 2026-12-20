//! Tone: a low-pass after the filter. Two models of it ([`ToneModel`]): Clean, a gentle one without
//! resonance, for the sharpness above what Mode leaves in; and Ladder ([`crate::ladder`]), a resonant one of
//! 24 dB with the character of old synthesizers.
//!
//! ```text
//!   filter → Mode/BP → Low Cut → ÷ Drive ┬→ stage 1 → (stage 2, at 24 dB) ┬→ × Drive → [down] → Mix …
//!                                        └→ Ladder (Tone Res, Bass Comp) ─┘
//! ```
//!
//! Only in the wet signal, at the filter's own (oversampled) rate, and moved by nothing but its own
//! controls: not by the envelope, Keytrack, Vintage or the sequencer.
//!
//! **Clean's stages** are the OTA model's low-pass ([`crate::ota`]: two trapezoidal OTA integrators, the
//! loop solved per sample), with no resonance: the damping R = 1/√2 (Q = 0.707), a second-order
//! Butterworth. 12 dB is one of them, with its corner at Tone: −3 dB there. 24 dB is two alike in
//! series, which would be −6 dB at their corner; so both corners are [`TWO_STAGES`] times higher (in
//! the prewarped frequency), which puts the −3 dB of the two back at Tone:
//!
//! ```text
//!   |H|² = 1 / (1 + (Ω/k)⁴)²  = ½ at Ω = 1   →   k = (√2 − 1)^(−1/4) = 1.2465
//! ```
//!
//! (Not a fourth-order Butterworth, whose one stage has Q 1.31: a resonance of its own.)
//!
//! **The saturation** is the OTAs', `H·tanh(v/H)` at the integrators' inputs, with a fixed linear range
//! [`HEADROOM`]: mild, whatever the model before it is. It sees the sound at the level it is heard at
//! (Drive is taken off before it and put on again after), so Drive doesn't change it. Far below Tone
//! the integrators follow easily and nothing bends; near it, loud sounds are rounded a little.
//!
//! **At [`OPEN`] (20 kHz) there is no filter,** in either model: the signal isn't touched, to the last bit.
//! The way there and back is a crossfade, as a low-pass at 20 kHz is not nothing.
//!
//! **Ladder** runs at the same rate, with the same glide of the frequency (its poles', see
//! [`crate::ladder`]) and Drive taken off in the same way. Tone Res and Bass Comp glide over
//! [`LEVEL_SMOOTHING_SECONDS`]. The slope does nothing there. A change of model crossfades like the others;
//! but for that only the model in use runs.

use crate::engine::{Ramp, Settings, LEVEL_SMOOTHING_SECONDS, MAX_CUTOFF};
use crate::filter::{Cutoff, FADE_SECONDS, MAX_CUTOFF_RATIO};
use crate::ladder::{Ladder, MAX_FEEDBACK};
use crate::ota::OtaSvf;
use std::f64::consts::{FRAC_1_SQRT_2, PI};

/// Tone's range in Hz. At the top it is out of the way altogether.
pub const MIN_TONE: f64 = 200.0;
pub const OPEN: f64 = MAX_CUTOFF;

/// The damping of every stage: Q = 1/(2R) = 0.707, no resonance.
pub const DAMPING: f64 = FRAC_1_SQRT_2;

/// How much higher the corners are with two stages: (√2 − 1)^(−1/4).
pub const TWO_STAGES: f64 = 1.246_504_702_770_927;

/// The OTAs' linear range (full scale is 1; see `ota::HEADROOM`), calibrated to be mild: a sine at
/// Tone's own frequency gets 0.3 % distortion at −6 dBFS and 0.8 % at 0 dBFS, and one ten times lower
/// about none.
pub const HEADROOM: f64 = 1.0;

/// Newton steps per sample at most: more than the filter before it has (4), as it may stand at 20 kHz at
/// 1×. Then every sample is solved to the last bits (at 2× and 4× for anything up to +12 dBFS, at 1× up
/// to 0 dBFS); 3 or 4 are enough for most.
const MAX_ITERATIONS: usize = 12;

/// Which low-pass it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ToneModel {
    /// One or two stages without resonance ([`Slope`]).
    #[default]
    Clean,
    /// The resonant ladder ([`crate::ladder`]).
    Ladder,
}

/// How steep Clean is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Slope {
    /// 12 dB per octave: one stage.
    #[default]
    Db12,
    /// 24 dB per octave: two.
    Db24,
}

/// The prewarped corner of a stage, tan(π·fc/fs), for Tone at `hz` at `rate` with corners `higher`
/// times up.
pub fn corner(hz: f64, rate: f64, higher: f64) -> f64 {
    higher * (PI * hz.min(rate * MAX_CUTOFF_RATIO) / rate).tan()
}

/// A way from 0 to 1 and back, in [`FADE_SECONDS`].
#[derive(Debug, Clone)]
pub(crate) struct Fade {
    at: f64,
    target: f64,
    step: f64,
}

impl Fade {
    pub(crate) fn new(rate: f64, on: bool) -> Fade {
        let at = f64::from(u8::from(on));
        Fade {
            at,
            target: at,
            step: 1.0 / (FADE_SECONDS * rate),
        }
    }

    pub(crate) fn set(&mut self, on: bool) {
        self.target = f64::from(u8::from(on));
    }

    fn is_moving(&self) -> bool {
        self.at != self.target
    }

    /// Not there, and not on its way.
    pub(crate) fn is_off(&self) -> bool {
        self.at == 0.0 && self.target == 0.0
    }

    /// The next sample's weight, a smoothstep.
    #[inline]
    pub(crate) fn advance(&mut self) -> f64 {
        if self.at < self.target {
            self.at = (self.at + self.step).min(1.0);
        } else if self.at > self.target {
            self.at = (self.at - self.step).max(0.0);
        }
        let t = self.at;
        t * t * (3.0 - 2.0 * t)
    }
}

/// Ladder's feedback k from Tone Res (0–1).
pub fn feedback(resonance: f64) -> f64 {
    MAX_FEEDBACK * resonance.clamp(0.0, 1.0)
}

/// The whole of Tone, both channels.
#[derive(Debug, Clone)]
pub struct Tone {
    rate: f64,
    /// Tone's glide, as the cutoff's.
    cutoff: Cutoff,
    /// How much of it is heard (0: it is open, and nothing runs), and of the second stage.
    on: Fade,
    steep: Fade,
    /// `[channel][stage]`.
    stages: [[OtaSvf; 2]; 2],
    /// How much of it is Ladder, its feedback and Bass Comp, and each channel's.
    ladder: Fade,
    feedback: Ramp,
    comp: Ramp,
    ladders: [Ladder; 2],
}

impl Tone {
    pub fn new(rate: f64, settings: &Settings) -> Tone {
        let stage = || {
            let mut stage = OtaSvf::new(rate);
            stage.set_resonance(1.0 - DAMPING);
            stage.set_headroom(HEADROOM);
            stage.set_max_iterations(MAX_ITERATIONS);
            stage
        };
        let steps = (LEVEL_SMOOTHING_SECONDS * rate).round() as u32;
        let mut tone = Tone {
            rate,
            cutoff: Cutoff::new(rate, settings.tone.clamp(MIN_TONE, OPEN)),
            on: Fade::new(rate, settings.tone < OPEN),
            steep: Fade::new(rate, settings.slope == Slope::Db24),
            stages: [(); 2].map(|_| [stage(), stage()]),
            ladder: Fade::new(rate, settings.tone_model == ToneModel::Ladder),
            feedback: Ramp::new(steps, feedback(settings.tone_res)),
            comp: Ramp::new(steps, settings.bass_comp.clamp(0.0, 1.0)),
            ladders: [Ladder::default(), Ladder::default()],
        };
        tone.place_corners();
        tone
    }

    /// The same at another rate, silent, its glide going on from where it was.
    pub fn at_rate(&self, rate: f64, settings: &Settings) -> Tone {
        let now = Settings {
            tone: self.cutoff.value(),
            ..*settings
        };
        let mut tone = Tone::new(rate, &now);
        tone.on = Fade::new(rate, settings.tone < OPEN);
        tone.cutoff.set_target(settings.tone.clamp(MIN_TONE, OPEN));
        tone
    }

    pub fn set(&mut self, settings: &Settings) {
        let open = settings.tone >= OPEN;
        let ladder = settings.tone_model == ToneModel::Ladder;
        self.feedback.set(feedback(settings.tone_res));
        self.comp.set(settings.bass_comp.clamp(0.0, 1.0));
        if self.on.is_off() {
            // (Nothing runs, so nothing glides; and it starts from where it was left out.)
            self.cutoff.jump(OPEN);
            self.steep = Fade::new(self.rate, settings.slope == Slope::Db24);
            self.ladder = Fade::new(self.rate, ladder);
            self.feedback.jump(self.feedback.target());
            self.comp.jump(self.comp.target());
        }
        self.cutoff.set_target(settings.tone.clamp(MIN_TONE, OPEN));
        self.on.set(!open);
        self.steep.set(settings.slope == Slope::Db24);
        self.ladder.set(ladder);
    }

    /// Silence, with every setting where it is going.
    pub fn reset(&mut self, settings: &Settings) {
        *self = Tone::new(self.rate, settings);
    }

    /// The rate it runs at (for the tests).
    #[cfg(test)]
    pub(crate) fn rate(&self) -> f64 {
        self.rate
    }

    /// Whether there is nothing to do: the signal goes past, untouched.
    #[inline]
    pub fn is_open(&self) -> bool {
        self.on.is_off()
    }

    fn place_corners(&mut self) {
        let t = self.steep.at;
        let steep = t * t * (3.0 - 2.0 * t);
        let higher = 1.0 + steep * (TWO_STAGES - 1.0);
        let g = corner(self.cutoff.value(), self.rate, higher);
        for stage in self.stages.iter_mut().flatten() {
            stage.set_corner(g);
        }
        let g = corner(self.cutoff.value(), self.rate, 1.0);
        for ladder in &mut self.ladders {
            ladder.set_corner(g);
        }
    }

    /// One sample of both channels, at the filter's rate. `drive` is what it has been raised by.
    #[inline]
    pub fn process(&mut self, frame: [f64; 2], drive: f64) -> [f64; 2] {
        // Starting from nothing: as if the signal had stood still where it is.
        let starts = self.on.at == 0.0;
        let clean_starts = starts || self.ladder.at == 1.0;
        let second_starts = clean_starts || self.steep.at == 0.0;
        let ladder_starts = starts || self.ladder.at == 0.0;
        let moves = self.cutoff.is_moving() || self.steep.is_moving();
        self.cutoff.advance();
        let on = self.on.advance();
        let steep = self.steep.advance();
        let is_ladder = self.ladder.advance();
        let (feedback, comp) = (self.feedback.advance(), self.comp.advance());
        if moves {
            self.place_corners();
        }
        let mut out = frame;
        for (ch, (y, x)) in out.iter_mut().zip(frame).enumerate() {
            let x = x / drive;
            let mut filtered = 0.0;
            if is_ladder < 1.0 {
                let stages = &mut self.stages[ch];
                if clean_starts {
                    stages[0].set_states([0.0, x]);
                }
                let first = stages[0].taps(x)[2];
                filtered = first;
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
            }
            if is_ladder > 0.0 {
                let ladder = &mut self.ladders[ch];
                if ladder_starts {
                    ladder.settle(x, feedback, comp);
                }
                let laddered = ladder.process(x, feedback, comp);
                filtered = if is_ladder == 1.0 {
                    laddered
                } else {
                    filtered + is_ladder * (laddered - filtered)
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
}

#[cfg(test)]
mod tests;
