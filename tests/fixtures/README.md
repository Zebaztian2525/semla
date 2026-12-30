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

`state-version3-*.json` were saved by Semla 0.3.0 itself before the OTA model's 2× floor
(state version 3, built from commit 3e1bd15), both at 1×: ota-1x (OTA) must open at 2×, which it
runs at now (and sounds different: 69 samples later, exact near the top of the range), clean-1x
(Clean) keeps 1× and sounds as it did:

```
python3 tests/state_compat.py target/bundled/Semla.clap --compare OLD/Semla.clap --only state-version3
```

with `OLD` a build of 3e1bd15.

`state-version6-*.json` were saved by Semla 0.5.0 itself (state version 6, built from commit eef43cc):
ota (the envelope on notes, with velocity and Keytrack), clean (at 1x, with Legato), and the
trigger Audio with Mix and Free noise at 4x (audio-noise-4x). They get Vintage 0 % and the seed 1, and
must sound as they did, also with notes:

```
python3 tests/state_compat.py target/bundled/Semla.clap --compare OLD/Semla.clap --notes
```

with `OLD` a build of eef43cc.

`state-version7-*.json` were saved by Semla 0.6.0 itself (state version 7, built from commit 658d17b):
ota-vintage (the envelope on notes, Vintage 50 %), clean (at 1x, Mode between notch and high-pass,
Legato), and the trigger Audio with Mix, Free noise and Vintage 100 % at 4x (audio-noise-4x), each
with a seed of its own. They keep it, get Seq off and an empty pattern, and must sound as they did,
also with notes and with the host playing (`--notes`, `--play`, with `OLD` a build of 658d17b).

`state-version8-*.json` were saved by Semla 0.7.0 itself (state version 8, built from commit 85a4e31):
ota-keytrack (Keytrack 75 % on notes, a pattern at 1/16T with Swing and Smooth), clean-legato (at 1x,
Keytrack 100 %, Legato), and seq-4x (the trigger Seq, Length 11, Mix). They keep it all, the pattern too, get
Note Priority Last and Glide 0, and must sound as they did, also with `--notes` and `--play` (with `OLD` a
build of 85a4e31).

`state-version9-*.json` were saved by Semla 0.8.0 itself (state version 9, built from commit b3e8d63):
ota-low-glide (Note Priority Low, Glide 250 ms, a pattern playing), clean-legato-glide (at 1x, Last, Glide 62.5
ms, the envelope's Legato), and seq-high-4x (the trigger Seq, High, Glide 500 ms). They keep it all and get Glide
Mode Always, and must sound as they did, also with `--notes` and `--play` (with `OLD` a build of b3e8d63).

`state-version10-*.json` were saved by Semla 0.9.0 itself (state version 10, built from commit 0459d60):
ota-notch-pad (Mode 0.25, Vintage, Glide Mode Legato, the sequencer panel unfolded), clean-1x-seq (at 1x, the
sequencer playing), and bp-audio-noise-4x (BP, the trigger Audio, Mix and noise at 4x, a window of another size). They keep it
all and get Low Cut 20 Hz, Tone 20 kHz and 12 dB, and must sound as they did, also with `--notes` and `--play` (with `OLD` a
build of 0459d60).

`state-version11-*.json` were saved by Semla 0.10.0 itself (state version 11, built from commit 0459d60 with 0.10.0's
changes, which weren't committed yet): ota-audio-keytrack (the trigger Audio, Keytrack 100 %, Glide 250 ms, Legato) and
clean-1x-seq-keytrack (the trigger Seq with the sequencer on, Keytrack 75 %, Low), whose Keytrack was dimmed and did
nothing, and note-tone-4x (the trigger Note, Keytrack, Low Cut, Tone and 24 dB). They keep it all and get
`keytrack_note_only` true, with which the first two must go on standing still: `--notes` and `--play` (with `OLD` a
build of 0.10.0).

`state-version12-*.json` were saved by Semla 0.10.1 itself (state version 12, built from commit d28c48d in a temporary
worktree): ota-tone-24 (Tone 1.8 kHz at 24 dB, Low Cut, Vintage), clean-1x-seq (at 1x, Tone 3.2 kHz at 12 dB, the sequencer playing,
its panel unfolded), and audio-old-keytrack-4x (BP, Tone open, `keytrack_note_only` true). They keep it all and get Tone Model
Clean, Tone Res 0 and Bass Comp 0, and must sound as they did, also with `--notes` and `--play` (with `OLD` a build of d28c48d).

`state-version13-*.json` were saved by Semla 0.11.2 itself (state version 13, built from commit cc71a93, v0.11.2): ota-ladder (Tone Model
Ladder with Tone Res and Bass Comp, the sequencer panel unfolded), clean-1x-seq (at 1x, the sequencer playing), and
bp-audio-noise-4x (BP, the trigger Audio, noise, Ladder at 4x). They keep it all and get `fine_drag` false and
Cutoff Fine 0, and must sound as they did, also with `--notes` and `--play` (with `OLD` a build of cc71a93).

`state-version14-*.json` were saved by Semla 0.11.3 itself (state version 14, commit 21e7213, v0.11.3): the three of version 13
with Cutoff Fine at 25, -37.5 and 100 cents, ota-ladder also at full Resonance and Drive 12 dB, and `fine_drag` true in two. They keep it
all and get Asymmetry 0, and must sound as they did, also with `--notes` and `--play` (with `OLD` a build of 21e7213).

Before the format changes again, save a project in Bitwig with the released version and keep its
state here as well.
