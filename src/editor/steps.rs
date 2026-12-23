//! The SEQUENCER panel, to the right of everything else while it is unfolded: Seq and the Rate, the
//! knobs, and the grid of 16 steps with its three rows, Gate, Cutoff and Mode.
//!
//! The grid works as in the author's own sequencer Drumany (MIT, the same author): a press on a gate
//! decides whether the drag lights gates or puts them out, and every step the pointer passes gets the
//! same; a drag over the bars draws them at its height; between two pictures the pointer's way is a
//! straight line, so a fast drag skips no step. The step being played is framed, and steps past
//! Length are faded.

use super::{
    choices, corner_radius, EditorUi, KnobParam, BUTTON_FONT_SIZE, BUTTON_GAP_IN_ROW, BUTTON_HEIGHT,
};
use crate::i18n::t;
use crate::knob::{self, Look};
use crate::live::Snapshot;
use crate::sequencer::{Pattern, MAX_OCTAVES, STEPS};
use crate::state::SharedPattern;
use crate::theme::{BACKGROUND, BORDER, DIM_TEXT, FIELD, ORANGE_DIM, TEXT};
use crate::vintage::random;
use crate::{RateParam, SemlaParams, TriggerParam};
use nih_plug::prelude::ParamSetter;
use nih_plug_egui::egui::{
    self, Align2, Color32, FontId, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};

/// The Seq button's width, and the gap between it and the Rate's.
const SEQ_WIDTH: f32 = 44.0;
const SEQ_GAP: f32 = 12.0;
/// The gaps above and below the knobs.
const KNOB_GAP: f32 = 10.0;
/// The column with the rows' names and buttons.
const NAMES_WIDTH: f32 = 60.0;
const NAME_HEIGHT: f32 = 15.0;
const ROW_BUTTON_HEIGHT: f32 = 14.0;
const ROW_BUTTON_GAP: f32 = 2.0;
/// The rows: the gap between them, the Gate row's height, and the Cutoff row's share of the rest.
const ROW_GAP: f32 = 8.0;
const GATE_HEIGHT: f32 = NAME_HEIGHT + 2.0 * ROW_BUTTON_HEIGHT + ROW_BUTTON_GAP;
const CUTOFF_SHARE: f32 = 0.55;
/// Between the steps, and more between the groups of four.
const STEP_GAP: f32 = 2.0;
const GROUP_GAP: f32 = 4.0;
/// Every other group of four, a little lighter.
const FIELD_ALT: Color32 = Color32::from_rgb(0x3a, 0x3a, 0x3a);
/// The step being played.
const PLAYHEAD: Color32 = TEXT;
/// How much is left of the colour of steps past Length, and of a row that does nothing now.
const PAST_LENGTH: f32 = 0.35;
const UNUSED: f32 = 0.45;
/// How fine the bars are drawn: semitones, and twentieths of Mode.
const PER_OCTAVE: f32 = 12.0;
const PER_MODE: f32 = 20.0;
/// How far from nothing Random puts the Cutoff row, in octaves.
const RANDOM_OCTAVES: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Row {
    Gate,
    Cutoff,
    Mode,
}

impl Row {
    pub(super) const ALL: [Row; 3] = [Row::Gate, Row::Cutoff, Row::Mode];

    /// (As the parameters', the same in both languages.)
    fn name(self) -> &'static str {
        match self {
            Row::Gate => "Gate",
            Row::Cutoff => "Cutoff",
            Row::Mode => "Mode",
        }
    }
}

/// A drag in the grid: its row, where the pointer was last, and whether gates are lit or put out.
#[derive(Debug, Clone, Copy)]
pub(super) struct Drag {
    row: Row,
    last: Pos2,
    light: bool,
}

/// The grid's pointer: the drag there is, and the steps the last two presses were on (egui counts two
/// quick clicks anywhere as a double click; here they must be on the same step).
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Pointer {
    drag: Option<Drag>,
    presses: [Option<(Row, usize)>; 2],
}

/// The value at `y` in the Cutoff row `rect`: 0 in the middle, whole semitones.
fn octaves_at(rect: Rect, y: f32) -> f32 {
    let up = (rect.center().y - y) / (rect.height() / 2.0) * MAX_OCTAVES;
    ((up * PER_OCTAVE).round() / PER_OCTAVE).clamp(-MAX_OCTAVES, MAX_OCTAVES)
}

