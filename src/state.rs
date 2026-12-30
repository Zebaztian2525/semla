//! The plugin's own saved state (beyond its parameters, which nih-plug saves by itself), with a
//! format version and tolerant loading: the seed of its Vintage ([`crate::vintage`]), the sequencer's
//! pattern ([`crate::sequencer`]), and the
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

use crate::sequencer::{Pattern, MAX_OCTAVES, STEPS};
use crate::vintage::DEFAULT_SEED;
use nih_plug::params::persist::PersistentField;
use nih_plug::prelude::PluginState;
use nih_plug::wrapper::state::ParamValue;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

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
/// - 8 (Semla 0.7.0): the field `pattern`, the sequencer's steps: `gate` (16 of true or false),
///   `cutoff` (16 numbers, octaves from −4 to 4) and `mode` (16 of 0 to 1, or null for the knob's);
///   an older project gets an empty one. The sequencer's eight parameters are new; in an older
///   project Seq is off, so it sounds as it did, and the rest as in new instances
///   ([`migrate_plugin_state`]).
/// - 9 (Semla 0.8.0): the same fields. The parameters Note Priority and Glide are new; in an older
///   project they are what it did: Last, 0 ([`migrate_plugin_state`]).
/// - 10 (Semla 0.9.0): the same fields. The parameter Glide Mode is new; in an older project it is
///   what it did: Always ([`migrate_plugin_state`]). (Legato is called Env Legato, with the same id.)
///   And the field `sequencer_panel`, whether the window's sequencer panel is unfolded (true or
///   false); an older project's is folded.
/// - 11 (Semla 0.10.0): the same fields. The parameters Low Cut, Tone and Slope are new; in an older
///   project Low Cut is 20 Hz and Tone 20 kHz, where they aren't there at all, and Slope 12 dB ([`migrate_plugin_state`]).
/// - 12 (Semla 0.10.1): the field `keytrack_note_only` (true or false): Keytrack, with Note Priority and
///   Glide, does nothing without the trigger Note, as it was until now. An older project gets true, so
///   it sounds as it did; a new instance has false. It is kept when the project is saved again, until the window's button
///   turns it off.
/// - 13 (Semla 0.11.0): the same fields. The parameters Tone Model, Tone Res and Bass Comp are new; in an
///   older project Tone is what it was: Clean, with the others at 0 ([`migrate_plugin_state`]).
/// - 14 (Semla 0.11.3): the field `fine_drag`, whether the window's Fine under Cutoff is on (true or false);
///   an older project's is off. The parameter Cutoff Fine is new; in an older project it is 0, where it does
///   nothing ([`migrate_plugin_state`]).
/// - 15 (Semla 0.12.0): the same fields. The parameter Asymmetry is new; in an older project it is 0, where
///   it does nothing ([`migrate_plugin_state`]).
pub const STATE_VERSION: u32 = 15;

