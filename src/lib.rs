//! Semla: a 12 dB/octave state-variable filter after the SEM synthesizer's, as a CLAP plugin
//! (stereo audio effect), with an oscilloscope in its window.
//!
//! - `filter`: the clean model, ported from `@audio/filter-oberheim`; `ota`: the OTA model.
//! - `oversampling`: 1×/2×/4× around the filter; `noise`: white noise into it; `engine`: the whole
//!   signal path (Drive, the noise, the filter, Mix, Output, the protection). None of them depend
//!   on nih-plug.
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
use std::sync::{Arc, RwLock};

pub mod analysis;
mod config;
mod editor;
pub mod engine;
pub mod filter;
mod help;
mod i18n;
mod kind;
mod knob;
mod meter;
pub mod noise;
pub mod ota;
pub mod oversampling;
#[cfg(test)]
mod preview;
pub mod response;
mod scope;
mod state;
mod theme;
mod widgets;

use engine::{Engine, Model, Settings};
use kind::KIND;
use noise::NoiseMode;
use oversampling::Factor;
use scope::Scope;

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

#[derive(Params)]
pub struct SemlaParams {
    /// The cutoff in Hz. Not smoothed by nih-plug: the engine glides it over 20 ms itself.
    #[id = "cutoff"]
    pub cutoff: FloatParam,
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
    #[id = "model"]
    pub model: EnumParam<ModelParam>,
    /// Gain into the filter, 0 to +24 dB, taken off again after it. Glides in the engine.
    #[id = "drive"]
    pub drive: FloatParam,
    /// The OTA model's linear range (`ota::HEADROOM`): 1–3 on a logarithmic scale, 2 for new
    /// instances. Only the OTA model. Projects of 0.2 keep theirs, held to 1–3 (`state`).
    #[id = "character"]
    pub character: FloatParam,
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

    /// The plugin's own state, saved with the host project (see [`state`]).
    #[persist = "state"]
    pub state: RwLock<state::State>,

    /// Editor window size, saved with the host project.
    #[persist = "editor-state"]
    editor_state: Arc<EguiState>,
}

impl Default for SemlaParams {
    fn default() -> Self {
        SemlaParams {
            cutoff: cutoff_param(DEFAULT_CUTOFF),
            resonance: resonance_param(0.0),
            mode: mode_param(0.0),
            bp: BoolParam::new("BP", false),
            model: EnumParam::new("Model", ModelParam::Ota),
            drive: decibel_param("Drive", 0.0, 0.0, engine::MAX_DRIVE_DB as f32),
            character: character_param(DEFAULT_CHARACTER),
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
            state: RwLock::new(state::State::default()),
            editor_state: EguiState::from_size(editor::WIDTH, editor::HEIGHT),
        }
    }
}

/// The Cutoff parameter, starting at `hz`.
fn cutoff_param(hz: f32) -> FloatParam {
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
    .with_string_to_value(formatters::s2v_f32_hz_then_khz())
}

/// The Resonance parameter, starting at `value`.
fn resonance_param(value: f32) -> FloatParam {
    FloatParam::new(
        "Resonance",
        value,
        FloatRange::Linear { min: 0.0, max: 1.0 },
    )
    .with_step_size(0.01)
    .with_value_to_string(formatters::v2s_f32_rounded(2))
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
        .with_string_to_value(Arc::new(|text| match text.trim().to_lowercase().as_str() {
            "lp" => Some(0.0),
            "notch" => Some(0.5),
            "hp" => Some(1.0),
            other => other.parse().ok(),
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
}

/// A level in dB from `min` to `max`, starting at `db`, in steps of 0.1 dB.
fn decibel_param(name: &str, db: f32, min: f32, max: f32) -> FloatParam {
    FloatParam::new(name, db, FloatRange::Linear { min, max })
        .with_step_size(0.1)
        .with_unit(" dB")
        .with_value_to_string(formatters::v2s_f32_rounded(1))
}

/// A part of the whole, 0–1, shown as 0–100 %, starting at `value`.
fn percent_param(name: &str, value: f32) -> FloatParam {
    FloatParam::new(name, value, FloatRange::Linear { min: 0.0, max: 1.0 })
        .with_unit(" %")
        .with_value_to_string(formatters::v2s_f32_percentage(0))
        .with_string_to_value(formatters::s2v_f32_percentage())
}

#[cfg(test)]
impl SemlaParams {
    /// Parameters at these values (for the manual's picture).
    pub(crate) fn at(cutoff: f32, resonance: f32, drive: f32) -> SemlaParams {
        SemlaParams {
            cutoff: cutoff_param(cutoff),
            resonance: resonance_param(resonance),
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
            resonance: self.resonance.value() as f64,
            mode: self.mode.value() as f64,
            bp: self.bp.value(),
            model: self.model.value().model(),
            drive_db: self.drive.value() as f64,
            output_db: self.output.value() as f64,
            character: self.character.value() as f64,
            mix: self.mix.value() as f64,
            noise: self.noise.value() as f64,
            noise_mode: self.noise_mode.value().mode(),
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
        for mut frame in buffer.iter_samples() {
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
        // Free noise sounds with no input: the host must not stop processing on a silent track.
        if self.params.noise_mode.value() == NoiseModeParam::Free {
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