/// The value at `y` in the Mode row `rect`: 0 at the bottom, 1 at the top.
fn mode_at(rect: Rect, y: f32) -> f32 {
    let up = (rect.bottom() - y) / rect.height();
    ((up * PER_MODE).round() / PER_MODE).clamp(0.0, 1.0)
}

/// A step's value as text, while it is being drawn.
fn octaves_text(octaves: f32) -> String {
    format!("{octaves:+.2} oct").replace('-', "−")
}

fn mode_text(mode: f32) -> String {
    if mode <= 0.0 {
        "LP".to_owned()
    } else if mode >= 1.0 {
        "HP".to_owned()
    } else if (mode - 0.5).abs() < 0.001 {
        "Notch".to_owned()
    } else {
        format!("{mode:.2}")
    }
}

/// Empty a row.
pub(super) fn clear(pattern: &SharedPattern, row: Row) {
    let empty = Pattern::default();
    for step in 0..STEPS {
        match row {
            Row::Gate => pattern.set_gate(step, empty.gates[step]),
            Row::Cutoff => pattern.set_cutoff(step, empty.cutoff[step]),
            Row::Mode => pattern.set_mode(step, empty.mode[step]),
        }
    }
}

/// A row at random, from `seed`: half of the gates, whole semitones within ±2 octaves, any Mode.
pub(super) fn randomize(pattern: &SharedPattern, row: Row, seed: u32) {
    for step in 0..STEPS {
        // −1 to 1.
        let x = random(seed, row as u64, step as u64) as f32;
        match row {
            Row::Gate => pattern.set_gate(step, x >= 0.0),
            Row::Cutoff => {
                let octaves = (x * RANDOM_OCTAVES * PER_OCTAVE).round() / PER_OCTAVE;
                pattern.set_cutoff(step, octaves);
            }
            Row::Mode => {
                let mode = (0.5 * (x + 1.0) * PER_MODE).round() / PER_MODE;
                pattern.set_mode(step, Some(mode));
            }
        }
    }
}

/// Everything in the panel's `room`.
pub(super) fn sequencer_controls(
    ui: &mut egui::Ui,
    room: Rect,
    s: f32,
    params: &SemlaParams,
    live: Snapshot,
    setter: &ParamSetter,
    editor_ui: &mut EditorUi,
) {
    // Seq, and how long the steps are.
    let top = room.with_max_y(room.top() + BUTTON_HEIGHT * s);
    let seq = top.with_max_x(top.left() + SEQ_WIDTH * s);
    let on = params.seq_on.value();
    if crate::widgets::text_button(ui, s, "seq-on", seq, t().seq_on, on, true) {
        setter.begin_set_parameter(&params.seq_on);
        setter.set_parameter(&params.seq_on, !on);
        setter.end_set_parameter(&params.seq_on);
    }
    crate::help::tip_at(ui, seq, "seq-on", t().seq_on_tip);
    choices(
        ui,
        s,
        top.with_min_x(seq.right() + SEQ_GAP * s),
        "seq-rate",
        &RateParam::ALL,
        &["1/4", "1/8", "1/8T", "1/16", "1/16T", "1/32"],
        &params.seq_rate,
        setter,
        t().seq_rate_tip,
        None,
    );

    // The knobs, each as wide as its name needs.
    let knobs: [(&str, &dyn KnobParam, &str, f32); 6] = [
        ("Length", &params.seq_length, t().seq_length_tip, 58.0),
        ("Swing", &params.seq_swing, t().seq_swing_tip, 58.0),
        (
            "Gate Length",
            &params.seq_gate_length,
            t().seq_gate_length_tip,
            73.0,
        ),
        (
            "Cutoff Depth",
            &params.seq_cutoff_depth,
            t().seq_cutoff_depth_tip,
            81.0,
        ),
        (
            "Mode Depth",
            &params.seq_mode_depth,
            t().seq_mode_depth_tip,
            77.0,
        ),
        ("Smooth", &params.seq_smooth, t().seq_smooth_tip, 60.0),
    ];
    let all: f32 = knobs.iter().map(|knob| knob.3).sum();
    let mut left = room.left();
    let knob_top = top.bottom() + KNOB_GAP * s;
    for (name, param, tip, width) in knobs {
        let rect = Rect::from_min_size(
            Pos2::new(left, knob_top),
            Vec2::new(width / all * room.width(), knob::HEIGHT * s),
        );
        param.draw(ui, rect, s, name, setter, Look::default());
        crate::help::knob_tip(ui, rect, name, tip, true);
        left = rect.right();
    }

    let grid = room.with_min_y(knob_top + (knob::HEIGHT + KNOB_GAP) * s);
    draw_grid(ui, grid, s, params, live, editor_ui);
}