/// The version a saved state field has (1 if it has none, or can't be read as one).
pub(crate) fn saved_version(field: &str) -> u32 {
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
/// - Version 7 → 8: the sequencer's parameters: Seq off, with which the engine gives exactly 0.6's
///   samples (`engine` tests), the others at their defaults.
///
/// - Version 8 → 9: Note Priority Last and Glide 0, with which the engine gives exactly 0.7's samples
///   (`engine` tests).
///
/// - Version 9 → 10: Glide Mode Always, with which the engine gives exactly 0.8's samples (`envelope`
///   tests).
///
/// - Version 10 → 11: Low Cut 20 Hz, Tone 20 kHz and 12 dB, with which the engine gives exactly 0.9's samples
///   (`engine` tests).
///
/// - Version 12 → 13: Tone Model Clean, Tone Res 0 and Bass Comp 0, with which the engine gives exactly
///   0.10's samples (`engine` tests).
///
/// - Version 13 → 14: Cutoff Fine 0, with which the engine gives exactly 0.11.2's samples (`engine` tests).
/// - Version 14 → 15: Asymmetry 0, with which the engine gives exactly 0.11.3's samples (`engine` tests).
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
    if version < 8 {
        for (id, value) in [
            ("seq_on", ParamValue::Bool(false)),
            ("seq_rate", ParamValue::String("16".into())),
            ("seq_length", ParamValue::I32(STEPS as i32)),
            ("seq_swing", ParamValue::F32(0.5)),
            ("seq_gate_length", ParamValue::F32(0.5)),
            ("seq_cutoff_depth", ParamValue::F32(1.0)),
            ("seq_mode_depth", ParamValue::F32(1.0)),
            ("seq_smooth", ParamValue::F32(0.0)),
        ] {
            state.params.entry(id.into()).or_insert(value);
        }
    }
    if version < 9 {
        for (id, value) in [
            ("note_priority", ParamValue::String("last".into())),
            ("glide", ParamValue::F32(0.0)),
        ] {
            state.params.entry(id.into()).or_insert(value);
        }
    }
    if version < 10 {
        state
            .params
            .entry("glide_mode".into())
            .or_insert(ParamValue::String("always".into()));
    }
    if version < 11 {
        for (id, value) in [
            // (As it is saved: log₁₀ of the frequency. See `lib.rs`.)
            (
                "low_cut",
                ParamValue::F32((crate::low_cut::OPEN as f32).log10()),
            ),
            ("tone", ParamValue::F32((crate::tone::OPEN as f32).log10())),
            ("slope", ParamValue::String("12".into())),
        ] {
            state.params.entry(id.into()).or_insert(value);
        }
    }
    if version < 13 {
        for (id, value) in [
            ("tone_model", ParamValue::String("clean".into())),
            ("tone_res", ParamValue::F32(0.0)),
            ("bass_comp", ParamValue::F32(0.0)),
        ] {
            state.params.entry(id.into()).or_insert(value);
        }
    }
    if version < 14 {
        state
            .params
            .entry("cutoff_fine".into())
            .or_insert(ParamValue::F32(0.0));
    }
    if version < 15 {
        state
            .params
            .entry("asymmetry".into())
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
    /// The sequencer's steps.
    pub pattern: Pattern,
    /// The window's sequencer panel is unfolded.
    pub sequencer_panel: bool,
    /// The Cutoff knob is a fine one: the window's switch Fine.
    pub fine_drag: bool,
    /// Keytrack only with the trigger Note ([`crate::envelope::Settings::keytrack_note_only`]).
    pub keytrack_note_only: bool,
}

/// What a project from before the fields has.
impl Default for State {
    fn default() -> Self {
        State {
            seed: DEFAULT_SEED,
            pattern: Pattern::default(),
            sequencer_panel: false,
            fine_drag: false,
            keytrack_note_only: true,
        }
    }
}

/// The plugin's [`State`] in use, as nih-plug saves and loads it. Read by the audio thread and
/// changed by the window: no locks.
pub struct Saved {
    seed: AtomicU32,
    pattern: SharedPattern,
    sequencer_panel: AtomicBool,
    fine_drag: AtomicBool,
    keytrack_note_only: AtomicBool,
}

/// A [`Pattern`] the window changes step by step while the audio thread reads it.
pub struct SharedPattern {
    gates: [AtomicBool; STEPS],
    /// `f32`s, as their bits; a Mode that isn't set is NaN.
    cutoff: [AtomicU32; STEPS],
    mode: [AtomicU32; STEPS],
}

impl SharedPattern {
    fn new(pattern: &Pattern) -> SharedPattern {
        let bits = |value: f32| AtomicU32::new(value.to_bits());
        SharedPattern {
            gates: pattern.gates.map(AtomicBool::new),
            cutoff: pattern.cutoff.map(bits),
            mode: pattern.mode.map(|mode| bits(mode.unwrap_or(f32::NAN))),
        }
    }

    pub fn get(&self) -> Pattern {
        let value = |cell: &AtomicU32| f32::from_bits(cell.load(Ordering::Relaxed));
        Pattern {
            gates: std::array::from_fn(|i| self.gates[i].load(Ordering::Relaxed)),
            cutoff: std::array::from_fn(|i| value(&self.cutoff[i])),
            mode: std::array::from_fn(|i| Some(value(&self.mode[i])).filter(|mode| !mode.is_nan())),
        }
    }

    pub fn set(&self, pattern: &Pattern) {
        for step in 0..STEPS {
            self.set_gate(step, pattern.gates[step]);
            self.set_cutoff(step, pattern.cutoff[step]);
            self.set_mode(step, pattern.mode[step]);
        }
    }

    pub fn set_gate(&self, step: usize, on: bool) {
        self.gates[step].store(on, Ordering::Relaxed);
    }

    pub fn set_cutoff(&self, step: usize, octaves: f32) {
        let octaves = octaves.clamp(-MAX_OCTAVES, MAX_OCTAVES);
        self.cutoff[step].store(octaves.to_bits(), Ordering::Relaxed);
    }

    pub fn set_mode(&self, step: usize, mode: Option<f32>) {
        let mode = mode.map_or(f32::NAN, |mode| mode.clamp(0.0, 1.0));
        self.mode[step].store(mode.to_bits(), Ordering::Relaxed);
    }
}

impl Saved {
    /// A new instance: a unit of its own.
    pub fn new_unit() -> Saved {
        Saved {
            seed: AtomicU32::new(random_seed()),
            pattern: SharedPattern::new(&Pattern::default()),
            sequencer_panel: AtomicBool::new(false),
            fine_drag: AtomicBool::new(false),
            keytrack_note_only: AtomicBool::new(false),
        }
    }

    /// The sequencer's steps.
    pub fn pattern(&self) -> &SharedPattern {
        &self.pattern
    }

    /// Whether the window's sequencer panel is unfolded (saved, but no parameter).
    pub fn sequencer_panel(&self) -> bool {
        self.sequencer_panel.load(Ordering::Relaxed)
    }

    pub fn set_sequencer_panel(&self, unfolded: bool) {
        self.sequencer_panel.store(unfolded, Ordering::Relaxed);
    }

    /// Whether the Cutoff knob is a fine one (saved, but no parameter).
    pub fn fine_drag(&self) -> bool {
        self.fine_drag.load(Ordering::Relaxed)
    }

    pub fn set_fine_drag(&self, fine: bool) {
        self.fine_drag.store(fine, Ordering::Relaxed);
    }

    /// Whether this is a project from before 0.10.1, with Keytrack only with the trigger Note.
    pub fn keytrack_note_only(&self) -> bool {
        self.keytrack_note_only.load(Ordering::Relaxed)
    }

    /// From now on as a new instance, with every trigger (the window's button). Not to be undone.
    pub fn follow_every_trigger(&self) {
        self.keytrack_note_only.store(false, Ordering::Relaxed);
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
        self.pattern.set(&new.pattern);
        self.set_sequencer_panel(new.sequencer_panel);
        self.set_fine_drag(new.fine_drag);
        self.keytrack_note_only
            .store(new.keytrack_note_only, Ordering::Relaxed);
    }

    fn map<F: Fn(&State) -> R, R>(&self, f: F) -> R {
        f(&State {
            seed: self.seed(),
            pattern: self.pattern.get(),
            sequencer_panel: self.sequencer_panel(),
            fine_drag: self.fine_drag(),
            keytrack_note_only: self.keytrack_note_only(),
        })
    }
}

/// A seed no one can foresee: the standard library's hash keys, which come from the system's random
/// numbers. (Not on the audio thread.)
pub(crate) fn random_seed() -> u32 {
    RandomState::new().build_hasher().finish() as u32
}

impl Serialize for State {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Steps<'a> {
            gate: &'a [bool],
            cutoff: &'a [f32],
            mode: &'a [Option<f32>],
        }
        #[derive(Serialize)]
        struct Saved<'a> {
            version: u32,
            seed: u32,
            pattern: Steps<'a>,
            sequencer_panel: bool,
            keytrack_note_only: bool,
            fine_drag: bool,
        }
        Saved {
            version: STATE_VERSION,
            seed: self.seed,
            pattern: Steps {
                gate: &self.pattern.gates,
                cutoff: &self.pattern.cutoff,
                mode: &self.pattern.mode,
            },
            sequencer_panel: self.sequencer_panel,
            keytrack_note_only: self.keytrack_note_only,
            fine_drag: self.fine_drag,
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
    /// The state in `field`, as it is loaded, but only if all of it can be read: nothing in it is lost or
    /// becomes a default, and one of this version has every part. (For pasted settings,
    /// [`crate::settings`]; a project is loaded with what can be read.)
    pub fn read_strictly(field: &str) -> Option<State> {
        let map: Map<String, Value> = serde_json::from_str(field).ok()?;
        let version = map.get("version")?.as_u64()?;
        let state = State::from_map(map.clone());
        // (Through text, where an f32 is as short as it was saved.)
        let read: Map<String, Value> =
            serde_json::from_str(&serde_json::to_string(&state).ok()?).ok()?;
        let given = migrate(map, u32::try_from(version).ok()?);
        let kept = given
            .iter()
            .all(|(key, value)| key == "version" || read.get(key) == Some(value));
        let whole = version < STATE_VERSION as u64 || given.len() == read.len();
        (kept && whole).then_some(state)
    }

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
        read(
            &map,
            "sequencer_panel",
            &mut state.sequencer_panel,
            Value::as_bool,
        );
        read(
            &map,
            "keytrack_note_only",
            &mut state.keytrack_note_only,
            Value::as_bool,
        );
        read(&map, "fine_drag", &mut state.fine_drag, Value::as_bool);
        if let Some(Value::Object(pattern)) = map.get("pattern") {
            read_steps(pattern, "gate", &mut state.pattern.gates, Value::as_bool);
            read_steps(pattern, "cutoff", &mut state.pattern.cutoff, |v| {
                let octaves = v.as_f64()? as f32;
                Some(octaves.clamp(-MAX_OCTAVES, MAX_OCTAVES))
            });
            read_steps(pattern, "mode", &mut state.pattern.mode, |v| {
                Some(Some((v.as_f64()? as f32).clamp(0.0, 1.0)))
            });
        }
        state
    }
}

