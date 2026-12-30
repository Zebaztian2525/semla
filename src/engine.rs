//! Everything the plugin does to the sound, without nih-plug (so it can be tested and measured on
//! its own):
//!
//! ```text
//!   in ┬→ Drive → + noise → [up 2×/4×] → filter (clean or OTA) → Low Cut → Tone → [down] → ÷ Drive ─ wet ┐
//!      └→ delay (the oversampling's) ───────────────────────────────────────────── dry ┴→
//!   Mix → Output → protection → out
//! ```
//!
//! - **Drive** (0 to +24 dB) raises the level into the filter, where it saturates; the same
//!   amount is taken off afterwards, so what changes is the character, not the loudness.
//! - **Output** (−12 to +12 dB).
//! - Both glide over 20 ms (in dB), as the cutoff does (on the filter's own clock).
//! - **Noise** ([`crate::noise`]): white noise at the filter's input, after Drive (so only in the
//!   wet signal), following the input's envelope or free.
//! - **Mix** (0–1): `(1 − Mix)·dry + Mix·wet`, the dry signal (the input, before Drive) delayed
//!   by exactly what the oversampling delays the wet one, so the two are in phase. Glides over
//!   20 ms. At 1 (with no noise) the output is 0.3's, bit for bit; at 0 the delayed input.
//! - **The filter envelope** ([`crate::envelope`]): octaves on the cutoff per sample, from notes or
//!   hits in the sound, and Keytrack. Past the cutoff's glide, so a fast attack stays fast; and
//!   delayed as much as the sound is on its way into the filter (half the oversampling's latency),
//!   so a note opens the filter on the very sample it came with. At 0 octaves nothing is changed.
//! - **Cutoff Fine**: ±100 cents (1/12 octave) on the cutoff, for tuning it. In octaves, with the envelope's and
//!   Vintage's and before the clamp; it glides as the cutoff does (20 ms, on the filter's own clock). At 0
//!   nothing is changed.
//! - **Vintage** ([`crate::vintage`]): each channel's slow drift and fixed tolerances: octaves on the
//!   cutoff, with the envelope's and before the clamp, and factors on the damping R and Character.
//!   At 0 nothing is changed.
//! - **Asymmetry** (0–1): how much more the filter's saturation bends one half of the wave than the other, in
//!   both models (the forms: [`crate::ota`], [`crate::filter`]): even harmonics, that grow with the level in
//!   the filter. It glides over 20 ms on the filter's clock. What it makes of DC a [`DcBlock`] takes away from the wet
//!   signal, after Tone, only while it is on. At 0 nothing is changed.
//! - **The sequencer** ([`crate::sequencer`]): its Gate row starts the envelope (with that trigger),
//!   its Cutoff row adds octaves with the envelope's, its Mode row replaces the Mode knob; delayed
//!   as the envelope is. Off, or with the host stopped, nothing is changed.
//! - **Low Cut** ([`crate::low_cut`]): a plain high-pass of 12 dB after the filter, at its rate. At 20 Hz
//!   the signal goes past it untouched.
//! - **Tone** ([`crate::tone`]): a low-pass after that, of 12 or 24 dB without resonance, or a resonant
//!   ladder ([`crate::ladder`]). At 20 kHz the signal goes past it untouched.
//! - **The protection** ([`protect`]): a soft limit that leaves everything up to +6 dBFS alone and
//!   rounds off what is above, so that nothing over [`CEILING`] (+9 dBFS) can come out, whatever
//!   the resonance does.
//! - **The model** ([`Model`]): the clean filter (`filter`, the port) or the OTA one (`ota`). A
//!   change hands the integrator states over and crossfades for 20 ms.
//! - **Mode and BP** ([`Mix`]): the output is `a·LP + b·HP` by the Mode knob (SEM style: LP,
//!   notch, HP), or the band-pass when BP is on. Mode glides per sample over 1 ms (an LFO on it
//!   doesn't click), BP crossfades over 20 ms.
//!
//! With Model = clean, Drive and Output at 0 dB, 1× and the output under +6 dBFS this is exactly
//! the filter of Semla 0.1.0, sample for sample; and Mode 0 / 0.5 / 1 or BP are exactly 0.2's
//! LP / Notch / HP / BP types (tested).

use crate::envelope::{self, Modulator};
use crate::filter::{
    mode_weights, Cutoff, FilterType, Svf, CUTOFF_SMOOTHING_SECONDS, DENORMAL, FADE_SECONDS,
};
use crate::low_cut::{self, LowCut};
use crate::noise::{Noise, NoiseMode};
use crate::ota::OtaSvf;
use crate::oversampling::{Factor, Oversampler};
use crate::sequencer::{self, Rows, Sequencer, Transport};
use crate::tone::{self, Fade, Slope, Tone, ToneModel};
use crate::vintage::{self, Offsets, Vintage};

