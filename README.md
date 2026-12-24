# Semla

A 12 dB/octave state-variable filter inspired by the Oberheim SEM, as a CLAP plugin for Linux, Windows and
macOS: low-pass, band-pass, high-pass and notch from the same filter, with an envelope, a step sequencer and an
oscilloscope of what it does in its window.

![Semla](docs/images/overview.png)

## Features

- Cutoff 20 Hz–20 kHz (gliding over 20 ms), Resonance 0–1, Mode (SEM style: low-pass through
  notch to high-pass, continuously, modulatable without clicks) and a BP switch, Drive 0 to
  +24 dB (compensated: character, not volume), Character (how soon the OTA model saturates),
  Output −12 to +12 dB; all automatable
- Low Cut: a plain high-pass after the filter, 20 Hz–1 kHz, 12 dB per octave, without resonance or saturation; at 20 Hz
  it isn't there at all
- Tone: a low-pass after the filter, 200 Hz–20 kHz, in two models; at 20 kHz it isn't there at all:
  - **Clean**: gentle, 12 or 24 dB per octave, without resonance and with a mild OTA saturation
  - **Ladder**: 24 dB per octave with a resonance of its own (Tone Res), after the transistor ladder in old synthesizers,
    with its loss of bass, or without it (Bass Comp)
- Mix (dry/wet), the dry signal delayed as the filtered one so the two stay in phase
- Noise into the filter, following the input's level (Follow) or constant (Free): with a high
  resonance the filter sings by itself
- A step sequencer in time with the host: 16 steps with a Gate row (starts the envelope), a Cutoff row (±4
  octaves) and a Mode row, with Rate, Length, Swing, Gate Length, Depths and Smooth; every step on its sample. It unfolds to the right of the window when you want to see it
- A filter envelope (AHDSR, analog curves), from −8 to +8 octaves on the cutoff, started by notes
  (sample-accurate, with velocity and legato), by hits in the sound or by the sequencer
- Keytrack, whatever starts the envelope: it follows the last, lowest or highest note and can glide, always or
  only between overlapping notes
- Vintage: the slow drift and small left/right differences of an analog unit, from a seed saved with the
  project (so it sounds the same every time); New unit draws another