/// Overwrite each of the `steps` with the one saved, where that is present and readable.
fn read_steps<T>(
    map: &Map<String, Value>,
    key: &str,
    steps: &mut [T; STEPS],
    parse: impl Fn(&Value) -> Option<T>,
) {
    let saved = map.get(key).and_then(Value::as_array);
    for (step, value) in steps.iter_mut().zip(saved.into_iter().flatten()) {
        if let Some(value) = parse(value) {
            *step = value;
        }
    }
}

/// Convert an older saved state to the current field layout. Fields are then read leniently, so a
/// migration only has to deal with fields whose name or meaning changed. Versions 1 to 6 have no
/// fields, and the seed (version 7), the pattern (8), the panel (10), `keytrack_note_only` (12) and `fine_drag` (14) are read with
/// their defaults, an older project's, when they are missing: nothing to convert yet (the parameters are [`migrate_plugin_state`]'s). A change goes
/// here as `if version < 15 { … }`.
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

    /// The sequencer panel: saved, loaded into a plugin in use, and folded in where it isn't said.
    #[test]
    fn the_sequencer_panel_is_saved_and_loaded() {
        let saved = Saved::new_unit();
        assert!(!saved.sequencer_panel());
        for unfolded in [true, false] {
            saved.set_sequencer_panel(unfolded);
            let json = saved.map(|state| serde_json::to_string(state).unwrap());
            let other = Saved::new_unit();
            other.set_sequencer_panel(!unfolded);
            other.set(load(&json));
            assert_eq!(other.sequencer_panel(), unfolded);
        }
        for lost in [
            r#"{"version":9,"seed":5}"#,
            r#"{"version":10,"seed":5,"sequencer_panel":"x"}"#,
        ] {
            let state = load(lost);
            assert!(!state.sequencer_panel && state.seed == 5);
        }
    }

    /// Fine under Cutoff: saved, loaded into a plugin in use, and off where it isn't said.
    #[test]
    fn fine_is_saved_and_loaded() {
        let saved = Saved::new_unit();
        assert!(!saved.fine_drag());
        for fine in [true, false] {
            saved.set_fine_drag(fine);
            let json = saved.map(|state| serde_json::to_string(state).unwrap());
            let other = Saved::new_unit();
            other.set_fine_drag(!fine);
            other.set(load(&json));
            assert_eq!(other.fine_drag(), fine);
        }
        for old in [
            r#"{"version":13,"seed":5}"#,
            r#"{"version":15,"seed":5,"fine_drag":"x"}"#,
        ] {
            let state = load(old);
            assert!(!state.fine_drag && state.seed == 5);
        }
    }

    #[test]
    fn a_state_round_trips_with_its_version() {
        let json = serde_json::to_string(&State::default()).unwrap();
        let steps = |step: &str| format!("[{}]", [step; STEPS].join(","));
        let (gate, cutoff, mode) = (steps("false"), steps("0.0"), steps("null"));
        let pattern = format!(r#"{{"gate":{gate},"cutoff":{cutoff},"mode":{mode}}}"#);
        let want = format!(
            r#"{{"version":15,"seed":1,"pattern":{pattern},"sequencer_panel":false,"keytrack_note_only":true,"fine_drag":false}}"#
        );
        assert_eq!(json, want);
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

    // Semla 0.6.0 (version 7): everything kept, the seed too, Seq off and an empty pattern.
    fixture_test!(version_7_ota_gets_the_sequencer, "version7-ota-vintage", 7);
    fixture_test!(version_7_clean_gets_the_sequencer, "version7-clean", 7);
    fixture_test!(
        version_7_audio_noise_4x_gets_the_sequencer,
        "version7-audio-noise-4x",
        7
    );

    // Semla 0.7.0 (version 8): everything kept, the pattern too; the latest note, no glide.
    fixture_test!(version_8_ota_gets_the_glide, "version8-ota-keytrack", 8);
    fixture_test!(version_8_clean_gets_the_glide, "version8-clean-legato", 8);
    fixture_test!(version_8_seq_at_4x_gets_the_glide, "version8-seq-4x", 8);

    // Semla 0.8.0 (version 9): everything kept, and every note glides.
    fixture_test!(version_9_ota_glides_always, "version9-ota-low-glide", 9);
    fixture_test!(
        version_9_clean_glides_always,
        "version9-clean-legato-glide",
        9
    );
    fixture_test!(version_9_seq_at_4x_glides_always, "version9-seq-high-4x", 9);

    // Semla 0.9.0 (version 10): everything kept, the unfolded panel too, and Low Cut and Tone out of the way.
    fixture_test!(version_10_ota_gets_tone, "version10-ota-notch-pad", 10);
    fixture_test!(version_10_clean_gets_tone, "version10-clean-1x-seq", 10);
    fixture_test!(
        version_10_bp_at_4x_gets_tone,
        "version10-bp-audio-noise-4x",
        10
    );

    // Semla 0.10.0 (version 11): everything kept, and Keytrack with the trigger Note only.
    fixture_test!(
        version_11_audio_keeps_its_silent_keytrack,
        "version11-ota-audio-keytrack",
        11
    );
    fixture_test!(
        version_11_seq_keeps_its_silent_keytrack,
        "version11-clean-1x-seq-keytrack",
        11
    );
    fixture_test!(version_11_note_at_4x_is_kept, "version11-note-tone-4x", 11);

    // Semla 0.11.3 (version 14): everything kept, Cutoff Fine and the switch Fine too; Asymmetry is 0.
    fixture_test!(version_14_ladder_is_kept, "version14-ota-ladder", 14);
    fixture_test!(version_14_clean_is_kept, "version14-clean-1x-seq", 14);
    fixture_test!(
        version_14_bp_at_4x_is_kept,
        "version14-bp-audio-noise-4x",
        14
    );

    // Semla 0.10.1 (version 12): everything kept, `keytrack_note_only` too, and Tone is Clean.
    fixture_test!(version_12_ota_keeps_its_tone, "version12-ota-tone-24", 12);
    fixture_test!(
        version_12_clean_keeps_its_tone,
        "version12-clean-1x-seq",
        12
    );
    fixture_test!(
        version_12_old_keytrack_is_kept,
        "version12-audio-old-keytrack-4x",
        12
    );

    // Semla 0.11.2 (version 13): everything kept, and Fine is off.
    fixture_test!(version_13_ladder_is_kept, "version13-ota-ladder", 13);
    fixture_test!(version_13_clean_is_kept, "version13-clean-1x-seq", 13);
    fixture_test!(
        version_13_bp_at_4x_is_kept,
        "version13-bp-audio-noise-4x",
        13
    );

    /// Only a state that says so has Keytrack with every trigger: an older one, or one that can't be
    /// read, doesn't.
    #[test]
    fn keytrack_note_only_is_saved_and_loaded() {
        let new = Saved::new_unit();
        assert!(!new.keytrack_note_only());
        for old in [
            r#"{"version":11}"#,
            r#"{"version":12}"#,
            "{}",
            "null",
            r#"{"version":12,"keytrack_note_only":0}"#,
        ] {
            assert!(load(old).keytrack_note_only, "{old}");
        }
        for note_only in [false, true] {
            let state = State {
                keytrack_note_only: note_only,
                ..State::default()
            };
            new.set(state.clone());
            let json = new.map(|state| serde_json::to_string(state).unwrap());
            assert_eq!(load(&json), state);
        }
    }

    /// A pattern is saved and comes back step by step, as it was; steps that can't be read are empty,
    /// the others as saved, and values out of range are held to it.
    #[test]
    fn the_pattern_is_saved_and_loaded() {
        let pattern = Pattern {
            gates: std::array::from_fn(|i| i % 3 == 0),
            cutoff: std::array::from_fn(|i| i as f32 * 0.5 - 3.75),
            mode: std::array::from_fn(|i| (i % 4 != 1).then_some(i as f32 * 0.05)),
        };
        let saved = Saved::new_unit();
        saved.pattern().set(&pattern);
        assert_eq!(saved.pattern().get(), pattern);
        let json = saved.map(|state| serde_json::to_string(state).unwrap());
        let other = Saved::new_unit();
        other.set(load(&json));
        assert_eq!(other.pattern().get(), pattern);
        assert_eq!(other.seed(), saved.seed());
        // One step at a time, as the window does it.
        other.pattern().set_gate(1, true);
        other.pattern().set_cutoff(2, -9.0);
        other.pattern().set_mode(0, None);
        other.pattern().set_mode(1, Some(0.5));
        let edited = other.pattern().get();
        assert_eq!((edited.gates[1], edited.cutoff[2]), (true, -4.0));
        assert_eq!((edited.mode[0], edited.mode[1]), (None, Some(0.5)));
        assert_eq!(edited.cutoff[3..], pattern.cutoff[3..]);

        let half = load(
            r#"{"version":8,"seed":5,"pattern":{"gate":[true,"x",true],"cutoff":[9,null,-1.5],
                "mode":[0.5,-1,"y",2],"colour":"red"}}"#,
        );
        assert_eq!(half.seed, 5);
        let mut want = Pattern::default();
        (want.gates[0], want.gates[2]) = (true, true);
        (want.cutoff[0], want.cutoff[2]) = (4.0, -1.5);
        want.mode[..4].copy_from_slice(&[Some(0.5), Some(0.0), None, Some(1.0)]);
        assert_eq!(half.pattern, want);
        for lost in ["null", "[]", "7", r#"{"gate":{}}"#] {
            let json = format!(r#"{{"version":8,"seed":5,"pattern":{lost}}}"#);
            assert_eq!(load(&json).pattern, Pattern::default(), "{lost}");
        }
    }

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
            "env_amount":{"f32":3.0},"vintage":{"f32":0.5},"seq_on":{"bool":true},
            "glide_mode":{"string":"legato"},"tone":{"f32":3.5},
            "tone_model":{"string":"ladder"}},"fields":{"state":"{\"version\":15,\"seed\":99}"}}"#;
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
        assert_eq!(params["seq_on"]["bool"], true);
        assert!(params.get("seq_length").is_none());
        assert_eq!(params["glide_mode"]["string"], "legato");
        assert!(params.get("glide").is_none());
        assert_eq!(params["tone"]["f32"], 3.5);
        assert!(params.get("slope").is_none());
        assert!(params.get("low_cut").is_none());
        assert_eq!(params["tone_model"]["string"], "ladder");
        assert!(params.get("tone_res").is_none());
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
