use super::*;
use crate::knob::{id_of, knob, Look};
use crate::preview::{NoHost, GESTURES, SET};
use crate::SemlaParams;
use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use nih_plug::prelude::{FloatParam, ParamSetter};

/// What `text` sets `param` to, as the parameter's own value.
fn plain<P: Param>(param: &P, text: &str) -> Option<P::Plain> {
    read(param, text).map(|value| param.preview_plain(value))
}

fn assert_reads(param: &FloatParam, text: &str, want: f32) {
    let got = plain(param, text).unwrap_or_else(|| panic!("{}: {text:?} isn't read", param.name()));
    assert!(
        (got - want).abs() <= 1e-4 * want.abs().max(0.01),
        "{}: {text:?} is {got}, not {want}",
        param.name()
    );
}

#[test]
fn values_are_read_with_and_without_units_and_with_dot_or_comma() {
    let p = SemlaParams::default();
    for (text, hz) in [
        ("250", 250.0),
        ("250 Hz", 250.0),
        ("250hz", 250.0),
        ("  250   HZ ", 250.0),
        ("1.2k", 1200.0),
        ("1,2k", 1200.0),
        ("1.2 K", 1200.0),
        ("1,2 kHz", 1200.0),
        ("1.2khz", 1200.0),
        ("440,5", 440.5),
        ("+300", 300.0),
        // Note names, which the parameter's own conversion reads.
        ("A4", 440.0),
    ] {
        assert_reads(&p.cutoff, text, hz);
        assert_reads(&p.low_cut, text, hz.min(1000.0).log10());
        assert_reads(&p.tone, text, hz.log10());
    }
    for (text, db) in [
        ("-3 dB", -3.0),
        ("-3dB", -3.0),
        ("-3", -3.0),
        ("−3 db", -3.0),
        ("-2,5", -2.5),
        ("+6 dB", 6.0),
        ("0", 0.0),
    ] {
        assert_reads(&p.output, text, db);
    }
    for (text, part) in [("50 %", 0.5), ("50%", 0.5), ("50", 0.5), ("12,5 %", 0.125)] {
        for param in [
            &p.mix,
            &p.noise,
            &p.vintage,
            &p.bass_comp,
            &p.env_sustain,
            &p.env_velocity,
            &p.keytrack,
            &p.seq_cutoff_depth,
            &p.seq_mode_depth,
            &p.seq_smooth,
            &p.seq_gate_length,
        ] {
            assert_reads(param, text, part);
        }
    }
    assert_reads(&p.seq_swing, "66,7 %", 0.667);
    for text in ["0.7", "0,7", ".7", ",7"] {
        assert_reads(&p.resonance, text, 0.7);
        assert_reads(&p.tone_res, text, 0.7);
        assert_reads(&p.mode, text, 0.7);
    }
    for (text, mode) in [("lp", 0.0), ("Notch", 0.5), ("HP", 1.0)] {
        assert_reads(&p.mode, text, mode);
    }
    assert_reads(&p.character, "1,75", 1.75);
    for (text, seconds) in [
        ("250", 0.25_f32),
        ("250 ms", 0.25),
        ("1,2 s", 1.2),
        ("1.2s", 1.2),
    ] {
        assert_reads(&p.env_attack, text, seconds.log10());
        assert_reads(&p.env_decay, text, seconds.log10());
        assert_reads(&p.env_release, text, seconds.log10());
        assert_reads(&p.env_hold, text, seconds);
        assert_reads(&p.glide, text, seconds.min(1.0));
    }
    for (text, octaves) in [("4 oct", 4.0), ("-1,25", -1.25), ("+2oct", 2.0)] {
        assert_reads(&p.env_amount, text, octaves);
    }
    assert_reads(&p.env_threshold, "-30 dB", -30.0);
    for (text, steps) in [("12", 12), (" 7 ", 7), ("8.0", 8), ("8,4", 8)] {
        assert_eq!(plain(&p.seq_length, text), Some(steps), "{text}");
    }
}

#[test]
fn values_outside_the_range_are_its_ends() {
    let p = SemlaParams::default();
    for (param, text, value) in [
        (&p.cutoff, "5", 0.0),
        (&p.cutoff, "0", 0.0),
        (&p.cutoff, "-100 Hz", 0.0),
        (&p.cutoff, "50 kHz", 1.0),
        (&p.low_cut, "0", 0.0),
        (&p.low_cut, "-5", 0.0),
        (&p.low_cut, "2 kHz", 1.0),
        (&p.tone, "20", 0.0),
        (&p.tone, "99k", 1.0),
        (&p.output, "-90 dB", 0.0),
        (&p.output, "40", 1.0),
        (&p.mix, "150 %", 1.0),
        (&p.mix, "-1", 0.0),
        (&p.seq_swing, "10", 0.0),
        (&p.env_attack, "0", 0.0),
        (&p.env_attack, "-1", 0.0),
        (&p.env_decay, "60 s", 1.0),
        (&p.env_hold, "-1 ms", 0.0),
        (&p.env_amount, "-20", 0.0),
        (&p.cutoff, "999999999999999999999999999999999999999999", 1.0),
    ] {
        assert_eq!(read(param, text), Some(value), "{} {text}", param.name());
    }
    for (text, steps) in [("0", 1), ("-4", 1), ("17", 16), ("99999999999", 16)] {
        assert_eq!(plain(&p.seq_length, text), Some(steps), "{text}");
    }
}

