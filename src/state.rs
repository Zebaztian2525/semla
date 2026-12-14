//! The plugin's own saved state (beyond its parameters, which nih-plug saves by itself), with a
//! format version and tolerant loading. Semla has nothing of its own to save yet: the state is
//! its version only, so that the first field added later has a version to migrate from.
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

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

/// Version of the saved format:
///
/// - 1 (Semla 0.1.0): no fields of its own.
pub const STATE_VERSION: u32 = 1;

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
/// migration only has to deal with fields whose name or meaning changed. Version 1 is the first:
/// nothing to convert yet. The first change goes here as `if version < 2 { … }`.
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
        assert_eq!(json, r#"{"version":1}"#);
        assert_eq!(load(&json), State::default());
    }

    /// A whole saved plugin state (as a host stores it) of version 1: the parameters are
    /// nih-plug's, the state field loads and is saved again as version 1.
    #[test]
    fn version_1_loads() {
        let saved: Value =
            serde_json::from_str(include_str!("../tests/fixtures/state-version1.json")).unwrap();
        assert_eq!(saved["params"]["type"]["string"], "bandpass");
        let state = load(saved["fields"]["state"].as_str().expect("state field"));
        let expected: Value = serde_json::from_str(include_str!(
            "../tests/fixtures/state-version1.expected.json"
        ))
        .unwrap();
        assert_eq!(serde_json::to_value(&state).unwrap(), expected);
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