/// The ranges of Drive and Output, in dB.
pub const MAX_DRIVE_DB: f64 = 24.0;
pub const MIN_OUTPUT_DB: f64 = -12.0;
pub const MAX_OUTPUT_DB: f64 = 12.0;
/// How long a change of Drive, Output or Mix takes, in seconds.
pub const LEVEL_SMOOTHING_SECONDS: f64 = 0.02;

/// Where the modulated cutoff stays: the Cutoff knob's range, in Hz.
pub const MIN_CUTOFF: f64 = 20.0;
pub const MAX_CUTOFF: f64 = 20_000.0;

/// Cutoff Fine goes this many cents up and down.
pub const MAX_FINE_CENTS: f64 = 100.0;

/// The saturation's asymmetry β at Asymmetry 1. Chosen so that the middle, 0.1, gives a second harmonic of
/// about −49 dB under a fundamental of −14 dBFS at the cutoff, with much resonance, in both models (Character 2).
pub const MAX_ASYMMETRY: f64 = 0.2;
/// The DC block's corner (−3 dB) in Hz: −0.1 dB at 20 Hz.
pub const DC_BLOCK_HZ: f64 = 3.0;

/// The protection: untouched up to [`KNEE`] (+6.0 dBFS), never above [`CEILING`] (+9.0 dBFS).
pub const KNEE: f64 = 1.995_262_314_968_879_5;
pub const CEILING: f64 = 2.818_382_931_264_454;

/// The clean model's least damping (the plugin's since 0.1.0): R ≥ 0.02. Why: see `lib.rs`.
/// (0.02 as an `f32`, as 0.1.0 had it: the same resonance to the last bit.)
pub const CLEAN_MIN_DAMPING: f64 = 0.02_f32 as f64;

/// Which filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    /// The port of `@audio/filter-oberheim`: tanh on the states.
    Clean,
    /// Tanh at the OTAs' inputs, solved per sample.
    Ota,
}

/// Everything the engine is set to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub cutoff: f64,
    /// Cutoff Fine in cents, ±[`MAX_FINE_CENTS`].
    pub cutoff_fine: f64,
    /// The Resonance knob, 0–1 (each model keeps its own least damping).
    pub resonance: f64,
    /// The Mode knob, 0–1: low-pass (0), notch (0.5), high-pass (1), and between (see
    /// [`mode_weights`]).
    pub mode: f64,
    /// The BP switch: the band-pass instead of Mode's mix.
    pub bp: bool,
    pub model: Model,
    pub drive_db: f64,
    pub output_db: f64,
    /// The OTA model's linear range (the plugin's Character, 1–3; see `ota::HEADROOM`). Not used
    /// by the clean model.
    pub character: f64,
    /// The Asymmetry knob, 0–1 ([`MAX_ASYMMETRY`]).
    pub asymmetry: f64,
    /// The Mix knob, 0 (dry) to 1 (wet).
    pub mix: f64,
    /// The Noise knob, 0–1 (see [`crate::noise::gain`]), and whether it follows the input.
    pub noise: f64,
    pub noise_mode: NoiseMode,
    /// The filter envelope, its amount and Keytrack.
    pub envelope: envelope::Settings,
    /// The Vintage knob, 0–1, and which unit it is (see [`crate::vintage`]).
    pub vintage: f64,
    pub seed: u32,
    pub sequencer: sequencer::Settings,
    /// Low Cut in Hz, [`low_cut::OPEN`] (there: no filter at all) to [`low_cut::MAX_LOW_CUT`].
    pub low_cut: f64,
    /// Tone in Hz, [`tone::MIN_TONE`] to [`tone::OPEN`] (there: no filter at all), and how steep.
    pub tone: f64,
    pub slope: Slope,
    /// Which low-pass Tone is; and Ladder's Tone Res and Bass Comp, 0–1. (The slope is Clean's.)
    pub tone_model: ToneModel,
    pub tone_res: f64,
    pub bass_comp: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            cutoff: 1000.0,
            cutoff_fine: 0.0,
            resonance: 0.0,
            mode: 0.0,
            bp: false,
            model: Model::Ota,
            drive_db: 0.0,
            output_db: 0.0,
            character: DEFAULT_CHARACTER,
            asymmetry: 0.0,
            mix: 1.0,
            noise: 0.0,
            noise_mode: NoiseMode::Follow,
            envelope: envelope::Settings::default(),
            vintage: 0.0,
            seed: vintage::DEFAULT_SEED,
            sequencer: sequencer::Settings::default(),
            low_cut: low_cut::OPEN,
            tone: tone::OPEN,
            slope: Slope::Db12,
            tone_model: ToneModel::Clean,
            tone_res: 0.0,
            bass_comp: 0.0,
        }
    }
}

