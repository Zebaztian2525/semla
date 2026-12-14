# State fixtures

Saved plugin states, loaded by the state tests (`src/state.rs`) and by
`tests/state_compat.py`, which loads each one into the built plugin through CLAP and saves it
again.

- `state-NAME.json`: a whole state as the host saves it (nih-plug's JSON: `params` and
  `fields`).
- `state-NAME.expected.json`: what its `state` field should be after loading and saving again.

- `state-NAME.expected-params.json` (if there is one): parameters the migration
  (`state::migrate_plugin_state`) sets or changes, with the values they should get; `null`: a
  parameter that must be gone. `"sounds"`: why the state is meant to sound different from the
  version that saved it (for `state_compat.py --compare`, which otherwise wants it bit for bit
  the same).

`state-version1.json` was saved by Semla 0.1.0 itself (state version 1: cutoff 440 Hz,
resonance 0.7, band-pass), loaded and saved through CLAP by its own build. It must open as it
sounded: Model Clean, Drive and Output 0 dB, Oversampling 1×, and its type as BP on.

`state-version2-*.json` were saved by Semla 0.2.0 itself (state version 2, built from its
commit), one per type: lowpass (OTA, Character 1.6), notch (Clean), bandpass (OTA, Character 0.5,
below 0.3's range), highpass (OTA, Character 3.5, above it). Their type must become Mode and BP,
and they must sound as they did, except the two whose Character is held to 1–3:

```
python3 tests/state_compat.py target/bundled/Semla.clap --compare OLD/Semla.clap
```

with `OLD` a 0.2.0 build (`git worktree add /tmp/semla-0.2 <0.2.0's commit>`, then
`cargo xtask bundle semla --release` there).

Before the format changes again, save a project in Bitwig with the released version and keep its
state here as well.
