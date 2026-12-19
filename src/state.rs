//! The plugin's own saved state (beyond its parameters, which nih-plug saves by itself), with a
//! format version and tolerant loading: the seed of its Vintage ([`crate::vintage`]), and the
//! version, which also tells which version of Semla saved the parameters, so that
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

use crate::vintage::DEFAULT_SEED;
use nih_plug::params::persist::PersistentField;
use nih_plug::prelude::PluginState;
use nih_plug::wrapper::state::ParamValue;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicU32, Ordering};

/// Version of the saved format:
///
/// - 1 (Semla 0.1.0): no fields of its own.
/// - 2 (Semla 0.2.0): none still. The parameters Model, Drive, Output and Oversampling are new;
///   in a version 1 project they are what 0.1.0 did: Clean, 0 dB, 0 dB, 1×
///   ([`migrate_plugin_state`]).
/// - 3 (Semla 0.3.0): none still. The parameter Type is gone, replaced by Mode (0–1) and BP
///   (on/off); Character is permanent, 1–3 (in 0.2 0.25–4, for listening). A version 2 project
///   gets the Mode and BP that give its type exactly, and keeps its Character, held to 1–3
///   ([`migrate_plugin_state`]).
/// - 4 (Semla 0.3.0): none still. The OTA model always runs at 2× at least; a version 3 project
///   in OTA at 1× (which then ran at 1×) gets Oversampling 2× ([`migrate_plugin_state`]).
/// - 5 (Semla 0.4.0): none still. The parameters Mix, Noise and Noise Mode are new; in an older
///   project they are what it did: 100 %, 0 %, Follow ([`migrate_plugin_state`]).
/// - 6 (Semla 0.5.0): none still. The filter envelope's eleven parameters are new; in an older
///   project Env Amount and Keytrack are 0, so it sounds as it did, and the rest as in new instances
///   ([`migrate_plugin_state`]).
/// - 7 (Semla 0.6.0): the field `seed`, which unit Vintage makes it (a whole number, 0 to 2³² − 1);
///   an older project gets [`DEFAULT_SEED`]. The parameter Vintage is new; in an older project it is
///   0, so it sounds as it did ([`migrate_plugin_state`]).
pub const STATE_VERSION: u32 = 7;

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
/// - Version 2 → 3: the type becomes Mode and BP: low-pass Mode 0, notch Mode 0.5, high-pass
///   Mode 1, band-pass BP on (Mode 0). These give exactly the old type's samples (`engine`
///   tests). Character is kept, held to 1–3; a state without one (version 1) gets 0.2's 1, which
///   it had (it opens in the clean model, where Character does nothing).
///
/// - Version 3 → 4: OTA at 1× becomes OTA at 2×, which it runs at now (`engine::effective_factor`),
///   so the window shows what is heard. It sounds different from 0.3.0's (a little cleaner near
///   the top, and 69 samples later). The clean model keeps 1×.
///
/// - Version 4 → 5: the new parameters, as 0.3 sounded: Mix 100 %, Noise 0 %, Follow. With these the
///   engine gives exactly 0.3's samples (`engine` tests).
///
/// - Version 5 → 6: the envelope's parameters: Env Amount 0 and Keytrack 0, with which the engine
///   gives exactly 0.4's samples (`engine` tests), the others at their defaults. And the window's
///   saved size gets the ENVELOPE panel's height, so that the rest stays the size it was.
///
/// - Version 6 → 7: Vintage 0 %, with which the engine gives exactly 0.5's samples (`engine` tests).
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
    if version < 3 {
        // 0.1 and 0.2 started in low-pass: a state saved without a type had that.
        let (mode, bp) = match state.params.remove("type") {
            Some(ParamValue::String(t)) if t == "notch" => (0.5, false),
            Some(ParamValue::String(t)) if t == "highpass" => (1.0, false),
            Some(ParamValue::String(t)) if t == "bandpass" => (0.0, true),
            _ => (0.0, false),
        };
        state
            .params
            .entry("mode".into())
            .or_insert(ParamValue::F32(mode));
        state
            .params
            .entry("bp".into())
            .or_insert(ParamValue::Bool(bp));
        let character = match state.params.get("character") {
            Some(ParamValue::F32(c)) => c.clamp(crate::MIN_CHARACTER, crate::MAX_CHARACTER),
            _ => 1.0,
        };
        state
            .params
            .insert("character".into(), ParamValue::F32(character));
    }
    if version < 4 {
        let ota = matches!(state.params.get("model"), Some(ParamValue::String(m)) if m == "ota");
        let at_1x =
            matches!(state.params.get("oversampling"), Some(ParamValue::String(o)) if o == "1x");
        if ota && at_1x {
            state
                .params
                .insert("oversampling".into(), ParamValue::String("2x".into()));
        }
    }
    if version < 5 {
        for (id, value) in [
            ("mix", ParamValue::F32(1.0)),
            ("noise", ParamValue::F32(0.0)),
            ("noise_mode", ParamValue::String("follow".into())),
        ] {
            state.params.entry(id.into()).or_insert(value);
        }
    }
    if version < 6 {
        for (id, value) in [
            // (The times as they are saved: log₁₀ of the seconds. See `lib.rs`.)
            ("env_attack", ParamValue::F32(crate::DEFAULT_ATTACK.log10())),
            ("env_hold", ParamValue::F32(0.0)),
            ("env_decay", ParamValue::F32(crate::DEFAULT_DECAY.log10())),
            ("env_sustain", ParamValue::F32(crate::DEFAULT_SUSTAIN)),
            (
                "env_release",
                ParamValue::F32(crate::DEFAULT_RELEASE.log10()),
            ),
            ("env_amount", ParamValue::F32(0.0)),
            ("env_velocity", ParamValue::F32(0.0)),
            ("keytrack", ParamValue::F32(0.0)),
            ("env_trigger", ParamValue::String("note".into())),
            ("env_threshold", ParamValue::F32(crate::DEFAULT_THRESHOLD)),
            ("env_legato", ParamValue::Bool(false)),
        ] {
            state.params.entry(id.into()).or_insert(value);
        }
        if let Some(size) = state.fields.get_mut("editor-state") {
            if let Some(taller) = with_the_envelope_panel(size) {
                *size = taller;
            }
        }
    }
    if version < 7 {
        state
            .params
            .entry("vintage".into())
            .or_insert(ParamValue::F32(0.0));
    }
}

