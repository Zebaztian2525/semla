//! Every colour in the GUI, in one place: a palette taken from Bitwig Studio's own (sampled from
//! screenshots), so a plugin sits well next to Bitwig's devices. Rounded panels with a thin frame
//! and a centred title in capitals (see `editor::panel`).
//!
//! Not all of them are used by the example: they are here to pick from.
#![allow(dead_code)]

use nih_plug_egui::egui::Color32;

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

// --- Surfaces -------------------------------------------------------------------------------

/// Window background: Bitwig's arranger / track list background.
pub const BACKGROUND: Color32 = rgb(0x1a1a1a);
/// Panel surface: Bitwig's device slots in the mixer and its inset displays.
pub const PANEL: Color32 = rgb(0x262626);
/// Panel frame: the thin border around Bitwig's devices in the device chain.
pub const BORDER: Color32 = rgb(0x3c3c3c);
/// A field or an unlit cell: Bitwig's device panel surface.
pub const FIELD: Color32 = rgb(0x323232);
/// Button surface: Bitwig's buttons in the device chain and the transport bar.
pub const BUTTON_OFF: Color32 = rgb(0x494949);
/// Hovered button: the grey of Bitwig's knob rings.
pub const BUTTON_HOVER: Color32 = rgb(0x585858);

// --- Text -----------------------------------------------------------------------------------

/// Text: Bitwig's labels (device parameter names, track names).
pub const TEXT: Color32 = rgb(0xb4b4b4);
/// Secondary text: hints, disabled buttons. Bitwig's dimmed values.
pub const DIM_TEXT: Color32 = rgb(0x848484);

// --- Accents --------------------------------------------------------------------------------

/// The main accent: Bitwig's orange, sampled from an active M button and the knob value arcs.
pub const ORANGE: Color32 = rgb(0xff8713);
/// A quieter orange (Bitwig's inactive M button), for large lit areas that shouldn't glare.
pub const ORANGE_DIM: Color32 = rgb(0xbf650e);
/// Bitwig's blue, sampled from the transport display and loop region; the blue Bitwig gives note
/// and MIDI things. Selected or active buttons.
pub const BLUE: Color32 = rgb(0x3ebaff);
/// Bitwig's solo yellow; warnings as text.
pub const YELLOW: Color32 = rgb(0xd5cb00);
pub const WARNING_TEXT: Color32 = YELLOW;
/// Errors as text: a light red, readable on a panel. Not from Bitwig's palette.
pub const ERROR_TEXT: Color32 = rgb(0xf0645a);
/// A selected row in a list: Bitwig's selected row in its file browser.
pub const SELECTED_ROW: Color32 = rgb(0x2c3b45);

// --- Knobs ----------------------------------------------------------------------------------

/// Knob body: as dark as the window, like Bitwig's knob caps.
pub const KNOB_BODY: Color32 = BACKGROUND;
/// Knob rim: Bitwig's knob ring grey.
pub const KNOB_RING: Color32 = BUTTON_HOVER;
/// The unlit part of the value arc, and the scale ticks.
pub const KNOB_TRACK: Color32 = BORDER;
/// The lit part of the value arc: Bitwig's orange.
pub const KNOB_ARC: Color32 = ORANGE;
/// The pointer: light, as on Bitwig's knobs.
pub const KNOB_POINTER: Color32 = rgb(0xd0d0d0);
