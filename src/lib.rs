//! Semla: a 12 dB/octave state-variable filter after the SEM synthesizer's, as a CLAP plugin
//! (stereo audio effect), with an oscilloscope in its window.
//!
//! - `filter`: the clean model, ported from `@audio/filter-oberheim`; `ota`: the OTA model.
//! - `oversampling`: 1×/2×/4× around the filter; `noise`: white noise into it; `engine`: the whole
//!   signal path (Drive, the noise, the filter, Mix, Output, the protection). None of them depend
//!   on nih-plug.
//! - `envelope`: notes (or hits in the sound) to an AHDSR envelope to octaves on the cutoff;
//!   `live`: where it is, from the audio thread to the window.
//! - `tone`: the low-pass after the filter, Clean or Ladder (`ladder`); `low_cut`: the high-pass.
//! - `sequencer`: 16 steps in time with the host: gates to the envelope, octaves on the cutoff and
//!   Mode.
//! - `vintage`: the analog unit: slow drift and fixed tolerances, from a seed.
//! - `analysis`: measuring them (the tests, `cargo run --bin measure`).
//! - `scope`: audio from the audio thread to the window, lock-free; `meter`: the window's trigger,
//!   pitch and levels.
//! - `editor`: the window (panels, knobs, buttons, the scope), in [`theme`]'s colours.
//! - `state`: the plugin's own saved state, with a version and migrations (also of the
//!   parameters, through [`Plugin::filter_state`]).
//! - `config`: settings shared by every instance (language, help tips), in the system's
//!   settings folder.

use nih_plug::prelude::*;
use nih_plug_egui::EguiState;
use std::sync::Arc;

pub mod analysis;
mod config;
mod editor;
pub mod engine;
pub mod envelope;
pub mod filter;
mod help;
mod i18n;
mod kind;
mod knob;
pub mod ladder;
mod live;
pub mod low_cut;
mod meter;
pub mod noise;
pub mod ota;
pub mod oversampling;
#[cfg(test)]
mod preview;
pub mod response;
mod scope;
pub mod sequencer;
mod settings;
mod state;
mod text;
mod theme;
pub mod tone;
mod typing;
pub mod vintage;
mod widgets;

use engine::{Engine, Model, Settings};
use envelope::{GlideMode, Priority, Trigger};
use kind::KIND;
use live::Live;
use noise::NoiseMode;
use oversampling::Factor;
use scope::Scope;
use sequencer::{Rate, Transport};
use tone::{Slope, ToneModel};

/// The cutoff's range in Hz (the package's), and where it starts.
pub const MIN_CUTOFF: f32 = 20.0;
pub const MAX_CUTOFF: f32 = 20_000.0;
const DEFAULT_CUTOFF: f32 = 1000.0;

/// The least damping the clean model has: R = 1 − resonance stays at 0.02 or more, so the
/// Resonance knob's 1 is that filter's 0.98 (`engine::CLEAN_MIN_DAMPING`).
///
/// Why: the package allows resonance 1, R = 0, an undamped filter. Its linear part then has no
/// loss at all: for small signals the gain at the cutoff, 1/(2R), is infinite, and once excited
/// it rings on at the cutoff by itself, held up only by tanh on the states (the stability test
/// still hears it at −60 dB after 40 s of silence). R = 0.02 is a gain of 25 (+28 dB) at the
/// cutoff: a resonance that can be pushed hard and still dies out when the input stops.
///
/// The OTA model goes further, to R = 0.005 (`ota::MIN_DAMPING`): there the saturation at the
/// integrators' inputs holds the peak down.
pub const MIN_DAMPING: f32 = 0.02;

/// The model as a parameter: Clean ("Ren" in Swedish), the port; OTA, saturating at the OTAs'
/// inputs.
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelParam {
    #[id = "clean"]
    #[name = "Clean"]
    Clean,
    #[id = "ota"]
    #[name = "OTA"]
    Ota,
}

impl ModelParam {
    pub const ALL: [ModelParam; 2] = [ModelParam::Clean, ModelParam::Ota];

    pub fn model(self) -> Model {
        match self {
            ModelParam::Clean => Model::Clean,
            ModelParam::Ota => Model::Ota,
        }
    }
}

/// The oversampling as a parameter.
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum OversamplingParam {
    #[id = "1x"]
    #[name = "1×"]
    X1,
    #[id = "2x"]
    #[name = "2×"]
    X2,
    #[id = "4x"]
    #[name = "4×"]
    X4,
}

impl OversamplingParam {
    pub const ALL: [OversamplingParam; 3] = [
        OversamplingParam::X1,
        OversamplingParam::X2,
        OversamplingParam::X4,
    ];

    pub fn factor(self) -> Factor {
        match self {
            OversamplingParam::X1 => Factor::X1,
            OversamplingParam::X2 => Factor::X2,
            OversamplingParam::X4 => Factor::X4,
        }
    }
}

/// What the noise's level does, as a parameter.
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseModeParam {
    #[id = "follow"]
    #[name = "Follow"]
    Follow,
    #[id = "free"]
    #[name = "Free"]
    Free,
}

impl NoiseModeParam {
    pub const ALL: [NoiseModeParam; 2] = [NoiseModeParam::Follow, NoiseModeParam::Free];

    pub fn mode(self) -> NoiseMode {
        match self {
            NoiseModeParam::Follow => NoiseMode::Follow,
            NoiseModeParam::Free => NoiseMode::Free,
        }
    }
}

/// What starts the envelope, as a parameter.
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerParam {
    #[id = "note"]
    #[name = "Note"]
    Note,
    #[id = "audio"]
    #[name = "Audio"]
    Audio,
    #[id = "seq"]
    #[name = "Seq"]
    Seq,
}

impl TriggerParam {
    pub const ALL: [TriggerParam; 3] = [TriggerParam::Note, TriggerParam::Audio, TriggerParam::Seq];

    pub fn trigger(self) -> Trigger {
        match self {
            TriggerParam::Note => Trigger::Note,
            TriggerParam::Audio => Trigger::Audio,
            TriggerParam::Seq => Trigger::Seq,
        }
    }
}

/// Which of the notes held Keytrack follows, as a parameter.
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriorityParam {
    #[id = "last"]
    #[name = "Last"]
    Last,
    #[id = "low"]
    #[name = "Low"]
    Low,
    #[id = "high"]
    #[name = "High"]
    High,
}

impl PriorityParam {
    pub const ALL: [PriorityParam; 3] =
        [PriorityParam::Last, PriorityParam::Low, PriorityParam::High];

    pub fn priority(self) -> Priority {
        match self {
            PriorityParam::Last => Priority::Last,
            PriorityParam::Low => Priority::Low,
            PriorityParam::High => Priority::High,
        }
    }
}

/// When Keytrack glides, as a parameter.
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlideModeParam {
    #[id = "always"]
    #[name = "Always"]
    Always,
    #[id = "legato"]
    #[name = "Legato"]
    Legato,
}

impl GlideModeParam {
    pub const ALL: [GlideModeParam; 2] = [GlideModeParam::Always, GlideModeParam::Legato];