/// A window size saved before the ENVELOPE panel (then 860 × 420 at scale 1, or 800 × 420), at the
/// same scale with it. `None` for one that can't be read.
fn with_the_envelope_panel(saved: &str) -> Option<String> {
    let mut value: Value = serde_json::from_str(saved).ok()?;
    let size = value.get_mut("size")?.as_array_mut()?;
    let height = size.get(1)?.as_u64()? as f64;
    let scale = height / 420.0;
    let new = [crate::editor::WIDTH, crate::editor::HEIGHT]
        .map(|side| Value::from((side as f64 * scale).round() as u32));
    *size = new.to_vec();
    serde_json::to_string(&value).ok()
}

#[derive(Debug, Clone, PartialEq)]
pub struct State {
    /// Which unit this is (see [`crate::vintage`]).
    pub seed: u32,
}

/// What a project from before the seed has.
impl Default for State {
    fn default() -> Self {
        State { seed: DEFAULT_SEED }
    }
}

/// The plugin's [`State`] in use, as nih-plug saves and loads it. Read by the audio thread and
/// changed by the window: no locks.
pub struct Saved {
    seed: AtomicU32,
}

impl Saved {
    /// A new instance: a unit of its own.
    pub fn new_unit() -> Saved {
        Saved {
            seed: AtomicU32::new(random_seed()),
        }
    }

    pub fn seed(&self) -> u32 {
        self.seed.load(Ordering::Relaxed)
    }

    /// Another unit in its place (the window's New unit button).
    pub fn change_unit(&self) {
        let old = self.seed();
        let new = std::iter::repeat_with(random_seed).find(|&seed| seed != old);
        self.seed.store(new.unwrap_or(old), Ordering::Relaxed);
    }
}

impl<'a> PersistentField<'a, State> for Saved {
    fn set(&self, new: State) {
        self.seed.store(new.seed, Ordering::Relaxed);
    }

    fn map<F: Fn(&State) -> R, R>(&self, f: F) -> R {
        f(&State { seed: self.seed() })
    }
}

/// A seed no one can foresee: the standard library's hash keys, which come from the system's random
/// numbers. (Not on the audio thread.)
fn random_seed() -> u32 {
    RandomState::new().build_hasher().finish() as u32
}

