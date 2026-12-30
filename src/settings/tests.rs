use super::*;
use crate::preview::{NoHost, GESTURES, SET};
use nih_plug::prelude::*;

/// Parameters off their defaults, as a knob sets them, and a state of their own.
fn changed() -> Box<SemlaParams> {
    let params = Box::new(SemlaParams {
        cutoff: crate::cutoff_param(440.5),
        cutoff_fine: crate::fine_param(-12.5),
        resonance: crate::resonance_param("Resonance", 0.73),
        asymmetry: crate::percent_param("Asymmetry", 0.35),
        low_cut: crate::low_cut_param(87.0),
        slope: EnumParam::new("Slope", SlopeParam::Db24),
        tone_model: EnumParam::new("Tone Model", ToneModelParam::Ladder),
        env_attack: crate::time_param("Attack", 0.012, 0.0005),
        env_hold: crate::hold_param(0.3),
        env_legato: BoolParam::new("Env Legato", true),
        seq_rate: EnumParam::new("Seq Rate", RateParam::EighthTriplet),
        seq_length: crate::length_param(11),
        ..SemlaParams::default()
    });
    let mut state = State {
        seed: 4_000_000_001,
        sequencer_panel: true,
        fine_drag: true,
        keytrack_note_only: true,
        ..State::default()
    };
    state.pattern.gates[3] = true;
    state.pattern.cutoff[5] = -7.0 / 12.0;
    state.pattern.mode[15] = Some(0.35);
    params.state.set(state);
    params
}

fn state_of(params: &SemlaParams) -> State {
    params.state.map(State::clone)
}

fn values(params: &SemlaParams) -> Vec<(String, f32)> {
    let map = params.param_map().into_iter();
    // SAFETY: the pointers are to `params`' own parameters.
    map.map(|(id, param, _)| (id, unsafe { param.unmodulated_plain_value() }))
        .collect()
}

#[test]
fn copied_settings_are_read_back_exactly() {
    let from = changed();
    let text = to_text(&from);
    assert!(
        text.starts_with("SEMLA-SETTINGS state-version 15\n{"),
        "{text}"
    );
    // (The window's size stays out of it.)
    assert!(!text.contains("editor-state") && text.len() < LONGEST / 8);
    for text in [
        text.clone(),
        format!("\u{feff}\n  {text}\n\n"),
        text.replace('\n', "\r\n"),
    ] {
        let to = Box::new(SemlaParams::default());
        let settings = read(&text, &to).expect("settings");
        assert_eq!(settings.params, values(&from));
        assert_eq!(settings.state, state_of(&from));
    }
}

/// One gesture for each parameter that differs, none for the others.
#[test]
fn the_host_gets_a_gesture_for_each_change() {
    let (from, to) = (changed(), Box::new(SemlaParams::default()));
    let settings = read(&to_text(&from), &to).unwrap();
    settings.set_params(&to, &NoHost);
    settings.set_state(&to);
    let gestures = GESTURES.with(|g| std::mem::take(&mut *g.borrow_mut()));
    assert_eq!(gestures.len(), 3 * 12, "{gestures:?}");
    for gesture in gestures.chunks(3) {
        let kinds: Vec<_> = gesture.iter().map(|(what, _)| *what).collect();
        assert_eq!(kinds, ["begin", "set", "end"]);
        assert!(gesture.iter().all(|(_, name)| *name == gesture[0].1));
    }
    let set = SET.with(|set| std::mem::take(&mut *set.borrow_mut()));
    assert!(set.contains(&("Env Legato".to_owned(), 1.0)));
    assert!(set.contains(&("Slope".to_owned(), 1.0)));
    // The panel is the window's to fold.
    let mut want = state_of(&from);
    want.sequencer_panel = false;
    assert_eq!(state_of(&to), want);
    // The same again changes nothing.
    let settings = read(&to_text(&from), &from).unwrap();
    settings.set_params(&from, &NoHost);
    assert!(GESTURES.with(|g| g.borrow().is_empty()));
}