    pub fn mode(self) -> GlideMode {
        match self {
            GlideModeParam::Always => GlideMode::Always,
            GlideModeParam::Legato => GlideMode::Legato,
        }
    }
}

/// How steep Tone is, as a parameter.
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlopeParam {
    #[id = "12"]
    #[name = "12 dB"]
    Db12,
    #[id = "24"]
    #[name = "24 dB"]
    Db24,
}

impl SlopeParam {
    pub const ALL: [SlopeParam; 2] = [SlopeParam::Db12, SlopeParam::Db24];

    pub fn slope(self) -> Slope {
        match self {
            SlopeParam::Db12 => Slope::Db12,
            SlopeParam::Db24 => Slope::Db24,
        }
    }
}

/// Which low-pass Tone is, as a parameter.
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToneModelParam {
    #[id = "clean"]
    #[name = "Clean"]
    Clean,
    #[id = "ladder"]
    #[name = "Ladder"]
    Ladder,
}

impl ToneModelParam {
    pub const ALL: [ToneModelParam; 2] = [ToneModelParam::Clean, ToneModelParam::Ladder];

    pub fn model(self) -> ToneModel {
        match self {
            ToneModelParam::Clean => ToneModel::Clean,
            ToneModelParam::Ladder => ToneModel::Ladder,
        }
    }
}

/// How long the sequencer's steps are, as a parameter.
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateParam {
    #[id = "4"]
    #[name = "1/4"]
    Quarter,
    #[id = "8"]
    #[name = "1/8"]
    Eighth,
    #[id = "8t"]
    #[name = "1/8T"]
    EighthTriplet,
    #[id = "16"]
    #[name = "1/16"]
    Sixteenth,
    #[id = "16t"]
    #[name = "1/16T"]
    SixteenthTriplet,
    #[id = "32"]
    #[name = "1/32"]
    ThirtySecond,
}

impl RateParam {
    pub const ALL: [RateParam; 6] = [
        RateParam::Quarter,
        RateParam::Eighth,
        RateParam::EighthTriplet,
        RateParam::Sixteenth,
        RateParam::SixteenthTriplet,
        RateParam::ThirtySecond,
    ];

    pub fn rate(self) -> Rate {
        match self {
            RateParam::Quarter => Rate::Quarter,
            RateParam::Eighth => Rate::Eighth,
            RateParam::EighthTriplet => Rate::EighthTriplet,
            RateParam::Sixteenth => Rate::Sixteenth,
            RateParam::SixteenthTriplet => Rate::SixteenthTriplet,
            RateParam::ThirtySecond => Rate::ThirtySecond,
        }
    }
}

#[derive(Params)]
pub struct SemlaParams {
    /// The cutoff in Hz. Not smoothed by nih-plug: the engine glides it over 20 ms itself.
    #[id = "cutoff"]
    pub cutoff: FloatParam,
    /// Cents on the cutoff, ±100, in steps of 0.1 ([`fine_param`]). Glides in the engine, as the cutoff.
    #[id = "cutoff_fine"]
    pub cutoff_fine: FloatParam,
    /// 0–1, the package's resonance (R = 1 − resonance), each model with its least damping.
    #[id = "resonance"]
    pub resonance: FloatParam,
    /// SEM-style Mode, 0–1: low-pass (0), notch (0.5), high-pass (1), mixed between
    /// (`filter::mode_weights`). Glides per sample in the engine. (Replaces 0.2's "type"
    /// parameter; the migration maps it.)
    #[id = "mode"]
    pub mode: FloatParam,
    /// The BP switch: the band-pass instead of Mode, crossfaded over 20 ms.
    #[id = "bp"]
    pub bp: BoolParam,
    /// The high-pass after the filter ([`low_cut`]), as log₁₀ of its frequency in Hz ([`low_cut_param`]);
    /// at the bottom there is none. Glides in the engine.
    #[id = "low_cut"]
    pub low_cut: FloatParam,

    /// The low-pass after the filter ([`tone`]), as log₁₀ of its frequency in Hz, so the knob is
    /// exactly logarithmic ([`tone_param`]); at the top there is none. Glides in the engine.
    #[id = "tone"]
    pub tone: FloatParam,
    /// 12 or 24 dB per octave, crossfaded over 20 ms.
    #[id = "slope"]
    pub slope: EnumParam<SlopeParam>,
    /// Clean or Ladder, crossfaded over 20 ms. The slope is Clean's; the two under here Ladder's.
    #[id = "tone_model"]
    pub tone_model: EnumParam<ToneModelParam>,
    /// Ladder's resonance, 0–1 ([`tone::feedback`]). Glides in the engine.
    #[id = "tone_res"]
    pub tone_res: FloatParam,
    /// How much of the bass Ladder's resonance takes is put back, 0–1, shown in percent.
    #[id = "bass_comp"]
    pub bass_comp: FloatParam,
    #[id = "model"]
    pub model: EnumParam<ModelParam>,
    /// Gain into the filter, 0 to +24 dB, taken off again after it. Glides in the engine.
    #[id = "drive"]
    pub drive: FloatParam,
    /// The OTA model's linear range (`ota::HEADROOM`): 1–3 on a logarithmic scale, 2 for new
    /// instances. Only the OTA model. Projects of 0.2 keep theirs, held to 1–3 (`state`).
    #[id = "character"]
    pub character: FloatParam,
    /// How uneven the filter's saturation is, 0–1, shown in percent ([`engine::MAX_ASYMMETRY`]): even
    /// harmonics, in both models. Glides in the engine.
    #[id = "asymmetry"]
    pub asymmetry: FloatParam,
    /// −12 to +12 dB. Glides in the engine.
    #[id = "output"]
    pub output: FloatParam,
    /// Dry (0) to wet (1), shown in percent. Glides in the engine.
    #[id = "mix"]
    pub mix: FloatParam,
    /// Noise into the filter, 0–1, shown in percent ([`noise::gain`]). Glides in the engine.
    #[id = "noise"]
    pub noise: FloatParam,
    /// Whether the noise follows the input's level or is constant.
    #[id = "noise_mode"]
    pub noise_mode: EnumParam<NoiseModeParam>,
    /// 1×, 2× or 4×. Not automatable: it changes the latency.
    #[id = "oversampling"]
    pub oversampling: EnumParam<OversamplingParam>,