/// The three rows: (the row, its steps' rect).
fn rows_in(grid: Rect, s: f32) -> [(Row, Rect); 3] {
    let steps = grid.with_min_x(grid.left() + NAMES_WIDTH * s);
    let bars = steps.height() - (GATE_HEIGHT + 2.0 * ROW_GAP) * s;
    let mut top = steps.top();
    [
        GATE_HEIGHT * s,
        CUTOFF_SHARE * bars,
        (1.0 - CUTOFF_SHARE) * bars,
    ]
    .into_iter()
    .zip(Row::ALL)
    .map(|(height, row)| {
        let rect = Rect::from_min_max(
            Pos2::new(steps.left(), top),
            Pos2::new(steps.right(), top + height),
        );
        top = rect.bottom() + ROW_GAP * s;
        (row, rect)
    })
    .collect::<Vec<_>>()
    .try_into()
    .unwrap()
}

/// Step `step`'s place in a row.
fn column(row: Rect, s: f32, step: usize) -> Rect {
    let groups = (STEPS / 4 - 1) as f32 * GROUP_GAP * s;
    let each = (row.width() - groups) / STEPS as f32;
    let left = row.left() + step as f32 * each + (step / 4) as f32 * GROUP_GAP * s;
    Rect::from_min_max(
        Pos2::new(left, row.top()),
        Pos2::new(left + each - STEP_GAP * s, row.bottom()),
    )
}

/// The steps a straight way from `from` to `to` passes in a row, with its height over each: every
/// step from the one nearest the start to the one nearest the end.
fn steps_along(row: Rect, s: f32, from: Pos2, to: Pos2) -> impl Iterator<Item = (usize, f32)> {
    let centre = move |step: usize| column(row, s, step).center().x;
    let nearest = |x: f32| {
        (0..STEPS)
            .min_by(|&a, &b| (centre(a) - x).abs().total_cmp(&(centre(b) - x).abs()))
            .unwrap()
    };
    let (first, last) = (nearest(from.x), nearest(to.x));
    (first.min(last)..=first.max(last)).map(move |step| {
        let along = if from.x == to.x {
            1.0
        } else {
            ((centre(step) - from.x) / (to.x - from.x)).clamp(0.0, 1.0)
        };
        (step, from.y + along * (to.y - from.y))
    })
}

/// Follow a drag in the grid, and set what it passes.
fn follow_drag(
    ui: &egui::Ui,
    rows: &[(Row, Rect); 3],
    s: f32,
    pattern: &SharedPattern,
    pointer: &mut Pointer,
) {
    let (pressed, down, origin, latest) = ui.input(|input| {
        let input = &input.pointer;
        (
            input.primary_pressed(),
            input.primary_down(),
            input.press_origin(),
            input.latest_pos(),
        )
    });
    let set = |drag: &Drag, rect: Rect, to: Pos2| {
        for (step, y) in steps_along(rect, s, drag.last, to) {
            match drag.row {
                Row::Gate => pattern.set_gate(step, drag.light),
                Row::Cutoff => pattern.set_cutoff(step, octaves_at(rect, y)),
                Row::Mode => pattern.set_mode(step, Some(mode_at(rect, y))),
            }
        }
    };
    if pressed {
        let hit = origin.and_then(|origin| {
            let (row, rect) = rows.iter().find(|(_, rect)| rect.contains(origin))?;
            Some((*row, *rect, origin))
        });
        pointer.presses = [pointer.presses[1], None];
        pointer.drag = hit.map(|(row, rect, origin)| {
            let (step, _) = steps_along(rect, s, origin, origin).next().unwrap();
            pointer.presses[1] = Some((row, step));
            let drag = Drag {
                row,
                last: origin,
                light: !pattern.get().gates[step],
            };
            set(&drag, rect, origin);
            drag
        });
    }
    if let Some(now) = pointer.drag.as_mut() {
        let rect = rows.iter().find(|(row, _)| *row == now.row).unwrap().1;
        if let Some(to) = latest.filter(|to| *to != now.last) {
            set(now, rect, to);
            now.last = to;
        }
    }
    if !down {
        pointer.drag = None;
    }
}

