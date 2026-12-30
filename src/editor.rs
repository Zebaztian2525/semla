//! The window: a title strip (the kind of plugin, the name, help tips and the language), then the
//! FILTER panel (the Cutoff, Resonance, Mode, Low Cut and Tone knobs, with the BP switch and Tone's slope; the Drive, Character, Vintage, Mix and Output knobs, with New unit under Vintage;
//! the model and the oversampling), and beside it the RESPONSE panel, the
//! filter's low-level frequency response, over the SCOPE panel: an oscilloscope of the output
//! over the input, and under it the input's pitch and the levels. Along the bottom the ENVELOPE
//! panel: the envelope's shape with a dot where it is now, its knobs, and what starts it.
//!
//! The SEQUENCER panel ([`steps`]) unfolds to the right of all that, with the SEQ button in the title
//! strip: the window gets wider ([`size_with`]), and the rest stays where it is.
//!
//! The window can be resized from its bottom-right corner. Everything is laid out for
//! [`WIDTH`] × [`HEIGHT`] (and [`UNFOLDED_WIDTH`] more with the sequencer) and scaled with the window: sizes, gaps and text follow the smaller of
//! the width and height ratios, `s`. A new panel: [`panel`] gives the room inside it.

use crate::engine::{effective_factor, fine_octaves, modulated_cutoff};
use crate::envelope::{attack_level, fall_level, Stage};
use crate::i18n::{self, t, Lang};
use crate::kind::{Kind, KIND};
use crate::knob::{self, knob, Look};
use crate::live::{Live, Snapshot};
use crate::response::Curve;
use crate::scope::Scope;
use crate::theme::{
    BACKGROUND, BLUE, BORDER, BUTTON_HOVER, DIM_TEXT, FIELD, ORANGE, ORANGE_DIM, PANEL, TEXT,
};
use crate::{
    GlideModeParam, ModelParam, NoiseModeParam, OversamplingParam, PriorityParam, SemlaParams,
    SlopeParam, ToneModelParam, TriggerParam,
};
use nih_plug::params::persist::PersistentField;
use nih_plug::prelude::{Editor, Enum, EnumParam, Param, ParamSetter};
use nih_plug_egui::egui::{
    self, Align2, Color32, CornerRadius, FontId, Id, Pos2, Rect, Sense, Shape, Stroke, Vec2,
};
use nih_plug_egui::resizable_window::ResizableWindow;
use nih_plug_egui::{create_egui_editor, EguiState};
use std::sync::Arc;

mod copying;
mod steps;

/// Start size, and the size every layout constant below is designed for (scale 1).
pub const WIDTH: u32 = 860;
pub const HEIGHT: u32 = 560;
/// The smallest the window can be made (scale 0.75).
const MIN_WIDTH: f32 = 645.0;
const MIN_HEIGHT: f32 = 420.0;

/// The SEQUENCER panel's width, and how much wider the window is with it.
const SEQUENCER_PANEL_WIDTH: f32 = 428.0;
const UNFOLDED_WIDTH: f32 = PANEL_GAP + SEQUENCER_PANEL_WIDTH;
/// How many frames the window has to get its size before it is asked for again, and before the size it
/// has is taken as the one it gets.
const SIZE_FRAMES: u32 = 8;
const GIVE_UP_FRAMES: u32 = 40;

const CORNER_RADIUS: u8 = 3;
/// Space around the panels, and between them.
const MARGIN: f32 = 12.0;
const PANEL_GAP: f32 = 8.0;
/// A panel's title strip, the room around its content, and its rounding.
const PANEL_HEADER: f32 = 22.0;
const PANEL_PADDING: f32 = 10.0;
const PANEL_RADIUS: u8 = 6;
const PANEL_TITLE_FONT_SIZE: f32 = 12.0;
/// The FILTER panel's width; its rows of buttons, their captions, and the gaps between them.
const FILTER_PANEL_WIDTH: f32 = 400.0;
const BUTTON_HEIGHT: f32 = 20.0;
const BUTTON_GAP_IN_ROW: f32 = 6.0;
/// The BP switch under the Mode knob: its width, and the gaps above and below it.
const BP_WIDTH: f32 = 44.0;
/// The switch Fine, in the same row under the Cutoff knob.
const FINE_WIDTH: f32 = 44.0;
/// Cutoff Fine's small knob between that and BP: its width, and the gap under it.
const CUTOFF_FINE_WIDTH: f32 = 64.0;
const CUTOFF_FINE_TO_KNOBS: f32 = 4.0;
/// The noise's Follow and Free, in the same row under the Noise knob.
const NOISE_MODE_WIDTH: f32 = 90.0;
/// Tone's two models and its 12 and 24 dB, in the same row under its three knobs.
const TONE_MODEL_WIDTH: f32 = 92.0;
const SLOPE_WIDTH: f32 = 78.0;
/// The first row's knobs: the middle of each and its width, placed so that no name comes close to the next
/// ([`NAME_GAP`] in the layout test). (Some reach a pixel or two into the next one's empty corner.)
const FIRST_ROW: [(f32, f32); 7] = [
    (25.0, 50.0),
    (79.5, 61.0),
    (133.0, 50.0),
    (183.0, 50.0),
    (235.5, 55.0),
    (285.5, 50.0),
    (348.5, 63.0),
];
/// The second's, alike. (The buttons under Noise and Vintage are wider, and have room under the knobs beside.)
const SECOND_ROW: [(f32, f32); 7] = [
    (25.5, 50.0),
    (76.0, 50.0),
    (128.0, 55.0),
    (194.0, 64.0),
    (253.5, 51.0),
    (304.0, 50.0),
    (354.5, 51.0),
];
const KNOB_TO_BP: f32 = 2.0;
/// The New unit button under the Vintage knob.
const NEW_UNIT_WIDTH: f32 = 92.0;
const KNOBS_TO_BUTTONS: f32 = 14.0;
const CAPTION_HEIGHT: f32 = 16.0;
/// Between the model's buttons and the oversampling's.
const GROUP_GAP: f32 = 20.0;
/// The RESPONSE panel's height (the SCOPE panel has the rest), the curve's range in dB and its
/// grid, the frequencies across it, and the points it is drawn with.
const RESPONSE_PANEL_HEIGHT: f32 = 140.0;
const RESPONSE_TOP_DB: f64 = 42.0;
const RESPONSE_BOTTOM_DB: f64 = -42.0;
const RESPONSE_GRID_DB: [f64; 5] = [-40.0, -20.0, 0.0, 20.0, 40.0];
const RESPONSE_LOW_HZ: f64 = 20.0;
const RESPONSE_HIGH_HZ: f64 = 20_000.0;
const RESPONSE_GRID_HZ: [(f64, &str); 3] = [(100.0, "100"), (1000.0, "1k"), (10_000.0, "10k")];
const RESPONSE_POINTS: usize = 240;
/// The ENVELOPE panel: its height, the graph's width and the gaps beside it, each knob's width (one
/// with a long name is wider), and the trigger column's (between the knobs and Threshold).
const ENVELOPE_PANEL_HEIGHT: f32 = 132.0;
const ENVELOPE_GRAPH_WIDTH: f32 = 90.0;
const ENVELOPE_GAP: f32 = 4.0;
const ENVELOPE_KNOB_WIDTH: f32 = 57.0;
const ENVELOPE_WIDE_KNOB: f32 = 66.0;
const TRIGGER_WIDTH: f32 = 122.0;
/// The Env Legato switch, at the right of the trigger's caption; the gaps to Note Priority under it,
/// and to the glide's mode, which has its caption beside it.
const LEGATO_WIDTH: f32 = 70.0;
const TRIGGER_TO_PRIORITY: f32 = 1.0;
const PRIORITY_TO_GLIDE: f32 = 5.0;
const GLIDE_CAPTION_WIDTH: f32 = 32.0;
/// The button that gives an old project Keytrack with every trigger, in the panel's title strip.
const FOLLOW_NOTES_WIDTH: f32 = 150.0;
const FOLLOW_NOTES_HEIGHT: f32 = 16.0;
/// The graph: the least part of its width a stage has, and the points a curve is drawn with.
const STAGE_MIN_WIDTH: f32 = 0.03;
const STAGE_POINTS: usize = 24;
/// The meter line under the scope, and the gap above it.
const METER_HEIGHT: f32 = 16.0;
const METER_GAP: f32 = 6.0;
/// The scope's legend and labels: size and room inside its edge.
const SCOPE_TEXT_INSET: f32 = 6.0;
/// The traces' widths: the output, the input.
const OUT_WIDTH: f32 = 1.6;
const IN_WIDTH: f32 = 1.0;
/// The input's trace: the window's dim text, quieter still.
const IN_COLOUR: Color32 = Color32::from_rgb(0x6e, 0x6e, 0x6e);
/// The EN / SV buttons, and the gap between "?" and them.
const LANGUAGE_BUTTON_WIDTH: f32 = 24.0;
const LANGUAGE_BUTTON_HEIGHT: f32 = 15.0;
const BUTTON_GAP: f32 = 4.0;
const HELP_BUTTON_GAP: f32 = 8.0;
/// The tabs left of them, Scope and Sequencer: the gap to "?", the widths, and the dot that shows
/// that Seq is on.
const SEQUENCER_BUTTON_WIDTH: f32 = 62.0;
const SEQUENCER_BUTTON_HEIGHT: f32 = 18.0;
const SEQUENCER_BUTTON_GAP: f32 = 12.0;
const SEQUENCER_DOT: f32 = 2.5;
/// The font family of the panel titles: Open Sans Bold.
const BOLD: &str = "bold";
/// Body text (none yet in Semla; the glyph test checks it).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const FONT_SIZE: f32 = 13.0;
pub(crate) const BUTTON_FONT_SIZE: f32 = 11.0;

/// Samples copied from the scope each frame (the most it gives), and the latest of them the
/// pitch and the levels are measured on (0.17 s at 48 kHz: four periods of 20 Hz).
const SCOPE_SAMPLES: usize = crate::scope::CAPACITY / 2;
const METER_SAMPLES: usize = 8192;
/// How often the pitch and the levels are measured (seconds), so the numbers can be read.
const METER_INTERVAL: f64 = 0.1;
/// The time across the scope: three periods of the input's pitch, within these bounds (seconds);
/// with no pitch, the default.
const SCOPE_PERIODS: f32 = 3.0;
const MIN_SCOPE_TIME: f32 = 0.002;
const MAX_SCOPE_TIME: f32 = 0.05;
const DEFAULT_SCOPE_TIME: f32 = 0.02;
/// The heights the scope's top edge can stand for: the first one above the peak shown.
const SCOPE_RANGES: [f32; 13] = [
    0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0,
];

/// The editor's own state, kept while the window is open: the samples copied from the scope, and
/// what was last measured on them.
pub struct EditorUi {
    input: Vec<f32>,
    output: Vec<f32>,
    /// When the meters were last measured (egui's time), and what they read.
    measured_at: Option<f64>,
    pitch: Option<f32>,
    rms_in: f32,
    rms_out: f32,
    /// The sequencer is drawn unfolded, and the pointer in its grid.
    sequencer: bool,
    /// The size asked for with the sequencer's button; and whether the host said no when it was
    /// unfolded, so that everything is smaller instead.
    asked: Option<(u32, u32)>,
    squeezed: bool,
    /// The size the window should have, and the frames it hasn't had it ([`follow_size`]).
    size: (u32, u32),
    waited: u32,
    grid: steps::Pointer,
    /// What came of Copy or Paste settings, while it is shown.
    notice: Option<copying::Notice>,
}

impl Default for EditorUi {
    fn default() -> Self {
        EditorUi {
            input: Vec::with_capacity(SCOPE_SAMPLES),
            output: Vec::with_capacity(SCOPE_SAMPLES),
            measured_at: None,
            pitch: None,
            rms_in: f32::NEG_INFINITY,
            rms_out: f32::NEG_INFINITY,
            sequencer: false,
            asked: None,
            squeezed: false,
            size: (0, 0),
            waited: 0,
            grid: steps::Pointer::default(),
            notice: None,
        }
    }
}

pub fn create(
    params: Arc<SemlaParams>,
    scope: Arc<Scope>,
    live: Arc<Live>,
    egui_state: Arc<EguiState>,
) -> Option<Box<dyn Editor>> {
    create_egui_editor(
        egui_state.clone(),
        EditorUi::default(),
        |ctx, _| {
            // The language and help tips every instance uses, from the config file.
            i18n::load();
            crate::help::load();
            ctx.set_visuals(visuals());
            ctx.set_fonts(fonts());
        },
        move |ctx, setter, editor_ui| {
            follow_size(&params, editor_ui, ctx.screen_rect().size());
            ResizableWindow::new("semla-window")
                .min_size(min_size(editor_ui.sequencer))
                .show(ctx, &egui_state, |ui| {
                    draw_editor(
                        ui,
                        &params,
                        &scope,
                        live.snapshot(),
                        setter,
                        KIND,
                        editor_ui,
                    );
                });
            // The scope moves: draw again next frame.
            ctx.request_repaint();
        },
    )
}

/// The smallest the window can be made.
fn min_size(sequencer: bool) -> Vec2 {
    let wider = if sequencer { UNFOLDED_WIDTH } else { 0.0 };
    Vec2::new(MIN_WIDTH + wider * MIN_WIDTH / WIDTH as f32, MIN_HEIGHT)
}