    /// The envelope's times. Attack, Decay and Release are the logarithm (base 10) of the time in
    /// seconds, so the knob is exactly logarithmic ([`time_param`]); Hold is in seconds
    /// ([`hold_param`]). What the times mean: [`envelope::Ahdsr`].
    #[id = "env_attack"]
    pub env_attack: FloatParam,
    #[id = "env_hold"]
    pub env_hold: FloatParam,
    #[id = "env_decay"]
    pub env_decay: FloatParam,
    #[id = "env_sustain"]
    pub env_sustain: FloatParam,
    #[id = "env_release"]
    pub env_release: FloatParam,
    /// Octaves on the cutoff at the envelope's top. Glides in the engine.
    #[id = "env_amount"]
    pub env_amount: FloatParam,
    /// How much the velocity scales Env Amount.
    #[id = "env_velocity"]
    pub env_velocity: FloatParam,
    #[id = "keytrack"]
    pub keytrack: FloatParam,
    /// Which of the notes held Keytrack follows, and the time it takes to a new one (in seconds,
    /// [`glide_param`]).
    #[id = "note_priority"]
    pub note_priority: EnumParam<PriorityParam>,
    #[id = "glide"]
    pub glide: FloatParam,
    /// Whether every new note glides, or only overlapping ones. (Not the envelope's `env_legato`.)
    #[id = "glide_mode"]
    pub glide_mode: EnumParam<GlideModeParam>,
    #[id = "env_trigger"]
    pub env_trigger: EnumParam<TriggerParam>,
    /// The level that counts as a hit, with the trigger Audio.
    #[id = "env_threshold"]
    pub env_threshold: FloatParam,
    /// Overlapping notes don't start the envelope again. (Named "Legato" before Glide Mode came.)
    #[id = "env_legato"]
    pub env_legato: BoolParam,

    /// Drift and tolerances ([`vintage`]), 0–1, shown in percent. Glides in the engine.
    #[id = "vintage"]
    pub vintage: FloatParam,

    /// The sequencer ([`sequencer`]). Its steps are not parameters: they are in the state.
    #[id = "seq_on"]
    pub seq_on: BoolParam,
    #[id = "seq_rate"]
    pub seq_rate: EnumParam<RateParam>,
    #[id = "seq_length"]
    pub seq_length: IntParam,
    /// 0.5–0.75, shown in percent: 66.7 % is a triplet feel.
    #[id = "seq_swing"]
    pub seq_swing: FloatParam,
    /// The part of a step the gate is open.
    #[id = "seq_gate_length"]
    pub seq_gate_length: FloatParam,
    #[id = "seq_cutoff_depth"]
    pub seq_cutoff_depth: FloatParam,
    #[id = "seq_mode_depth"]
    pub seq_mode_depth: FloatParam,
    /// The part of a step the rows take to glide to its value.
    #[id = "seq_smooth"]
    pub seq_smooth: FloatParam,

    /// The plugin's own state, saved with the host project (see [`state`]): which unit it is, and the
    /// sequencer's steps.
    #[persist = "state"]
    pub state: state::Saved,

    /// Editor window size, saved with the host project.
    #[persist = "editor-state"]
    editor_state: Arc<EguiState>,
}

impl Default for SemlaParams {
    fn default() -> Self {
        SemlaParams {
            cutoff: cutoff_param(DEFAULT_CUTOFF),
            cutoff_fine: fine_param(0.0),
            resonance: resonance_param("Resonance", 0.0),
            mode: mode_param(0.0),
            bp: switch_param("BP", false),
            low_cut: low_cut_param(low_cut::OPEN as f32),
            tone: tone_param(tone::OPEN as f32),
            slope: EnumParam::new("Slope", SlopeParam::Db12),
            tone_model: EnumParam::new("Tone Model", ToneModelParam::Clean),
            tone_res: resonance_param("Tone Res", 0.0),
            bass_comp: percent_param("Bass Comp", 0.0),
            model: EnumParam::new("Model", ModelParam::Ota),
            drive: decibel_param("Drive", 0.0, 0.0, engine::MAX_DRIVE_DB as f32),
            character: character_param(DEFAULT_CHARACTER),
            asymmetry: percent_param("Asymmetry", 0.0),
            output: decibel_param(
                "Output",
                0.0,
                engine::MIN_OUTPUT_DB as f32,
                engine::MAX_OUTPUT_DB as f32,
            ),
            mix: percent_param("Mix", 1.0),
            noise: percent_param("Noise", 0.0),
            noise_mode: EnumParam::new("Noise Mode", NoiseModeParam::Follow),
            oversampling: EnumParam::new("Oversampling", OversamplingParam::X2).non_automatable(),
            env_attack: time_param("Attack", DEFAULT_ATTACK, 0.0005),
            env_hold: hold_param(0.0),
            env_decay: time_param("Decay", DEFAULT_DECAY, 0.001),
            env_sustain: percent_param("Sustain", DEFAULT_SUSTAIN),
            env_release: time_param("Release", DEFAULT_RELEASE, 0.001),
            env_amount: amount_param(0.0),
            env_velocity: percent_param("Velocity", 0.0),
            keytrack: percent_param("Keytrack", 0.0),
            note_priority: EnumParam::new("Note Priority", PriorityParam::Last),
            glide: glide_param(0.0),
            glide_mode: EnumParam::new("Glide Mode", GlideModeParam::Always),
            env_trigger: EnumParam::new("Trigger", TriggerParam::Note),
            env_threshold: decibel_param("Threshold", DEFAULT_THRESHOLD, -60.0, 0.0),
            env_legato: switch_param("Env Legato", false),
            vintage: percent_param("Vintage", 0.0),
            seq_on: switch_param("Seq On", false),
            seq_rate: EnumParam::new("Seq Rate", RateParam::Sixteenth),
            seq_length: length_param(sequencer::STEPS as i32),
            seq_swing: swing_param(0.5),
            seq_gate_length: gate_length_param(0.5),
            seq_cutoff_depth: percent_param("Seq Cutoff Depth", 1.0),
            seq_mode_depth: percent_param("Seq Mode Depth", 1.0),
            seq_smooth: percent_param("Seq Smooth", 0.0),
            // (A saved project's replaces it.)
            state: state::Saved::new_unit(),
            editor_state: EguiState::from_size(editor::WIDTH, editor::HEIGHT),
        }
    }
}

/// The Cutoff parameter, starting at `hz`.
fn cutoff_param(hz: f32) -> FloatParam {
    let from_text = formatters::s2v_f32_hz_then_khz();
    FloatParam::new(
        "Cutoff",
        hz,
        FloatRange::Skewed {
            min: MIN_CUTOFF,
            max: MAX_CUTOFF,
            factor: FloatRange::skew_factor(-2.0),
        },
    )
    .with_value_to_string(formatters::v2s_f32_hz_then_khz(1))
    .with_string_to_value(text::guarded(move |text| from_text(text)))
}

/// The Cutoff Fine parameter, starting at `cents`: +25 cent, -2.5 cent, 0 cent.
fn fine_param(cents: f32) -> FloatParam {
    let max = engine::MAX_FINE_CENTS as f32;
    FloatParam::new("Cutoff Fine", cents, FloatRange::Linear { min: -max, max })
        .with_step_size(0.1)
        .with_unit(CENT)
        .with_value_to_string(Arc::new(|cents| {
            let tenths = (cents * 10.0).round() as i32;
            match (tenths, tenths % 10) {
                (0, _) => "0".to_owned(),
                (_, 0) => format!("{:+}", tenths / 10),
                _ => format!("{:+.1}", tenths as f32 / 10.0),
            }
        }))
        .with_string_to_value(text::cents())
}

/// Cutoff Fine's unit.
pub(crate) const CENT: &str = " cent";