impl Serialize for State {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Saved {
            version: u32,
            seed: u32,
        }
        Saved {
            version: STATE_VERSION,
            seed: self.seed,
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
        let map = migrate(map, version);
        let mut state = State::default();
        read(&map, "seed", &mut state.seed, |v| {
            v.as_u64().and_then(|seed| u32::try_from(seed).ok())
        });
        state
    }
}

/// Convert an older saved state to the current field layout. Fields are then read leniently, so a
/// migration only has to deal with fields whose name or meaning changed. Versions 1 to 6 have no
/// fields, and version 7's only one, the seed, is read with its default when it is missing: nothing
/// to convert yet (the parameters are [`migrate_plugin_state`]'s). A change goes here as
/// `if version < 8 { … }`.
fn migrate(map: Map<String, Value>, _version: u32) -> Map<String, Value> {
    map
}

/// Overwrite `target` with the field's value, if it is present and readable.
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
        assert_eq!(json, r#"{"version":7,"seed":1}"#);
        assert_eq!(load(&json), State::default());
    }

    fn fixture(json: &str) -> PluginState {
        serde_json::from_str(json).expect("a saved plugin state")
    }

    /// A saved project brought up to date: the parameters in its `.expected-params.json` get
    /// those values (`null`: the parameter is gone), every other one it had is unchanged, and the
    /// state field is saved again as its `.expected.json`.
    fn migrates_as_expected(saved: &str, expected_params: &str, expected: &str, version: u32) {
        let mut saved = fixture(saved);
        assert_eq!(saved_version(&saved.fields["state"]), version);
        let before: Value =
            serde_json::from_str(&serde_json::to_string(&saved.params).unwrap()).unwrap();
        migrate_plugin_state(&mut saved);
        let mut expected_params: Map<String, Value> =
            serde_json::from_str(expected_params).unwrap();
        // (What it sounds like is state_compat.py's to check.)
        expected_params.remove("sounds");
        // (Through text, as nih-plug saves it: an f32 1.6 is 1.6, not 1.600000023841858.)
        let params: Value =
            serde_json::from_str(&serde_json::to_string(&saved.params).unwrap()).unwrap();
        for (id, value) in &expected_params {
            match value {
                Value::Null => assert!(params.get(id).is_none(), "{id} is still there"),
                value => assert_eq!(&params[id], value, "{id}"),
            }
        }
        for (id, value) in before.as_object().unwrap() {
            if !expected_params.contains_key(id) {
                assert_eq!(value, &params[id], "{id} changed");
            }
        }
        let state = load(&saved.fields["state"]);
        let expected: Value = serde_json::from_str(expected).unwrap();
        assert_eq!(serde_json::to_value(&state).unwrap(), expected);
    }

    macro_rules! fixture_test {
        ($name:ident, $file:literal, $version:expr) => {
            #[test]
            fn $name() {
                migrates_as_expected(
                    include_str!(concat!("../tests/fixtures/state-", $file, ".json")),
                    include_str!(concat!(
                        "../tests/fixtures/state-",
                        $file,
                        ".expected-params.json"
                    )),
                    include_str!(concat!("../tests/fixtures/state-", $file, ".expected.json")),
                    $version,
                );
            }
        };
    }

    // Semla 0.1.0 (version 1, band-pass): Clean, no Drive, 1×, and through version 2 its type
    // as Mode and BP.
    fixture_test!(version_1_opens_as_0_1_0_sounded, "version1", 1);
    // Semla 0.2.0 (version 2): the type as Mode and BP, Character kept or held to 1–3.
    fixture_test!(version_2_lowpass_becomes_mode_0, "version2-lowpass", 2);
    fixture_test!(version_2_notch_becomes_mode_half, "version2-notch", 2);
    fixture_test!(version_2_highpass_becomes_mode_1, "version2-highpass", 2);
    fixture_test!(version_2_bandpass_becomes_bp_on, "version2-bandpass", 2);
    // Semla 0.3.0 before the OTA model's 2× floor (version 3): OTA at 1× becomes 2×, Clean
    // keeps 1×.
    fixture_test!(version_3_ota_at_1x_becomes_2x, "version3-ota-1x", 3);
    fixture_test!(version_3_clean_keeps_1x, "version3-clean-1x", 3);
    // Semla 0.3.0 (version 4): everything kept, and Mix 100 %, no noise.
    fixture_test!(version_4_ota_gets_mix_and_noise, "version4-ota", 4);
    fixture_test!(version_4_clean_gets_mix_and_noise, "version4-clean", 4);
    fixture_test!(version_4_bp_at_4x_gets_mix_and_noise, "version4-bp-4x", 4);

    // Semla 0.4.0 (version 5): everything kept, and the envelope out of the sound.
    fixture_test!(version_5_ota_gets_the_envelope, "version5-ota", 5);
    fixture_test!(version_5_clean_gets_the_envelope, "version5-clean", 5);
    fixture_test!(
        version_5_mix_noise_4x_gets_the_envelope,
        "version5-mix-noise-4x",
        5
    );

    // Semla 0.5.0 (version 6): everything kept, Vintage 0 % and the fixed seed.
    fixture_test!(version_6_ota_gets_vintage, "version6-ota", 6);
    fixture_test!(version_6_clean_gets_vintage, "version6-clean", 6);
    fixture_test!(
        version_6_audio_noise_4x_gets_vintage,
        "version6-audio-noise-4x",
        6
    );

    /// The seed is saved and comes back; a project without one, or with one that can't be read, gets
    /// the fixed one; a new instance and New unit get another.
    #[test]
    fn the_seed_is_saved_and_a_new_unit_gets_another() {
        let new = Saved::new_unit();
        for _ in 0..100 {
            let old = new.seed();
            new.change_unit();
            assert_ne!(new.seed(), old);
            let json = new.map(|state| serde_json::to_string(state).unwrap());
            let loaded = Saved::new_unit();
            loaded.set(load(&json));
            assert_eq!(loaded.seed(), new.seed());
        }
        assert_eq!(load(r#"{"version":7,"seed":4294967295}"#).seed, u32::MAX);
        for lost in ["4294967296", "-1", "1.5", "\"7\"", "null"] {
            let json = format!(r#"{{"version":7,"seed":{lost}}}"#);
            assert_eq!(load(&json).seed, DEFAULT_SEED, "{lost}");
        }
        assert_eq!(load(r#"{"version":6}"#).seed, DEFAULT_SEED);
        // (Four new instances with one seed: once in 10²⁸.)
        let seeds = [(); 4].map(|_| Saved::new_unit().seed());
        assert!(seeds.iter().any(|&s| s != seeds[0]), "{seeds:?}");
    }

    /// The window of an older project keeps its scale, with the new panel's height.
    #[test]
    fn an_old_window_gets_room_for_the_envelope() {
        use crate::editor::{HEIGHT, WIDTH};
        for (saved, want) in [
            (r#"{"size":[860,420]}"#, [WIDTH, HEIGHT]),
            (r#"{"size":[800,420]}"#, [WIDTH, HEIGHT]),
            (r#"{"size":[1720,840]}"#, [2 * WIDTH, 2 * HEIGHT]),
        ] {
            let new: Value =
                serde_json::from_str(&with_the_envelope_panel(saved).unwrap()).unwrap();
            assert_eq!(new["size"], serde_json::json!(want));
        }
        assert_eq!(with_the_envelope_panel("[]"), None);
        assert_eq!(with_the_envelope_panel("{"), None);
    }

    /// A state of the current version: nothing changes (a parameter the user set stays).
    #[test]
    fn a_current_state_is_left_alone() {
        // (OTA at 1× too: saved by this version it stays, and runs at 2×.)
        let json = r#"{"version":"0.5.0","params":{"model":{"string":"ota"},"drive":{"f32":12.0},
            "character":{"f32":2.5},"oversampling":{"string":"1x"},"mix":{"f32":0.5},
            "env_amount":{"f32":3.0},"vintage":{"f32":0.5}},
            "fields":{"state":"{\"version\":7,\"seed\":99}"}}"#;
        let mut saved = fixture(json);
        migrate_plugin_state(&mut saved);
        let params = serde_json::to_value(&saved.params).unwrap();
        assert_eq!(params["model"]["string"], "ota");
        assert_eq!(params["drive"]["f32"], 12.0);
        assert_eq!(params["character"]["f32"], 2.5);
        assert_eq!(params["oversampling"]["string"], "1x");
        assert_eq!(params["mix"]["f32"], 0.5);
        assert!(params.get("noise").is_none());
        assert_eq!(params["env_amount"]["f32"], 3.0);
        assert!(params.get("keytrack").is_none());
        assert!(params.get("mode").is_none());
        assert_eq!(params["vintage"]["f32"], 0.5);
        assert_eq!(load(&saved.fields["state"]).seed, 99);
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
