//! Rotary knob for a nih-plug parameter, drawn with the egui painter.
//!
//! - drag up/down changes the value (sideways does nothing); with Shift held, or in a knob that is fine
//!   ([`Look::fine`]), it takes [`FINE_FACTOR`] times as far. (Not more with both.)
//! - mouse wheel moves one step (the parameter's own stepping, if it has one)
//! - double click resets to the default
//! - Alt+click, or a double click on the value under it, opens a field to type a value in
//!   ([`crate::typing`]). (The second for window managers that keep Alt+click to themselves.)
//!
//! A knob can be off ([`Look::enabled`]): dimmed, and deaf to the mouse. And it can show where the
//! value really is when something in the plugin moves it ([`Look::effective`]): a blue ring outside
//! the value's arc, from the knob's value to there.
//!
//! Every change goes through [`ParamSetter`] with begin/set/end, so the host sees a gesture and can
//! record automation. The knob always draws the parameter's current (possibly automated) value.
//!
//! Sizes below are at scale 1; the editor passes its window scale.

use nih_plug::prelude::{Param, ParamSetter};
use nih_plug_egui::egui::{self, Align2, FontId, Id, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use std::f32::consts::PI;

use crate::theme::{
    BLUE, DIM_TEXT, KNOB_ARC as ARC, KNOB_BODY as BODY, KNOB_POINTER as POINTER, KNOB_RING as RING,
    KNOB_TRACK as TRACK, TEXT,
};
use crate::typing;

pub const DIAMETER: f32 = 44.0;
/// Scale ticks; a stepped parameter with fewer steps gets one tick per value instead.
const TICKS: usize = 11;
/// Total rotation: 270°, from about 7:30 to 4:30 through 12 o'clock.
const SWEEP: f32 = 1.5 * PI;
/// The value arc hugs the body, Bitwig style; the ticks sit just outside it.
const ARC_RADIUS: f32 = DIAMETER / 2.0 + 2.0;
const ARC_WIDTH: f32 = 2.5;
/// Line segments per full sweep of the arc.
const ARC_SEGMENTS: usize = 48;
const TICK_INNER: f32 = DIAMETER / 2.0 + 5.0;
const TICK_OUTER: f32 = DIAMETER / 2.0 + 7.0;
const LABEL_FONT_SIZE: f32 = 12.0;
const LABEL_HEIGHT: f32 = 16.0;
/// Space between the labels and the tick ring.
const LABEL_GAP: f32 = 2.0;
/// Pixels of vertical drag for the full range; a fine drag makes it this many times finer.
const DRAG_PIXELS_FULL_RANGE: f32 = 200.0;
const FINE_FACTOR: f32 = 10.0;

/// Height of a knob with its name and value, at scale 1.
pub const HEIGHT: f32 = 2.0 * (LABEL_HEIGHT + LABEL_GAP + TICK_OUTER);

/// A small knob ([`Look::small`]): its dial to a whole one's, its texts' size and height, and the space
/// between them and the tick ring; and its height with its name and value.
const SMALL_DIAL: f32 = 0.55;
const SMALL_FONT_SIZE: f32 = 11.0;
const SMALL_LABEL_HEIGHT: f32 = 14.0;
const SMALL_GAP: f32 = 0.0;
pub const SMALL_HEIGHT: f32 = 2.0 * (SMALL_LABEL_HEIGHT + SMALL_GAP + SMALL_DIAL * TICK_OUTER);

/// The effective value's ring, over the ticks.
const RING_RADIUS: f32 = DIAMETER / 2.0 + 6.0;
const RING_WIDTH: f32 = 2.5;

/// How a knob is shown, besides its value.
#[derive(Debug, Clone, Copy)]
pub struct Look {
    pub enabled: bool,
    /// The value in effect (normalized), where it isn't the knob's own.
    pub effective: Option<f32>,
    /// Every drag is a fine one, as with Shift.
    pub fine: bool,
    /// A small one, [`SMALL_HEIGHT`] high. (A drag is as long as on the others.)
    pub small: bool,
    /// The name to show, if not the one it is known by.
    pub label: Option<&'static str>,
}

impl Look {
    /// The scale of the dial, in a window at `scale`.
    fn dial(&self, scale: f32) -> f32 {
        if self.small {
            SMALL_DIAL * scale
        } else {
            scale
        }
    }

    /// The font size and height of the texts, and the space between them and the tick ring.
    fn texts(&self) -> (f32, f32, f32) {
        if self.small {
            (SMALL_FONT_SIZE, SMALL_LABEL_HEIGHT, SMALL_GAP)
        } else {
            (LABEL_FONT_SIZE, LABEL_HEIGHT, LABEL_GAP)
        }
    }
}

impl Default for Look {
    fn default() -> Self {
        Look {
            enabled: true,
            effective: None,
            fine: false,
            small: false,
            label: None,
        }
    }
}

/// The knob's id in egui, by its parameter's name in the window.
pub fn id_of(name: &str) -> Id {
    Id::new(("knob", name))
}

/// Draw a knob for `param` centred horizontally in `rect`, name above, value below, with every
/// size multiplied by `scale`.
pub fn knob<P: Param>(
    ui: &mut egui::Ui,
    rect: Rect,
    scale: f32,
    name: &str,
    param: &P,
    setter: &ParamSetter,
    look: Look,
) {
    let (font_size, label_height, gap) = look.texts();
    let radius = TICK_OUTER * look.dial(scale);
    let center = Pos2::new(
        rect.center().x,
        rect.top() + (label_height + gap) * scale + radius,
    );
    let hit = Rect::from_center_size(center, Vec2::splat(2.0 * radius));
    let id = id_of(name);
    let response = ui.interact(
        hit,
        id,
        if look.enabled {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        },
    );

    let value_rect = Rect::from_min_size(
        Pos2::new(rect.left(), center.y + radius + gap * scale),
        Vec2::new(rect.width(), label_height * scale),
    );
    let on_value = ui.interact(
        value_rect,
        Id::new(("knob value", name)),
        if look.enabled && !typing::is_open(ui.ctx(), id) {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    // Whether Alt was down when the button was pressed (it may be let go before the button).
    let alt_id = Id::new("knob alt press");
    let pressed = ui.input(|i| {
        i.events.iter().rev().find_map(|event| match event {
            egui::Event::PointerButton {
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers,
                ..
            } => Some(modifiers.alt),
            _ => None,
        })
    });
    if let Some(alt) = pressed {
        ui.data_mut(|data| data.insert_temp(alt_id, alt));
    }
    let alt = ui.data(|data| data.get_temp(alt_id)).unwrap_or(false);

    if look.enabled {
        // (Before the rest: a press on the knob keeps what is typed, and may then turn it.)
        if let Some(value) = typing::field(ui, value_rect, scale, font_size, id, param) {
            setter.begin_set_parameter(param);
            setter.set_parameter(param, param.preview_plain(value));
            setter.end_set_parameter(param);
        }
        if on_value.double_clicked() || (alt && response.clicked()) {
            let value = param.unmodulated_normalized_value();
            let shown = param.normalized_value_to_string(value, true);
            typing::open(ui.ctx(), id, shown);
        }
    } else {
        typing::close(ui.ctx(), id);
    }

    if !look.enabled {
        // (Switched off in the middle of a drag: the gesture ends.)
        if ui.memory_mut(|m| m.data.remove_temp::<f32>(id)).is_some() {
            setter.end_set_parameter(param);
        }
    } else if response.double_clicked() && !alt {
        setter.begin_set_parameter(param);
        setter.set_parameter(param, param.default_plain_value());
        setter.end_set_parameter(param);
    } else {
        // Dragging: keep an unsnapped position of our own so whole-number parameters still move
        // smoothly under the mouse and land on whole numbers.
        if response.drag_started() {
            setter.begin_set_parameter(param);
            let start = param.unmodulated_normalized_value();
            ui.memory_mut(|m| m.data.insert_temp(id, start));
        }
        if response.dragged() {
            let fine = look.fine || ui.input(|i| i.modifiers.shift);
            let pixels = DRAG_PIXELS_FULL_RANGE * scale * if fine { FINE_FACTOR } else { 1.0 };
            let delta = -response.drag_delta().y / pixels;
            let position: f32 = ui.memory(|m| m.data.get_temp(id)).unwrap_or(0.0);
            let position = (position + delta).clamp(0.0, 1.0);
            ui.memory_mut(|m| m.data.insert_temp(id, position));
            setter.set_parameter(param, param.preview_plain(position));
        }
        if response.drag_stopped() {
            setter.end_set_parameter(param);
            ui.memory_mut(|m| m.data.remove::<f32>(id));
        }

        // Mouse wheel: one step per notch, finer with Shift.
        if response.hovered() && !response.dragged() {
            let (scroll, fine) = ui.input(|i| (i.raw_scroll_delta.y, i.modifiers.shift));
            if scroll != 0.0 {
                let current = param.unmodulated_plain_value();
                let next = if scroll > 0.0 {
                    param.next_step(current, fine)
                } else {
                    param.previous_step(current, fine)
                };
                setter.begin_set_parameter(param);
                setter.set_parameter(param, next);
                setter.end_set_parameter(param);
            }
        }
    }

    paint(ui, rect, center, scale, name, param, look);
    if !typing::is_open(ui.ctx(), id) {
        typing::paint_blink(ui, value_rect, scale, id);
        let value = param.modulated_normalized_value();
        let shown = param.normalized_value_to_string(value, true);
        label(ui, rect, value_rect.top(), scale, &shown, look);
    }
}

/// The name or the value, at `top` in the knob's `rect`.
fn label(ui: &egui::Ui, rect: Rect, top: f32, scale: f32, text: &str, look: Look) {
    let drawn = ui.painter().text(
        Pos2::new(rect.center().x, top),
        Align2::CENTER_TOP,
        text,
        FontId::proportional(look.texts().0 * scale),
        if look.enabled { TEXT } else { DIM_TEXT },
    );
    crate::widgets::log_text(text, rect, drawn, false);
}

fn paint<P: Param>(
    ui: &egui::Ui,
    rect: Rect,
    center: Pos2,
    scale: f32,
    name: &str,
    param: &P,
    look: Look,
) {
    let (arc_colour, pointer) = if look.enabled {
        (ARC, POINTER)
    } else {
        (RING, RING)
    };
    let dial = look.dial(scale);
    let painter = ui.painter();
    let radius = DIAMETER / 2.0 * dial;
    // Angle measured clockwise from 12 o'clock.
    let point =
        |angle: f32, distance: f32| center + Vec2::new(angle.sin(), -angle.cos()) * distance;
    let angle_of = |normalized: f32| -SWEEP / 2.0 + normalized.clamp(0.0, 1.0) * SWEEP;

    let ticks = match param.step_count() {
        Some(steps) if steps + 1 < TICKS => steps + 1,
        _ => TICKS,
    };
    for i in 0..ticks {
        let angle = angle_of(i as f32 / (ticks - 1) as f32);
        painter.line_segment(
            [
                point(angle, TICK_INNER * dial),
                point(angle, TICK_OUTER * dial),
            ],
            Stroke::new(1.5 * dial, TRACK),
        );
    }

    // The value arc: the whole sweep unlit, then lit from the minimum up to the value.
    let value = param.modulated_normalized_value();
    let arc = |from: f32, to: f32, radius: f32, width: f32, color| {
        let segments = ((ARC_SEGMENTS as f32 * (to - from)).ceil() as usize).max(1);
        let points: Vec<Pos2> = (0..=segments)
            .map(|i| {
                let t = from + (to - from) * i as f32 / segments as f32;
                point(angle_of(t), radius * dial)
            })
            .collect();
        painter.add(Shape::line(points, Stroke::new(width * dial, color)));
    };
    arc(0.0, 1.0, ARC_RADIUS, ARC_WIDTH, TRACK);
    if value > 0.0 {
        arc(0.0, value.min(1.0), ARC_RADIUS, ARC_WIDTH, arc_colour);
    }
    if let Some(effective) = look.effective.filter(|e| (e - value).abs() > 1e-4) {
        let effective = effective.clamp(0.0, 1.0);
        let (from, to) = (value.min(effective), value.max(effective));
        arc(from, to, RING_RADIUS, RING_WIDTH, BLUE);
        painter.circle_filled(
            point(angle_of(effective), RING_RADIUS * dial),
            RING_WIDTH * dial,
            BLUE,
        );
    }

    painter.circle(center, radius, BODY, Stroke::new(dial, RING));
    painter.line_segment(
        [
            point(angle_of(value), radius * 0.3),
            point(angle_of(value), radius - 4.0 * dial),
        ],
        Stroke::new(2.5 * dial, pointer),
    );

    let name = look.label.unwrap_or(name);
    label(ui, rect, rect.top(), scale, name, look);
}

#[cfg(test)]
mod tests;