/// Every value a knob or a host can have set is set again exactly.
#[test]
fn values_are_set_exactly() {
    let params = Box::new(SemlaParams::default());
    for (id, param, _) in params.param_map() {
        for i in 0..5000 {
            // SAFETY: the pointers are to `params`' own parameters.
            unsafe {
                let value = param.preview_plain((i as f32 * 0.618_034).fract());
                let again = param.preview_plain(normalized_for(param, value));
                assert_eq!(again, value, "{id}");
            }
        }
        // And any other, as a default, to within rounding.
        if let ParamPtr::FloatParam(_) = param {
            // SAFETY: as above.
            unsafe {
                let value = param.default_plain_value();
                let off = param.preview_plain(normalized_for(param, value)) - value;
                assert!(off.abs() <= 1.2e-7 * value.abs(), "{id}: {off}");
            }
        }
    }
}

#[test]
fn every_list_parameter_has_its_ids() {
    let params = Box::new(SemlaParams::default());
    for (id, param, _) in params.param_map() {
        if let ParamPtr::EnumParam(p) = param {
            // SAFETY: as above.
            let (count, now) = unsafe { ((*p).len(), (*p).unmodulated_plain_id()) };
            let ids = enum_ids(&id).expect(&id);
            assert_eq!(ids.len(), count, "{id}");
            assert!(ids.contains(&now.unwrap()), "{id}");
        } else {
            assert_eq!(enum_ids(&id), None);
        }
    }
}

fn refused(text: &str) -> Option<Refused> {
    read(text, &Box::new(SemlaParams::default())).err()
}

#[test]
fn what_is_not_settings_is_refused() {
    let json = to_text(&changed()).split_once('\n').unwrap().1.to_owned();
    for text in [
        "",
        " \n\t ",
        "å",
        "🎛",
        "\0",
        "{}",
        "null",
        "semla-settings state-version 15 {}",
        "SEMLA-SETTINGSÅ 15",
        "Hello SEMLA-SETTINGS state-version 15",
        &json,
        &"å".repeat(1_000_000),
        &" ".repeat(1_000_000),
        &"[".repeat(1_000_000),
    ] {
        let start: String = text.chars().take(30).collect();
        assert_eq!(refused(text), Some(Refused::NotSettings), "{start:?}");
    }
}