impl Settings {
    /// These settings with Mode and BP set for one of the old types (as a project of 0.2 or
    /// earlier opens): LP Mode 0, Notch 0.5, HP 1, BP on (Mode 0).
    pub fn with_type(self, filter_type: FilterType) -> Settings {
        let (mode, bp) = match filter_type {
            FilterType::Lowpass => (0.0, false),
            FilterType::Notch => (0.5, false),
            FilterType::Highpass => (1.0, false),
            FilterType::Bandpass => (0.0, true),
        };
        Settings { mode, bp, ..self }
    }
}

/// Character (the OTA model's linear range) for new instances, chosen by listening.
pub const DEFAULT_CHARACTER: f64 = 2.0;

/// How long Mode takes to reach a new value (linear, per sample at the filter's rate): a
/// modulated Mode arrives as a value per block (or per automation step), and this joins them up.
/// Short enough to follow a fast LFO (100 Hz loses nothing to speak of), long enough that even a
/// jump from 0 to 1 doesn't click.
pub const MODE_SMOOTHING_SECONDS: f64 = 0.001;

/// The protection: `y` as it is up to [`KNEE`]; above, rounded off (the same slope at the knee,
/// a tanh curve) toward [`CEILING`], which it never reaches.
#[inline]
pub fn protect(y: f64) -> f64 {
    let size = y.abs();
    if size <= KNEE {
        y
    } else {
        let room = CEILING - KNEE;
        (KNEE + room * ((size - KNEE) / room).tanh()).copysign(y)
    }
}