- Two models of the filter, both zero-delay-feedback (TPT) state-variable filters:
  - **OTA**: the saturation at the integrators' inputs, as in the circuit, solved per sample
  - **Clean**: tanh on the integrators' states, ported sample for sample from
    [`@audio/filter-oberheim`](https://www.npmjs.com/package/@audio/filter-oberheim)
- Oversampling 1× / 2× / 4× (1× for Clean only: OTA runs at 2× at least), the delay reported to
  the host
- A soft limit above +6 dBFS, so the resonance can't send dangerous levels to the speakers
- Stereo, two independent channels
- The filter's low-level frequency response, drawn from the settings
- An oscilloscope: the output over the input, standing still on a steady tone; under it the
  input's pitch and the RMS levels in and out
- Exact values typed in: Alt+click a knob, or double-click the value under it
- Copy and paste all the settings as text, to another instance or another program
- English and Swedish, with help tips

## Installation

Semla is a CLAP plugin: `Semla.clap`. Download the zip for your system from the [Releases page](../../releases)
(Semla-vX.Y.Z-linux.zip, -windows.zip or -macos.zip; the 'Source code' files are only the code, not the plugin), or
[build it](#building-from-source). Then:

1. Copy `Semla.clap` to your CLAP folder:
   - Linux: `~/.clap/`
   - Windows: `C:\Program Files\Common Files\CLAP\`
   - macOS: `~/Library/Audio/Plug-Ins/CLAP/`
2. Restart Bitwig, or rescan plugins under *Settings → Locations*.

**macOS:** the plugin isn't signed with an Apple developer certificate or notarized, so macOS blocks it the first time. To
allow it, open *System Settings → Privacy & Security* after the warning, scroll down to the message about "Semla.clap"
and click **Open Anyway**; or remove the download mark in the Terminal:

```
xattr -dr com.apple.quarantine ~/Library/Audio/Plug-Ins/CLAP/Semla.clap
```

Then restart Bitwig. Do the same once for each new version.

How to use it, with recipes and a quick reference: the [manual](docs/MANUAL.md).

## Support

Semla is built and tested in Bitwig Studio on Linux. It is a CLAP plugin for Linux, Windows and macOS; the Windows and macOS
versions are not tested on real machines. Other plugin formats (VST3, AU, LV2) and troubleshooting in other DAWs are not
supported, but forks are welcome under the MIT License.

## Building from source

With a recent stable Rust:

```
cargo xtask bundle semla --release
```

The plugin ends up in `target/bundled/Semla.clap`. On Linux some development packages are needed; on Debian and Ubuntu:

```
sudo apt install libasound2-dev libgl-dev libjack-dev libx11-xcb-dev libxcb1-dev libxcb-dri2-0-dev \
  libxcb-icccm4-dev libxcursor-dev libxkbcommon-dev libxcb-shape0-dev libxcb-xfixes0-dev
```

## Measuring the filter

`cargo test` runs every test, the filter's among them: the clean model against the package it is
ported from (sample by sample), both models against theory (FFT of the impulse response) and
against each other, distortion, aliasing, latency and stability. To read the filter's response
and distortion in the terminal:

```
cargo run --release --bin measure -- --model ota --fc 1000 --resonance 0.8 --drive 12
```

(Options in the [manual](docs/MANUAL.md#10-measuring).) The
reference output is made with node from the package: see `tools/make_reference.mjs`.

## Measured

Checked from the outside with Examer, an independent third-party analyzer plugin (OTA, −3 dBFS in, 48 kHz):

| | Drive | Oversampling | Result |
|---|---|---|---|
| THD at 1 kHz, the filter practically open | 0 dB | 2× | −103.6 dB (0.00066 %) |
| Aliasing, exponential sweep | 0 dB | 2× | −86.7 dB |
| Aliasing, exponential sweep | 12 dB | 2× | −38.1 dB |
| Aliasing, exponential sweep | 12 dB | 4× | −72.9 dB |

A sweep from 0 to 24 kHz at Drive 12 dB. The steep lines to the right at 2× are harmonics folded back; at 4× they are gone:

| 2× | 4× |
|---|---|
| ![The sweep at 2×, with folded lines to the right](docs/images/measurements/sweep-exp-drive12-2x.png) | ![The sweep at 4×, without them](docs/images/measurements/sweep-exp-drive12-4x.png) |

The filter reacts to level, as analog ones do: in a bass preset with Drive at 15.6 dB, the notch moves from about 416 Hz at
−30 dBFS in to about 171 Hz at −3 dBFS (Semla's own engine: 414 and 166 Hz).

**Tip:** keep Semla's Output moderate, and raise the track level in your DAW instead. Peaks above about +6 dBFS are rounded off by the safety
limiter, which adds aliasing even at 4× ([more](docs/MANUAL.md#output-level-and-the-safety-limiter)).

All the measurements, what they mean, and which oversampling to choose: in the
[manual](docs/MANUAL.md#measured-with-an-independent-analyzer).

## License

Semla is released under the [MIT License](LICENSE). The model Clean is ported from
`@audio/filter-oberheim` (MIT): its license is in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
The licenses of the libraries and fonts in the plugin are in
[THIRD_PARTY_LICENSES](THIRD_PARTY_LICENSES).

## Credits

- [`@audio/filter-oberheim`](https://github.com/audiojs/filter) by Dmitry Iv., the filter
- Vadim Zavalishin's *The Art of VA Filter Design*, the filter's design
- [nih-plug](https://github.com/robbert-vdh/nih-plug) by Robbert van der Helm, the plugin
  framework
- [egui](https://github.com/emilk/egui), the user interface; [RustFFT](https://github.com/ejmahler/RustFFT), the FFT
- [baseview](https://github.com/RustAudio/baseview), the window layer
- [Open Sans](https://fonts.google.com/specimen/Open+Sans), the font
- [CLAP](https://github.com/free-audio/clap), the open plugin standard created by Bitwig and u-he