#[test]
fn damaged_settings_are_refused() {
    let text = to_text(&changed());
    assert_eq!(refused(&text), None);
    // Cut off anywhere (but for the last line's end), also in the middle of the header.
    for end in "SEMLA-SETTINGS".len()..text.trim_end().len() {
        assert_eq!(refused(&text[..end]), Some(Refused::Damaged), "{end}");
    }
    let with = |from: &str, to: &str| {
        assert!(text.contains(from), "{from}");
        text.replacen(from, to, 1)
    };
    let deep = format!(
        "SEMLA-SETTINGS state-version 15 {{\"a\":{}",
        "[".repeat(50_000)
    );
    for text in [
        with("state-version 15", "state-version"),
        with("state-version 15", "state-version x"),
        with("state-version 15", "state-version å"),
        with("state-version 15", "state-version -1"),
        with("state-version 15", "state-version 99999999999999999999"),
        with("state-version 15", "state-version 15 13"),
        with("state-version 15", "version 15"),
        // Another version than what follows.
        with("state-version 15", "state-version 13"),
        with("\\\"version\\\":15", "\\\"version\\\":12"),
        // A value of another kind, out of the range, or no number.
        with("\"cutoff\":{\"f32\":440.5}", "\"cutoff\":{\"f32\":\"å\"}"),
        with("\"cutoff\":{\"f32\":440.5}", "\"cutoff\":{\"i32\":440}"),
        with("\"cutoff\":{\"f32\":440.5}", "\"cutoff\":{\"f32\":1e999}"),
        with("\"cutoff\":{\"f32\":440.5}", "\"cutoff\":{\"f32\":1e30}"),
        with("\"cutoff\":{\"f32\":440.5}", "\"cutoff\":{\"f32\":-1}"),
        with("\"cutoff\":{\"f32\":440.5}", "\"cutoff\":{\"f32\":null}"),
        with("\"seq_length\":{\"i32\":11}", "\"seq_length\":{\"i32\":17}"),
        with(
            "\"seq_length\":{\"i32\":11}",
            "\"seq_length\":{\"i32\":-2147483648}",
        ),
        with("\"string\":\"ladder\"", "\"string\":\"lådder\""),
        // A parameter too few, and one that isn't.
        with("\"cutoff\":{\"f32\":440.5},", ""),
        with("\"cutoff\"", "\"cutöff\""),
        with("\"params\":{", "\"params\":{\"x\":{\"f32\":1},"),
        // The state: gone, or with a part of it that would become a default.
        with("\"state\":", "\"stat\":"),
        with("4000000001", "-1"),
        with("4000000001", "4294967296"),
        with("\\\"seed\\\":4000000001,", ""),
        with("\\\"seed\\\"", "\\\"sed\\\""),
        with("\\\"gate\\\":[false", "\\\"gate\\\":[0"),
        with("\\\"gate\\\":[false,", "\\\"gate\\\":["),
        with("\\\"gate\\\":[", "\\\"gate\\\":[true,"),
        with("0.35", "35"),
        with("\\\"sequencer_panel\\\":true", "\\\"sequencer_panel\\\":1"),
        with("\\\"fine_drag\\\":true", "\\\"fine_drag\\\":1"),
        with(",\\\"fine_drag\\\":true", ""),
        // Something after it, and far too much of anything.
        format!("{text}å"),
        format!("{text}{text}"),
        format!("{text}{}", " ".repeat(1_000_000)),
        format!("SEMLA-SETTINGS state-version 15 {}", "{".repeat(1_000_000)),
        deep,
    ] {
        let start: String = text.chars().take(60).collect();
        assert_eq!(refused(&text), Some(Refused::Damaged), "{start}");
    }
    for newer in ["16", "4294967295"] {
        let text = with("state-version 15", &format!("state-version {newer}"));
        assert_eq!(refused(&text), Some(Refused::Newer));
    }
}

/// One byte wrong anywhere never panics.
#[test]
fn no_byte_can_make_it_panic() {
    let text = to_text(&changed()).into_bytes();
    let params = Box::new(SemlaParams::default());
    for at in 0..text.len() {
        for byte in [b'\0', b'"', b'{', b'9', b'-', b'\\', 0xc3] {
            let mut text = text.clone();
            text[at] = byte;
            let _ = read(&String::from_utf8_lossy(&text), &params);
        }
    }
}

/// Every saved state there is, as settings copied by the version that saved it: the same as a project.
#[test]
fn older_settings_are_migrated_as_a_project() {
    let fixtures = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");
    let mut count = 0;
    for file in std::fs::read_dir(fixtures).unwrap() {
        let path = file.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        if !name.starts_with("state-") || name.contains(".expected") {
            continue;
        }
        let json = std::fs::read_to_string(&path).unwrap();
        let mut project: PluginState = serde_json::from_str(&json).unwrap();
        let version = saved_version(&project.fields["state"]);
        let params = Box::new(SemlaParams::default());
        let text = format!("SEMLA-SETTINGS state-version {version}\n{json}");
        let settings = read(&text, &params).unwrap_or_else(|why| panic!("{name}: {why:?}"));
        migrate_plugin_state(&mut project);
        assert_eq!(settings.params.len(), project.params.len());
        for (id, value) in &settings.params {
            match &project.params[id] {
                ParamValue::F32(want) => assert_eq!(value, want, "{name} {id}"),
                ParamValue::I32(want) => assert_eq!(*value, *want as f32, "{name} {id}"),
                ParamValue::Bool(want) => assert_eq!(*value > 0.5, *want, "{name} {id}"),
                ParamValue::String(want) => {
                    assert_eq!(enum_ids(id).unwrap()[*value as usize], want, "{name} {id}")
                }
            }
        }
        let want: State = serde_json::from_str(&project.fields["state"]).unwrap();
        assert_eq!(settings.state, want, "{name}");
        count += 1;
    }
    assert!(count >= 37, "{count}");
}
