# Changelog

## 0.1.0 – Unreleased

- The filter: a 12 dB/octave state-variable filter (low-pass, band-pass, high-pass, notch),
  ported from `@audio/filter-oberheim` 1.3.0, with Cutoff, Resonance and Type.
- The window: knobs and type buttons, an oscilloscope of the output over the input, the input's
  pitch and the RMS levels in and out.
- `cargo run --bin measure`: the filter's response as a table.
