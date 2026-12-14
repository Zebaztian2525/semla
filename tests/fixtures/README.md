# State fixtures

Saved plugin states, loaded by the state tests (`src/state.rs`) and by
`tests/state_compat.py`, which loads each one into the built plugin through CLAP and saves it
again.

- `state-NAME.json`: a whole state as the host saves it (nih-plug's JSON: `params` and
  `fields`).
- `state-NAME.expected.json`: what its `state` field should be after loading and saving again.

`state-version1.json` is a hand-made state of Semla's version 1 (cutoff 440 Hz, resonance 0.7,
band-pass). Before the format changes, save a project in Bitwig with the released version and keep
its state here as well.
