use super::super::tests::{at_rest, frame_with, size_for};
use super::super::*;
use super::{clear, octaves_at, randomize, Row};
use crate::i18n::t;
use crate::sequencer::{Pattern, STEPS};
use nih_plug::prelude::BoolParam;

/// The window with the sequencer unfolded, and a pointer in it.
struct Window {
    ctx: egui::Context,
    params: SemlaParams,
    scope: Scope,
    editor_ui: EditorUi,
    time: f64,
    size: (u32, u32),
}

impl Window {
    fn new(params: SemlaParams) -> Window {
        let ctx = egui::Context::default();
        ctx.set_fonts(super::super::fonts());
        let mut window = Window {
            ctx,
            params,
            scope: Scope::default(),
            editor_ui: EditorUi {
                sequencer: true,
                ..EditorUi::default()
            },
            time: 0.0,
            size: size_for(true),
        };
        window.params.state.set_sequencer_panel(true);
        window.frame(vec![]);
        window.resize(window.size);
        window
    }

    fn frame(&mut self, events: Vec<egui::Event>) {
        self.time += 0.02;
        frame_with(
            &self.ctx,
            &self.params,
            &self.scope,
            KIND,
            Vec2::new(self.size.0 as f32, self.size.1 as f32),
            (events, self.time),
            at_rest(),
            &mut self.editor_ui,
        );
    }

    /// The host has made the window this size.
    fn resize(&mut self, size: (u32, u32)) {
        self.size = size;
        let state = Arc::into_inner(EguiState::from_size(size.0, size.1)).unwrap();
        PersistentField::set(&self.params.editor_state, state);
        let actual = Vec2::new(size.0 as f32, size.1 as f32);
        follow_size(&self.params, &mut self.editor_ui, actual);
        // (Two: egui remembers what was in the frame before.)
        self.frame(vec![]);
        self.frame(vec![]);
    }

    fn rect(&self, id: Id) -> Rect {
        self.ctx.read_response(id).expect("drawn").rect
    }

    fn row(&self, row: &str) -> Rect {
        self.rect(Id::new(("help", ("seq-row", row))))
    }

    /// The middle of a step, `up` (0–1) of the way up its row.
    fn step(&self, row: &str, step: usize, up: f32) -> Pos2 {
        let rect = self.row(row);
        let column = super::column(rect, 1.0, step);
        Pos2::new(column.center().x, rect.bottom() - up * rect.height())
    }

    /// Press at the first place, move through the others one picture at a time, let go.
    fn drag(&mut self, places: &[Pos2]) {
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let first = places[0];
        self.frame(vec![egui::Event::PointerMoved(first), button(first, true)]);
        for &pos in &places[1..] {
            self.frame(vec![egui::Event::PointerMoved(pos)]);
        }
        self.frame(vec![button(*places.last().unwrap(), false)]);
        self.frame(vec![]);
    }

    fn click(&mut self, id: Id) {
        let pos = self.rect(id).center();
        self.drag(&[pos]);
        self.time += 1.0;
    }

    fn pattern(&self) -> Pattern {
        self.params.state.pattern().get()
    }

    fn gates(&self) -> Vec<usize> {
        let gates = self.pattern().gates;
        (0..STEPS).filter(|&i| gates[i]).collect()
    }
}

/// A click lights a gate or puts it out; a drag does the same to every step it passes, however fast,
/// and stays in its row.
#[test]
fn gates_are_clicked_and_dragged() {
    let mut window = Window::new(SemlaParams::default());
    let at = window.step("Gate", 3, 0.5);
    window.drag(&[at]);
    assert_eq!(window.gates(), [3]);
    // From step 0 (off) to step 9, in one move, out over the Cutoff row.
    let (from, to) = (window.step("Gate", 0, 0.5), window.step("Cutoff", 9, 0.5));
    window.drag(&[from, to]);
    assert_eq!(window.gates(), (0..10).collect::<Vec<_>>());
    assert_eq!(window.pattern().cutoff, [0.0; STEPS]);
    // From a lit one: out.
    let (from, to) = (window.step("Gate", 8, 0.5), window.step("Gate", 2, 0.5));
    window.drag(&[from, to]);
    assert_eq!(window.gates(), [0, 1, 9]);
}

