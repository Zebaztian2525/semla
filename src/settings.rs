//! All of an instance's settings as text, for the clipboard: to open exactly the same in another
//! instance, or in another program that runs Semla.
//!
//! ```text
//! SEMLA-SETTINGS state-version 14
//! {"version":"0.11.3","params":{"bass_comp":{"f32":0.0},…},"fields":{"state":"…"}}
//! ```
//!
//! The first line says what it is and the version of the saved format ([`STATE_VERSION`]); the rest is
//! what the host saves with a project, without the window's size. So an older text is brought up to
//! date as an older project is ([`migrate_plugin_state`]).
//!
//! Reading is strict, unlike a project's, which loads what it can: any text at all may be in the
//! clipboard, so either every part of it is right, or nothing is changed. (Values are JSON, not what a
//! knob shows, so [`crate::text`] has no part in it; but as there, no text may panic.)
//!
//! The parameters are set as the window's knobs set them, begin / set / end, so that the host sees them
//! and can undo them. That goes through a normalized `f32`, which can't reach quite every value a
//! parameter can have: [`normalized_for`] finds the one that gives exactly the value, where there is one.
//! There is for every value a knob or a host has set; a default (Decay's 300 ms) may be one `f32` step off,
//! in an instance where it was changed.

use crate::state::{migrate_plugin_state, saved_version, State, STATE_VERSION};
use crate::{
    GlideModeParam, ModelParam, NoiseModeParam, OversamplingParam, PriorityParam, RateParam,
    SemlaParams, SlopeParam, ToneModelParam, TriggerParam,
};
use nih_plug::params::enums::Enum;
use nih_plug::params::persist::PersistentField;
use nih_plug::prelude::{GuiContext, ParamPtr, Params, PluginState};
use nih_plug::wrapper::state::ParamValue;

const HEADER: &str = "SEMLA-SETTINGS";
const VERSION: &str = "state-version";
/// A text is about 3 kB; one longer than this isn't read.
const LONGEST: usize = 64 * 1024;

/// Why a text wasn't taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// It doesn't begin as settings do.
    NotSettings,
    /// It does, but some part of it is missing or wrong.
    Damaged,
    /// Copied in a later version of Semla, with a format this one doesn't know.
    Newer,
}

/// The settings in a text, read and checked.
pub struct Settings {
    /// Each parameter by its id, with its value (an enum's index, 0 or 1 for a switch).
    params: Vec<(String, f32)>,
    pub state: State,
}

/// The settings of `params` as text.
pub fn to_text(params: &SemlaParams) -> String {
    let values = params.param_map().into_iter().map(|(id, param, _)| {
        // SAFETY: the pointers are to `params`' own parameters.
        let value = unsafe {
            match param {
                ParamPtr::FloatParam(_) => ParamValue::F32(param.unmodulated_plain_value()),
                ParamPtr::IntParam(_) => ParamValue::I32(param.unmodulated_plain_value() as i32),
                ParamPtr::BoolParam(_) => ParamValue::Bool(param.unmodulated_plain_value() > 0.5),
                ParamPtr::EnumParam(p) => {
                    ParamValue::String((*p).unmodulated_plain_id().unwrap_or_default().to_owned())
                }
            }
        };
        (id, value)
    });
    let mut fields = params.serialize_fields();
    fields.retain(|name, _| name == "state");
    let state = PluginState {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        params: values.collect(),
        fields,
    };
    let json = serde_json::to_string(&state).expect("numbers and text");
    format!("{HEADER} {VERSION} {STATE_VERSION}\n{json}\n")
}

/// The settings in `text`, brought up to date, for `params`.
pub fn read(text: &str, params: &SemlaParams) -> Result<Settings, Refused> {
    let text = text.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    if text.split_whitespace().next() != Some(HEADER) {
        return Err(Refused::NotSettings);
    }
    if text.len() > LONGEST {
        return Err(Refused::Damaged);
    }
    let (header, json) = text
        .find('{')
        .map(|at| text.split_at(at))
        .ok_or(Refused::Damaged)?;
    let version: u32 = match header.split_whitespace().collect::<Vec<_>>()[..] {
        [_, VERSION, version] => version.parse().map_err(|_| Refused::Damaged)?,
        _ => return Err(Refused::Damaged),
    };
    if version > STATE_VERSION {
        return Err(Refused::Newer);
    }
    read_json(version, json, params).ok_or(Refused::Damaged)
}