/// The Low Cut parameter, starting at `hz`: 20 Hz–1 kHz. The parameter's value is log₁₀ of it (as Tone's).
fn low_cut_param(hz: f32) -> FloatParam {
    let hz_then_khz = formatters::v2s_f32_hz_then_khz(1);
    let from_text = formatters::s2v_f32_hz_then_khz();
    FloatParam::new(
        "Low Cut",
        hz.log10(),
        FloatRange::Linear {
            min: (low_cut::OPEN as f32).log10(),
            max: (low_cut::MAX_LOW_CUT as f32).log10(),
        },
    )
    .with_value_to_string(Arc::new(move |value| {
        let hz = low_cut_hz(value) as f32;
        // (Just over the bottom it is a filter already: not "20.0 Hz".)
        if hz > low_cut::OPEN as f32 && hz < 20.05 {
            format!("{:.2} Hz", hz.max(20.01))
        } else {
            hz_then_khz(hz)
        }
    }))
    .with_string_to_value(text::guarded(move |text| {
        from_text(text).map(|hz| hz.max(1.0).log10())
    }))
}

/// Low Cut in Hz from the parameter's value: the bottom of its range is exactly [`low_cut::OPEN`].
fn low_cut_hz(value: f32) -> f64 {
    if value <= (low_cut::OPEN as f32).log10() + 1e-5 {
        low_cut::OPEN
    } else {
        10f64.powf(value as f64).min(low_cut::MAX_LOW_CUT)
    }
}

/// The Tone parameter, starting at `hz`: 200 Hz–20 kHz. The parameter's value is log₁₀ of it (as
/// [`time_param`]'s).
fn tone_param(hz: f32) -> FloatParam {
    let hz_then_khz = formatters::v2s_f32_hz_then_khz(1);
    let from_text = formatters::s2v_f32_hz_then_khz();
    FloatParam::new(
        "Tone",
        hz.log10(),
        FloatRange::Linear {
            min: (tone::MIN_TONE as f32).log10(),
            max: (tone::OPEN as f32).log10(),
        },
    )
    .with_value_to_string(Arc::new(move |value| {
        let hz = tone_hz(value) as f32;
        // (Just under the top it is a filter still: not "20.0 kHz".)
        if hz < tone::OPEN as f32 && hz >= 19_950.0 {
            format!("{:.2} kHz", (hz / 1000.0).min(19.99))
        } else {
            hz_then_khz(hz)
        }
    }))
    .with_string_to_value(text::guarded(move |text| {
        from_text(text).map(|hz| hz.max(1.0).log10())
    }))
}

/// Tone in Hz from the parameter's value: the top of its range is exactly [`tone::OPEN`], whatever the
/// logarithm rounds to.
fn tone_hz(value: f32) -> f64 {
    if value >= (tone::OPEN as f32).log10() - 1e-5 {
        tone::OPEN
    } else {
        10f64.powf(value as f64).max(tone::MIN_TONE)
    }
}

/// A resonance, 0–1 (Resonance, Tone Res), starting at `value`.
fn resonance_param(name: &str, value: f32) -> FloatParam {
    FloatParam::new(name, value, FloatRange::Linear { min: 0.0, max: 1.0 })
        .with_step_size(0.01)
        .with_value_to_string(formatters::v2s_f32_rounded(2))
        .with_string_to_value(text::number(""))
}

/// The Mode parameter, starting at `value`: 0 LP, 0.5 Notch, 1 HP (shown so at those points).
fn mode_param(value: f32) -> FloatParam {
    FloatParam::new("Mode", value, FloatRange::Linear { min: 0.0, max: 1.0 })
        .with_value_to_string(Arc::new(|value| match value {
            v if v <= 0.0 => "LP".to_owned(),
            0.5 => "Notch".to_owned(),
            v if v >= 1.0 => "HP".to_owned(),
            v => format!("{v:.2}"),
        }))
        .with_string_to_value(text::guarded(|text| {
            match text.trim().to_lowercase().as_str() {
                "lp" => Some(0.0),
                "notch" => Some(0.5),
                "hp" => Some(1.0),
                other => other.parse().ok(),
            }
        }))
}

/// Character's range and where new instances start (chosen by listening: 1.5–2.6 sounded best).
pub const MIN_CHARACTER: f32 = 1.0;
pub const MAX_CHARACTER: f32 = 3.0;
pub const DEFAULT_CHARACTER: f32 = engine::DEFAULT_CHARACTER as f32;

/// The Character parameter, starting at `value`: 1–3, logarithmic on the knob.
fn character_param(value: f32) -> FloatParam {
    // nih-plug has no logarithmic range; its skew, normalized = ((v − min) / (max − min))^factor,
    // with this factor (fitted) is a logarithmic scale (normalized = log₃ v) to within 3 % of the
    // knob's travel. The knob's middle is 1.77 (√3 = 1.73 exactly).
    let factor = 0.725;
    FloatParam::new(
        "Character",
        value,
        FloatRange::Skewed {
            min: MIN_CHARACTER,
            max: MAX_CHARACTER,
            factor,
        },
    )
    .with_value_to_string(formatters::v2s_f32_rounded(2))
    .with_string_to_value(text::number(""))
}

/// A level in dB from `min` to `max`, starting at `db`, in steps of 0.1 dB.
fn decibel_param(name: &str, db: f32, min: f32, max: f32) -> FloatParam {
    FloatParam::new(name, db, FloatRange::Linear { min, max })
        .with_step_size(0.1)
        .with_unit(" dB")
        .with_value_to_string(formatters::v2s_f32_rounded(1))
        .with_string_to_value(text::number(" dB"))
}

/// Where the envelope starts in new instances, and in projects from before it (where Env Amount 0
/// keeps it out of the sound).
pub const DEFAULT_ATTACK: f32 = 0.001;
pub const DEFAULT_DECAY: f32 = 0.3;
pub const DEFAULT_SUSTAIN: f32 = 0.2;
pub const DEFAULT_RELEASE: f32 = 0.3;
pub const DEFAULT_THRESHOLD: f32 = -24.0;
const MAX_TIME: f32 = 10.0;

/// A time as text: 0.5 ms, 300 ms, 1.20 s.
fn time_text(seconds: f32) -> String {
    let ms = seconds * 1000.0;
    if ms <= 0.0 {
        "0 ms".to_owned()
    } else if ms < 9.95 {
        format!("{ms:.1} ms")
    } else if ms < 999.5 {
        format!("{ms:.0} ms")
    } else {
        format!("{seconds:.2} s")
    }
}

/// A time typed in, in seconds: "300 ms", "1.2 s", "300" (ms).
fn parse_time(text: &str) -> Option<f32> {
    let text = text.trim().to_lowercase().replace(',', ".");
    let (number, unit) = if let Some(number) = text.strip_suffix("ms") {
        (number, 0.001)
    } else if let Some(number) = text.strip_suffix('s') {
        (number, 1.0)
    } else {
        (text.as_str(), 0.001)
    };
    number.trim().parse().ok().map(|x: f32| x * unit)
}

/// A time from `min` seconds to 10 s, starting at `seconds`. The parameter's value is log₁₀ of it:
/// nih-plug has no logarithmic range, and this is one, exactly.
fn time_param(name: &str, seconds: f32, min: f32) -> FloatParam {
    FloatParam::new(
        name,
        seconds.log10(),
        FloatRange::Linear {
            min: min.log10(),
            max: MAX_TIME.log10(),
        },
    )
    .with_value_to_string(Arc::new(|value| time_text(10f32.powf(value))))
    .with_string_to_value(text::guarded(move |text| {
        parse_time(text).map(|t| t.max(min).log10())
    }))
}