/// The bars follow the pointer, across steps too; a double click takes one back to nothing.
#[test]
fn bars_are_drawn_and_double_clicked_away() {
    let mut window = Window::new(SemlaParams::default());
    // The top, the middle, and the bottom.
    for (step, up, octaves) in [(0, 1.0, 4.0), (1, 0.75, 2.0), (2, 0.5, 0.0), (3, 0.0, -4.0)] {
        let place =
            window.step("Cutoff", step, up) + Vec2::new(0.0, if up == 1.0 { 0.1 } else { -0.1 });
        window.drag(&[place]);
        assert_eq!(window.pattern().cutoff[step], octaves, "step {step}");
    }
    // Two octaves are 2, not 1.9999999: every twelfth semitone is exact.
    let rect = window.row("Cutoff");
    for octave in -4..=4 {
        let y = rect.center().y - octave as f32 / 8.0 * rect.height();
        assert_eq!(octaves_at(rect, y), octave as f32);
    }
    // A straight line of Mode from LP to HP over the whole row, in one move.
    let (from, to) = (
        window.step("Mode", 0, 0.001),
        window.step("Mode", 15, 0.999),
    );
    window.drag(&[from, to]);
    let mode = window.pattern().mode.map(|mode| mode.expect("set"));
    assert_eq!((mode[0], mode[15]), (0.0, 1.0));
    assert!(mode.windows(2).all(|m| m[1] > m[0]), "{mode:?}");
    assert!(window.gates().is_empty());
    // A double click.
    for (row, step) in [("Cutoff", 0), ("Mode", 15)] {
        window.time += 1.0;
        let place = window.step(row, step, 0.7);
        window.drag(&[place]);
        window.drag(&[place]);
    }
    assert_eq!(window.pattern().cutoff[0], 0.0);
    assert_eq!(window.pattern().mode[15], None);
    assert_eq!(window.pattern().cutoff[1], 2.0);
}

/// Clear and Random change their own row, and no parameter.
#[test]
fn clear_and_random_change_their_own_row() {
    let mut window = Window::new(SemlaParams::default());
    crate::preview::SET.with(|set| set.borrow_mut().clear());
    let empty = Pattern::default();
    for row in ["Gate", "Cutoff", "Mode"] {
        let others = |pattern: Pattern| {
            let mut pattern = pattern;
            match row {
                "Gate" => pattern.gates = empty.gates,
                "Cutoff" => pattern.cutoff = empty.cutoff,
                _ => pattern.mode = empty.mode,
            }
            pattern
        };
        let before = window.pattern();
        window.click(Id::new(("seq-random", row)));
        let random = window.pattern();
        assert_ne!(random, before, "{row}");
        assert_eq!(others(random), others(before), "{row}");
        window.click(Id::new(("seq-clear", row)));
        assert_eq!(window.pattern(), others(random), "{row}");
        window.click(Id::new(("seq-random", row)));
    }
    assert!(crate::preview::SET.with(|set| set.borrow().is_empty()));
    // What Random gives: whole semitones within ±2 octaves, all of Mode, about half the gates.
    let params = SemlaParams::default();
    let pattern = params.state.pattern();
    let (mut lit, mut low, mut high) = (0, 1.0_f32, 0.0_f32);
    for seed in 0..200 {
        for row in Row::ALL {
            randomize(pattern, row, seed);
        }
        let steps = pattern.get();
        lit += steps.gates.iter().filter(|&&on| on).count();
        for (octaves, mode) in steps.cutoff.iter().zip(steps.mode) {
            assert!(
                octaves.abs() <= 2.0 && (octaves * 12.0 - (octaves * 12.0).round()).abs() < 1e-4
            );
            let mode = mode.unwrap();
            (low, high) = (low.min(mode), high.max(mode));
        }
    }
    assert!((1400..1800).contains(&lit), "{lit} of 3200");
    assert_eq!((low, high), (0.0, 1.0));
    for row in Row::ALL {
        clear(pattern, row);
    }
    assert_eq!(pattern.get(), empty);
}

/// Seq and the Rate set their parameters, and every control has its tip.
#[test]
fn seq_and_the_rate_set_their_parameters() {
    let mut window = Window::new(SemlaParams::default());
    crate::preview::SET.with(|set| set.borrow_mut().clear());
    window.click(Id::new("seq-on"));
    window.click(Id::new(("seq-rate", 0)));
    window.click(Id::new(("seq-rate", 5)));
    let set = crate::preview::SET.with(|set| set.borrow().clone());
    assert_eq!(
        set,
        [
            ("Seq On".to_owned(), 1.0),
            ("Seq Rate".to_owned(), 0.0),
            ("Seq Rate".to_owned(), 1.0)
        ]
    );
    for id in [
        "seq-on",
        "Length",
        "Swing",
        "Gate Length",
        "Cutoff Depth",
        "Mode Depth",
        "Smooth",
    ] {
        assert!(
            window.ctx.read_response(Id::new(("help", id))).is_some(),
            "{id}"
        );
    }
    for row in ["Gate", "Cutoff", "Mode"] {
        for id in ["seq-row", "seq-clear", "seq-random"] {
            window.rect(Id::new(("help", (id, row))));
        }
    }
}

