//! What kind of plugin this is: an audio effect, an instrument or a note effect. [`KIND`] decides
//! the audio ports, MIDI in and out and the CLAP features the host sees, and the kind shown at
//! the window's top left. From the template (clap-starter), whose `tools/rename.sh` set it to
//! `Effect` for Semla.

use nih_plug::prelude::*;
use std::num::NonZeroU32;

/// (Only [`KIND`] is built; the others are there to switch to, and for the tests.)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(test), allow(dead_code))]
pub enum Kind {
    /// Stereo audio in and out, and notes in (for the filter envelope): Semla.
    Effect,
    /// Notes in, stereo audio out (from the template; not used by Semla).
    Instrument,
    /// Notes in and out, no audio (from the template; not used by Semla).
    NoteFx,
}

/// This plugin's kind.
pub const KIND: Kind = Kind::Effect;

const STEREO_EFFECT: &[AudioIOLayout] = &[AudioIOLayout {
    main_input_channels: NonZeroU32::new(2),
    main_output_channels: NonZeroU32::new(2),
    ..AudioIOLayout::const_default()
}];

const STEREO_OUT: &[AudioIOLayout] = &[AudioIOLayout {
    main_input_channels: None,
    main_output_channels: NonZeroU32::new(2),
    ..AudioIOLayout::const_default()
}];

impl Kind {
    #[cfg_attr(not(test), allow(dead_code))]
    pub const ALL: [Kind; 3] = [Kind::Effect, Kind::Instrument, Kind::NoteFx];

    /// The audio ports. A note effect has none: kept empty (rather than one layout with no
    /// ports) so that `clap.audio-ports-config` reports zero configs; a config without main
    /// ports carries NULL port-type pointers, which crashes clap-info.
    pub const fn audio_io_layouts(self) -> &'static [AudioIOLayout] {
        match self {
            Kind::Effect => STEREO_EFFECT,
            Kind::Instrument => STEREO_OUT,
            Kind::NoteFx => &[],
        }
    }

    pub const fn midi_input(self) -> MidiConfig {
        match self {
            // With the controllers: All Notes Off is one.
            Kind::Effect => MidiConfig::MidiCCs,
            Kind::Instrument | Kind::NoteFx => MidiConfig::Basic,
        }
    }

    pub const fn midi_output(self) -> MidiConfig {
        match self {
            Kind::Effect | Kind::Instrument => MidiConfig::None,
            Kind::NoteFx => MidiConfig::Basic,
        }
    }

    /// What the host files the plugin under. The first is the main category.
    pub const fn clap_features(self) -> &'static [ClapFeature] {
        match self {
            // Semla: a filter (the template's example was a utility).
            Kind::Effect => &[
                ClapFeature::AudioEffect,
                ClapFeature::Stereo,
                ClapFeature::Filter,
            ],
            Kind::Instrument => &[
                ClapFeature::Instrument,
                ClapFeature::Synthesizer,
                ClapFeature::Stereo,
            ],
            Kind::NoteFx => &[ClapFeature::NoteEffect, ClapFeature::Utility],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_has_its_ports_and_features() {
        for kind in Kind::ALL {
            let layouts = kind.audio_io_layouts();
            let audio_in = layouts.iter().any(|l| l.main_input_channels.is_some());
            let audio_out = layouts.iter().any(|l| l.main_output_channels.is_some());
            let notes_in = kind.midi_input() != MidiConfig::None;
            let notes_out = kind.midi_output() != MidiConfig::None;
            let main = kind.clap_features()[0];
            let expected = match kind {
                Kind::Effect => (true, true, true, false, ClapFeature::AudioEffect),
                Kind::Instrument => (false, true, true, false, ClapFeature::Instrument),
                Kind::NoteFx => (false, false, true, true, ClapFeature::NoteEffect),
            };
            assert_eq!(
                (audio_in, audio_out, notes_in, notes_out, main),
                expected,
                "{kind:?}"
            );
        }
    }
}