/// Hold, 0–2 s, starting at `seconds`: it has to reach 0, which a logarithm doesn't, so the time is
/// 2 s times the fourth power of the knob's position (the middle is 125 ms).
fn hold_param(seconds: f32) -> FloatParam {
    FloatParam::new(
        "Hold",
        seconds,
        FloatRange::Skewed {
            min: 0.0,
            max: 2.0,
            factor: FloatRange::skew_factor(-2.0),
        },
    )
    .with_value_to_string(Arc::new(time_text))
    .with_string_to_value(text::guarded(parse_time))
}

/// Glide, 0–1 s, starting at `seconds`: on Hold's scale (the middle is 62.5 ms).
fn glide_param(seconds: f32) -> FloatParam {
    FloatParam::new(
        "Glide",
        seconds,
        FloatRange::Skewed {
            min: 0.0,
            max: 1.0,
            factor: FloatRange::skew_factor(-2.0),
        },
    )
    .with_value_to_string(Arc::new(|seconds| {
        // (The end of the range is 1000 ms, not 1.00 s.)
        if seconds < 0.9995 {
            time_text(seconds)
        } else {
            "1000 ms".to_owned()
        }
    }))
    .with_string_to_value(text::guarded(parse_time))
}

/// Env Amount, −8 to +8 octaves.
fn amount_param(octaves: f32) -> FloatParam {
    FloatParam::new(
        "Env Amount",
        octaves,
        FloatRange::Linear {
            min: -8.0,
            max: 8.0,
        },
    )
    .with_step_size(0.01)
    .with_unit(" oct")
    .with_value_to_string(formatters::v2s_f32_rounded(2))
    .with_string_to_value(text::number(" oct"))
}

/// A percentage typed in: "50 %" and "50" are 0.5.
fn percentage() -> text::Read<f32> {
    let from_text = formatters::s2v_f32_percentage();
    text::guarded(move |text| from_text(text))
}

/// A part of the whole, 0–1, shown as 0–100 %, starting at `value`.
fn percent_param(name: &str, value: f32) -> FloatParam {
    FloatParam::new(name, value, FloatRange::Linear { min: 0.0, max: 1.0 })
        .with_unit(" %")
        .with_value_to_string(formatters::v2s_f32_percentage(0))
        .with_string_to_value(percentage())
}

/// The sequencer's Length, 1–16 steps.
fn length_param(steps: i32) -> IntParam {
    IntParam::new(
        "Seq Length",
        steps,
        IntRange::Linear {
            min: 1,
            max: sequencer::STEPS as i32,
        },
    )
    .with_string_to_value(text::whole_number())
}

/// A switch, on or off.
fn switch_param(name: &str, on: bool) -> BoolParam {
    BoolParam::new(name, on).with_string_to_value(text::switch())
}

/// The sequencer's Swing, 50–75 %.
fn swing_param(swing: f32) -> FloatParam {
    FloatParam::new(
        "Seq Swing",
        swing,
        FloatRange::Linear {
            min: sequencer::MIN_SWING as f32,
            max: sequencer::MAX_SWING as f32,
        },
    )
    .with_unit(" %")
    .with_value_to_string(formatters::v2s_f32_percentage(1))
    .with_string_to_value(percentage())
}

/// The sequencer's Gate Length, 10–100 % of a step.
fn gate_length_param(part: f32) -> FloatParam {
    FloatParam::new(
        "Seq Gate Length",
        part,
        FloatRange::Linear {
            min: sequencer::MIN_GATE as f32,
            max: 1.0,
        },
    )
    .with_unit(" %")
    .with_value_to_string(formatters::v2s_f32_percentage(0))
    .with_string_to_value(percentage())
}

#[cfg(test)]
impl SemlaParams {
    /// Parameters at these values (for the manual's picture).
    pub(crate) fn at(cutoff: f32, resonance: f32, drive: f32) -> SemlaParams {
        SemlaParams {
            cutoff: cutoff_param(cutoff),
            resonance: resonance_param("Resonance", resonance),
            drive: decibel_param("Drive", drive, 0.0, engine::MAX_DRIVE_DB as f32),
            ..SemlaParams::default()
        }
    }
}

impl SemlaParams {
    /// The engine's settings from the parameters as they are.
    fn settings(&self) -> Settings {
        Settings {
            cutoff: self.cutoff.value() as f64,
            cutoff_fine: self.cutoff_fine.value() as f64,
            resonance: self.resonance.value() as f64,
            mode: self.mode.value() as f64,
            bp: self.bp.value(),
            model: self.model.value().model(),
            drive_db: self.drive.value() as f64,
            output_db: self.output.value() as f64,
            character: self.character.value() as f64,
            asymmetry: self.asymmetry.value() as f64,
            mix: self.mix.value() as f64,
            noise: self.noise.value() as f64,
            noise_mode: self.noise_mode.value().mode(),
            envelope: self.envelope_settings(),
            vintage: self.vintage.value() as f64,
            seed: self.state.seed(),
            sequencer: self.sequencer_settings(),
            low_cut: low_cut_hz(self.low_cut.value()),
            tone: tone_hz(self.tone.value()),
            slope: self.slope.value().slope(),
            tone_model: self.tone_model.value().model(),
            tone_res: self.tone_res.value() as f64,
            bass_comp: self.bass_comp.value() as f64,
        }
    }
}

impl SemlaParams {
    fn envelope_settings(&self) -> envelope::Settings {
        let seconds = |param: &FloatParam| 10f64.powf(param.value() as f64);
        envelope::Settings {
            attack: seconds(&self.env_attack),
            hold: self.env_hold.value() as f64,
            decay: seconds(&self.env_decay),
            sustain: self.env_sustain.value() as f64,
            release: seconds(&self.env_release),
            amount: self.env_amount.value() as f64,
            velocity: self.env_velocity.value() as f64,
            keytrack: self.keytrack.value() as f64,
            priority: self.note_priority.value().priority(),
            glide: self.glide.value() as f64,
            glide_mode: self.glide_mode.value().mode(),
            trigger: self.env_trigger.value().trigger(),
            threshold_db: self.env_threshold.value() as f64,
            legato: self.env_legato.value(),
            keytrack_note_only: self.state.keytrack_note_only(),
        }
    }

    fn sequencer_settings(&self) -> sequencer::Settings {
        sequencer::Settings {
            on: self.seq_on.value(),
            rate: self.seq_rate.value().rate(),
            length: self.seq_length.value() as usize,
            swing: self.seq_swing.value() as f64,
            gate: self.seq_gate_length.value() as f64,
            cutoff_depth: self.seq_cutoff_depth.value() as f64,
            mode_depth: self.seq_mode_depth.value() as f64,
            smooth: self.seq_smooth.value() as f64,
            pattern: self.state.pattern().get(),
        }
    }
}

