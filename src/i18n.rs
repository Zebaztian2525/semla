//! Every text the user sees, in English (the default) and Swedish.
//!
//! [`t`] gives the table of the language in use. The language is chosen with the "EN / SV" buttons
//! in the editor and kept in the shared config file (see [`crate::config`]), so every instance
//! uses the same one; it is not part of the plugin state.
//!
//! A new text: a field in [`Text`] and its words in both [`EN`] and [`SV`] (the compiler finds a
//! missing one). The layout test checks that it fits in the window in both languages, and the
//! glyph test that Open Sans has its letters.
//!
//! Not here, on purpose: parameter names and units ("Cutoff", "Hz", "dB"). They are what the host shows,
//! English in both languages, with unchanged IDs; the knobs use the same names.
//!
//! Texts made at a moment (status lines) stay in the language they were made in until the next
//! one.

use std::sync::atomic::AtomicU8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Sv,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::En, Lang::Sv];

    /// The code shown on the language button and saved in the config file.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "EN",
            Lang::Sv => "SV",
        }
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        Lang::ALL
            .into_iter()
            .find(|lang| lang.code().eq_ignore_ascii_case(code))
    }

    pub fn text(self) -> &'static Text {
        match self {
            Lang::En => &EN,
            Lang::Sv => &SV,
        }
    }
}

/// The language in use, for every instance in this process.
static LANG: AtomicU8 = AtomicU8::new(0);

#[cfg(test)]
thread_local! {
    /// Tests run in parallel: each test thread has its own language (English unless the test
    /// sets one), so no test depends on another.
    static TEST_LANG: std::cell::Cell<Lang> = const { std::cell::Cell::new(Lang::En) };
}

pub fn lang() -> Lang {
    #[cfg(test)]
    {
        let _ = &LANG;
        TEST_LANG.with(|lang| lang.get())
    }
    #[cfg(not(test))]
    {
        match LANG.load(std::sync::atomic::Ordering::Relaxed) {
            1 => Lang::Sv,
            _ => Lang::En,
        }
    }
}

/// Use `lang` from now on. Outside tests it is also saved in the config file.
pub fn set_lang(lang: Lang) {
    #[cfg(test)]
    TEST_LANG.with(|cell| cell.set(lang));
    #[cfg(not(test))]
    {
        LANG.store(lang as u8, std::sync::atomic::Ordering::Relaxed);
        crate::config::set_language(lang.code());
    }
}

/// The language from the config file (English if none). When an editor opens.
pub fn load() {
    #[cfg(not(test))]
    if let Some(lang) = crate::config::language()
        .as_deref()
        .and_then(Lang::from_code)
    {
        LANG.store(lang as u8, std::sync::atomic::Ordering::Relaxed);
    }
}

/// The texts of the language in use.
pub fn t() -> &'static Text {
    lang().text()
}

/// Every text, in one language.
pub struct Text {
    // Panels.
    pub filter_panel: &'static str,
    pub scope_panel: &'static str,
    /// The kinds of plugin, at the top left.
    pub effect: &'static str,
    pub instrument: &'static str,
    pub note_fx: &'static str,

    /// The type buttons, in the order of `TypeParam::ALL`: low-pass, band-pass, high-pass, notch.
    pub types: [&'static str; 4],
    /// The scope's legend, and the meters under it.
    pub legend_in: &'static str,
    pub legend_out: &'static str,
    pub pitch_in: &'static str,
    pub rms_in: &'static str,
    pub rms_out: &'static str,

    // Help tips.
    pub kind_tip: &'static str,
    pub cutoff_tip: &'static str,
    pub resonance_tip: &'static str,
    pub type_tip: &'static str,
    pub scope_tip: &'static str,
    pub meter_tip: &'static str,
    pub language_tooltip: &'static str,
    pub help_tooltip: &'static str,
}

pub static EN: Text = Text {
    filter_panel: "FILTER",
    scope_panel: "SCOPE",
    effect: "Audio effect",
    instrument: "Instrument",
    note_fx: "Note effect",

    types: ["LP", "BP", "HP", "Notch"],
    legend_in: "In",
    legend_out: "Out",
    pitch_in: "Pitch in",
    rms_in: "RMS in",
    rms_out: "RMS out",

    kind_tip: "What this plugin is: an audio effect, an instrument or a note effect. Set when \
               the plugin is built (src/kind.rs).",
    cutoff_tip: "The cutoff frequency, 20 Hz to 20 kHz; a change glides there in 20 ms. Drag up \
                 or down (Shift: finer), or use the mouse wheel. Double-click: 1 kHz.",
    resonance_tip: "How much the filter rings at the cutoff: from none (0) to the most (1, a \
                    gain of 25, +28 dB, at the cutoff). Double-click: 0.",
    type_tip: "Low-pass, band-pass, high-pass or notch: four outputs of the same filter. A \
               change fades over 20 ms.",
    scope_tip: "The output (orange) in front of the input (grey), from where the output crosses \
                zero going up, so a steady tone stands still. Top right: the time across the \
                scope, and the level at its top edge.",
    meter_tip: "The input's fundamental (20 Hz to 4 kHz, – when it has none), and the level in \
                and out (RMS) over the last 0.17 s.",
    language_tooltip: "Language: English / Swedish (for every instance)",
    help_tooltip: "Show help tips",
};

pub static SV: Text = Text {
    filter_panel: "FILTER",
    scope_panel: "SKOP",
    effect: "Ljudeffekt",
    instrument: "Instrument",
    note_fx: "Noteffekt",

    types: ["LP", "BP", "HP", "Notch"],
    legend_in: "In",
    legend_out: "Ut",
    pitch_in: "Grundton in",
    rms_in: "RMS in",
    rms_out: "RMS ut",

    kind_tip: "Vad pluginet är: en ljudeffekt, ett instrument eller en noteffekt. Bestäms när \
               pluginet byggs (src/kind.rs).",
    cutoff_tip: "Brytfrekvensen, 20 Hz till 20 kHz; en ändring glider dit på 20 ms. Dra uppåt \
                 eller nedåt (Shift: finare), eller använd mushjulet. Dubbelklick: 1 kHz.",
    resonance_tip: "Hur mycket filtret ringar vid brytfrekvensen: från inget (0) till mest (1, \
                    25 gångers förstärkning, +28 dB, vid brytfrekvensen). Dubbelklick: 0.",
    type_tip: "Lågpass, bandpass, högpass eller notch: fyra utgångar från samma filter. Ett byte \
               tonas över på 20 ms.",
    scope_tip: "Utsignalen (orange) framför insignalen (grå), från där utsignalen går uppåt \
                genom noll, så att en jämn ton står still. Uppe till höger: tiden över skopet \
                och nivån vid dess överkant.",
    meter_tip: "Insignalens grundton (20 Hz till 4 kHz, – när den saknar en), och nivån in och \
                ut (RMS) över de senaste 0,17 s.",
    language_tooltip: "Språk: engelska / svenska (för alla instanser)",
    help_tooltip: "Visa hjälptips",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_is_kept_per_test_thread_and_read_by_its_code() {
        assert_eq!(lang(), Lang::En);
        set_lang(Lang::Sv);
        assert_eq!(t().scope_panel, "SKOP");
        assert_eq!(Lang::from_code("sv"), Some(Lang::Sv));
        assert_eq!(Lang::from_code("de"), None);
    }
}