/// The rows' names and buttons, and the steps.
fn draw_grid(
    ui: &mut egui::Ui,
    grid: Rect,
    s: f32,
    params: &SemlaParams,
    live: Snapshot,
    editor_ui: &mut EditorUi,
) {
    let pattern = params.state.pattern();
    let rows = rows_in(grid, s);
    follow_drag(ui, &rows, s, pattern, &mut editor_ui.grid);
    for (row, rect) in rows {
        names_and_buttons(ui, grid.left(), rect, s, pattern, row);
        // A double click on a bar: back to nothing (after the drag its press was).
        if row != Row::Gate {
            for step in 0..STEPS {
                let id = Id::new(("seq-step", row.name(), step));
                let response = ui.interact(column(rect, s, step), id, Sense::click());
                let twice = editor_ui.grid.presses == [Some((row, step)); 2];
                if twice && response.double_clicked() {
                    match row {
                        Row::Gate => {}
                        Row::Cutoff => pattern.set_cutoff(step, 0.0),
                        Row::Mode => pattern.set_mode(step, None),
                    }
                }
            }
        }
    }

    let length = params.seq_length.value() as usize;
    // What does something now: gates with the trigger Seq, Mode without BP.
    let seq = params.env_trigger.value() == TriggerParam::Seq;
    let bp = params.bp.value();
    let steps = pattern.get();
    for (row, rect) in rows {
        let used = match row {
            Row::Gate => seq,
            Row::Cutoff => true,
            Row::Mode => !bp,
        };
        for step in 0..STEPS {
            let colour = |colour: Color32| {
                let colour = if step < length {
                    colour
                } else {
                    colour.gamma_multiply(PAST_LENGTH)
                };
                if used {
                    colour
                } else {
                    colour.gamma_multiply(UNUSED)
                }
            };
            draw_step(ui, column(rect, s, step), s, &steps, row, step, colour);
            if live.step == Some(step) {
                ui.painter().rect_stroke(
                    column(rect, s, step),
                    corner_radius(s),
                    Stroke::new(1.5 * s, PLAYHEAD),
                    StrokeKind::Inside,
                );
            }
        }
        let tip = match row {
            Row::Gate if !seq => t().gate_row_off_tip,
            Row::Gate => t().gate_row_tip,
            Row::Cutoff => t().cutoff_row_tip,
            Row::Mode if bp => t().mode_row_bp_tip,
            Row::Mode => t().mode_row_tip,
        };
        crate::help::tip_at(ui, rect, ("seq-row", row.name()), tip);
    }
    if let Some(drag) = editor_ui.grid.drag {
        draw_value(ui, &rows, s, &steps, drag);
    }
}

/// A row's name, and Clear and Random under it.
fn names_and_buttons(
    ui: &egui::Ui,
    left: f32,
    row_rect: Rect,
    s: f32,
    pattern: &SharedPattern,
    row: Row,
) {
    let width = (NAMES_WIDTH - BUTTON_GAP_IN_ROW) * s;
    let name = Rect::from_min_size(
        Pos2::new(left, row_rect.top()),
        Vec2::new(width, NAME_HEIGHT * s),
    );
    let drawn = ui.painter().text(
        Pos2::new(name.left(), name.top()),
        Align2::LEFT_TOP,
        row.name(),
        FontId::proportional(BUTTON_FONT_SIZE * s),
        DIM_TEXT,
    );
    crate::widgets::log_text(row.name(), name, drawn, false);
    let button = |i: usize| {
        Rect::from_min_size(
            Pos2::new(
                left,
                name.bottom() + i as f32 * (ROW_BUTTON_HEIGHT + ROW_BUTTON_GAP) * s,
            ),
            Vec2::new(width, ROW_BUTTON_HEIGHT * s),
        )
    };
    let id = ("seq-clear", row.name());
    if crate::widgets::text_button(ui, s, id, button(0), t().clear_row, false, true) {
        clear(pattern, row);
    }
    crate::help::tip_at(ui, button(0), id, t().clear_row_tip);
    let id = ("seq-random", row.name());
    if crate::widgets::text_button(ui, s, id, button(1), t().random_row, false, true) {
        randomize(pattern, row, crate::state::random_seed());
    }
    crate::help::tip_at(ui, button(1), id, t().random_row_tip);
}

