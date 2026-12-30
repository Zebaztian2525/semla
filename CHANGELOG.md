# Changelog

## 0.12.0 – 2026-12-30

- Asymmetry, a new parameter: the filter's saturation bends one half of the wave a little more than the other, in both models, and gives
  even harmonics (the 2nd, 4th and so on) beside the odd ones. They grow with Asymmetry and with the level in the filter, most in OTA.
  Automatable; it glides over 20 ms. A high-pass at 3 Hz keeps the output free of DC, only while Asymmetry is over 0 %.
- At Asymmetry 0 %, the default, the sound is the same as 0.11.3's, bit for bit.
- The names of the knobs in the FILTER panel no longer run together ("Character" and "Asymmetry", "Tone Res" and "Bass Comp"). The window's
  size is the same.
- State version 15: older projects, presets and copied settings open with Asymmetry at 0.

## 0.11.3 – 2026-12-24

- Cutoff Fine, a new parameter: ±100 cents on the cutoff, for tuning it exactly. It adds to the envelope, Keytrack, the
  sequencer and Vintage, glides over 20 ms as Cutoff does, and can be automated and modulated. A small knob beside Fine; Cutoff's blue
  ring and the response show the cutoff with it. Older projects open with it at 0.
- Fine, a switch under Cutoff: dragging Cutoff or Cutoff Fine is 10 times less sensitive, to find the exact place by ear. The knobs still
  have their whole range. It is saved with the project and with Copy settings, and is no parameter; older projects open with it off.
- Shift+drag, 10 times finer, was there on every knob, but only Cutoff's help tip said so: now every knob's does. With Fine on it is no
  finer still.
- With Cutoff Fine at 0 the sound is the same, bit for bit.

## 0.11.2 – 2026-12-24

The first public release. What Semla can do is in the [README](README.md) and the [manual](docs/MANUAL.md); new since 0.11.1:

- Copy settings and Paste settings, at the top of the window: every parameter, the sequencer's steps, the unit (Vintage) and
  whether the sequencer is unfolded, through the clipboard as text. For opening exactly the same Semla in another instance
  or another program, such as an analyzer.
- The host gets each parameter that changes as a gesture, to undo. Settings copied in an older version are brought up to date as
  its projects are.
- Text that isn't settings, or isn't whole, changes nothing, and the window says so.
- The README and the manual describe installing on Linux, and what is supported. The release zip includes
  `THIRD_PARTY_NOTICES.md`.
- The sound is the same, bit for bit.

## Development before the first release

Versions that were never published.

### 0.11.1

- Type a knob's value in: Alt+click the knob, or double-click the value under it. Enter or a click elsewhere sets it, Esc
  leaves it. With units or without, with a dot or a comma (250, 1,2 kHz, -3 dB, 50 %); past the range is its end, and what
  isn't a value makes the field blink. The host gets it as one gesture, to undo or record. Every knob's help tip says so.
- Linux: the window sees Alt and Num Lock, which it didn't before, and reads the keyboard in the layout in use, not always
  as a US one (`-` on a Swedish keyboard was `/`).
