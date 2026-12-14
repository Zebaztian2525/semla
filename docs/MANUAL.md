# Semla manual

1. [Installation](#1-installation)
2. [The window](#2-the-window)
3. [Parameters](#3-parameters)
4. [The filter: two models](#4-the-filter-two-models)
5. [Levels: Drive, Output and the protection](#5-levels-drive-output-and-the-protection)
6. [Oversampling and latency](#6-oversampling-and-latency)
7. [Measuring](#7-measuring)
8. [Help tips and language](#8-help-tips-and-language)
9. [Tips & troubleshooting](#9-tips--troubleshooting)
10. [Quick reference](#10-quick-reference)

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
- **FILTER**: the filter's knobs **Cutoff**, **Resonance** and **Mode**, with the **BP** switch
  under Mode; the level's knobs **Drive**, **Character** and **Output**; the **Model**: **Clean**
  or **OTA**; and the **Oversampling**: **1×**, **2×** or **4×**.
- **RESPONSE**: the filter's frequency response for small signals (20 Hz–20 kHz across, the
  lines at +20, 0 and −20 dB), drawn from Cutoff, Resonance, Mode, BP, the model and the
  oversampling, and redrawn as they change. It is the theory, which the tests check against the
  filter to within 0.1 dB, *at low levels*: it doesn't show the saturation. A loud signal, or
  Drive, bends the response (in OTA the resonance peak is held down): listen, or look at the
  scope.
- **SCOPE**: an oscilloscope. The output is the orange trace, the input (the dry signal) the grey
  one behind it, delayed as much as the oversampling delays the output, so the two line up. The
  trace starts where the output crosses zero going up, so a steady tone stands still; it shows
  three periods of the input's pitch (2–50 ms; 20 ms when the input has no pitch). Top right:
  the time across the scope, and the level at its top edge (±0.5 is half of full scale; it
  follows the loudest of the two traces).
- Under the scope: **Pitch in**, the input's fundamental (20 Hz–4 kHz; – for silence, noise or
  chords), and **RMS in** / **RMS out**, the levels, all measured over the last 0.17 s, ten times
  a second. Both scope and meters show the mean of the left and right channels.

The window can be resized from its bottom-right corner; everything grows with it.

**Knobs:** drag up or down (hold **Shift** for fine steps), scroll the mouse wheel, or
**double-click** to reset.

---

## 3 Parameters

The parameters are ordinary host parameters: automate and modulate them as any other (except
Oversampling, see below).

| Parameter | Range | What it does |
|-----------|-------|--------------|
| **Cutoff** | 20 Hz–20 kHz (default 1 kHz) | The filter's frequency. A change glides there over 20 ms, evenly in pitch. Held at 0.49 × the (oversampled) sample rate. |
| **Resonance** | 0–1 (default 0) | How much the filter rings at the cutoff. For small signals the gain there is 1/(2R), with R = 1 − Resonance: 0.5 (−6 dB) at 0. At 1: R = 0.02 in Clean (25, +28 dB), R = 0.005 in OTA (100, +40 dB, held down by the saturation at any real level). |
| **Mode** | 0–1 (default 0, LP) | Low-pass (0, shown LP), notch (0.5, Notch), high-pass (1, HP), and everything between: see [Mode and BP](#mode-and-bp). Glides per sample over 1 ms, so an LFO on it doesn't click. |
| **BP** | off / on (default off) | The band-pass; Mode is ignored while it is on. Switching crossfades over 20 ms. |
| **Model** | Clean, OTA (default OTA) | Which filter: see [The filter](#4-the-filter-two-models). A change hands the filter's state over and crossfades over 20 ms. |
| **Drive** | 0 to +24 dB (default 0) | Level into the filter, taken off again after it: more saturation, not more volume. Glides over 20 ms. |
| **Character** | 1–3 (default 2), logarithmic | How soon the OTA model saturates (its OTAs' linear range): lower saturates sooner and more and holds the resonance down sooner, higher is cleaner and more resonant. Only OTA; small signals are not affected. (2 chosen by listening: 1.5–2.6 sounded best.) |
| **Output** | −12 to +12 dB (default 0) | The output level. Glides over 20 ms. |
| **Oversampling** | 1×, 2×, 4× (default 2×) | How fast the filter runs. Not automatable: it changes the plugin's delay. |

Older projects open as they sounded, bit for bit:

- Their type becomes Mode and BP: LP Mode 0, Notch Mode 0.5, HP Mode 1, BP the switch on (Mode
  0). The old Type parameter itself is gone, so automation of it in an old project no longer
  plays.
- Semla 0.2's Character is kept; outside 1–3 (0.2 allowed 0.25–4) it is held to the nearest end,
  which changes the sound of those few.
- Semla 0.1's projects get Clean, Drive and Output 0 dB, 1× (new instances start in OTA at 2×,
  Character 2).

---

## 4 The filter: two models

Both are the same 12 dB/octave state-variable filter in the manner of the SEM synthesizer's:
one filter with three outputs, low-pass, band-pass and high-pass, mixed by Mode and BP (below). Both are zero-delay-feedback filters (Zavalishin's TPT design: two trapezoidal
integrators), so they keep their shape up to the top of the range. At low levels the two are
the same filter, exactly the analog one through the bilinear transform: low-pass, band-pass and
high-pass all have the gain 1/(2R) at the cutoff, and the slopes are 12 dB per octave (tested:
the two models within 10⁻⁹ dB of each other). They differ in where they saturate.

**OTA** puts the saturation where the original circuit has it: each integrator is an OTA, which
charges its capacitor with a current proportional to tanh of its input, and that input is
everything summed there, the resonance feedback included. The equation this makes has to be
solved anew at every sample (Newton–Raphson, at most 4 steps). What it sounds like:

- Far below the cutoff it is clean: the integrators follow the signal easily.
- Near and above the cutoff, and with Drive, it bends: the OTAs can only change so fast (they
  slew), which rounds and thickens the sound there.
- The resonance can go further than in Clean (R down to 0.005, just short of self-oscillation),
  and the saturation, not a limit on R, holds the peak down: at a low level it whistles, at a
  high level it is squeezed. Like the original, it doesn't self-oscillate: a ring dies out.

**Clean** is Semla 0.1's filter, a port of the npm package `@audio/filter-oberheim` 1.3.0, with
the same samples (within 10⁻⁵; in practice no difference at all). It saturates the integrators'
states after each step (tanh), which rounds off loud signals at any frequency: at −6 dBFS it
already distorts noticeably (some %), where OTA below the cutoff doesn't. Two differences from
the package, both on purpose: the package allows Resonance 1, R = 0, an undamped filter that goes
on ringing by itself (Semla keeps R ≥ 0.02); and the package's cutoff glides a block at a time
with the host's smoothing, Semla's sample by sample.

Stereo: the left and right channels have a filter each, with the same settings.

### Mode and BP

As on the SEM, the **Mode** knob mixes the low-pass and the high-pass outputs: the output is
`a·LP + b·HP` with

- a = min(1, 2·(1 − Mode)), b = min(1, 2·Mode).

So at 0 it is exactly the low-pass, at 1 exactly the high-pass, and at 0.5 exactly the notch
(LP + HP) at full level; on the way, one output is at full level while the other comes in (from
0 to 0.5 the high-pass, from 0.5 to 1 the low-pass going). Between, the notch's dip widens into
a shelf, and the slope on one side flattens.

The original's Mode is a crossfade pot, which has a level drop of about −6 dB in the middle (the
notch is LP and HP at half level each). **Semla deliberately doesn't**: its notch is at full
level, as 0.2's Notch was, so the level stays even across the knob.

**BP** switches to the band-pass output, as the original's switch does: while it is on, Mode
does nothing. The switch crossfades over 20 ms, so it doesn't click.

Mode glides to a new value over 1 ms, per sample: it can be swept or modulated fast (an LFO in
Bitwig) without clicks.

---

## 5 Levels: Drive, Output and the protection

The signal goes: input → **Drive** → filter → (Drive taken off again) → **Output** →
protection → output.

- **Drive** raises the level the filter sees, so it saturates more, then lowers it by the same
  amount: at low levels Drive changes nothing at all (tested within 0.01 dB), louder it changes
  the character. A 220 Hz sine at −6 dBFS through OTA, low-pass at 1 kHz, resonance 0.5: 0.03 %
  distortion at Drive 0 dB, 0.6 % at +12 dB, 10 % at +24 dB.
- **Output** sets the level after that.
- **The protection** is a soft limit at the very end: everything up to **+6 dBFS** passes
  untouched; above, the peaks are rounded off (a tanh curve, as steep as the signal at +6 dBFS,
  so there is no corner) toward **+9 dBFS**, which nothing can exceed. It is there so that a high
  resonance, a lot of Output or a loud input can't send dangerous levels to the speakers. In
  normal use it does nothing; if it acts, turn Output down.

---

## 6 Oversampling and latency

Saturation makes harmonics, and those above half the sample rate fold back (alias) as tones
that don't belong to the sound. **2×** and **4×** run the filter at twice or four times the
sample rate, with linear-phase half-band filters up and down (flat to 20 kHz, 100 dB down from
24.1 kHz at 44.1 kHz), so far less folds back. Measured, a 5 kHz sine at −6 dBFS at 44.1 kHz,
Drive +24 dB, OTA high-pass at 2 kHz: everything that isn't a harmonic is 23 dB below the
fundamental at 1×, 55 dB at 2×, 74 dB at 4×.

The filters up and down delay the sound by a fixed number of samples, which Semla reports to
the host (Bitwig compensates it): **1×: 0, 2×: 69, 4×: 76 samples** (at 48 kHz 1.4 and 1.6 ms).
The CPU cost roughly doubles with each step. 2× is the default; 1× keeps 0.1's sound and no
delay. At 1× the OTA model is less exact near the top of the range with a hot signal (its
4 steps don't always solve the equation fully above ~10 kHz): use 2× there.

---

## 7 Measuring

Without a host: `cargo run --release --bin measure` prints the filter's response and its
distortion:

```
cargo run --release --bin measure -- --model ota --fc 1000 --resonance 0.8 --drive 12
```

| Option | Values | Default |
|--------|--------|---------|
| `--mode` | 0–1 | 0 |
| `--bp` | `on`, `off` | `off` |
| `--type` | `lp`, `bp`, `hp`, `notch`: short for a Mode and BP (0, BP on, 1, 0.5) | |
| `--fc` | Hz | 1000 |
| `--resonance` | 0–1 (the knob's) | 0 |
| `--model` | `clean`, `ota` | `ota` |
| `--drive` | 0–24 dB | 0 |
| `--output` | −12–12 dB | 0 |
| `--character` | 1–3 | 2 |
| `--oversample` | `1`, `2`, `4` | `2` |
| `--level` | dBFS of the test sines | −12 |
| `--fs` | sample rate, Hz | 48000 |

The table: the small-signal response (the filter alone, at the rate it runs at, measured by FFT
of its impulse response), next to the theory (what the RESPONSE panel draws), and the response at `--level` through everything (Drive, oversampling, Output, the
protection), a sine per frequency. Under it the THD of a 220 Hz sine at `--level`, at Drive 0,
6, 12 and 24 dB.

---

## 8 Help tips and language

With **?** lit, resting the pointer on a control for a moment shows what it does and how it is
used. Click **?** to turn the tips off or on.

**EN / SV** switches between English and Swedish. Both settings are for every instance, and are
kept for the next time in the settings file:

- Linux: `~/.config/semla/config.json`
- Windows: `%APPDATA%\semla\config.json`
- macOS: `~/Library/Application Support/semla/config.json`

Parameter names stay in English, as the host shows them (the model Clean is "Ren" in the
Swedish window).

---

## 9 Tips & troubleshooting

**The plugin doesn't show up in Bitwig.** Check that `Semla.clap` is in `~/.clap/` and rescan
plugins or restart Bitwig.

**The scope is still.** It shows what passes through the plugin: start playback (Bitwig stops
processing a device on a silent track after a while).

**The pitch shows –.** The input is silent, noise, or has no clear fundamental (a chord, say),
or it is outside 20 Hz–4 kHz.

**The resonance disappears when I turn Drive up (OTA).** That is the OTA model: at high levels
the saturation holds the peak down. Less Drive (or a quieter input) lets it ring.

**A click when changing Oversampling.** The filter starts again at the new rate, and the delay
changes; set it before playing.

---

## 10 Quick reference

| Where | Action | Effect |
|-------|--------|--------|
| Knob | Drag up / down | Change the value (Shift: finer) |
| Knob | Mouse wheel | One step |
| Knob | Double-click | Reset (Cutoff 1 kHz, Resonance 0, Mode LP, Drive 0 dB, Character 2, Output 0 dB) |
| BP | Click | Band-pass on / off |
| Clean / OTA | Click | The model |
| 1× / 2× / 4× | Click | The oversampling (and the delay) |
| **?** | Click | Help tips on / off |
| **EN / SV** | Click | Language |