/// The dry signal for the scope, delayed as much as the oversampling delays the output, so the
/// two traces line up.
struct DryDelay {
    buffer: [f32; 128],
    at: usize,
}

impl DryDelay {
    #[inline]
    fn process(&mut self, x: f32, delay: usize) -> f32 {
        self.buffer[self.at] = x;
        let out = self.buffer[(self.at + self.buffer.len() - delay.min(127)) % self.buffer.len()];
        self.at = (self.at + 1) % self.buffer.len();
        out
    }
}

pub struct Semla {
    params: Arc<SemlaParams>,
    engine: Engine,
    /// The dry and the filtered signal, for the window.
    scope: Arc<Scope>,
    dry: DryDelay,
    /// The envelope, for the window.
    live: Arc<Live>,
    /// The host's transport was running in the last block.
    playing: bool,
}

impl Default for Semla {
    fn default() -> Self {
        let params = Arc::new(SemlaParams::default());
        let engine = Engine::new(
            48_000.0,
            params.oversampling.value().factor(),
            params.settings(),
        );
        Semla {
            params,
            engine,
            scope: Arc::new(Scope::default()),
            dry: DryDelay {
                buffer: [0.0; 128],
                at: 0,
            },
            live: Arc::new(Live::default()),
            playing: false,
        }
    }
}

impl Semla {
    /// A note or controller from the host, before the sample it is for.
    fn note_event(&mut self, event: NoteEvent<()>) {
        match event {
            NoteEvent::NoteOn {
                channel,
                note,
                velocity,
                ..
            } => self.engine.note_on(channel, note, velocity as f64),
            // (CLAP's "every key", −1, arrives as 255.)
            NoteEvent::NoteOff { note: 255, .. } | NoteEvent::Choke { note: 255, .. } => {
                self.engine.all_notes_off()
            }
            NoteEvent::NoteOff { channel, note, .. } | NoteEvent::Choke { channel, note, .. } => {
                self.engine.note_off(channel, note)
            }
            // All Sound Off and All Notes Off.
            NoteEvent::MidiCC { cc: 120 | 123, .. } => self.engine.all_notes_off(),
            _ => {}
        }
    }
}

impl Plugin for Semla {
    const NAME: &'static str = "Semla";
    const VENDOR: &'static str = "Janne";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = KIND.audio_io_layouts();
    const MIDI_INPUT: MidiConfig = KIND.midi_input();
    const MIDI_OUTPUT: MidiConfig = KIND.midi_output();
    const SAMPLE_ACCURATE_AUTOMATION: bool = true;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        editor::create(
            self.params.clone(),
            self.scope.clone(),
            self.live.clone(),
            self.params.editor_state.clone(),
        )
    }

    /// A project saved by an older version: its parameters brought up to date before they are
    /// loaded (see [`state::migrate_plugin_state`]).
    fn filter_state(state: &mut PluginState) {
        state::migrate_plugin_state(state);
    }

    fn initialize(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        context: &mut impl InitContext<Self>,
    ) -> bool {
        let sample_rate = buffer_config.sample_rate;
        // (Allocates: the oversampling filters. Here, not in `process`.)
        self.engine = Engine::new(
            sample_rate as f64,
            self.params.oversampling.value().factor(),
            self.params.settings(),
        );
        context.set_latency_samples(self.engine.latency());
        self.scope.set_sample_rate(sample_rate);
        true
    }

    fn reset(&mut self) {
        self.engine.set(self.params.settings());
        self.engine.reset();
        self.live.publish(&self.engine);
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let latency = self.engine.latency();
        let factor = self.params.oversampling.value().factor();
        if factor != self.engine.chosen_factor() {
            self.engine.set_factor(factor);
        }
        // The parameters once per block (sample-accurate automation splits the blocks where they
        // change); the engine glides the cutoff and the levels and fades a new type or model.
        self.engine.set(self.params.settings());
        // The oversampling, or a change of model at 1× (OTA runs at 2× at least), may have changed
        // the filter's rate, and so the delay.
        if self.engine.latency() != latency {
            context.set_latency_samples(self.engine.latency());
        }
        let latency = self.engine.latency() as usize;
        // The sequencer goes by the song position at the block's start (of every part of it, where
        // automation splits it: nih-plug counts the position on).
        let host = context.transport();
        let playing = host.playing;
        let place = host.pos_beats().zip(host.tempo).filter(|_| playing);
        let loop_range = host.loop_range_beats();
        self.engine.transport(place.map(|(beats, tempo)| Transport {
            beats,
            tempo,
            loop_range,
        }));
        // The transport stopped: nothing held stays held (a note's end may never come).
        if self.playing && !playing {
            self.engine.all_notes_off();
        }
        self.playing = playing;
        // The notes, each before the very sample it is for.
        let mut next_event = context.next_event();
        for (i, mut frame) in buffer.iter_samples().enumerate() {
            while let Some(event) = next_event {
                if event.timing() as usize > i {
                    break;
                }
                self.note_event(event);
                next_event = context.next_event();
            }
            let channels = frame.len();
            if channels == 0 {
                continue;
            }
            let left = *frame.get_mut(0).unwrap();
            let right = if channels > 1 {
                *frame.get_mut(1).unwrap()
            } else {
                left
            };
            let (out_left, out_right) = self.engine.process(left as f64, right as f64);
            *frame.get_mut(0).unwrap() = out_left as f32;
            if channels > 1 {
                *frame.get_mut(1).unwrap() = out_right as f32;
            }
            // The scope: the mean of the channels, before (delayed as the output is) and after.
            let dry = self.dry.process(0.5 * (left + right), latency);
            self.scope.push(dry, (0.5 * (out_left + out_right)) as f32);
        }
        // (Any past the block's end: none, from a host that keeps to the rules.)
        while let Some(event) = next_event {
            self.note_event(event);
            next_event = context.next_event();
        }
        self.live.publish(&self.engine);
        // Free noise sounds with no input, an envelope must reach its end, and the sequencer must be
        // there when its steps start: the host must not stop processing on a silent track.
        if self.params.noise_mode.value() == NoiseModeParam::Free
            || self.engine.modulator().envelope().stage() != envelope::Stage::Idle
            || self.engine.sequencer().is_running()
            || !self.engine.sequencer().is_idle()
        {
            ProcessStatus::KeepAlive
        } else {
            ProcessStatus::Normal
        }
    }
}

impl ClapPlugin for Semla {
    const CLAP_ID: &'static str = "se.janne.semla";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("A 12 dB state-variable filter after the SEM synthesizer's");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = KIND.clap_features();
}

