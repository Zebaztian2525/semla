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
//! English in both languages, with unchanged IDs; the knobs use the same names. (All but Cutoff Fine's, which
//! is Cutoff fin on its knob in Swedish.) (All but Cutoff Fine's, which
//! is Cutoff fin on its knob in Swedish.)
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
    pub response_panel: &'static str,
    pub envelope_panel: &'static str,
    pub sequencer_panel: &'static str,
    /// What is beside the filter.
    pub sequencer_button: &'static str,
    /// The buttons that copy and paste all the settings, their tips, and what came of it.
    pub copy_settings: &'static str,
    pub paste_settings: &'static str,
    pub copy_settings_tip: &'static str,
    pub paste_settings_tip: &'static str,
    pub settings_copied: &'static str,
    pub settings_pasted: &'static str,
    pub no_settings: &'static str,
    pub damaged_settings: &'static str,
    pub newer_settings: &'static str,
    pub no_clipboard: &'static str,
    /// The kinds of plugin, at the top left.
    pub effect: &'static str,
    pub instrument: &'static str,
    pub note_fx: &'static str,

    /// The BP switch, and what the response curve shows.
    pub bp: &'static str,
    /// Tone's two slopes.
    pub slopes: [&'static str; 2],
    /// And its two models.
    pub tone_models: [&'static str; 2],
    pub response_legend: &'static str,
    /// The noise's mode: following the input, or free.
    pub noise_modes: [&'static str; 2],
    /// What starts the envelope (a note, the sound, or the sequencer), with its caption, and the Legato switch.
    pub trigger: &'static str,
    pub triggers: [&'static str; 3],
    pub legato: &'static str,
    /// Which of the notes held Keytrack follows, with its caption.
    pub note_priority: &'static str,
    pub priorities: [&'static str; 3],
    /// When Keytrack glides, with its caption.
    pub glide_mode: &'static str,
    pub glide_modes: [&'static str; 2],
    /// The button that makes it another analog unit (a new seed for Vintage).
    pub new_unit: &'static str,
    /// The sequencer's switch, and the buttons of each row.
    pub seq_on: &'static str,
    pub clear_row: &'static str,
    pub random_row: &'static str,
    /// The model buttons (Clean, OTA) and the oversampling buttons, with their captions.
    pub model: &'static str,
    pub models: [&'static str; 2],
    pub oversampling: &'static str,
    pub oversampling_choices: [&'static str; 3],
    /// The scope's legend, and the meters under it.
    pub legend_in: &'static str,
    pub legend_out: &'static str,
    pub pitch_in: &'static str,
    pub rms_in: &'static str,
    pub rms_out: &'static str,

    // Help tips.
    pub kind_tip: &'static str,
    pub cutoff_tip: &'static str,
    pub fine: &'static str,
    pub fine_tip: &'static str,
    /// (A parameter's name, but one the owner wants in Swedish on the knob. The host's is English.)
    pub cutoff_fine: &'static str,
    pub cutoff_fine_tip: &'static str,
    pub resonance_tip: &'static str,
    pub mode_tip: &'static str,
    pub bp_tip: &'static str,
    pub low_cut_tip: &'static str,
    pub tone_tip: &'static str,
    pub slope_tip: &'static str,
    /// The slope with Ladder, where it does nothing.
    pub slope_ladder_tip: &'static str,
    pub tone_model_tip: &'static str,
    pub tone_res_tip: &'static str,
    pub bass_comp_tip: &'static str,
    /// Tone Res and Bass Comp with Clean, where they do nothing.
    pub only_ladder_tip: &'static str,
    pub response_tip: &'static str,
    pub drive_tip: &'static str,
    pub character_tip: &'static str,
    pub asymmetry_tip: &'static str,
    pub output_tip: &'static str,
    pub mix_tip: &'static str,
    pub vintage_tip: &'static str,
    pub new_unit_tip: &'static str,
    pub noise_tip: &'static str,
    pub noise_mode_tip: &'static str,
    pub model_tip: &'static str,
    pub attack_tip: &'static str,
    pub hold_tip: &'static str,
    pub decay_tip: &'static str,
    pub sustain_tip: &'static str,
    pub release_tip: &'static str,
    pub amount_tip: &'static str,
    pub velocity_tip: &'static str,
    pub keytrack_tip: &'static str,
    pub glide_tip: &'static str,
    pub priority_tip: &'static str,
    pub glide_mode_tip: &'static str,
    pub trigger_tip: &'static str,
    pub threshold_tip: &'static str,
    pub legato_tip: &'static str,
    /// What only a note that starts the envelope has (Velocity, Env Legato) without the trigger Note;
    /// Keytrack, Note Priority and Glide there in a project from before 0.10.1; and Threshold without Audio.
    pub only_note_tip: &'static str,
    pub old_keytrack_tip: &'static str,
    /// The button that gives such a project Keytrack with every trigger.
    pub follow_notes: &'static str,
    pub follow_notes_tip: &'static str,
    pub only_audio_tip: &'static str,
    pub envelope_tip: &'static str,
    pub sequencer_button_tip: &'static str,
    pub seq_on_tip: &'static str,
    pub seq_rate_tip: &'static str,
    pub seq_length_tip: &'static str,
    pub seq_swing_tip: &'static str,
    pub seq_gate_length_tip: &'static str,
    pub seq_cutoff_depth_tip: &'static str,
    pub seq_mode_depth_tip: &'static str,
    pub seq_smooth_tip: &'static str,
    pub gate_row_tip: &'static str,
    /// The Gate row while the trigger isn't Seq.
    pub gate_row_off_tip: &'static str,
    pub cutoff_row_tip: &'static str,
    pub mode_row_tip: &'static str,
    /// The Mode row while BP is on.
    pub mode_row_bp_tip: &'static str,
    pub clear_row_tip: &'static str,
    pub random_row_tip: &'static str,
    pub oversampling_tip: &'static str,
    /// The 1× button while the model is OTA (which runs at 2× at least).
    pub oversampling_ota_tip: &'static str,
    pub scope_tip: &'static str,
    pub meter_tip: &'static str,
    /// Added to every knob's tip.
    pub typing_tip: &'static str,
    pub language_tooltip: &'static str,
    pub help_tooltip: &'static str,
}

pub static EN: Text = Text {
    filter_panel: "FILTER",
    scope_panel: "SCOPE",
    response_panel: "RESPONSE",
    envelope_panel: "ENVELOPE",
    sequencer_panel: "SEQUENCER",
    sequencer_button: "SEQ",
    copy_settings: "Copy settings",
    paste_settings: "Paste settings",
    copy_settings_tip: "Puts all of Semla's settings in the clipboard as text: every parameter, the \
                        sequencer's steps, the unit (Vintage), Fine and whether the sequencer is unfolded. \
                        Paste them in another instance, or in Semla in another program; keep this window open \
                        until you have.",
    paste_settings_tip: "Sets everything as in the settings copied from another Semla, also an older one. The \
                         host can undo the parameters, but not the sequencer's steps, the unit, Fine \
                         or the unfolded panel. If the clipboard has anything else, nothing is changed.",
    settings_copied: "Settings copied",
    settings_pasted: "Settings pasted",
    no_settings: "No Semla settings in the clipboard",
    damaged_settings: "Damaged settings: nothing changed",
    newer_settings: "From a newer Semla: nothing changed",
    no_clipboard: "The clipboard can't be used",
    effect: "Audio effect",
    instrument: "Instrument",
    note_fx: "Note effect",

    bp: "BP",
    slopes: ["12 dB", "24 dB"],
    tone_models: ["Clean", "Ladder"],
    response_legend: "Low-level response (not the saturation)",
    noise_modes: ["Follow", "Free"],
    trigger: "Trigger",
    triggers: ["Note", "Audio", "Seq"],
    legato: "Env Legato",
    note_priority: "Note Priority",
    priorities: ["Last", "Low", "High"],
    glide_mode: "Glide",
    glide_modes: ["Always", "Legato"],
    new_unit: "New unit",
    seq_on: "Seq",
    clear_row: "Clear",
    random_row: "Random",
    model: "Model",
    models: ["Clean", "OTA"],
    oversampling: "Oversampling",
    oversampling_choices: ["1×", "2×", "4×"],
    legend_in: "In",
    legend_out: "Out",
    pitch_in: "Pitch in",
    rms_in: "RMS in",
    rms_out: "RMS out",

    kind_tip: "What this plugin is: an audio effect, an instrument or a note effect. Set when \
               the plugin is built (src/kind.rs).",
    cutoff_tip: "The cutoff frequency, 20 Hz to 20 kHz; a change glides there in 20 ms. Drag up \
                 or down, or use the mouse wheel. Double-click: 1 kHz. The blue ring \
                 shows where Cutoff Fine, the envelope, Keytrack, the sequencer and Vintage have it now.",
    fine: "Fine",
    fine_tip: "On, dragging Cutoff and Cutoff Fine is 10 times less sensitive, to find the exact place by ear. The \
               knobs still have their whole range. The same as holding Shift while you drag, which works on every knob; \
               both together are no finer. Saved with the project; not a parameter.",
    cutoff_fine: "Cutoff Fine",
    cutoff_fine_tip: "Tunes the cutoff by up to 100 cents (a semitone) down or up, whatever Cutoff is at. It adds to \
                      the envelope, Keytrack, the sequencer and Vintage, glides as Cutoff does, and can be \
                      automated. Double-click: 0.",
    resonance_tip: "How much the filter rings at the cutoff: from none (0) to the most (1, a \
                    gain of 25, +28 dB, at the cutoff). Double-click: 0.",
    mode_tip: "From low-pass (0) through notch (0.5) to high-pass (1), as on the SEM: a mix of \
               the filter's low-pass and high-pass outputs. Glides, so it can be modulated fast \
               without clicks. Ignored while BP is on. The blue ring \
               shows where the sequencer has it now. Double-click: LP.",
    bp_tip: "Band-pass: on, the filter's band-pass output is heard and Mode is ignored, as on \
             the original. Switching fades over 20 ms.",
    low_cut_tip: "Cleans out the bass after the filter: a plain high-pass, 12 dB per octave, without \
                  resonance or saturation (for a high-pass with character, turn Mode to HP). Nothing \
                  moves it but this knob. At 20 Hz it is not there at all. Double-click: 20 Hz.",
    tone_tip: "A low-pass after the filter. Clean: a gentle one that takes the sharpness off what Mode \
               leaves at the top. Ladder: where its resonance peak is. Nothing moves it but this knob. At 20 kHz it is not there at all. \
               Double-click: 20 kHz.",
    slope_tip: "How steeply Tone falls, per octave: 12 dB is softer, 24 dB darker. Switching fades over \
                20 ms. Does nothing with Tone at 20 kHz.",
    slope_ladder_tip: "Only with Tone's Clean: Ladder always falls by 24 dB per octave.",
    tone_model_tip: "Which low-pass Tone is. Clean: gentle, without resonance. Ladder: 24 dB per octave after \
                     old synthesizers', with a resonance of its own (Tone Res) and a mild saturation. \
                     Switching fades over 20 ms. Does nothing with Tone at 20 kHz.",
    tone_res_tip: "Ladder's resonance: a second peak, at Tone's frequency, besides the filter's own. At 1 it \
                   rings long but never by itself. The more of it, the less bass (see Bass Comp). \
                   Double-click: 0.",
    bass_comp_tip: "How much of the bass that Tone Res takes is put back. 0 %: none, as in old synthesizers \
                    (14 dB less bass at the most Tone Res). 100 %: the bass stands still, and the peak \
                    rises over it. Double-click: 0 %.",
    only_ladder_tip: "Only with Tone's Ladder: choose it under Tone.",
    response_tip: "The filter's frequency response for small signals, from Cutoff, Resonance, \
                   Mode, BP, Low Cut, Tone, Mix, the model and the oversampling, 20 Hz to 20 kHz. It \
                   moves with the envelope and the sequencer. Louder signals saturate, which the curve doesn't \
                   show: listen, or look at the scope.",
    drive_tip: "Level into the filter, 0 to +24 dB, taken off again after it: more Drive, more \
                saturation, not more volume. Double-click: 0 dB.",
    asymmetry_tip: "Even harmonics: the filter's saturation bends one half of the wave a little more than the other, in \
                    both models. They grow with the level in the filter, so with Drive, the input and Resonance, most \
                    in OTA; quiet sounds aren't changed. About 50 %: warmth, 100 %: clearly thicker. 0 %: none. Double-click: 0 %.",
    character_tip: "How soon the OTA model saturates, 1 to 3. Lower: sooner and more, the \
                    resonance held down sooner; higher: cleaner and more resonant. Only OTA. \
                    Double-click: 2.",
    output_tip: "The output level, −12 to +12 dB. Above +6 dBFS a soft limit rounds the peaks \
                 off. Double-click: 0 dB.",
    mix_tip: "Dry to wet: 0 % is the untouched input, 100 % the filter alone. The dry signal is \
              delayed as much as the filter's oversampling delays the sound, so they stay in \
              phase. Double-click: 100 %.",
    vintage_tip: "How much it behaves like an old analog unit: the cutoff drifts slowly (at most a \
                  tenth of an octave), and left and right differ a little in cutoff, resonance \
                  and Character. At 0 % nothing drifts and both sides are the same. \
                  Double-click: 0 %.",
    new_unit_tip: "Another unit of the same filter: new small differences between left and right, and \
                   a new drift. Heard when Vintage is over 0 %. Saved with the project, which then \
                   sounds the same every time. Can't be undone.",
    noise_tip: "White noise into the filter, after Drive: 100 % is −20 dBFS, 50 % −38 dBFS, 0 % \
                none. Only in the filtered sound, not in the dry. More Drive makes it quieter. \
                Double-click: 0 %.",
    noise_mode_tip: "Follow: the noise follows the input's level, and is silent when the input \
                     is. Free: constant noise, in silence too. With Free and a high Resonance \
                     the filter whistles by itself.",
    model_tip: "Clean: the filter of Semla 0.1 (saturation on its two integrators' states). \
                OTA: saturation at the integrators' inputs, as in the original circuit: it \
                bends near and above the cutoff, and holds the resonance down at high levels.",
    attack_tip: "The time from nothing to the top, 0.5 ms to 10 s. Double-click: 1 ms.",
    hold_tip: "How long the envelope stays at the top before it falls, 0 to 2 s. Double-click: 0.",
    decay_tip: "The time to fall from the top to Sustain (until a thousandth of the way is left), \
                1 ms to 10 s. Most of it happens early: half the way in a tenth of the time. \
                Double-click: 300 ms.",
    sustain_tip: "The level the envelope stays at while the note is held, 0 to 100 % of the top. \
                  Double-click: 20 %.",
    release_tip: "The time to fall to nothing once the note is let go (until a thousandth is \
                  left), 1 ms to 10 s. Double-click: 300 ms.",
    amount_tip: "How far the envelope moves the cutoff at its top, −8 to +8 octaves: +1 is twice \
                 the frequency, −1 half. At 0 the envelope does nothing. Double-click: 0.",
    velocity_tip: "How much a softly played note gets less of Env Amount: 0 % every note gets all \
                   of it, 100 % in proportion to the velocity. Double-click: 0 %.",
    keytrack_tip: "The cutoff follows the note, from C3: at 100 % an octave higher note has twice \
                   the cutoff. It follows one note at a time (see Note Priority), whatever the Trigger is. \
                   Double-click: 0 %.",
    glide_tip: "How long Keytrack takes to glide to a new note, 0 to 1000 ms, whatever the \
                interval is. 0: at once. The envelope isn't affected. Double-click: 0.",
    glide_mode_tip: "When Keytrack glides. Always: to every new note. Legato: only while another \
                     note is held, also back to it when you let one go; a note after a pause is \
                     there at once. What starts the envelope is Env Legato's, not this.",
    priority_tip: "Which note Keytrack follows when several are held: the last one played, the \
                   lowest or the highest. Low keeps the cutoff still when you play a chord over a \
                   held bass note. What starts the envelope is the same for all.",
    trigger_tip: "What starts the envelope. Note: notes to the plugin (put it after the \
                  instrument on an instrument track). Audio: hits in the sound, over Threshold. \
                  Seq: the sequencer's Gate row. Keytrack follows the notes with all three.",
    threshold_tip: "The level that starts the envelope, −60 to 0 dBFS. It is let go when the \
                    sound has fallen 6 dB under it. Double-click: −24 dB.",
    legato_tip: "The envelope's legato. On: a note played while another is held doesn't start the \
                 envelope again. Off: every note does. (Keytrack's glide has its own: Glide, \
                 Legato.)",
    only_note_tip: "Only with the trigger Note: hits in the sound and the sequencer's steps have no \
                    velocity, and don't overlap.",
    old_keytrack_tip: "Only with the trigger Note in this project: it was saved by Semla 0.10.0 or \
                       older, and keeps its sound. The button above, Follow notes in all modes, \
                       changes that.",
    follow_notes: "Follow notes in all modes",
    follow_notes_tip: "This project was saved by Semla 0.10.0 or older, where Keytrack, Note Priority \
                       and Glide only work with the trigger Note. Click: they follow the notes with \
                       Audio and Seq too, as in a new instance. The sound may change there, if \
                       Keytrack is up and notes come. Can't be undone. Save the project or the \
                       preset afterwards.",
    only_audio_tip: "Only with the trigger Audio.",
    envelope_tip: "The envelope's shape. The dot is where it is now. Each part is as wide as its \
                   knob is turned up, not to a common time scale.",
    sequencer_button_tip: "Unfold the step sequencer to the right of the window, or fold it in; the window gets wider or narrower. It plays just the same folded in. The dot: Seq is on.",
    seq_on_tip: "The sequencer on or off. It plays only while the host does, in time with the \
                 song: from anywhere in it, the step is the one that belongs there. Off, it \
                 does nothing to the sound.",
    seq_rate_tip: "How long a step is, as a note value (T: a triplet). Steps are counted from \
                   the start of the song.",
    seq_length_tip: "How many steps are played before it starts over, 1 to 16. The ones past \
                     it are faded. Double-click: 16.",
    seq_swing_tip: "Every second step comes later: 50 % straight, 66.7 % as in triplets, 75 % \
                    halfway to the next step. Double-click: 50 %.",
    seq_gate_length_tip: "How long a gate holds the envelope open, 10 to 100 % of its step. \
                          The release starts there. Double-click: 50 %.",
    seq_cutoff_depth_tip: "How much of the Cutoff row is used: at 100 % the octaves drawn, at \
                           0 % none. Double-click: 100 %.",
    seq_mode_depth_tip: "How far the Mode row takes Mode from its knob: at 100 % all the way \
                         to the step's value, at 0 % not at all. Double-click: 100 %.",
    seq_smooth_tip: "How much of a step the Cutoff and Mode rows take to glide to its value: 0 \
                     % a jump (in 1 ms, so that it doesn't click), 100 % all of it. \
                     Double-click: 0 %.",
    gate_row_tip: "A lit step starts the envelope and holds it for Gate Length. Click, or drag \
                   over several.",
    gate_row_off_tip: "A lit step starts the envelope, but only with the envelope's trigger \
                       Seq, which isn't chosen now. Click, or drag over several.",
    cutoff_row_tip: "Moves the cutoff while the step plays, −4 to +4 octaves in semitones, \
                     added to the envelope and the rest. Drag over the steps to draw. \
                     Double-click: 0.",
    mode_row_tip: "Mode while the step plays, from LP at the bottom to HP at the top, in place \
                   of the knob. –: the knob's. Drag over the steps to draw. Double-click: –.",
    mode_row_bp_tip: "The Mode row does nothing while BP is on, as the Mode knob.",
    clear_row_tip: "Empties all 16 steps of this row. Can't be undone.",
    random_row_tip: "New random steps in all 16 of this row: half of the gates lit, the cutoff \
                     within ±2 octaves, any Mode. Can't be undone.",
    oversampling_tip: "Runs the filter at 2 or 4 times the sample rate, so that its distortion \
                       doesn't fold back as inharmonic tones. Delays the sound a little \
                       (reported to the host). 1× is for Clean only.",
    oversampling_ota_tip: "1× is for Clean only: OTA always runs at 2× at least (at 1× it isn't \
                           exact near the top of the range). Switch to Clean to use 1×.",
    scope_tip: "The output (orange) in front of the input (grey), from where the output crosses \
                zero going up, so a steady tone stands still. Top right: the time across the \
                scope, and the level at its top edge.",
    meter_tip: "The input's fundamental (20 Hz to 4 kHz, – when it has none), and the level in \
                and out (RMS) over the last 0.17 s.",
    typing_tip: "Finer: hold Shift while you drag. Type a value in: Alt+click the knob, or double-click the \
                 value under it.",
    language_tooltip: "Language: English / Swedish (for every instance)",
    help_tooltip: "Show help tips",
};

pub static SV: Text = Text {
    filter_panel: "FILTER",
    scope_panel: "SKOP",
    response_panel: "FREKVENSSVAR",
    envelope_panel: "ENVELOPE",
    sequencer_panel: "SEQUENCER",
    sequencer_button: "SEQ",
    copy_settings: "Kopiera inställningar",
    paste_settings: "Klistra in inställningar",
    copy_settings_tip: "Lägger alla Semlas inställningar i urklipp som text: varje parameter, sequencerns \
                        steg, exemplaret (Vintage), Fin och om sequencern är utfälld. Klistra in dem i en annan \
                        instans, eller i Semla i ett annat program; ha det här fönstret öppet tills du har \
                        gjort det.",
    paste_settings_tip: "Ställer in allt som i inställningarna som kopierats från en annan Semla, även en \
                         äldre. Värden kan ångra parametrarna, men inte sequencerns steg, exemplaret, Fin eller \
                         den utfällda panelen. Finns något annat i urklipp ändras ingenting.",
    settings_copied: "Inställningarna är kopierade",
    settings_pasted: "Inställningarna är inklistrade",
    no_settings: "Inga Semla-inställningar i urklipp",
    damaged_settings: "Trasiga inställningar: inget ändrat",
    newer_settings: "Från en nyare Semla: inget ändrat",
    no_clipboard: "Urklipp går inte att använda",
    effect: "Ljudeffekt",
    instrument: "Instrument",
    note_fx: "Noteffekt",

    bp: "BP",
    slopes: ["12 dB", "24 dB"],
    tone_models: ["Ren", "Ladder"],
    response_legend: "Lågnivåsvar (visar inte mättningen)",
    noise_modes: ["Följ", "Fritt"],
    trigger: "Trigger",
    triggers: ["Not", "Ljud", "Seq"],
    legato: "Env Legato",
    note_priority: "Notprioritet",
    priorities: ["Sist", "Låg", "Hög"],
    glide_mode: "Glide",
    glide_modes: ["Alltid", "Legato"],
    new_unit: "Nytt exemplar",
    seq_on: "Seq",
    clear_row: "Rensa",
    random_row: "Slumpa",
    model: "Modell",
    models: ["Ren", "OTA"],
    oversampling: "Översampling",
    oversampling_choices: ["1×", "2×", "4×"],
    legend_in: "In",
    legend_out: "Ut",
    pitch_in: "Grundton in",
    rms_in: "RMS in",
    rms_out: "RMS ut",

    kind_tip: "Vad pluginet är: en ljudeffekt, ett instrument eller en noteffekt. Bestäms när \
               pluginet byggs (src/kind.rs).",
    cutoff_tip: "Brytfrekvensen, 20 Hz till 20 kHz; en ändring glider dit på 20 ms. Dra uppåt \
                 eller nedåt, eller använd mushjulet. Dubbelklick: 1 kHz. \
                 Den blå ringen visar var Cutoff fin, envelopet, Keytrack, sequencern och Vintage har den just nu.",
    fine: "Fin",
    fine_tip: "På är Cutoff och Cutoff fin 10 gånger mindre känsliga när man drar, så att man kan lyssna sig fram \
               till exakt rätt läge. Rattarna har kvar hela sitt område. Samma sak som att hålla Shift medan man \
               drar, vilket går på alla rattar; båda tillsammans blir inte finare. Sparas med projektet; ingen parameter.",
    cutoff_fine: "Cutoff fin",
    cutoff_fine_tip: "Stämmer brytfrekvensen upp till 100 cent (en halvton) nedåt eller uppåt, var Cutoff än står. Läggs \
                      till envelopet, Keytrack, sequencern och Vintage, glider som Cutoff och går att \
                      automatisera. Dubbelklick: 0.",
    resonance_tip: "Hur mycket filtret ringar vid brytfrekvensen: från inget (0) till mest (1, \
                    25 gångers förstärkning, +28 dB, vid brytfrekvensen). Dubbelklick: 0.",
    mode_tip: "Från lågpass (0) via notch (0,5) till högpass (1), som på SEM: en blandning av \
               filtrets lågpass- och högpassutgångar. Glider, så den kan moduleras snabbt utan \
               klick. Gäller inte när BP är på. Den blå ringen visar var sequencern har den just nu. \
               Dubbelklick: LP.",
    bp_tip: "Bandpass: på hörs filtrets bandpassutgång och Mode gäller inte, som på \
             originalet. Bytet tonas över på 20 ms.",
    low_cut_tip: "Städar bort basen efter filtret: ett enkelt högpass, 12 dB per oktav, utan resonans \
                  och mättning (för ett högpass med karaktär, vrid Mode till HP). Inget annat än \
                  den här ratten flyttar det. Vid 20 Hz är det inte med alls. Dubbelklick: 20 Hz.",
    tone_tip: "Ett lågpass efter filtret. Ren: ett mjukt, som tar bort skärpan i det som Mode lämnar \
               kvar högst upp. Ladder: här hamnar dess resonanstopp. Inget annat än den här ratten flyttar det. Vid 20 kHz är det inte med \
               alls. Dubbelklick: 20 kHz.",
    slope_tip: "Hur brant Tone faller, per oktav: 12 dB är mjukare, 24 dB mörkare. Bytet tonas över på \
                20 ms. Gör inget med Tone på 20 kHz.",
    slope_ladder_tip: "Bara med Tones Ren: Ladder faller alltid med 24 dB per oktav.",
    tone_model_tip: "Vilket lågpass Tone är. Ren: mjukt, utan resonans. Ladder: 24 dB per oktav efter gamla \
                     syntars, med en egen resonans (Tone Res) och en mild mättning. Bytet tonas över på \
                     20 ms. Gör inget med Tone på 20 kHz.",
    tone_res_tip: "Ladders resonans: en andra topp, vid Tones frekvens, utöver filtrets egen. På 1 ringer \
                   den länge men aldrig av sig själv. Ju mer av den, desto mindre bas (se Bass Comp). \
                   Dubbelklick: 0.",
    bass_comp_tip: "Hur mycket av basen som Tone Res tar som läggs tillbaka. 0 %: inget, som i gamla syntar \
                    (14 dB mindre bas vid mest Tone Res). 100 %: basen står still, och toppen reser sig \
                    över den. Dubbelklick: 0 %.",
    only_ladder_tip: "Bara med Tones Ladder: välj den under Tone.",
    response_tip: "Filtrets frekvenssvar för svaga signaler, från Cutoff, Resonance, Mode, BP, \
                   Low Cut, Tone, Mix, modellen och översamplingen, 20 Hz till 20 kHz. Den rör sig med envelopet och sequencern. \
                   Starkare signaler mättas, vilket kurvan inte visar: lyssna, eller titta på \
                   skopet.",
    drive_tip: "Nivån in i filtret, 0 till +24 dB, som tas bort igen efter det: mer Drive ger mer \
                mättning, inte högre volym. Dubbelklick: 0 dB.",
    asymmetry_tip: "Jämna övertoner: filtrets mättnad böjer ena halvan av vågen lite mer än den andra, i båda \
                    modellerna. De växer med nivån i filtret, alltså med Drive, insignalen och Resonance, mest \
                    i OTA; svaga ljud ändras inte. Cirka 50 %: värme, 100 %: tydligt tjockare. 0 %: inga. Dubbelklick: 0 %.",
    character_tip: "Hur tidigt OTA-modellen mättas, 1 till 3. Lägre: tidigare och mer, \
                    resonansen hålls nere tidigare; högre: renare och mer resonant. Bara OTA. \
                    Dubbelklick: 2.",
    output_tip: "Utnivån, −12 till +12 dB. Över +6 dBFS rundar en mjuk begränsning av topparna. \
                 Dubbelklick: 0 dB.",
    mix_tip: "Från torrt till filtrerat: 0 % är den orörda insignalen, 100 % bara filtret. Den \
              torra signalen fördröjs lika mycket som filtrets översampling fördröjer ljudet, så \
              att de ligger i fas. Dubbelklick: 100 %.",
    vintage_tip: "Hur mycket det beter sig som en gammal analog enhet: brytfrekvensen driver \
                  långsamt (högst en tiondels oktav), och vänster och höger skiljer sig lite i \
                  brytfrekvens, resonans och Character. På 0 % driver inget och båda sidor är \
                  lika. Dubbelklick: 0 %.",
    new_unit_tip:
        "Ett annat exemplar av samma filter: nya små skillnader mellan vänster och höger, \
                   och en ny drift. Hörs när Vintage är över 0 %. Sparas med projektet, som sedan \
                   låter likadant varje gång. Kan inte ångras.",
    noise_tip: "Vitt brus in i filtret, efter Drive: 100 % är −20 dBFS, 50 % −38 dBFS, 0 % inget. \
                Bara i det filtrerade ljudet, inte i det torra. Mer Drive gör det svagare. \
                Dubbelklick: 0 %.",
    noise_mode_tip: "Följ: bruset följer insignalens nivå och är tyst när insignalen är tyst. \
                     Fritt: konstant brus, även i tystnad. Med Fritt och hög Resonance visslar \
                     filtret av sig självt.",
    model_tip: "Ren: filtret från Semla 0.1 (mättning på de två integratorernas tillstånd). OTA: \
                mättning på integratorernas ingångar, som i originalkretsen: det böjer av nära \
                och över brytfrekvensen och håller nere resonansen vid höga nivåer.",
    attack_tip: "Tiden från noll till toppen, 0,5 ms till 10 s. Dubbelklick: 1 ms.",
    hold_tip: "Hur länge envelopet stannar på toppen innan det faller, 0 till 2 s. \
               Dubbelklick: 0.",
    decay_tip: "Tiden att falla från toppen till Sustain (tills en tusendel av vägen är kvar), \
                1 ms till 10 s. Det mesta händer tidigt: halva vägen på en tiondel av tiden. \
                Dubbelklick: 300 ms.",
    sustain_tip: "Nivån envelopet stannar på medan noten hålls, 0 till 100 % av toppen. \
                  Dubbelklick: 20 %.",
    release_tip: "Tiden att falla till noll när noten släpps (tills en tusendel är kvar), 1 ms \
                  till 10 s. Dubbelklick: 300 ms.",
    amount_tip:
        "Hur långt envelopet flyttar brytfrekvensen på sin topp, −8 till +8 oktaver: +1 är \
                 dubbla frekvensen, −1 halva. På 0 gör envelopet inget. Dubbelklick: 0.",
    velocity_tip: "Hur mycket mindre av Env Amount en svagt spelad not får: 0 % alla noter får \
                   allt, 100 % i proportion till anslaget. Dubbelklick: 0 %.",
    keytrack_tip: "Brytfrekvensen följer noten, räknat från C3: på 100 % får en oktav högre not \
                   dubbla brytfrekvensen. Den följer en not i taget (se Notprioritet), \
                   vad Trigger än står på. Dubbelklick: 0 %.",
    glide_tip: "Hur lång tid Keytrack tar på sig att glida till en ny not, 0 till 1000 ms, hur \
                stort intervallet än är. 0: genast. Envelopet påverkas inte. Dubbelklick: 0.",
    glide_mode_tip: "När Keytrack glider. Alltid: till varje ny not. Legato: bara medan en annan \
                     not hålls, också tillbaka till den när du släpper en; en not efter en paus \
                     är där genast. Vad som startar envelopet styr Env Legato, inte det här.",
    priority_tip: "Vilken not Keytrack följer när flera hålls: den senast spelade, den lägsta \
                   eller den högsta. Låg håller brytfrekvensen stilla när du spelar ett ackord \
                   över en hållen baston. Vad som startar envelopet är detsamma för alla.",
    trigger_tip: "Vad som startar envelopet. Not: noter till pluginet (lägg det efter \
                  instrumentet på ett instrumentspår). Ljud: slag i ljudet, över Threshold. Seq: \
                  sequencerns Gate-rad. Keytrack följer noterna med alla tre.",
    threshold_tip:
        "Nivån som startar envelopet, −60 till 0 dBFS. Det släpps när ljudet har fallit \
                    6 dB under den. Dubbelklick: −24 dB.",
    legato_tip: "Envelopets legato. På: en not som spelas medan en annan hålls startar inte om \
                 envelopet. Av: varje not gör det. (Keytracks glidning har sin egen: Glide, \
                 Legato.)",
    only_note_tip: "Bara med triggern Not: slag i ljudet och sequencerns steg har ingen \
                    anslagsstyrka, och överlappar inte.",
    old_keytrack_tip: "Bara med triggern Not i det här projektet: det sparades av Semla 0.10.0 \
                       eller äldre, och behåller sitt ljud. Knappen ovanför, Följ noter i alla \
                       lägen, ändrar det.",
    follow_notes: "Följ noter i alla lägen",
    follow_notes_tip: "Det här projektet sparades av Semla 0.10.0 eller äldre, där Keytrack, \
                       Notprioritet och Glide bara fungerar med triggern Not. Klicka: de följer \
                       noterna med Ljud och Seq också, som i en ny instans. Ljudet kan ändras \
                       där, om Keytrack är uppvriden och noter kommer. Kan inte ångras. Spara \
                       projektet eller presetet efteråt.",
    only_audio_tip: "Bara med triggern Ljud.",
    envelope_tip: "Envelopets form. Pricken är var det är just nu. Varje del är så bred som dess \
                   ratt är uppvriden, inte i en gemensam tidsskala.",
    sequencer_button_tip: "Fäll ut step-sequencern till höger i fönstret, eller fäll in den; fönstret blir bredare eller smalare. Den spelar likadant infälld. Pricken: Seq är på.",
    seq_on_tip: "Sequencern av eller på. Den går bara när värden spelar, i takt med låten: var \
                 man än startar är det steget som hör dit. Av gör den inget med ljudet.",
    seq_rate_tip: "Hur långt ett steg är, som notvärde (T: triol). Stegen räknas från låtens \
                   början.",
    seq_length_tip: "Hur många steg som spelas innan det börjar om, 1 till 16. Stegen efter är \
                     nedtonade. Dubbelklick: 16.",
    seq_swing_tip: "Vartannat steg kommer senare: 50 % rakt, 66,7 % som i trioler, 75 % \
                    halvvägs till nästa steg. Dubbelklick: 50 %.",
    seq_gate_length_tip: "Hur länge en gate håller envelopet öppet, 10 till 100 % av steget. \
                          Där börjar Release. Dubbelklick: 50 %.",
    seq_cutoff_depth_tip: "Hur mycket av Cutoff-raden som används: på 100 % de oktaver som är \
                           ritade, på 0 % inga. Dubbelklick: 100 %.",
    seq_mode_depth_tip: "Hur långt Mode-raden för Mode från ratten: på 100 % ända till stegets \
                         värde, på 0 % inte alls. Dubbelklick: 100 %.",
    seq_smooth_tip: "Hur stor del av steget som Cutoff- och Mode-raderna tar på sig att glida \
                     till dess värde: 0 % ett hopp (på 1 ms, så att det inte klickar), 100 % \
                     hela. Dubbelklick: 0 %.",
    gate_row_tip: "Ett tänt steg startar envelopet och håller det under Gate Length. Klicka, \
                   eller dra över flera.",
    gate_row_off_tip: "Ett tänt steg startar envelopet, men bara med envelopets trigger Seq, \
                       som inte är vald nu. Klicka, eller dra över flera.",
    cutoff_row_tip: "Flyttar brytfrekvensen medan steget spelas, −4 till +4 oktaver i \
                     halvtoner, ovanpå envelopet och resten. Dra över stegen för att rita. \
                     Dubbelklick: 0.",
    mode_row_tip: "Mode medan steget spelas, från LP längst ner till HP längst upp, i stället \
                   för ratten. –: rattens. Dra över stegen för att rita. Dubbelklick: –.",
    mode_row_bp_tip: "Mode-raden gör inget medan BP är på, precis som Mode-ratten.",
    clear_row_tip: "Tömmer radens alla 16 steg. Kan inte ångras.",
    random_row_tip: "Nya slumpade steg i radens alla 16: hälften av gaterna tända, \
                     brytfrekvensen inom ±2 oktaver, valfritt Mode. Kan inte ångras.",
    oversampling_tip: "Kör filtret på 2 eller 4 gånger samplingsfrekvensen, så att dess \
                       distorsion inte viks tillbaka som oharmoniska toner. Fördröjer ljudet lite \
                       (rapporteras till värden). 1× gäller bara Ren.",
    oversampling_ota_tip: "1× gäller bara Ren: OTA körs alltid på minst 2× (på 1× är det inte \
                           exakt högt upp i registret). Byt till Ren för att använda 1×.",
    scope_tip: "Utsignalen (orange) framför insignalen (grå), från där utsignalen går uppåt \
                genom noll, så att en jämn ton står still. Uppe till höger: tiden över skopet \
                och nivån vid dess överkant.",
    meter_tip: "Insignalens grundton (20 Hz till 4 kHz, – när den saknar en), och nivån in och \
                ut (RMS) över de senaste 0,17 s.",
    typing_tip: "Finare: håll Shift medan du drar. Skriv in ett värde: Alt+klicka på ratten, eller dubbelklicka \
                 på värdet under den.",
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