/// The whole editor in the window's `ui`. (`kind` is [`KIND`]; the tests draw every kind.)
pub(crate) fn draw_editor(
    ui: &mut egui::Ui,
    params: &SemlaParams,
    scope: &Scope,
    live: Snapshot,
    setter: &ParamSetter,
    kind: Kind,
    editor_ui: &mut EditorUi,
) {
    let window = ui.max_rect();
    let s = scale_of(window.size(), editor_ui.sequencer);
    ui.painter().rect_filled(window, 0.0, BACKGROUND);
    let mut area = window.shrink(MARGIN * s);
    if editor_ui.sequencer {
        let sequencer_panel = area.with_min_x(area.right() - SEQUENCER_PANEL_WIDTH * s);
        let inside = panel(ui, sequencer_panel, s, t().sequencer_panel);
        steps::sequencer_controls(ui, inside, s, params, live, setter, editor_ui);
        area.max.x -= UNFOLDED_WIDTH * s;
    }

    // The title strip: the kind on the left, the name in the middle, ? EN SV and SEQ on the right.
    let title = area.with_max_y(area.top() + PANEL_HEADER * s);
    let (left, right) = title_strip(ui, title, s, kind);
    copying::settings_buttons(ui, left, right, s, params, setter, editor_ui);
    sequencer_button(ui, title, s, params, editor_ui);

    let envelope_panel = area.with_min_y(area.bottom() - ENVELOPE_PANEL_HEIGHT * s);
    let below = Rect::from_min_max(
        Pos2::new(area.left(), title.bottom() + PANEL_GAP * s),
        Pos2::new(area.right(), envelope_panel.top() - PANEL_GAP * s),
    );
    let filter_panel = below.with_max_x(below.left() + FILTER_PANEL_WIDTH * s);
    let right = below.with_min_x(filter_panel.right() + PANEL_GAP * s);

    let filter = panel(ui, filter_panel, s, t().filter_panel);
    filter_controls(ui, filter, s, params, live, setter);

    let envelope = panel(ui, envelope_panel, s, t().envelope_panel);
    envelope_controls(ui, envelope, s, params, live, setter);

    let response_panel = right.with_max_y(right.top() + RESPONSE_PANEL_HEIGHT * s);
    let scope_panel = right.with_min_y(response_panel.bottom() + PANEL_GAP * s);

    let response = panel(ui, response_panel, s, t().response_panel);
    draw_response(
        ui,
        response,
        s,
        &curve_of(params, scope.sample_rate(), live),
    );

    let inside = panel(ui, scope_panel, s, t().scope_panel);
    measure(ui, scope, editor_ui);
    let screen = inside.with_max_y(inside.bottom() - (METER_HEIGHT + METER_GAP) * s);
    draw_scope(ui, screen, s, scope.sample_rate(), editor_ui);
    meters(
        ui,
        inside.with_min_y(screen.bottom() + METER_GAP * s),
        s,
        editor_ui,
    );
}

/// The filter's knobs (Cutoff, Resonance, Mode), Low Cut and Tone's (Tone, Tone Res, Bass Comp) in a row,
/// the switch Fine, the small Cutoff Fine and the BP switch under Cutoff, Resonance and Mode, and Tone's model and slope under its knobs (what the model doesn't use is
/// dimmed, and its tip says so); under them Drive, Noise (Follow / Free under it), Character, Asymmetry, Vintage (New unit under it), Mix
/// and Output;
/// then the model and the oversampling, each under a caption. `live`: what moves the cutoff and Mode now.
fn filter_controls(
    ui: &mut egui::Ui,
    room: Rect,
    s: f32,
    params: &SemlaParams,
    live: Snapshot,
    setter: &ParamSetter,
) {
    let height = 2.0 * knob::HEIGHT
        + KNOB_TO_BP
        + knob::SMALL_HEIGHT
        + CUTOFF_FINE_TO_KNOBS
        + KNOB_TO_BP
        + BUTTON_HEIGHT
        + KNOBS_TO_BUTTONS
        + CAPTION_HEIGHT
        + BUTTON_HEIGHT;
    let top = room.center().y - height * s / 2.0;
    // The columns of a row of knobs: (left, width).
    let columns = |row: [(f32, f32); 7]| {
        row.map(|(middle, width)| (room.left() + (middle - width / 2.0) * s, width * s))
    };
    let (first, columns) = (columns(FIRST_ROW), columns(SECOND_ROW));
    let ladder = params.tone_model.value() == ToneModelParam::Ladder;
    let only_ladder = |tip| if ladder { tip } else { t().only_ladder_tip };
    let knob_row = |ui: &mut egui::Ui,
                    top: f32,
                    columns: &[(f32, f32)],
                    knobs: &[(&str, &dyn KnobParam, &str)]| {
        for ((left, each), (name, param, tip)) in columns.iter().copied().zip(knobs.iter().copied())
        {
            let rect = Rect::from_min_size(Pos2::new(left, top), Vec2::new(each, knob::HEIGHT * s));
            // The cutoff's knob shows where the cutoff is, and Mode's where the sequencer has it.
            let look = Look {
                effective: match name {
                    "Cutoff" => {
                        let hz = effective_cutoff(params, live.octaves) as f32;
                        Some(params.cutoff.preview_normalized(hz))
                    }
                    "Mode" if live.replaced > 0.0 => {
                        let mode = live.mode_from(params.mode.value() as f64);
                        Some(params.mode.preview_normalized(mode as f32))
                    }
                    _ => None,
                },
                enabled: ladder || !matches!(name, "Tone Res" | "Bass Comp"),
                fine: name == "Cutoff" && params.state.fine_drag(),
                ..Look::default()
            };
            param.draw(ui, rect, s, name, setter, look);
            crate::help::knob_tip(ui, rect, name, tip, look.enabled);
        }
    };
    knob_row(
        ui,
        top,
        &first,
        &[
            ("Cutoff", &params.cutoff, t().cutoff_tip),
            ("Resonance", &params.resonance, t().resonance_tip),
            ("Mode", &params.mode, t().mode_tip),
            ("Low Cut", &params.low_cut, t().low_cut_tip),
            ("Tone", &params.tone, t().tone_tip),
            ("Tone Res", &params.tone_res, only_ladder(t().tone_res_tip)),
            (
                "Bass Comp",
                &params.bass_comp,
                only_ladder(t().bass_comp_tip),
            ),
        ],
    );
    // BP under Mode, as on the original.
    let bp = Rect::from_center_size(
        Pos2::new(
            first[2].0 + first[2].1 / 2.0,
            top + (knob::HEIGHT + KNOB_TO_BP + BUTTON_HEIGHT / 2.0) * s,
        ),
        Vec2::new(BP_WIDTH * s, BUTTON_HEIGHT * s),
    );
    let on = params.bp.value();
    if crate::widgets::text_button(ui, s, "bp", bp, t().bp, on, true) {
        setter.begin_set_parameter(&params.bp);
        setter.set_parameter(&params.bp, !on);
        setter.end_set_parameter(&params.bp);
    }
    crate::help::tip_at(ui, bp, "bp", t().bp_tip);
    // A row's button or buttons under a knob.
    let under = |column: (f32, f32), row: f32, width: f32| {
        Rect::from_center_size(
            Pos2::new(column.0 + column.1 / 2.0, row),
            Vec2::new(width * s, BUTTON_HEIGHT * s),
        )
    };
    // Fine, under Cutoff. Not a parameter: it is saved with the project (`state`).
    let fine = under(first[0], bp.center().y, FINE_WIDTH);
    let on = params.state.fine_drag();
    if crate::widgets::text_button(ui, s, "fine-drag", fine, t().fine, on, true) {
        params.state.set_fine_drag(!on);
    }
    crate::help::tip_at(ui, fine, "fine-drag", t().fine_tip);
    // Cutoff Fine, between Fine and BP.
    let small = Rect::from_min_size(
        Pos2::new(
            (fine.right() + bp.left() - CUTOFF_FINE_WIDTH * s) / 2.0,
            bp.top(),
        ),
        Vec2::new(CUTOFF_FINE_WIDTH, knob::SMALL_HEIGHT) * s,
    );
    let look = Look {
        fine: on,
        small: true,
        label: Some(t().cutoff_fine),
        ..Look::default()
    };
    let name = "Cutoff Fine";
    knob::knob(ui, small, s, name, &params.cutoff_fine, setter, look);
    crate::help::knob_tip(ui, small, name, t().cutoff_fine_tip, true);
    // Tone's model and slope, under its knobs, the slope at the panel's edge.
    let slope = bp
        .with_max_x(room.right())
        .with_min_x(room.right() - SLOPE_WIDTH * s);
    let model = bp
        .with_max_x(slope.left() - BUTTON_GAP_IN_ROW * s)
        .with_min_x(slope.left() - (BUTTON_GAP_IN_ROW + TONE_MODEL_WIDTH) * s);
    choices(
        ui,
        s,
        model,
        "tone-model",
        &ToneModelParam::ALL,
        &t().tone_models,
        &params.tone_model,
        setter,
        t().tone_model_tip,
        None,
    );
    enabled_choices(
        ui,
        s,
        slope,
        "slope",
        &SlopeParam::ALL,
        &t().slopes,
        &params.slope,
        setter,
        if ladder {
            t().slope_ladder_tip
        } else {
            t().slope_tip
        },
        None,
        !ladder,
    );
    let second = small.bottom() + CUTOFF_FINE_TO_KNOBS * s;
    knob_row(
        ui,
        second,
        &columns,
        &[
            ("Drive", &params.drive, t().drive_tip),
            ("Noise", &params.noise, t().noise_tip),
            ("Character", &params.character, t().character_tip),
            ("Asymmetry", &params.asymmetry, t().asymmetry_tip),
            ("Vintage", &params.vintage, t().vintage_tip),
            ("Mix", &params.mix, t().mix_tip),
            ("Output", &params.output, t().output_tip),
        ],
    );
    // Another unit, under Vintage. Not a parameter: it is saved with the project (`state`).
    let row = second + (knob::HEIGHT + KNOB_TO_BP + BUTTON_HEIGHT / 2.0) * s;
    let new_unit = under(columns[4], row, NEW_UNIT_WIDTH);
    if crate::widgets::text_button(ui, s, "new-unit", new_unit, t().new_unit, false, true) {
        params.state.change_unit();
    }
    crate::help::tip_at(ui, new_unit, "new-unit", t().new_unit_tip);
    // The noise's mode, under Noise.
    choices(
        ui,
        s,
        under(columns[1], row, NOISE_MODE_WIDTH),
        "noise-mode",
        &NoiseModeParam::ALL,
        &t().noise_modes,
        &params.noise_mode,
        setter,
        t().noise_mode_tip,
        None,
    );

    // The model on the left, the oversampling on the right, each under its caption.
    let caption_top = new_unit.bottom() + KNOBS_TO_BUTTONS * s;
    let half = (room.width() - GROUP_GAP * s) / 2.0;
    for (i, caption) in [t().model, t().oversampling].into_iter().enumerate() {
        let left = room.left() + i as f32 * (half + GROUP_GAP * s);
        let caption_room = Rect::from_min_size(
            Pos2::new(left, caption_top),
            Vec2::new(half, CAPTION_HEIGHT * s),
        );
        let drawn = ui.painter().text(
            caption_room.left_center(),
            Align2::LEFT_CENTER,
            caption,
            FontId::proportional(BUTTON_FONT_SIZE * s),
            DIM_TEXT,
        );
        crate::widgets::log_text(caption, caption_room, drawn, false);
        let row = Rect::from_min_size(
            Pos2::new(left, caption_room.bottom()),
            Vec2::new(half, BUTTON_HEIGHT * s),
        );
        if i == 0 {
            choices(
                ui,
                s,
                row,
                "model",
                &ModelParam::ALL,
                &t().models,
                &params.model,
                setter,
                t().model_tip,
                None,
            );
        } else {
            choices(
                ui,
                s,
                row,
                "oversampling",
                &OversamplingParam::ALL,
                &t().oversampling_choices,
                &params.oversampling,
                setter,
                t().oversampling_tip,
                // The OTA model never runs at 1× (`engine::effective_factor`).
                (params.model.value() == ModelParam::Ota).then_some(Lock {
                    locked: OversamplingParam::X1,
                    instead: OversamplingParam::X2,
                    tip: t().oversampling_ota_tip,
                }),
            );
        }
    }
}

/// A knob's parameter, whatever its type (the knob is generic over it).
trait KnobParam {
    fn draw(
        &self,
        ui: &mut egui::Ui,
        rect: Rect,
        s: f32,
        name: &str,
        setter: &ParamSetter,
        look: Look,
    );
}

impl<P: Param> KnobParam for P {
    fn draw(
        &self,
        ui: &mut egui::Ui,
        rect: Rect,
        s: f32,
        name: &str,
        setter: &ParamSetter,
        look: Look,
    ) {
        knob(ui, rect, s, name, self, setter, look);
    }
}

