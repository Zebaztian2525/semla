# Semla manual

1. [Installation](#1-installation)
2. [The window](#2-the-window)
3. [Getting started: listen to this](#3-getting-started-listen-to-this)
4. [Parameters](#4-parameters)
5. [The filter: two models](#5-the-filter-two-models)
6. [Levels: Drive, Output and the protection](#6-levels-drive-output-and-the-protection)
7. [Oversampling and latency](#7-oversampling-and-latency)
8. [How Semla works](#8-how-semla-works)
9. [Measuring](#9-measuring)
10. [Help tips and language](#10-help-tips-and-language)
11. [Tips & troubleshooting](#11-tips--troubleshooting)
12. [Quick reference](#12-quick-reference)

Appendix: [Technical reference (for DSP developers)](#appendix-technical-reference-for-dsp-developers)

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
  under Mode, and **Noise** with **Follow / Free** under it; the level's knobs **Drive**,
  **Character**, **Mix** and **Output**; the **Model**: **Clean**
  or **OTA**; and the **Oversampling**: **1×**, **2×** or **4×** (1× only for Clean: in OTA it
  is dimmed, and 2× is lit, which OTA runs at).
- **RESPONSE**: the filter's frequency response for small signals (20 Hz–20 kHz across, the
  lines at +20, 0 and −20 dB), drawn from Cutoff, Resonance, Mode, BP, Mix, the model
  and the oversampling, and redrawn as they change (Noise is not in it). It is the theory, which the tests check against the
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

## 3 Getting started: listen to this

A few minutes that show what Semla does. Put it on a track with something rich in harmonics (a
sawtooth pad, a drum loop) and start playback.

> **Start with the volume low** when you turn Resonance up: at a low level the OTA model's peak
> can be up to +40 dB, which the protection still lets through up to +9 dBFS (and Clean's up to
> +28 dB).

1. **Turn Mode slowly from left to right:** low-pass, then notch in the middle, then high-pass.
   The volume stays even the whole way (no dip in the middle, unlike the original).
2. **Put an LFO from Bitwig on Mode,** slow at first, then faster. It sweeps without crackle:
   the classic SEM sweep.
3. **Switch BP on, then off:** the band-pass comes in and goes out without a click.
4. **Watch the RESPONSE panel** above the scope while you turn Cutoff, Resonance and Mode: it
   shows how the curve changes shape.
5. **Noise on Free + high Resonance = the filter whistles and sings by itself.** Turn Noise up
   to about 50 %, choose Free and take Resonance near 1: with nothing playing, Cutoff now plays
   the tone. (Volume low first.)
6. **Turn Mix down** from 100 %: the untouched sound comes in under the filtered one, in phase
   with it. Good for keeping the body of a drum loop under a hard high-pass.

**Drive and Character:** use the OTA model (the default) and turn Drive up together with
Resonance: the filter thickens and the resonance peak is held down by the saturation instead of
just getting louder. Start with Character between 1.5 and 2.6 (the default 2 is in that range):
lower saturates sooner, higher is cleaner and rings more.

---

## 4 Parameters

The parameters are ordinary host parameters: automate and modulate them as any other (except
Oversampling, see below).

| Parameter | Range | What it does |
|-----------|-------|--------------|
| **Cutoff** | 20 Hz–20 kHz (default 1 kHz) | The filter's frequency. A change glides there over 20 ms, evenly in pitch. Held at 0.49 × the (oversampled) sample rate. |
| **Resonance** | 0–1 (default 0) | How much the filter rings at the cutoff. For small signals the gain there is 1/(2R), with R = 1 − Resonance: 0.5 (−6 dB) at 0. At 1: R = 0.02 in Clean (25, +28 dB), R = 0.005 in OTA (100, +40 dB, held down by the saturation at any real level). |
| **Mode** | 0–1 (default 0, LP) | Low-pass (0, shown LP), notch (0.5, Notch), high-pass (1, HP), and everything between: see [Mode and BP](#mode-and-bp). Glides per sample over 1 ms, so an LFO on it doesn't click. |
| **BP** | off / on (default off) | The band-pass; Mode is ignored while it is on. Switching crossfades over 20 ms. |
| **Model** | Clean, OTA (default OTA) | Which filter: see [The filter](#5-the-filter-two-models). A change hands the filter's state over and crossfades over 20 ms. |
| **Drive** | 0 to +24 dB (default 0) | Level into the filter, taken off again after it: more saturation, not more volume. Glides over 20 ms. |
| **Character** | 1–3 (default 2), logarithmic | How soon the OTA model saturates (its OTAs' linear range): lower saturates sooner and more and holds the resonance down sooner, higher is cleaner and more resonant. Only OTA; small signals are not affected. (2 chosen by listening: 1.5–2.6 sounded best.) |
| **Mix** | 0–100 % (default 100 %) | Dry to wet: 0 % is the untouched input, 100 % the filter alone, linear between. The dry signal is delayed as much as the oversampling delays the wet one, so they are in phase. Glides over 20 ms. |
| **Noise** | 0–100 % (default 0 %) | White noise into the filter, after Drive: see [Noise](#noise). Glides over 20 ms. |
| **Noise Mode** | Follow, Free (default Follow) | Whether the noise follows the input's level or is constant: see [Noise](#noise). A change glides over 20 ms. |
| **Output** | −12 to +12 dB (default 0) | The output level, dry and wet. Glides over 20 ms. |
| **Oversampling** | 1×, 2×, 4× (default 2×) | How fast the filter runs. 1× is for Clean only: OTA runs at 2× at least (see [Oversampling](#7-oversampling-and-latency)). Not automatable: it changes the plugin's delay. |

Older projects open as they sounded, bit for bit:

- Their type becomes Mode and BP: LP Mode 0, Notch Mode 0.5, HP Mode 1, BP the switch on (Mode
  0). The old Type parameter itself is gone, so automation of it in an old project no longer
  plays.
- Semla 0.2's Character is kept; outside 1–3 (0.2 allowed 0.25–4) it is held to the nearest end,
  which changes the sound of those few.
- Semla 0.1's projects get Clean, Drive and Output 0 dB, 1× (new instances start in OTA at 2×,
  Character 2).
- A project saved by an earlier 0.3 build in OTA at 1× opens at 2×, which OTA always runs at
  now; it sounds a little different (exact near the top of the range, and 69 samples later).
- Every project from before 0.4 gets Mix 100 %, Noise 0 % and Follow, which is exactly what it
  did.

### Noise

White noise, different left and right, is added at the filter's input, after Drive. It is
filtered with the sound and is only in the wet signal: at Mix 0 % there is none.

The knob is fine at the bottom and reaches its full level at the top. The level is the noise's
RMS at the filter's input, 0.1 × (knob)³:

| Noise | 0 % | 10 % | 25 % | 50 % | 75 % | 100 % |
|-------|-----|------|------|------|------|-------|
| RMS at the filter's input | none | −80 dBFS | −56.1 dBFS | −38.1 dBFS | −27.5 dBFS | −20 dBFS |

What comes out depends on the filter: a low cutoff lets little of it through, a high resonance
raises it at the cutoff. And since the noise comes after Drive, which is taken off again after the
filter, **more Drive makes the noise quieter** in the output (by as many dB) while the signal
keeps its level.

- **Follow** scales the noise by the input's level (its peaks: up in 1 ms, down in 100 ms, at
  most 0 dBFS; measured before Drive, each channel by itself). It breathes with the sound and is
  silent when the input is. At an input peaking at −12 dBFS it is 12 dB below the table.
- **Free** is the table's level all the time, in silence too. With a high Resonance the filter
  whistles by itself. Semla then asks the host to keep processing it on a silent track.

---

## 5 The filter: two models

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

## 6 Levels: Drive, Output and the protection

The signal goes: input → **Drive** → (+ noise) → filter → (Drive taken off again) → **Mix** with
the dry input → **Output** → protection → output.

- **Drive** raises the level the filter sees, so it saturates more, then lowers it by the same
  amount: at low levels Drive changes nothing at all (tested within 0.01 dB), louder it changes
  the character. A 220 Hz sine at −6 dBFS through OTA (Character 2, 2×), low-pass at 1 kHz,
  resonance 0.5: 0.008 % distortion at Drive 0 dB, 0.13 % at +12 dB, 3.3 % at +24 dB.
- **Mix** adds the input as it was before Drive.
- **Output** sets the level after that, of dry and wet together.
- **The protection** is a soft limit at the very end: everything up to **+6 dBFS** passes
  untouched; above, the peaks are rounded off (a tanh curve, as steep as the signal at +6 dBFS,
  so there is no corner) toward **+9 dBFS**, which nothing can exceed. It is there so that a high
  resonance, a lot of Output or a loud input can't send dangerous levels to the speakers. In
  normal use it does nothing; if it acts, turn Output down.

---

## 7 Oversampling and latency

Saturation makes harmonics, and those above half the sample rate fold back (alias) as tones
that don't belong to the sound. **2×** and **4×** run the filter at twice or four times the
sample rate, with linear-phase half-band filters up and down (flat to 20 kHz, 100 dB down from
24.1 kHz at 44.1 kHz), so far less folds back. Measured, a 5 kHz sine at −6 dBFS at 44.1 kHz,
Drive +24 dB, high-pass at 2 kHz, resonance 0.5: everything that isn't a harmonic is 70 dB below
the fundamental at 2× and 116 dB at 4× in OTA (Character 2); 43 dB at 1×, 99 dB at 2× and 150 dB
at 4× in Clean.

The filters up and down delay the sound by a fixed number of samples, which Semla reports to
the host (Bitwig compensates it): **1×: 0, 2×: 69, 4×: 76 samples** (at 48 kHz 1.4 and 1.6 ms).
The CPU cost roughly doubles with each step. 2× is the default. The dry signal in Mix gets the
same delay, whatever is chosen, so dry and wet never comb against each other.

**1× is for Clean only.** It keeps 0.1's sound and has no delay. The OTA model always runs at
2× at least: at 1× it isn't exact near the top of the range with a hot signal (its 4 steps don't
always solve its equation fully above ~10 kHz). With OTA chosen, the 1× button is dimmed and 2×
is lit; a project or the host can still set 1×, and OTA then runs at 2× (with 2×'s delay), while
Clean runs at 1×. So at 1× **a change of model changes the delay** (0 ↔ 69 samples): the filter
starts again at the new rate instead of crossfading. Set the model before playing there.

---

## 8 How Semla works

What happens to the sound inside Semla, drawn as blocks, for someone who knows circuits better
than code. The numbers are in the chapters above; this is how the parts fit together.

### The signal path

![Semla's signal flow: In, Drive, noise added, oversampling up, the filter core, Mode and BP, oversampling down, Drive taken off, Mix with the delayed dry signal, Output, protection, Out](images/signalflode.svg)

1. **Drive** multiplies the input by 0 to +24 dB (gliding over 20 ms).
2. **Noise** is added there: a generator per channel, scaled by the input's envelope (Follow) or
   constant (Free). At 0 % nothing is added.
3. **Oversampling up** (at 2× and 4×) puts new samples between the old ones with a linear-phase
   low-pass (a half-band FIR filter: 139 taps from 1× to 2×, then 29 more from 2× to 4×). At 1×
   (Clean only; OTA runs at 2× at least) it is a straight wire.
4. **The filter core** (below), Clean or OTA, runs at that higher rate and gives three outputs
   at once: high-pass, band-pass and low-pass.
5. **Mode and BP** mix those three into one, still at the high rate (below).
6. **Oversampling down** low-passes again and keeps every second (or fourth) sample. The two
   filters delay the sound by **0, 69 or 76 samples** (1×, 2×, 4×) at the host's sample rate,
   the same at every frequency; Semla tells the host, which compensates.
7. **÷ Drive:** what Drive added is taken off, so Drive changes how hard the filter is driven,
   not how loud the result is. This is the wet signal.
8. **Mix** adds the dry signal: the input from before Drive, through a delay line of the same 0,
   69 or 76 samples, so that the two are in phase. The sum is (1 − Mix)·dry + Mix·wet.
9. **Output** sets the level of the sum.
10. **The protection** passes everything up to **+6 dBFS** untouched and bends what is above
   along a tanh curve (starting with the same slope, so there is no corner) toward **+9 dBFS**,
   which it never reaches.

Left and right each have their own filter and their own noise, with the same settings.

### The filter core

![The filter core: a summing point makes HP, OTA 1 charges C1 (BP), OTA 2 charges C2 (LP), with 2R·BP and LP fed back](images/filterkarna.svg)

The core is the SEM's state-variable filter: two integrators in a loop.

- **The summing point** makes the high-pass: HP = in − 2R·BP − LP. Both outputs further on are
  fed back and subtracted here.
- **OTA 1 and C1:** an OTA (operational transconductance amplifier) turns a voltage into a
  current; that current charges the capacitor C1. A capacitor charged by a current is an
  integrator, and its voltage is the band-pass output, BP.
- **OTA 2 and C2** do the same with BP as input: the voltage on C2 is the low-pass, LP.
- **Cutoff** sets both OTAs' gain (in the circuit, their bias current) together: how fast the
  capacitors charge, and so the frequency the filter is tuned to.
- **Resonance** sets the damping R = 1 − Resonance, the amount of BP fed back (2R·BP). Less
  damping, a sharper peak: at the cutoff the gain is 1/(2R). R never reaches 0, where the
  filter would ring by itself: it stops at 0.02 in Clean and 0.005 in OTA.

Each integrator falls 6 dB per octave, so two in a row give the 12 dB per octave slopes. The
notch is HP + LP.

In the code each integrator is a *trapezoidal* one: what it adds per sample is the average of
the input now and a sample ago, the same as the area under the current in the capacitor. The
cutoff becomes the gain g = tan(π · cutoff / sample rate), held at a cutoff of 0.49 × the
rate the filter runs at. And the loop is solved for the current sample, instead of feeding back the previous
sample's outputs ("zero-delay feedback"), so the filter stays in tune right up to the top of the
range.

### Clean and OTA: where the saturation sits

![Clean saturates the integrators' stored states; OTA saturates the current into each capacitor](images/ren-mot-ota.svg)

For small signals the two models are the same linear filter (within 10⁻⁹ dB of each other).
Where they differ is where the tanh curve, the soft limit, sits.

- **Clean** computes the linear step, then squashes each integrator's stored value with tanh
  (toward ±1, full scale). It is cheap and the linear part stays exact, but the limit acts on
  the capacitor voltages, a sample late, and evenly at every frequency: a loud signal is rounded
  off wherever it is.
- **OTA** puts the limit where an OTA has it: on the current into each capacitor. An OTA can only
  deliver so much current, so the current is H·tanh(v/H) of its input voltage v, where H is
  **Character** (1–3, default 2). The input v of OTA 1 is everything summed there, the
  resonance feedback included, so the limit acts inside the loop.

  Because the loop has no delay, this gives an equation in BP that has to be solved anew every
  sample:

  ```
  BP = g·H·tanh(HP / H) + s₁
  HP = in − 2R·BP − LP,   LP = g·H·tanh(BP / H) + s₂
  ```

  (s₁ and s₂ are what the integrators hold from the previous sample.) Semla solves it with
  Newton–Raphson, at most 4 steps a sample, starting from the previous sample's answer and kept
  inside the range the answer must lie in (a bisection instead when a step would leave it).

What that sounds like:

- **Slew:** with the current limited, the capacitor voltages can only change so fast (by at most
  2·g·H a sample). Low notes pass cleanly; near and above the cutoff, and with Drive, the sound
  is rounded and thickened.
- **The resonance is held down by level:** at a low level the peak whistles, at a high level the
  current limit squeezes it. With R above 0 a ring always dies out: like the original, it doesn't
  self-oscillate.
- **Character** is H, the OTAs' linear range. At H = 1, a 0 dBFS signal (Drive 0 dB) is where
  they start to bend; at the default 2, about 6 dB later. Lower saturates sooner and holds the
  resonance down sooner; higher is cleaner and more resonant. Small signals are not affected.
- At 1×, near the top of the range with a hot signal, 4 steps don't always solve the equation
  fully (above about 10 kHz): that is why OTA always runs at 2× at least.

### The mixer: Mode and BP

The core always gives all three outputs; after it a mixer picks what you hear:

- **Mode** mixes low-pass and high-pass, a·LP + b·HP with a = min(1, 2·(1 − Mode)) and
  b = min(1, 2·Mode): 0 is the low-pass, 1 the high-pass, 0.5 the notch (both at full level).
  It glides per sample over 1 ms, so an LFO on it doesn't click.
- **BP** switches to the band-pass, with a 20 ms crossfade; Mode is ignored while it is on.

The original's Mode pot is a crossfade with about −6 dB in the middle; **Semla deliberately
doesn't have that drop**: the notch is at full level and the level stays even across the knob.
More in [Mode and BP](#mode-and-bp).

For the full technical details, see the
[Appendix: Technical reference](#appendix-technical-reference-for-dsp-developers).

---

## 9 Measuring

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
| `--mix` | 0–100 % | 100 |
| `--noise` | 0–100 % | 0 |
| `--noise-mode` | `follow`, `free` | `follow` |
| `--oversample` | `1`, `2`, `4` (OTA: `1` runs at 2×) | `2` |
| `--level` | dBFS of the test sines | −12 |
| `--fs` | sample rate, Hz | 48000 |

The table: the small-signal response (the filter and Mix, at the rate it runs at, measured by FFT
of its impulse response), next to the theory (what the RESPONSE panel draws), and the response at `--level` through everything (Drive, oversampling, Output, the
protection), a sine per frequency. Under it the THD of a 220 Hz sine at `--level`, at Drive 0,
6, 12 and 24 dB. With `--noise` there is also the noise's level at the filter's input, at the
output with no input, and at the output beside the sine (the response at `--level` and the THD
then have the noise in them).

---

## 10 Help tips and language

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

## 11 Tips & troubleshooting

**The plugin doesn't show up in Bitwig.** Check that `Semla.clap` is in `~/.clap/` and rescan
plugins or restart Bitwig.

**The scope is still.** It shows what passes through the plugin: start playback (Bitwig stops
processing a device on a silent track after a while).

**The pitch shows –.** The input is silent, noise, or has no clear fundamental (a chord, say),
or it is outside 20 Hz–4 kHz.

**Noise doesn't sound.** In Follow it is silent when the input is: choose Free. With a low Cutoff
or a lot of Drive little of it is left; at Mix 0 % none.

**The resonance disappears when I turn Drive up (OTA).** That is the OTA model: at high levels
the saturation holds the peak down. Less Drive (or a quieter input) lets it ring.

**A click when changing Oversampling.** The filter starts again at the new rate, and the delay
changes; set it before playing. The same at 1× when switching between Clean and OTA (OTA runs at
2×).

---

## 12 Quick reference

| Where | Action | Effect |
|-------|--------|--------|
| Knob | Drag up / down | Change the value (Shift: finer) |
| Knob | Mouse wheel | One step |
| Knob | Double-click | Reset (Cutoff 1 kHz, Resonance 0, Mode LP, Noise 0 %, Drive 0 dB, Character 2, Mix 100 %, Output 0 dB) |
| BP | Click | Band-pass on / off |
| Follow / Free | Click | The noise follows the input, or is constant |
| Clean / OTA | Click | The model |
| 1× / 2× / 4× | Click | The oversampling (and the delay); 1× only in Clean |
| **?** | Click | Help tips on / off |
| **EN / SV** | Click | Language |

---

## Appendix: Technical reference (for DSP developers)

Everything here is taken from the source (`src/filter.rs`, `src/ota.rs`, `src/engine.rs`,
`src/noise.rs`, `src/oversampling.rs`, `src/lib.rs`, `src/state.rs`) and the test suite. Notation: *fs* is the
rate the filter runs at (the host's rate × 1, 2 or 4), *x* the filter's input sample, *s₁*, *s₂*
the band-pass and low-pass integrator states.

### A.1 Topology

Both models are Zavalishin's TPT (topology-preserving transform) state-variable filter with
zero-delay feedback: two trapezoidal integrators, the loop solved for the current sample.

- **Prewarping:** g = tan(π · fc / fs), with fc held at 0.49 · fs (`MAX_CUTOFF_RATIO`), so the
  analog prototype's cutoff lands exactly at fc.
- **Damping:** R = 1 − resonance, resonance the knob's 0–1. Floors: R ≥ 0.02 in Clean
  (`CLEAN_MIN_DAMPING`, the `f32` 0.02 as 0.1.0 had it; small-signal peak 25, +28 dB) and
  R ≥ 0.005 in OTA (`ota::MIN_DAMPING`; peak 100, +40 dB).
- **Outputs**, from one evaluation per sample: HP = x − 2R·BP − LP (the summing node), BP the
  first integrator's output, LP the second's. The notch is HP + LP (equal to x − 2R·BP in the
  linear filter). Every model exposes all three (`taps(x) → [hp, bp, lp]`); the engine mixes
  them (A.6).
- Small-signal response: the analog SVF, H_LP = 1/(s² + 2Rs + 1) etc. (s normalised to ωc),
  through the bilinear transform at fs. This is what the RESPONSE panel draws
  (`response::Curve`).

### A.2 Clean

A port of `@audio/filter-oberheim` 1.3.0 (`oberheimBlock`). Per sample:

```
hp  = (x − 2R·s₁ − g·s₁ − s₂) / (1 + 2R·g + g²)
bp  = g·hp + s₁;    s₁ ← g·hp + bp
lp  = g·bp + s₂;    s₂ ← g·bp + lp
s₁ ← tanh(s₁);      s₂ ← tanh(s₂)
```

The linear part is the exact TPT solve; **tanh is applied to the stored states after the
step**, explicitly, so |s₁|, |s₂| ≤ 1 always.

Differences from Zavalishin (as in the package): his nonlinear SVFs put the saturators inside
the loop and solve them implicitly; here they act on the states, one sample late (cheaper, the
linear part stays zero-delay). The package's resonance 1 is R = 0, undamped (Zavalishin's limit
of stability).

Differences from the package (deliberate, documented in `filter.rs`):

- R ≥ 0.02: the package allows R = 0, which keeps ringing on its own (still audible at
  9.6·10⁻⁴ after 40 s of silence in the test).
- Cutoff smoothing per sample (A.6), where the package takes one value per block from the host's
  ramp.
- Denormal flush (A.7).

### A.3 OTA

Continuous time, each integrator an OTA charging a capacitor with a current H·tanh(v/H) of its
input voltage v:

```
hp  = x − 2R·bp − lp
bp' = ωc · H·tanh(hp / H)
lp' = ωc · H·tanh(bp / H)
```

**Discretization:** trapezoidal integrators, y = g·v + s, s ← 2y − s. With
lp = g·H·tanh(bp/H) + s₂ substituted, one implicit equation per sample in bp:

```
F(bp)  = bp − g·H·tanh( (x − 2R·bp − g·H·tanh(bp/H) − s₂) / H ) − s₁ = 0
F'(bp) = 1 + g·sech²(hp/H)·(2R + g·sech²(bp/H))  ≥ 1
```

F is strictly increasing, so the root is unique; since |H·tanh| < H it lies in
[s₁ − g·H, s₁ + g·H].

**Solver** (`OtaSvf::taps`):

- *First guess:* each tanh replaced by its tangent at the previous sample's operating point
  (H·tanh(v/H) ≈ a + k·v, at the last hp and bp), giving a linear equation solved exactly:
  bp₀ = (g·a_h + g·k_h·(x − g·a_b − s₂) + s₁) / (1 + g·k_h·(2R + g·k_b)). For small signals it
  is the answer.
- *Newton–Raphson,* at most **4** steps (`MAX_ITERATIONS`), inside the bracket
  [s₁ − g·H − m, s₁ + g·H + m], m = 10⁻⁹·(g·H + |s₁|). Each step narrows the bracket by the sign
  of F; a Newton step that would leave it is replaced by **bisection**.
- *Stop:* F = 0 exactly, or a step smaller than 10⁻¹² · (1 + |bp|) (`TOLERANCE`).
- Then lp = g·H·tanh(bp/H) + s₂, hp = x − 2R·bp − lp, s₁ ← 2·bp − s₁, s₂ ← 2·lp − s₂.

Consequences: each state changes by at most 2·g·H per sample (slew limiting); for small signals
the model is exactly the linear TPT filter, identical to Clean's.

**Convergence, measured** (`newton_solves_each_sample_within_4_steps`: R = 0.005, a sweep at
amplitude 16, +24 dBFS, with the cutoff jumping every 256 samples): at 88.2 and 176.4 kHz with
cutoffs up to 20 kHz, and at 44.1 kHz up to 10 kHz, no sample needs 4 steps and |F| ≤ 2.8·10⁻¹⁴
(required < 10⁻⁹). **Known limitation:** at 1× (44.1 kHz) with cutoffs up to 20 kHz
(g = tan(π·20/44.1) ≈ 6.8), 170 of 44 100 samples used all 4 steps and the largest
residual was |F| ≈ 13: the result stays inside the bracket, finite and bounded, but not
converged. This is why the plugin never runs the OTA model at 1× (A.5).

**Character / HEADROOM:** H is the OTAs' linear range. The plugin's Character is H, 1–3,
default 2 (`DEFAULT_CHARACTER`); `ota::HEADROOM` = 1.0 is the filter's own default, which its
unit tests use. Scaling H by k is the same as scaling the input by 1/k and the output by k, so
+6 dB of H is −6 dB of Drive for the saturation. Small signals are unaffected. The parameter is
`FloatRange::Skewed` 1–3 with factor 0.725, fitted to a logarithmic scale (within 3 % of the
knob's travel; nih-plug has no logarithmic range). Clean ignores it.

### A.4 Drive, noise, Mix, Output, protection

Per frame at the host's rate (`Engine::process`):

```
u   = x · D                                  D = 10^(drive_dB/20),  drive 0…+24 dB
v   = down( filter( up(u + n) ) )            n: the noise (below), nothing added when its gain is 0
w   = v · (O / D)                            O = 10^(output_dB/20), output −12…+12 dB
d   = x[t − latency] · O                     the dry signal: the input before D, latency 0, 69 or 76
y   = protect( (1 − m)·d + m·w )             m = Mix, 0…1
```

At m = 1 `y = protect(w)` and at m = 0 `y = protect(d)`, as branches of their own: the first gives
0.3's samples bit for bit (O is in both terms, not after the sum, for that), the second the delayed
input bit for bit (at Output 0 dB, under the protection's knee).

**The dry delay** (`Dry`) is a ring buffer per channel inside `Engine`, 128 samples, for the longest
latency (76). It is written at every sample whatever the latency is, and read `Engine::latency()`
samples back, so a new oversampling or model has the right delay at its first sample. The two
half-band filters are linear-phase, so the wet path's delay is the same at every frequency and
what is left between dry and wet is the filter's own phase: the sum's response is (1 − m) + m·H.

**The noise** (`src/noise.rs`), per channel c at the host's rate, before the oversampling, so its
level and spectrum don't depend on the factor:

```
n_c = G · (E_c + f·(1 − E_c)) · w_c          G = 0.1·p³ (p = the knob, 0…1), f = 0 Follow, 1 Free
```

- G is the noise's RMS in Free: −20 + 60·log₁₀(p) dBFS, and exactly 0 at p = 0.
- w: xorshift64* with a fixed seed per channel, the upper 53 bits, even in ±√3 (RMS 1). The same
  noise again after a reset. No allocation.
- E, the envelope follower: one pole on min(|x|, 1), x before Drive, with a time constant of
  **1 ms** when |x| is above E (`ATTACK_SECONDS`) and **100 ms** below (`RELEASE_SECONDS`); under
  10⁻¹² it becomes 0. It falls 8.7 dB per 100 ms: from full scale under −120 dB after 1.4 s.
- The noise is inside the D … 1/D pair, so at the output it is D times weaker.
- In Free, `process` returns `KeepAlive`, or the host would stop processing in silence.

`protect`, with K = 10^(6/20) = 1.99526 (+6 dBFS) and C = 10^(9/20) = 2.81838 (+9 dBFS):

```
protect(y) = y                                            |y| ≤ K
           = sign(y) · (K + (C − K)·tanh((|y| − K)/(C − K)))   |y| > K
```

Slope 1 at the knee (no corner), strictly below C for any input.

### A.5 Oversampling

Linear-phase half-band FIR filters, Kaiser-windowed sinc cut at a quarter of the higher rate,
normalised to DC gain 1; every other tap exactly zero, centre tap 0.5. Polyphase up (×2 gain)
and down.

| Stage | Taps | Kaiser β | Passband (tested) | Stopband (tested) |
|-------|------|----------|-------------------|-------------------|
| 1: 1× ↔ 2× | 139 | 10.0 | ≤ 0.01 dB to 20 kHz at 44.1 kHz (measured 0.0001 dB) | ≥ 99 dB from 24.1 kHz (measured 100.6 dB) |
| 2: 2× ↔ 4× | 29 | 9.3 | ≤ 0.01 dB to 20 kHz (measured 0.0003 dB) | ≥ 90 dB from 68.2 kHz at 176.4 kHz (measured 92.5 dB) |

2× is stage 1 up and down; 4× is stage 1, then stage 2, and back. **Latency** (host-rate
samples, `Factor::latency`), with M₁ = (139 − 1)/2 = 69 and M₂ = (29 − 1)/2 = 14:

| Factor | Latency |
|--------|---------|
| 1× (Clean only) | 0 |
| 2× | M₁ = 69 |
| 4× | M₁ + M₂/2 = 76 |

**The OTA floor:** the factor the filter runs at is `engine::effective_factor(chosen, model)`:
the chosen factor, except OTA at 1×, which runs at 2×. The engine keeps both (`chosen_factor`,
`factor`); `latency()` is the effective factor's. The plugin compares the latency before and after
each block's settings and reports a change with `set_latency_samples` (also at initialisation),
so a change of Oversampling, or of the model at 1×, is reported. A change of the effective factor
restarts the filters, silent, at the new rate (no model crossfade then). The RESPONSE curve and
`measure` use the effective factor too. Oversampling is not automatable, since it changes the
latency.

### A.6 Mixing and smoothing

**Mode** (m, 0–1): out = a·LP + b·HP, a = min(1, 2·(1 − m)), b = min(1, 2·m). m = 0, 0.5, 1
are exactly LP, HP + LP, HP: `Mix::apply` takes the same operations as the old fixed types there,
so the samples are bit-identical. **BP** crossfades the mix toward the band-pass:
out = mix + e·(BP − mix), e = t²(3 − 2t) (smoothstep), t moving linearly; e = 1 returns BP itself.

| What | Time | Shape | Clock |
|------|------|-------|-------|
| Cutoff | 20 ms (`CUTOFF_SMOOTHING_SECONDS`) | equal ratios per sample (log Hz), g recomputed each sample | filter rate |
| Drive, Output | 20 ms (`LEVEL_SMOOTHING_SECONDS`) | linear in dB | host rate |
| Mix | 20 ms (`LEVEL_SMOOTHING_SECONDS`) | linear | host rate |
| Noise (its gain G), Noise Mode (f) | 20 ms (`noise::SMOOTHING_SECONDS`) | linear | host rate |
| Mode | 1 ms (`MODE_SMOOTHING_SECONDS`) | linear | filter rate |
| BP on/off | 20 ms (`FADE_SECONDS`) | smoothstep | filter rate |
| Model Clean ↔ OTA | 20 ms (`FADE_SECONDS`) | smoothstep; states handed over, both run during the fade (at 1×: a restart at the new rate instead, A.5) | filter rate |
| Type (`Svf::process`, the port only) | 20 ms | smoothstep of the tap weights (`oberheimFade`) | filter rate |

Resonance and Character take effect as they arrive (once per block), without smoothing. Left
and right share the cutoff glide and the mixer.

### A.7 Denormals and stability

- **Denormals:** in both models, when |s₁| + |s₂| < 10⁻³⁰ (`DENORMAL`) both states become 0
  (and the OTA's operating point too). A decaying filter reaches exactly 0 instead of subnormal
  numbers; the FIR filters then flush to 0 as their history empties.
- **Clean:** the states are bounded by tanh (|s| ≤ 1) and R ≥ 0.02 > 0.
- **OTA:** R ≥ 0.005 > 0 (no self-oscillation), the root unique (F' ≥ 1) and kept in a bracket
  of width 2·g·H around s₁, so each state moves by at most 2·g·H a sample. After a +12 dBFS
  burst at R = 0.005 (H = 1), the states reach exactly 0 after 11.25 s at 200 Hz, 2.24 s at
  1 kHz, 0.34 s at 8 kHz.
- **Output:** `protect` bounds everything below +9 dBFS.
- **Stress test:** R at its floor, Drive +24 dB, Output +12 dB, a full-scale sweep (opposite
  polarity left and right) with the cutoff jumping every 64 samples and Mode, BP and the model
  changing, at 1×, 2× and 4×, both models: every sample finite, ≤ +9 dBFS, not subnormal; states
  finite and < 10³; silence afterwards reaches exactly 0.

### A.8 Verification

`cargo test` (91 tests; `-- --nocapture` prints the measurements). Measured values from the
current build.

| Test | What | Required | Measured |
|------|------|----------|----------|
| `the_port_matches_the_package` | Clean vs `@audio/filter-oberheim` (12 reference cases: impulses, saws, noise, type fades) | ≤ 10⁻⁵ | ≤ 6.9·10⁻¹⁸ |
| `at_the_cutoff_the_gain_is_one_over_2r_and_the_notch_is_deep` | Clean at fc: 1/(2R); notch depth | ±0.1 dB; < −80 dB | passes |
| `the_slopes_are_12_db_per_octave` | LP, HP slopes | 12 ± 0.5 dB/oct | passes |
| `every_type_follows_theory` | Clean, whole response vs theory | ±0.1 dB | passes |
| `at_a_low_level_ota_has_the_clean_models_response` | OTA vs Clean, small signal | ±0.1 dB | 1.7·10⁻¹⁰ dB |
| `the_highest_resonance_is_a_peak_of_40_db_at_a_low_level` | OTA at R = 0.005 | 40 ± 0.1 dB | passes |
| `the_saturation_holds_the_resonance_peak` | OTA gain at fc, R = 0.005, H = 1 | quiet > 35 dB, each louder level well below | 39.3 / −1.3 / −11.5 dB at −60 / 0 / +18 dBFS |
| `through_the_engine_ota_is_calibrated_too` | OTA through the engine (2×), 1/(2R) | ±0.1 dB | passes |
| `the_filters_measure_as_the_curve` | Both models vs the RESPONSE curve | ±0.1 dB | 8.9·10⁻¹⁰ dB |
| `the_curve_is_what_the_engine_does_at_a_low_level` | Sines at −80 dBFS through the whole engine vs the curve, 1×/2×/4× | ±0.1 dB | passes |
| `distortion_grows_with_drive` | THD, 220 Hz at −6 dBFS, LP 1 kHz, res 0.5, 2×, Character 2 | OTA rises ×1.5 per step | OTA 0.008 / 0.032 / 0.131 / 3.28 %; Clean 10.9 / 17.5 / 23.1 / 29.6 % at Drive 0 / 6 / 12 / 24 dB |
| `character_changes_only_the_ota_model` | THD as above at Drive 6 dB, Character 1 / 2 / 3 | each lower; Clean identical | 0.131 / 0.032 / 0.014 % |
| `oversampling_reduces_aliasing` | Non-harmonic energy, 5 kHz at −6 dBFS, 44.1 kHz, Drive 24, HP 2 kHz, res 0.5 | each factor ≥ 10 dB better | Clean −42.8 / −98.6 / −149.7 dB at 1× / 2× / 4×; OTA −69.6 / −115.5 dB at 2× / 4× |
| `the_ota_model_runs_at_2x_at_least` | OTA chosen at 1× runs at 2×; model and factor changes at 1× move rate and latency | bit-identical to 2×; latency 69 / 0 / 76 as expected | passes |
| `oversampling_1x_is_locked_in_the_ota_model` | The 1× button in OTA does nothing and shows its tip; 2× and Clean's 1× still set the parameter | exact | passes |
| `the_reported_latency_is_the_delay` | Measured delay = reported | exact | 69, 76 |
| `up_and_down_is_a_delay_of_the_reported_latency` | Up + down = pure delay | < 10⁻⁴ | 0 / 5.2·10⁻⁹ / 3.5·10⁻⁶ |
| `the_protection_leaves_up_to_6_dbfs_alone_and_never_reaches_9` | `protect` | identity ≤ K, monotonic, odd, slope 1 at K, < C | passes |
| `drive_is_compensated_and_output_is_the_level` | Small-signal level vs Drive, Output | ±0.01 dB | passes |
| `newton_solves_each_sample_within_4_steps` | See A.3 | \|F\| < 10⁻⁹ (2×, 4×, 1× ≤ 10 kHz) | ≤ 2.8·10⁻¹⁴ |
| `a_0_1_0_project_sounds_exactly_as_before` | 0.1.0 settings vs 0.1.0's filter | bit-identical | bit-identical |
| `mode_0_half_1_and_bp_are_the_old_types_exactly` | Mode 0 / 0.5 / 1, BP vs the 0.2 types, both models | bit-identical | bit-identical |
| `mode_between_is_the_theorys_mix` | Mode 0.25, 0.75 vs theory | ±0.1 dB | passes |
| `a_fast_mode_sweep_doesnt_click` | Largest sample step, Mode 0→1→0 in 10 ms vs in 1 s | < 1.25 × slow | Clean 0.0260 vs 0.0260, OTA 0.0313 vs 0.0313 |
| `bp_on_and_off_doesnt_click` | Largest step while switching vs steady | < 1.1 × steady | Clean 0.0158 vs 0.0158, OTA 0.0139 vs 0.0139 |
| `a_change_of_model_doesnt_click` | Largest step at a model change vs steady | < 1.5 × steady + 0.01 | 0.0077 vs 0.0077 |
| `full_drive_at_full_resonance_stays_finite_and_under_the_ceiling` | See A.7 | finite, ≤ C, no subnormals | loudest 2.82 (+9.0 dBFS) |
| `all_wet_without_noise_is_0_3_exactly` | Mix 100 %, Noise 0 % vs 0.3's `process`, both models, 1×/2×/4×, all settings changing | bit-identical | bit-identical |
| `all_dry_is_the_delayed_input_exactly` | Mix 0 % with full Drive, resonance and noise, the factor and model changing | bit-identical to the input, 0/69/76 later | bit-identical |
| `dry_and_wet_are_in_phase` | Mix 50 %, 500 Hz–15 kHz: HP 20 Hz; LP 20 kHz | flat ±0.1 dB; theory ±0.1 dB | 0.014 dB; 0.0002 dB |
| `the_curve_with_mix_is_what_the_engine_does` | Mix 25/50/75 %, curve vs the engine and vs `measure`'s response | ±0.1 dB | 0.0003 dB |
| `mix_glides_over_20_ms` | Largest step while Mix goes 1 → 0; exact at its end | < 1.2 × steady | passes |
| `free_noise_has_the_documented_level` | Free, no input, HP 20 Hz, at 25/50/75/100 % | mapping ±0.5 dB | at most 0.12 dB below |
| `following_noise_is_heard_only_with_an_input` | Follow 100 %: before, during and 2 s after a −6 dBFS tone | 0; heard; < −120 dBFS | 0; −26.4 dBFS; −195 dBFS |
| `the_noise_is_uncorrelated_left_and_right` | Correlation over 5 s | < 0.05 | 0.005 |
| `noise_makes_a_resonant_filter_sing` | Free 100 % at full resonance, Drive 0 and 24 dB, Output +12 dB; then off | finite, ≤ C; then exactly 0 | passes |
| `noise.rs` tests | The mapping, whiteness, the follower's times, the same noise after a reset | as documented | passes |
| state tests (`state.rs`) | Migration to v5 from fixtures saved by the real 0.1, 0.2 and 0.3 (versions 3 and 4) plugins (`tests/fixtures/`): Mix 100 %, Noise 0 %, Follow; OTA at 1× from version 3 becomes 2×, Clean keeps 1× | the expected parameters | passes |
| `every_text_fits_at_the_smallest_size_in_both_languages` | Layout, EN and SV, also with 1× locked and the noise at 100 % | fits | passes |

Outside `cargo test`, `tests/state_compat.py` loads the built plugin through CLAP, restores each
fixture and checks the parameters; with `--compare OLD.clap` it plays the same 1.5 s signal
through the old and new builds: the v1, v2-lowpass and v2-notch fixtures were bit-identical
(72 000 frames each) against the 0.2 build; v2-bandpass and v2-highpass differ by design, their
Character clamped into 1–3. Against the 0.3 build of state version 3, every fixture is
bit-identical except v3-ota-1x, which differs by design (OTA at 1× now runs at 2×). Against the
last 0.3 build (state version 4), every v4 fixture is bit-identical, and so were 60 more settings
(both models, 1×/2×/4×, LP, notch, HP, Mode 0.3 and BP, Drive 0 and 18 dB).

**The low-pass at 20 kHz is not flat:** at Resonance 0 (R = 1) it is 1/(1 + s)², 3.4 dB down at
15 kHz at 2× and 3.8 dB at 4×, so half of it with half of the dry is 3.2 and 3.5 dB down there. That
is the filter, not the delay: the sum follows the theory within 0.0002 dB, and with a filter that is
flat in the band (the high-pass at 20 Hz) it is flat within 0.014 dB. One sample's error in the
delay would make that 5.1 dB down at 15 kHz.

### A.9 References

- Vadim Zavalishin, *The Art of VA Filter Design*, 2012: ch. 4–5 (TPT integrators, the ZDF
  state-variable filter) and ch. 6 (nonlinear SVFs, saturators inside the integrators).
- `@audio/filter-oberheim` 1.3.0, MIT licence (npm); the reference for the Clean model,
  `tests/reference/` generated by `tools/make_reference.mjs`. See `THIRD_PARTY_NOTICES.md`.