nih_export_clap!(Semla);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cutoff_goes_from_20_hz_to_20_khz_and_starts_at_1_khz() {
        let params = SemlaParams::default();
        let cutoff = &params.cutoff;
        assert_eq!(cutoff.default_plain_value(), 1000.0);
        assert_eq!(cutoff.preview_plain(0.0), 20.0);
        assert_eq!(cutoff.preview_plain(1.0), 20_000.0);
        assert_eq!(params.mode.value(), 0.0);
        assert!(!params.bp.value());
        let mode = &params.mode;
        let shown: Vec<String> = [0.0, 0.25, 0.5, 1.0]
            .iter()
            .map(|&v| mode.normalized_value_to_string(v, false))
            .collect();
        assert_eq!(shown, ["LP", "0.25", "Notch", "HP"]);
        assert_eq!(mode.string_to_normalized_value("Notch"), Some(0.5));
    }

    #[test]
    fn new_instances_start_in_ota_at_2x_with_drive_and_output_at_0_db() {
        let params = SemlaParams::default();
        assert_eq!(params.model.value(), ModelParam::Ota);
        assert_eq!(params.oversampling.value(), OversamplingParam::X2);
        assert_eq!(params.drive.value(), 0.0);
        assert_eq!(params.output.value(), 0.0);
        assert_eq!(params.drive.preview_plain(1.0), 24.0);
        assert_eq!(params.output.preview_plain(0.0), -12.0);
        assert_eq!(params.output.preview_plain(1.0), 12.0);
        let character = &params.character;
        assert_eq!(character.value(), 2.0);
        assert_eq!(character.default_plain_value(), 2.0);
        assert_eq!(character.preview_plain(0.0), 1.0);
        assert_eq!(character.preview_plain(1.0), 3.0);
        // Logarithmic: at x of the knob's travel, 3^x, to within 3 % of the travel.
        for i in 0..=100 {
            let x = i as f32 / 100.0;
            let knob = character.preview_normalized(3f32.powf(x));
            assert!((knob - x).abs() < 0.03, "{x}: {knob}");
        }
        assert!(!character.flags().contains(ParamFlags::NON_AUTOMATABLE));
        assert!(params
            .oversampling
            .flags()
            .contains(ParamFlags::NON_AUTOMATABLE));
    }

    /// Cutoff Fine: ±100 cents, 0 exactly in the middle and in new instances, and automatable.
    #[test]
    fn cutoff_fines_parameter() {
        let params = SemlaParams::default();
        let fine = &params.cutoff_fine;
        assert_eq!(params.settings().cutoff_fine.to_bits(), 0.0_f64.to_bits());
        assert_eq!(fine.default_plain_value(), 0.0);
        assert_eq!(fine.preview_plain(0.0), -100.0);
        assert_eq!(fine.preview_plain(0.5), 0.0);
        assert_eq!(fine.preview_plain(1.0), 100.0);
        assert!(!fine.flags().contains(ParamFlags::NON_AUTOMATABLE));
        // The host's name is English; the id is saved in projects.
        let map = params.param_map();
        let (_, param, _) = map.iter().find(|(id, ..)| id == "cutoff_fine").unwrap();
        // SAFETY: a parameter of `params`.
        assert_eq!(unsafe { param.name() }, "Cutoff Fine");
    }

    /// Low Cut: out of the way in new instances, 20 Hz exactly at the bottom, exactly logarithmic, and its
    /// texts read back.
    #[test]
    fn low_cuts_parameter() {
        let params = SemlaParams::default();
        let low_cut = &params.low_cut;
        assert_eq!(params.settings().low_cut, low_cut::OPEN);
        assert_eq!(low_cut_hz(low_cut.preview_plain(0.0)), low_cut::OPEN);
        assert_eq!(low_cut_hz(low_cut.preview_plain(1.0)), low_cut::MAX_LOW_CUT);
        for i in 0..=100 {
            let x = i as f32 / 100.0;
            let hz = low_cut_hz(low_cut.preview_plain(x));
            let want = 20.0 * 50f64.powf(x as f64);
            assert!((hz / want - 1.0).abs() < 1e-5, "{x}: {hz} {want}");
            let text = low_cut.normalized_value_to_string(x, true);
            let back = low_cut.string_to_normalized_value(&text).unwrap();
            assert!((back - x).abs() < 0.002, "{x}: {text} {back}");
        }
        let shown = |hz: f32| {
            low_cut_param(hz)
                .normalized_value_to_string(low_cut.preview_normalized(hz.log10()), true)
        };
        assert_eq!(shown(20.0), "20.0 Hz");
        // A hair over it there is a filter: it doesn't say 20.0.
        assert_eq!(shown(20.002), "20.01 Hz");
        assert_eq!(shown(1000.0), "1.0 kHz");
        assert!(!low_cut.flags().contains(ParamFlags::NON_AUTOMATABLE));
    }

    /// Tone: out of the way in new instances, 20 kHz exactly at the top, exactly logarithmic, and its
    /// texts read back.
    #[test]
    fn tones_parameters() {
        let params = SemlaParams::default();
        let tone = &params.tone;
        assert_eq!(params.settings().tone, tone::OPEN);
        assert_eq!(params.settings().slope, Slope::Db12);
        assert_eq!(tone_hz(tone.preview_plain(1.0)), tone::OPEN);
        assert_eq!(tone_hz(tone.preview_plain(0.0)), tone::MIN_TONE);
        for i in 0..=100 {
            let x = i as f32 / 100.0;
            let (hz, want) = (
                tone_hz(tone.preview_plain(x)),
                200.0 * 100f64.powf(x as f64),
            );
            assert!((hz / want - 1.0).abs() < 1e-5, "{x}: {hz} {want}");
            let text = tone.normalized_value_to_string(x, true);
            let back = tone.string_to_normalized_value(&text).unwrap();
            assert!((back - x).abs() < 0.012, "{x}: {text} {back}");
        }
        let shown = |hz: f32| {
            tone_param(hz).normalized_value_to_string(tone.preview_normalized(hz.log10()), true)
        };
        assert_eq!(shown(20_000.0), "20.0 kHz");
        // A hair under it there is a filter: it doesn't say 20.0.
        assert_eq!(shown(19_998.0), "19.99 kHz");
        assert_eq!(shown(4500.0), "4.5 kHz");
        assert_eq!(
            SlopeParam::ALL.map(|s| s.slope()),
            [Slope::Db12, Slope::Db24]
        );
        for flags in [tone.flags(), params.slope.flags()] {
            assert!(!flags.contains(ParamFlags::NON_AUTOMATABLE));
        }
    }

    #[test]
    fn new_instances_are_all_wet_with_no_noise() {
        let params = SemlaParams::default();
        assert_eq!(params.mix.value(), 1.0);
        assert_eq!(params.noise.value(), 0.0);
        assert_eq!(params.noise_mode.value(), NoiseModeParam::Follow);
        assert_eq!(params.settings().mix, 1.0);
        for param in [&params.mix, &params.noise] {
            assert_eq!(param.normalized_value_to_string(0.5, true), "50 %");
            assert_eq!(param.string_to_normalized_value("25 %"), Some(0.25));
            assert!(!param.flags().contains(ParamFlags::NON_AUTOMATABLE));
        }
        assert_eq!(
            NoiseModeParam::ALL.map(|m| m.mode()),
            [NoiseMode::Follow, NoiseMode::Free]
        );
    }

    /// The envelope's knobs: out of the sound in new instances, the times exactly logarithmic, and
    /// their texts read back as the same time.
    #[test]
    fn the_envelopes_parameters() {
        let params = SemlaParams::default();
        let envelope = params.settings().envelope;
        let default = envelope::Settings::default();
        assert_eq!((envelope.amount, envelope.keytrack), (0.0, 0.0));
        assert!(!envelope.keytrack_note_only);
        for (got, want) in [
            (envelope.attack, default.attack),
            (envelope.decay, default.decay),
            (envelope.sustain, default.sustain),
            (envelope.release, default.release),
        ] {
            assert!((got / want - 1.0).abs() < 1e-6, "{got} {want}");
        }
        let same = envelope::Settings {
            attack: default.attack,
            decay: default.decay,
            sustain: default.sustain,
            release: default.release,
            ..envelope
        };
        assert_eq!(same, default);
        for (param, min) in [
            (&params.env_attack, 0.0005_f32),
            (&params.env_decay, 0.001),
            (&params.env_release, 0.001),
        ] {
            for i in 0..=10 {
                let x = i as f32 / 10.0;
                let seconds = 10f32.powf(param.preview_plain(x));
                let want = min * (10.0 / min).powf(x);
                assert!((seconds / want - 1.0).abs() < 1e-5, "{x}: {seconds} {want}");
                let text = param.normalized_value_to_string(x, true);
                let back = param.string_to_normalized_value(&text).unwrap();
                assert!((back - x).abs() < 0.01, "{x}: {text} {back}");
            }
        }
        let shown = |param: &FloatParam, x| param.normalized_value_to_string(x, true);
        assert_eq!(shown(&params.env_attack, 0.0), "0.5 ms");
        assert_eq!(shown(&params.env_attack, 1.0), "10.00 s");
        assert_eq!(shown(&params.env_hold, 0.0), "0 ms");
        assert_eq!(shown(&params.env_hold, 0.5), "125 ms");
        assert_eq!(shown(&params.env_hold, 1.0), "2.00 s");
        assert_eq!(params.env_amount.preview_plain(0.0), -8.0);
        assert_eq!(params.env_amount.preview_plain(1.0), 8.0);
        assert_eq!(
            TriggerParam::ALL.map(|t| t.trigger()),
            [Trigger::Note, Trigger::Audio, Trigger::Seq]
        );
    }

    /// Note Priority and Glide: the latest note and no glide in new instances; Glide reaches 0 and
    /// 1000 ms, and its texts read back.
    #[test]
    fn the_keytracks_parameters() {
        let params = SemlaParams::default();
        let envelope = params.settings().envelope;
        assert_eq!((envelope.priority, envelope.glide), (Priority::Last, 0.0));
        assert_eq!(
            PriorityParam::ALL.map(|p| p.priority()),
            [Priority::Last, Priority::Low, Priority::High]
        );
        assert_eq!(envelope.glide_mode, GlideMode::Always);
        assert_eq!(
            GlideModeParam::ALL.map(|m| m.mode()),
            [GlideMode::Always, GlideMode::Legato]
        );
        // The two legatos tell themselves apart by name; the envelope's keeps its id.
        let names: Vec<_> = params
            .param_map()
            .into_iter()
            .filter(|(id, ..)| id == "env_legato" || id == "glide_mode")
            .map(|(id, param, _)| (id, unsafe { param.name() }.to_owned()))
            .collect();
        assert!(names.contains(&("env_legato".into(), "Env Legato".into())));
        assert!(names.contains(&("glide_mode".into(), "Glide Mode".into())));
        let shown = [0.0, 0.5, 1.0].map(|x| params.glide.normalized_value_to_string(x, true));
        assert_eq!(shown, ["0 ms", "62 ms", "1000 ms"]);
        for i in 0..=10 {
            let x = i as f32 / 10.0;
            let text = params.glide.normalized_value_to_string(x, true);
            let back = params.glide.string_to_normalized_value(&text).unwrap();
            assert!((back - x).abs() < 0.03, "{x}: {text} {back}");
        }
    }

    #[test]
    fn vintage_is_off_and_every_new_instance_is_its_own_unit() {
        let params = SemlaParams::default();
        assert_eq!(params.vintage.value(), 0.0);
        assert!(!params.vintage.flags().contains(ParamFlags::NON_AUTOMATABLE));
        assert_eq!(params.settings().vintage, 0.0);
        assert_eq!(params.settings().seed, params.state.seed());
        // The seed is saved in the state, not as a parameter.
        assert!(params.param_map().iter().all(|(id, ..)| id != "seed"));
        let field: serde_json::Value =
            serde_json::from_str(&params.serialize_fields()["state"]).unwrap();
        assert_eq!(field["seed"], params.state.seed());
        // And loaded from it.
        let other = SemlaParams::default();
        other.deserialize_fields(&params.serialize_fields());
        assert_eq!(other.state.seed(), params.state.seed());
    }

    /// Keytrack follows the notes with every trigger in a new instance, also once it is saved and
    /// opened again; a project from before 0.10.1 has it with the trigger Note only, and keeps that.
    /// It is no parameter.
    #[test]
    fn old_projects_have_keytrack_with_notes_only() {
        let note_only = |params: &SemlaParams| params.settings().envelope.keytrack_note_only;
        let params = SemlaParams::default();
        assert!(!note_only(&params));
        assert!(params
            .param_map()
            .iter()
            .all(|(id, ..)| id != "keytrack_note_only"));
        let again = |params: &SemlaParams| {
            let other = SemlaParams::default();
            other.deserialize_fields(&params.serialize_fields());
            other
        };
        assert!(!note_only(&again(&params)));
        let old = [("state".to_owned(), r#"{"version":11,"seed":5}"#.to_owned())];
        params.deserialize_fields(&old.into());
        assert!(note_only(&params));
        assert!(note_only(&again(&params)));
        // And a new one's preset in its place.
        params.deserialize_fields(&SemlaParams::default().serialize_fields());
        assert!(!note_only(&params));
    }

    #[test]
    fn the_clean_models_least_damping_is_0_1_0s() {
        assert_eq!(engine::CLEAN_MIN_DAMPING, MIN_DAMPING as f64);
    }

    #[test]
    fn the_buttons_map_to_the_engines_settings() {
        assert_eq!(
            ModelParam::ALL.map(|m| m.model()),
            [Model::Clean, Model::Ota]
        );
        assert_eq!(
            OversamplingParam::ALL.map(|o| o.factor()),
            [Factor::X1, Factor::X2, Factor::X4]
        );
    }

    #[test]
    fn the_plugin_state_saves_its_version() {
        let params = SemlaParams::default();
        let saved = params.serialize_fields();
        let field: serde_json::Value = serde_json::from_str(&saved["state"]).unwrap();
        assert_eq!(field["version"], state::STATE_VERSION);
    }

    #[test]
    fn the_dry_signal_is_delayed_as_the_output() {
        let mut dry = DryDelay {
            buffer: [0.0; 128],
            at: 0,
        };
        let out: Vec<f32> = (0..200).map(|i| dry.process(i as f32, 69)).collect();
        assert_eq!(out[68], 0.0);
        assert_eq!(out[69], 0.0);
        assert_eq!(out[70], 1.0);
        assert_eq!(out[199], 130.0);
        let mut none = DryDelay {
            buffer: [0.0; 128],
            at: 0,
        };
        assert_eq!(none.process(5.0, 0), 5.0);
    }
}