/// The ENVELOPE panel: the graph, the five stages' knobs, how much it does and to which notes, what
/// starts it (Note / Audio / Seq, with Legato), which note Keytrack follows and when it
/// glides, and Threshold. What the trigger chosen doesn't use
/// (Velocity and Env Legato, or Threshold) is dimmed, and its tip says so; so are Keytrack, Note
/// Priority and the glide in a project from before 0.10.1, where they need the trigger Note, until the
/// button over them is clicked.
fn envelope_controls(
    ui: &mut egui::Ui,
    room: Rect,
    s: f32,
    params: &SemlaParams,
    live: Snapshot,
    setter: &ParamSetter,
) {
    let trigger = params.env_trigger.value();
    let (note, audio) = (
        trigger == TriggerParam::Note,
        trigger == TriggerParam::Audio,
    );
    let top = room.center().y - knob::HEIGHT * s / 2.0;
    let row = Rect::from_min_size(
        Pos2::new(room.left(), top),
        Vec2::new(room.width(), knob::HEIGHT * s),
    );
    let graph = row.with_max_x(row.left() + ENVELOPE_GRAPH_WIDTH * s);
    draw_envelope(ui, graph, s, params, live);

    let mut x = graph.right() + ENVELOPE_GAP * s;
    let knob_at = |ui: &mut egui::Ui, x: f32, name: &str, param: &dyn KnobParam, tip, enabled| {
        let width = match name {
            "Env Amount" | "Threshold" => ENVELOPE_WIDE_KNOB,
            _ => ENVELOPE_KNOB_WIDTH,
        } * s;
        let rect = Rect::from_min_size(Pos2::new(x, top), Vec2::new(width, knob::HEIGHT * s));
        let look = Look {
            enabled,
            ..Look::default()
        };
        param.draw(ui, rect, s, name, setter, look);
        crate::help::knob_tip(ui, rect, name, tip, enabled);
        x + width
    };
    let only_note = |tip| if note { tip } else { t().only_note_tip };
    let tracks = note || !params.state.keytrack_note_only();
    let tracking = |tip| if tracks { tip } else { t().old_keytrack_tip };
    let knobs: [(&str, &dyn KnobParam, &str, bool); 9] = [
        ("Attack", &params.env_attack, t().attack_tip, true),
        ("Hold", &params.env_hold, t().hold_tip, true),
        ("Decay", &params.env_decay, t().decay_tip, true),
        ("Sustain", &params.env_sustain, t().sustain_tip, true),
        ("Release", &params.env_release, t().release_tip, true),
        ("Env Amount", &params.env_amount, t().amount_tip, true),
        (
            "Velocity",
            &params.env_velocity,
            only_note(t().velocity_tip),
            note,
        ),
        (
            "Keytrack",
            &params.keytrack,
            tracking(t().keytrack_tip),
            tracks,
        ),
        ("Glide", &params.glide, tracking(t().glide_tip), tracks),
    ];
    for (name, param, tip, enabled) in knobs {
        x = knob_at(ui, x, name, param, tip, enabled);
    }
    // An old project, over Keytrack and Glide: as a new one from now on. Not a parameter, and then the
    // button is gone.
    if params.state.keytrack_note_only() {
        let centre = Pos2::new(
            x - ENVELOPE_KNOB_WIDTH * s,
            room.top() - PANEL_HEADER * s / 2.0,
        );
        let size = Vec2::new(FOLLOW_NOTES_WIDTH, FOLLOW_NOTES_HEIGHT) * s;
        let button = Rect::from_center_size(centre, size);
        let text = t().follow_notes;
        if crate::widgets::text_button(ui, s, "follow-notes", button, text, false, true) {
            params.state.follow_every_trigger();
        }
        crate::help::tip_at(ui, button, "follow-notes", t().follow_notes_tip);
    }

    // What starts it, under its caption, with Env Legato; which note Keytrack follows, and when it
    // glides there.
    let column = Rect::from_min_size(
        Pos2::new(x + ENVELOPE_GAP * s, top),
        Vec2::new(TRIGGER_WIDTH * s, knob::HEIGHT * s),
    );
    let row_at = |top: f32, height: f32| {
        Rect::from_min_size(
            Pos2::new(column.left(), top),
            Vec2::new(column.width(), height * s),
        )
    };
    let caption = |room: Rect, text: &str| {
        let drawn = ui.painter().text(
            room.left_center(),
            Align2::LEFT_CENTER,
            text,
            FontId::proportional(BUTTON_FONT_SIZE * s),
            DIM_TEXT,
        );
        crate::widgets::log_text(text, room, drawn, false);
    };
    let caption_room = row_at(column.top(), CAPTION_HEIGHT);
    let legato = caption_room
        .with_min_x(column.right() - LEGATO_WIDTH * s)
        .with_max_y(caption_room.bottom() - 2.0 * s);
    caption(caption_room.with_max_x(legato.left()), t().trigger);
    let buttons = row_at(caption_room.bottom(), BUTTON_HEIGHT);
    choices(
        ui,
        s,
        buttons,
        "trigger",
        &TriggerParam::ALL,
        &t().triggers,
        &params.env_trigger,
        setter,
        t().trigger_tip,
        None,
    );
    let on = params.env_legato.value();
    if crate::widgets::text_button(ui, s, "legato", legato, t().legato, on && note, note) {
        setter.begin_set_parameter(&params.env_legato);
        setter.set_parameter(&params.env_legato, !on);
        setter.end_set_parameter(&params.env_legato);
    }
    crate::help::tip_at(ui, legato, "legato", only_note(t().legato_tip));
    let caption_room = row_at(buttons.bottom() + TRIGGER_TO_PRIORITY * s, CAPTION_HEIGHT);
    caption(caption_room, t().note_priority);
    let priorities = row_at(caption_room.bottom(), BUTTON_HEIGHT);
    enabled_choices(
        ui,
        s,
        priorities,
        "note priority",
        &PriorityParam::ALL,
        &t().priorities,
        &params.note_priority,
        setter,
        tracking(t().priority_tip),
        None,
        tracks,
    );
    let glide = row_at(priorities.bottom() + PRIORITY_TO_GLIDE * s, BUTTON_HEIGHT);
    let edge = glide.left() + GLIDE_CAPTION_WIDTH * s;
    caption(glide.with_max_x(edge), t().glide_mode);
    enabled_choices(
        ui,
        s,
        glide.with_min_x(edge),
        "glide mode",
        &GlideModeParam::ALL,
        &t().glide_modes,
        &params.glide_mode,
        setter,
        tracking(t().glide_mode_tip),
        None,
        tracks,
    );

    let threshold_tip = if audio {
        t().threshold_tip
    } else {
        t().only_audio_tip
    };
    knob_at(
        ui,
        column.right() + ENVELOPE_GAP * s,
        "Threshold",
        &params.env_threshold,
        threshold_tip,
        audio,
    );
}

/// Where each stage of the graph begins and the last one ends, as parts of its width: attack, hold,
/// decay, sustain, release. A stage is as wide as its knob is turned up (at least a little; a Hold of
/// 0 nothing), so that 1 ms and 10 s fit in the same picture.
fn stage_edges(params: &SemlaParams) -> [f32; 6] {
    let least = |knob: f32| STAGE_MIN_WIDTH + (0.2 - STAGE_MIN_WIDTH) * knob;
    let hold = params.env_hold.modulated_normalized_value();
    let widths = [
        least(params.env_attack.modulated_normalized_value()),
        if hold > 0.0 { least(hold) } else { 0.0 },
        1.4 * least(params.env_decay.modulated_normalized_value()),
        0.0,
        1.4 * least(params.env_release.modulated_normalized_value()),
    ];
    // Sustain, which has no time, gets what is left.
    let mut edges = [0.0; 6];
    for (i, width) in widths.into_iter().enumerate() {
        let width = if i == 3 {
            1.0 - widths.iter().sum::<f32>()
        } else {
            width
        };
        edges[i + 1] = edges[i] + width;
    }
    edges
}

/// The envelope's level at part `at` of `stage`, for a full envelope (released from Sustain).
fn stage_level(stage: Stage, at: f32, sustain: f32) -> f32 {
    let at = at as f64;
    match stage {
        Stage::Idle => 0.0,
        Stage::Attack => attack_level(at) as f32,
        Stage::Hold => 1.0,
        Stage::Decay => sustain + (1.0 - sustain) * fall_level(at) as f32,
        Stage::Sustain => sustain,
        Stage::Release => sustain * fall_level(at) as f32,
    }
}

/// Where the dot is in the graph, as parts of its width and height (0: the bottom).
fn envelope_dot(params: &SemlaParams, live: Snapshot) -> (f32, f32) {
    let edges = stage_edges(params);
    let (stage, at) = match live.stage {
        Stage::Idle => return (0.0, 0.0),
        Stage::Attack => (0, live.progress),
        Stage::Hold => (1, live.progress),
        Stage::Decay => (2, live.progress),
        Stage::Sustain => (3, 0.5),
        Stage::Release => (4, live.progress),
    };
    (
        edges[stage] + at * (edges[stage + 1] - edges[stage]),
        live.level,
    )
}

/// The envelope's shape in `rect`, with a dot where it is now.
fn draw_envelope(ui: &egui::Ui, rect: Rect, s: f32, params: &SemlaParams, live: Snapshot) {
    let painter = ui.painter();
    painter.rect(
        rect,
        corner_radius(s),
        BACKGROUND,
        Stroke::new(1.0_f32, BORDER),
        egui::StrokeKind::Inside,
    );
    let plot = rect.shrink(8.0 * s);
    let point = |x: f32, y: f32| {
        Pos2::new(
            plot.left() + x * plot.width(),
            plot.bottom() - y * plot.height(),
        )
    };
    for y in [0.0, 0.5, 1.0] {
        let colour = if y == 0.0 { BORDER } else { FIELD };
        painter.hline(
            plot.x_range(),
            point(0.0, y).y,
            Stroke::new(1.0_f32, colour),
        );
    }
    let edges = stage_edges(params);
    let sustain = params.env_sustain.value();
    let stages = [
        Stage::Attack,
        Stage::Hold,
        Stage::Decay,
        Stage::Sustain,
        Stage::Release,
    ];
    let mut points = Vec::with_capacity(stages.len() * (STAGE_POINTS + 1));
    for (i, stage) in stages.into_iter().enumerate() {
        for j in 0..=STAGE_POINTS {
            let at = j as f32 / STAGE_POINTS as f32;
            points.push(point(
                edges[i] + at * (edges[i + 1] - edges[i]),
                stage_level(stage, at, sustain),
            ));
        }
    }
    painter.add(Shape::line(points, Stroke::new(OUT_WIDTH * s, ORANGE)));
    let (x, y) = envelope_dot(params, live);
    let colour = if live.stage == Stage::Idle {
        DIM_TEXT
    } else {
        BLUE
    };
    painter.circle_filled(point(x, y), 3.5 * s, colour);
    crate::help::tip_at(ui, rect, "envelope", t().envelope_tip);
}

/// The cutoff in effect: the knob's, moved by Cutoff Fine and `octaves`.
fn effective_cutoff(params: &SemlaParams, octaves: f32) -> f64 {
    let fine = fine_octaves(params.cutoff_fine.value() as f64);
    modulated_cutoff(params.cutoff.value() as f64, octaves as f64 + fine)
}

/// The curve the RESPONSE panel shows for the parameters as they are, the cutoff and Mode
/// moved as `live` says, at the rate the filter runs at.
fn curve_of(params: &SemlaParams, sample_rate: f32, live: Snapshot) -> Curve {
    Curve {
        model: params.model.value().model(),
        cutoff: effective_cutoff(params, live.octaves),
        resonance: params.resonance.value() as f64,
        mode: live.mode_from(params.mode.value() as f64),
        bp: params.bp.value(),
        mix: params.mix.value() as f64,
        low_cut: crate::low_cut_hz(params.low_cut.value()),
        tone: crate::tone_hz(params.tone.value()),
        slope: params.slope.value().slope(),
        tone_model: params.tone_model.value().model(),
        tone_res: params.tone_res.value() as f64,
        bass_comp: params.bass_comp.value() as f64,
        rate: sample_rate as f64
            * effective_factor(
                params.oversampling.value().factor(),
                params.model.value().model(),
            )
            .times() as f64,
    }
}

/// The filter's low-level response in `rect`: frequency across (20 Hz–20 kHz, logarithmic), dB
/// up, with its grid, and labelled as the low-level response (it doesn't show the saturation).
fn draw_response(ui: &egui::Ui, rect: Rect, s: f32, curve: &Curve) {
    let painter = ui.painter();
    painter.rect(
        rect,
        corner_radius(s),
        BACKGROUND,
        Stroke::new(1.0_f32, BORDER),
        egui::StrokeKind::Inside,
    );
    let plot = rect.shrink(2.0 * s);
    let x_of = |hz: f64| {
        plot.left()
            + ((hz / RESPONSE_LOW_HZ).ln() / (RESPONSE_HIGH_HZ / RESPONSE_LOW_HZ).ln()) as f32
                * plot.width()
    };
    let y_of = |db: f64| {
        let db = db.clamp(RESPONSE_BOTTOM_DB - 6.0, RESPONSE_TOP_DB + 6.0);
        plot.top()
            + ((RESPONSE_TOP_DB - db) / (RESPONSE_TOP_DB - RESPONSE_BOTTOM_DB)) as f32
                * plot.height()
    };
    let font = FontId::proportional(BUTTON_FONT_SIZE * s);
    let inset = SCOPE_TEXT_INSET * s;
    // The grid: 0 dB brighter.
    for db in RESPONSE_GRID_DB {
        let colour = if db == 0.0 { BORDER } else { FIELD };
        painter.hline(plot.x_range(), y_of(db), Stroke::new(1.0_f32, colour));
    }
    for (hz, label) in RESPONSE_GRID_HZ {
        let x = x_of(hz);
        painter.vline(x, plot.y_range(), Stroke::new(1.0_f32, FIELD));
        let drawn = painter.text(
            Pos2::new(x + 3.0 * s, plot.bottom() - inset / 2.0),
            Align2::LEFT_BOTTOM,
            label,
            font.clone(),
            DIM_TEXT,
        );
        crate::widgets::log_text(label, rect, drawn, false);
    }
    for db in [20.0, -20.0] {
        let label = format!("{db:+.0} dB").replace('-', "−");
        let drawn = painter.text(
            Pos2::new(plot.right() - inset, y_of(db)),
            Align2::RIGHT_CENTER,
            &label,
            font.clone(),
            DIM_TEXT,
        );
        crate::widgets::log_text(&label, rect, drawn, false);
    }

    let points: Vec<Pos2> = (0..RESPONSE_POINTS)
        .map(|i| {
            let hz = RESPONSE_LOW_HZ
                * (RESPONSE_HIGH_HZ / RESPONSE_LOW_HZ)
                    .powf(i as f64 / (RESPONSE_POINTS - 1) as f64);
            let hz = hz.min(curve.rate * 0.4999);
            Pos2::new(x_of(hz), y_of(curve.db_at(hz)))
        })
        .collect();
    let clip = painter.with_clip_rect(rect.shrink(1.0));
    clip.add(Shape::line(points, Stroke::new(OUT_WIDTH * s, ORANGE)));

    // What it is, at the top left.
    let drawn = painter.text(
        Pos2::new(
            rect.left() + inset,
            rect.top() + inset + BUTTON_FONT_SIZE * s / 2.0,
        ),
        Align2::LEFT_CENTER,
        t().response_legend,
        font,
        DIM_TEXT,
    );
    crate::widgets::log_text(t().response_legend, rect, drawn, false);
    crate::help::tip_at(ui, rect, "response", t().response_tip);
}

