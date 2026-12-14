# State fixtures

Saved plugin states, loaded by the state tests (`src/state.rs`) and by
`tests/state_compat.py`, which loads each one into the built plugin through CLAP and saves it
again.

- `state-NAME.json`: a whole state as the host saves it (nih-plug's JSON: `params` and
  `fields`).
- `state-NAME.expected.json`: what its `state` field should be after loading and saving again.

- `state-NAME.expected-params.json` (if there is one): parameters the state doesn't have and
  the migration sets (`state::migrate_plugin_state`), with the values they should get.

`state-version1.json` was saved by Semla 0.1.0 itself (state version 1: cutoff 440 Hz,
resonance 0.7, band-pass), loaded and saved through CLAP by its own build. It must open as it
sounded: Model Clean, Drive and Output 0 dB, Oversampling 1×. Before the format changes again,
save a project in Bitwig with the released version and keep its state here as well.
