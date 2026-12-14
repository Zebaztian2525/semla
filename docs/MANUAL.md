# Semla manual

1. [Installation](#1-installation)
2. [The window](#2-the-window)
3. [Parameters](#3-parameters)
4. [The filter](#4-the-filter)
5. [Help tips and language](#5-help-tips-and-language)
6. [Measuring](#6-measuring)
7. [Tips & troubleshooting](#7-tips--troubleshooting)
8. [Quick reference](#8-quick-reference)

---

## 1 Installation

Semla is built from source (Linux):

```
cargo xtask bundle semla --release
cp -r target/bundled/Semla.clap ~/.clap/
```

Then rescan plugins in Bitwig (or restart it) and add Semla to a track or after an instrument: it
is an audio effect, tagged as a filter.

---

## 2 The window

![Semla](images/overview.png)

- At the top: what kind of plugin it is (an audio effect), and at the right **?** (help tips) and
  **EN / SV** (the language).
- **FILTER**: the Cutoff and Resonance knobs, and the type: **LP** (low-pass), **BP**
  (band-pass), **HP** (high-pass), **Notch**.
- **SCOPE**: an oscilloscope. The output is the orange trace, the input (the dry signal) the grey
  one behind it. The trace starts where the output crosses zero going up, so a steady tone
  stands still; it shows three periods of the input's pitch (2–50 ms; 20 ms when the input has
  no pitch). Top right: the time across the scope, and the level at its top edge (±0.5 is half
  of full scale; it follows the loudest of the two traces).
- Under the scope: **Pitch in**, the input's fundamental (20 Hz–4 kHz; – for silence, noise or
  chords), and **RMS in** / **RMS out**, the levels, all measured over the last 0.17 s, ten times
  a second. Both scope and meters show the mean of the left and right channels.

The window can be resized from its bottom-right corner; everything grows with it.

**Knobs:** drag up or down (hold **Shift** for fine steps), scroll the mouse wheel, or
**double-click** to reset.

---

## 3 Parameters

The parameters are ordinary host parameters: automate and modulate them as any other.

| Parameter | Range | What it does |
|-----------|-------|--------------|
| **Cutoff** | 20 Hz–20 kHz (default 1 kHz) | The filter's frequency. A change glides there over 20 ms, evenly in pitch. Held at 0.49 × the sample rate. |
| **Resonance** | 0–1 (default 0) | How much the filter rings at the cutoff. The gain there is 1/(2R), with R = 1 − Resonance, held at R ≥ 0.02: from 0.5 (−6 dB, at 0) to 25 (+28 dB, at 1). |
| **Type** | LP, BP, HP, Notch | Which of the filter's outputs is heard. A change fades over 20 ms, so it doesn't click. |

---

## 4 The filter

A 12 dB/octave state-variable filter in the manner of the SEM synthesizer's: one filter, whose
four outputs are low-pass, band-pass, high-pass and notch (high-pass plus low-pass). It is a
zero-delay-feedback filter (Zavalishin's TPT design: two trapezoidal integrators), so it keeps
its shape up to the top of the range, and tanh softly saturates its two integrators, so a loud
signal or a high resonance is rounded off rather than clipped.

It is a port of the npm package `@audio/filter-oberheim` 1.3.0, and gives the same samples
(within 10⁻⁵; the test finds no difference at all in practice). Two differences, both on
purpose:

- The package allows Resonance 1, R = 0: an undamped filter, which goes on ringing by itself.
  Semla keeps R at 0.02 or more.
- The package's cutoff glides with the host's 20 ms parameter smoothing, a block at a time;
  Semla glides it itself, sample by sample.

At low levels (where tanh does nothing) the filter is exactly the analog filter through the
bilinear transform: low-pass, band-pass and high-pass all have the gain 1/(2R) at the cutoff, and
the slopes are 12 dB per octave. Louder, the saturation lowers the resonance peak.

Stereo: the left and right channels have a filter each, with the same settings.

---

## 5 Help tips and language

With **?** lit, resting the pointer on a control for a moment shows what it does and how it is
used. Click **?** to turn the tips off or on.

**EN / SV** switches between English and Swedish. Both settings are for every instance, and are
kept for the next time in the settings file:

- Linux: `~/.config/semla/config.json`
- Windows: `%APPDATA%\semla\config.json`
- macOS: `~/Library/Application Support/semla/config.json`

Parameter names stay in English, as the host shows them.

---

## 6 Measuring

Without a host: `cargo run --release --bin measure` prints the filter's response, measured (the
FFT of its impulse response) next to the theory:

```
cargo run --release --bin measure -- --type lp --fc 1000 --resonance 0.8
```

| Option | Values | Default |
|--------|--------|---------|
| `--type` | `lp`, `bp`, `hp`, `notch` | `lp` |
| `--fc` | Hz | 1000 |
| `--resonance` | 0–1 (the filter's own: 1 is undamped) | 0 |
| `--fs` | sample rate, Hz | 48000 |

---

## 7 Tips & troubleshooting

**The plugin doesn't show up in Bitwig.** Check that `Semla.clap` is in `~/.clap/` and rescan
plugins or restart Bitwig.

**The scope is still.** It shows what passes through the plugin: start playback (Bitwig stops
processing a device on a silent track after a while).

**The pitch shows –.** The input is silent, noise, or has no clear fundamental (a chord, say),
or it is outside 20 Hz–4 kHz.

---

## 8 Quick reference

| Where | Action | Effect |
|-------|--------|--------|
| Knob | Drag up / down | Change the value (Shift: finer) |
| Knob | Mouse wheel | One step |
| Knob | Double-click | Reset (Cutoff 1 kHz, Resonance 0) |
| LP / BP / HP / Notch | Click | The filter type |
| **?** | Click | Help tips on / off |
| **EN / SV** | Click | Language |