/// A row of buttons across `row`, one per value of an enum parameter, the current one lit.
#[allow(clippy::too_many_arguments)]
fn choices<T: Enum + PartialEq + Copy + 'static>(
    ui: &egui::Ui,
    s: f32,
    row: Rect,
    id: &str,
    values: &[T],
    labels: &[&str],
    param: &EnumParam<T>,
    setter: &ParamSetter,
    tip: &str,
    lock: Option<Lock<T>>,
) {
    enabled_choices(
        ui, s, row, id, values, labels, param, setter, tip, lock, true,
    );
}

/// [`choices`], all of them dimmed (and none lit) where not `enabled`.
#[allow(clippy::too_many_arguments)]
fn enabled_choices<T: Enum + PartialEq + Copy + 'static>(
    ui: &egui::Ui,
    s: f32,
    row: Rect,
    id: &str,
    values: &[T],
    labels: &[&str],
    param: &EnumParam<T>,
    setter: &ParamSetter,
    tip: &str,
    lock: Option<Lock<T>>,
    enabled: bool,
) {
    let gap = BUTTON_GAP_IN_ROW * s;
    let width = (row.width() - gap * (values.len() - 1) as f32) / values.len() as f32;
    let current = param.value();
    // What is lit: the value in effect (a locked value shows the one it stands for).
    let shown = match lock {
        Some(lock) if lock.locked == current => lock.instead,
        _ => current,
    };
    for (i, (&value, label)) in values.iter().zip(labels).enumerate() {
        let rect = Rect::from_min_size(
            Pos2::new(row.left() + i as f32 * (width + gap), row.top()),
            Vec2::new(width, row.height()),
        );
        let key = (id, i);
        let locked = lock.filter(|lock| lock.locked == value);
        let (lit, free) = (enabled && value == shown, enabled && locked.is_none());
        if crate::widgets::text_button(ui, s, key, rect, label, lit, free) && value != current {
            setter.begin_set_parameter(param);
            setter.set_parameter(param, value);
            setter.end_set_parameter(param);
        }
        crate::help::tip_at(ui, rect, key, locked.map_or(tip, |lock| lock.tip));
    }
}

/// A choice that can't be made now: `locked` acts as `instead` (shown lit in its place), its
/// button is dimmed and says why (`tip`).
#[derive(Clone, Copy)]
struct Lock<T> {
    locked: T,
    instead: T,
    tip: &'static str,
}

/// Copy the latest samples from the scope, and every [`METER_INTERVAL`] measure the input's pitch
/// and both levels on them.
fn measure(ui: &egui::Ui, scope: &Scope, editor_ui: &mut EditorUi) {
    scope.latest(SCOPE_SAMPLES, &mut editor_ui.input, &mut editor_ui.output);
    let now = ui.input(|input| input.time);
    let due = match editor_ui.measured_at {
        Some(at) => now - at >= METER_INTERVAL || now < at,
        None => true,
    };
    if !due {
        return;
    }
    editor_ui.measured_at = Some(now);
    let latest = |signal: &[f32]| -> std::ops::Range<usize> {
        signal.len().saturating_sub(METER_SAMPLES)..signal.len()
    };
    let input = &editor_ui.input[latest(&editor_ui.input)];
    let output = &editor_ui.output[latest(&editor_ui.output)];
    editor_ui.pitch = crate::meter::fundamental(input, scope.sample_rate());
    editor_ui.rms_in = crate::meter::rms_db(input);
    editor_ui.rms_out = crate::meter::rms_db(output);
}

/// The oscilloscope in `rect`: the input (dim) and the output (bright) from the latest rising
/// zero crossing of the output, over three periods of the input's pitch; the height follows the
/// peak shown, in steps.
fn draw_scope(ui: &egui::Ui, rect: Rect, s: f32, sample_rate: f32, editor_ui: &EditorUi) {
    let painter = ui.painter();
    painter.rect(
        rect,
        corner_radius(s),
        BACKGROUND,
        Stroke::new(1.0_f32, BORDER),
        egui::StrokeKind::Inside,
    );
    // The zero line, and halfway up and down.
    for (y, colour) in [(0.0, BORDER), (0.5, FIELD), (-0.5, FIELD)] {
        let y = rect.center().y - y * rect.height() / 2.0;
        painter.hline(rect.x_range().shrink(1.0), y, Stroke::new(1.0_f32, colour));
    }

    let seconds = editor_ui
        .pitch
        .map(|hz| (SCOPE_PERIODS / hz).clamp(MIN_SCOPE_TIME, MAX_SCOPE_TIME))
        .unwrap_or(DEFAULT_SCOPE_TIME);
    let show = ((seconds * sample_rate) as usize).max(2);
    let (input, output) = (&editor_ui.input, &editor_ui.output);
    let peak_all = output
        .iter()
        .rev()
        .take(show * 4)
        .fold(0.0_f32, |m, x| m.max(x.abs()));
    let start = crate::meter::trigger(output, show, 0.05 * peak_all);
    let end = (start + show).min(output.len());
    let shown = start..end;
    let peak = output[shown.clone()]
        .iter()
        .chain(&input[shown.clone()])
        .fold(0.0_f32, |m, x| m.max(x.abs()));
    let range = SCOPE_RANGES
        .into_iter()
        .find(|&r| r >= peak)
        .unwrap_or(SCOPE_RANGES[SCOPE_RANGES.len() - 1]);

    let trace = rect.shrink(2.0 * s);
    let clip = ui.painter().with_clip_rect(rect.shrink(1.0));
    for (signal, colour, width) in [
        (&input[shown.clone()], IN_COLOUR, IN_WIDTH),
        (&output[shown.clone()], ORANGE, OUT_WIDTH),
    ] {
        let points = trace_points(signal, show, trace, range);
        if points.len() >= 2 {
            clip.add(Shape::line(points, Stroke::new(width * s, colour)));
        }
    }

    // The legend at the top left, the time and the range at the top right.
    let font = FontId::proportional(BUTTON_FONT_SIZE * s);
    let inset = SCOPE_TEXT_INSET * s;
    let row = rect.top() + inset + BUTTON_FONT_SIZE * s / 2.0;
    let mut x = rect.left() + inset;
    for (text, colour) in [(t().legend_out, ORANGE), (t().legend_in, IN_COLOUR)] {
        let drawn = painter.text(
            Pos2::new(x, row),
            Align2::LEFT_CENTER,
            text,
            font.clone(),
            colour,
        );
        crate::widgets::log_text(text, rect, drawn, false);
        x = drawn.right() + 2.0 * inset;
    }
    let label = format!("{:.0} ms   ±{}", seconds * 1000.0, range_text(range));
    let drawn = painter.text(
        Pos2::new(rect.right() - inset, row),
        Align2::RIGHT_CENTER,
        &label,
        font,
        DIM_TEXT,
    );
    crate::widgets::log_text(&label, rect, drawn, false);
    crate::help::tip_at(ui, rect, "scope", t().scope_tip);
}

/// The points of a trace of `signal` across `rect`, `show` samples wide, `range` at the edges.
/// More samples than pixels: each column's lowest and highest, so nothing is lost between them.
fn trace_points(signal: &[f32], show: usize, rect: Rect, range: f32) -> Vec<Pos2> {
    let y = |v: f32| rect.center().y - (v / range).clamp(-1.2, 1.2) * rect.height() / 2.0;
    let x = |i: usize| rect.left() + i as f32 / (show - 1) as f32 * rect.width();
    let columns = rect.width().max(1.0) as usize;
    if signal.len() <= 2 * columns {
        return signal
            .iter()
            .enumerate()
            .map(|(i, &v)| Pos2::new(x(i), y(v)))
            .collect();
    }
    let mut points = Vec::with_capacity(2 * columns);
    for column in 0..columns {
        let from = column * signal.len() / columns;
        let to = ((column + 1) * signal.len() / columns).max(from + 1);
        let (low, high) = signal[from..to]
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
        let px = rect.left() + (column as f32 + 0.5) / columns as f32 * rect.width();
        points.push(Pos2::new(px, y(low)));
        points.push(Pos2::new(px, y(high)));
    }
    points
}

/// 0.5, 1, 20: a scope range as text.
fn range_text(range: f32) -> String {
    if range < 1.0 {
        format!("{range}")
    } else {
        format!("{range:.0}")
    }
}

/// Under the scope: the input's pitch, then the RMS levels in and out.
fn meters(ui: &egui::Ui, row: Rect, s: f32, editor_ui: &EditorUi) {
    let db = |level: f32| {
        if level < crate::meter::SILENCE_DB {
            "–".to_owned()
        } else {
            format!("{level:.1} dB").replace('-', "−")
        }
    };
    let pitch = editor_ui
        .pitch
        .map(|hz| format!("{hz:.1} Hz"))
        .unwrap_or_else(|| "–".to_owned());
    let items = [
        (t().pitch_in, pitch, 0.4),
        (t().rms_in, db(editor_ui.rms_in), 0.3),
        (t().rms_out, db(editor_ui.rms_out), 0.3),
    ];
    let font = FontId::proportional(BUTTON_FONT_SIZE * s);
    let mut left = row.left();
    for (label, value, share) in items {
        let room = Rect::from_min_size(
            Pos2::new(left, row.top()),
            Vec2::new(share * row.width(), row.height()),
        );
        let y = room.center().y;
        let drawn_label = ui.painter().text(
            Pos2::new(room.left(), y),
            Align2::LEFT_CENTER,
            label,
            font.clone(),
            DIM_TEXT,
        );
        crate::widgets::log_text(label, room, drawn_label, false);
        let value_room = room.with_min_x(drawn_label.right());
        let drawn_value = ui.painter().text(
            Pos2::new(drawn_label.right() + 5.0 * s, y),
            Align2::LEFT_CENTER,
            &value,
            font.clone(),
            TEXT,
        );
        crate::widgets::log_text(&value, value_room, drawn_value, false);
        crate::help::tip_at(ui, room, ("meter", label), t().meter_tip);
        left = room.right();
    }
}

/// The kind of plugin, the plugin's name, and the help and language buttons, on the window's
/// background above the panels.
/// Returns the free room on either side of the name.
fn title_strip(ui: &egui::Ui, strip: Rect, s: f32, kind: Kind) -> (Rect, Rect) {
    let kind_text = match kind {
        Kind::Effect => t().effect,
        Kind::Instrument => t().instrument,
        Kind::NoteFx => t().note_fx,
    };
    let font = FontId::proportional(BUTTON_FONT_SIZE * s);
    let drawn = ui.painter().text(
        Pos2::new(strip.left() + PANEL_PADDING * s, strip.center().y),
        Align2::LEFT_CENTER,
        kind_text,
        font,
        DIM_TEXT,
    );
    let right = strip.right() - (SEQUENCER_BUTTON_WIDTH + SEQUENCER_BUTTON_GAP) * s;
    let buttons = language_buttons(ui, strip.with_max_x(right), s);
    let name = <crate::Semla as nih_plug::prelude::Plugin>::NAME.to_uppercase();
    let name_drawn = ui.painter().text(
        strip.center(),
        Align2::CENTER_CENTER,
        &name,
        FontId::new(
            PANEL_TITLE_FONT_SIZE * s,
            egui::FontFamily::Name(BOLD.into()),
        ),
        TEXT,
    );
    crate::widgets::log_text(&name, strip, name_drawn, false);
    crate::widgets::log_text(kind_text, strip, drawn, false);
    crate::help::tip_at(ui, drawn, "kind", t().kind_tip);
    let gap = SEQUENCER_BUTTON_GAP * s;
    (
        strip
            .with_min_x(drawn.right() + gap)
            .with_max_x(name_drawn.left() - gap),
        strip
            .with_min_x(name_drawn.right() + gap)
            .with_max_x(buttons - gap),
    )
}

/// The button at the right of `strip` that unfolds the SEQUENCER panel to the right, and folds it in: an
/// arrow the way it goes, and a dot while Seq is on.
fn sequencer_button(
    ui: &egui::Ui,
    strip: Rect,
    s: f32,
    params: &SemlaParams,
    editor_ui: &mut EditorUi,
) {
    let size = Vec2::new(SEQUENCER_BUTTON_WIDTH, SEQUENCER_BUTTON_HEIGHT) * s;
    let rect = Rect::from_min_size(
        Pos2::new(strip.right() - size.x, strip.center().y - size.y / 2.0),
        size,
    );
    let unfolded = params.state.sequencer_panel();
    let id = "sequencer-panel";
    if crate::widgets::text_button(ui, s, id, rect, t().sequencer_button, unfolded, true) {
        fold_sequencer(params, editor_ui, !unfolded);
    }
    // The arrow on the panel's side while it is in, on the other while it is out; the dot opposite.
    let side = if unfolded { -1.0 } else { 1.0 };
    let at = |x: f32, y: f32| rect.center() + Vec2::new(side * x, y) * s;
    let colour = if unfolded { BACKGROUND } else { TEXT };
    ui.painter().add(Shape::convex_polygon(
        vec![at(19.0, -3.5), at(24.0, 0.0), at(19.0, 3.5)],
        colour,
        Stroke::NONE,
    ));
    if params.seq_on.value() {
        let colour = if unfolded { BACKGROUND } else { BLUE };
        ui.painter()
            .circle_filled(at(-21.5, 0.0), SEQUENCER_DOT * s, colour);
    }
    crate::help::tip_at(ui, rect, id, t().sequencer_button_tip);
}

/// Unfold the SEQUENCER panel or fold it in, and ask for the window's new size. (It is drawn so when
/// the window has it: [`follow_size`].)
fn fold_sequencer(params: &SemlaParams, editor_ui: &mut EditorUi, unfolded: bool) {
    params.state.set_sequencer_panel(unfolded);
    // (Unfolded in a window the host didn't make wider: folded in, it is as wide as it should be.)
    if std::mem::take(&mut editor_ui.squeezed) && !unfolded {
        return;
    }
    let size = size_with(params.editor_state.size(), unfolded);
    params.editor_state.set_requested_size(size);
    editor_ui.asked = Some(size);
}

