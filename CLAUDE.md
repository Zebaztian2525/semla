# Working on this plugin

Rules for Claude (and anyone else) working in this repository.

## How we work

- **A public project**, under the MIT License. The owner alone pushes, tags and publishes: don't push, don't add or
  change remotes, don't use `gh` to change anything. Everything in the repository, commit messages too, can be read by anyone.
- **Checked locally first** (below). On GitHub `.github/workflows/` then runs the tests for every push to `main` and every
  pull request (`test.yml`), and builds the release for all three systems when a version tag is pushed (`release.yml`).
- **CLAP only.** No VST3 or other formats; `README.md` says what is supported.
- **One thing at a time.** Each request is one change: finish it and check it before the next.
- **Commit only when the owner asks.** Never tag.
- Answer in the language the owner writes in. Code, comments, commit messages, issues and
  documentation are in English (user-facing texts in both English and Swedish, see below).
- Work only in this repository. Don't put personal details (email addresses and the like) in
  anything that leaves the machine.

## Every change

- **Texts:** every text the user sees goes in `src/i18n.rs`, in English and Swedish. Parameter
  names stay English.
- **Help tips:** every control gets one (`help::tip` / `help::tip_at`), in both languages.
- **The manual** (`docs/MANUAL.md`) and its quick reference follow every change the user can
  see; pictures are regenerated (below). README when the feature list changes.
- **The filter** (`src/filter.rs`) stays a faithful port of `@audio/filter-oberheim`: the
  reference test compares it sample by sample. A deliberate difference is written in the
  module's docs (and the reference regenerated with `tools/make_reference.mjs` if the package
  changes). It doesn't depend on nih-plug. It is the model Clean; the OTA model is `src/ota.rs`,
  calibrated against it at low levels. `src/engine.rs` (Drive, oversampling, Output, the
  protection) must keep giving 0.1.0's samples with 0.1.0's settings (tested).
- **The name:** "Oberheim" is a trademark: never in the plugin's name or its window.
- **Tests** for what the change does. The layout test must cover new panels and states: every
  text fits at the smallest window size in both languages.
- **Saved state:** a change of `src/state.rs`'s format bumps `STATE_VERSION`, adds the migration,
  and keeps an old state as a fixture (`tests/fixtures/`). Never change a parameter's `#[id]`
  or the CLAP ID: saved projects find them by these.
- **vendor/:** a change there is described in `vendor/README.md`.
- **Licenses:** code taken from others is credited in `THIRD_PARTY_NOTICES.md`; only licenses that go with MIT.

## Checks before a commit

```
cargo fmt --check
cargo clippy --all-targets            # no warnings
cargo test --locked
cargo check --target x86_64-pc-windows-gnu --lib
cargo check --target x86_64-apple-darwin --lib
cargo xtask bundle semla --release
python3 tests/state_compat.py target/bundled/Semla.clap
python3 tests/value_text.py target/bundled/Semla.clap
python3 tests/note_input.py target/bundled/Semla.clap
python3 tests/vintage.py target/bundled/Semla.clap
python3 tests/sequencer.py target/bundled/Semla.clap
python3 tests/window.py target/bundled/Semla.clap   # opens a window; its docs: how to keep it off the screen
python3 tests/clipboard.py target/bundled/Semla.clap   # the same, and it takes over the clipboard: only off the screen
cp -r target/bundled/Semla.clap ~/.clap/
```

`clap-info target/bundled/Semla.clap` shows what the host sees (ports, parameters). For an
instrument add `--other-ext false`: clap-info crashes on its audio port config without a main
input (a NULL port type, which CLAP allows there), not the host.

Pictures for the README and the manual:

```
cargo test render_manual_images -- --ignored
python3 tools/ppm_to_png.py target/manual/overview.ppm docs/images/overview.png 0 0 860 560 1
python3 tools/ppm_to_png.py target/manual/sequencer.ppm docs/images/sequencer.png 0 0 1296 560 1
```

## A version

A new version: `version` in `Cargo.toml` (and the plugin's line in `Cargo.lock` and
`THIRD_PARTY_LICENSES`), and a `## X.Y.Z – date` entry at the top of `CHANGELOG.md`. New
dependencies: regenerate `THIRD_PARTY_LICENSES` (see `about.toml`).