/// The button folds the sequencer in and out and asks for the window's size, with everything else
/// where it was, the response and the scope too; it shows that Seq is on either way; and it sets no
/// parameter.
#[test]
fn the_button_folds_the_sequencer() {
    let params = SemlaParams {
        seq_on: BoolParam::new("Seq On", true),
        ..SemlaParams::default()
    };
    let mut window = Window::new(params);
    crate::preview::SET.with(|set| set.borrow_mut().clear());
    let others = [
        Id::new(("knob", "Cutoff")),
        Id::new(("knob", "Attack")),
        Id::new(("help", "scope")),
        Id::new(("help", "response")),
        Id::new("sequencer-panel"),
        Id::new(("language", "SV")),
    ];
    let places = |window: &Window| others.map(|id| window.rect(id));
    let before = places(&window);
    let right = before.iter().map(|rect| rect.right()).fold(0.0, f32::max);
    assert!(right <= 860.0 - 12.0 && window.row("Gate").left() > 860.0);

    window.click(Id::new("sequencer-panel"));
    assert!(!window.params.state.sequencer_panel());
    assert_eq!(window.editor_ui.asked, Some((860, 560)));
    // (Drawn so when the window has the size.)
    assert!(window.editor_ui.sequencer);
    window.resize((860, 560));
    assert!(!window.editor_ui.sequencer && window.ctx.read_response(Id::new("seq-on")).is_none());
    assert_eq!(places(&window), before);

    window.click(Id::new("sequencer-panel"));
    assert_eq!(window.editor_ui.asked, Some((1296, 560)));
    window.resize((1296, 560));
    assert!(window.editor_ui.sequencer);
    assert_eq!(places(&window), before);
    assert!(crate::preview::SET.with(|set| set.borrow().is_empty()));
}

/// Folded out and in, the window is the size it was, to the pixel, at any size and shape; and the rest
/// keeps its scale.
#[test]
fn the_window_gets_its_size_back() {
    for width in (645..2600).step_by(7) {
        for height in (420..1700).step_by(13) {
            let wide = size_with((width, height), true);
            let size = |(w, h): (u32, u32)| Vec2::new(w as f32, h as f32);
            let scales =
                [((width, height), false), (wide, true)].map(|(w, on)| scale_of(size(w), on));
            assert!((scales[0] - scales[1]).abs() < 0.001, "{width} × {height}");
            assert_eq!(size_with(wide, false), (width, height));
        }
    }
    assert_eq!(size_with((860, 560), true), (1296, 560));
    assert_eq!(size_with((645, 420), true), (972, 420));
}

/// A host that says no: everything is drawn smaller, inside the window it is; folded in again, the
/// window isn't asked to shrink. And a size a preset brings is asked for, once.
#[test]
fn a_host_that_says_no_gets_a_smaller_picture() {
    let params = SemlaParams::default();
    let mut ui = EditorUi::default();
    let actual = Vec2::new(860.0, 560.0);
    follow_size(&params, &mut ui, actual);
    fold_sequencer(&params, &mut ui, true);
    // (The size stays.)
    follow_size(&params, &mut ui, actual);
    assert!(ui.sequencer && ui.squeezed);
    assert!((scale_of(actual, true) - 860.0 / 1296.0).abs() < 1e-6);
    fold_sequencer(&params, &mut ui, false);
    assert_eq!(ui.asked, None);
    follow_size(&params, &mut ui, actual);
    assert!(!ui.sequencer && !ui.squeezed);

    // A preset with it unfolded, in a window that never gets its size.
    let set = |size: (u32, u32)| {
        let size = Arc::into_inner(EguiState::from_size(size.0, size.1)).unwrap();
        PersistentField::set(&params.editor_state, size);
    };
    set((1296, 560));
    params.state.set_sequencer_panel(true);
    for _ in 0..GIVE_UP_FRAMES {
        assert!(!ui.sequencer);
        follow_size(&params, &mut ui, actual);
    }
    assert_eq!(params.editor_state.size(), (860, 560));
    follow_size(&params, &mut ui, actual);
    assert!(ui.sequencer);
}

/// The rows that do nothing now say so in their tips: the gates without the trigger Seq, Mode with
/// BP on.
#[test]
fn rows_that_do_nothing_say_so() {
    let seq = || EnumParam::new("Trigger", TriggerParam::Seq);
    for (params, row, tip) in [
        (SemlaParams::default(), "Gate", t().gate_row_off_tip),
        (SemlaParams::default(), "Mode", t().mode_row_tip),
        (
            SemlaParams {
                env_trigger: seq(),
                ..SemlaParams::default()
            },
            "Gate",
            t().gate_row_tip,
        ),
        (
            SemlaParams {
                bp: BoolParam::new("BP", true),
                ..SemlaParams::default()
            },
            "Mode",
            t().mode_row_bp_tip,
        ),
    ] {
        let mut window = Window::new(params);
        crate::help::set(true);
        let place = window.step(row, 5, 0.5);
        crate::help::take_shown();
        for _ in 0..2 {
            window.time += 1.0;
            window.frame(vec![egui::Event::PointerMoved(place)]);
        }
        let shown = crate::help::take_shown();
        assert!(
            !shown.is_empty() && shown.iter().all(|s| s == tip),
            "{row}: {shown:?}"
        );
    }
}