/// The scale of a window of this size, with the sequencer unfolded or not.
fn scale_of(size: Vec2, sequencer: bool) -> f32 {
    let width = WIDTH as f32 + if sequencer { UNFOLDED_WIDTH } else { 0.0 };
    (size.x / width).min(size.y / HEIGHT as f32)
}

/// The window's size after the sequencer is unfolded (or folded in) in one of `size`: the same height
/// and scale, so nothing else moves. Unfolded and folded in again it is exactly what it was.
fn size_with((width, height): (u32, u32), unfolded: bool) -> (u32, u32) {
    let panel = |width: u32, sequencer| {
        let size = Vec2::new(width as f32, height as f32);
        (UNFOLDED_WIDTH * scale_of(size, sequencer)).round() as u32
    };
    if unfolded {
        return (width + panel(width, false), height);
    }
    // (The one that unfolds to this, where rounding would miss it by a pixel.)
    let near = width.saturating_sub(panel(width, true));
    let width = (near.saturating_sub(2)..=near + 2)
        .find(|&folded| folded + panel(folded, false) == width)
        .unwrap_or(near);
    (width, height)
}

/// At the start of each frame, in a window that is `actual` large: the sequencer is drawn unfolded or
/// not as it should be, once the window has the size for it. And a size that came another way than by
/// the window itself, with a project or preset loaded while it is open, is asked for here (nih-plug
/// asks the host, but the window inside the host's stays as it was).
fn follow_size(params: &SemlaParams, editor_ui: &mut EditorUi, actual: Vec2) {
    let state = &params.editor_state;
    let size = state.size();
    let close = |a: u32, b: f32| (a as f32 - b).abs() <= 1.0;
    let there = close(size.0, actual.x) && close(size.1, actual.y);
    if size != editor_ui.size {
        editor_ui.size = size;
        editor_ui.waited = 0;
    }
    if !there {
        editor_ui.waited += 1;
        match editor_ui.waited {
            SIZE_FRAMES => state.set_requested_size(size),
            // The host says no: it is the size it is.
            GIVE_UP_FRAMES.. => {
                let actual = EguiState::from_size(actual.x.round() as u32, actual.y.round() as u32);
                if let Some(actual) = Arc::into_inner(actual) {
                    PersistentField::set(state, actual);
                }
            }
            _ => {}
        }
        return;
    }
    if let Some(asked) = editor_ui.asked.take() {
        editor_ui.squeezed = params.state.sequencer_panel() && asked != size;
    }
    editor_ui.sequencer = params.state.sequencer_panel();
}

/// "?" and EN / SV at the right of `strip`. Returns where they begin.
fn language_buttons(ui: &egui::Ui, strip: Rect, s: f32) -> f32 {
    let (width, height) = (LANGUAGE_BUTTON_WIDTH * s, LANGUAGE_BUTTON_HEIGHT * s);
    let mut x = strip.right() - 2.0 * width - BUTTON_GAP * s;
    let y = strip.center().y - height / 2.0;
    let help = Rect::from_min_size(
        Pos2::new(x - HELP_BUTTON_GAP * s - height, y),
        Vec2::splat(height),
    );
    let on = crate::help::on();
    if crate::widgets::text_button(ui, s, "help-tips", help, "?", on, true) {
        crate::help::set(!on);
    }
    // Always shown: it is how to get the help tips back.
    ui.interact(help, Id::new("help-tips-tip"), Sense::hover())
        .on_hover_text(t().help_tooltip);
    for lang in Lang::ALL {
        let rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(width, height));
        if crate::widgets::text_button(
            ui,
            s,
            ("language", lang.code()),
            rect,
            lang.code(),
            i18n::lang() == lang,
            true,
        ) {
            i18n::set_lang(lang);
        }
        crate::help::tip_at(ui, rect, ("language", lang.code()), t().language_tooltip);
        x += width + BUTTON_GAP * s;
    }
    help.left()
}

/// A panel: rounded, framed, with `title` centred in its title strip. Returns the room inside it.
fn panel(ui: &egui::Ui, rect: Rect, s: f32, title: &str) -> Rect {
    let radius = CornerRadius::same((PANEL_RADIUS as f32 * s).round() as u8);
    let painter = ui.painter();
    painter.rect(
        rect,
        radius,
        PANEL,
        Stroke::new(1.0_f32, BORDER),
        egui::StrokeKind::Inside,
    );
    let drawn = painter.text(
        Pos2::new(rect.center().x, rect.top() + PANEL_HEADER * s / 2.0),
        Align2::CENTER_CENTER,
        title,
        FontId::new(
            PANEL_TITLE_FONT_SIZE * s,
            egui::FontFamily::Name(BOLD.into()),
        ),
        TEXT,
    );
    crate::widgets::log_text(
        title,
        rect.with_max_y(rect.top() + PANEL_HEADER * s),
        drawn,
        false,
    );
    Rect::from_min_max(
        Pos2::new(
            rect.left() + PANEL_PADDING * s,
            rect.top() + PANEL_HEADER * s,
        ),
        Pos2::new(
            rect.right() - PANEL_PADDING * s,
            rect.bottom() - PANEL_PADDING * s,
        ),
    )
}

pub(crate) fn corner_radius(s: f32) -> CornerRadius {
    CornerRadius::same((CORNER_RADIUS as f32 * s).round() as u8)
}

/// Open Sans for everything (egui's own fonts are not built in, see vendor/README.md): Regular
/// for the proportional and monospace families, Bold as the [`BOLD`] family for the titles.
fn fonts() -> egui::FontDefinitions {
    const REGULAR: &str = "Open Sans";
    let mut fonts = egui::FontDefinitions::empty();
    for (name, bytes) in [
        (
            REGULAR,
            &include_bytes!("../assets/fonts/OpenSans-Regular.ttf")[..],
        ),
        (
            BOLD,
            &include_bytes!("../assets/fonts/OpenSans-Bold.ttf")[..],
        ),
    ] {
        fonts.font_data.insert(
            name.to_owned(),
            Arc::new(egui::FontData::from_static(bytes)),
        );
    }
    for (family, font) in [
        (egui::FontFamily::Proportional, REGULAR),
        (egui::FontFamily::Monospace, REGULAR),
        (egui::FontFamily::Name(BOLD.into()), BOLD),
    ] {
        fonts.families.insert(family, vec![font.to_owned()]);
    }
    fonts
}

