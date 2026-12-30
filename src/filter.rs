//! The filter: a 12 dB/octave state-variable filter after the SEM synthesizer's, ported from the
//! npm package `@audio/filter-oberheim` 1.3.0 (MIT, see THIRD_PARTY_NOTICES.md): `oberheim.js`
//! (the kernel, `oberheimBlock`, and the type crossfade, `oberheimFade`) and `audio.js` (20 ms
//! crossfade, 20 ms cutoff smoothing).
//!
//! The kernel is Zavalishin's ZDF/TPT state-variable filter (*The Art of VA Filter Design*, 2012,
//! ch. 4–5): two trapezoidal integrators, solved for the high-pass output without a unit delay in
//! the feedback, and every output (low-pass, high-pass, band-pass, notch) from the same
//! coefficients. As in the package, tanh saturates the two integrator states after each sample.
//!
//! Where the package (and so this port) differs from Zavalishin's book:
//!
//! - **The saturation** is applied to the stored states after the linear step (`s = tanh(s)`),
//!   explicitly. Zavalishin's nonlinear SVFs put the saturators inside the loop and solve them with
//!   the rest (implicitly); this is cheaper and stays zero-delay for the linear part, but the
//!   nonlinearity sees the state one step late.
//! - **The resonance** is `R = 1 − resonance` with resonance 0–1, so resonance 1 is R = 0, an
//!   undamped filter (Zavalishin's R = 0 is the limit of stability). The plugin keeps R ≥ 0.02 (see
//!   `lib.rs`).
//! - **The notch** is `hp + lp` (the same as Zavalishin's `x − 2R·bp` for the linear filter).
//!
//! Where this port differs from the package (on purpose):
//!
//! - **Cutoff smoothing:** the package's processor takes each block's first value of a ramp the
//!   host makes. Here [`Cutoff`] ramps it itself, per sample, over 20 ms on a logarithmic (Hz)
//!   scale, and the coefficient is recomputed each sample while it moves.
//! - **Denormals:** when both states together are under [`DENORMAL`] they become 0 (a decaying
//!   filter would otherwise reach subnormal numbers, which are slow on most CPUs). Far below
//!   anything audible or the reference test's tolerance.
//!
//! - **Asymmetry** ([`Svf::set_asymmetry`], 0 unless set: then nothing differs): the tanh on the states about a
//!   point beside the middle, scaled to the slope 1 at 0, which is `t / (1 + β'·t)` with `t = tanh(s)` (as the
//!   OTAs in [`crate::ota`]): even harmonics. The states are saturated once per sample, whatever the cutoff, so β
//!   as it is would push them by `β·s²` a sample, against the integrators' own steps of `2g`: far too much at low
//!   cutoffs (enough to hold the filter at a DC of its own with no input), and more the higher the rate. So it is
//!   taken in proportion, `β' = β·2g/(1 + 2g)`: then the push is `β·s²` in the integrators' input, as in the OTA model.
//!
//! No nih-plug here: the module is tested on its own (and `cargo run --bin measure` uses it).

use std::f64::consts::PI;

/// The highest cutoff, as a part of the sample rate (the package's rule: `min(fc, fs · 0.49)`).
pub const MAX_CUTOFF_RATIO: f64 = 0.49;
/// The crossfade between types, and the cutoff's smoothing, in seconds (the package's `FADE` and
/// `smoothing`).
pub const FADE_SECONDS: f64 = 0.02;
pub const CUTOFF_SMOOTHING_SECONDS: f64 = 0.02;
/// States whose sum is smaller than this become 0 (see the module docs).
pub const DENORMAL: f64 = 1e-30;

/// The four outputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterType {
    Lowpass,
    Highpass,
    Bandpass,
    Notch,
}

impl FilterType {
    pub const ALL: [FilterType; 4] = [
        FilterType::Lowpass,
        FilterType::Highpass,
        FilterType::Bandpass,
        FilterType::Notch,
    ];

    /// The type's weights on the taps (hp, bp, lp): the package's `TAPS`.
    pub fn taps(self) -> [f64; 3] {
        match self {
            FilterType::Lowpass => [0.0, 0.0, 1.0],
            FilterType::Highpass => [1.0, 0.0, 0.0],
            FilterType::Bandpass => [0.0, 1.0, 0.0],
            FilterType::Notch => [1.0, 0.0, 1.0],
        }
    }

    /// The package's name for it.
    pub fn key(self) -> &'static str {
        match self {
            FilterType::Lowpass => "lowpass",
            FilterType::Highpass => "highpass",
            FilterType::Bandpass => "bandpass",
            FilterType::Notch => "notch",
        }
    }

    pub fn from_key(key: &str) -> Option<FilterType> {
        FilterType::ALL.into_iter().find(|t| t.key() == key)
    }
}

/// A crossfade from one set of tap weights to another (the package's `fade` array and `faded`):
/// where it is, 0 to 1 (1: done), its step per sample, and the weights it began from.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Fade {
    pub(crate) at: f64,
    step: f64,
    from: [f64; 3],
}

