//! The plugin's own saved state (beyond its parameters, which nih-plug saves by itself), with a
//! format version and tolerant loading. Semla has nothing of its own to save yet: the state is
//! its version, which also tells which version of Semla saved the parameters, so that
//! [`migrate_plugin_state`] can bring those up to date.
//!
//! Loading never fails as a whole: every field is read on its own, and a field that is missing or
//! can't be read falls back to its default without affecting the others. A state saved by an
//! older version is first brought up to date by [`migrate`].
//!
//! When the format changes:
//!
//! 1. Bump [`STATE_VERSION`] and say what changed in the list below.
//! 2. Add the conversion to [`migrate`], for fields whose name or meaning changed (new fields
//!    need nothing: they get their defaults).
//! 3. Save a project with the old version in the host and keep its state as a fixture
//!    (`tests/fixtures/`), with the state field it should load as; `tests/state_compat.py`
//!    and the tests below load it.
//!
//! A new parameter whose default is not what older projects had: [`migrate_plugin_state`] sets
//! it, for states older than the version it came in (nih-plug calls it, through
//! `Plugin::filter_state`, before it loads a state).

use nih_plug::prelude::PluginState;
use nih_plug::wrapper::state::ParamValue;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

/// Version of the saved format:
///
/// - 1 (Semla 0.1.0): no fields of its own.
/// - 2 (Semla 0.2.0): none still. The parameters Model, Drive, Output and Oversampling are new;
///   in a version 1 project they are what 0.1.0 did: Clean, 0 dB, 0 dB, 1×
///   ([`migrate_plugin_state`]).
pub const STATE_VERSION: u32 = 2;

/// The version a saved state field has (1 if it has none, or can't be read as one).
fn saved_version(field: &str) -> u32 {
    serde_json::from_str::<Value>(field)
        .ok()
        .and_then(|v| v.get("version").and_then(Value::as_u64))
        .unwrap_or(1)
        .min(u32::MAX as u64) as u32
}

/// Bring a whole saved state (parameters and fields) up to date, before nih-plug loads it.
///
/// - Version 1 → 2: the new parameters, as Semla 0.1.0 sounded: Model Clean, Drive and Output
///   0 dB, Oversampling 1× (new instances start in OTA at 2×). With these the engine gives exactly
///   0.1.0's samples (`engine` tests).
///
/// A state without a `state` field is left as it is (no version of Semla saved one).
pub fn migrate_plugin_state(state: &mut PluginState) {
    let Some(version) = state.fields.get("state").map(|field| saved_version(field)) else {
        return;
    };
    if version < 2 {
        for (id, value) in [
            ("model", ParamValue::String("clean".into())),
            ("drive", ParamValue::F32(0.0)),
            ("output", ParamValue::F32(0.0)),
            ("oversampling", ParamValue::String("1x".into())),
        ] {
            state.params.entry(id.into()).or_insert(value);
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct State {}

impl Serialize for State {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Saved {
            version: u32,
        }
        Saved {
            version: STATE_VERSION,
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for State {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // Anything that is valid JSON is accepted; what can't be understood becomes defaults.
        let value = Value::deserialize(deserializer)?;
        Ok(match value {
            Value::Object(map) => State::from_map(map),
            _ => State::default(),
        })
    }
}

impl State {
    fn from_map(map: Map<String, Value>) -> State {
        let version = map
            .get("version")
            .and_then(Value::as_u64)
            .unwrap_or(1)
            .min(u32::MAX as u64) as u32;
        let _map = migrate(map, version);
        // Each field: `read(&map, "name", &mut state.name, |v| …)`.
        State::default()
    }
}

/// Convert an older saved state to the current field layout. Fields are then read leniently, so a
/// migration only has to deal with fields whose name or meaning changed. Versions 1 and 2 have no
/// fields: nothing to convert yet (the parameters are [`migrate_plugin_state`]'s). A change goes
/// here as `if version < 3 { … }`.
fn migrate(map: Map<String, Value>, _version: u32) -> Map<String, Value> {
    map
}

/// Overwrite `target` with the field's value, if it is present and readable.
#[allow(dead_code)]
fn read<T>(
    map: &Map<String, Value>,
    key: &str,
    target: &mut T,
    parse: impl Fn(&Value) -> Option<T>,
) {
    if let Some(value) = map.get(key).and_then(parse) {
        *target = value;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(json: &str) -> State {
        serde_json::from_str(json).expect("a state always loads")
    }

    #[test]
    fn a_state_round_trips_with_its_version() {
        let json = serde_json::to_string(&State::default()).unwrap();
        assert_eq!(json, r#"{"version":2}"#);
        assert_eq!(load(&json), State::default());
    }

    fn fixture(json: &str) -> PluginState {
        serde_json::from_str(json).expect("a saved plugin state")
    }

    /// A project saved by Semla 0.1.0 (state version 1): the parameters it had are kept, the new
    /// ones are set to what 0.1.0 did, and the state field is saved again as the current version.
    #[test]
    fn version_1_gets_the_clean_model_no_drive_and_no_oversampling() {
        let mut saved = fixture(include_str!("../tests/fixtures/state-version1.json"));
        assert_eq!(saved_version(&saved.fields["state"]), 1);
        let before = saved.params.clone();
        migrate_plugin_state(&mut saved);
        let expected: Map<String, Value> = serde_json::from_str(include_str!(
            "../tests/fixtures/state-version1.expected-params.json"
        ))
        .unwrap();
        let params = serde_json::to_value(&saved.params).unwrap();
        for (id, value) in &expected {
            assert_eq!(&params[id], value, "{id}");
        }
        // What was saved is unchanged.
        for (id, value) in &before {
            assert_eq!(
                serde_json::to_value(value).unwrap(),
                params[id],
                "{id} changed"
            );
        }
        let state = load(&saved.fields["state"]);
        let expected: Value = serde_json::from_str(include_str!(
            "../tests/fixtures/state-version1.expected.json"
        ))
        .unwrap();
        assert_eq!(serde_json::to_value(&state).unwrap(), expected);
    }

    /// A state of the current version: nothing changes (a parameter the user set stays).
    #[test]
    fn a_current_state_is_left_alone() {
        let json = r#"{"version":"0.2.0","params":{"model":{"string":"ota"},"drive":{"f32":12.0}},
            "fields":{"state":"{\"version\":2}"}}"#;
        let mut saved = fixture(json);
        migrate_plugin_state(&mut saved);
        let params = serde_json::to_value(&saved.params).unwrap();
        assert_eq!(params["model"]["string"], "ota");
        assert_eq!(params["drive"]["f32"], 12.0);
        assert!(params.get("oversampling").is_none());
    }

    #[test]
    fn what_cant_be_read_becomes_defaults() {
        assert_eq!(load("null"), State::default());
        assert_eq!(load("[1, 2]"), State::default());
        assert_eq!(
            load(r#"{"version": 99, "colour": "red"}"#),
            State::default()
        );
    }
}