/// One step in one row.
fn draw_step(
    ui: &egui::Ui,
    rect: Rect,
    s: f32,
    steps: &Pattern,
    row: Row,
    step: usize,
    colour: impl Fn(Color32) -> Color32,
) {
    let painter = ui.painter();
    let radius = corner_radius(s);
    let field = if (step / 4) % 2 == 1 {
        FIELD_ALT
    } else {
        FIELD
    };
    let lit = row == Row::Gate && steps.gates[step];
    painter.rect_filled(rect, radius, colour(if lit { ORANGE_DIM } else { field }));
    // A bar between two heights (at least a line, so that LP and 0 can be seen).
    let bar = |a: f32, b: f32| {
        let least = 1.5 * s;
        let (top, bottom) = (a.min(b), a.max(b));
        let grow = (least - (bottom - top)).max(0.0) / 2.0;
        let top = (top - grow).max(rect.top());
        let bottom = (bottom + grow).min(rect.bottom()).max(top + least);
        Rect::from_min_max(Pos2::new(rect.left(), top), Pos2::new(rect.right(), bottom))
    };
    match row {
        Row::Gate => {}
        Row::Cutoff => {
            let middle = rect.center().y;
            let octaves = steps.cutoff[step];
            if octaves == 0.0 {
                painter.hline(rect.x_range(), middle, Stroke::new(1.0 * s, colour(BORDER)));
            } else {
                let y = middle - octaves / MAX_OCTAVES * rect.height() / 2.0;
                painter.rect_filled(bar(middle, y), 0.0, colour(ORANGE_DIM));
            }
        }
        Row::Mode => match steps.mode[step] {
            Some(mode) => {
                let y = rect.bottom() - mode * rect.height();
                painter.rect_filled(bar(rect.bottom(), y), 0.0, colour(ORANGE_DIM));
            }
            None => {
                let drawn = painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "–",
                    FontId::proportional(BUTTON_FONT_SIZE * s),
                    colour(DIM_TEXT),
                );
                crate::widgets::log_text("–", rect, drawn, false);
            }
        },
    }
}

/// The value under the pointer while bars are drawn, over the step (inside the row).
fn draw_value(ui: &egui::Ui, rows: &[(Row, Rect); 3], s: f32, steps: &Pattern, drag: Drag) {
    let rect = rows.iter().find(|(row, _)| *row == drag.row).unwrap().1;
    let (step, _) = steps_along(rect, s, drag.last, drag.last).next().unwrap();
    let text = match drag.row {
        Row::Gate => return,
        Row::Cutoff => octaves_text(steps.cutoff[step]),
        Row::Mode => steps.mode[step].map_or_else(|| "–".to_owned(), mode_text),
    };
    let font = FontId::proportional(BUTTON_FONT_SIZE * s);
    let galley = ui.painter().layout_no_wrap(text.clone(), font, TEXT);
    let size = galley.size() + Vec2::new(8.0, 2.0) * s;
    let half = size.x / 2.0;
    let x = column(rect, s, step)
        .center()
        .x
        .clamp(rect.left() + half, rect.right() - half);
    // Out of the way of the bar's end: at the top, or at the bottom while that is near the top.
    let y = if drag.last.y < rect.center().y {
        rect.bottom() - size.y / 2.0 - 2.0 * s
    } else {
        rect.top() + size.y / 2.0 + 2.0 * s
    };
    let label = Rect::from_center_size(Pos2::new(x, y), size);
    ui.painter()
        .rect_filled(label, corner_radius(s), BACKGROUND);
    let at = label.center() - galley.size() / 2.0;
    crate::widgets::log_text(&text, rect, Rect::from_min_size(at, galley.size()), false);
    ui.painter().galley(at, galley, TEXT);
}

#[cfg(test)]
mod tests;