impl Fade {
    pub(crate) fn new(sample_rate: f64) -> Fade {
        Fade {
            at: 1.0,
            step: 1.0 / (FADE_SECONDS * sample_rate),
            from: [0.0; 3],
        }
    }

    /// Starts a fade, or restarts one under way, from the taps the output has: those of `was`
    /// (the type before), or the blend of a fade under way (`oberheimFade`).
    pub(crate) fn start(&mut self, was: FilterType) {
        let w = was.taps();
        let t = self.at;
        let e = t * t * (3.0 - 2.0 * t);
        for k in 0..3 {
            self.from[k] = if t < 1.0 {
                self.from[k] + e * (w[k] - self.from[k])
            } else {
                w[k]
            };
        }
        self.at = 0.0;
    }

    /// This sample's output for taps `y` toward weights `to`, then one step on (`faded`). The
    /// weights move along t²(3 − 2t): no corner to hear at either end.
    pub(crate) fn output(&mut self, to: [f64; 3], y: [f64; 3]) -> f64 {
        let t = self.at;
        let e = t * t * (3.0 - 2.0 * t);
        let mut out = 0.0;
        for k in 0..3 {
            out += (self.from[k] + e * (to[k] - self.from[k])) * y[k];
        }
        self.at = if t + self.step < 1.0 {
            t + self.step
        } else {
            1.0
        };
        out
    }
}

/// The Mode knob's mix of the low-pass and the high-pass (SEM style): `(a, b)` in
/// `a·LP + b·HP`, with `a = min(1, 2·(1 − mode))`, `b = min(1, 2·mode)`. Mode 0 is the low-pass,
/// 0.5 the notch (LP + HP, at full level), 1 the high-pass, exactly.
pub fn mode_weights(mode: f64) -> (f64, f64) {
    let mode = mode.clamp(0.0, 1.0);
    ((2.0 * (1.0 - mode)).min(1.0), (2.0 * mode).min(1.0))
}

/// One channel of the filter at a fixed cutoff (set it with [`Svf::set_cutoff`]; [`Cutoff`]
/// smooths it).
#[derive(Debug, Clone)]
pub struct Svf {
    sample_rate: f64,
    /// The two integrator states: band-pass, low-pass.
    s: [f64; 2],
    /// The integrator coefficient tan(π·fc/fs), and the damping R.
    g: f64,
    r: f64,
    /// The asymmetry β ([`Svf::set_asymmetry`]). Not in the package.
    asymmetry: f64,
    filter_type: FilterType,
    fade: Fade,
}

impl Svf {
    /// At 1000 Hz, no resonance, low-pass: the package's defaults.
    pub fn new(sample_rate: f64) -> Svf {
        let mut svf = Svf {
            sample_rate,
            s: [0.0; 2],
            g: 0.0,
            r: 1.0,
            asymmetry: 0.0,
            filter_type: FilterType::Lowpass,
            fade: Fade::new(sample_rate),
        };
        svf.set_cutoff(1000.0);
        svf
    }

    /// Silence: the states at rest, no fade under way.
    pub fn reset(&mut self) {
        self.s = [0.0; 2];
        self.fade.at = 1.0;
    }

    /// The cutoff in Hz, held at 0.49 of the sample rate.
    pub fn set_cutoff(&mut self, hz: f64) {
        self.g = (PI * hz.min(self.sample_rate * MAX_CUTOFF_RATIO) / self.sample_rate).tan();
    }

    /// Resonance 0–1: damping R = 1 − resonance (1 = none; resonance 1 is R = 0, undamped).
    pub fn set_resonance(&mut self, resonance: f64) {
        self.r = 1.0 - resonance;
    }

    /// The damping R times `factor` (after [`Svf::set_resonance`]; 1 changes nothing). Not in the
    /// package: the plugin's Vintage.
    pub fn scale_damping(&mut self, factor: f64) {
        self.r *= factor;
    }

    /// The saturation's asymmetry β, 0 (the package's filter, exactly) to under 1: see the module docs.
    pub fn set_asymmetry(&mut self, asymmetry: f64) {
        self.asymmetry = asymmetry;
    }

    /// A new type: the output fades over 20 ms from the taps it has to the new type's.
    pub fn set_type(&mut self, filter_type: FilterType) {
        if filter_type != self.filter_type {
            self.fade.start(self.filter_type);
            self.filter_type = filter_type;
        }
    }

    pub fn filter_type(&self) -> FilterType {
        self.filter_type
    }

    /// The integrator states (band-pass, low-pass).
    pub fn states(&self) -> [f64; 2] {
        self.s
    }

    /// Take over the integrator states of another filter (a change of model, see `engine`).
    pub fn set_states(&mut self, s: [f64; 2]) {
        self.s = s;
    }

