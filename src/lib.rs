//! Semla: a 12 dB/octave state-variable filter after the SEM synthesizer's, as a CLAP plugin
//! (stereo audio effect), with an oscilloscope in its window.
//!
//! - `filter`: the filter itself, without nih-plug (ported from `@audio/filter-oberheim`).
//! - `analysis`: measuring it (the tests, `cargo run --bin measure`).
//! - `scope`: audio from the audio thread to the window, lock-free; `meter`: the window's trigger,
//!   pitch and levels.
//! - `editor`: the window (panels, knobs, the type buttons, the scope), in [`theme`]'s colours.
//! - `state`: the plugin's own saved state, with a version and migrations.
//! - `config`: settings shared by every instance (language, help tips), in the system's
//!   settings folder.

use nih_plug::prelude::*;
use nih_plug_egui::EguiState;
use std::sync::{Arc, RwLock};

pub mod analysis;
mod config;
mod editor;
pub mod filter;
mod help;
mod i18n;
mod kind;
mod knob;
mod meter;
#[cfg(test)]
mod preview;
mod scope;
mod state;
mod theme;
mod widgets;

use filter::{FilterType, StereoFilter};
use kind::KIND;
use scope::Scope;

/// The cutoff's range in Hz (the package's), and where it starts.
pub const MIN_CUTOFF: f32 = 20.0;
pub const MAX_CUTOFF: f32 = 20_000.0;
const DEFAULT_CUTOFF: f32 = 1000.0;

/// The least damping the plugin lets the filter have: R = 1 − resonance stays at 0.02 or more,
/// so the Resonance knob's 1 is the filter's 0.98.
///
/// Why: the package allows resonance 1, R = 0, an undamped filter. Its linear part then has no
/// loss at all: for small signals the gain at the cutoff, 1/(2R), is infinite, and once excited
/// it rings on at the cutoff by itself, held up only by tanh on the states (the stability test
/// still hears it at −60 dB after 40 s of silence). R = 0.02 is a gain of 25 (+28 dB) at the
/// cutoff: a resonance that can be pushed hard and still dies out when the input stops.
pub const MIN_DAMPING: f32 = 0.02;

/// The type as a parameter, in the order of the buttons: LP, BP, HP, Notch.
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeParam {
    #[id = "lowpass"]
    #[name = "Low-pass"]
    Lowpass,
    #[id = "bandpass"]
    #[name = "Band-pass"]
    Bandpass,
    #[id = "highpass"]
    #[name = "High-pass"]
    Highpass,
    #[id = "notch"]
    #[name = "Notch"]
    Notch,
}

impl TypeParam {
    pub const ALL: [TypeParam; 4] = [
        TypeParam::Lowpass,
        TypeParam::Bandpass,
        TypeParam::Highpass,
        TypeParam::Notch,
    ];

    pub fn filter_type(self) -> FilterType {
        match self {
            TypeParam::Lowpass => FilterType::Lowpass,
            TypeParam::Bandpass => FilterType::Bandpass,
            TypeParam::Highpass => FilterType::Highpass,
            TypeParam::Notch => FilterType::Notch,
        }
    }
}

/// The resonance the filter gets for the Resonance knob's value: as it is, up to
/// 1 − [`MIN_DAMPING`].
pub fn filter_resonance(knob: f32) -> f64 {
    (knob as f64).clamp(0.0, 1.0 - MIN_DAMPING as f64)
}

#[derive(Params)]
pub struct SemlaParams {
    /// The cutoff in Hz. Not smoothed by nih-plug: the filter ramps it over 20 ms itself.
    #[id = "cutoff"]
    pub cutoff: FloatParam,
    /// 0–1, the package's resonance (R = 1 − resonance), held at 0.98 for the filter.
    #[id = "resonance"]
    pub resonance: FloatParam,
    #[id = "type"]
    pub filter_type: EnumParam<TypeParam>,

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
            filter_type: EnumParam::new("Type", TypeParam::Lowpass),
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

#[cfg(test)]
impl SemlaParams {
    /// Parameters at these values (for the manual's picture).
    pub(crate) fn at(cutoff: f32, resonance: f32) -> SemlaParams {
        SemlaParams {
            cutoff: cutoff_param(cutoff),
            resonance: resonance_param(resonance),
            ..SemlaParams::default()
        }
    }
}

pub struct Semla {
    params: Arc<SemlaParams>,
    filter: StereoFilter,
    /// The dry and the filtered signal, for the window.
    scope: Arc<Scope>,
}

impl Default for Semla {
    fn default() -> Self {
        Semla {
            params: Arc::new(SemlaParams::default()),
            filter: StereoFilter::new(48_000.0, DEFAULT_CUTOFF as f64),
            scope: Arc::new(Scope::default()),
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

    fn initialize(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl InitContext<Self>,
    ) -> bool {
        let sample_rate = buffer_config.sample_rate;
        self.filter = StereoFilter::new(sample_rate as f64, self.params.cutoff.value() as f64);
        self.scope.set_sample_rate(sample_rate);
        true
    }

    fn reset(&mut self) {
        self.filter.reset(self.params.cutoff.value() as f64);
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        // The parameters once per block (sample-accurate automation splits the blocks where they
        // change); the filter ramps the cutoff and fades a new type by itself.
        self.filter.set(
            self.params.cutoff.value() as f64,
            filter_resonance(self.params.resonance.value()),
            self.params.filter_type.value().filter_type(),
        );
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
            let (out_left, out_right) = self.filter.process(left as f64, right as f64);
            *frame.get_mut(0).unwrap() = out_left as f32;
            if channels > 1 {
                *frame.get_mut(1).unwrap() = out_right as f32;
            }
            // The scope: the mean of the channels, before and after.
            self.scope
                .push(0.5 * (left + right), (0.5 * (out_left + out_right)) as f32);
        }
        ProcessStatus::Normal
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
        assert_eq!(params.filter_type.value(), TypeParam::Lowpass);
    }

    #[test]
    fn the_resonance_knob_keeps_the_damping_at_002_or_more() {
        assert_eq!(filter_resonance(0.0), 0.0);
        assert_eq!(filter_resonance(0.5), 0.5);
        assert!((1.0 - filter_resonance(1.0) - MIN_DAMPING as f64).abs() < 1e-9);
    }

    #[test]
    fn the_type_buttons_map_to_the_filters_types() {
        let types: Vec<FilterType> = TypeParam::ALL.iter().map(|t| t.filter_type()).collect();
        assert_eq!(
            types,
            [
                FilterType::Lowpass,
                FilterType::Bandpass,
                FilterType::Highpass,
                FilterType::Notch
            ]
        );
    }

    #[test]
    fn the_plugin_state_saves_its_version() {
        let params = SemlaParams::default();
        let saved = params.serialize_fields();
        let field: serde_json::Value = serde_json::from_str(&saved["state"]).unwrap();
        assert_eq!(field["version"], state::STATE_VERSION);
    }
}
