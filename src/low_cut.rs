//! Low Cut: a plain high-pass after the filter, to clean out the bass.
//!
//! ```text
//!   filter → Mode/BP → Low Cut → Tone → ÷ Drive → [down] → Mix …
//! ```
//!
//! Only in the wet signal, at the filter's own (oversampled) rate, and moved by nothing but its own
//! knob: not by the envelope, Keytrack, Vintage or the sequencer.
//!
//! **The model** is the linear TPT state-variable filter (two trapezoidal integrators, the loop solved
//! exactly) with the damping R = 1/√2 (Q = 0.707), its high-pass output: a second-order Butterworth, no
//! resonance, 12 dB per octave, −3 dB at Low Cut. It doesn't saturate: it has no color of its own, unlike
//! the high-pass that Mode gives. Being linear it doesn't care about Drive either.
//!
//! ```text
//!   hp = (x − (2R + g)·s₁ − s₂) / (1 + 2R·g + g²)        g = tan(π·fc/fs)
//!   bp = g·hp + s₁;   s₁ ← g·hp + bp
//!   lp = g·bp + s₂;   s₂ ← g·bp + lp
//! ```
//!
//! It stands before [`crate::tone`], so the bass it takes away doesn't load Tone's OTAs.
//!
//! **At [`OPEN`] (20 Hz) there is no filter:** the signal isn't touched, to the last bit. The way there
//! and back is a crossfade, as a high-pass at 20 Hz is not nothing.

use crate::engine::Settings;
use crate::filter::{Cutoff, DENORMAL};
use crate::tone::{corner, Fade, DAMPING};

/// Low Cut's range in Hz. At the bottom it is out of the way altogether.
pub const OPEN: f64 = 20.0;
pub const MAX_LOW_CUT: f64 = 1000.0;

/// The whole of Low Cut, both channels.
#[derive(Debug, Clone)]
pub struct LowCut {
    rate: f64,
    /// Its glide, as the cutoff's.
    cutoff: Cutoff,
    /// How much of it is heard (0: it is open, and nothing runs).
    on: Fade,
    g: f64,
    /// `[channel]`: the integrators' states, band-pass and low-pass.
    states: [[f64; 2]; 2],
}

impl LowCut {
    pub fn new(rate: f64, settings: &Settings) -> LowCut {
        let hz = settings.low_cut.clamp(OPEN, MAX_LOW_CUT);
        LowCut {
            rate,
            cutoff: Cutoff::new(rate, hz),
            on: Fade::new(rate, hz > OPEN),
            g: corner(hz, rate, 1.0),
            states: [[0.0; 2]; 2],
        }
    }

    /// The same at another rate, silent, its glide going on from where it was.
    pub fn at_rate(&self, rate: f64, settings: &Settings) -> LowCut {
        let now = Settings {
            low_cut: self.cutoff.value(),
            ..*settings
        };
        let mut low_cut = LowCut::new(rate, &now);
        low_cut.on = Fade::new(rate, settings.low_cut > OPEN);
        low_cut
            .cutoff
            .set_target(settings.low_cut.clamp(OPEN, MAX_LOW_CUT));
        low_cut
    }

    pub fn set(&mut self, settings: &Settings) {
        if self.is_open() {
            // (Nothing runs: it starts from where it was left out. And from no bass held back, so that its
            // output starts as the signal itself.)
            self.cutoff.jump(OPEN);
            self.g = corner(OPEN, self.rate, 1.0);
            self.states = [[0.0; 2]; 2];
        }
        self.cutoff
            .set_target(settings.low_cut.clamp(OPEN, MAX_LOW_CUT));
        self.on.set(settings.low_cut > OPEN);
    }

    /// Silence, with the setting where it is going.
    pub fn reset(&mut self, settings: &Settings) {
        *self = LowCut::new(self.rate, settings);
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

    /// One sample of both channels, at the filter's rate.
    #[inline]
    pub fn process(&mut self, frame: [f64; 2]) -> [f64; 2] {
        if self.cutoff.is_moving() {
            self.g = corner(self.cutoff.advance(), self.rate, 1.0);
        }
        let on = self.on.advance();
        let g = self.g;
        let mut out = frame;
        for (y, [s1, s2]) in out.iter_mut().zip(&mut self.states) {
            let x = *y;
            let hp = (x - (2.0 * DAMPING + g) * *s1 - *s2) / (1.0 + 2.0 * DAMPING * g + g * g);
            let bp = g * hp + *s1;
            *s1 = g * hp + bp;
            let lp = g * bp + *s2;
            *s2 = g * bp + lp;
            if s1.abs() + s2.abs() < DENORMAL {
                (*s1, *s2) = (0.0, 0.0);
            }
            *y = if on == 1.0 { hp } else { x + on * (hp - x) };
        }
        out
    }
}

#[cfg(test)]
mod tests;