#[test]
fn what_is_no_value_is_not_read() {
    let p = SemlaParams::default();
    for text in [
        "",
        " ",
        "-",
        ".",
        ",",
        "abc",
        "12abc",
        "1.2.3",
        "1.000,5",
        "1 000",
        "1e3",
        "inf",
        "-inf",
        "NaN",
        "nan %",
        "infinity",
        "--3",
        "Hz",
        "å",
        "å4",
        "é",
        "5 å",
        "€€€",
    ] {
        for param in [
            &p.cutoff,
            &p.low_cut,
            &p.output,
            &p.mix,
            &p.resonance,
            &p.mode,
            &p.env_attack,
            &p.env_hold,
            &p.env_amount,
        ] {
            assert_eq!(read(param, text), None, "{} {text:?}", param.name());
        }
        assert_eq!(read(&p.seq_length, text), None, "{text:?}");
    }
    // Another parameter's unit.
    for (param, text) in [
        (&p.cutoff, "50 %"),
        (&p.cutoff, "3 dB"),
        (&p.cutoff, "5 ms"),
        (&p.output, "3 Hz"),
        (&p.mix, "3 dB"),
        (&p.resonance, "70 %"),
        (&p.env_attack, "1.2k"),
    ] {
        assert_eq!(read(param, text), None, "{} {text}", param.name());
    }
}

/// Every value shown is read back as (about) itself.
#[test]
fn a_shown_value_is_read() {
    fn check<P: Param>(param: &P) {
        for i in 0..=100 {
            let normalized = param.preview_normalized(param.preview_plain(i as f32 / 100.0));
            let shown = param.normalized_value_to_string(normalized, true);
            let read = read(param, &shown).unwrap_or_else(|| panic!("{shown:?} isn't read"));
            assert_eq!(param.normalized_value_to_string(read, true), shown);
        }
    }
    let p = SemlaParams::default();
    check(&p.cutoff);
    check(&p.low_cut);
    check(&p.tone);
    check(&p.output);
    check(&p.mix);
    check(&p.mode);
    check(&p.resonance);
    check(&p.character);
    check(&p.env_amount);
    check(&p.seq_swing);
    check(&p.seq_length);
}

/// One knob, Cutoff at 1 kHz, in a window.
struct Window {
    ctx: egui::Context,
    params: SemlaParams,
    look: Look,
    time: f64,
}

const RECT: Rect = Rect::from_min_max(Pos2::new(20.0, 20.0), Pos2::new(80.0, 120.0));
const ELSEWHERE: Pos2 = Pos2::new(180.0, 180.0);

impl Window {
    fn new() -> Self {
        let mut window = Window {
            ctx: egui::Context::default(),
            params: SemlaParams::default(),
            look: Look::default(),
            time: 0.0,
        };
        window.frame(vec![]);
        window.frame(vec![]);
        window.gestures();
        window
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.02;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(200.0))),
            events,
            time: Some(self.time),
            ..Default::default()
        };
        let setter = ParamSetter::new(&NoHost);
        let (cutoff, look) = (&self.params.cutoff, self.look);
        let _ = self.ctx.run(input, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    knob(ui, RECT, 1.0, "Cutoff", cutoff, &setter, look)
                });
        });
    }

    fn press(&mut self, pos: Pos2, pressed: bool, modifiers: Modifiers) {
        self.frame(vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers,
            },
        ]);
    }

    fn click(&mut self, pos: Pos2, modifiers: Modifiers) {
        self.press(pos, true, modifiers);
        self.press(pos, false, modifiers);
        self.frame(vec![]);
    }

    fn key(&mut self, key: Key) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }
    }

    fn text(&mut self, text: &str) {
        for c in text.chars() {
            self.frame(vec![Event::Text(c.to_string())]);
        }
    }

    fn knob(&self) -> Pos2 {
        let response = self.ctx.read_response(id_of("Cutoff"));
        response.expect("drawn").rect.center()
    }

    fn value(&self) -> Pos2 {
        let id = Id::new(("knob value", "Cutoff"));
        self.ctx.read_response(id).expect("drawn").rect.center()
    }

    fn is_open(&self) -> bool {
        is_open(&self.ctx, id_of("Cutoff"))
    }

    fn is_blinking(&self) -> bool {
        let id = blink_id(id_of("Cutoff"));
        self.ctx.data(|data| data.get_temp::<f64>(id).is_some())
    }

    /// The gestures since the last call, and the frequencies set.
    fn gestures(&self) -> (Vec<&'static str>, Vec<f32>) {
        let gestures = GESTURES.with(|g| std::mem::take(&mut *g.borrow_mut()));
        let set = SET.with(|set| std::mem::take(&mut *set.borrow_mut()));
        (
            gestures.into_iter().map(|(what, _)| what).collect(),
            set.into_iter()
                .map(|(_, value)| self.params.cutoff.preview_plain(value).round())
                .collect(),
        )
    }
}

