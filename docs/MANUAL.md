# Semla manual

1. [Installation](#1-installation)
   - [Building from source](#building-from-source)
2. [The window](#2-the-window)
3. [Getting started: listen to this](#3-getting-started-listen-to-this)
   - [Warm notch pad](#warm-notch-pad)
   - [Vintage Band](#vintage-band)
   - [Legato glide (test and sound)](#legato-glide-test-and-sound)
4. [Parameters](#4-parameters)
   - [Upgrading old projects and presets](#upgrading-old-projects-and-presets)
   - [Copying settings between instances and programs](#copying-settings-between-instances-and-programs)
   - [Low Cut](#low-cut)
   - [Tone and Slope](#tone-and-slope)
   - [Tone's Ladder](#tones-ladder)
   - [Noise](#noise)
   - [Asymmetry](#asymmetry)
   - [Vintage](#vintage)
   - [Bitwig presets and Vintage](#bitwig-presets-and-vintage)
   - [The filter envelope](#the-filter-envelope)
   - [Keytrack, Note Priority and Glide](#keytrack-note-priority-and-glide)
   - [The step sequencer](#the-step-sequencer)
   - [Semla's envelope and Bitwig's modulators – what to use for what](#semlas-envelope-and-bitwigs-modulators--what-to-use-for-what)
5. [Pairing Semla with a synth](#5-pairing-semla-with-a-synth)
6. [The filter: two models](#6-the-filter-two-models)
7. [Levels: Drive, Output and the protection](#7-levels-drive-output-and-the-protection)
   - [Output level and the safety limiter](#output-level-and-the-safety-limiter)
8. [Oversampling and latency](#8-oversampling-and-latency)
9. [How Semla works](#9-how-semla-works)
10. [Measuring](#10-measuring)
    - [Measured with an independent analyzer](#measured-with-an-independent-analyzer)
11. [Help tips and language](#11-help-tips-and-language)
12. [Tips & troubleshooting](#12-tips--troubleshooting)
13. [Quick reference](#13-quick-reference)

Appendix: [Technical reference (for DSP developers)](#appendix-technical-reference-for-dsp-developers)

---

## 1 Installation

Semla is a CLAP plugin for Linux: one file called `Semla.clap`. Download the zip from the Releases page of its GitHub
repository and unpack it, or build it from source (below). Copy `Semla.clap` to `~/.clap/` (a folder named `.clap` in your
home folder).

Semla is built, tested and released for Linux. Other platforms are not supported, but the code is MIT-licensed, so anyone is
welcome to build or fork it for other systems. It is tested in Bitwig Studio; other plugin formats and other DAWs are not supported
either.

Then restart Bitwig, or rescan plugins under *Settings → Locations*, and add Semla to a track or after an instrument: it
is an audio effect, tagged as a filter. To play its envelope with notes, put it on an instrument
track, after the instrument (see [The filter envelope](#the-filter-envelope)). How to set up the synth before it:
[Pairing Semla with a synth](#5-pairing-semla-with-a-synth).

### Building from source

With a recent stable Rust (the README lists the packages it needs):

```
cargo xtask bundle semla --release
```

The plugin ends up in `target/bundled/Semla.clap`. Install it with `cp -r target/bundled/Semla.clap ~/.clap/`.

---

## 2 The window

![Semla](images/overview.png)

- At the top: what kind of plugin it is (an audio effect); **Copy settings** and **Paste settings**
  ([more](#copying-settings-between-instances-and-programs)), which say beside the name what came of it; and at the right **?** (help tips), **EN / SV** (the
  language) and **SEQ ▸**, which unfolds the SEQUENCER panel (below). A dot on the button says that the sequencer is on
  (Seq), also while the panel is folded in.
- **FILTER**: the filter's knobs **Cutoff** (with the switch **Fine** and the small knob **Cutoff Fine** under it), **Resonance** and **Mode**, with the **BP** switch
  under Mode, **Low Cut**, and **Tone** with **Tone Res** and **Bass Comp**, and under those Tone's model (**Clean /
  Ladder**) and slope (**12 dB / 24 dB**): what the model doesn't use is dimmed; below them **Drive**,
  **Noise** with **Follow / Free** under it,
  **Character**, **Asymmetry**, **Vintage** (with the button **New unit** under it), **Mix** and **Output**; the **Model**: **Clean**
  or **OTA**; and the **Oversampling**: **1×**, **2×** or **4×** (1× only for Clean: in OTA it
  is dimmed, and 2× is lit, which OTA runs at).
- **RESPONSE**: the filter's frequency response for small signals (20 Hz–20 kHz across, the
  lines at +20, 0 and −20 dB), drawn from Cutoff, Cutoff Fine, Resonance, Mode, BP, Low Cut, Tone with its model, Slope, Tone Res and Bass Comp, Mix, the model
  and the oversampling, and redrawn as they change (Noise is not in it). It follows the cutoff as
  the envelope, Keytrack, Vintage and the sequencer move it (the mean of left and right). It is the theory, which the tests check against the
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
- **SEQUENCER**: **SEQ ▸** unfolds it to the right of all the rest, and **◂ SEQ** folds it in. The window
  gets wider for it, 1296 instead of 860 pixels at its first size, and everything else stays where it is. It plays the same folded in.
  Whether it is unfolded is saved with the project and with presets, for each instance; it is no parameter. In it, at the top **Seq** (on or off) and the **Rate**; the knobs **Length**,
  **Swing**, **Gate Length**, **Cutoff Depth**, **Mode Depth** and **Smooth**; and the 16 steps in three
  rows, **Gate**, **Cutoff** and **Mode**, each with **Clear** and **Random**. The step being played has a
  white frame. Steps past Length are faded, and so is a row that does nothing now. See [The step
  sequencer](#the-step-sequencer).

  ![Semla with the sequencer unfolded](images/sequencer.png)
- **ENVELOPE**: at the left the envelope's shape, with a dot where it is now (blue while it runs).
  Each stage is as wide as its knob is turned up, not to a common time scale. Then the knobs
  **Attack**, **Hold**, **Decay**, **Sustain** and **Release**; **Env Amount** and
  **Velocity**; **Keytrack** and its **Glide**; the **Trigger**, **Note**, **Audio** or **Seq**, with
  **Env Legato**; the **Note Priority**, **Last**, **Low** or **High**; **Glide: Always** or **Legato**; and
  **Threshold**. What the trigger chosen doesn't use is dimmed (Threshold with Note; Velocity and
  Env Legato with Audio and Seq). Keytrack, Note Priority and Glide work with all three.
- While Cutoff Fine, the envelope, Keytrack, Vintage or the sequencer moves the cutoff, a **blue ring** around the
  Cutoff knob goes from the knob's value to where the cutoff is. (Cutoff Fine's part and Vintage's are small: a few degrees
  at most.) The sequencer's Mode row does the same on the Mode knob.

The window can be resized from its bottom-right corner; everything grows with it, and the sequencer unfolds
at the same scale. The smallest is 645 × 420, or 972 × 420 with the sequencer unfolded. Should a host not let
the window get wider, everything is drawn smaller in the window there is.

**Knobs:** drag up or down, scroll the mouse wheel, or **double-click** to reset.

**Finer:** three ways to an exact value.

- **Shift+drag**, on any knob: 10 times less sensitive while Shift is held. You can press it or let go of it in the
  middle of a drag; the knob doesn't jump.
- **Fine**, the switch under **Cutoff**: the same for every drag on Cutoff and Cutoff Fine, without holding a key, to find the place by ear.
  The knob goes from where it is and still has its whole range; it only takes a longer drag. Shift does nothing more while
  Fine is on (10 times is the most). The mouse wheel, a double-click and typing work as before. Fine is saved with the project and
  with presets, for each instance; it is no parameter, so it can't be automated, and it doesn't change the sound.
- **Alt+click**, to type the value in, when you know it (below).

The host sees every drag as one turn of the knob, so it can be undone, and recorded as automation.

**Typing a value in:** **Alt+click** a knob, or **double-click the value under it** (some window managers on Linux
keep Alt+click to themselves). A field opens over the value: type, and press **Enter**, or click anywhere else.
**Esc** leaves the value as it was. It works on every knob in FILTER, ENVELOPE and SEQUENCER that isn't dimmed.

- With the unit or without: `250`, `250 Hz`, `1.2k`, `1,2 kHz`, `-3 dB`, `50 %`, `0.7`. A dot and a comma both work.
- Without a unit, a number is in Hz for Cutoff, Low Cut and Tone, in cents for Cutoff Fine (`25`, `+25 cent`, `-10 c`), in ms for the envelope's times and Glide, in %, dB or
  octaves where the knob shows those. For seconds, write the unit: `1.2 s`. Mode also reads `LP`, `Notch` and `HP`.
- A value past the end of the range becomes the end of it.
- What isn't a value (or has another knob's unit) makes the field blink, and changes nothing. After Enter the field stays,
  so you can try again.
- The host sees it as a turn of the knob: it can be undone, and recorded as automation.
- Values typed in the host, for any of Semla's parameters, are read in the same way.
- Cutoff Fine, Resonance, Tone Res, the levels in dB and Env Amount go in the steps they show (0.1 cent, 0.01, 0.1 dB, 0.01 oct), so a finer
  value is rounded.
- Keep the pointer over Semla's window while you type: on Linux the keys go to the window under it.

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
   the classic SEM sweep. ([Step by step](#semlas-envelope-and-bitwigs-modulators--what-to-use-for-what).)
3. **Switch BP on, then off:** the band-pass comes in and goes out without a click.
4. **Watch the RESPONSE panel** above the scope while you turn Cutoff, Resonance and Mode: it
   shows how the curve changes shape.
5. **Noise on Free + high Resonance = the filter whistles and sings by itself.** Turn Noise up
   to about 50 %, choose Free and take Resonance near 1: with nothing playing, Cutoff now plays
   the tone. (Volume low first.)
6. **Turn Mix down** from 100 %: the untouched sound comes in under the filtered one, in phase
   with it. Good for keeping the body of a drum loop under a hard high-pass.

**Filter Envelope, a recipe.** Semla on an instrument track, after a synth playing a sawtooth, the
trigger on Note:

- Cutoff about 200 Hz, Resonance 0.6
- Env Amount +4 oct
- Attack 1 ms, Hold 0, Decay 300 ms, Sustain 10 %, Release 300 ms

Every note now opens the filter and lets it fall shut: the plucked synth bass. From there: a longer
Decay for a slower sweep, Velocity up so that harder notes open it more, Keytrack up so that high
notes stay as bright as low ones, a little Hold for more punch, a negative Env Amount for a filter
that closes and opens again. On a **drum loop** set the trigger to Audio and turn Threshold down until
the dot jumps at every hit.

**Vintage on a pad.** Put Semla on a wide, sustained pad, Cutoff where you hear it work (about 800 Hz)
and Resonance around 0.6. Turn Vintage to **30–50 %** and listen **in stereo**, best in headphones:
the two sides are no longer quite the same filter, and over some seconds the sound moves a little by
itself. Go back to 0 % to hear what it did. Then press **New unit** a few times: each is
another specimen of the same filter, some with the sides close to each other, some further apart. It is
easiest to hear at 100 %.

**Rhythmic pluck, a recipe for the sequencer.** A held chord or drone from a synth, Semla after it:

- Cutoff about 200 Hz, Resonance 0.5
- Trigger **Seq**, Env Amount +4 oct, Attack 1 ms, Hold 0, **Decay 120 ms**, Sustain 0 %, Release 100 ms
- In the SEQUENCER panel (**SEQ ▸**): **Seq** on, Rate 1/16, Length 16, Gate Length 50 %, and in the **Gate** row
  steps 1, 4, 7, 11 and 13 lit

Start playback: the held sound is now plucked in time with the song, once for each lit step. Then: Length
12 or 7, so that the pattern wanders against the bar; Swing at 58 %; a few steps at +1 or +2 octaves in the
Cutoff row as accents; a longer Decay (300 ms), so that the plucks run into each other.

**Color steps, a recipe for the Mode row.** A sustained pad, Cutoff about 800 Hz, Resonance 0.6, BP off:

- **Seq** on, Rate 1/8, Length 8. The envelope's trigger doesn't matter, nor the Gate row.
- In the **Mode** row draw 0, 1, 0.5, –, 0.25, 1, 0, 0.75 (or press **Random** until you like it)
- **Smooth 50 %**

Low-pass, high-pass and notch now follow each other in time, gliding over half of each step. Smooth
0 % makes the steps hard edged (without clicks), 100 % a line that never rests. Turn **Mode Depth** down
to keep more of the Mode knob's own color.

**Drive and Character:** use the OTA model (the default) and turn Drive up together with
Resonance: the filter thickens and the resonance peak is held down by the saturation instead of
just getting louder. Start with Character between 1.5 and 2.6 (the default 2 is in that range):
lower saturates sooner, higher is cleaner and rings more.

### Warm notch pad

A hollow, soft pad: the dip of a notch in the middle, and nothing sharp above it. Semla after a wide, sustained
pad, rich in overtones (sawtooths):

- OTA, Cutoff about 800 Hz, Resonance about 0.5, BP off
- **Mode about 0.3**: the hollow color, between low-pass and notch
- **Tone 3–6 kHz**, its model Clean, Slope 12 dB
- **Low Cut 100–200 Hz**, when there is a bass in the song too
- Vintage 30–50 %, if you like, and Bitwig's LFO slowly on Cutoff, or a little on Mode

**Start with Tone at 20 kHz** and listen to the top: there is a thin, sharp treble left over the dip. Then turn
Tone down until it is gone and the hollow sound is still there. 24 dB takes away more of the top, and leaves the
same just below Tone: good for a darker pad.

**Then Low Cut.** Mode 0.3 keeps the whole bass of the pad, and a wide pad has much of it, which takes the room
from the bass line and the kick. Turn Low Cut up until the pad gets thin, and back a little. The hollow color is the
same, but the pad lies over the bass instead of in it. Alone, without a bass under it, the pad may keep its bottom: leave
Low Cut at 20 Hz.

**Why it is needed.** Between low-pass and notch, Mode keeps all of the low-pass and mixes in some of the high-pass:
at 0.3 it is 60 % of it. That is what makes the dip (here at about 1 kHz, a little above Cutoff), where the two cancel
each other. But the high-pass doesn't stop there: over the dip it lets everything through, all the way up, only 4.4 dB
lower than the bass. A low-pass at 800 Hz would have had the treble 40 dB down at 8 kHz; here it is all but there. No
position of Mode gives the dip without it. Tone, after the mix, takes care of that treble and leaves the dip alone:

| Mode 0.3, Cutoff 800 Hz, Resonance 0.5 | 50 Hz | 100 Hz | 300 Hz | 1 kHz | 2 kHz | 4 kHz | 8 kHz | 12 kHz |
|---|---|---|---|---|---|---|---|---|
| Low Cut 20 Hz, Tone 20 kHz (neither) | 0 dB | 0 dB | −0.2 dB | −26.9 dB | −6.5 dB | −4.9 dB | −4.5 dB | −4.5 dB |
| Tone 4 kHz, 12 dB | 0 dB | 0 dB | −0.2 dB | −26.9 dB | −6.8 dB | −7.9 dB | −17.1 dB | −24.4 dB |
| Tone 4 kHz, 24 dB | 0 dB | 0 dB | −0.2 dB | −26.9 dB | −6.7 dB | −7.9 dB | −22.7 dB | −36.9 dB |
| Low Cut 150 Hz, Tone 4 kHz, 12 dB | −19.1 dB | −7.8 dB | −0.5 dB | −26.9 dB | −6.8 dB | −7.9 dB | −17.1 dB | −24.4 dB |

The RESPONSE panel shows it as you turn. Low Cut and Tone stand still when the envelope or the sequencer moves the cutoff; keep Tone
well above the dip, or the two run together into an ordinary low-pass.

### Vintage Band

A narrow, living band with the weight of an old synthesizer: the SEM-style filter first, and a resonant ladder after it.
Semla after a raw sound with many overtones (a sawtooth or two):

- OTA, **Resonance about 0.4**, BP off
- **Mode about 0.25**: between low-pass and notch
- **Tone about 750 Hz**, its model **Ladder**
- **Tone Res to taste**: start at 0.7
- **Bass Comp 0 %**: the bass falls away by itself as Tone Res goes up, so Low Cut isn't needed (leave it at 20 Hz)
- Cutoff about 1 kHz to begin with, and the envelope on it: Env Amount +1 to +2 oct

**Turn Tone Res up slowly** and listen to two things. A second peak grows at 750 Hz, and the bass sinks under it. What is left
is a band round the peak, although no filter here is a band-pass:

| Mode 0.25, Cutoff 1 kHz, Resonance 0.4, Tone 750 Hz | 50 Hz | 100 Hz | 300 Hz | 500 Hz | 700 Hz | 1 kHz | 2 kHz | 4 kHz |
|---|---|---|---|---|---|---|---|---|
| Clean, 12 dB | 0 dB | 0 dB | −0.3 dB | −1.6 dB | −4.7 dB | −13.8 dB | −28.8 dB | −36.2 dB |
| Ladder, Tone Res 0 | −0.1 dB | −0.3 dB | −2.8 dB | −7.2 dB | −13.2 dB | −25.4 dB | −48.1 dB | −66.0 dB |
| Ladder, Tone Res 0.7 | −11.5 dB | −11.4 dB | −10.1 dB | −6.7 dB | −0.9 dB | −22.6 dB | −48.1 dB | −66.0 dB |
| Ladder, Tone Res 0.9 | −13.1 dB | −13.0 dB | −12.0 dB | −9.0 dB | +3.9 dB | −21.8 dB | −48.2 dB | −66.0 dB |
| Ladder, Tone Res 0.9, Bass Comp 100 % | 0 dB | +0.1 dB | +1.2 dB | +4.2 dB | +17.1 dB | −8.6 dB | −35.0 dB | −52.8 dB |

**Two peaks.** Semla now has two resonances: the filter's own, at Cutoff, and the ladder's, at Tone. The first one moves with the
envelope, Keytrack, Vintage and the sequencer; the second one stands still. At Resonance 0.4 the first is only a
soft shoulder, and you hear it as movement under the ladder's peak. Over about 0.5 it is a peak of its own: then let the
envelope sweep it through Tone, and the sound opens up where the two meet. (Two peaks on the same frequency add up: turn Tone
Res down if it gets too much.)

**This replaces a vintage low-pass after Semla.** If you have put one there (a 24 dB ladder in another plugin) for life and
for its thinner bass, take it out: Tone's Ladder does the same two things. It runs inside Semla's oversampling, is drawn in
the RESPONSE panel with the rest, and is saved in the same preset. Leave it out or in, but not both, or the treble falls by 48 dB
per octave.

**Too thin in a song without a bass line?** Bass Comp puts the bass back, a little at a time. The output gets louder with it:
take it down with Output.

### Legato glide (test and sound)

A slow, wide lead or pad whose filter slides between tied notes: good for hearing what Glide Mode does,
and a sound of its own. Semla on an instrument track, after a synth playing a sawtooth with a release of a
second or so:

- Cutoff about 200 Hz, Resonance 0.5
- Trigger **Note**, Note Priority **Last**
- **Keytrack 100 %**, **Glide 200 ms**, **Glide: Legato**
- **Env Amount +4 oct**, Attack and Release long, **3–4 s**, Sustain 100 % (Hold 0; Decay does nothing then)
- Vintage high, 50–100 %, if you like: the two sides drift apart a little while the notes ring

**The test.** Take two notes far apart, such as C3 and C4. Hold the first until the filter has opened.

1. **Tied:** hold the first note until the second is down. The cutoff **glides** to the second.
2. **With a short pause between them:** let the first go, then play the second. The cutoff **jumps**
   there at once.
3. Set **Glide: Always** and play both again: now **both** glide.

The blue ring around the Cutoff knob shows it too. Keep the pause short: the envelope starts to fall in it,
and rises slowly again with the next note, which moves the cutoff as well. To hear the glide and nothing
else, set Env Amount to 0 and Cutoff to about 800 Hz while you test.

**Tip:** set the synth's own glide (portamento) to about the same time as Semla's Glide, and the pitch and
the filter glide together: see [Matching the glides](#matching-the-glides).
How it all works: [Keytrack, Note Priority and Glide](#keytrack-note-priority-and-glide).

---

## 4 Parameters

The parameters are ordinary host parameters: automate and modulate them as any other (except
Oversampling, see below). Which modulator for what: see
[Semla's envelope and Bitwig's modulators](#semlas-envelope-and-bitwigs-modulators--what-to-use-for-what).

| Parameter | Range | What it does |
|-----------|-------|--------------|
| **Cutoff** | 20 Hz–20 kHz (default 1 kHz) | The filter's frequency. A change glides there over 20 ms, evenly in pitch. Held at 0.49 × the (oversampled) sample rate. |
| **Cutoff Fine** | −100 to +100 cents (default 0) | Tunes the cutoff: 100 cents is a semitone, 1/12 octave, wherever Cutoff is. It adds to what the envelope, Keytrack, the sequencer and Vintage do, and the sum stays between 20 Hz and 20 kHz. Glides over 20 ms, evenly in pitch, as Cutoff does. At 0 it does nothing. |
| **Resonance** | 0–1 (default 0) | How much the filter rings at the cutoff. For small signals the gain there is 1/(2R), with R = 1 − Resonance: 0.5 (−6 dB) at 0. At 1: R = 0.02 in Clean (25, +28 dB), R = 0.005 in OTA (100, +40 dB, held down by the saturation at any real level). |
| **Mode** | 0–1 (default 0, LP) | Low-pass (0, shown LP), notch (0.5, Notch), high-pass (1, HP), and everything between: see [Mode and BP](#mode-and-bp). Glides per sample over 1 ms, so an LFO on it doesn't click. |
| **BP** | off / on (default off) | The band-pass; Mode is ignored while it is on. Switching crossfades over 20 ms. |
| **Low Cut** | 20 Hz–1 kHz (default 20 Hz), logarithmic | A plain high-pass after the filter, 12 dB per octave: see [Low Cut](#low-cut). At 20 Hz it isn't there at all. Glides over 20 ms, evenly in pitch. |
| **Tone** | 200 Hz–20 kHz (default 20 kHz), logarithmic | A low-pass after the filter: see [Tone and Slope](#tone-and-slope). In Clean it is 3 dB down there; in Ladder that is where its resonance peak is. At 20 kHz it isn't there at all. Glides over 20 ms, evenly in pitch. |
| **Slope** | 12 dB, 24 dB (default 12 dB) | How steeply Tone falls, per octave. A change fades over 20 ms. Only Clean: Ladder is always 24 dB. |
| **Tone Model** | Clean, Ladder (default Clean) | Which low-pass Tone is: a gentle one without resonance, or a resonant one after old synthesizers: see [Tone's Ladder](#tones-ladder). A change crossfades over 20 ms. |
| **Tone Res** | 0–1 (default 0) | Ladder's resonance: a peak at Tone. At 1 just under where it would ring by itself. Only Ladder. Glides over 20 ms. |
| **Bass Comp** | 0–100 % (default 0 %) | How much of the bass that Tone Res takes is put back: 0 % none, as in the real ones, 100 % all. Only Ladder. Glides over 20 ms. |
| **Model** | Clean, OTA (default OTA) | Which filter: see [The filter](#6-the-filter-two-models). A change hands the filter's state over and crossfades over 20 ms. |
| **Drive** | 0 to +24 dB (default 0) | Level into the filter, taken off again after it: more saturation, not more volume. Glides over 20 ms. |
| **Character** | 1–3 (default 2), logarithmic | How soon the OTA model saturates (its OTAs' linear range): lower saturates sooner and more and holds the resonance down sooner, higher is cleaner and more resonant. Only OTA; small signals are not affected. (2 chosen by listening: 1.5–2.6 sounded best.) |
| **Asymmetry** | 0–100 % (default 0 %) | Even harmonics from the filter's saturation, in both models: see [Asymmetry](#asymmetry). At 0 % there are none, and the sound is exactly as before 0.12. Glides over 20 ms. |
| **Vintage** | 0–100 % (default 0 %) | How much it behaves like an old analog unit: slow drift, and small differences between left and right. See [Vintage](#vintage). Glides over 20 ms. |
| **Mix** | 0–100 % (default 100 %) | Dry to wet: 0 % is the untouched input, 100 % the filter alone, linear between. The dry signal is delayed as much as the oversampling delays the wet one, so they are in phase. Glides over 20 ms. |
| **Noise** | 0–100 % (default 0 %) | White noise into the filter, after Drive: see [Noise](#noise). Glides over 20 ms. |
| **Noise Mode** | Follow, Free (default Follow) | Whether the noise follows the input's level or is constant: see [Noise](#noise). A change glides over 20 ms. |
| **Output** | −12 to +12 dB (default 0) | The output level, dry and wet. Glides over 20 ms. Keep it moderate: [why](#output-level-and-the-safety-limiter). |
| **Attack** | 0.5 ms–10 s (default 1 ms) | The envelope's time from 0 to the top: see [The filter envelope](#the-filter-envelope). |
| **Hold** | 0–2 s (default 0) | How long it stays at the top. |
| **Decay** | 1 ms–10 s (default 300 ms) | The time to fall to Sustain. |
| **Sustain** | 0–100 % (default 20 %) | The level while the note is held. |
| **Release** | 1 ms–10 s (default 300 ms) | The time to fall to 0 after the note. |
| **Env Amount** | −8 to +8 octaves (default 0) | How far the envelope moves the cutoff at its top. At 0 it does nothing. Glides over 20 ms. |
| **Velocity** | 0–100 % (default 0 %) | How much the velocity scales Env Amount. Only with the trigger Note. |
| **Keytrack** | 0–100 % (default 0 %) | How much the cutoff follows the note's pitch, from C3, whatever the trigger is. See [Keytrack, Note Priority and Glide](#keytrack-note-priority-and-glide). |
| **Note Priority** | Last, Low, High (default Last) | Which note Keytrack follows when several are held: the latest, the lowest or the highest. |
| **Glide** | 0–1000 ms (default 0) | How long Keytrack takes to a new note, whatever the interval is. |
| **Glide Mode** | Always, Legato (default Always) | Whether Keytrack glides to every new note, or only while another is held. Not the envelope's legato. |
| **Trigger** | Note, Audio, Seq (default Note) | What starts the envelope: notes, hits in the sound, or the sequencer's Gate row. Only that: Keytrack follows the notes with all three. |
| **Threshold** | −60 to 0 dBFS (default −24) | The level that counts as a hit. Only with the trigger Audio. |
| **Env Legato** | off / on (default off) | On: overlapping notes don't start the envelope again. Only with the trigger Note. (Called Legato before 0.9.) |
| **Seq On** | off / on (default off) | The step sequencer: see [The step sequencer](#the-step-sequencer). |
| **Seq Rate** | 1/4, 1/8, 1/8T, 1/16, 1/16T, 1/32 (default 1/16) | How long a step is (T: a triplet). |
| **Seq Length** | 1–16 (default 16) | How many steps are played before the pattern starts over. |
| **Seq Swing** | 50–75 % (default 50 %) | How late every second step is: 50 % straight, 66.7 % as in triplets, 75 % halfway to the next step. |
| **Seq Gate Length** | 10–100 % (default 50 %) | How much of its step a gate holds the envelope. |
| **Seq Cutoff Depth** | 0–100 % (default 100 %) | How much of the Cutoff row is used. Glides over 20 ms. |
| **Seq Mode Depth** | 0–100 % (default 100 %) | How far the Mode row takes Mode from its knob. Glides over 20 ms. |
| **Seq Smooth** | 0–100 % (default 0 %) | How much of a step the Cutoff and Mode rows take to glide to its value. |
| **Oversampling** | 1×, 2×, 4× (default 2×) | How fast the filter runs. 1× is for Clean only: OTA runs at 2× at least (see [Oversampling](#8-oversampling-and-latency)). Not automatable: it changes the plugin's delay. |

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
- Every project from before 0.5 gets Env Amount 0 and Keytrack 0 (the envelope's other knobs where a
  new instance has them), which is exactly what it did. Its window opens taller, with room for the
  ENVELOPE panel.
- Every project from before 0.6 gets Vintage 0 %, which is exactly what it did, and all of them the
  same unit: press New unit if you turn Vintage up and want one of its own.
- Every project from before 0.7 gets the sequencer off and an empty pattern, which is exactly what it did.
- Every project from before 0.8 gets Note Priority Last and Glide 0, which is exactly what it did.
- Every project from before 0.9 gets Glide Mode Always, which is exactly what it did. Legato has a new name, Env
  Legato, but is the same parameter: its value and its automation are kept.
  The sequencer panel is folded in.
- Every project from before 0.10 gets Low Cut 20 Hz, Tone 20 kHz and 12 dB, which is exactly what it did: there neither of them is there.
- Every project from before 0.11 gets Tone Model Clean, Tone Res 0 and Bass Comp 0 %, which is exactly what it did.
- Every project from before 0.12 gets Asymmetry 0 %, which is exactly what it did.
- Every project from before 0.10.1 keeps Keytrack, Note Priority and Glide to the trigger Note, as it was: with Audio and
  Seq they are dimmed there and do nothing, also when it is saved again (and so in a preset saved by an older
  Semla). To change it: [Upgrading old projects and presets](#upgrading-old-projects-and-presets).

### Upgrading old projects and presets

Semla 0.12 saves its settings as state version 15. Projects and presets from older versions open with **Asymmetry 0 %** and sound
as they did: there is nothing to do. A project saved with 0.12 is not meant to be opened in an older Semla.

**Keytrack in projects from before 0.10.1** is the one thing you may want to change yourself.
Until 0.10.0 Keytrack, Note Priority and Glide worked only with the trigger Note. An old project or preset keeps
that, so that it sounds as it did. While it does, there is a button over the Keytrack and Glide knobs: **Follow notes in all
modes**.

1. Open the project, or load the preset, and open Semla's window.
2. Click **Follow notes in all modes**. Keytrack, Note Priority and Glide now follow the notes with the triggers Audio and Seq
   too, as in a new Semla, and the button is gone.
3. **Save the project**, or save the preset again with **Save preset to library** in Bitwig. Bitwig isn't told that something
   changed, so it doesn't remind you.

**What you may hear:** with the trigger Audio or Seq the cutoff moves with the notes, if Keytrack is up and notes
come. If you want the old sound, turn Keytrack to 0 %. With the trigger Note nothing changes.

It **can't be undone** with Bitwig's undo. Until you have saved, the old way is still in the saved project or preset: open it
again without saving. It is done for one Semla at a time, and it is no parameter, so it can't be automated. If you don't
click, nothing changes.

### Copying settings between instances and programs

**Copy settings**, at the top of the window, puts all of Semla in the clipboard as text: every knob and button, the
sequencer's steps, the unit (Vintage's seed), Fine and whether the sequencer is unfolded. **Paste settings** sets another Semla
to exactly the same, in the same project or in another program. The sound is then the same, bit for bit, when both play
the same thing from the start.

For example, to measure a Bitwig preset in an analyzer, such as Examer:

1. In Bitwig, load the preset and open Semla's window. Click **Copy settings**: *Settings copied* shows beside the name.
2. Start the analyzer, load Semla in it and open Semla's window there. **Leave Semla's window in Bitwig open** until you
   have pasted.
3. Click **Paste settings** there: *Settings pasted*.

What to know:

- **What isn't copied:** the window's size, and what belongs to the host: Bitwig's modulators and automation, and what they
  are mapped to. A knob that Bitwig modulates is copied where the knob itself stands. Notes don't come with it either: with
  the trigger Note, or Keytrack, the filter only moves if the analyzer sends notes, and the sequencer only runs if it has a
  transport that plays.
- **On Linux** the text is Semla's window's to give out: when that window closes, the text is gone, unless the desktop has a
  clipboard manager that keeps it. Or paste it in a text file, and copy it from there later.
- **Undo:** the host gets each parameter that changes as a turn of its knob, so it can undo them (perhaps one at a time).
  The sequencer's steps, the unit, Fine and the unfolded panel are no parameters: they can't be undone, and the host doesn't
  notice if only they changed. Save the project first if you may want the old settings back, and afterwards to keep the new.
- **From an older Semla**, settings are brought up to date as an old project is. From a newer one they are refused.
- **All or nothing:** if the clipboard has something else in it, or a part of the settings is missing or wrong, nothing is
  changed, and the window says so.

The text begins with `SEMLA-SETTINGS state-version 15`; the rest is what the host saves in a project (JSON).

### Low Cut

A plain high-pass after the filter and its Mode / BP mix, only in the wet signal: it cleans out the bass, and does nothing
else. It falls 12 dB per octave, is 3 dB down at **Low Cut**, and has no resonance and no saturation. **At 20 Hz**, where the
knob is in a new instance, it isn't there at all: the sound passes untouched, to the last bit. Nothing but its knob moves
it (and your host's automation and modulators): not the envelope, Keytrack, Vintage or the sequencer.

**Low Cut or Mode at HP?** Both take away bass, but they are two different things:

| | Mode at HP | Low Cut |
|---|---|---|
| What it is | The SEM filter's own high-pass output | A second, separate filter after it |
| Its frequency | Cutoff, with the envelope, Keytrack, Vintage and the sequencer on it | Its own knob, which stands still |
| Resonance | Yes: it rings and whistles at the cutoff | None |
| Saturation, Drive, Character | Yes | None |
| Together with low-pass, notch or BP | No: it takes their place, or is mixed with them | Yes, with any of them |
| Use it | As a sound: sweeps, thin and ringing colors | As cleaning: make room for the bass and the kick |

Low Cut is what the separate HPF slider is on a Jupiter or a Juno: a simple filter beside the one with the character, to
take the bottom out of a pad or a chord while the real filter does its work. (There it stands before the main filter; here it
comes after it, so the filter still gets the whole sound to saturate on.)

With Mix below 100 % the dry signal keeps its bass: Low Cut is only in the wet one.

### Tone and Slope

A second low-pass after the filter and its Mode / BP mix, and only in the wet signal. It comes in two models, **Clean** and
**Ladder** ([below](#tones-ladder)). This is Clean, the simple one, which a new instance has. It takes the
sharpness off the top, without a color of its own: no resonance and no bump, only a fall that starts softly and is
3 dB down at **Tone**, whichever **Slope** you choose. 12 dB per octave is the softer one, 24 dB the darker.

- **At 20 kHz**, where the knob is in a new instance, it isn't there at all: the sound passes untouched, to the last
  bit. One step down there is a filter; the way in and out fades over 20 ms.
- **It saturates mildly**, as the OTA model does and with either model: a sine at Tone's own frequency gets 0.3 %
  distortion at −6 dBFS and 0.8 % at 0 dBFS, quieter sounds and sounds far below Tone about none. Drive and Character
  don't change that: Tone gets the sound at the level you hear it at.
- **Nothing but its knob moves it** (and your host's automation and modulators): not the envelope, Keytrack, Vintage or
  the sequencer. So it can hold the top down while the filter sweeps under it.

What it is good for: [Warm notch pad](#warm-notch-pad), and to round off a high-pass, a loud Noise or a hard Drive.

### Tone's Ladder

Choose **Ladder** under Tone, and Tone is another filter: a resonant low-pass after the transistor ladder that many old
synthesizers are built round. It falls 24 dB per octave (the slope buttons are dimmed), rings at its own frequency, and
saturates softly. Semla then has two filters with character in a row, and **two resonance peaks**: the SEM-style
filter's at **Cutoff** (Resonance) and the ladder's at **Tone** (Tone Res).

- **Tone Res** raises the second peak, from none (0) to just under where the ladder would ring by itself (1). It rings for long
  at 1, but always dies out, and the saturation holds the peak down when the sound is loud.
- **Tone** is where that peak is (within 1 % from Tone Res 0.98; a lower resonance has its peak a little lower, 3 % at 0.9).
  It is not where the sound is 3 dB down, as in Clean: **with Tone Res at 0 Ladder is 12 dB down at Tone**, and 3 dB down
  already at 0.44 × Tone. So a change from Clean to Ladder gets darker at the same knob; turn Tone up about twice as high for the
  same brightness.
- **The bass sinks as Tone Res goes up.** A ladder's resonance comes from feeding its output back upside down, and
  that takes the bass down too: by 9.5 dB at Tone Res 0.5 and by 13.9 dB at 1. That is why old ladder basses get thin when they sing. It
  is a fault that became a sound: pads and bands leave room for the bass line without a Low Cut.
- **Bass Comp** puts it back. At 0 % it is the real ladder; at 100 % the bass stands still however Tone Res is turned, and the
  peak rises over it instead (so it gets louder: up to 14 dB more of it). Between, as much as you like.
- **It saturates mildly**, a little more than Clean and at lower frequencies too: with Tone Res at 0 a sine a tenth of Tone gets
  0.6 % distortion at −6 dBFS and 2.3 % at 0 dBFS. Drive and Character don't change that.
- **At 20 kHz it isn't there at all**, as in Clean: then neither the model, Tone Res nor Bass Comp does anything.
- Nothing but its knobs moves it (and your host's automation and modulators), as in Clean.

What it is good for: [Vintage Band](#vintage-band).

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

### Asymmetry

A saturation that treats the two halves of a wave alike makes only **odd** harmonics: for the note A3 (440 Hz) 1320 Hz, 2200 Hz
and so on. That is Semla's filter at Asymmetry 0 %. **Asymmetry** lets the saturation bend one half a little more than the other,
in both models, and that adds the **even** harmonics: the 2nd, at 880 Hz for A3, an octave over the note, and much weaker the 4th
and the 6th.

At **0 %**, the default, there are none, and Semla sounds exactly as the versions before it had the knob.

The 2nd harmonic relative to the fundamental, measured with a 440 Hz sine, Cutoff 440 Hz, Drive 0 dB, Character 2, 2×, and the
input set so that the fundamental comes out at −14 dBFS:

| Asymmetry | OTA, Resonance 0.81 | OTA, Resonance 1 | Clean, Resonance 0.81 | Clean, Resonance 1 |
|-----------|---------------------|------------------|-----------------------|--------------------|
| 0 % | none | none | none | none |
| 25 % | −55.5 dB | −54.6 dB | −56.4 dB | −55.0 dB |
| 50 % | −49.4 dB | −48.6 dB | −50.3 dB | −49.0 dB |
| 100 % | −43.4 dB | −42.6 dB | −44.3 dB | −43.0 dB |

For comparison: Uhbie, a filter in the synth Zebra HZ, had its 2nd harmonic about 50 dB under the fundamental in the author's own
test with the same note, at high resonance and about the same level. **About 50 %** gives as much.

**Twice the Asymmetry makes the 2nd harmonic about twice as strong** (6 dB), and the higher even ones as well.

**It grows with the level in the filter.**

- **In OTA the difference is greater than in the table when the filter is driven.** The table is for Drive 0 dB. With a high Drive,
  15 dB for example, the filter is pressed harder, and the harmonics are stronger already at 50 %: with a sine at −24 dBFS, Resonance 0.81
  and Asymmetry 50 %, the 2nd goes from −51 dB to −36.5 dB. The higher even harmonics grow faster still with the level.
- **A louder input** does the same as more Drive.
- **Resonance** acts mostly by raising the level inside the filter: at the same level out, 0.81 and 1 are within 1.5 dB of each other.
- **In Clean** the 2nd harmonic stays at about the same distance under the fundamental, or falls a little behind at a high Drive: there the
  odd harmonics are already strong. The higher even ones do grow.

**In practice.** This is advice from listening, not a measurement:

- **50 %** gives a warmth that lies *under* the sound. It suits a bass that has to sit in a mix with much else in it.
- **100 %** makes the sound clearly thicker. It is lovely solo, but in a full mix it can begin to feel muddy in the low mids, around
  200–500 Hz.

**At the extreme:** in OTA with Resonance 1, Drive +24 dB and a high Asymmetry, a pure sine can wake a strong tone at the cutoff, which
it doesn't with Asymmetry at 0 %. A saw already does that without Asymmetry, about as loud. [The
protection](#7-levels-drive-output-and-the-protection) holds the output as always; turn Resonance or Drive down a little if you don't want
it.

**No DC.** An uneven saturation also moves the middle of the wave away from zero. A high-pass at 3 Hz takes that away from the filtered sound,
wherever Low Cut is. It is there only while Asymmetry is over 0 %, and takes 0.1 dB at 20 Hz.

#### Compared with GForce Oberheim SEM

The author also looked at the filter in GForce Oberheim SEM, a software model of the synth, in the same way. This is **one test of a
software model**, not a measurement of a real SEM, and other settings may give other results.

- **The setup:** GForce Oberheim SEM in Bitwig on Windows (in VirtualBox), and the analyzer Voxengo SPAN (slope 0, block size 16384). Only
  VCO 1, a pulse of 50 % width, playing A3 (440 Hz); effects, arpeggio, vibrato and portamento off. The synth has an analog drift, so the
  levels sway: they were read with HOLD and a longer averaging time.
- **With the filter fully open** the 2nd harmonic was about 57 dB under the fundamental. That comes from the oscillator, not from the filter:
  at pulse widths of 44 % and 56 % it rose to about 12–13 dB under, as it should.
- **The filter alone:** with the oscillator off and the resonance at full, the filter rings after the key is struck and then falls silent.
  While it rang, when all the sound came from the filter, only odd harmonics were seen: the 3rd about 47 dB and the 5th about 59 dB under
  the fundamental, and no 2nd.

So in this test that filter is symmetric, as Semla is at **Asymmetry 0 %**, while Uhbie in Zebra HZ has a small asymmetry, as Semla has at
**about 50 %**. Semla can come close to either.

The ringing that dies out is also how a SEM filter behaves: it doesn't self-oscillate. Neither does Semla's: silence in gives silence out
(with Noise at 0 %), also at Resonance 1.

### Vintage

No two analog filters are quite alike, and none stays quite the same. **Vintage** sets how much of
that there is, from none (0 %, the exact filter, both sides identical) to a unit in need of
service (100 %):

| At 100 % | At most | |
|----------|---------|-|
| Drift of the cutoff | ±0.1 octave (±7 %); typically ±0.02 | Slow: the movement takes seconds, so it is never a vibrato. Left and right drift mostly together, partly by themselves. |
| Cutoff, fixed difference | ±3 % | One for each side. |
| Resonance, fixed difference | ±2 % of the damping | One for each side: the peak at most 0.17 dB higher or lower, so at most 0.35 dB between the sides, wherever the knob is. |
| Character, fixed difference | ±3 % | One for each side. Only OTA. |

At 50 % everything is half of that.

**The project sounds the same every time.** The differences and the drift look random but follow
from a number, the *seed*, which is saved with the project. Open it again and the same unit is
there, with the same differences. The drift starts from the beginning each time the host starts or
resets the plugin, and then goes the same way. (So if you play the same bar twice without that, the
drift has moved on in between, as it would in a real unit.)

**New unit** changes the seed: other differences, another drift, as if you had taken the next one
off the shelf. It is not a parameter, so it can't be automated, and **it can't be undone**: save the
project first if you like the one you have. Every new Semla you add is a unit of its own; a copy of a
track or device is the same unit as the original until you press New unit in one of them.

### Bitwig presets and Vintage

**Save preset to library** in Bitwig saves all of Semla: every knob and button, Vintage among them, and
which unit it is (the seed). Bitwig's own modulators on the device, and what they are mapped to, are
saved with it.

Where the drift has got to isn't saved, only which drift it is: it starts from the beginning when the
preset is loaded.

The same preset on two tracks is therefore the same unit twice. For two different "synths", press **New
unit** in one of them, and then save the project: Bitwig doesn't notice that the unit changed (see
[Tips & troubleshooting](#12-tips--troubleshooting)).

### The filter envelope

An AHDSR envelope that moves the cutoff, started by notes or by the sound itself.

**The cutoff** is the Cutoff knob's, moved by a number of octaves:

> Env Amount × the envelope (0 to 1) × the velocity's part + Keytrack × the octaves from C3

(and by Cutoff Fine, up to 1/12 octave, and Vintage's few hundredths of an octave, if they are on)

+1 octave is twice the frequency, −1 half. It stays between 20 Hz and 20 kHz. The Cutoff knob itself
glides over 20 ms, but the envelope goes past that: an Attack of 0.5 ms is 0.5 ms.

**What the times mean.** The curves are those of a capacitor charged through a resistor, as in an
analog envelope: fast at first, then slower.

- **Attack** is the time from 0 to the top. It charges toward 1.2 and is cut off at 1, so it is still
  rising when it arrives.
- **Hold** is the time at the top.
- **Decay** is the time until a thousandth (−60 dB) of the way to Sustain is left: when the time is
  up it is, to the ear, there. Most of it happens early: half of the way in the first tenth.
- **Release** is the same, from where the envelope is to 0.

**The trigger and Keytrack are two separate things.** The **Trigger** (Note, Audio or Seq) says only what
*starts the envelope*. **Keytrack** moves the cutoff with the notes whichever of them you choose, and needs no envelope
at all:

| Trigger | What starts the envelope | Velocity, Env Legato | Keytrack, Note Priority, Glide |
|---|---|---|---|
| **Note** | the notes | yes | follow the notes |
| **Audio** | hits in the sound | – | follow the notes |
| **Seq** | the sequencer's Gate row | – | follow the notes |

So the sequencer can pluck the filter in time while the pitch you play decides how bright the plucks are. Where
no notes come, as on an audio track, Keytrack stands still at C3 and changes nothing.

**The trigger Note.** Semla must get the notes: put it **on an instrument track, after the
synth**. On an audio track there are no notes, and the envelope never starts.

- It is monophonic, as the filter is one for the whole sound. A new note starts the envelope again,
  from the level it has (no click).
- Notes over each other: each starts the envelope again. Let one go, and nothing starts; the release
  comes when the last one is let go. Which of them Keytrack follows is up to [Note
  Priority](#keytrack-note-priority-and-glide).
- **Env Legato** on: a note played while another is held doesn't start the envelope again. (It has nothing
  to do with the glide, which has a [Legato of its own](#keytrack-note-priority-and-glide).)
- **Velocity** 0 %: every note gets all of Env Amount. 100 %: in proportion to the velocity (half the
  velocity, half the octaves).
- **Keytrack** 100 %: the cutoff moves as the pitch does, an octave for an octave: see
  [below](#keytrack-note-priority-and-glide).
- Stopping the transport lets every note go, and so does All Notes Off.

**The trigger Audio.** The envelope starts when the sound reaches **Threshold**, and is let go when it
has fallen 6 dB under it, 20 ms after the start at the earliest. The sound must fall that far before
a new hit counts, so a level that hovers around the threshold doesn't start it over and over. Two
hits that run together count as one: turn Threshold up. It listens to the input as it comes in, before
Drive.

### Keytrack, Note Priority and Glide

**Keytrack** lets the cutoff follow the pitch you play, whatever the [trigger](#the-filter-envelope) is, so that high notes are as bright, for their pitch,
as low ones. At 100 % it moves as the pitch does, an octave for an octave: C4 gives twice the cutoff of C3 (C3 is
MIDI note 60, Bitwig's name for it), C2 half. At 50 % it moves half as far. At C3 the cutoff is the knob's.

**One filter for all the voices.** A polyphonic synth with filters of its own has one for each note.
Semla comes after the synth and gets all its notes mixed into one sound: one filter, one cutoff (a
*paraphonic* filter, as in the old string machines). So the cutoff can only follow one note at a time, and
**Note Priority** says which of those you hold:

- **Last:** the one you played last (as Semla always did). Right for a bass or a lead, one note at a
  time.
- **Low:** the lowest. Right for **chords** from a polyphonic synth: the bass note decides how open the
  filter is, and what you play above it doesn't move the cutoff.
- **High:** the highest. For a melody over held chords: the filter follows the melody.

*An example, with Keytrack at 100 %:* hold **D3**, and add the **A3** above it. With **Low** the cutoff
stays where the D put it, also for the part of the sound that is the D still ringing. With **Last** or
**High** it jumps up by the fifth, 1.5 times the frequency, and the held D gets brighter with it. Let go of
the A: Last and High go back to the D. Let go of the D instead, and Low goes up to the A, the only one left.

When you let go of the last note, the cutoff stays where it is while the sound rings out. And the priority
only says what *Keytrack* follows: every new note starts the envelope just the same (if Env Legato
doesn't stop it), also one that doesn't move the cutoff. At Keytrack 0 % it does nothing, nor does Glide.

**Glide** lets the cutoff slide to the new note instead of going there at once: 0–1000 ms until it is there (a
hundredth of the way left). It is fast at first and then slower, and takes **as long for a half tone as for
three octaves**. A new note in the middle of a glide goes on from where it is. Only Keytrack's part glides: the
envelope starts as fast as ever. Use the synth's own glide time here for a lead
whose filter slides with the pitch ([how to match them](#matching-the-glides)), or 50–200 ms with Last to take the edge off chords that make the cutoff
jump.

**Glide: Always or Legato** says which notes glide:

- **Always:** every new note, also after a pause: it glides from the last note you let go of. Only the first
  note after the plugin has started or been reset has nothing to glide from.
- **Legato:** only a note played **while another is held**, and the way back when you let it go and Keytrack
  returns to one still held. A note after a pause is there at once (in 1 ms, so without a click), also
  when the last glide wasn't done. So you choose while you play: tie two notes together to slide between
  them, lift your finger to step. The notes of a chord that come at the very same moment count as one start; played by
  hand they nearly always overlap, and glide.

To hear the difference, try the recipe [Legato glide (test and sound)](#legato-glide-test-and-sound).

**Two legatos, two things.** Both ask "is another note held?", but they act on different parts, and
neither touches the other:

| | Acts on | When notes overlap | After a pause |
|---|---|---|---|
| **Env Legato** (by the trigger) | the envelope | on: it isn't started again | it always starts |
| **Glide: Legato** | Keytrack's glide | it glides | no glide: there at once |

With both on you get the classic mono lead: tied notes slide, and share one sweep of the envelope; a note
by itself starts cleanly, on its own pitch with its own sweep. With only Glide: Legato on, tied notes slide and each still
plucks the filter.

### The step sequencer

16 steps in time with the song, which start the envelope, move the cutoff and change Mode. Unfold it with
**SEQ ▸**, at the top right of the window, and turn it on with **Seq**.

**It follows the host.** It plays only while the host does, and the steps are counted from the start of the
song, not from where you press play: start in the middle of the song, or jump, and it is on the step that
belongs there at once. Loops and tempo changes are followed. When the host stops, the envelope is let go
and the Cutoff and Mode rows go back to the knobs in 20 ms.

**The three rows:**

- **Gate:** a lit step starts the envelope on its very first sample and holds it for **Gate Length** of the
  step; then comes the release. Only with the envelope's trigger **Seq**. At Gate Length 100 % it goes on
  into the next step, which starts the envelope again if it is lit too.
- **Cutoff:** −4 to +4 octaves on the cutoff while the step plays, in semitones. It adds to the envelope's,
  Keytrack's and Vintage's octaves.
- **Mode:** the filter's Mode while the step plays, 0 (LP, at the bottom) to 1 (HP, at the top) in steps of
  0.05, in place of the knob; **–** leaves it to the knob. With BP on it does nothing, as the Mode knob.

The Cutoff and Mode rows work whenever Seq is on, whatever the trigger is: let notes start the envelope and
the steps move the cutoff under it.

**Drawing:** click a gate, or drag over several. In Cutoff and Mode drag up and down, or across the steps to
draw a line; double-click a step to take it back (0, –). **Clear** empties a row, **Random** fills all 16
of its steps: half of the gates, the cutoff within ±2 octaves, any Mode. Neither can be undone.

**The trigger Seq.** Now only the Gate row starts the envelope: notes and the sound don't, and
Velocity and Env Legato do nothing. Keytrack, Note Priority and Glide go on following the notes. A gate opens only at its step's start, so when you start in the middle of a
lit step, the envelope waits for the next one.

**Swing** makes every second step late, and the one before it as much longer. **Smooth** lets the Cutoff
and Mode rows glide to each step's value, in a straight line over that much of the step; at 0 % they jump
(in 1 ms, so without a click).

**Length** under 16 makes a shorter pattern, which wanders against the bar when it isn't an even part of
it (12 steps of 1/16 are three quarter notes). With an odd Length and Swing the late steps are others each
time round, as every second step *of the song* is late.

**The steps are no parameters:** they can't be automated. They are saved with the project and with Bitwig's
presets. (All the rest, Seq On to Smooth, is ordinary parameters.) Bitwig isn't told that a step changed:
save the project yourself if that is all you did.

### Semla's envelope and Bitwig's modulators – what to use for what

Semla's own AHDSR moves one thing, the **Cutoff**, by Env Amount; its sequencer the Cutoff and Mode, and it
can start the AHDSR. For everything else there are Bitwig's
modulators, as on any device. The two don't get in each other's way: use both at once. Even on
Cutoff they add up: Bitwig moves the knob's value, and Semla's envelope goes on from there.

| To control | Use |
|------------|-----|
| Cutoff, with an envelope for each note | Semla's AHDSR (Env Amount) |
| Cutoff, by pitch or velocity | Semla's Keytrack (with chords: Note Priority Low) and Velocity |
| Mode, a slow sweep | Bitwig's LFO on Mode |
| Mode, for each note (low-pass gliding toward notch, say) | Bitwig's ADSR on Mode |
| Drive, by velocity ("Drive Bloom") | Bitwig's Expressions (velocity) on Drive |
| Anything in time with the song | Semla's [sequencer](#the-step-sequencer) for the envelope, Cutoff and Mode (on its very sample, past the Cutoff knob's 20 ms glide); Bitwig's Steps modulator for every other parameter |

For the cutoff Semla's own envelope is the better one when it has to be fast: the Cutoff knob, and with it
whatever Bitwig does to it, glides over 20 ms, which Semla's envelope goes past. Velocity scales the
envelope, so it needs an Env Amount other than 0.

**An LFO on Mode, step by step:**

1. Add an **LFO** to the Semla device in Bitwig.
2. Click the LFO's mapping button.
3. Drag on **Mode** among the device's parameters in Bitwig, to set how far the LFO moves it. Click the
   mapping button again when you are done.
4. Set Mode itself to the middle, **0.5** (Notch), so that the LFO swings both ways: toward low-pass and
   toward high-pass. With BP on, Mode does nothing.

---

## 5 Pairing Semla with a synth

**The synth supplies the oscillators, Semla does the filtering.** Semla comes right after the synth on an
instrument track, so that it gets the notes too (see [The filter envelope](#the-filter-envelope)).

### Setting up the synth

- **The filter's cutoff fully open, resonance 0.** Otherwise the sound is filtered twice.
- **The filter's keytrack 0.** Semla's [Keytrack](#keytrack-note-priority-and-glide) does that; the synth's
  could close its own filter on low notes.
- **No envelope and no LFO on the synth's filter:** they would work against Semla's.
- **The high-pass filter off,** if it has one. Semla has its own: [Mode](#mode-and-bp).
- **The synth's own effects off** (delay, chorus, phaser). Use the same kinds in Bitwig, **after** Semla: before
  it, the echoes go through Semla's filter envelope.
- **Velocity on the VCA** (the synth's volume), if Bitwig's Audio Sidechain is to follow how hard you
  play. With Semla's trigger Audio it decides whether a soft note reaches Threshold; the envelope it starts is as
  large for every hit. For an envelope that follows how hard you play, use the trigger Note and Semla's Velocity.

### The order of the effects

| Order | What you get |
|-------|--------------|
| Synth → Semla → effects | The classic one: every note is filtered, and the echoes ring on freely |
| Synth (with effects) → Semla | The echoes are filtered too, and "pumped" by the filter at every new note |

Neither is wrong, but the second should be a choice.

### Chords

Semla is one filter for all the voices (paraphonic), so a chord opens and closes as one sound. With Keytrack
up, set **Note Priority** to **Low**: hold a D and add the A above it, and the cutoff stays with the D. The
whole example, with Last and High too, is in
[Keytrack, Note Priority and Glide](#keytrack-note-priority-and-glide).

### Matching the glides

Set the synth's glide (portamento) and Semla's **Glide** so that the pitch and the filter arrive together, with
Keytrack at 100 %.

- The synth's scale is often not in milliseconds: match them **by ear**. Play two notes far apart, over and
  over, and turn one of the glides until you hear one movement.
- Semla takes as long for every interval. Some synths take longer for a wide one: then match them at
  the intervals you play.
- Some synths have a second glide for oscillator 2, such as Diva's **Glide 2**, which lets the oscillators glide at
  different rates, for an analog, floating glide. Match Semla's Glide to the synth's main glide; the second is
  a spice. If the oscillators arrive far apart in time, Semla's Glide can be set halfway between them.
- To glide only when you tie the notes, set **legato in both**: the synth's glide, and Semla's **Glide:
  Legato**. The recipe [Legato glide](#legato-glide-test-and-sound) is a good place to try it.

### Saturation in two stages

The synth's own drive or feedback saturates *before* the filter, and Semla's **Drive** *in* it. They add up, so
turn one down when you turn the other up. An example is the **Feedback** in u-he Diva, which leads the
filter's output back to its input, like the trick of patching a Minimoog's output into its own input: up to about
half works well together with Semla. (What Drive does: [Levels](#7-levels-drive-output-and-the-protection).)

### Two chains to start from

**u-he Diva → Semla → Bitwig Phaser+ → TAL-Dub-X**

- Diva: the filter open, Feedback up to about half, the glide matched with Semla's, its own effects off.
- The phaser and the delay come after the filter, so the echoes ring on when Semla closes.

**TAL-J-8 → Semla → Zebrify**

- Semla, as a "Pad SEM": **OTA**, Mode about 0.3 (between low-pass and notch), Drive about 10 dB, Resonance about
  0.7.
- If you don't open the synth's own filter all the way, you get two filter characters in series, such as the Jupiter's
  24 dB and the SEM's 12 dB. That breaks the checklist above, and is fine as a deliberate choice.

### If it doesn't sound right

| What you hear | Why, and what to do |
|---------------|---------------------|
| The filter still sounds like the synth's | The synth's filter isn't fully open, or something moves it: go through the list above |
| The echoes are cut off | The effects are before Semla: move them after it |
| The cutoff jumps with chords | Keytrack follows the latest note: Note Priority Low |
| The filter and the pitch glide differently | The glide times don't match, or only one of them is on legato |

More in [Tips & troubleshooting](#12-tips--troubleshooting).

---

## 6 The filter: two models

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

## 7 Levels: Drive, Output and the protection

The signal goes: input → **Drive** → (+ noise) → filter → (Drive taken off again) → **Low Cut** → **Tone** → **Mix** with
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

### Output level and the safety limiter

**Keep Semla's peaks below about +6 dBFS, and get more volume after Semla instead:** with the track's fader in the host, or in
Bitwig with a Tool device after Semla.

Above +6 dBFS the protection rounds the peaks off, and that is a saturation too, with harmonics of its own. It comes last,
after the oversampling, so those of its harmonics that are too high fold back as tones that don't belong to the sound
(aliasing), **also at 4×**. Below +6 dBFS it does nothing at all.

- An example from use: the preset Bass SEM Goth sounded better with Output at +6 dB and the fader in Bitwig higher than with Output at
  +12 dB.
- Turning Output down doesn't change the filter's own character: that is set before it, by Drive, Character and Resonance.

What it looks like when measured: [A real bass sound](#a-real-bass-sound-bass-sem-goth), in [Measured with an independent
analyzer](#measured-with-an-independent-analyzer).

---

## 8 Oversampling and latency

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

**2× or 4×?** 2× is enough for bass, pads and dark sounds; 4× is for bright sounds with a lot of Drive, and for the export: see
[Which oversampling to choose](#which-oversampling-to-choose), with measurements.

**1× is for Clean only.** It keeps 0.1's sound and has no delay. The OTA model always runs at
2× at least: at 1× it isn't exact near the top of the range with a hot signal (its 4 steps don't
always solve its equation fully above ~10 kHz). With OTA chosen, the 1× button is dimmed and 2×
is lit; a project or the host can still set 1×, and OTA then runs at 2× (with 2×'s delay), while
Clean runs at 1×. So at 1× **a change of model changes the delay** (0 ↔ 69 samples): the filter
starts again at the new rate instead of crossfading. Set the model before playing there.

---

## 9 How Semla works

What happens to the sound inside Semla, drawn as blocks, for someone who knows circuits better
than code. The numbers are in the chapters above; this is how the parts fit together.

### The signal path

![Semla's signal flow: In, Drive, noise added, oversampling up, the filter core with its cutoff moved by Cutoff Fine, the envelope, Keytrack, Vintage and the sequencer, Mode and BP, Low Cut and Tone, oversampling down, Drive taken off, Mix with the delayed dry signal, Output, protection, Out](images/signalflode.svg)

1. **Drive** multiplies the input by 0 to +24 dB (gliding over 20 ms).
2. **Noise** is added there: a generator per channel, scaled by the input's envelope (Follow) or
   constant (Free). At 0 % nothing is added.
3. **Oversampling up** (at 2× and 4×) puts new samples between the old ones with a linear-phase
   low-pass (a half-band FIR filter: 139 taps from 1× to 2×, then 29 more from 2× to 4×). At 1×
   (Clean only; OTA runs at 2× at least) it is a straight wire.
4. **The filter core** (below), Clean or OTA, runs at that higher rate and gives three outputs
   at once: high-pass, band-pass and low-pass. **The envelope and Keytrack** move its cutoff, by
   octaves, at every sample, delayed as much as the sound is on its way there, so a note opens the
   filter for the very sample it came with. **Cutoff Fine** adds its cents, and **Vintage** its octaves there too, different left and
   right, and makes each side's resonance and Character a little other than the knobs say. **The sequencer** can start
   the envelope (Gate), and adds its Cutoff row's octaves.
5. **Mode and BP** mix those three into one, still at the high rate (below). The sequencer's Mode
   row takes the knob's place there.
   **Low Cut** comes next, at the same high rate: a plain high-pass that doesn't saturate; at 20 Hz it is a straight wire.
   Then **Tone**: one OTA low-pass (12 dB) or two in a row (24 dB), as the OTA core below
   but without resonance; or, with the model Ladder, four one-pole stages in a row with the last one fed back to the first.
   Drive is taken off before it and put back after. At 20 kHz it is a straight wire.
6. **Oversampling down** low-passes again and keeps every second (or fourth) sample. The two
   filters delay the sound by **0, 69 or 76 samples** (1×, 2×, 4×) at the host's sample rate,
   the same at every frequency; Semla tells the host, which compensates.
   With **Asymmetry** over 0 % the filter core saturates unevenly, and a high-pass at 3 Hz takes away the DC of that here; at 0 %
   it is a straight wire.
7. **÷ Drive:** what Drive added is taken off, so Drive changes how hard the filter is driven,
   not how loud the result is. This is the wet signal.
8. **Mix** adds the dry signal: the input from before Drive, through a delay line of the same 0,
   69 or 76 samples, so that the two are in phase. The sum is (1 − Mix)·dry + Mix·wet.
9. **Output** sets the level of the sum.
10. **The protection** passes everything up to **+6 dBFS** untouched and bends what is above
   along a tanh curve (starting with the same slope, so there is no corner) toward **+9 dBFS**,
   which it never reaches.

Left and right each have their own filter and their own noise, with the same settings (but for
Vintage's small differences).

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

## 10 Measuring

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
| `--fine` | −100–100 cents (Cutoff Fine) | 0 |
| `--resonance` | 0–1 (the knob's) | 0 |
| `--model` | `clean`, `ota` | `ota` |
| `--drive` | 0–24 dB | 0 |
| `--output` | −12–12 dB | 0 |
| `--character` | 1–3 | 2 |
| `--asymmetry` | 0–100 % | 0 |
| `--lowcut` | 20–1000 Hz (20: none) | 20 |
| `--tone` | 200–20000 Hz (20000: none) | 20000 |
| `--slope` | `12`, `24` | `12` |
| `--tone-model` | `clean`, `ladder` | `clean` |
| `--tone-res` | 0–1 | 0 |
| `--bass-comp` | 0–100 % | 0 |
| `--mix` | 0–100 % | 100 |
| `--noise` | 0–100 % | 0 |
| `--noise-mode` | `follow`, `free` | `follow` |
| `--oversample` | `1`, `2`, `4` (OTA: `1` runs at 2×) | `2` |
| `--level` | dBFS of the test sines | −12 |
| `--note` | `C3` (= 60), `F#2`, `Bb4` or a number: play a note, below; several with commas between | |
| `--velocity` | the note's, 1–127 | 100 |
| `--gate` | how long it is held, ms | 500 |
| `--attack`, `--decay`, `--release` | ms | 1, 300, 300 |
| `--hold` | ms | 0 |
| `--sustain` | 0–100 % | 20 |
| `--env-amount` | −8–8 octaves | 0 |
| `--env-velocity`, `--keytrack` | 0–100 % | 0 |
| `--priority` | `last`, `low`, `high` | `last` |
| `--glide` | 0–1000 ms | 0 |
| `--glide-mode` | `always`, `legato` | `always` |
| `--vintage` | 0–100 % | 0 |
| `--pattern` | the sequencer's steps, below | |
| `--bpm`, `--start` | the tempo, 1–999; where the song starts, in quarter notes | 120, 0 |
| `--rate` | `1/4`, `1/8`, `1/8T`, `1/16`, `1/16T`, `1/32` | `1/16` |
| `--swing` | 50–75 % | 50 |
| `--gate-length` | 10–100 % | 50 |
| `--cutoff-depth`, `--mode-depth` | 0–100 % | 100 |
| `--smooth` | 0–100 % | 0 |
| `--seed` | which unit, 0–4294967295 | 1 |
| `--fs` | sample rate, Hz | 48000 |

The table: the small-signal response (the filter, Low Cut, Tone and Mix, at the rate it runs at, measured by FFT
of its impulse response), next to the theory (what the RESPONSE panel draws), and the response at `--level` through everything (Drive, oversampling, Output, the
protection), a sine per frequency. Under it the THD of a 220 Hz sine at `--level`, at Drive 0,
6, 12 and 24 dB. With `--noise` there is also the noise's level at the filter's input, at the
output with no input, and at the output beside the sine (the response at `--level` and the THD
then have the noise in them).

With `--note` it prints the envelope instead: a note through the engine, with the stage, the level,
the octaves and the cutoff over time, a line at every change of stage; and then the response with the
note held at Sustain, next to the theory at that cutoff:

```
cargo run --release --bin measure -- --note C4 --velocity 100 --fc 200 --env-amount 4 --sustain 10
```

With several notes each is played a `--gate` after the one before, and then they are let go in the same
order, a `--gate` apart; the table shows the note Keytrack follows. D3 held, A3 added:

```
cargo run --release --bin measure -- --note D3,A3 --gate 200 --fc 500 --keytrack 100 --priority low --glide 50
```

A `-` among the notes is a pause: all of them are let go of there. Two notes tied, a pause, and a third:

```
cargo run --release --bin measure -- --note D3,A3,-,D4 --gate 100 --fc 500 --keytrack 100 --glide 200 --glide-mode legato
```

With `--pattern` it prints the sequencer: one turn of the pattern with the host playing, and then the host
stopped, with the step, the gate, the envelope, the octaves, the cutoff and Mode over time. The steps are
written with spaces between, at most 16 (Length is their number): `x` with a gate or `-` without, then, if
wanted, octaves with their sign and `m` with a Mode. With any gate the trigger is Seq:

```
cargo run --release --bin measure -- --pattern "x+1 - x-0.5m1 -m0.25" --bpm 174 --fc 500 --env-amount 2
```

### Measured with an independent analyzer

Semla's own tests measure it from the inside, with code that knows how it is built. The measurements here are
a check from the outside, with another tool: **Examer**, a free, independent third-party analyzer plugin, which
loads the finished Semla plugin, sends test signals through it and looks at what comes out. All of them: the OTA model,
test signals at −3 dBFS (where nothing else is said), the left channel, and a host at 48 kHz (the sweeps end at 24 kHz, half of that).

**No notes are sent**, so the envelope isn't in any of the measurements, however Env Amount is set, and Keytrack stands
still at C3. What is measured is the filter where the Cutoff knob stands.

| Measurement | Drive | Oversampling | Result |
|---|---|---|---|
| THD, 1 kHz, the filter practically open | 0 dB | 2× | **−103.6 dB** (0.00066 %) |
| THD, 1 kHz, a notch at about 270 Hz, Resonance 0.60 | 0 dB | 2× | **−61.2 dB** (0.088 %) |
| THD, 1 kHz, near the notch and Low Cut, Character 3 | 13 dB | 2× | **−27.4 dB** (4.29 %) |
| THD, 100 Hz, the bass preset Bass SEM Goth | 15.6 dB | 4× | **−37.4 dB** (1.38 %) |
| Aliasing, exponential sweep | 0 dB | 2× | **−86.7 dB** |
| Aliasing, linear sweep | 0 dB | 2× | **−67.8 dB** |
| Aliasing, exponential sweep | 12 dB | 2× | **−38.1 dB** |
| Aliasing, exponential sweep | 12 dB | 4× | **−72.9 dB** |
| Aliasing, exponential sweep, Bass SEM Goth, Output +12 dB | 15.6 dB | 4× | **−61.3 dB** |
| The same, Output +6 dB | 15.6 dB | 4× | **−67.3 dB** |
| The same, Output +6 dB, at −30 dBFS in | 15.6 dB | 4× | **−120.1 dB** |

The percentages are Examer's THD+N: the harmonics and the noise together. The aliasing figures are what Examer sums up each sweep to. Compare them with each other, not with the ones in
[Oversampling and latency](#8-oversampling-and-latency), which are for a single 5 kHz tone and other settings.

#### Purity (Drive 0)

**THD**, total harmonic distortion, is how strong the harmonics are that weren't in the sound going in,
compared with its fundamental. The test sends in a pure 1 kHz tone: every other peak in the picture is
something Semla has added.

![THD at Drive 0: a tall peak at 1 kHz, a small one at 3 kHz, nothing else above the noise floor](images/measurements/thd-drive0.png)

*THD at 1 kHz with Drive 0 dB and the filter practically open: −103.6 dB (0.00066 %).*

Look for: the one small peak at 3 kHz, about 100 dB below the tone. That is all there is. (The settings,
approximately: Mode 0 (LP), a high Cutoff, a low Resonance, Low Cut and Tone off, 2×.)

![THD at Resonance 0.60: peaks at 1, 3, 5 and 7 kHz, each much lower than the one before](images/measurements/thd-default.png)

*The same test with Drive still at 0 dB, but Cutoff 273.5 Hz, Resonance 0.60 and Mode 0.35: −61.2 dB (0.088 %).*

Look for: 3 kHz, about 60 dB below the tone, then 5 kHz and 7 kHz far below that, and nothing at 2, 4 and 6 kHz. This is
the OTA model's own saturation, with a loud signal and some resonance: the integrators have to work although Drive is at
0. The tone itself passes, well above the notch.

![Semla's window with the settings of that test](images/measurements/settings-default.png)

*The settings of that test: Cutoff 273.5 Hz, Resonance 0.60, Mode 0.35, Low Cut and Tone off, Drive 0 dB, Character
2.00, OTA, 2×.*

Look for: the notch in the RESPONSE curve, at approximately 270 Hz.

**Clean until you ask for something else.** Without Drive, and with the sound far below Cutoff, Semla is
practically transparent. The character comes with Drive, with Resonance, or when the sound is near Cutoff or above it,
where the filter's integrators have to work.

#### Character

![THD with Drive 13 dB: peaks at 1, 3, 5, 7, 9, 11 and 13 kHz, each lower than the one before](images/measurements/thd-character.png)

*THD at 1 kHz with Drive 13 dB, Character 3 and the filter closed round the tone: −27.4 dB (4.29 %).*

Look for: the harmonics at 3, 5, 7, 9, 11 and 13 kHz, falling evenly, and the empty places at 2, 4 and 6 kHz.

![Semla's window with the settings of that test](images/measurements/settings-character.png)

*The settings of that test: Cutoff 557 Hz, Resonance 0.49, Mode 0.09, Low Cut 1 kHz, Tone 2.6 kHz (Clean, 24
dB), Drive 13 dB, Character 3.00, OTA, 2×.*

Look for: the dip in the RESPONSE curve, just above 1 kHz, where the test tone is.

> **Don't read 4.29 % as the saturation alone.** The test tone is close to the notch and at Low Cut's corner,
> so the filter takes the fundamental down a lot: by about 20 dB for small signals and 30 dB at this level,
> says Semla's own `measure`, and the picture agrees. The harmonics land where the filter lets more through.
> THD compares the two, so the figure is blown up: it describes the *filter's shape and the saturation
> together*. The same goes for every THD figure of a filter. It depends on where the test tone is, so compare
> two only when the tone and the filter are the same.

**Why only odd harmonics?** Semla saturates with a tanh curve, as an OTA does in theory, and that curve is
symmetric: it rounds off the upper and the lower half of the wave exactly alike. A symmetric curve can only
make odd harmonics (3, 5, 7 …). Even ones (2, 4, 6 …) need a difference between the halves, which real
circuits always have a little of, and the model has none.

#### Aliasing and oversampling

Saturation makes harmonics, and a digital system has a highest frequency it can hold: half its sample rate. A
harmonic above that isn't lost but **folded back**, mirrored, and comes out as a tone lower down that has
nothing to do with the note. That is **aliasing**.

A sweep shows it well. A tone goes from 0 to 24 kHz, with time to the right, frequency upward and level as
color. The strongest line is the tone, and lines that rise faster beside it are its harmonics, as they should
be. **Lines that turn round at the top and go down again while the tone goes up are aliasing.**

![Exponential sweep at Drive 0: the tone and a faint third harmonic](images/measurements/sweep-exp-drive0.png)

*Exponential sweep, Drive 0 dB: aliasing −86.7 dB.*

Look for: the tone and its faint third harmonic, and practically nothing that turns back.

![Linear sweep at Drive 0: the tone, the third harmonic, and a barely visible V to the right](images/measurements/sweep-lin-drive0.png)

*Linear sweep, Drive 0 dB: aliasing −67.8 dB, the worst case.*

Look for: the barely visible V at 36–44 seconds, and the short line at the far right: the same Semla, tested
harder.

![Exponential sweep at Drive 12 dB and 2×: lines from the top down to 0 Hz and up again, to the right](images/measurements/sweep-exp-drive12-2x.png)

*Exponential sweep, Drive 12 dB, 2×: aliasing −38.1 dB.*

Look for: the lines to the right that fall steeply from the top to 0 Hz and rise again: folded harmonics.

![Exponential sweep at Drive 12 dB and 4×: the same harmonics, without the folded lines](images/measurements/sweep-exp-drive12-4x.png)

*The same sweep at 4×: aliasing −72.9 dB, about 35 dB better.*

Look for: the same harmonics, which are the saturation and are meant to be there, but the folded lines are
gone.

(The settings of the sweeps besides Drive and the oversampling weren't noted: approximately the open filter of
the first THD test.)

**Without Drive, only the very highest tones fold.** At 2×, with the filter open, nothing worth mentioning folds until the
fundamental is above approximately 16 kHz.

**With Drive, still only the highest notes.** At 2× (in a 48 kHz project) the filter runs at 96 kHz and has room for
harmonics up to 48 kHz. The fundamental has to be very high before they come back down into what you hear: the
clear line in the sweep is the fifth harmonic, from **about 14 kHz**, and a much weaker one is the seventh,
from about 10 kHz. The third passes 48 kHz when the tone passes 16 kHz, but its mirror image lands above 24
kHz, where the filter on the way down takes it away, all but a trace at the very top. Few notes have a
fundamental up there. What can be there is the overtones of a bright sound, and they are saturated, too.
(Apart from that there is a short, faint tail where a harmonic has just passed 24 kHz, at 2× and at 4×: the
filter on the way down needs a little room to close.)

**Why is the linear sweep worse?** It spends the same time on every kHz, so a third of it is above 16 kHz,
where the folding is. The exponential sweep spends the same time on every octave, as music is spread, and only
the last few seconds up there. The same Semla, but more of the measurement is in the worst place.

#### A real bass sound (Bass SEM Goth)

The tests so far each turn one thing up. This is a whole preset for a bass, as it is played, carried over from Bitwig to Examer
with [Copy settings and Paste settings](#copying-settings-between-instances-and-programs).

![Semla's window with the preset Bass SEM Goth](images/measurements/settings-bass-sem-goth.png)

*Cutoff 420.9 Hz, Resonance 0.57, Mode 0.51, Low Cut 25.3 Hz, Tone 18.8 kHz (Ladder, Tone Res 0.12, Bass Comp 39 %), Drive
15.6 dB, Noise 1 % (Follow), Character 1.59, Vintage 35 %, Mix 100 %, Output 12.0 dB, OTA, 4×.*

Look for: the notch in the RESPONSE curve, close to Cutoff, and **Output at 12 dB**, which matters below. Env Amount is
4.76 oct and Keytrack 52 %, but without notes neither moves anything here: played, the notch sweeps.

![THD at 100 Hz: a long comb of odd harmonics, falling toward 20 kHz](images/measurements/thd-bass-sem-goth.png)

*THD at 100 Hz: −37.4 dB (1.38 %).*

Look for: the long comb of odd harmonics, 300, 500, 700 Hz and on up, sinking into the floor on the way to 20 kHz. It is what
makes the bass heard in small speakers too.

- **Measure a bass at 100 Hz, not at 1 kHz.** The figure depends on where the test tone is in the filter, and 1 kHz is above the
  notes a bass plays. At 100 Hz the tone is where the notes are, and the harmonics land where you hear them.
- **The wide skirts round the peaks, and the floor at about −158 dBFS**, are likely Vintage: its slow drift moves the tone a
  little while it is measured, which an analyzer sees as energy beside it. With the same settings, Semla's own engine
  gives skirts of that shape and size with Vintage at 35 %, and none at 0 %. Noise at 1 % is likely too weak to be seen here.

The same exponential sweep twice, at 4×, with only Output changed:

| Output +12 dB: aliasing −61.3 dB | Output +6 dB: aliasing −67.3 dB |
|---|---|
| ![Exponential sweep at Output +12 dB: many odd harmonics, and lines that turn down from the top and cross each other](images/measurements/sweep-bass-sem-goth.png) | ![Exponential sweep at Output +6 dB: the harmonics, without the crossing lines](images/measurements/sweep-bass-sem-goth-output6.png) |

Look for: to the left, the lines that turn at the top and go down again, crossing each other, from about 29 seconds. To the right they are
gone, all but short tails at the top and faint traces at the far right, while the odd harmonics that Drive makes are still there. (The
faintest ones, at the top left, went too: likely they were the protection's.)

**It is far above a bass** also at +12 dB: the tone is at approximately 1.5 kHz when the first, faint lines turn, and at several kHz
for the strong ones. A bass's notes are at approximately 40–200 Hz, and down there, there is nothing to see of it.

**Why do they fold at 4×?** They turn already at 24 kHz, which the oversampled filter's harmonics don't. They are [the
protection's](#output-level-and-the-safety-limiter): at Output +12 dB the tone comes out above +6 dBFS, where the protection rounds
the peaks off, after the oversampling. At +6 dB it stays below, and the lines are gone. So **turn Output down**: more
oversampling doesn't help there. The THD at 100 Hz stays the same.

**Two ways to put a figure on it.** Examer's are for the whole sweep, where the worst places decide, and some of those, near the very
top, are the same with both settings: 6 dB better. Semla's own engine, with one steady tone at 5 kHz, gives about −57 dB at Output
+12 dB and −88 dB at +6 dB (at 4×; at 2× it is −58 dB at +12 dB): about 31 dB better, at a place where the protection was nearly all there
was. They measure different things, so the figures can't be compared, but they point the same way.

#### The filter reacts to level

A frequency response is usually drawn as one curve. A filter that saturates has one for every level. In Bass SEM Goth the
notch is close to Cutoff, 421 Hz, for quiet sounds, and moves down when the sound gets louder:

![Frequency response at −30 dBFS: a deep, narrow notch just above 400 Hz](images/measurements/linear-bass-sem-goth-quiet.png)

*Frequency response at −30 dBFS in, Output 12 dB: the notch is at approximately 416 Hz.*

Look for: the deep notch, off the bottom of the picture, and the smooth curve on both sides of it. This is what the RESPONSE
panel shows.

![Frequency response at −3 dBFS: the notch is shallower and below 200 Hz, with small ripples round it](images/measurements/linear-bass-sem-goth-hot.png)

*The same at −3 dBFS in: the notch is at approximately 171 Hz.*

Look for: the notch, more than an octave further down and much shallower (the scale to the left is another), and the small
ripples round it. The rest of the curve is where it was.

Semla's own engine gives practically the same, and the levels between:

| Level in | Semla's engine | Examer |
|---|---|---|
| −30 dBFS | **414 Hz** | approximately 416 Hz |
| −18 dBFS | 388 Hz | |
| −12 dBFS | 326 Hz | |
| −6 dBFS | 218 Hz | |
| −3 dBFS | **166 Hz**, about 1.3 octaves lower | approximately 171 Hz |

(The engine's figures are for one steady tone at a time, with the preset's settings but Vintage and Noise at 0 %: the
frequency where the least of the tone comes through. Examer's are read from the pictures.)

Why it moves:

- **It is the OTA model's saturation.** When the integrators can't keep up with a loud signal, the filter acts as if its cutoff were
  lower.
- **Character sets how much the filter reacts to level:** the lower, the more. The preset has 1.59; with Character 3 the notch is at
  266 Hz at −3 dBFS, instead of 166 Hz. **Drive** sets how loud the sound is when it gets to the filter: with Drive at 0 dB
  instead of 15.6, the notch is at 392 Hz, and has hardly moved. (Both from Semla's engine.)
- **It isn't [the protection](#7-levels-drive-output-and-the-protection).** With Output at −12, 0 or 12 dB the notch is at the same
  frequencies in Semla's engine, and at 0 dB nothing comes near +6 dBFS, where the protection begins.

**The harmonics depend on the level too.** At −30 dBFS there is practically no saturation, and so hardly any harmonics, and nothing to fold:

![Exponential sweep at −30 dBFS: the tone, and one very faint harmonic](images/measurements/sweep-bass-sem-goth-quiet.png)

*Exponential sweep at −30 dBFS in, Output +6 dB: aliasing −120.1 dB.*

Look for: the tone, one very faint harmonic beside it, and nothing else. Compare with the same preset and the same Output at −3 dBFS in, to
the right in [A real bass sound](#a-real-bass-sound-bass-sem-goth): −67.3 dB. Only the level is different.

**What it means for the sound:** analog filters react to level in the same way. Loud notes get another tone color than quiet ones,
not just more volume, and a note changes color as it dies away: here, the notch slides up toward Cutoff. So how hard you play, and
the synth's own volume envelope, shape the sound too. For more of it, turn Drive up or Character down; for less, the other way.

**The RESPONSE panel shows the low-level response**, as it says in its corner: where the filter is for quiet sounds. Loud ones are
filtered as if the curve were further to the left. That isn't an error in the panel: there is no single curve to draw.

**The small ripples** at −3 dBFS, at approximately 120–200 Hz, are likely the measurement's and not the filter's. A linear measurement
takes for granted that what comes out is the same sound, only stronger or weaker at each frequency; the harmonics that saturation
adds break that. At −30 dBFS, where there is hardly any saturation, there are none. To see the filter itself, measure at about
that level.

#### Which oversampling to choose

| For | Choose | Because |
|---|---|---|
| Bass, pads, dark sounds, little Drive | **2×** | Little or nothing is high enough to fold, and without Drive the harmonics are weak (−86.7 dB) |
| Bright leads, a lot of treble, a lot of Drive | **4×** | Strong harmonics high up: −72.9 dB instead of −38.1 dB at Drive 12 dB |
| The final mix, export | **4×**, if the computer can take it | The CPU use matters less there |

Change it with the playback stopped: the delay changes with it (see [Oversampling and
latency](#8-oversampling-and-latency)).

---

## 11 Help tips and language

With **?** lit, resting the pointer on a control for a moment shows what it does and how it is
used. Click **?** to turn the tips off or on.

**EN / SV** switches between English and Swedish. Both settings are for every instance, and are
kept for the next time in the settings file, `~/.config/semla/config.json`.

Parameter names stay in English, as the host shows them (the model Clean is "Ren" in the
Swedish window).

---

## 12 Tips & troubleshooting

**The plugin doesn't show up in Bitwig.** Check that `Semla.clap` is in `~/.clap/` and rescan
plugins or restart Bitwig.

**It doesn't sound right after a synth.** See [Pairing Semla with a synth](#if-it-doesnt-sound-right).

**The scope is still.** It shows what passes through the plugin: start playback (Bitwig stops
processing a device on a silent track after a while).

**The pitch shows –.** The input is silent, noise, or has no clear fundamental (a chord, say),
or it is outside 20 Hz–4 kHz.

**Noise doesn't sound.** In Follow it is silent when the input is: choose Free. With a low Cutoff
or a lot of Drive little of it is left; at Mix 0 % none.

**The envelope does nothing.** Env Amount is 0 in a new instance: turn it up. If the dot in the graph
doesn't move either, the notes don't arrive (Semla must be on an instrument track, after the
instrument) or, with the trigger Audio, the sound doesn't reach Threshold.

**The sequencer doesn't move.** It plays only with Seq on and the host playing. If the frame moves but the
gates do nothing, the envelope's trigger isn't Seq, or Env Amount is 0; if the Mode row does nothing, BP
is on or Mode Depth is 0.

**Notes don't start the envelope any more.** The trigger is Seq (or Audio): choose Note.

**The filter opens only partly.** The cutoff stops at 20 kHz: with a high Cutoff there isn't room for
many octaves up. And with Velocity up, soft notes open it less.

**The cutoff jumps when I play chords.** That is Keytrack, which follows the latest note: choose Note
Priority Low, or give it some Glide.

**Keytrack does nothing.** No notes come (Semla must be on an instrument track, after the instrument), or they
are all C3. If it is dimmed, with the trigger Audio or Seq, the project or the preset is from before 0.10.1, and
keeps Keytrack to the trigger Note so that it sounds as it did: click **Follow notes in all
modes** ([more](#upgrading-old-projects-and-presets)).

**Some notes glide and others don't.** Glide is on Legato: only notes that overlap glide. Choose Always, or
play with more or less overlap.

**Left and right sound different.** That is Vintage; at 0 % they are the same. If they are too far
apart for you, press New unit until they aren't, or turn it down.

**Slope, Ladder or Tone Res does nothing.** Tone is at 20 kHz, where it isn't there. Turn it down.

**Slope is dimmed.** Tone's model is Ladder, which always falls by 24 dB. **Tone Res and Bass Comp are dimmed** with Clean:
choose Ladder.

**The sound is thin although Mode is at LP.** Low Cut is turned up: double-click it. Or Tone's Ladder has much Tone Res:
turn Bass Comp up.

**The sound is dull although Cutoff is high.** Tone is turned down: double-click it.

**I pressed New unit and Bitwig doesn't ask to save.** The host isn't told that the unit changed, as it
is no parameter. It is saved whenever the project is: save it yourself.

**Paste settings says that there are no Semla settings in the clipboard.** Something else has been copied since, or Semla's
window that you copied from was closed (on Linux the text can go with it). Copy again, and leave that window open until you
have pasted.

**The resonance disappears when I turn Drive up (OTA).** That is the OTA model: at high levels
the saturation holds the peak down. Less Drive (or a quieter input) lets it ring.

**A click when changing Oversampling.** The filter starts again at the new rate, and the delay
changes; set it before playing. The same at 1× when switching between Clean and OTA (OTA runs at
2×).

---

## 13 Quick reference

| Where | Action | Effect |
|-------|--------|--------|
| Knob | Drag up / down | Change the value |
| Knob | Shift+drag | The same, 10 times finer |
| Cutoff Fine (the small knob) | Drag, or as any knob | Tune the cutoff by up to ±100 cents |
| Fine (under Cutoff) | Click | Every drag on Cutoff and Cutoff Fine 10 times finer, on / off (no more with Shift) |
| Knob | Mouse wheel | One step |
| Knob | Double-click | Reset (Cutoff 1 kHz, Cutoff Fine 0, Resonance 0, Mode LP, Low Cut 20 Hz, Tone 20 kHz, Tone Res 0, Bass Comp 0 %, Noise 0 %, Drive 0 dB, Character 2, Mix 100 %, Output 0 dB, Attack 1 ms, Hold 0, Decay 300 ms, Sustain 20 %, Release 300 ms, Env Amount 0, Velocity 0 %, Keytrack 0 %, Glide 0, Threshold −24 dB, Asymmetry 0 %, Vintage 0 %, Length 16, Swing 50 %, Gate Length 50 %, Cutoff Depth and Mode Depth 100 %, Smooth 0 %) |
| Knob, or the value under it | Alt+click the knob, or double-click the value | Type a value in: `250`, `1,2 kHz`, `-3 dB`, `50 %` (Enter or a click elsewhere: set it; Esc: leave it) |
| Copy settings | Click | All the settings to the clipboard, as text (keep the window open until you have pasted) |
| Paste settings | Click | Everything as in the copied settings, also from another program or an older Semla |
| New unit | Click | Another unit for Vintage (other differences and drift; can't be undone) |
| BP | Click | Band-pass on / off |
| Clean / Ladder (under Tone) | Click | Which low-pass Tone is: gentle, or resonant |
| 12 dB / 24 dB | Click | How steeply Tone falls (only Clean) |
| Follow / Free | Click | The noise follows the input, or is constant |
| SEQ ▸ / ◂ SEQ | Click | Unfold the sequencer to the right, or fold it in |
| Seq (in SEQUENCER) | Click | The sequencer on / off |
| 1/4 … 1/32 | Click | The sequencer's Rate |
| Gate step | Click, or drag over several | Light or put out |
| Cutoff or Mode step | Drag up / down, or across the steps | Draw the row |
| Cutoff or Mode step | Double-click | Take it back (0, –) |
| Clear / Random | Click | Empty the row, or fill it at random (can't be undone) |
| Note / Audio / Seq | Click | What starts the envelope (Keytrack follows the notes with all three) |
| Env Legato | Click | Overlapping notes don't start the envelope again |
| Follow notes in all modes (only in old projects and presets) | Click | Keytrack, Note Priority and Glide with every trigger; then the button is gone (can't be undone: save afterwards) |
| Glide: Always / Legato | Click | Every note glides, or only overlapping ones |
| Last / Low / High | Click | Which of the held notes Keytrack follows |
| Clean / OTA (under Model) | Click | The filter's model |
| 1× / 2× / 4× | Click | The oversampling (and the delay); 1× only in Clean |
| **?** | Click | Help tips on / off |
| **EN / SV** | Click | Language |

---

## Appendix: Technical reference (for DSP developers)

Everything here is taken from the source (`src/filter.rs`, `src/ota.rs`, `src/low_cut.rs`, `src/tone.rs`, `src/ladder.rs`, `src/engine.rs`,
`src/noise.rs`, `src/envelope.rs`, `src/vintage.rs`, `src/sequencer.rs`, `src/oversampling.rs`, `src/lib.rs`, `src/state.rs`) and the test suite. Notation: *fs* is the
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

**Asymmetry** (0–1, times `engine::MAX_ASYMMETRY` = 0.2: β), in both models. The curve is a shifted tanh, divided by its slope at 0:

```
(tanh(u + b) − tanh(b)) / (1 − tanh²(b))  =  t / (1 + β·t)        t = tanh(u), β = tanh(b)
slope: (1 − t²) / (1 + β·t)²              near 0: u − β·u² + …
```

- The slope at 0 is 1, so small signals, the cutoff and the RESPONSE curve are the same, and 0 stays 0: silence stays silence.
  At β = 0 the samples are those of the plain tanh.
- *OTA:* H·tanh(v/H) becomes H·t/(1 + β·t) with t = tanh(v/H), at both integrators. It goes from −H/(1 − β) to H/(1 + β) and still
  rises everywhere, so F' ≥ 1, the root is unique and the bracket is [s₁ − g·H/(1 − β), s₁ + g·H/(1 + β)]. The first guess and
  Newton's derivative use the slope above.
- *Clean:* s ← t/(1 + β'·t) with t = tanh(s), β' = β·2g/(1 + 2g). The states are squashed once per sample, however little
  the cutoff moves them in it; without the factor β's push would be far too strong at low cutoffs and depend on the sample rate.
- *DC* (`DcBlock` in `engine.rs`): a one-pole TPT high-pass at 3 Hz (`DC_BLOCK_HZ`) in the wet signal, at the host's rate, after
  Low Cut, Tone and the oversampling down. It runs only while Asymmetry isn't 0 and fades in and out over 20 ms.

### A.4 Drive, noise, Mix, Output, protection

Per frame at the host's rate (`Engine::process`):

```
u   = x · D                                  D = 10^(drive_dB/20),  drive 0…+24 dB
v   = down( D · tone( lowcut( filter( up(u + n) ) ) / D ) )   n: the noise (below), nothing added when its gain is 0;
                                             lowcut, tone: A.12; at 20 Hz and at 20 kHz not there (nor the two D's)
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
| Cutoff Fine | 20 ms (`CUTOFF_SMOOTHING_SECONDS`) | linear in octaves (the same equal ratios) | filter rate |
| Low Cut, Tone | 20 ms (as the cutoff) | equal ratios per sample (log Hz) | filter rate |
| Tone Res (as k), Bass Comp | 20 ms (`LEVEL_SMOOTHING_SECONDS`) | linear | filter rate |
| Low Cut to and from 20 Hz; Tone to and from 20 kHz; Slope; Tone Model | 20 ms (`FADE_SECONDS`) | smoothstep (A.12) | filter rate |
| Drive, Output | 20 ms (`LEVEL_SMOOTHING_SECONDS`) | linear in dB | host rate |
| Mix | 20 ms (`LEVEL_SMOOTHING_SECONDS`) | linear | host rate |
| Env Amount | 20 ms | linear in octaves | host rate |
| Velocity's part; Keytrack: the knob, and a new note at Glide 0 or, with Glide Mode Legato, after a pause | 1 ms | linear | host rate |
| Keytrack, a new note with Glide T | T (to 1 %), time constant T/4.605 | exponential, at most the whole way in 1 ms | host rate |
| Vintage; a new seed (from the old unit's values to the new one's) | 20 ms (`vintage::SMOOTHING_SECONDS`) | linear | host rate |
| The sequencer's Cutoff and Mode rows, to a new step | Smooth · the step, at least 1 ms (`sequencer::STEP_SECONDS`) | linear | host rate |
| The same, at a stop, an edit or a change of Depth | 20 ms (`sequencer::SETTLE_SECONDS`) | linear | host rate |
| Noise (its gain G), Noise Mode (f) | 20 ms (`noise::SMOOTHING_SECONDS`) | linear | host rate |
| Asymmetry (β) | 20 ms | linear | filter rate |
| The DC block in and out, as Asymmetry leaves or reaches 0 | 20 ms | smoothstep | host rate |
| Mode | 1 ms (`MODE_SMOOTHING_SECONDS`) | linear | filter rate |
| BP on/off | 20 ms (`FADE_SECONDS`) | smoothstep | filter rate |
| Model Clean ↔ OTA | 20 ms (`FADE_SECONDS`) | smoothstep; states handed over, both run during the fade (at 1×: a restart at the new rate instead, A.5) | filter rate |
| Type (`Svf::process`, the port only) | 20 ms | smoothstep of the tap weights (`oberheimFade`) | filter rate |

Resonance and Character take effect as they arrive (once per block), without smoothing (Vintage's
factors on them glide with it). Left and right share the cutoff glide and the mixer.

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

`cargo test` (286 tests, one of them drawing the manual's pictures only when asked to; `-- --nocapture` prints the measurements). Measured values from the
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
| `without_amount_and_keytrack_it_is_0_4_exactly` | Env Amount 0, Keytrack 0, notes playing, vs 0.4's `process`, both models, 1×/2×/4×, all settings changing | bit-identical | bit-identical |
| `the_times_are_as_documented` | Attack, Decay, Release, 5 ms–10 s, at 44.1, 48 and 96 kHz; Hold; Sustain | ±2 %; ±1 sample; exact | 0.23 %; passes; exact |
| `the_shortest_times_are_within_a_sample` | Attack 0.5 ms, Decay 1 ms at 48 kHz | 24, 48 samples ±1 | passes |
| `the_cutoff_is_where_the_octaves_put_it` | Response with a note held, Env Amount +1, +2, −1, +8; Keytrack C2, C3, C4, also with the triggers Audio and Seq; Velocity, vs the theory at that cutoff | ±0.1 dB | 0.0004 dB |
| `the_velocity_scales_the_amount` | Velocity 0, 50, 100 %, several velocities | exact | passes |
| `overlapping_notes_start_and_let_go_as_they_should` | 15 steps of overlapping notes, Legato off and on: stage and keytrack | as A.9 | passes |
| `each_hit_of_a_drum_loop_starts_the_envelope_once` | Kick, snare, hats and noise floor, 32 hits, Threshold −24, −18, −12 dB | one start per hit, on the first sample over | 32 of 32 |
| `the_audio_trigger_doesnt_flutter` | Tones of 30, 55 and 440 Hz going ±2 dB around the threshold | one start in 5 s | passes |
| `a_note_starts_on_its_sample` | First change of octaves and, at 1×, of the sound | the note's sample | exact |
| `the_attack_goes_past_the_cutoffs_glide` | Attack 0.5 ms, +5 octaves | there after 24 samples | passes |
| `notes_dont_click` | What is over 8 kHz of a 110 Hz sine while notes come and go, vs the same with jumps | < half; < −50 dBFS | ≤ −102 dBFS (−56 to −63 with jumps) |
| `wild_envelopes_stay_finite` | ±8 octaves, 0.5 ms attacks, full resonance and Drive, both triggers | finite, ≤ C, no subnormals; then exactly 0 | passes |
| `at_vintage_0_it_is_0_5_exactly` | Vintage 0 %, the seed changing, vs 0.5's `process`, both models, 1×/2×/4×, with and without notes; left = right | bit-identical | bit-identical |
| `the_drift_stays_in_its_range_and_scales_with_the_knob` | 20 units, 10 minutes each, both channels; 10, 50, 75 % vs 100 % | ≤ 0.1 oct; proportional within 10⁻¹² | ≤ 0.0750 oct (0.0217 RMS); passes |
| `the_drift_is_slow` | The drift's spectrum, 10 units, 10 minutes each | < 0.1 % over 0.5 Hz; < 10⁻⁶ over 2 Hz | 0.0002 %; 3.1·10⁻¹⁰ |
| `the_drift_is_smooth` | Its speed and the speed's change | no jumps | ≤ 0.022 oct/s; ≤ 0.027 oct/s² |
| `left_and_right_drift_partly_together` | Correlation, 40 units, 10 minutes each | 0.845 ± 0.05 | 0.847 |
| `the_tolerances_are_spread_evenly_and_fixed` | 20 000 units in ten bins; the same a minute later | ±10 % per bin; exact | passes |
| `each_channel_is_the_unit_the_seed_says` | Each channel's small-signal response vs the theory with its own cutoff and damping | ±0.1 dB | 0.005 dB |
| `the_peaks_differ_as_much_at_every_resonance` | Left − right peak at Resonance 0, 0.5, 0.9, 0.99 and 1, both models, the widest of 100 000 units and seed 1 | ±0.001 dB from −20·log₁₀ of the dampings' ratio | passes; 0.347 dB in the widest |
| `the_seed_decides_every_sample` | The same seed in a new engine, after a reset, at another block size; another seed | bit-identical; different | passes |
| `vintage_doesnt_click` | Over 8 kHz of a 110 Hz sine at 100 %, and while the unit and the knob change, vs the same with jumps | < −90; < −70 dBFS | ≤ −140; ≤ −120 dBFS (−65 to −105 with jumps) |
| `wild_vintage_stays_finite` | 100 %, new units, full resonance and Drive, ±8 octaves of envelope | finite, ≤ C, no subnormals; then exactly 0 | passes |
| `without_the_sequencer_it_is_0_6_exactly` | Seq off with a pattern in it, on with the host stopped, and on with an empty pattern, vs 0.6's `process`, both models, 1×/2×/4×, all settings changing, with and without notes | bit-identical | bit-identical |
| `every_step_starts_on_its_sample_whatever_the_block_size` | 90, 120 and 174 BPM, every Rate, bar 101 and 102, 44.1, 48 and 96 kHz, blocks of 1–512, vs places worked out in whole numbers | exact | exact |
| `playing_from_anywhere_is_on_the_right_step_at_once` | Starts on, just after and in the middle of steps, bar 78 and before the song's beginning, Length 16, 13, 5 | the right step from the first frame | exact |
| `swing_moves_the_odd_steps` | Swing 50–75 % | even steps where they were, odd 2·Swing − 1 steps later | exact |
| `the_gates_open_once_a_step_for_gate_length` | Starts per turn, and how long each is open | one per gate; Gate Length of the swung step | exact, to the sample |
| `the_rows_glide_for_smooth_of_the_step` | The rows' shape, Depth, – in the Mode row | as A.11 | passes |
| `a_loop_goes_round_on_its_samples`, `a_jump_…`, `a_moving_tempo_…`, `changes_while_it_plays_…`, `a_gate_edited_…`, `strange_transports_…` | Loops within a block, jumps, tempo and settings changing, positions no host should give | each step once; no gate left open | passes |
| `stopping_closes_the_gate_and_takes_the_rows_back`, `after_a_stop_nothing_hangs_on` | The host stops | Release on the next frame, the rows at 0 after 20 ms; later bit-identical to an engine that never played | passes |
| `the_gates_start_the_envelope_only_with_the_trigger_seq` | Gates vs the same gates as notes; notes sent in Seq; the Mode row with BP on | bit-identical; ignored; no effect | passes |
| `the_rows_put_the_cutoff_and_mode_where_they_say` | Response on steps of +1, +2, −1 octaves, Depth 50 %, and Mode 0.25, 0.5, 1, vs the theory there | ±0.1 dB | 0.0004 dB |
| `the_rows_dont_click` | What is over 8 kHz of a 110 Hz sine (−12 dBFS) while a row jumps by up to 5 octaves, or Mode 0 ↔ 1, at Smooth 0 and 60 %, vs the same without the 1 ms | 12 dB under; < −50 dBFS | Cutoff ≤ −81, ≤ −113 dBFS (−40 to −45 without); Mode ≤ −58, ≤ −88 (−23 to −30 without) |
| `a_wild_sequencer_stays_finite` | All rows, every Rate, ±8 octaves of envelope, Vintage 100 %, full resonance and Drive, jumps and loops | finite, ≤ C, no subnormals; then exactly 0 | passes |
| `last_without_glide_is_0_7_exactly` | Note Priority Last, Glide 0 vs 0.7's `Modulator`: 20 000 random notes, releases, gates and changes of settings | bit-identical | bit-identical |
| `the_priority_picks_the_note` | D, then A, let go of in both orders; four notes let go of in all 24 orders; the priority changed while they are held | the latest, lowest, highest of those held | exact |
| `the_priority_leaves_the_envelope_alone` | The envelope and the velocity's part with each priority, Legato on and off | identical | identical |
| `always_is_0_8_exactly` | Glide Mode Always vs 0.8's `Modulator`, as above, every priority and Glide 0–0.4 s | bit-identical | bit-identical |
| `legato_glides_only_between_overlapping_notes` | Legato: overlapping notes and back to a held one, each priority; after a pause, also in the middle of a glide and on the same note; chords on one frame in any order | 63.2 and 99 % as with Always; there after 48 samples at 48 kHz | passes; exact |
| `the_two_legatos_are_apart` | Env Legato on and off × Glide Mode: the envelope and the keytrack apart | each changed only by its own | identical |
| `keytrack_is_the_same_with_every_trigger` | The octaves with Note, Audio, Seq and a trigger that changes: 10 000 random notes, hits, gates and settings, Env Amount 0; the same with `keytrack_note_only` | bit-identical; with it exactly 0 in Audio and Seq | passes |
| `an_old_project_made_new_follows_without_a_jump` | `keytrack_note_only` turned off while notes are held and glide, Audio and Seq: before it; after it; from 1 ms on vs one that always had it off | 0; no jump; the same | passes; 10⁻¹² |
| `the_button_gives_an_old_project_keytrack_with_every_trigger` | The window's button, each trigger: the settings, the parameters, the saved state, the button | only `keytrack_note_only` changed, and saved; gone after a click, and in a new instance | passes |
| `without_notes_keytrack_changes_nothing` | Keytrack 100 % vs 0 % and vs `keytrack_note_only`, hits and gates but no notes, each trigger | bit-identical | bit-identical |
| `the_glide_takes_its_time` | 63.2 % and 99 % of the way, Glide 5 ms–1 s, 1–48 semitones, Keytrack 40 and 100 %, 44.1, 48 and 96 kHz; the end | T/4.605 and T, ±2 %; exactly the note | to the sample; exact |
| `the_glide_never_jumps` | 4000 notes close together, some after pauses, Glide 0–1 s, both modes, the knob, Glide and the trigger changing | never faster than the range in 1 ms | passes |
| `the_glide_doesnt_click` | What is over 8 kHz of a 110 Hz sine (−12 dBFS) while notes go two octaves up and down, Glide 0, 1, 5, 50, 1000 ms, vs the same with jumps | 12 dB under; < −50 dBFS | ≤ −95 dBFS (−58 to −61 with jumps); Legato's notes after a pause ≤ −95, within 0.1 dB of Glide 0 |
| `with_low_cut_and_tone_open_it_is_0_9_exactly` | Low Cut 20 Hz, Tone 20 kHz, either Slope and model, vs 0.9's `process`: both models, 1×/2×/4×, every setting, notes, gates and transport at random; also after both have been in use | bit-identical | bit-identical |
| `it_is_3_db_down_at_low_cut_and_falls_12_db_per_octave` | Low Cut alone, 21 Hz–1 kHz, at 44.1, 96 and 192 kHz: at Low Cut; above it; the slope from 1/20 to 1/10 of it | −3 ± 0.1 dB; never over 0.001 dB; 12 ± 0.1 dB/oct | −3.01 dB; passes |
| `it_is_linear` | Low Cut, 100 times the input | 100 times the output (10⁻⁹) | passes |
| `low_cut_doesnt_click` | As `tone_doesnt_click` below: Low Cut thrown 20 Hz ↔ 1 kHz and 30 Hz ↔ 1 kHz, and swept over its range at 5 Hz | 12 dB under; < −50 dBFS | ≤ −77 dBFS (−22 to −28 without) |
| `it_is_3_db_down_at_tone_and_as_steep_as_it_says` | Tone alone, 200 Hz–19 kHz, both slopes, at 44.1, 96 and 192 kHz: at Tone; below it; the slope from 8 to 16 × Tone | −3 ± 0.1 dB; never over 0.001 dB; 12, 24 ± 0.2 dB/oct | −3.01 dB; passes; 12.05–12.09, 24.10–24.17 |
| `the_curve_with_low_cut_and_tone_is_what_the_engine_does` | Low Cut 20 Hz–1 kHz, Tone 800 Hz–19.9 kHz, both slopes, both models, 1×/2×/4×, and Ladder at Tone Res 0.5 and 1 with Bass Comp, with Mode, BP and Mix: the curve vs the engine and vs `measure`'s response | ±0.1 dB | 0.0004 dB |
| `the_saturation_is_mild` | Tone's THD at −18 / −6 / 0 dBFS, a sine at Tone; at a tenth of it | as A.12 | 12 dB: 0.018 / 0.263 / 0.844 %, 24 dB: 0.015 / 0.223 / 0.727 %; ≤ 0.012 % |
| `drive_doesnt_change_it` | Tone with the signal and Drive 16 times up | bit-identical, 16 times up | bit-identical |
| `it_is_solved_at_every_sample` | White noise up to +12 dBFS at 2×, 0 dBFS at 1×, Tone to 19.9 kHz | \|F\| < 10⁻⁹ | 1.1·10⁻¹⁴ |
| `only_their_own_knobs_move_low_cut_and_tone` | The engine with both vs without them and then the two alone, while the envelope, Keytrack, Vintage and the sequencer work | identical | identical |
| `tone_doesnt_click` | What is over 8 kHz of a 110 Hz sine (−12 dBFS) while Tone is thrown 200 Hz ↔ 20 kHz and 300 Hz ↔ 15 kHz, swept over its range at 5 Hz, and Slope switched, vs the same without the glides and fades | 12 dB under; < −50 dBFS | ≤ −92 dBFS (−23 to −30 without) |
| `clean_is_0_10s_tone_exactly` | Tone with the model Clean vs 0.10.1's `Tone::process`: Tone and Slope thrown about, Tone Res and Bass Comp at random, at 48, 96 and 192 kHz | bit-identical | bit-identical |
| `it_is_the_analytic_ladder` | Ladder alone, small signals, vs A.13's H written out stage by stage: Tone 200 Hz–19.9 kHz, Tone Res 0–1, Bass Comp 0 and 70 %, at 44.1, 96 and 192 kHz, from 20 Hz to 3 × Tone | ±0.1 dB | 0.000006 dB |
| `the_peak_is_at_tone` | Where the peak is, Tone 200 Hz–12 kHz, the same rates; the level at Tone and 0.435 × Tone at Tone Res 0 | ±1 % at Tone Res 1 and 0.98; −12.04 and −3.01 ± 0.01 dB | 0.38 and 0.88 % (3.0 % at 0.9); passes |
| `the_bass_falls_as_the_resonance_rises_unless_compensated` | The gain at 0 Hz, Tone Res 0–1 in tenths: Bass Comp 0, 50 and 100 %; 100 % also at 0 dBFS | 1/(1+k), (1+k/2)/(1+k), 1, ±0.1 dB | 10⁻⁹ dB |
| `the_saturation_is_mild` (ladder) | THD at −60 to 0 dBFS at 0.1, 0.5 and 1 × Tone; the gain at Tone | < 2.5, 8.5, 1 %; the louder, the lower | as A.13 |
| `it_is_solved_at_every_sample` (ladder) | White noise up to +24 dBFS at 88.2 and 192 kHz, +12 dBFS at 44.1 kHz, Tone to 20 kHz; the two ways of solving against each other | \|F\| < 10⁻⁹; the same | 4.9·10⁻¹⁰ (1.3·10⁻¹⁵ over 1×); 3·10⁻¹² apart; at most 21 steps |
| `what_rings_dies_out` | Tone Res 1, rung at Tone from −60 to +40 dBFS, then silence: each tenth of a second vs the linear poles' decay; the states | at least as fast; then exactly 0; never subnormal | passes |
| `ladder_is_the_ladder`, `the_models_fade_over_20_ms` | Tone with Ladder vs the ladder alone, either Slope, Drive 16 times up; a change of model | identical; 20 ms, and then only one runs | passes |
| `ladder_doesnt_click` | What is over 8 kHz of a 110 Hz sine (−12 dBFS) at Tone Res 0.9 while Tone, Tone Res, Bass Comp and the model are thrown, Tone and Tone Res swept at 5 Hz, and the model switched every 7 ms, vs the same without the glides and fades | 12 dB under; < −50 dBFS | ≤ −96 dBFS, hurried ≤ −81 (at least −38 without) |
| `ladder_at_its_worst_stays_in_hand` | Tone Res 1, Resonance 1, Drive +24 dB, Output +12 dB, Vintage 100 %, the envelope and the sequencer, Tone at random and a hot input: both models, 1×/2×/4× | finite, ≤ C; then under half as much every second, to exactly 0; no subnormal samples | passes |
| `tones_controls_follow_its_model` | The window: the model's buttons, what is dimmed in each model and its tips, the curve | as 4 says | passes |
| `a_wild_low_cut_and_tone_stay_finite` | Low Cut, Tone and everything else at random, a hot input | finite, ≤ C; then exactly 0 | passes |
| state tests (`state.rs`) | Migration to v15 from fixtures saved by the real 0.1, 0.2, 0.3 (versions 3 and 4), 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 0.10.0, 0.10.1, 0.11.2 and 0.11.3 plugins (`tests/fixtures/`): Asymmetry 0; Cutoff Fine 0; Fine off; Tone Model Clean, Tone Res 0, Bass Comp 0; `keytrack_note_only`; Low Cut 20 Hz; Tone 20 kHz, 12 dB; Glide Mode Always; Note Priority Last, Glide 0; Seq off and an empty pattern; a pattern saved and loaded; Vintage 0 %, the seed 1; Env Amount 0, Keytrack 0; Mix 100 %, Noise 0 %, Follow; OTA at 1× from version 3 becomes 2×, Clean keeps 1× | the expected parameters | passes |
| `at_asymmetry_0_it_is_0_11_3_exactly` | Every setting at random with notes and a song, Asymmetry 0, vs 0.11.3's `Engine::process` | bit-identical | passes |
| `the_asymmetric_curve_is_a_shifted_tanh`, `asymmetry_leaves_small_signals_alone` | The curve in A.3 vs the shifted tanh; a small signal with and without | the same | passes |
| `newton_solves_the_asymmetric_ota_too`, `full_asymmetry_is_solved_in_the_engine` | Asymmetry 100 %, Resonance 1, Drive +24 dB, Character 1, 1×/2×/4× (OTA at 1× runs at 2×), the cutoff swept | \|F\| < 10⁻⁹ | ≤ 5.7·10⁻¹⁴, at most 4 steps |
| `asymmetry_gives_even_harmonics` | A 440 Hz sine as in [Asymmetry](#asymmetry), both models | none at 0 %; the 2nd in place at 50 and 100 %, more with the level | passes |
| `asymmetry_is_the_same_at_every_oversampling` | The 2nd harmonic for the fundamental's level at 1×/2×/4× | within 1.5 dB | OTA the same; Clean 1.15 dB |
| `asymmetry_gives_no_dc` | Asymmetry 100 %, every Mode, BP, Low Cut from 20 Hz to 1 kHz, Tone's Ladder; vs without the block | < −80 dB under the RMS | ≤ −167 dB (−13 without) |
| `asymmetry_doesnt_hold_the_filter_up` | Silence after a loud burst at Asymmetry 100 % | exactly 0 | passes |
| `asymmetry_can_be_automated` | What is over 8 kHz while it jumps 0 ↔ 100 % | as without jumps | ≤ −124 dBFS (up to −82 without the glide) |
| `the_filters_names_dont_run_together` | The names of the knobs in the FILTER panel, English and Swedish, the smallest window | ≥ 6 px between (at scale 1) | passes |
| `at_cutoff_fine_0_it_is_0_11_2_exactly` | Every setting at random with notes and a song, Cutoff Fine 0, vs 0.11.2's `Engine::process` | bit-identical | passes |
| `cutoff_fine_moves_the_cutoff_by_cents` | Noise with −100, −37.5, 25 and 100 cents, vs the Cutoff knob at that frequency | < 10⁻¹² | identical |
| `cutoff_fine_comes_before_the_clamp` | Cutoff at 20 Hz and 20 kHz, with octaves past the ends; all at random | 20 Hz–20 kHz; finite, ≤ C | passes |
| `cutoff_fine_glides_as_the_cutoff_does` | A jump of both, at every oversampling; another oversampling in the middle | there together after 20 ms, in equal steps | passes |
| `cutoff_fine_doesnt_click` | Over 8 kHz of a 110 Hz sine (−12 dBFS) while it jumps between ±100 cents, vs the same without the glide | 12 dB under; < −80 dBFS | ≤ −130 dBFS (−84 to −86 without) |
| `cutoff_fine_reads_cents` | `25`, `+25 cent`, `-10 c`, `0`, and texts with other units | the value, or none | passes |
| `fine_and_shift_are_each_ten_times_finer_and_both_are_no_more` | A drag on a knob with and without Fine and Shift, at three window sizes | 200 or 2000 pixels for the range, one gesture | passes |
| `fine_is_for_cutoff_and_shift_for_every_knob` | A drag on each knob in the window, with and without Fine and Shift | Fine: only Cutoff and Cutoff Fine; Shift: all | passes |
| `a_plain_drag_is_as_it_was` | A drag without either | the same values as before Fine | identical |
| `every_text_fits_at_the_smallest_size_in_both_languages` | Layout, EN and SV, each with the sequencer folded in and unfolded: 1× locked, the noise at 100 % and the envelope's longest texts | fits, all inside the window | passes |
| `the_window_gets_its_size_back` | 27 000 window sizes, the sequencer unfolded and folded in | the same scale; the size it was, to the pixel | passes; exact |
| `the_button_folds_the_sequencer`, `a_host_that_says_no_gets_a_smaller_picture` | The size asked for; a host that refuses | nothing else moves; drawn inside the window there is | passes |

Outside `cargo test`, `tests/state_compat.py` loads the built plugin through CLAP, restores each
fixture and checks the parameters; with `--compare OLD.clap` it plays the same 1.5 s signal
through the old and new builds: the v1, v2-lowpass and v2-notch fixtures were bit-identical
(72 000 frames each) against the 0.2 build; v2-bandpass and v2-highpass differ by design, their
Character clamped into 1–3. Against the 0.3 build of state version 3, every fixture is
bit-identical except v3-ota-1x, which differs by design (OTA at 1× now runs at 2×). Against the
last 0.3 build (state version 4), every v4 fixture is bit-identical, and so were 60 more settings
(both models, 1×/2×/4×, LP, notch, HP, Mode 0.3 and BP, Drive 0 and 18 dB). Against the 0.4 build
(state version 5) every v5 fixture is bit-identical, and so were 120 settings (the same, with Mix and
Noise) while notes were sent to the new build only. Against the 0.5 build (state version 6) all 16
fixtures sound the same, bit for bit, without notes and with them (`--notes`), and so did 288 settings
(both models, 1×/2×/4×, LP, notch, HP and BP, the envelope off, on notes and on the sound, Mix and
Noise, with and without notes), also with other seeds at Vintage 0 %. Against the 0.6 build (state
version 7) all 19 fixtures sound the same, bit for bit: without notes and with them, with the host
saying nothing of its transport and playing (`--play`). Against the 0.7 build (state version 8) the same is
true of all 22, against the 0.8 build (state version 9) of all 25, against the 0.9 build (state version 10)
of all 28, against the 0.10.0 build (state version 11) of all 31, against the 0.10.1 build (state version 12) of all 34, against the 0.11.2 build (state version 13) of all 37, and against the 0.11.3 build (state version 14) of all 40.

`tests/note_input.py` sends notes to the built plugin as a host does, as CLAP and as MIDI events: a
note is heard from its very sample wherever it is in the block; blocks of 1, 37, 64, 480 and 512 give
the same samples; and note off, velocity 0, All Notes Off, All Sound Off and a stopped transport all
end a note. With Keytrack alone, Low gives the same samples whether an A comes over a held D or not, and Last and
High differ from the A's very sample. With the triggers Audio and Seq Keytrack gives the same samples as with
Note; in an old project it gives those of no notes.

`tests/vintage.py` does the same for the seed: it is saved as it was loaded; the same seed, and a
saved project opened again, give the same samples, another seed others; at 0 % left and right are the
same; and new instances get seeds of their own.

`tests/sequencer.py` plays the built plugin with a transport as Bitwig's. A pattern of gates at 90, 120 and
174 BPM, Rate 1/16 and 1/8T, from the song's start and from the middle of a step in bar 34, sounds bit for
bit as notes sent on the samples worked out for its steps, in blocks of 1, 37, 480, 512 and 1–512
samples; so it does with Swing, round the host's loop, and when automation splits the blocks. The Cutoff
and Mode rows are heard from their step's very sample. A stopped host, and one without a transport, gives
the sound of Seq off. And a pattern comes back as it was saved.

`tests/value_text.py` sends the built plugin text for each of its 43 parameters, as a host does when a value is typed in the
host: å, emoji, nothing, spaces, 100 000 characters and more, 50 texts in all. None is taken as a value, none crashes it, and the
saved state stays as it was; and what each parameter shows is read back.

`tests/window.py` opens the built plugin's real window in an X11 window of a small host, and clicks in it.
The host is asked once, for the right size, when the sequencer is unfolded and folded in; the window inside
is as large as the host's; and all of it is drawn, with nothing over its edges. It does this at first opening, opened
again unfolded, with presets loaded while the window is open, after the corner was dragged, with a host that
says no, and on a screen with scale 1.5. The button **Follow notes in all modes** changes its field in the saved state and nothing
else, and is gone. Values are typed in with real key events (also with a Swedish keyboard layout): 250 Hz, 1,2k, -3 dB, one past
the range, Esc and one that is no value; for each one set, the host gets exactly one gesture (begin, value, end).
And knobs are dragged, with and without **Fine** and Shift: as far as they should go, in one gesture each; Fine changes no parameter,
and is saved.

`tests/clipboard.py` copies and pastes settings with the buttons in real windows and the display's real clipboard. From an
instance with every parameter set, they are pasted in a new one in the same host and in one in another process: the
parameters and the state are the same, all three give the same sound bit for bit, and the host gets one gesture for each
parameter that changed. Settings from eight older versions become what the same project becomes. With anything else in the clipboard
(nothing, other text, half of the settings, a value out of its range, a newer version, 5 MB, bytes that are no text, a picture)
nothing is changed. The Rust tests add every length the text can be cut off at, wrong bytes at every place in it, and all
the saved states in `tests/fixtures/`. A value goes to the host as a normalized 32-bit number: every value that a knob or a host
can set comes back exactly. The few it can't reach (Decay's and Release's default, 300 ms, among them) are right as they are in a new
instance, and otherwise within one part in eight million.

**The low-pass at 20 kHz is not flat:** at Resonance 0 (R = 1) it is 1/(1 + s)², 3.4 dB down at
15 kHz at 2× and 3.8 dB at 4×, so half of it with half of the dry is 3.2 and 3.5 dB down there. That
is the filter, not the delay: the sum follows the theory within 0.0002 dB, and with a filter that is
flat in the band (the high-pass at 20 Hz) it is flat within 0.014 dB. One sample's error in the
delay would make that 5.1 dB down at 15 kHz.

### A.9 The filter envelope

`src/envelope.rs`, at the host's rate fs; `Modulator::advance` runs once per frame, after the notes for
that frame.

**The envelope** (`Ahdsr`), level L, n samples into a stage, T the stage's time:

| Stage | Per sample | Closed form | Ends |
|-------|-----------|-------------|------|
| Attack | L ← 1.2 − (1.2 − L)·6^(−1/(T·fs)) | 1.2 − (1.2 − L₀)·6^(−t/T) | at L ≥ 1, set to 1 |
| Hold | L = 1 | | after round(T·fs) samples |
| Decay, Sustain | L ← S + (L − S)·10^(−3/(T·fs)) | S + (1 − S)·10^(−3t/T) | never; L = S exactly once \|L − S\| < 10⁻⁶ |
| Release | L ← L·10^(−3/(T·fs)) | L₀·10^(−3t/T) | L < 10⁻⁶: exactly 0 |

- **Attack time** = from 0 to 1: ln(1.2/0.2) = ln 6 = 1.79 RC time constants.
- **Decay and Release time** = until 10⁻³ (−60 dB) of the way is left: ln 1000 = 6.91 time constants. So
  the time constant (to 1/e) is 0.145 T, and half the way takes 0.1 T.
- A new start goes on from L₀, the level it has, so it takes less than T. Moving Sustain while a note is
  held moves L there with Decay's time constant.
- The first sample after a trigger is already one step up.

**The knobs:** Attack, Decay and Release are exactly logarithmic, T = min·(10 s/min)^p at knob position
p (the parameter's value is log₁₀ T). Hold has to reach 0: T = 2 s · p⁴.

**The octaves** per frame, with A = Env Amount (glides 20 ms), V = Velocity, v = the velocity of the note
that started the envelope, K = Keytrack:

```
o  = A · (1 − V·(1 − v)) · L  +  K · (p + b)              (and the sequencer's row, A.11; Vintage, A.10; Cutoff Fine, F/1200)
fc = clamp( fc_knob · 2^o, 20 Hz, 20 kHz )           o = 0: fc = fc_knob, untouched
```

p = (note − 60) / 12 for the note Keytrack follows, and b is how far the glide is behind it (0 at Glide 0);
both below. F is Cutoff Fine in cents, with its own glide of 20 ms at the filter's rate (`Engine::fine`); it belongs to the knob, not
to a note, so it isn't delayed as the rest of o is. fc_knob is the Cutoff knob with its 20 ms glide; o is not smoothed by it. The velocity's factor jumps
when the envelope starts from 0, and else goes to its new value in 1 ms, as the keytrack term always
does: a step in either would click. With A = K = F = 0, o is exactly 0, the filter's coefficient is never
touched, and the samples are 0.4's.

**Timing:** the filter runs inside the oversampling, so a sample reaches it half the latency after it came
in (34.5 frames at 2×, 38 at 4×, 0 at 1×). o is read that much later, with straight lines between
frames for the filter's extra samples (`Modulator::octaves_before`). The coefficient g = tan(π·fc/fs)
is then computed anew for each of the filter's samples where o changed.

**The note stack** (`NoteStack`): 32 (channel, key) pairs, fixed; with more, the oldest is forgotten.

- Note on: the key on top (moved there if it is held already). It starts the envelope,
  unless Env Legato is on and another key was held. The velocity counts only for a note that starts it.
- Note off: the key taken out wherever it is. Keys left: no start. None left: Release, with Keytrack where
  it was.
- After each, and when Note Priority changes, Keytrack goes to the key picked of those held: the top one
  (Last), the least (Low) or the greatest (High) key number, whatever the channel. If that is the one it
  has, nothing happens, also in the middle of a glide.
- Velocity 0 is a note off. CLAP's note off for every key, controllers 120 and 123, and a transport that
  goes from playing to stopped empty the stack and release. A reset also sets the envelope to 0.
- `process` takes each event before the frame it is for. While the envelope isn't idle it returns
  `KeepAlive`, so a release ends also in silence.

**The glide** (`Glide`). At a new note b gets the whole way, so that p + b stays where it was, and then
falls as a capacitor discharges, T = Glide:

```
b  ← p_old + b − p_new
b  ← b − clamp( b · (1 − 100^(−1/(T·fs))), ±|b₀| / (0.001·fs) )      per frame;  |b| < 10⁻⁶: 0
```

- So the way done is 1 − 100^(−t/T): **99 % at T, 63.2 % at T/ln 100 = 0.217·T**, whatever the interval is, and
  the time is the same from the middle of another glide.
- The clamp, the whole way in 1 ms, only acts for T under 4.6 ms, where the curve would otherwise start with
  something near a step. As T goes to 0 it becomes the 1 ms line.
- **Glide Mode Legato:** a note that comes with no key held starts a phrase, and it and any other notes on
  the same frame go as at T = 0. If a glide was still on its way, K·b is moved into the 1 ms line, so nothing
  of it is left after that, and nothing jumps. All other changes of the key followed happen with another key
  held, and glide. (It goes by the order of the host's events: where a note's end and the next one's start are on
  the same frame, they overlap only if the start comes first.) Env Legato isn't asked.
- At T = 0, and for the first note after a reset, b stays 0 and K·p goes to its new value in 1 ms in a straight
  line: 0.7's samples. The knob K has those 1 ms whatever the glide is.
- It is in octaves, so the cutoff moves evenly in pitch, and it is in o: it gets the same delay to meet the sound,
  and passes the Cutoff knob's 20 ms.

**The audio trigger** (`Detector`), per frame on x before Drive:

```
p    = max(|x_left|, |x_right|)
e    = max(p, e · exp(−1/(0.03·fs)))                  peak: up at once, down with 30 ms
open   when  e ≥ Threshold                            → start (v = 1)
close  when  e < Threshold − 6 dB, ≥ 20 ms after      → Release
```

In 30 ms the level falls 8.7 dB, so a tone down to 30 Hz (peaks 17 ms apart, −4.8 dB) holds the gate.
Notes still move the stack, and K · (p + b) with it, but start nothing. A change of trigger releases
the envelope and leaves the keytrack term alone.

**Old projects** (`keytrack_note_only`, a field of the saved state, below version 12 true): K is taken as 0 without
the trigger Note, as every Semla before 0.10.1 did. The window's button stores false in it (an atomic, read once per block), and K goes to
its knob in 1 ms.

**The trigger Seq:** the sequencer's gates (A.11) start it with v = 1 and release it; the rest as with
Audio.

### A.10 Vintage

`src/vintage.rs`, at the host's rate fs; `Vintage::advance` runs once per frame. V is the knob, 0–1
(glides 20 ms). Nothing is allocated or locked.

**Random numbers** (`random`): a function of the seed (32 bits), a stream and an index, with no state:
the SplitMix64 finalizer M over a 64-bit word, twice:

```
random(seed, stream, index) = 2 · (M( M(seed·2³² + stream) xor index ) >> 11) / 2⁵³ − 1      in [−1, 1)
M(z): z += 9E3779B97F4A7C15;  z = (z ^ z>>30)·BF58476D1CE4E5B9;  z = (z ^ z>>27)·94D049BB133111EB;  z ^ z>>31
```

**The drift.** Two layers, each a row of random points P joined by a uniform cubic B-spline:

| Layer | Between points, T | Part, w |
|-------|-------------------|---------|
| Slow | 10 s | 0.6 |
| Faster | 2 s | 0.4 |

```
p = t / T,  k = ⌊p⌋,  u = p − k                         t = frames since the last reset / fs
B = [ (1−u)³, 3u³ − 6u² + 4, −3u³ + 3u² + 3u + 1, u³ ] / 6
d = Σ over the layers  w · Σ(j = 0…3) B[j] · P[k + j]
P = 0.7 · common + 0.3 · own                            own: left's or right's
```

- The spline is the low-pass filter: white points through a kernel with the spectrum sinc⁴(f·T), so the
  energy falls as sinc⁸: for the 2 s layer the first null is at 0.5 Hz, with 3·10⁻¹⁰ of the whole left
  over 2 Hz. The curve and its first two derivatives are continuous.
- The weights B are ≥ 0 with the sum 1, as are 0.6 + 0.4 and 0.7 + 0.3, and |P| ≤ 1: so |d| ≤ 1 always,
  without a clamp. In practice it is within ±0.75 (RMS 0.22).
- Left and right correlate by 0.7² / (0.7² + 0.3²) = 0.845.
- d depends only on the seed and the time, so not on the block size, nor (but for rounding) on the sample
  rate. The time also runs at V = 0, so the knob can be automated without moving the drift.

**The tolerances** are three numbers per channel, c, r and h, `random` of stream 0 with the index 0–2
(left) and 3–5 (right): evenly spread over [−1, 1), independent, and fixed for the seed.

**What they do** to each channel:

```
octaves    = V · 0.1 · d  +  log₂(1 + V · 0.03 · c)      added to the envelope's o (A.9), then the clamp
R          = max(1 − knob, floor) · (1 + V · 0.02 · r)   the model's floor (A.1) first
Character  = knob · (1 + V · 0.03 · h)
```

| Constant | Value at V = 1 |
|----------|----------------|
| `DRIFT_OCTAVES` | ±0.1 octave |
| `CUTOFF_TOLERANCE` | ±3 % (+0.043 / −0.044 octaves) |
| `DAMPING_TOLERANCE` | ±2 % of the damping R |
| `CHARACTER_TOLERANCE` | ±3 % |

- The resonance's tolerance is on the damping R, not on the knob: the peak is 1/(2R), so a channel's is
  moved by −20·log₁₀(1 + V·0.02·r) dB, at most +0.175 / −0.172 dB, the same wherever the knob is. Left
  and right differ by at most 0.347 dB. (On the knob, 2 % would be 0.35 dB at 0.5 but 3.2 dB at 0.9 and
  up to 15 dB at 0.99 in OTA.)
- The factor comes after the model's floor on R, so the sides differ as much with the knob at its top.
  R can then be 2 % under the floor (OTA 0.0049, Clean 0.0196): still over 0, no self-oscillation.
- At V = 0 the octaves are exactly 0 and the factors exactly 1: 0.5's samples.
- The drift isn't delayed as the envelope's octaves are: it moves by less than 10⁻⁶ octaves a sample.
- A new seed: for 20 ms each of d, c, r and h goes in a straight line from what it was to the new
  unit's.

**The seed** is saved in the plugin's own state, the JSON field `state`: `{"version": 15, "seed": n, "pattern": …, "sequencer_panel": false, "keytrack_note_only": false, "fine_drag": false}` (the pattern: A.11), n a
whole number from 0 to 2³² − 1. It is no parameter. In the plugin it is an atomic, read by the audio
thread once per block. A new instance and New unit take theirs from the system's random numbers (through
the standard library's hash keys); a state without a seed (version 6 and before), or with one that can't
be read, gets 1 (`DEFAULT_SEED`).

### A.11 The step sequencer

`src/sequencer.rs`, at the host's rate fs; `Sequencer::advance` runs once per frame, before the modulator's
(A.9). The timing, the swing, the jumps and the loop follow the author's sequencer Drumany (MIT). Nothing is
allocated or locked.

**Where the steps are.** There is no clock of its own: steps are numbered from the song's start, k = …, −1,
0, 1, …, and their places follow from the number. With N the steps per quarter note (1, 2, 3, 4, 6, 8 for 1/4,
1/8, 1/8T, 1/16, 1/16T, 1/32), in quarter notes:

```
late(k)  = 2 · Swing − 1   for odd k, else 0             Swing 0.5–0.75: 0 to half a step
start(k) = (k + late(k)) / N
gate(k)  = start(k) + Gate Length · (start(k+1) − start(k))
pattern step = k mod Length                              (never negative)
```

So an even step lasts 1 + late steps and an odd one 1 − late. Even or odd is the step's number in the song,
not in the pattern.

**On which sample.** The host gives the position p and the tempo at each block's start; frame n of it is at
p + n · tempo / (60 · fs). It is multiplied, not summed, so nothing adds up over a long block. A step starts on
the first frame that is at most 0.501 samples before its place: on the nearest sample, and on the earlier of
two as near. The 0.001 is for the rounding: CLAP gives positions in 2⁻³¹ quarter notes, and a place right
between two samples must fall the same way in every block size. The gate closes in the same way.

**When the position isn't the expected one** (p against where the last block ended):

- At most 20 ms off (`CORRECTION_SECONDS`) and at most half a step: a tempo that moved within the block. The
  new position counts, and no step is started twice.
- More: a jump. An open gate closes, and it starts over at the new place, as when the host starts.
- The host's loop is followed within the block: at its end the position goes back by its length, and the
  step there starts, whatever its number. (nih-plug splits a block at automation and counts the position on
  past the loop's end; that is seen and taken back.)

**On starting in the middle of a step** the rows take its value at once (in 1 ms), but its gate doesn't open:
it opens only at the step's start, at most one sample late.

**The rows.** c(k) is the step's octaves, ±4; m(k) its Mode, or none. D is the row's Depth:

```
octaves  →  c(k)                       o (A.9) += D_cutoff · octaves
replaced →  1 with a Mode, else 0      Mode = (1 − D_mode · replaced) · knob + D_mode · mode
mode     →  m(k), or 0
```

**Smooth:** at each step every arrow is a straight line from where the row is to the step's value, in
max(Smooth · the step's length, 1 ms); the length is the swung step's, at the tempo then. So a glide from –
to a value is a crossfade from the knob, which may move meanwhile. The line starts at the step's first sample;
at Smooth 100 % it arrives as the next begins. Mode then also passes its own 1 ms glide (A.6). An edited step, a
changed Depth, and a stop take 20 ms.

**The delay:** as the envelope's octaves, the rows are read half the oversampling's latency late (A.9), so
that they meet the sound of their own sample in the filter. The gate needs none: the envelope's octaves have
it.

**Stopped or off:** the gate closes on the next frame (Release), the rows glide to 0, and when the last of
them has left the delay the sequencer is idle: o gets exactly 0 from it and Mode is the knob's, the samples
those of 0.6. While it plays, or isn't idle yet, `process` returns `KeepAlive`.

**How the pattern is saved.** In the JSON field `state`, next to the seed (A.10), all 16 steps whatever
Length is:

```
{"version": 15, "seed": n,
 "pattern": {"gate": [true, false, …], "cutoff": [0.0, 1.5, …], "mode": [null, 0.5, …]},
 "sequencer_panel": false, "keytrack_note_only": false, "fine_drag": false}
```

Cutoff in octaves, Mode 0–1 or `null` for –. Values out of range are clamped, and what can't be read is
empty. In the plugin it is atomics, written by the window and read by the audio thread once per block. The
other eight settings are parameters (`seq_on`, `seq_rate`, `seq_length`, `seq_swing`, `seq_gate_length`,
`seq_cutoff_depth`, `seq_mode_depth`, `seq_smooth`). A state of version 7 or older gets them at their
defaults (off) and an empty pattern.

### A.12 Low Cut and Tone

In the wet signal after the Mode / BP mix, at the filter's rate fs, per channel: first Low Cut, then Tone, so that the
bass taken away doesn't load Tone's OTAs.

**Low Cut** (`src/low_cut.rs`) is the linear TPT state-variable filter's high-pass output, R = 1/√2 (Q = 0.707, a second-order
Butterworth), g = tan(π·fc/fs):

```
hp = (x − (2R + g)·s₁ − s₂) / (1 + 2R·g + g²)
bp = g·hp + s₁;    s₁ ← g·hp + bp
lp = g·bp + s₂;    s₂ ← g·bp + lp        out = hp
```

Small-signal and large-signal response alike: s²/(s² + √2·s + 1), s = j·tan(π·f/fs)/g. No saturation, so D (Drive) needn't be
taken off around it. The states are flushed as in A.7. At 20 Hz (`low_cut::OPEN`, exactly the bottom of the parameter's range)
nothing runs and the samples are 0.9's. On the way out of there the states start at 0, where hp is x itself but for a factor within
10⁻² of 1, and the output fades from x to hp over 20 ms, a smoothstep; on the way back it fades to x, and then it stops.
Meanwhile its frequency glides as the cutoff does.

**Tone** is in `src/tone.rs`; this is its model Clean, and Ladder is A.13. **One stage** is the OTA model's low-pass (A.3: two trapezoidal OTA integrators, the loop solved by Newton's method)
with a fixed damping and headroom:

```
hp  = x − 2R·bp − lp        R = 1/√2 (Q = 0.707: a second-order Butterworth, no resonance)
bp' = ωs · H·tanh(hp / H)   H = 1 (`tone::HEADROOM`; Character doesn't move it)
lp' = ωs · H·tanh(bp / H)   out = lp
```

**12 dB** is one stage with its corner at Tone, g = tan(π·T/fs), T held at 0.49·fs. **24 dB** is two of them in
series. Two stages of Q 0.707 are −6.02 dB at their common corner, so both corners are moved up by k:

```
|H|² = 1 / (1 + (Ω/k)⁴)² = ½ at Ω = 1   →   k = (√2 − 1)^(−1/4) = 1.2465        g = k·tan(π·T/fs)
```

with Ω the prewarped frequency over Tone's. Both slopes are so −3.01 dB at Tone at every rate. It is not a
fourth-order Butterworth, which needs one stage with Q 1.31, a resonance of its own; the knee here is a little rounder.
Being bilinear, the fall gets steeper near half the rate.

**The level:** the mix is divided by D (Drive, A.4) before the first stage and multiplied by it after the last, so the
OTAs get the sound at the level it is heard at, before Output. THD of a sine, both slopes alike within 0.12 %:

| Level | a tenth of Tone | at Tone | its level there |
|-------|------|------|------|
| −18 dBFS | 0.000 % | 0.02 % | −3.03 dB |
| −6 dBFS | 0.003 % | 0.26 % | −3.29 dB |
| 0 dBFS | 0.012 % | 0.84 % | −4.13 dB |

**Newton's method** may take up to 12 steps here (4 in A.3), as Tone can stand near 20 kHz with Clean at 1×. At 4 it
missed for full-scale noise at 44.1 kHz with Tone over 10 kHz. At 2× and 4× every sample is solved for anything up to +12 dBFS, at 1× up to 0 dBFS; louder than
that at 1×, with Tone near the top, the bracket holds the states but the solution is not exact.

**At 20 kHz** (`tone::OPEN`, exactly the top of the parameter's range) nothing of this runs, and D isn't taken off and put on
again: the samples are 0.9's. On the way out of there the stages start at rest at the sound's present value, and the output
fades from the untouched signal to theirs, for 20 ms, a smoothstep; on the way back it fades to the untouched signal and then
they stop. Meanwhile Tone glides as the cutoff does. **Slope** moves, with a smoothstep over 20 ms, k from 1 to 1.2465 and the
output from the first stage's to the second's; the second one runs only when it is heard.

The small-signal response is 1/(s² + √2·s + 1), s = j·tan(π·f/fs)/g, squared for 24 dB; the RESPONSE panel multiplies it
onto the filter's before Mix.

**The parameters:** `low_cut` and `tone` are saved as log₁₀ of the frequency in Hz (1.30103 to 3, and 2.30103 to 4.30103), `slope` as `"12"` or `"24"`. A state
of version 10 or older gets 1.30103, 4.30103 and `"12"`.

### A.13 Tone's Ladder

`src/ladder.rs`, run by `src/tone.rs` in Clean's place, at the filter's rate fs, per channel, D taken off before it and put
on after as in A.12. Four one-pole stages after the transistor ladder, the last one's output fed back (Huovilainen; Zavalishin
ch. 5–6). With T(v) = H·tanh(v/H), k the feedback and c = Bass Comp (0–1):

```
u   = x − k·T(y₄ − c·x)                      k = 3.95 · Tone Res (`MAX_FEEDBACK`)
yᵢ' = ωc · (T(yᵢ₋₁) − T(yᵢ)),  i = 1…4,  y₀ = u       out = y₄
```

**Small signals** (T the identity), s = j·tan(π·f/fs)/g, which the RESPONSE panel draws:

```
H(s) = (1 + c·k) / ((1 + s)⁴ + k)            g = tan(π·T/fs), T = Tone held at 0.49·fs
```

**The frequency.** Tone is the *pole frequency* ωc: where each stage alone is −3.01 dB and 45° late. The four are then 180° late,
so the inverted feedback adds, and the resonance is there: (1 + j)⁴ = −4, H = (1 + c·k)/(k − 4). What that means:

- At Tone Res 0, H is −12.04 dB at Tone, and −3.01 dB at √(2^¼ − 1) = 0.435 × Tone. Clean is −3.01 dB at Tone.
- The poles are s = −1 + k^¼·e^(±jπ/4) and two well damped ones. Their frequency is (k/4)^¼ × Tone: 0.997 at Tone Res 1, 0.992 at
  0.98, 0.971 at 0.9, 0.838 at 0.5. The peak is about there.
- At k = 4 the pair is on the imaginary axis and the ladder oscillates. k ≤ 3.95 leaves a damping of 0.0031·ωc: a peak of
  1/(4 − k) = 20 (+26 dB), and a ring that falls by 60 dB in 1.75 s at 200 Hz and in 0.47 s at 750 Hz.

**Bass Comp.** At 0 Hz H = (1 + c·k)/(1 + k): 1/(1 + k) at c = 0, down to −13.9 dB, and exactly 1 at c = 1. The input is
subtracted *inside* the feedback's tanh, not added as gain before or after the filter: at c = 1 a slow signal has y₄ = x and feeds
nothing back, so the bass stands still when it is loud too, and the resonance isn't driven harder by it. The peak is
raised by the same 1 + c·k, up to 4.95 (+13.9 dB): +40 dB at the most, for small signals, about the OTA model's.

**The saturation.** H = 2 (`ladder::HEADROOM`). In each stage the difference of two tanh, as in the transistor pairs: what is far below
Tone has almost the same on both sides, so it bends less; what is near it is held by how fast the stage can go. The feedback's tanh
limits what is fed back to k·H. Every slope is at most 1, so the loop's gain can only fall as the level rises: the peak is held down, and
nothing loud can start an oscillation. THD of a sine, and the level at Tone:

| Tone Res, Bass Comp | Level | a tenth of Tone | half of Tone | at Tone | its level there |
|---|---|---|---|---|---|
| 0, 0 % | −18 dBFS | 0.04 % | 0.03 % | 0.00 % | −12.05 dB |
| | −6 dBFS | 0.56 % | 0.46 % | 0.05 % | −12.23 dB |
| | 0 dBFS | 2.27 % | 1.64 % | 0.16 % | −12.76 dB |
| 1, 0 % | −18 dBFS | 0.00 % | 0.01 % | 0.19 % | +5.99 dB |
| | −6 dBFS | 0.02 % | 0.09 % | 0.41 % | −2.56 dB |
| | 0 dBFS | 0.10 % | 0.36 % | 0.55 % | −7.23 dB |
| 1, 100 % | −18 dBFS | 0.01 % | 0.16 % | 0.45 % | +9.84 dB |
| | −6 dBFS | 0.16 % | 2.31 % | 0.67 % | −0.13 dB |
| | 0 dBFS | 0.70 % | 7.79 % | 0.72 % | −5.71 dB |

(For a small signal the level at Tone is +26 and +40 dB. At half of Tone with all of Bass Comp the third harmonic falls near the peak.)

**The solver** (`Ladder::process`). Trapezoidal integrators (y = g·v + s, s ← 2y − s) give four equations in y₁…y₄, with no delay in
the feedback:

```
Fᵢ = yᵢ + g·(T(yᵢ) − T(yᵢ₋₁)) − sᵢ = 0
```

- *Newton–Raphson* on all four at once, from the last sample's outputs. (The first step from there is the equations with each tanh
  replaced by its tangent at the last operating point, A.3's first guess; for small signals the answer.) Fᵢ has only yᵢ and yᵢ₋₁ in
  it, and F₁ also y₄, so a step needs no matrix: each change is written as p + q·Δy₄ down the row, and Δy₄ = p₄/(1 − q₄), q₄ ≤ 0.
  Outputs are held to |yᵢ − sᵢ| ≤ 2·g·H, which the solution is inside. At most **8** steps (`MAX_ITERATIONS`), until
  none moves more than 10⁻¹²·(1 + |y₄|); usually 3, and 4–5 when it is loud and high.
- *Where that isn't enough* (1× only, Tone over about 15 kHz, loud: g is up to 7 there and the steps can jump between the ends of the tanh) the sample is
  solved as one equation in y₄, R(y₄) = φ(y₄) − y₄, φ once round the loop with every stage solved on the way (`stage`: y + g·T(y) = r, Newton
  from below, which never overshoots). φ only falls, so R' ≤ −1: one root, kept between two bounds by Newton's steps or, when they leave the bounds or don't
  halve, by bisection; at most 60 (`MAX_HALVINGS`), in the tests never over 13.
- No allocation. The states are flushed as in A.7, all eight numbers together.

**Changes.** Tone glides as in Clean. k and c glide linearly for 20 ms. A change of model crossfades over 20 ms, a smoothstep; the one
coming in starts at rest at the sound's present value (all four stages at x·(1 + c·k)/(1 + k)), both run meanwhile, and then only one.
At 20 kHz nothing runs, whichever the model. An engine that has never had Ladder on runs 0.10.1's operations, and gives its samples.

**The parameters:** `tone_model` is `"clean"` or `"ladder"`, `tone_res` and `bass_comp` are 0–1. A state of version 12 or older gets
`"clean"`, 0 and 0.

### A.14 References

- Vadim Zavalishin, *The Art of VA Filter Design*, 2012: ch. 4–5 (TPT integrators, the ZDF
  state-variable filter; the ladder) and ch. 6 (nonlinear SVFs, saturators inside the integrators; nonlinear ladders).
- Antti Huovilainen, "Non-linear digital implementation of the Moog ladder filter", DAFx 2004 (the stages' tanh).
- `@audio/filter-oberheim` 1.3.0, MIT licence (npm); the reference for the Clean model,
  `tests/reference/` generated by `tools/make_reference.mjs`. See `THIRD_PARTY_NOTICES.md`.
