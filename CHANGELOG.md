# Changelog

## 0.2.0 – Unreleased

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

## 0.1.0 – Unreleased

- The filter: a 12 dB/octave state-variable filter (low-pass, band-pass, high-pass, notch),
  ported from `@audio/filter-oberheim` 1.3.0, with Cutoff, Resonance and Type.
- The window: knobs and type buttons, an oscilloscope of the output over the input, the input's
  pitch and the RMS levels in and out.
- `cargo run --bin measure`: the filter's response as a table.