    /// One sample (`oberheimBlock`'s loop body): the output of the type set.
    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let [hp, bp, lp] = self.taps(x);
        let taps = self.filter_type.taps();
        if self.fade.at < 1.0 {
            self.fade.output(taps, [hp, bp, lp])
        } else {
            match self.filter_type {
                FilterType::Bandpass => bp,
                FilterType::Highpass => hp,
                FilterType::Notch => hp + lp,
                FilterType::Lowpass => lp,
            }
        }
    }

    /// One sample, all three outputs: [high-pass, band-pass, low-pass] (the plugin mixes them
    /// itself, see `engine`). The type and its fade are not used.
    #[inline]
    pub fn taps(&mut self, x: f64) -> [f64; 3] {
        let (g, r, s) = (self.g, self.r, &mut self.s);
        // Implicit solve for the high-pass (zero-delay feedback).
        let hp = (x - 2.0 * r * s[0] - g * s[0] - s[1]) / (1.0 + 2.0 * r * g + g * g);
        // Band-pass integrator (trapezoidal).
        let bp = g * hp + s[0];
        s[0] = g * hp + bp;
        // Low-pass integrator (trapezoidal).
        let lp = g * bp + s[1];
        s[1] = g * bp + lp;
        // Saturated states (the analog character).
        // (With no asymmetry the divisor is exactly 1.)
        let beta = self.asymmetry * 2.0 * g / (1.0 + 2.0 * g);
        for s in s.iter_mut() {
            let t = s.tanh();
            *s = t / (1.0 + beta * t);
        }
        // Both tiny: silence (not in the package). Together, so the decay stays the filter's own
        // until then.
        if s[0].abs() + s[1].abs() < DENORMAL {
            *s = [0.0; 2];
        }
        [hp, bp, lp]
    }
}

/// The cutoff's 20 ms smoothing: a new target is reached in [`CUTOFF_SMOOTHING_SECONDS`], in equal
/// steps on a logarithmic (Hz) scale, from wherever the cutoff is.
#[derive(Debug, Clone)]
pub struct Cutoff {
    current: f64,
    target: f64,
    /// The factor per sample, and the samples left.
    factor: f64,
    left: u32,
    steps: u32,
}

impl Cutoff {
    pub fn new(sample_rate: f64, hz: f64) -> Cutoff {
        Cutoff {
            current: hz,
            target: hz,
            factor: 1.0,
            left: 0,
            steps: ((CUTOFF_SMOOTHING_SECONDS * sample_rate).round() as u32).max(1),
        }
    }

    /// Ramp to `hz` (a positive frequency).
    pub fn set_target(&mut self, hz: f64) {
        if hz == self.target {
            return;
        }
        self.target = hz;
        self.left = self.steps;
        self.factor = (hz / self.current).powf(1.0 / self.steps as f64);
    }

    /// Jump to `hz` (when playback starts).
    pub fn jump(&mut self, hz: f64) {
        self.current = hz;
        self.target = hz;
        self.left = 0;
    }

    pub fn is_moving(&self) -> bool {
        self.left > 0
    }

    pub fn value(&self) -> f64 {
        self.current
    }

    /// The next sample's cutoff.
    #[inline]
    pub fn advance(&mut self) -> f64 {
        if self.left > 0 {
            self.left -= 1;
            self.current = if self.left == 0 {
                self.target
            } else {
                self.current * self.factor
            };
        }
        self.current
    }
}

/// The plugin's filter: two independent channels (left, right) and the shared cutoff smoothing.
#[derive(Debug, Clone)]
pub struct StereoFilter {
    pub channels: [Svf; 2],
    cutoff: Cutoff,
}

impl StereoFilter {
    pub fn new(sample_rate: f64, cutoff: f64) -> StereoFilter {
        let mut filter = StereoFilter {
            channels: [Svf::new(sample_rate), Svf::new(sample_rate)],
            cutoff: Cutoff::new(sample_rate, cutoff),
        };
        for channel in &mut filter.channels {
            channel.set_cutoff(cutoff);
        }
        filter
    }

    /// Silence, and the cutoff at `cutoff` right away.
    pub fn reset(&mut self, cutoff: f64) {
        self.cutoff.jump(cutoff);
        for channel in &mut self.channels {
            channel.reset();
            channel.set_cutoff(cutoff);
        }
    }

    /// The parameters for the samples that follow: the cutoff ramps there, resonance and type
    /// are taken as they are (a new type fades).
    pub fn set(&mut self, cutoff: f64, resonance: f64, filter_type: FilterType) {
        self.cutoff.set_target(cutoff);
        for channel in &mut self.channels {
            channel.set_resonance(resonance);
            channel.set_type(filter_type);
        }
    }

    /// One stereo frame.
    #[inline]
    pub fn process(&mut self, left: f64, right: f64) -> (f64, f64) {
        if self.cutoff.is_moving() {
            let hz = self.cutoff.advance();
            for channel in &mut self.channels {
                channel.set_cutoff(hz);
            }
        }
        (
            self.channels[0].process(left),
            self.channels[1].process(right),
        )
    }
}

#[cfg(test)]
mod tests;