/// Flat dark look for egui's own widgets (the text field, menus, tooltips): no shadows, no
/// strokes, 3 px corners.
fn visuals() -> egui::Visuals {
    let mut visuals = egui::Visuals::dark();
    let radius = CornerRadius::same(CORNER_RADIUS);
    visuals.window_shadow = egui::Shadow::NONE;
    visuals.popup_shadow = egui::Shadow::NONE;
    visuals.panel_fill = BACKGROUND;
    visuals.window_fill = BACKGROUND;
    visuals.extreme_bg_color = BACKGROUND;
    visuals.text_cursor.stroke = Stroke::new(1.5_f32, BLUE);
    visuals.override_text_color = Some(TEXT);
    visuals.selection.bg_fill = ORANGE_DIM;
    visuals.selection.stroke = Stroke::NONE;
    for (widget, fill) in [
        (&mut visuals.widgets.noninteractive, BACKGROUND),
        (&mut visuals.widgets.inactive, FIELD),
        (&mut visuals.widgets.hovered, BUTTON_HOVER),
        (&mut visuals.widgets.active, BUTTON_HOVER),
        (&mut visuals.widgets.open, BUTTON_HOVER),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = Stroke::NONE;
        widget.fg_stroke = Stroke::new(1.0_f32, TEXT);
        widget.corner_radius = radius;
        widget.expansion = 0.0;
    }
    visuals
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::layout::{self, Drawn};
    use nih_plug::prelude::BoolParam;

    /// One frame of the editor at `size`, with `events`.
    fn frame(
        ctx: &egui::Context,
        params: &SemlaParams,
        scope: &Scope,
        kind: Kind,
        size: Vec2,
        events: Vec<egui::Event>,
        time: f64,
    ) {
        let mut editor_ui = EditorUi::default();
        frame_with(
            ctx,
            params,
            scope,
            kind,
            size,
            (events, time),
            at_rest(),
            &mut editor_ui,
        );
    }

    /// [`frame`] with the editor's own state, kept between frames, and what the audio thread says.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn frame_with(
        ctx: &egui::Context,
        params: &SemlaParams,
        scope: &Scope,
        kind: Kind,
        size: Vec2,
        (events, time): (Vec<egui::Event>, f64),
        live: Snapshot,
        editor_ui: &mut EditorUi,
    ) {
        let host = crate::preview::NoHost;
        let setter = ParamSetter::new(&host);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events,
            time: Some(time),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    draw_editor(ui, params, scope, live, &setter, kind, editor_ui)
                });
        });
    }

    pub(super) fn at_rest() -> Snapshot {
        Live::default().snapshot()
    }

    pub(super) fn full() -> Vec2 {
        Vec2::new(WIDTH as f32, HEIGHT as f32)
    }

    /// The window's size at scale 1.
    pub(super) fn size_for(sequencer: bool) -> (u32, u32) {
        match sequencer {
            true => size_with((WIDTH, HEIGHT), true),
            false => (WIDTH, HEIGHT),
        }
    }

    /// A scope with a 110 Hz saw through the engine (OTA, Drive +6 dB, 2×), as the plugin would
    /// fill it.
    fn playing_scope(cutoff: f64, resonance: f64) -> Scope {
        let scope = Scope::default();
        let settings = crate::engine::Settings {
            cutoff,
            resonance,
            drive_db: 6.0,
            ..Default::default()
        };
        let mut engine =
            crate::engine::Engine::new(48_000.0, crate::oversampling::Factor::X2, settings);
        let latency = engine.latency() as usize;
        let saw = |i: usize| ((i as f64 * 110.0 / 48_000.0) % 1.0 - 0.5) as f32;
        for i in 0..20_000 {
            let (l, _) = engine.process(saw(i) as f64, saw(i) as f64);
            // The dry signal delayed as the plugin delays it.
            scope.push(saw(i.saturating_sub(latency)), l as f32);
        }
        scope
    }

    /// Every text drawn at the smallest window size, in `lang`, for `kind`.
    fn texts_at_smallest_size(lang: Lang, kind: Kind, scope: &Scope) -> Vec<Drawn> {
        texts_at_smallest_size_with(lang, kind, scope, &SemlaParams::default(), false)
    }

    /// The parameters with this model and oversampling, the rest at their defaults.
    fn params_with(model: ModelParam, oversampling: OversamplingParam) -> SemlaParams {
        SemlaParams {
            model: EnumParam::new("Model", model),
            oversampling: EnumParam::new("Oversampling", oversampling).non_automatable(),
            ..SemlaParams::default()
        }
    }

    /// The OTA model at 1× (an old project, or the host's doing): 1× locked.
    fn ota_at_1x() -> SemlaParams {
        params_with(ModelParam::Ota, OversamplingParam::X1)
    }

    fn texts_at_smallest_size_with(
        lang: Lang,
        kind: Kind,
        scope: &Scope,
        params: &SemlaParams,
        sequencer: bool,
    ) -> Vec<Drawn> {
        i18n::set_lang(lang);
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts());
        let size = min_size(sequencer);
        params.state.set_sequencer_panel(sequencer);
        let mut editor_ui = EditorUi {
            sequencer,
            ..EditorUi::default()
        };
        let mut draw = |time| {
            let events = (vec![], time);
            let live = at_rest();
            frame_with(
                &ctx,
                params,
                scope,
                kind,
                size,
                events,
                live,
                &mut editor_ui,
            );
        };
        // Two frames: the first lays out the fonts.
        draw(0.0);
        layout::take();
        draw(1.0);
        layout::take()
    }

    #[test]
    fn every_text_fits_at_the_smallest_size_in_both_languages() {
        // Silent, and playing (the meters' numbers at their widest: a pitch over 100 Hz, levels).
        // (And with 1× locked, OTA at 1×; and the noise on and free, at its widest.)
        let noisy = SemlaParams {
            noise: crate::percent_param("Noise", 1.0),
            noise_mode: EnumParam::new("Noise Mode", NoiseModeParam::Free),
            // (And Low Cut and Tone at their longest.)
            low_cut: crate::low_cut_param(999.0),
            tone: crate::tone_param(19_960.0),
            slope: EnumParam::new("Slope", SlopeParam::Db24),
            ..SemlaParams::default()
        };
        // The envelope's knobs at their longest texts, with the trigger Audio (Threshold on, and
        // Velocity and Legato dimmed).
        let wide = SemlaParams {
            env_attack: crate::time_param("Attack", 10.0, 0.0005),
            env_hold: crate::hold_param(0.999),
            env_decay: crate::time_param("Decay", 10.0, 0.001),
            env_sustain: crate::percent_param("Sustain", 1.0),
            env_release: crate::time_param("Release", 0.888, 0.001),
            env_amount: crate::amount_param(-7.88),
            env_velocity: crate::percent_param("Velocity", 1.0),
            keytrack: crate::percent_param("Keytrack", 1.0),
            glide: crate::glide_param(1.0),
            env_trigger: EnumParam::new("Trigger", TriggerParam::Audio),
            env_threshold: crate::decibel_param("Threshold", -48.8, -60.0, 0.0),
            vintage: crate::percent_param("Vintage", 1.0),
            // (And the sequencer's: Swing at its longest.)
            seq_on: BoolParam::new("Seq On", true),
            seq_swing: crate::swing_param(0.688),
            seq_gate_length: crate::gate_length_param(1.0),
            seq_smooth: crate::percent_param("Seq Smooth", 1.0),
            ..SemlaParams::default()
        };
        // Tone's Ladder: its knobs on, at their longest, and the slope dimmed.
        let ladder = SemlaParams {
            tone: crate::tone_param(19_960.0),
            tone_model: EnumParam::new("Tone Model", ToneModelParam::Ladder),
            tone_res: crate::resonance_param("Tone Res", 0.88),
            bass_comp: crate::percent_param("Bass Comp", 1.0),
            ..SemlaParams::default()
        };
        let params = [SemlaParams::default(), ota_at_1x(), noisy, wide, ladder];
        // (And the last an old project, with the button for Keytrack.)
        params[3].state.set(crate::state::State::default());
        // Each with the sequencer folded in, and unfolded.
        let shown = [
            (Scope::default(), &params[0]),
            (playing_scope(2000.0, 0.9), &params[0]),
            (Scope::default(), &params[1]),
            (Scope::default(), &params[2]),
            (Scope::default(), &params[3]),
            (Scope::default(), &params[4]),
        ];
        for (scope, params, sequencer) in shown
            .iter()
            .flat_map(|(scope, params)| [(scope, params, false), (scope, params, true)])
        {
            for lang in Lang::ALL {
                for kind in Kind::ALL {
                    let texts = texts_at_smallest_size_with(lang, kind, scope, params, sequencer);
                    assert!(texts.len() >= 17, "{lang:?}: only {} texts", texts.len());
                    // Each text inside its room (a button, a label's space).
                    for text in &texts {
                        assert!(
                            text.drawn.min.x >= text.room.min.x - 0.5
                                && text.drawn.max.x <= text.room.max.x + 0.5,
                            "{lang:?} {kind:?}: {:?} doesn't fit: {:?} in {:?}",
                            text.text,
                            text.drawn,
                            text.room,
                        );
                    }
                    // Nothing on top of anything else: buttons, and the text of labels and titles.
                    let boxes: Vec<_> = texts
                        .iter()
                        .map(|t| (&t.text, if t.button { t.room } else { t.drawn }))
                        .collect();
                    for (i, (a, a_box)) in boxes.iter().enumerate() {
                        for (b, b_box) in &boxes[i + 1..] {
                            let overlap = a_box.intersect(*b_box);
                            assert!(
                                overlap.width() <= 0.5 || overlap.height() <= 0.5,
                                "{lang:?} {kind:?}: {a:?} {a_box:?} and {b:?} {b_box:?} overlap",
                            );
                        }
                    }
                    // Everything inside the window.
                    for (text, rect) in &boxes {
                        assert!(
                            rect.min.x >= -0.5
                                && rect.min.y >= -0.5
                                && rect.max.x <= min_size(sequencer).x + 0.5
                                && rect.max.y <= MIN_HEIGHT + 0.5,
                            "{lang:?}: {text:?} outside the window: {rect:?}",
                        );
                    }
                }
            }
        }
    }

    /// The names in the FILTER panel's two rows don't run together: at least this between them, at scale 1.
    const NAME_GAP: f32 = 6.0;

    #[test]
    fn the_filters_names_dont_run_together() {
        let params = SemlaParams::default();
        for lang in Lang::ALL {
            let texts = texts_at_smallest_size_with(lang, KIND, &Scope::default(), &params, false);
            let scale = (min_size(false).x / WIDTH as f32).min(MIN_HEIGHT / HEIGHT as f32);
            let find = |name: &str| {
                let found: Vec<_> = texts.iter().filter(|t| t.text == name).collect();
                found.first().unwrap_or_else(|| panic!("{name}")).drawn
            };
            for row in [
                "Cutoff,Resonance,Mode,Low Cut,Tone,Tone Res,Bass Comp",
                "Drive,Noise,Character,Asymmetry,Vintage,Mix,Output",
            ] {
                let names: Vec<_> = row.split(',').collect();
                for pair in names.windows(2) {
                    let (a, b) = (find(pair[0]), find(pair[1]));
                    assert_eq!(a.min.y, b.min.y, "{pair:?}: not in one row");
                    let gap = (b.min.x - a.max.x) / scale;
                    eprintln!("{lang:?} {pair:?}: {gap:.1}");
                    assert!(gap >= NAME_GAP, "{lang:?} {pair:?}: {gap} apart");
                }
            }
        }
    }

    /// Every knob opens its field on an Alt+click and on a double-click on its value, in all three
    /// panels, with a text that fits it at the smallest size; what is off doesn't.
    #[test]
    fn every_knob_can_be_typed_in() {
        let params = SemlaParams {
            low_cut: crate::low_cut_param(999.0),
            tone: crate::tone_param(19_960.0),
            tone_model: EnumParam::new("Tone Model", ToneModelParam::Ladder),
            env_attack: crate::time_param("Attack", 10.0, 0.0005),
            env_decay: crate::time_param("Decay", 10.0, 0.001),
            env_amount: crate::amount_param(-7.88),
            glide: crate::glide_param(1.0),
            seq_swing: crate::swing_param(0.688),
            ..SemlaParams::default()
        };
        params.state.set_sequencer_panel(true);
        let scope = Scope::default();
        let mut editor_ui = EditorUi {
            sequencer: true,
            ..EditorUi::default()
        };
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts());
        let mut now = 0.0;
        let mut draw = |events, pause: f64| {
            now += pause;
            let (size, live) = (min_size(true), at_rest());
            let events = (events, now);
            frame_with(
                &ctx,
                &params,
                &scope,
                KIND,
                size,
                events,
                live,
                &mut editor_ui,
            );
        };
        draw(vec![], 0.0);
        draw(vec![], 0.02);
        let click = |pos, modifiers| {
            [true, false].map(|pressed| {
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers,
                    },
                ]
            })
        };
        let knobs = "Cutoff,Cutoff Fine,Resonance,Mode,Low Cut,Tone,Tone Res,Bass Comp,Drive,Noise,Character,Asymmetry,Vintage,\
                     Mix,Output,Attack,Hold,Decay,Sustain,Release,Env Amount,Velocity,Keytrack,Glide,\
                     Threshold,Length,Swing,Gate Length,Cutoff Depth,Mode Depth,Smooth";
        for name in knobs.split(',') {
            let id = knob::id_of(name);
            for by_value in [false, true] {
                let target = if by_value {
                    Id::new(("knob value", name))
                } else {
                    id
                };
                let pos = ctx.read_response(target).expect(name).rect.center();
                draw(vec![], 1.0);
                let modifiers = match by_value {
                    true => egui::Modifiers::NONE,
                    false => egui::Modifiers::ALT,
                };
                for _ in 0..if by_value { 2 } else { 1 } {
                    for events in click(pos, modifiers) {
                        draw(events, 0.02);
                    }
                }
                layout::take();
                draw(vec![], 0.02);
                // (Threshold is off with the trigger Note.)
                let on = name != "Threshold";
                assert_eq!(crate::typing::is_open(&ctx, id), on, "{name} {by_value}");
                for text in layout::take() {
                    assert!(
                        text.drawn.min.x >= text.room.min.x - 0.5
                            && text.drawn.max.x <= text.room.max.x + 0.5,
                        "{name}: {text:?}"
                    );
                }
                let escape = egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                };
                draw(vec![escape], 0.02);
                assert!(!crate::typing::is_open(&ctx, id), "{name}");
            }
        }
    }

    /// Copy settings asks the window to write them; what it answers is shown for a while. Paste settings
    /// asks it to read, and sets them, unfolding the sequencer if they say so; or says why not.
    #[test]
    fn settings_are_copied_and_pasted() {
        use copying::Message;
        use egui_baseview::ClipboardAnswer;
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts());
        let scope = Scope::default();
        let params = SemlaParams::default();
        let from = SemlaParams {
            env_legato: BoolParam::new("Env Legato", true),
            ..SemlaParams::default()
        };
        from.state.set_sequencer_panel(true);
        let copied = crate::settings::to_text(&from);
        let mut editor_ui = EditorUi::default();
        // (As the window answers: vendor/egui-baseview.)
        let answer = |answer: ClipboardAnswer| {
            let id = Id::new("egui-baseview clipboard");
            ctx.data_mut(|data| data.insert_temp(id, answer));
        };
        let mut draw = |time: f64| {
            let events = (vec![], time);
            let live = at_rest();
            let size = full();
            frame_with(
                &ctx,
                &params,
                &scope,
                KIND,
                size,
                events,
                live,
                &mut editor_ui,
            );
            editor_ui.notice.map(|notice| notice.message)
        };
        assert_eq!(draw(0.0), None);
        for id in ["copy-settings", "paste-settings"] {
            assert!(ctx.read_response(Id::new(id)).is_some());
        }
        let taken = || crate::preview::SET.with(|set| std::mem::take(&mut *set.borrow_mut()));
        taken();
        let before = params.state.seed();
        answer(ClipboardAnswer::Written);
        assert_eq!(draw(1.0), Some(Message::Copied));
        assert_eq!(draw(4.9), Some(Message::Copied));
        assert_eq!(draw(5.1), None, "gone after a while");
        for (text, refused) in [
            ("å", crate::settings::Refused::NotSettings),
            (&copied[..500], crate::settings::Refused::Damaged),
        ] {
            answer(ClipboardAnswer::Text(text.to_owned()));
            assert_eq!(draw(6.0), Some(Message::Refused(refused)));
        }
        answer(ClipboardAnswer::Failed);
        assert_eq!(draw(6.1), Some(Message::NoClipboard));
        assert_eq!(taken(), []);
        assert_eq!(params.state.seed(), before);
        assert!(!params.state.sequencer_panel());
        answer(ClipboardAnswer::Text(copied));
        assert_eq!(draw(7.0), Some(Message::Pasted));
        assert_eq!(taken(), [("Env Legato".to_owned(), 1.0)]);
        assert_eq!(params.state.seed(), from.state.seed());
        assert!(params.state.sequencer_panel());
        assert_eq!(editor_ui.asked, Some(size_with((WIDTH, HEIGHT), true)));
    }

    /// Each message fits beside the name at the smallest size, over nothing else.
    #[test]
    fn the_messages_fit_in_both_languages() {
        for lang in Lang::ALL {
            i18n::set_lang(lang);
            for message in copying::Message::ALL {
                let ctx = egui::Context::default();
                ctx.set_fonts(fonts());
                let mut editor_ui = EditorUi::default();
                let (params, scope) = (SemlaParams::default(), Scope::default());
                for time in [0.0, 1.0] {
                    layout::take();
                    editor_ui.notice = Some(copying::Notice {
                        message,
                        since: 0.0,
                    });
                    frame_with(
                        &ctx,
                        &params,
                        &scope,
                        KIND,
                        min_size(false),
                        (vec![], time),
                        at_rest(),
                        &mut editor_ui,
                    );
                }
                // (`beside` ends before "?".)
                let texts = layout::take();
                let shown = texts
                    .iter()
                    .rfind(|text| text.drawn.max.y < PANEL_HEADER + MARGIN && !text.button)
                    .unwrap();
                assert!(shown.drawn.right() <= shown.room.right(), "{shown:?}");
            }
        }
    }

    #[test]
    fn the_texts_follow_the_language() {
        let scope = playing_scope(1000.0, 0.5);
        let texts = |lang| -> Vec<String> {
            texts_at_smallest_size(lang, Kind::Effect, &scope)
                .into_iter()
                .map(|t| t.text)
                .collect()
        };
        let (en, sv) = (texts(Lang::En), texts(Lang::Sv));
        for want in [
            "SCOPE",
            "Audio effect",
            "Pitch in",
            "RMS out",
            "Out",
            "Clean",
            "Model",
        ] {
            assert!(en.contains(&want.to_owned()), "{want} in {en:?}");
        }
        for want in [
            "SKOP",
            "Ljudeffekt",
            "Grundton in",
            "RMS ut",
            "Ut",
            "Ren",
            "Översampling",
        ] {
            assert!(sv.contains(&want.to_owned()), "{want} in {sv:?}");
        }
        // The meters read the saw's pitch.
        assert!(
            en.iter()
                .any(|t| t.starts_with("110.0 Hz") || t.starts_with("109.9 Hz")),
            "{en:?}"
        );
        // Not the trademark.
        assert!(en
            .iter()
            .chain(&sv)
            .all(|t| !t.to_lowercase().contains("oberheim")));
    }

    #[test]
    fn no_text_or_name_says_oberheim() {
        for text in [
            i18n::EN.scope_tip,
            i18n::SV.scope_tip,
            <crate::Semla as nih_plug::prelude::Plugin>::NAME,
        ] {
            assert!(!text.to_lowercase().contains("oberheim"));
        }
        let all = include_str!("i18n.rs").to_lowercase();
        assert!(!all.contains("oberheim"));
    }

    #[test]
    fn open_sans_has_every_character_of_the_texts() {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts());
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        // Every character of the texts (both languages) and the symbols drawn elsewhere.
        let mut wanted: Vec<char> = include_str!("i18n.rs")
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .flat_map(str::chars)
            .chain("–−±…×åäöÅÄÖ".chars())
            .filter(|c| !c.is_ascii())
            .collect();
        wanted.sort();
        wanted.dedup();
        assert!(wanted.contains(&'å'), "the texts were read");
        for font in [
            FontId::proportional(FONT_SIZE),
            FontId::new(FONT_SIZE, egui::FontFamily::Name(BOLD.into())),
        ] {
            let missing: Vec<char> = ctx.fonts(|fonts| {
                wanted
                    .iter()
                    .copied()
                    .filter(|c| !fonts.has_glyphs(&font, &c.to_string()))
                    .collect()
            });
            assert!(missing.is_empty(), "{font:?}: {missing:?}");
        }
    }

    fn click(ctx: &egui::Context, params: &SemlaParams, scope: &Scope, id: Id) {
        let pos = ctx.read_response(id).expect("widget drawn").rect.center();
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let events = vec![egui::Event::PointerMoved(pos), button(true)];
        frame(ctx, params, scope, KIND, full(), events, 0.0);
        frame(ctx, params, scope, KIND, full(), vec![button(false)], 0.0);
        frame(ctx, params, scope, KIND, full(), vec![], 0.0);
    }

    #[test]
    fn the_language_and_help_buttons_switch() {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts());
        let (params, scope) = (SemlaParams::default(), Scope::default());
        frame(&ctx, &params, &scope, KIND, full(), vec![], 0.0);
        assert_eq!(i18n::lang(), Lang::En);
        click(&ctx, &params, &scope, Id::new(("language", "SV")));
        assert_eq!(i18n::lang(), Lang::Sv);
        assert!(crate::help::on());
        click(&ctx, &params, &scope, Id::new("help-tips"));
        assert!(!crate::help::on());
        click(&ctx, &params, &scope, Id::new("help-tips"));
        assert!(crate::help::on());
        // The model and oversampling buttons are drawn, one per value, and the BP switch.
        for (id, count) in [("model", 2), ("oversampling", 3), ("noise-mode", 2)] {
            for i in 0..count {
                assert!(ctx.read_response(Id::new((id, i))).is_some(), "{id} {i}");
            }
        }
        assert!(ctx.read_response(Id::new("bp")).is_some());
    }

    /// The BP switch turns the parameter on and off.
    #[test]
    fn the_bp_switch_switches() {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts());
        let (params, scope) = (SemlaParams::default(), Scope::default());
        frame(&ctx, &params, &scope, KIND, full(), vec![], 0.0);
        crate::preview::SET.with(|set| set.borrow_mut().clear());
        click(&ctx, &params, &scope, Id::new("bp"));
        let set = crate::preview::SET.with(|set| set.borrow().clone());
        assert_eq!(set, [("BP".to_owned(), 1.0)]);
    }

    /// Fine makes a drag on Cutoff and Cutoff Fine ten times finer, and on no other; Shift does it on every knob
    /// in the window, and no more with Fine. The button is no parameter, and has its tip.
    #[test]
    fn fine_is_for_cutoff_and_shift_for_every_knob() {
        use nih_plug::prelude::Params;
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts());
        let (host, scope) = (crate::preview::NoHost, Scope::default());
        let setter = ParamSetter::new(&host);
        let params = SemlaParams {
            tone_model: EnumParam::new("Tone Model", ToneModelParam::Ladder),
            ..SemlaParams::default()
        };
        params.state.set_sequencer_panel(true);
        let mut editor_ui = EditorUi {
            sequencer: true,
            ..EditorUi::default()
        };
        let (width, height) = size_for(true);
        let mut time = 0.0;
        let mut frame = |modifiers, events| {
            time += 0.1;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    Pos2::ZERO,
                    Vec2::new(width as f32, height as f32),
                )),
                modifiers,
                events,
                time: Some(time),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        let ui_state = &mut editor_ui;
                        draw_editor(ui, &params, &scope, at_rest(), &setter, KIND, ui_state)
                    });
            });
        };
        // Press at the widget `id`, move by `by` pixels, and let go. What was set, last.
        let mut drag = |id: Id, by: f32, shift: bool| {
            let modifiers = egui::Modifiers {
                shift,
                ..egui::Modifiers::NONE
            };
            frame(modifiers, vec![]);
            let start = ctx.read_response(id).expect("drawn").rect.center();
            let end = start + Vec2::new(0.0, by);
            let button = |pos, pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers,
            };
            crate::preview::SET.with(|set| set.borrow_mut().clear());
            let moved = egui::Event::PointerMoved;
            frame(modifiers, vec![moved(start), button(start, true)]);
            frame(modifiers, vec![moved(end)]);
            frame(modifiers, vec![button(end, false)]);
            crate::preview::SET.with(|set| set.borrow().last().cloned())
        };
        let knobs = "Cutoff,Cutoff Fine,Resonance,Mode,Low Cut,Tone,Tone Res,Bass Comp,Drive,Noise,Character,Asymmetry,Vintage,\
                     Mix,Output,Attack,Hold,Decay,Sustain,Release,Env Amount,Velocity,Keytrack,Glide,\
                     Length,Swing,Gate Length,Cutoff Depth,Mode Depth,Smooth";
        for fine in [false, true] {
            if fine {
                assert_eq!(drag(Id::new("fine-drag"), 0.0, false), None);
            }
            assert_eq!(params.state.fine_drag(), fine);
            for name in knobs.split(',') {
                for shift in [false, true] {
                    // 40 pixels, down, or up from the lower half.
                    let id = knob::id_of(name);
                    let mut by = 40.0;
                    let mut set = drag(id, by, shift).expect(name);
                    let map = params.param_map();
                    // SAFETY: the pointers are to `params`' own parameters.
                    let its =
                        |param: &nih_plug::prelude::ParamPtr| unsafe { param.name() } == set.0;
                    let (_, param, _) = map.iter().find(|(_, param, _)| its(param)).unwrap();
                    // SAFETY: as above.
                    let from = unsafe { param.unmodulated_normalized_value() };
                    if from < 0.5 {
                        by = -by;
                        set = drag(id, by, shift).expect(name);
                    }
                    let ten =
                        shift || (fine && name.starts_with("Cutoff") && name != "Cutoff Depth");
                    let position = from - by / if ten { 2000.0 } else { 200.0 };
                    // SAFETY: as above.
                    let want = unsafe { param.preview_normalized(param.preview_plain(position)) };
                    assert!(
                        (set.1 - want).abs() < 2e-5,
                        "{name}, Fine {fine}, Shift {shift}: {} is not {want}",
                        set.1
                    );
                }
            }
        }
        assert!(ctx.read_response(Id::new(("help", "fine-drag"))).is_some());
        drag(Id::new("fine-drag"), 0.0, false);
        assert!(!params.state.fine_drag(), "and off again");
    }

    /// New unit changes the seed and no parameter; the Vintage knob has its tip.
    #[test]
    fn new_unit_changes_the_seed_and_no_parameter() {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts());
        let (params, scope) = (SemlaParams::default(), Scope::default());
        frame(&ctx, &params, &scope, KIND, full(), vec![], 0.0);
        crate::preview::SET.with(|set| set.borrow_mut().clear());
        let mut seeds = vec![params.state.seed()];
        for _ in 0..3 {
            click(&ctx, &params, &scope, Id::new("new-unit"));
            seeds.push(params.state.seed());
        }
        assert!(seeds.windows(2).all(|s| s[0] != s[1]), "{seeds:?}");
        assert!(crate::preview::SET.with(|set| set.borrow().is_empty()));
        assert!(ctx.read_response(Id::new(("knob", "Vintage"))).is_some());
        for id in ["Vintage", "new-unit"] {
            assert!(ctx.read_response(Id::new(("help", id))).is_some(), "{id}");
        }
    }

    /// An old project has a button that gives it Keytrack with every trigger, for good: the engine's
    /// settings are then a new instance's, and saved so. It is no parameter. Then the button is gone,
    /// and a new instance has none.
    #[test]
    fn the_button_gives_an_old_project_keytrack_with_every_trigger() {
        use nih_plug::prelude::Params;
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts());
        let scope = Scope::default();
        let button = t().follow_notes;
        let shown = |params: &SemlaParams| {
            layout::take();
            frame(&ctx, params, &scope, KIND, full(), vec![], 0.0);
            layout::take().iter().any(|drawn| drawn.text == button)
        };
        assert!(!shown(&SemlaParams::default()));
        for trigger in TriggerParam::ALL {
            let params = SemlaParams {
                env_trigger: EnumParam::new("Trigger", trigger),
                keytrack: crate::percent_param("Keytrack", 1.0),
                ..SemlaParams::default()
            };
            params.state.set(crate::state::State::default());
            assert!(shown(&params) && shown(&params), "{trigger:?}");
            let old = params.settings();
            assert!(old.envelope.keytrack_note_only);
            assert!(ctx
                .read_response(Id::new(("help", "follow-notes")))
                .is_some());
            crate::preview::SET.with(|set| set.borrow_mut().clear());
            click(&ctx, &params, &scope, Id::new("follow-notes"));
            let mut new = old;
            new.envelope.keytrack_note_only = false;
            assert!(params.settings() == new && new.envelope.tracks());
            assert!(crate::preview::SET.with(|set| set.borrow().is_empty()));
            assert!(!shown(&params), "{trigger:?}");
            let again = SemlaParams::default();
            again.state.set(crate::state::State::default());
            again.deserialize_fields(&params.serialize_fields());
            assert!(!again.state.keytrack_note_only() && !shown(&again));
        }
    }

    /// Follow / Free set the noise's mode; the Mix and Noise knobs are there with their tips; and the
    /// curve in the window has Mix in it, not the noise.
    #[test]
    fn the_noise_mode_switches_and_the_curve_has_mix() {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts());
        let (params, scope) = (SemlaParams::default(), Scope::default());
        frame(&ctx, &params, &scope, KIND, full(), vec![], 0.0);
        crate::preview::SET.with(|set| set.borrow_mut().clear());
        click(&ctx, &params, &scope, Id::new(("noise-mode", 0)));
        click(&ctx, &params, &scope, Id::new(("noise-mode", 1)));
        let set = crate::preview::SET.with(|set| set.borrow().clone());
        assert_eq!(set, [("Noise Mode".to_owned(), 1.0)]);
        // Tone's slope.
        crate::preview::SET.with(|set| set.borrow_mut().clear());
        click(&ctx, &params, &scope, Id::new(("slope", 0)));
        click(&ctx, &params, &scope, Id::new(("slope", 1)));
        let set = crate::preview::SET.with(|set| set.borrow().clone());
        assert_eq!(set, [("Slope".to_owned(), 1.0)]);
        for name in ["Mix", "Noise", "Low Cut", "Tone"] {
            assert!(ctx.read_response(Id::new(("knob", name))).is_some());
            assert!(ctx.read_response(Id::new(("help", name))).is_some());
        }
        let half = SemlaParams {
            mix: crate::percent_param("Mix", 0.5),
            noise: crate::percent_param("Noise", 1.0),
            ..SemlaParams::default()
        };
        assert_eq!(
            curve_of(&half, 48_000.0, at_rest()),
            Curve {
                mix: 0.5,
                ..curve_of(&params, 48_000.0, at_rest())
            }
        );
        // And Low Cut and Tone, where the engine has them.
        let cut = SemlaParams {
            low_cut: crate::low_cut_param(200.0),
            ..SemlaParams::default()
        };
        let curve = curve_of(&cut, 48_000.0, at_rest());
        let without = curve_of(&params, 48_000.0, at_rest());
        assert!((curve.db_at(200.0) - without.db_at(200.0) + 3.01).abs() < 0.01);
        let toned = SemlaParams {
            tone: crate::tone_param(4000.0),
            slope: EnumParam::new("Slope", SlopeParam::Db24),
            ..SemlaParams::default()
        };
        let curve = curve_of(&toned, 48_000.0, at_rest());
        assert!((curve.tone - 4000.0).abs() < 0.01 && curve.slope == crate::tone::Slope::Db24);
        assert!(
            (curve.db_at(4000.0) - curve_of(&params, 48_000.0, at_rest()).db_at(4000.0) + 3.01)
                .abs()
                < 0.01
        );
    }

    /// Clean / Ladder sets Tone's model. With Ladder Tone Res and Bass Comp can be turned and the slope can't
    /// be chosen; with Clean the other way round; and the tips of what is dimmed say why. The curve has
    /// them.
    #[test]
    fn tones_controls_follow_its_model() {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts());
        let scope = Scope::default();
        let taken = || crate::preview::SET.with(|set| std::mem::take(&mut *set.borrow_mut()));
        let centre = |id| ctx.read_response(id).expect("drawn").rect.center();
        crate::help::set(true);
        for (i, model) in ToneModelParam::ALL.into_iter().enumerate() {
            let ladder = model == ToneModelParam::Ladder;
            let params = SemlaParams {
                tone: crate::tone_param(1000.0),
                tone_model: EnumParam::new("Tone Model", model),
                tone_res: crate::resonance_param("Tone Res", 0.5),
                bass_comp: crate::percent_param("Bass Comp", 0.5),
                ..SemlaParams::default()
            };
            frame(&ctx, &params, &scope, KIND, full(), vec![], 0.0);
            taken();
            click(&ctx, &params, &scope, Id::new(("tone-model", i)));
            assert_eq!(taken(), []);
            click(&ctx, &params, &scope, Id::new(("tone-model", 1 - i)));
            let other = if ladder { 0.0 } else { 1.0 };
            assert_eq!(taken(), [("Tone Model".to_owned(), other)]);
            click(&ctx, &params, &scope, Id::new(("slope", 1)));
            assert_eq!(taken().len(), usize::from(!ladder));
            for name in ["Tone Res", "Bass Comp"] {
                let pos = centre(Id::new(("knob", name)));
                let wheel = egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: Vec2::new(0.0, 1.0),
                    modifiers: egui::Modifiers::NONE,
                };
                let events = vec![egui::Event::PointerMoved(pos)];
                frame(&ctx, &params, &scope, KIND, full(), events, 0.0);
                frame(&ctx, &params, &scope, KIND, full(), vec![wheel], 0.0);
                assert_eq!(taken().len(), usize::from(ladder), "{name}");
            }
            let text = t();
            let tips = if ladder {
                [text.slope_ladder_tip, text.tone_res_tip, text.bass_comp_tip]
            } else {
                [text.slope_tip, text.only_ladder_tip, text.only_ladder_tip]
            };
            let ids = [
                Id::new(("help", ("slope", 0))),
                Id::new(("help", "Tone Res")),
                Id::new(("help", "Bass Comp")),
            ];
            // (A context of its own: its clock only goes forward.)
            let ctx = egui::Context::default();
            ctx.set_fonts(fonts());
            frame(&ctx, &params, &scope, KIND, full(), vec![], 0.0);
            let centre = |id| ctx.read_response(id).expect("drawn").rect.center();
            let mut now = 0.0;
            for (id, tip) in ids.into_iter().zip(tips) {
                now += 10.0;
                crate::help::take_shown();
                for time in [now, now + 1.0] {
                    let events = vec![egui::Event::PointerMoved(centre(id))];
                    frame(&ctx, &params, &scope, KIND, full(), events, time);
                }
                // (A knob that is on also says how to type a value in.)
                let knob = tip == text.tone_res_tip || tip == text.bass_comp_tip;
                let tip = match knob {
                    true => crate::help::with_typing(tip),
                    false => tip.to_owned(),
                };
                let shown = crate::help::take_shown();
                assert!(
                    !shown.is_empty() && shown.iter().all(|s| *s == tip),
                    "{tip}: {shown:?}"
                );
            }
            let curve = curve_of(&params, 48_000.0, at_rest());
            assert_eq!(curve.tone_model, model.model());
            assert_eq!((curve.tone_res, curve.bass_comp), (0.5, 0.5));
            let without = curve_of(&SemlaParams::default(), 48_000.0, at_rest());
            let bass = curve.db_at(20.0) - without.db_at(20.0);
            let k = crate::tone::feedback(0.5);
            let want = 20.0 * ((1.0 + 0.5 * k) / (1.0 + k)).log10();
            assert!(
                (bass - if ladder { want } else { 0.0 }).abs() < 0.02,
                "{bass}"
            );
        }
    }

    /// The envelope's controls set their parameters; with the trigger Note Threshold is off (its tip
    /// says why), with Audio it is on and Velocity and Legato are off. Keytrack, Glide and Note Priority
    /// are on with every trigger, but in an old project only with Note.
    #[test]
    fn the_envelopes_controls_follow_the_trigger() {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts());
        let scope = Scope::default();
        let taken = || crate::preview::SET.with(|set| std::mem::take(&mut *set.borrow_mut()));
        let with = |trigger| SemlaParams {
            env_trigger: EnumParam::new("Trigger", trigger),
            ..SemlaParams::default()
        };
        // A wheel notch over a knob.
        let wheel = |params: &SemlaParams, name: &'static str| {
            let pos = ctx
                .read_response(Id::new(("knob", name)))
                .expect("the knob")
                .rect
                .center();
            let wheel = egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: Vec2::new(0.0, 1.0),
                modifiers: egui::Modifiers::NONE,
            };
            let events = vec![egui::Event::PointerMoved(pos)];
            frame(&ctx, params, &scope, KIND, full(), events, 0.0);
            frame(&ctx, params, &scope, KIND, full(), vec![wheel], 0.0);
            taken().len()
        };
        let old = |trigger| {
            let params = with(trigger);
            params.state.set(crate::state::State::default());
            assert!(params.state.keytrack_note_only());
            params
        };
        for (trigger, on, off) in [
            (
                TriggerParam::Note,
                &["Attack", "Env Amount", "Velocity"][..],
                &["Threshold"][..],
            ),
            (
                TriggerParam::Audio,
                &["Hold", "Decay", "Sustain", "Release", "Threshold"],
                &["Velocity"],
            ),
            (
                TriggerParam::Seq,
                &["Attack", "Hold", "Decay", "Sustain", "Release"],
                &["Velocity", "Threshold"],
            ),
        ] {
            for (params, tracks) in [
                (with(trigger), true),
                (old(trigger), trigger == TriggerParam::Note),
            ] {
                frame(&ctx, &params, &scope, KIND, full(), vec![], 0.0);
                taken();
                for name in on {
                    assert_eq!(wheel(&params, name), 1, "{trigger:?} {name}");
                }
                for name in off {
                    assert_eq!(wheel(&params, name), 0, "{trigger:?} {name}");
                }
                for name in ["Keytrack", "Glide"] {
                    let moved = wheel(&params, name);
                    assert_eq!(moved, tracks as usize, "{trigger:?} {name}");
                }
                click(&ctx, &params, &scope, Id::new("legato"));
                let legato = taken();
                match trigger {
                    TriggerParam::Note => assert_eq!(legato, [("Env Legato".to_owned(), 1.0)]),
                    _ => assert_eq!(legato, []),
                }
                click(&ctx, &params, &scope, Id::new(("note priority", 1)));
                click(&ctx, &params, &scope, Id::new(("note priority", 2)));
                click(&ctx, &params, &scope, Id::new(("glide mode", 1)));
                let set = [
                    ("Note Priority", 0.5),
                    ("Note Priority", 1.0),
                    ("Glide Mode", 1.0),
                ]
                .map(|(name, value)| (name.to_owned(), value));
                assert_eq!(taken(), if tracks { &set[..] } else { &[] }, "{trigger:?}");
            }
        }
        let params = with(TriggerParam::Note);
        click(&ctx, &params, &scope, Id::new(("trigger", 1)));
        click(&ctx, &params, &scope, Id::new(("trigger", 2)));
        let set = [("Trigger".to_owned(), 0.5), ("Trigger".to_owned(), 1.0)];
        assert_eq!(taken(), set);
    }

    /// The graph: the stages fill it in order whatever the knobs are; and the dot of a full
    /// envelope is on the curve, at every stage.
    #[test]
    fn the_envelopes_dot_is_on_its_curve() {
        for (attack, hold, time) in [(0.0005, 0.0, 0.001), (0.001, 0.0, 0.3), (10.0, 2.0, 10.0)] {
            let params = SemlaParams {
                env_attack: crate::time_param("Attack", attack, 0.0005),
                env_hold: crate::hold_param(hold),
                env_decay: crate::time_param("Decay", time, 0.001),
                env_release: crate::time_param("Release", time, 0.001),
                ..SemlaParams::default()
            };
            let edges = stage_edges(&params);
            assert!(edges.windows(2).all(|w| w[1] >= w[0]), "{edges:?}");
            assert!(edges[4] - edges[3] > 0.02, "room for Sustain: {edges:?}");
            assert_eq!(edges[0], 0.0);
            assert!((edges[5] - 1.0).abs() < 1e-5);
            for (i, stage) in [
                Stage::Attack,
                Stage::Hold,
                Stage::Decay,
                Stage::Sustain,
                Stage::Release,
            ]
            .into_iter()
            .enumerate()
            {
                let level = stage_level(stage, 0.5, 0.2);
                let live = Snapshot {
                    stage,
                    progress: 0.5,
                    level,
                    ..at_rest()
                };
                let (x, y) = envelope_dot(&params, live);
                assert!((x - 0.5 * (edges[i] + edges[i + 1])).abs() < 1e-5);
                assert_eq!(y, level);
            }
        }
        assert_eq!(envelope_dot(&SemlaParams::default(), at_rest()), (0.0, 0.0));
    }

    /// The curve and the Cutoff knob's ring are at the cutoff in effect.
    #[test]
    fn the_curve_follows_the_modulated_cutoff() {
        let moved = |octaves| Snapshot {
            octaves,
            ..at_rest()
        };
        let params = SemlaParams::default();
        assert_eq!(curve_of(&params, 48_000.0, moved(0.0)).cutoff, 1000.0);
        assert_eq!(curve_of(&params, 48_000.0, moved(2.0)).cutoff, 4000.0);
        assert_eq!(curve_of(&params, 48_000.0, moved(8.0)).cutoff, 20_000.0);
        assert_eq!(curve_of(&params, 48_000.0, moved(-8.0)).cutoff, 20.0);
        // Cutoff Fine adds to it, before the clamp; alone too.
        let fine = SemlaParams {
            cutoff_fine: crate::fine_param(100.0),
            ..SemlaParams::default()
        };
        for octaves in [0.0, 2.0] {
            let cutoff = curve_of(&fine, 48_000.0, moved(octaves)).cutoff;
            let want = 1000.0 * (octaves as f64 + 1.0 / 12.0).exp2();
            assert!((cutoff / want - 1.0).abs() < 1e-9, "{octaves}: {cutoff}");
        }
        assert_eq!(curve_of(&fine, 48_000.0, moved(8.0)).cutoff, 20_000.0);
    }

    /// In the OTA model 1× is locked: its button does nothing and says why; 2× still sets the
    /// parameter. In Clean 1× can be chosen.
    #[test]
    fn oversampling_1x_is_locked_in_the_ota_model() {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts());
        let (params, scope) = (ota_at_1x(), Scope::default());
        let taken = || crate::preview::SET.with(|set| std::mem::take(&mut *set.borrow_mut()));
        frame(&ctx, &params, &scope, KIND, full(), vec![], 0.0);
        taken();
        click(&ctx, &params, &scope, Id::new(("oversampling", 0)));
        assert_eq!(taken(), []);
        // Its tip says why.
        let one = ctx
            .read_response(Id::new(("help", ("oversampling", 0))))
            .expect("the 1× button's tip area")
            .rect
            .center();
        crate::help::set(true);
        crate::help::take_shown();
        for time in [1.0, 2.0] {
            let events = vec![egui::Event::PointerMoved(one)];
            frame(&ctx, &params, &scope, KIND, full(), events, time);
        }
        let shown = crate::help::take_shown();
        assert!(
            !shown.is_empty() && shown.iter().all(|tip| tip == t().oversampling_ota_tip),
            "{shown:?}"
        );
        click(&ctx, &params, &scope, Id::new(("oversampling", 1)));
        assert_eq!(taken(), [("Oversampling".to_owned(), 0.5)]);
        // Clean: 1× can be chosen (from 2×).
        let params = params_with(ModelParam::Clean, OversamplingParam::X2);
        frame(&ctx, &params, &scope, KIND, full(), vec![], 3.0);
        click(&ctx, &params, &scope, Id::new(("oversampling", 0)));
        assert_eq!(taken(), [("Oversampling".to_owned(), 0.0)]);
    }

    #[test]
    fn a_help_tip_shows_once_the_pointer_rests_and_not_when_tips_are_off() {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts());
        let (params, scope) = (SemlaParams::default(), Scope::default());
        frame(&ctx, &params, &scope, KIND, full(), vec![], 0.0);
        let knob = ctx
            .read_response(Id::new(("help", "Cutoff")))
            .expect("the knob's tip area")
            .rect
            .center();
        // The pointer moves onto the knob at `from` and is still there `seconds` later.
        let rest = |from: f64, seconds: f64| {
            for time in [from, from + seconds] {
                let events = vec![egui::Event::PointerMoved(knob)];
                frame(&ctx, &params, &scope, KIND, full(), events, time);
            }
        };
        crate::help::take_shown();
        rest(1.0, 0.2);
        assert!(crate::help::take_shown().is_empty(), "not yet");
        rest(2.0, 1.0);
        let shown = crate::help::take_shown();
        assert!(
            !shown.is_empty()
                && shown
                    .iter()
                    .all(|tip| *tip == crate::help::with_typing(t().cutoff_tip))
                && shown[0].contains("Alt+click"),
            "{shown:?}"
        );
        crate::help::set(false);
        rest(4.0, 1.0);
        assert!(crate::help::take_shown().is_empty(), "tips off");
    }

    #[test]
    fn the_trace_keeps_each_columns_extremes() {
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(10.0, 2.0));
        // 1000 samples on 10 columns, one spike: it is in the trace.
        let mut signal = vec![0.0_f32; 1000];
        signal[555] = 1.0;
        let points = trace_points(&signal, 1000, rect, 1.0);
        assert_eq!(points.len(), 20);
        assert!(points.iter().any(|p| p.y == 0.0));
        // Fewer samples than pixels: one point each.
        assert_eq!(trace_points(&signal[..15], 15, rect, 1.0).len(), 15);
    }

    /// The editor as pictures, for the README and the manual: `target/manual/overview.ppm`, with
    /// a 110 Hz saw through the low-pass at 800 Hz (400 Hz, the envelope an octave up), resonance 0.8,
    /// OTA, Drive +6 dB, 2×; and `target/manual/sequencer.ppm`, with the sequencer unfolded and
    /// playing step 7. Run `cargo test render_manual_images -- --ignored`, then make PNGs with
    /// `python3 tools/ppm_to_png.py target/manual/NAME.ppm docs/images/NAME.png 0 0 WIDTH 560 1`
    /// (860 wide; 1296 with the sequencer).
    #[test]
    #[ignore]
    fn render_manual_images() {
        i18n::set_lang(Lang::En);
        let params = SemlaParams {
            env_amount: crate::amount_param(3.0),
            vintage: crate::percent_param("Vintage", 0.3),
            ..SemlaParams::at(400.0, 0.8, 6.0)
        };
        // A note a moment ago: the envelope on its way down, the cutoff an octave up (800 Hz).
        let live = Snapshot {
            stage: Stage::Decay,
            progress: 0.26,
            level: 1.0 / 3.0,
            octaves: 1.0,
            ..at_rest()
        };
        render("overview", &params, live, false);

        let params = SemlaParams {
            env_trigger: EnumParam::new("Trigger", TriggerParam::Seq),
            env_sustain: crate::percent_param("Sustain", 0.0),
            seq_on: BoolParam::new("Seq On", true),
            seq_length: crate::length_param(12),
            seq_swing: crate::swing_param(0.6),
            seq_smooth: crate::percent_param("Seq Smooth", 0.3),
            ..params
        };
        let pattern = params.state.pattern();
        let cutoff = [0, 0, 12, 0, -12, 0, 7, 19, 0, 0, 24, -5, 0, 12, 0, 0];
        let mode = [0, -1, -1, 10, -1, -1, 20, 14, -1, 4, 10, -1, -1, 20, -1, -1];
        for step in 0..16 {
            pattern.set_gate(step, [0, 3, 4, 6, 8, 10, 11, 14].contains(&step));
            pattern.set_cutoff(step, cutoff[step] as f32 / 12.0);
            pattern.set_mode(step, (mode[step] >= 0).then_some(mode[step] as f32 / 20.0));
        }
        let live = Snapshot {
            octaves: 1.6,
            replaced: 1.0,
            mode: 1.0,
            step: Some(6),
            ..live
        };
        render("sequencer", &params, live, true);
    }

    /// A picture of the window, as `target/manual/NAME.ppm`.
    fn render(name: &str, params: &SemlaParams, live: Snapshot, sequencer: bool) {
        let host = crate::preview::NoHost;
        let setter = ParamSetter::new(&host);
        let scope = playing_scope(800.0, 0.8);
        let mut editor_ui = EditorUi {
            sequencer,
            ..EditorUi::default()
        };
        params.state.set_sequencer_panel(sequencer);
        let (width, height) = size_for(sequencer);
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/manual")
            .join(format!("{name}.ppm"));
        crate::preview::render(width, height, visuals(), fonts(), &path, |ui| {
            draw_editor(ui, params, &scope, live, &setter, KIND, &mut editor_ui)
        });
    }
}
