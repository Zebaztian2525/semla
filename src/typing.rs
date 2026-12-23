//! Typing a knob's value in: a text field over the value under the knob ([`crate::knob`] opens it, on
//! an Alt+click on the knob or a double-click on the value).
//!
//! Enter or a press anywhere else keeps the value, Esc drops it. A text that is no value for the
//! parameter makes the field blink, and changes nothing: after Enter the field stays, to try again.
//!
//! The parameter's own text conversion reads the text, the one hosts use ([`crate::text`]).

use crate::editor::corner_radius;
use crate::theme::{BACKGROUND, ERROR_TEXT, TEXT};
use nih_plug::prelude::Param;
use nih_plug_egui::egui::{self, FontId, Id, Rect, Vec2};

/// The blink: this many times, each this long lit and as long not (seconds).
const BLINKS: usize = 2;
const BLINK: f64 = 0.12;
/// Between the field's edge and its text, across; the field is that much wider than the knob's rect.
const MARGIN: f32 = 2.0;

/// A field being typed in.
#[derive(Debug, Clone)]
struct Field {
    text: String,
    /// The text it opened with: left as it is, it changes nothing (it may be a rounded value).
    original: String,
    /// It has the keyboard. (Not yet in the frame it opens.)
    started: bool,
}

/// The normalized value that `text` is for `param`, clamped to its range; `None` if it is no value. (The
/// parameter's own conversion, as for a host's text: [`crate::text`].)
pub fn read<P: Param>(param: &P, text: &str) -> Option<f32> {
    param
        .string_to_normalized_value(text)
        .filter(|value| value.is_finite())
}

fn field_id(id: Id) -> Id {
    id.with("typing")
}

/// The text field itself, in egui.
pub fn text_id(id: Id) -> Id {
    id.with("typing text")
}

fn blink_id(id: Id) -> Id {
    id.with("typing blink")
}

/// Whether knob `id`'s value is being typed in.
pub fn is_open(ctx: &egui::Context, id: Id) -> bool {
    ctx.data(|data| data.get_temp::<Field>(field_id(id)).is_some())
}

/// Open the field for knob `id`, with `shown` in it, selected.
pub fn open(ctx: &egui::Context, id: Id, shown: String) {
    let field = Field {
        text: shown.clone(),
        original: shown,
        started: false,
    };
    ctx.data_mut(|data| {
        data.insert_temp(field_id(id), field);
        data.remove::<f64>(blink_id(id));
    });
    ctx.request_repaint();
}

/// Drop knob `id`'s field, if there is one.
pub fn close(ctx: &egui::Context, id: Id) {
    ctx.data_mut(|data| data.remove::<Field>(field_id(id)));
}

/// Whether knob `id`'s blink is lit now.
fn blinking(ctx: &egui::Context, id: Id) -> bool {
    let Some(start) = ctx.data(|data| data.get_temp::<f64>(blink_id(id))) else {
        return false;
    };
    let halves = (ctx.input(|i| i.time) - start) / BLINK;
    if halves >= (2 * BLINKS) as f64 {
        ctx.data_mut(|data| data.remove::<f64>(blink_id(id)));
        return false;
    }
    ctx.request_repaint();
    (halves as usize).is_multiple_of(2)
}

/// Behind the value in `rect` once the field is gone: the blink, if there is one.
pub fn paint_blink(ui: &egui::Ui, rect: Rect, scale: f32, id: Id) {
    if blinking(ui.ctx(), id) {
        ui.painter()
            .rect_filled(rect, corner_radius(scale), ERROR_TEXT);
    }
}

/// Knob `id`'s field over `rect`, if it is open. Returns the normalized value to set, once there is
/// one.
pub fn field<P: Param>(
    ui: &egui::Ui,
    rect: Rect,
    scale: f32,
    font_size: f32,
    id: Id,
    param: &P,
) -> Option<f32> {
    let ctx = ui.ctx();
    let rect = rect.expand2(Vec2::new(MARGIN * scale, 0.0));
    let mut field = ctx.data(|data| data.get_temp::<Field>(field_id(id)))?;
    let lit = blinking(ctx, id);
    let font = FontId::proportional(font_size * scale);
    // A Ui of its own for the text field: the knob's is only for painting.
    let mut inside = egui::Ui::new(
        ctx.clone(),
        id.with("typing ui"),
        egui::UiBuilder::new()
            .layer_id(ui.layer_id())
            .max_rect(rect),
    );
    let response = inside.put(
        rect,
        egui::TextEdit::singleline(&mut field.text)
            .id(text_id(id))
            .font(font.clone())
            .text_color(if lit { BACKGROUND } else { TEXT })
            .background_color(if lit { ERROR_TEXT } else { BACKGROUND })
            .horizontal_align(egui::Align::Center)
            .margin(Vec2::new(MARGIN, 0.0) * scale),
    );
    let width = ui
        .painter()
        .layout_no_wrap(field.text.clone(), font, TEXT)
        .size()
        .x;
    let drawn = Rect::from_center_size(rect.center(), Vec2::new(width, rect.height()));
    let room = rect.shrink2(Vec2::new(MARGIN * scale, 0.0));
    crate::widgets::log_text(&field.text, room, drawn, false);

    let (enter, escape) = ui.input(|i| {
        (
            i.key_pressed(egui::Key::Enter),
            i.key_pressed(egui::Key::Escape),
        )
    });
    if escape {
        response.surrender_focus();
        close(ctx, id);
        return None;
    }
    if field.started && (enter || !response.has_focus()) {
        if field.text == field.original {
            close(ctx, id);
            return None;
        }
        let value = read(param, &field.text);
        if value.is_none() {
            let now = ctx.input(|i| i.time);
            ctx.data_mut(|data| data.insert_temp(blink_id(id), now));
        }
        if value.is_some() || !enter {
            close(ctx, id);
            return value;
        }
        // Enter on a text that is no value: try again.
        field.started = false;
    }
    if !field.started {
        // The keyboard, with the whole text selected, so that typing replaces it.
        response.request_focus();
        if let Some(mut state) = egui::TextEdit::load_state(ctx, response.id) {
            let all = egui::text_selection::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(field.text.chars().count()),
            );
            state.cursor.set_char_range(Some(all));
            state.store(ctx, response.id);
        }
        field.started = true;
    }
    ctx.data_mut(|data| data.insert_temp(field_id(id), field));
    None
}

#[cfg(test)]
mod tests;
