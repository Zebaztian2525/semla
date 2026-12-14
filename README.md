# Semla

A 12 dB/octave state-variable filter after the one in the SEM synthesizer, as a CLAP plugin for
Bitwig Studio (Linux; Windows and macOS build but are untested): low-pass, band-pass, high-pass and
notch from the same filter, with an oscilloscope of what it does in its window.

![Semla](docs/images/overview.png)

## Features

- Cutoff 20 Hz–20 kHz (gliding over 20 ms), Resonance 0–1, type LP / BP / HP / Notch (a change
  fades over 20 ms); all automatable
- The filter: a zero-delay-feedback (TPT) state-variable filter with soft (tanh) saturation of its
  two integrators, ported sample for sample from
  [`@audio/filter-oberheim`](https://www.npmjs.com/package/@audio/filter-oberheim); stereo, two
  independent channels
- An oscilloscope: the output over the input, standing still on a steady tone; under it the
  input's pitch and the RMS levels in and out
- English and Swedish, with help tips

A private project: no releases, built from source.

## Building and installing (Linux)

With a recent stable Rust:

```
cargo xtask bundle semla --release
cp -r target/bundled/Semla.clap ~/.clap/
```

Then rescan plugins in Bitwig (Settings → Locations → rescan) or restart it. More in the
[manual](docs/MANUAL.md).

## Measuring the filter

`cargo test` runs every test, the filter's among them: against the package it is ported from
(sample by sample), against theory (FFT of the impulse response), and for stability. To read the
filter's response in the terminal:

```
cargo run --release --bin measure -- --type lp --fc 1000 --resonance 0.8
```

(`--type lp|bp|hp|notch`, `--fc` in Hz, `--resonance` 0–1, `--fs` the sample rate.) The
reference output is made with node from the package: see `tools/make_reference.mjs`.

## License

Semla is released under the [MIT License](LICENSE). The filter is ported from
`@audio/filter-oberheim` (MIT): its license is in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
The licenses of the libraries and fonts in the plugin are in
[THIRD_PARTY_LICENSES](THIRD_PARTY_LICENSES).

## Thanks

- [`@audio/filter-oberheim`](https://github.com/audiojs/filter) by Dmitry Iv., the filter
- Vadim Zavalishin's *The Art of VA Filter Design*, the filter's design
- [nih-plug](https://github.com/robbert-vdh/nih-plug) by Robbert van der Helm, the plugin
  framework
- [egui](https://github.com/emilk/egui), the user interface; [RustFFT](https://github.com/ejmahler/RustFFT), the FFT
- [baseview](https://github.com/RustAudio/baseview), the window layer
- [Open Sans](https://fonts.google.com/specimen/Open+Sans), the font
- [CLAP](https://github.com/free-audio/clap), the open plugin standard created by Bitwig and u-he
