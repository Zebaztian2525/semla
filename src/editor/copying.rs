//! Copy settings and Paste settings, in the window's top row, and what came of it beside the name.
//! What is copied and how it is read: [`crate::settings`].

use super::{fold_sequencer, EditorUi, BUTTON_FONT_SIZE, BUTTON_GAP_IN_ROW};
use crate::i18n::t;
use crate::settings::{self, Refused};
use crate::theme::{ERROR_TEXT, TEXT};
use crate::SemlaParams;
use egui_baseview::ClipboardAnswer;
use nih_plug::prelude::ParamSetter;
use nih_plug_egui::egui::{self, Align2, FontId, Pos2, Rect, Vec2};

const HEIGHT: f32 = 18.0;
/// Beside the text in a button.
const PADDING: f32 = 8.0;
/// How long a message is shown (seconds).
const SHOWN: f64 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Message {
    Copied,
    Pasted,
    Refused(Refused),
    NoClipboard,
}

impl Message {
    #[cfg(test)]
    pub(super) const ALL: [Message; 6] = [
        Message::Copied,
        Message::Pasted,
        Message::Refused(Refused::NotSettings),
        Message::Refused(Refused::Damaged),
        Message::Refused(Refused::Newer),
        Message::NoClipboard,
    ];

    fn text(self) -> &'static str {
        match self {
            Message::Copied => t().settings_copied,
            Message::Pasted => t().settings_pasted,
            Message::Refused(Refused::NotSettings) => t().no_settings,
            Message::Refused(Refused::Damaged) => t().damaged_settings,
            Message::Refused(Refused::Newer) => t().newer_settings,
            Message::NoClipboard => t().no_clipboard,
        }
    }
}

/// A message, and when it came (egui's time).
#[derive(Debug, Clone, Copy)]
pub(super) struct Notice {
    pub(super) message: Message,
    pub(super) since: f64,
}

/// The two buttons at the right of `room`, and the message at the left of `beside`.
pub(super) fn settings_buttons(
    ui: &egui::Ui,
    room: Rect,
    beside: Rect,
    s: f32,
    params: &SemlaParams,
    setter: &ParamSetter,
    editor_ui: &mut EditorUi,
) {
    let now = ui.input(|i| i.time);
    // (The window reads and writes the clipboard after a frame: its answer comes in the next.)
    if let Some(answer) = egui_baseview::clipboard_answer(ui.ctx()) {
        let message = match answer {
            ClipboardAnswer::Text(text) => paste(&text, params, setter, editor_ui),
            ClipboardAnswer::Written => Message::Copied,
            ClipboardAnswer::Failed => Message::NoClipboard,
        };
        editor_ui.notice = Some(Notice {
            message,
            since: now,
        });
    }

    let mut right = room.right();
    let mut button = |id: &str, text: &str, tip: &str| {
        let width = crate::widgets::text_width(ui, s, text) + 2.0 * PADDING * s;
        let rect = Rect::from_min_size(
            Pos2::new(right - width, room.center().y - HEIGHT * s / 2.0),
            Vec2::new(width, HEIGHT * s),
        );
        right = rect.left() - BUTTON_GAP_IN_ROW * s;
        let clicked = crate::widgets::text_button(ui, s, id, rect, text, false, true);
        crate::help::tip_at(ui, rect, id, tip);
        clicked
    };
    if button("paste-settings", t().paste_settings, t().paste_settings_tip) {
        egui_baseview::read_clipboard(ui.ctx());
    }
    if button("copy-settings", t().copy_settings, t().copy_settings_tip) {
        egui_baseview::write_clipboard(ui.ctx(), settings::to_text(params));
    }

    let Some(notice) = editor_ui.notice else {
        return;
    };
    if now - notice.since > SHOWN {
        editor_ui.notice = None;
        return;
    }
    let text = notice.message.text();
    let fine = matches!(notice.message, Message::Copied | Message::Pasted);
    let drawn = ui.painter().text(
        beside.left_center(),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(BUTTON_FONT_SIZE * s),
        if fine { TEXT } else { ERROR_TEXT },
    );
    crate::widgets::log_text(text, beside, drawn, false);
}

/// Everything as in `text`, if it is settings; else nothing.
fn paste(
    text: &str,
    params: &SemlaParams,
    setter: &ParamSetter,
    editor_ui: &mut EditorUi,
) -> Message {
    let settings = match settings::read(text, params) {
        Ok(settings) => settings,
        Err(refused) => return Message::Refused(refused),
    };
    settings.set_params(params, setter.raw_context);
    settings.set_state(params);
    let unfolded = settings.state.sequencer_panel;
    if unfolded != params.state.sequencer_panel() {
        fold_sequencer(params, editor_ui, unfolded);
    }
    Message::Pasted
}