fn read_json(version: u32, json: &str, params: &SemlaParams) -> Option<Settings> {
    let mut saved: PluginState = serde_json::from_str(json).ok()?;
    let field = saved.fields.get("state")?;
    let state = State::read_strictly(field)?;
    if saved_version(field) != version {
        return None;
    }
    migrate_plugin_state(&mut saved);
    let mut values = Vec::new();
    for (id, param, _) in params.param_map() {
        // SAFETY: the pointers are to `params`' own parameters.
        let value = unsafe { value_of(&id, param, saved.params.remove(&id)?)? };
        values.push((id, value));
    }
    // (A parameter Semla doesn't have.)
    saved.params.is_empty().then_some(Settings {
        params: values,
        state,
    })
}

/// A saved value as the parameter's own, if it is of its kind and in its range.
///
/// # Safety
///
/// `param` must point to a parameter.
unsafe fn value_of(id: &str, param: ParamPtr, saved: ParamValue) -> Option<f32> {
    let value = match (param, saved) {
        (ParamPtr::FloatParam(_), ParamValue::F32(value)) => value,
        (ParamPtr::IntParam(_), ParamValue::I32(value)) => value as f32,
        (ParamPtr::BoolParam(_), ParamValue::Bool(on)) => f32::from(u8::from(on)),
        (ParamPtr::EnumParam(_), ParamValue::String(value)) => {
            enum_ids(id)?.iter().position(|&id| id == value)? as f32
        }
        _ => return None,
    };
    let (min, max) = (param.preview_plain(0.0), param.preview_plain(1.0));
    // (A logarithm may be rounded past the end; a NaN is in no range.)
    let room = 1e-5 * (max - min);
    (min - room..=max + room).contains(&value).then_some(value)
}

/// The ids of a list parameter's choices, in order. (nih-plug's own only sets the parameter.)
fn enum_ids(id: &str) -> Option<&'static [&'static str]> {
    match id {
        "slope" => SlopeParam::ids(),
        "tone_model" => ToneModelParam::ids(),
        "model" => ModelParam::ids(),
        "noise_mode" => NoiseModeParam::ids(),
        "oversampling" => OversamplingParam::ids(),
        "note_priority" => PriorityParam::ids(),
        "glide_mode" => GlideModeParam::ids(),
        "env_trigger" => TriggerParam::ids(),
        "seq_rate" => RateParam::ids(),
        _ => None,
    }
}

/// The normalized value that `param` turns into `value`, or into the nearest it can. (Its own
/// `preview_normalized` is a few roundings off.)
///
/// # Safety
///
/// `param` must point to a parameter.
unsafe fn normalized_for(param: ParamPtr, value: f32) -> f32 {
    let start = param.preview_normalized(value);
    let (mut up, mut down) = (start, start);
    let mut best = (f32::INFINITY, start);
    for _ in 0..64 {
        for normalized in [up, down] {
            let off = (param.preview_plain(normalized) - value).abs();
            if off < best.0 {
                best = (off, normalized);
            }
        }
        if best.0 == 0.0 {
            break;
        }
        (up, down) = (up.next_up().min(1.0), down.next_down().max(0.0));
    }
    best.1
}

impl Settings {
    /// Set every parameter that isn't as in the settings already, each as one gesture. (The rest,
    /// [`Settings::state`], is not the host's: [`set_state`].)
    pub fn set_params(&self, params: &SemlaParams, host: &dyn GuiContext) {
        let map = params.param_map();
        for (id, value) in &self.params {
            let Some((_, param, _)) = map.iter().find(|(other, _, _)| other == id) else {
                continue;
            };
            // SAFETY: the pointers are to `params`' own parameters, which the host was given.
            unsafe {
                let now = param.unmodulated_plain_value();
                let normalized = normalized_for(*param, *value);
                // (Or as near it as it can be set.)
                if now != *value && now != param.preview_plain(normalized) {
                    host.raw_begin_set_parameter(*param);
                    host.raw_set_parameter_normalized(*param, normalized);
                    host.raw_end_set_parameter(*param);
                }
            }
        }
    }

    /// The unit, the sequencer's steps, Fine and what Keytrack follows, at once. The sequencer's panel is left
    /// as it is: the window folds it, as its size goes with it.
    pub fn set_state(&self, params: &SemlaParams) {
        params.state.set(State {
            sequencer_panel: params.state.sequencer_panel(),
            ..self.state.clone()
        });
    }
}

#[cfg(test)]
mod tests;