- Text that the host sends for a parameter can't crash the plugin any more, whatever it is: "å" for Cutoff, Low Cut or Tone
  did (nih-plug's own reading of note names; described in `vendor/README.md`). For every parameter, text that isn't a value now
  changes nothing: it turned BP, Env Legato and Seq On off, and "nan" was taken as a value. Values typed in the host are read
  as in Semla's window, so 1,2 kHz and 1.2k are 1200 Hz there too.
- The sound is the same, bit for bit.

### 0.11.0

- Tone Model: Clean (the Tone there was, unchanged) or Ladder, a resonant low-pass of 24 dB per octave after the transistor
  ladder in old synthesizers: four one-pole stages with feedback round them, a mild saturation in the stages and in the
  feedback, solved per sample at the filter's oversampled rate. Switching fades over 20 ms.
- Tone Res: Ladder's resonance, a second peak at Tone's frequency besides the filter's own. At the most it rings long, but
  never by itself.
- Bass Comp: how much of the bass that Tone Res takes is put back. 0 %, the default, is the real ladder's thinner bass.
- The slope is dimmed with Ladder, Tone Res and Bass Comp with Clean. The window is the same size, and the response curve
  shows all of it.
- Projects saved with 0.10.1 and before open with Clean, Tone Res 0 and Bass Comp 0 %, and sound the same, bit for bit.
- `measure`: `--tone-model`, `--tone-res` and `--bass-comp`.
- The manual has a recipe, Vintage Band.

### 0.10.1

- Keytrack, Note Priority and Glide follow the notes with every trigger, Note, Audio and Seq, and aren't dimmed any more: the
  trigger only says what starts the envelope. Velocity and Env Legato still need the trigger Note. Without notes, as on
  an audio track, Keytrack stands still at C3, as before.
- Projects and presets saved with 0.10.0 and before sound the same, bit for bit: they keep Keytrack to the trigger Note,
  and have it dimmed with the others, also when they are saved again. New instances have it with every trigger.
- Such a project has a button over Keytrack, Follow notes in all modes, which gives it the new way for good (it can't be
  undone; save afterwards). The manual has a section on it.

### 0.10.0

- Tone: a gentle low-pass after the filter and Mode / BP, 200 Hz–20 kHz, for the sharpness that Mode leaves above
  the notch. No resonance, 3 dB down at Tone, with a mild saturation as the OTA model's. Nothing but its knob moves it.
  At 20 kHz, the default, it isn't there at all.
- Slope: 12 or 24 dB per octave for it.
- Low Cut: a plain high-pass after the filter, 20 Hz–1 kHz, 12 dB per octave, to clean out the bass: no resonance and no
  saturation, unlike Mode at HP. At 20 Hz, the default, it isn't there at all.
- All three are in the FILTER panel, in the same window size, and the response curve shows them. Noise has moved down beside
  Drive, which it comes after.
- Projects saved with 0.9 and before open with Low Cut 20 Hz, Tone 20 kHz and 12 dB, and sound the same, bit for bit.
- `measure`: `--lowcut`, `--tone` and `--slope`.
- The manual has a recipe, Warm notch pad.

### 0.9.0

- Glide Mode: Always (as before: every new note glides) or Legato: Keytrack glides only while another note
  is held, also back to it; a note after a pause is there at once, without a click.
- The envelope's Legato is now called Env Legato, to tell the two apart. It is the same parameter: projects
  and automation keep it.
- The sequencer is a panel of its own that unfolds to the right with the button SEQ, in place of the tabs: the
  window gets wider (1296 × 560 instead of 860 × 560), and the response and the scope are always there.
  Whether it is unfolded is saved with the project and presets; older projects open with it folded in.
- The window asks the host for the size it is getting, not the one it had (a fault in nih_plug_egui, see
  `vendor/README.md`), and follows when a preset with another size is loaded while it is open.
- Projects saved with 0.8 and before open with Always, and sound the same, bit for bit.
- `measure`: `--glide-mode`, and `-` for a pause among the notes of `--note`.

### 0.8.0

- Note Priority: which of the notes held Keytrack follows, the last (as before), the lowest or the
  highest. Low keeps the cutoff still while chords are played over a held bass note. What starts the
  envelope is the same for all.
- Glide, 0–1000 ms: Keytrack slides to a new note, in octaves and in the same time whatever the interval
  is. The envelope isn't affected.
- Both are in the ENVELOPE panel; Legato has moved up beside the trigger's caption.
- Projects saved with 0.7 and before open with Last and Glide 0, and sound the same, bit for bit.
- `measure`: `--priority`, `--glide`, and several notes for `--note`.

### 0.7.0

- A step sequencer in time with the host: 16 steps, Length 1–16, Rate 1/4 to 1/32 and the triplets 1/8T and
  1/16T, Swing 50–75 %. Steps are counted from the song position, so it is in time wherever playback
  starts, and each starts on its very sample.
- Three rows: Gate starts the envelope (with its new trigger Seq), for Gate Length of the step; Cutoff
  moves the cutoff −4 to +4 octaves; Mode takes the Mode knob's place. Cutoff Depth, Mode Depth, and Smooth,
  which glides between the steps.
- The steps are drawn in the window, in the new tab Sequencer (Scope has the response and the oscilloscope),
  with Clear and Random for each row. They are saved with the project and in presets.
- The Mode knob has a blue ring where the sequencer takes it.
- Projects saved with 0.6 and before open with the sequencer off and an empty pattern, and sound the same,
  bit for bit.
- `measure`: `--pattern`, `--bpm` and the sequencer's options, for the cutoff over time with a playing host.
  `tests/sequencer.py`: the built plugin with a playing host; `tests/state_compat.py`: `--play`.

### 0.6.0

- Vintage (0–100 %, 0 % for new instances): an analog unit's slow drift of the cutoff (at most ±0.1
  octave, nearly all of it slower than 0.5 Hz, left and right mostly together) and fixed differences
  between left and right (cutoff ±3 %, the resonance's damping ±2 %, Character ±3 %).
- All of it follows from a seed saved with the project, which sounds the same every time it is
  opened. New instances get one of their own; the button New unit draws another.
- The Cutoff knob's blue ring and the RESPONSE curve show Vintage's part too.
- Projects saved with 0.5 and before open with Vintage 0 % and a fixed seed, and sound the same, bit
  for bit.
- `measure`: `--vintage` and `--seed`, for the unit's tolerances and drift. `tests/vintage.py`: the
  seed through the built plugin; `tests/state_compat.py`: `--notes`.

### 0.5.0

- A filter envelope: Attack, Hold, Decay, Sustain and Release with analog (RC) curves, Env Amount
  −8 to +8 octaves on the cutoff, per sample and past the Cutoff knob's glide. In new instances Env
  Amount is 0.
- Semla takes notes (a CLAP note port): each starts the envelope on its very sample. Velocity scales
  Env Amount, Keytrack lets the cutoff follow the pitch, Legato keeps overlapping notes from
  starting it again. Put Semla after the instrument on an instrument track.
- Or the trigger Audio: hits in the sound over Threshold start it.
- An ENVELOPE panel, with the envelope's shape and where it is now. The Cutoff knob's blue ring and
  the RESPONSE curve follow the cutoff as it moves. The window is taller (860 × 560).
- Projects saved with 0.4 and before open with Env Amount 0 and Keytrack 0; a project from 0.4 sounds
  the same, bit for bit.
- `measure`: `--note` and the envelope's options, for the envelope over time. `tests/note_input.py`:
  notes through the built plugin.

### 0.4.0

- Mix (0–100 %, 100 % for new instances): the untouched input with the filtered sound, the dry
  signal delayed by exactly the oversampling's latency so the two are in phase. Output and the
  protection come after it.
- Noise (0–100 %, 0 % for new instances): white noise into the filter, after Drive, different left
  and right; 100 % is −20 dBFS. Follow (the default) scales it by the input's level, Free leaves
  it constant: with a high Resonance the filter sings by itself.
- The RESPONSE panel's curve has Mix in it. The window is a little wider (860 × 420).
- Projects saved with 0.3 and before open with Mix 100 %, Noise 0 % and Follow; a project from
  0.3 sounds the same, bit for bit.
- `measure`: `--mix`, `--noise`, `--noise-mode`.

### 0.3.0

- Mode, SEM style, instead of the four type buttons: a knob from low-pass (0) through notch
  (0.5) to high-pass (1), mixing the two outputs (`a·LP + b·HP`, full level in the middle),
  gliding per sample so it can be modulated fast; and a BP switch for the band-pass (Mode
  ignored), crossfading over 20 ms.
- Character is permanent and automatable: 1–3, logarithmic, 2 for new instances.
- A RESPONSE panel: the filter's low-level frequency response, drawn from the settings.
- Projects saved with 0.2 (and 0.1) open as they were: their type as Mode and BP (LP 0,
  Notch 0.5, HP 1, BP on), bit for bit the same sound; Character kept, held to 1–3. The old
  Type parameter is gone: its automation in a project doesn't carry over.
- `measure`: `--mode`, `--bp`; the theory column is the curve the window draws.
- The OTA model always runs at 2× at least (at 1× its solve isn't exact near the top of the
  range): 1× is for Clean only, dimmed in the window in OTA. A project in OTA at 1× opens at 2×.

### 0.2.0

- A second filter model, OTA: the saturation at the integrators' inputs, as in the original
  circuit, solved per sample (Newton–Raphson). New instances start in it; the 0.1 filter is the
  model Clean.
- Drive (0 to +24 dB into the filter, taken off again after it) and Output (−12 to +12 dB),
  both gliding; a soft limit on the output above +6 dBFS (never above +9 dBFS).
- Oversampling 1× / 2× / 4× around the filter (linear-phase half-band filters), its delay
  reported to the host: 0, 69 or 76 samples.
- Projects saved with 0.1 open as they were: Clean, Drive and Output 0 dB, 1×.
- Character (temporary, for listening): the OTA model's linear range, 0.25–4, default 1.
- `measure`: `--model`, `--drive`, `--output`, `--oversample`, `--level`, and the THD.

### 0.1.0

- The filter: a 12 dB/octave state-variable filter (low-pass, band-pass, high-pass, notch),
  ported from `@audio/filter-oberheim` 1.3.0, with Cutoff, Resonance and Type.
- The window: knobs and type buttons, an oscilloscope of the output over the input, the input's
  pitch and the RMS levels in and out.
- `cargo run --bin measure`: the filter's response as a table.