pub fn db_to_gain(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// A level in dB that glides to a new value in a set time, as a gain.
#[derive(Debug, Clone)]
struct Level {
    db: f64,
    target: f64,
    step: f64,
    left: u32,
    steps: u32,
    gain: f64,
}

impl Level {
    fn new(sample_rate: f64, db: f64) -> Level {
        Level {
            db,
            target: db,
            step: 0.0,
            left: 0,
            steps: ((LEVEL_SMOOTHING_SECONDS * sample_rate).round() as u32).max(1),
            gain: db_to_gain(db),
        }
    }

    fn set(&mut self, db: f64) {
        if db != self.target {
            self.target = db;
            self.left = self.steps;
            self.step = (db - self.db) / self.steps as f64;
        }
    }

    fn jump(&mut self, db: f64) {
        *self = Level {
            db,
            target: db,
            left: 0,
            gain: db_to_gain(db),
            ..*self
        };
    }

    #[inline]
    fn advance(&mut self) -> f64 {
        if self.left > 0 {
            self.left -= 1;
            self.db = if self.left == 0 {
                self.target
            } else {
                self.db + self.step
            };
            self.gain = db_to_gain(self.db);
        }
        self.gain
    }
}

/// One channel's filter: both models, the one in use, and a crossfade from the other after a
/// change.
#[derive(Debug, Clone)]
struct Channel {
    clean: Svf,
    ota: OtaSvf,
    model: Model,
    /// The crossfade from the other model: 0 to 1 (1: none), and its step per sample.
    fade: f64,
    fade_step: f64,
}

impl Channel {
    fn new(rate: f64, settings: &Settings, offsets: &Offsets) -> Channel {
        let mut channel = Channel {
            clean: Svf::new(rate),
            ota: OtaSvf::new(rate),
            model: settings.model,
            fade: 1.0,
            fade_step: 1.0 / (FADE_SECONDS * rate),
        };
        channel.set_cutoff(settings.cutoff);
        channel.set_asymmetry(asymmetry_of(settings));
        channel.set(settings, offsets);
        // The type from the start, no fade.
        channel.clean.reset();
        channel.ota.reset();
        channel
    }

    fn set_cutoff(&mut self, hz: f64) {
        self.clean.set_cutoff(hz);
        self.ota.set_cutoff(hz);
    }

    /// The saturation's asymmetry β.
    fn set_asymmetry(&mut self, beta: f64) {
        self.clean.set_asymmetry(beta);
        self.ota.set_asymmetry(beta);
    }

    /// The settings, with this channel's `offsets` on the damping and Character (the cutoff's octaves
    /// are added per sample, in [`Engine::process`]). The damping's factor comes after the model's
    /// least damping, so the channels differ as much at full resonance as below it.
    fn set(&mut self, settings: &Settings, offsets: &Offsets) {
        self.clean
            .set_resonance(settings.resonance.clamp(0.0, 1.0 - CLEAN_MIN_DAMPING));
        self.clean.scale_damping(offsets.damping);
        self.ota.set_resonance(settings.resonance.clamp(0.0, 1.0));
        self.ota.scale_damping(offsets.damping);
        self.ota
            .set_headroom(settings.character * offsets.character);
        if settings.model != self.model {
            // The new model goes on from where the old one is (the same two integrators).
            match settings.model {
                Model::Clean => self.clean.set_states(self.ota.states()),
                Model::Ota => self.ota.set_states(self.clean.states()),
            }
            self.model = settings.model;
            self.fade = 0.0;
        }
    }

    fn reset(&mut self) {
        self.clean.reset();
        self.ota.reset();
        self.fade = 1.0;
    }

    /// One sample: the model's three outputs (crossfaded from the other model's after a change),
    /// mixed by `mix`.
    #[inline]
    fn process(&mut self, x: f64, mix: &Mix) -> f64 {
        let fading = self.fade < 1.0;
        // The model in use, and while fading the other one (it runs on until then).
        let (taps, old) = match self.model {
            Model::Clean => (self.clean.taps(x), fading.then(|| self.ota.taps(x))),
            Model::Ota => (self.ota.taps(x), fading.then(|| self.clean.taps(x))),
        };
        let Some(old) = old else {
            return mix.apply(taps);
        };
        let t = self.fade;
        let e = t * t * (3.0 - 2.0 * t);
        self.fade = (t + self.fade_step).min(1.0);
        let (y, old) = (mix.apply(taps), mix.apply(old));
        old + e * (y - old)
    }
}

/// How the three outputs are mixed at a sample: Mode's `a·LP + b·HP`, crossfaded toward the
/// band-pass by `e` (0: Mode's mix, 1: the band-pass).
#[derive(Debug, Clone, Copy)]
pub struct Mix {
    a: f64,
    b: f64,
    e: f64,
}

impl Mix {
    /// Mode 0–1, and how far toward the band-pass (0–1).
    pub fn new(mode: f64, bp: f64) -> Mix {
        let (a, b) = mode_weights(mode);
        Mix { a, b, e: bp }
    }

    /// The mix of [high-pass, band-pass, low-pass]. At Mode 0, 0.5 and 1 and with BP fully off
    /// or on it is exactly the old type's output (`lp`, `hp + lp`, `hp`, `bp`): the same
    /// operations, so the same bits.
    #[inline]
    pub fn apply(&self, [hp, bp, lp]: [f64; 3]) -> f64 {
        if self.e == 1.0 {
            return bp;
        }
        let modes = if self.b == 0.0 {
            self.a * lp
        } else if self.a == 0.0 {
            self.b * hp
        } else if self.a == 1.0 && self.b == 1.0 {
            hp + lp
        } else {
            self.a * lp + self.b * hp
        };
        if self.e == 0.0 {
            modes
        } else {
            modes + self.e * (bp - modes)
        }
    }
}

/// A value that moves to a new target in a fixed number of samples, in equal steps.
#[derive(Debug, Clone)]
pub(crate) struct Ramp {
    value: f64,
    target: f64,
    step: f64,
    left: u32,
    steps: u32,
}

impl Ramp {
    pub(crate) fn new(steps: u32, value: f64) -> Ramp {
        Ramp {
            value,
            target: value,
            step: 0.0,
            left: 0,
            steps: steps.max(1),
        }
    }

    pub(crate) fn set(&mut self, target: f64) {
        if target != self.target {
            self.target = target;
            self.left = self.steps;
            self.step = (target - self.value) / self.steps as f64;
        }
    }

    /// As [`Ramp::set`], but in `steps` samples from here on.
    pub(crate) fn set_over(&mut self, target: f64, steps: u32) {
        if target != self.target {
            self.steps = steps.max(1);
            self.set(target);
        }
    }

    pub(crate) fn target(&self) -> f64 {
        self.target
    }

    pub(crate) fn value(&self) -> f64 {
        self.value
    }

    pub(crate) fn is_moving(&self) -> bool {
        self.left > 0
    }

    pub(crate) fn jump(&mut self, value: f64) {
        self.value = value;
        self.target = value;
        self.left = 0;
    }

    #[inline]
    pub(crate) fn advance(&mut self) -> f64 {
        if self.left > 0 {
            self.left -= 1;
            self.value = if self.left == 0 {
                self.target
            } else {
                self.value + self.step
            };
        }
        self.value
    }
}

/// Room for what happened at the latest frames: half the longest latency and two more (for the
/// interpolation), as a power of two.
pub(crate) const HISTORY: usize = 64;

/// The latest frames of `N` values at the host's rate, read between frames at the filter's: what
/// moves the filter waits here for the sound it came with.
#[derive(Debug, Clone)]
pub(crate) struct History<const N: usize> {
    values: [[f64; N]; HISTORY],
    at: usize,
}

impl<const N: usize> History<N> {
    pub(crate) fn new() -> History<N> {
        History {
            values: [[0.0; N]; HISTORY],
            at: 0,
        }
    }

    #[inline]
    pub(crate) fn push(&mut self, values: [f64; N]) {
        self.at = (self.at + 1) % HISTORY;
        self.values[self.at] = values;
    }

    /// The values `back / times` frames before the latest (between two frames: a straight line
    /// between them).
    #[inline]
    pub(crate) fn before(&self, back: usize, times: usize) -> [f64; N] {
        let whole = back.div_ceil(times);
        let part = whole * times - back;
        let mut values = self.values[(self.at + HISTORY - whole) % HISTORY];
        if part != 0 {
            let after = self.values[(self.at + HISTORY - whole + 1) % HISTORY];
            for (before, after) in values.iter_mut().zip(after) {
                *before += part as f64 / times as f64 * (after - *before);
            }
        }
        values
    }
}

/// The mix's own glides, at the filter's rate: Mode (linear, [`MODE_SMOOTHING_SECONDS`]) and the
/// BP switch (a 20 ms smoothstep crossfade).
#[derive(Debug, Clone)]
pub(crate) struct Mixer {
    mode: Ramp,
    /// 0 (Mode's mix) to 1 (band-pass), moving toward `bp_target`; its step per sample.
    bp: f64,
    bp_target: f64,
    bp_step: f64,
}

impl Mixer {
    fn new(rate: f64, settings: &Settings) -> Mixer {
        let bp = if settings.bp { 1.0 } else { 0.0 };
        Mixer {
            mode: Ramp::new(
                (MODE_SMOOTHING_SECONDS * rate).round() as u32,
                settings.mode.clamp(0.0, 1.0),
            ),
            bp,
            bp_target: bp,
            bp_step: 1.0 / (FADE_SECONDS * rate),
        }
    }

    fn set(&mut self, settings: &Settings) {
        self.mode.set(settings.mode.clamp(0.0, 1.0));
        self.bp_target = if settings.bp { 1.0 } else { 0.0 };
    }

    pub(crate) fn jump(&mut self) {
        let target = self.mode.target;
        self.mode.jump(target);
        self.bp = self.bp_target;
    }

    /// Tests: the knobs alone, as the engine was before the sequencer.
    #[cfg(test)]
    fn advance(&mut self) -> Mix {
        self.advance_with(&Rows::NONE)
    }

    /// The next sample, with the sequencer's Mode row over the knob.
    #[inline]
    fn advance_with(&mut self, rows: &Rows) -> Mix {
        let mode = rows.mode_from(self.mode.advance());
        if self.bp != self.bp_target {
            self.bp = if self.bp < self.bp_target {
                (self.bp + self.bp_step).min(1.0)
            } else {
                (self.bp - self.bp_step).max(0.0)
            };
        }
        let t = self.bp;
        Mix::new(mode, t * t * (3.0 - 2.0 * t))
    }
}

/// The oversampling the filter runs at for a chosen factor: the OTA model never runs at 1×
/// (its Newton solve doesn't always converge near the top of the range there), so 1× is 2× for
/// it. The clean model runs at the factor chosen (1×: 0.1.0's filter, no delay).
pub fn effective_factor(chosen: Factor, model: Model) -> Factor {
    match (model, chosen) {
        (Model::Ota, Factor::X1) => Factor::X2,
        _ => chosen,
    }
}

/// The cutoff `hz` moved by `octaves`, kept in the filter's range (0 octaves: `hz` itself).
#[inline]
pub fn modulated_cutoff(hz: f64, octaves: f64) -> f64 {
    if octaves == 0.0 {
        hz
    } else {
        (hz * octaves.exp2()).clamp(MIN_CUTOFF, MAX_CUTOFF)
    }
}

/// Cutoff Fine as octaves (0 cents: exactly 0).
pub fn fine_octaves(cents: f64) -> f64 {
    cents.clamp(-MAX_FINE_CENTS, MAX_FINE_CENTS) / 1200.0
}

/// The glide of Cutoff Fine for a filter that runs at `rate`, at `octaves`: as long as the cutoff's.
fn fine_glide(rate: f64, octaves: f64) -> Ramp {
    Ramp::new((CUTOFF_SMOOTHING_SECONDS * rate).round() as u32, octaves)
}

/// The saturation's asymmetry β that `settings` ask for.
fn asymmetry_of(settings: &Settings) -> f64 {
    MAX_ASYMMETRY * settings.asymmetry.clamp(0.0, 1.0)
}

/// The glide of the asymmetry β for a filter that runs at `rate`.
fn asymmetry_glide(rate: f64, beta: f64) -> Ramp {
    Ramp::new((LEVEL_SMOOTHING_SECONDS * rate).round() as u32, beta)
}

/// Takes the DC out of both channels: a high-pass of 6 dB per octave at [`DC_BLOCK_HZ`], trapezoidal, so its gain
/// at DC is exactly 0. As the signal less its own slow mean, which starts at 0, it can begin in the middle of a sound.
#[derive(Debug, Clone)]
struct DcBlock {
    /// How much of the mean is taken away (0: nothing runs).
    on: Fade,
    gain: f64,
    states: [f64; 2],
}

impl DcBlock {
    fn new(sample_rate: f64, on: bool) -> DcBlock {
        let g = (std::f64::consts::PI * DC_BLOCK_HZ / sample_rate).tan();
        DcBlock {
            on: Fade::new(sample_rate, on),
            gain: g / (1.0 + g),
            states: [0.0; 2],
        }
    }

    #[inline]
    fn process(&mut self, frame: [f64; 2]) -> [f64; 2] {
        if self.on.is_off() {
            self.states = [0.0; 2];
            return frame;
        }
        let on = self.on.advance();
        let mut out = frame;
        for (y, state) in out.iter_mut().zip(&mut self.states) {
            let step = self.gain * (*y - *state);
            let mean = *state + step;
            *state = mean + step;
            if state.abs() < DENORMAL {
                *state = 0.0;
            }
            *y -= on * mean;
        }
        out
    }
}

/// The room for the dry signal: the longest latency and the sample itself, as a power of two.
const DRY_LENGTH: usize = (Factor::X4.latency() as usize + 1).next_power_of_two();

/// One channel's dry signal, delayed by up to the longest latency. It keeps the input whatever the
/// delay is, so another delay can be read at once.
#[derive(Debug, Clone)]
struct Dry {
    buffer: [f64; DRY_LENGTH],
    at: usize,
}

impl Dry {
    fn new() -> Dry {
        Dry {
            buffer: [0.0; DRY_LENGTH],
            at: 0,
        }
    }

    /// Take `x`, and give the input `delay` samples ago (0: `x` itself).
    #[inline]
    fn next(&mut self, x: f64, delay: usize) -> f64 {
        self.at = (self.at + 1) % DRY_LENGTH;
        self.buffer[self.at] = x;
        self.buffer[(self.at + DRY_LENGTH - delay) % DRY_LENGTH]
    }
}

/// The whole stereo signal path.
#[derive(Debug, Clone)]
pub struct Engine {
    sample_rate: f64,
    /// The factor chosen (the Oversampling parameter), and the one the filter runs at
    /// ([`effective_factor`]).
    chosen: Factor,
    factor: Factor,
    settings: Settings,
    channels: [Channel; 2],
    oversamplers: [Oversampler; 2],
    /// The cutoff's glide, on the filter's clock (the oversampled rate).
    cutoff: Cutoff,
    /// Cutoff Fine's, in octaves, on the same clock.
    fine: Ramp,
    /// The asymmetry β, on the same clock, and what takes its DC away.
    asymmetry: Ramp,
    dc_block: DcBlock,
    /// What moves it besides (the envelope and Keytrack; Vintage, for each channel by itself), and
    /// the octaves the filters have now.
    modulator: Modulator,
    vintage: Vintage,
    sequencer: Sequencer,
    octaves: [f64; 2],
    /// Mode and BP, on the filter's clock.
    mixer: Mixer,
    low_cut: LowCut,
    tone: Tone,
    drive: Level,
    output: Level,
    noise: Noise,
    /// The dry signal, and how much of the wet one is heard.
    dry: [Dry; 2],
    mix: Ramp,
}

impl Engine {
    /// An engine at `sample_rate` (the host's), oversampled by `chosen` (OTA: at least 2×, see
    /// [`effective_factor`]). Allocates (the oversampling filters): not on the audio thread.
    pub fn new(sample_rate: f64, chosen: Factor, settings: Settings) -> Engine {
        let factor = effective_factor(chosen, settings.model);
        let rate = sample_rate * factor.times() as f64;
        let vintage = Vintage::new(sample_rate, settings.vintage, settings.seed);
        Engine {
            sample_rate,
            chosen,
            factor,
            settings,
            channels: (*vintage.offsets()).map(|o| Channel::new(rate, &settings, &o)),
            oversamplers: [Oversampler::default(), Oversampler::default()],
            cutoff: Cutoff::new(rate, settings.cutoff),
            fine: fine_glide(rate, fine_octaves(settings.cutoff_fine)),
            asymmetry: asymmetry_glide(rate, asymmetry_of(&settings)),
            dc_block: DcBlock::new(sample_rate, settings.asymmetry > 0.0),
            modulator: Modulator::new(sample_rate, &settings.envelope),
            sequencer: Sequencer::new(sample_rate, &settings.sequencer),
            vintage,
            octaves: [0.0; 2],
            mixer: Mixer::new(rate, &settings),
            low_cut: LowCut::new(rate, &settings),
            tone: Tone::new(rate, &settings),
            drive: Level::new(sample_rate, settings.drive_db),
            output: Level::new(sample_rate, settings.output_db),
            noise: Noise::new(sample_rate, settings.noise, settings.noise_mode),
            dry: [Dry::new(), Dry::new()],
            mix: Ramp::new(
                (LEVEL_SMOOTHING_SECONDS * sample_rate).round() as u32,
                settings.mix.clamp(0.0, 1.0),
            ),
        }
    }

    /// The factor the filter runs at.
    pub fn factor(&self) -> Factor {
        self.factor
    }

    /// The factor chosen (the filter may run faster: [`effective_factor`]).
    pub fn chosen_factor(&self) -> Factor {
        self.chosen
    }

    /// What it is set to.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The delay the oversampling adds, in samples at the host's rate.
    pub fn latency(&self) -> u32 {
        self.factor.latency()
    }

    /// Another oversampling factor chosen. If the filter's rate changes, it starts again (silent)
    /// at the new rate, and the latency changes (the dry signal's delay with it). No allocation.
    pub fn set_factor(&mut self, chosen: Factor) {
        self.chosen = chosen;
        self.run_at(effective_factor(chosen, self.settings.model));
    }

    /// The filter at `factor`: if that is another rate, it starts again there, silent.
    fn run_at(&mut self, factor: Factor) {
        if factor == self.factor {
            return;
        }
        let rate = self.sample_rate * factor.times() as f64;
        self.factor = factor;
        let settings = Settings {
            cutoff: self.cutoff.value(),
            ..self.settings
        };
        self.channels = (*self.vintage.offsets()).map(|o| Channel::new(rate, &settings, &o));
        self.cutoff = Cutoff::new(rate, settings.cutoff);
        self.cutoff.set_target(self.settings.cutoff);
        self.fine = fine_glide(rate, self.fine.value());
        self.fine.set(fine_octaves(self.settings.cutoff_fine));
        let beta = self.asymmetry.value();
        self.asymmetry = asymmetry_glide(rate, beta);
        self.asymmetry.set(asymmetry_of(&self.settings));
        for channel in &mut self.channels {
            channel.set_asymmetry(beta);
        }
        self.dc_block.states = [0.0; 2];
        self.octaves = [0.0; 2];
        self.mixer = Mixer::new(rate, &self.settings);
        self.low_cut = self.low_cut.at_rate(rate, &self.settings);
        self.tone = self.tone.at_rate(rate, &self.settings);
        for oversampler in &mut self.oversamplers {
            oversampler.reset();
        }
    }

    /// Silence, with every setting where it is going.
    pub fn reset(&mut self) {
        let settings = self.settings;
        self.cutoff.jump(settings.cutoff);
        self.fine.jump(fine_octaves(settings.cutoff_fine));
        self.asymmetry.jump(asymmetry_of(&settings));
        self.dc_block = DcBlock::new(self.sample_rate, settings.asymmetry > 0.0);
        self.modulator.reset();
        self.sequencer.reset();
        self.vintage.reset();
        self.octaves = [0.0; 2];
        self.mixer.jump();
        self.low_cut.reset(&settings);
        self.tone.reset(&settings);
        self.drive.jump(settings.drive_db);
        self.output.jump(settings.output_db);
        self.noise.reset();
        self.dry = [Dry::new(), Dry::new()];
        self.mix.jump(self.mix.target());
        for (channel, offsets) in self.channels.iter_mut().zip(self.vintage.offsets()) {
            channel.set(&settings, offsets);
            channel.reset();
            channel.set_cutoff(settings.cutoff);
            channel.set_asymmetry(asymmetry_of(&settings));
        }
        for oversampler in &mut self.oversamplers {
            oversampler.reset();
        }
    }

    /// The settings for the samples that follow: the levels, the cutoff and Mode glide there, BP
    /// and a new model fade. (A change of model that changes the filter's rate, Clean at 1× ↔ OTA,
    /// starts the filter again at the new rate instead: [`effective_factor`].)
    pub fn set(&mut self, settings: Settings) {
        self.settings = settings;
        self.run_at(effective_factor(self.chosen, settings.model));
        self.cutoff.set_target(settings.cutoff);
        self.fine.set(fine_octaves(settings.cutoff_fine));
        self.asymmetry.set(asymmetry_of(&settings));
        self.modulator.set(&settings.envelope);
        self.sequencer.set(&settings.sequencer);
        self.mixer.set(&settings);
        self.low_cut.set(&settings);
        self.tone.set(&settings);
        self.drive.set(settings.drive_db.clamp(0.0, MAX_DRIVE_DB));
        self.output
            .set(settings.output_db.clamp(MIN_OUTPUT_DB, MAX_OUTPUT_DB));
        self.noise.set(settings.noise, settings.noise_mode);
        self.mix.set(settings.mix.clamp(0.0, 1.0));
        self.vintage.set(settings.vintage, settings.seed);
        self.set_channels();
    }

    /// The channels' settings, each with its own tolerances.
    fn set_channels(&mut self) {
        for (channel, offsets) in self.channels.iter_mut().zip(self.vintage.offsets()) {
            channel.set(&self.settings, offsets);
        }
    }

    /// A note before the next frame, `velocity` 0–1 (0: let go).
    pub fn note_on(&mut self, channel: u8, note: u8, velocity: f64) {
        self.modulator.note_on((channel, note), velocity);
    }

    pub fn note_off(&mut self, channel: u8, note: u8) {
        self.modulator.note_off((channel, note));
    }

    pub fn all_notes_off(&mut self) {
        self.modulator.all_notes_off();
    }

    /// Where the host is at the next frame, `None` when it doesn't play: at the start of every block,
    /// after [`Engine::set`]. The sequencer goes by it.
    pub fn transport(&mut self, host: Option<Transport>) {
        self.sequencer.transport(host);
    }

    /// The sequencer, after the latest frame.
    pub fn sequencer(&self) -> &Sequencer {
        &self.sequencer
    }

    /// The envelope and the octaves on the cutoff, after the latest frame.
    pub fn modulator(&self) -> &Modulator {
        &self.modulator
    }

    /// Vintage's drift and tolerances, after the latest frame.
    pub fn vintage(&self) -> &Vintage {
        &self.vintage
    }

    /// Cutoff Fine as it is now, in octaves.
    pub fn fine(&self) -> f64 {
        self.fine.value()
    }

    /// The octaves on the cutoff after the latest frame from all that moves by itself, the mean of the
    /// channels. (Without Cutoff Fine, a knob as Cutoff is.)
    pub fn octaves(&self) -> f64 {
        self.modulator.octaves() + self.sequencer.rows().octaves + self.vintage.octaves()
    }

    /// One stereo frame at the host's rate.
    #[inline]
    pub fn process(&mut self, left: f64, right: f64) -> (f64, f64) {
        let drive = self.drive.advance();
        let output = self.output.advance();
        let mix = self.mix.advance();
        let noise = self.noise.next([left, right]);
        if let Some(open) = self.sequencer.advance() {
            self.modulator.gate(open);
        }
        self.modulator.advance([left, right]);
        if self.vintage.advance() {
            self.set_channels();
        }
        let [left_offset, right_offset] = self.vintage.offsets().map(|o| o.octaves);
        let latency = self.latency() as usize;
        let times = self.factor.times();
        // The way into the filter: half the latency, in samples at the filter's rate.
        let way_in = latency * times / 2;
        let mut high = [[0.0; 4]; 2];
        let mut dry = [0.0; 2];
        for (ch, x) in [left, right].into_iter().enumerate() {
            dry[ch] = self.dry[ch].next(x, latency);
            let mut filtered = x * drive;
            if let Some(noise) = noise {
                filtered += noise[ch];
            }
            self.oversamplers[ch].up(self.factor, filtered, &mut high[ch]);
        }
        // (Sample by sample across both channels: the cutoff's glide is shared.)
        #[allow(clippy::needless_range_loop)]
        for i in 0..times {
            // (The envelope's are the sound's, so they wait for it; the drift is too slow to matter.)
            let back = way_in - i.min(way_in);
            let rows = self.sequencer.before(back, times);
            let octaves = self.modulator.octaves_before(back, times) + rows.octaves;
            let fine = self.fine.advance();
            let octaves = [octaves + left_offset + fine, octaves + right_offset + fine];
            if self.cutoff.is_moving() || octaves != self.octaves {
                self.octaves = octaves;
                let hz = self.cutoff.advance();
                for (channel, octaves) in self.channels.iter_mut().zip(octaves) {
                    channel.set_cutoff(modulated_cutoff(hz, octaves));
                }
            }
            if self.asymmetry.is_moving() {
                let beta = self.asymmetry.advance();
                for channel in &mut self.channels {
                    channel.set_asymmetry(beta);
                }
            }
            let outputs = self.mixer.advance_with(&rows);
            for (ch, channel) in self.channels.iter_mut().enumerate() {
                high[ch][i] = channel.process(high[ch][i], &outputs);
            }
            if !self.low_cut.is_open() {
                [high[0][i], high[1][i]] = self.low_cut.process([high[0][i], high[1][i]]);
            }
            if !self.tone.is_open() {
                [high[0][i], high[1][i]] = self.tone.process([high[0][i], high[1][i]], drive);
            }
        }
        // (On until the asymmetry has gone all the way to 0.)
        self.dc_block
            .on
            .set(self.asymmetry.value() > 0.0 || self.asymmetry.is_moving());
        let mut wets = [0.0; 2];
        for (ch, wet) in wets.iter_mut().enumerate() {
            *wet = self.oversamplers[ch].down(self.factor, &high[ch]);
        }
        let wets = self.dc_block.process(wets);
        let gain = output / drive;
        let mut out = [0.0; 2];
        for (ch, y) in out.iter_mut().enumerate() {
            // (Output is in both terms, which is the same as after the sum: so that at Mix 1 this is
            // the wet signal alone, and at Mix 0 the dry one, to the last bit.)
            let wet = wets[ch] * gain;
            *y = protect(if mix == 1.0 {
                wet
            } else if mix == 0.0 {
                dry[ch] * output
            } else {
                (1.0 - mix) * (dry[ch] * output) + mix * wet
            });
        }
        (out[0], out[1])
    }
}

#[cfg(test)]
mod tests;