const NOTHING: (Vec<&str>, Vec<f32>) = (vec![], vec![]);

fn one_gesture(hz: f32) -> (Vec<&'static str>, Vec<f32>) {
    (vec!["begin", "set", "end"], vec![hz])
}

#[test]
fn alt_click_or_a_double_click_on_the_value_opens_the_field_and_enter_sets_it() {
    let mut w = Window::new();
    w.click(w.knob(), Modifiers::NONE);
    assert!(!w.is_open(), "a plain click");
    w.time += 1.0;
    w.click(w.knob(), Modifiers::ALT);
    assert!(w.is_open(), "Alt+click");
    assert_eq!(w.gestures(), NOTHING);
    // (The value there was is selected: typing replaces it.)
    w.text("1,2 kHz");
    assert_eq!(w.gestures(), NOTHING, "nothing while typing");
    w.key(Key::Enter);
    assert_eq!(w.gestures(), one_gesture(1200.0));
    assert!(!w.is_open());

    w.time += 1.0;
    w.click(w.value(), Modifiers::NONE);
    assert!(!w.is_open(), "one click on the value");
    w.click(w.value(), Modifiers::NONE);
    assert!(w.is_open(), "a double click on the value");
    w.text("250");
    w.key(Key::Enter);
    assert_eq!(w.gestures(), one_gesture(250.0));
}

/// Alt let go before the button still counts.
#[test]
fn alt_counts_when_the_button_goes_down() {
    let mut w = Window::new();
    w.press(w.knob(), true, Modifiers::ALT);
    w.press(w.knob(), false, Modifiers::NONE);
    w.frame(vec![]);
    assert!(w.is_open());
}

#[test]
fn a_double_click_on_the_knob_still_resets_it() {
    let mut w = Window::new();
    w.click(w.knob(), Modifiers::NONE);
    w.click(w.knob(), Modifiers::NONE);
    assert!(!w.is_open());
    assert_eq!(w.gestures(), one_gesture(1000.0));
    // With Alt it doesn't: the field is there.
    w.time += 1.0;
    w.click(w.knob(), Modifiers::ALT);
    w.click(w.knob(), Modifiers::ALT);
    assert!(w.is_open());
    assert_eq!(w.gestures(), NOTHING);
}

#[test]
fn esc_changes_nothing() {
    let mut w = Window::new();
    w.click(w.knob(), Modifiers::ALT);
    w.text("250");
    w.key(Key::Escape);
    assert!(!w.is_open());
    w.click(ELSEWHERE, Modifiers::NONE);
    assert_eq!(w.gestures(), NOTHING);
    assert!(!w.is_blinking());
}

#[test]
fn a_click_elsewhere_sets_it() {
    let mut w = Window::new();
    w.click(w.knob(), Modifiers::ALT);
    w.text("250");
    w.click(ELSEWHERE, Modifiers::NONE);
    assert!(!w.is_open());
    assert_eq!(w.gestures(), one_gesture(250.0));
}

/// The text it opened with may be a rounded value: left alone, it changes nothing.
#[test]
fn a_text_left_alone_changes_nothing() {
    let mut w = Window::new();
    w.click(w.knob(), Modifiers::ALT);
    w.key(Key::Enter);
    assert!(!w.is_open());
    w.click(w.knob(), Modifiers::ALT);
    w.click(ELSEWHERE, Modifiers::NONE);
    assert!(!w.is_open());
    assert_eq!(w.gestures(), NOTHING);
}

#[test]
fn an_invalid_text_blinks_and_changes_nothing() {
    let mut w = Window::new();
    w.click(w.knob(), Modifiers::ALT);
    w.text("abc");
    w.key(Key::Enter);
    assert!(w.is_open(), "it stays, to try again");
    assert!(w.is_blinking());
    assert_eq!(w.gestures(), NOTHING);
    w.time += 1.0;
    w.frame(vec![]);
    assert!(!w.is_blinking(), "only briefly");
    // (The text is selected again.)
    w.text("300");
    w.key(Key::Enter);
    assert_eq!(w.gestures(), one_gesture(300.0));

    w.click(w.knob(), Modifiers::ALT);
    w.text("abc");
    w.click(ELSEWHERE, Modifiers::NONE);
    assert!(!w.is_open(), "a click elsewhere closes it");
    assert!(w.is_blinking());
    assert_eq!(w.gestures(), NOTHING);
}

#[test]
fn a_knob_that_is_off_has_no_field() {
    let mut w = Window::new();
    w.click(w.knob(), Modifiers::ALT);
    w.text("250");
    w.look.enabled = false;
    w.frame(vec![]);
    assert!(!w.is_open(), "switched off while typing");
    w.click(w.knob(), Modifiers::ALT);
    w.click(w.value(), Modifiers::NONE);
    w.click(w.value(), Modifiers::NONE);
    assert!(!w.is_open());
    assert_eq!(w.gestures(), NOTHING);
}
