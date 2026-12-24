# vendor/

Copies of three crates with changes that plugins need, made for [Drumany](https://github.com/Zebaztian2525/drumany) and kept here for every plugin made from this starter. `Cargo.toml` puts them in place of the
originals with `[patch]` sections, so every crate that depends on them (nih-plug's included)
gets these copies. Each keeps its own license file; all are listed in `THIRD_PARTY_LICENSES`.

## nih_plug_egui

From [nih-plug](https://github.com/robbert-vdh/nih-plug), rev
`de421011f41a6d10fc8c7a6084e4f4dee0143683` (ISC).

Why: so that egui's built-in fonts really are left out. The plugin draws only Open Sans
(`assets/fonts/`), and turning off nih_plug_egui's `default_fonts` feature isn't enough on its
own: nih_plug_egui depends on egui-baseview with its default features, and those turn
`default_fonts` back on.

Changes:

- `Cargo.toml`: egui-baseview with `default-features = false` (the `opengl` feature and the
  rest are passed on as before), and `nih_plug` from git instead of from nih-plug's workspace.
- `src/widgets/param_slider.rs`: `1.0_f32` in one `Stroke::new`, which newer Rust versions
  warn about (and will refuse).
- `src/editor.rs`: the host is asked for the new size. The original clears the requested size before
  it asks, so `size()`, which says what to ask for, still gives the old one: the host is always one
  size behind. That hardly shows while the corner is dragged, but a window that changes its size in one
  step (Semla's sequencer panel) was cut off. And the size given to egui-baseview until the window's own
  event comes is in physical pixels, as it expects.
- `src/lib.rs`: `EguiState::set_requested_size` is public, so that a plugin can change its window's size.

Check: `python3 tests/window.py` (the sizes a host is asked for); `cargo tree -i epaint_default_fonts` finds nothing.

## egui-baseview

From [egui-baseview](https://github.com/BillyDM/egui-baseview), rev
`ec70c3fe6b2f070dcacbc22924431edbe24bd1c0` (MIT), the one nih_plug_egui uses.

Why: Cmd+click on macOS, files dropped on the window, dragging files out of it, and a Paste button.

- Cmd+click: egui-baseview sets egui's `command` modifier from Ctrl in every mouse event, on every
  system. On macOS Cmd is the command key (and Ctrl+click is a right-click), so Cmd+click arrived
  as a plain click (Ctrl+click, the usual "also" click, couldn't be done on a Mac).
- Dropped files: baseview reports files dragged over and dropped on the window, but
  egui-baseview ignores those events, so egui never saw them.
- Dragging out: an egui app has no way to reach baseview's window, where a drag out starts
  (baseview's `Window::start_drag`, added in the copy of baseview below).
- The clipboard: egui-baseview reads it only on Ctrl+V, for a text field, and doesn't say whether a copy
  went well.

Changes:

- `src/window.rs`, `update_modifiers`: on macOS, `command` and `mac_cmd` come from Cmd
  (baseview's `META`); elsewhere `command` comes from Ctrl as before. `ctrl` follows Ctrl
  everywhere.
- `src/window.rs`, `on_event`: baseview's `DragEntered` / `DragMoved` set egui's
  `hovered_files` (cleared by `DragLeft` and `DragDropped`), `DragDropped` adds the files to
  `dropped_files`, and these events answer `AcceptDrop(Copy)` (the source needs that to allow
  the drop on Windows and macOS).
- `src/window.rs` and `src/lib.rs`: `start_file_drag(ctx, paths)` leaves the paths in egui's
  context data; after the app's update in each frame the window takes them and calls baseview's
  `Window::start_drag`. `file_drag_supported()` says where that works (Linux and Windows). In
  egui's context rather than in `Queue` because nih_plug_egui doesn't hand `Queue` to the
  plugin.
- `src/window.rs` and `src/lib.rs`: `read_clipboard(ctx)` and `write_clipboard(ctx, text)`, asked for in the
  same way and done after the frame; in the next, `clipboard_answer(ctx)` gives the text, or says whether
  the copy went well. What isn't text (a picture) is an empty text.

Check: `python3 tests/clipboard.py` (in a display of its own: it takes over the clipboard).

## baseview

From [baseview](https://github.com/RustAudio/baseview), rev
`9a0b42c09d712777b2edb4c5e0cb6baf21e988f0` (MIT or Apache-2.0), the one egui-baseview uses.

Why: dropping files on the window on Linux, and dragging files out of it (Linux and Windows); and
finding out why a drop does nothing on Windows; and typing in the window on Linux. Five changes.

### 1. Dropping files on the window (X11)

This baseview takes dropped files on Windows and macOS but not on X11; baseview added that later,
in
[PR #187](https://github.com/RustAudio/baseview/pull/187) (merged June 2026, as
`b5f536e`), on top of a much newer baseview with large changes in between, so this copy takes only
that change instead of a newer baseview.

Change: PR #187's X11 drag and drop, taken as it was merged:

- New, unchanged from the PR: `src/x11/drag_n_drop.rs` (the XDND protocol: a drop of
  `text/uri-list` becomes baseview's `DragEntered` / `DragMoved` / `DragDropped` / `DragLeft`
  with the file paths) and `src/x11/xcb_connection/get_property.rs`. Both are derived from winit
  and keep their license notices.
- `src/x11/xcb_connection.rs`: the XDND atoms and `get_property`; `src/x11/window.rs`: the
  window says it takes drops (`XdndAware`), and `window_id` is visible in the crate;
  `src/x11/event_loop.rs`: the XDND client messages and `SelectionNotify` go to the drag and drop
  state; `src/x11/mod.rs`: the module; `Cargo.toml`: `percent-encoding` and `bytemuck`. The same
  edits as the PR's, made in this older code (one field list differs).
- `Cargo.toml`: the examples and the workspace are left out (the examples aren't copied), and
  `feature = "cargo-clippy"` is declared for the objc macros on macOS, which otherwise warn in
  every macOS build (Cargo hid them while baseview was a git dependency).

Checked on Linux in Bitwig: a `.mid` file dropped from Bitwig's browser and from the file manager
arrives with its path.

### 2. Dragging files out of the window (X11), a local change

Why: dragging a file out of the plugin (in Drumany: a pattern onto Bitwig as a MIDI clip). baseview can't start a drag on any system
yet (its [issue #348](https://github.com/RustAudio/baseview/issues/348)), and no crate with a
fitting license does it for a plain X11 window: the `drag` crate needs GTK on Linux, which a
plugin can't bring along. So this is written here from the
[XDND spec](https://www.freedesktop.org/wiki/Specifications/XDND/) (version 5), as the source side
of the target code above, and in baseview's own style so it could be offered upstream.

- API, `src/window.rs`: `Window::start_drag(&mut self, data: DropData) -> bool`. Call it while the
  left button is down; only `DropData::Files`. Returns `false` where it doesn't work: on macOS
  for now (Windows: see change 4). On X11 the window keeps getting the pointer's events during
  the drag.
- `src/x11/window.rs`: `start_drag` leaves the data in `WindowInner::drag_requested` (like
  `close_requested`); the event loop starts it right after the handler returns.
- New, `src/x11/drag_source.rs`: the drag. It owns `XdndSelection` and grabs the pointer; under
  the pointer, the first window from the top with `XdndAware` (or its `XdndProxy`) is the target,
  never our own window. It sends `XdndEnter` (type `text/uri-list`), `XdndPosition` (action copy,
  one at a time, each waiting for `XdndStatus`) and `XdndLeave`; the cursor shows whether the
  target takes the drop. On release over a target that takes it: `XdndDrop`, then it answers the
  target's `SelectionRequest` with `file://` URIs (and `TARGETS`) until `XdndFinished`. Every
  wait has a deadline (2 s for a status after the release, 10 s to finish), so a target that
  stops answering can't hold the drag. Not handled: Escape (release the button instead), and
  more than one type.
- `src/x11/event_loop.rs`: pointer moves and the left button's release also go to the drag
  (and on to the handler, as before); `XdndStatus`, `XdndFinished` and `SelectionRequest` go to
  it; the time of the latest pointer event is kept for starting it; deadlines are checked each
  frame.
- `src/x11/xcb_connection.rs`: the atoms `XdndProxy` and `TARGETS`; `src/x11/mod.rs`: the module.
- Test: `cargo test -p baseview --lib` (the `file://` URIs). The drag itself can only be tried
  by hand: drag a file out of the plugin onto the host or the file manager on Linux.

### 3. Dropping files on the window (Windows): log and fallback, a local change

Why: on Windows 11 (Bitwig, in VirtualBox) a dropped `.mid` did nothing at first. baseview called
`OleInitialize` and `RegisterDragDrop` without looking at the results, so if they failed nothing
said so. OLE drag and drop needs a single-threaded apartment; if the host has already made the
thread multithreaded, both fail.

- New, `src/win/drop_log.rs`: appends lines to `%TEMP%\clap-plugin-drop.log`, only if that file
  already exists (an empty one turns the log on): the build (the commit, for a
  GitHub Actions build), process and thread when a window opens, the COM apartment before `OleInitialize`, the results of `OleInitialize`
  and `RegisterDragDrop` (as hex, with the name of the expected ones), and each `DragEnter`, the
  first `DragOver` after it, `DragLeave`, `Drop` and `WM_DROPFILES` with the files and the
  answered effect. Also declares `OleUninitialize` and `ReleaseStgMedium`, which winapi 0.3
  lacks.
- `src/win/window.rs`, `register_drop_target`: logs as above. If `RegisterDragDrop` fails, the
  window takes `DragAcceptFiles` instead and lets `WM_DROPFILES` (and `WM_COPYDATA`,
  `WM_COPYGLOBALDATA`) through User Interface Privilege Isolation; `WM_DROPFILES` becomes
  `DragDropped`. That gives only the drop, no `DragEntered` / `DragMoved`, so no highlight
  while dragging over. `OleUninitialize` and `RevokeDragDrop` only when their counterparts
  succeeded.
- `src/win/drop_target.rs`: the log lines; the paths of an `HDROP` in `paths_of` (shared with
  `WM_DROPFILES`); the `STGMEDIUM` from `GetData` is released (it leaked).
  When the source doesn't give `CF_HDROP`, the formats it offers are logged and the older
  single-file format `FileNameW` is tried instead.
  The effects the source allows are logged with each answer (`DragOver` only when they change,
  and its count at `DragLeave` / `Drop`), and the answer is always one the source allows: an
  answer it doesn't allow counts as none, which turns the drop into a `DragLeave`.
- `Cargo.toml`: winapi features `processthreadsapi`, `objidlbase` and `winbase`.

### 4. Dragging files out of the window (Windows), a local change

Why: dragging files out on Windows too. OLE drag and drop, as Explorer
does it: the files as `CF_HDROP`.

- New, `src/win/drag_source.rs`: `drag_files(paths)` runs `DoDragDrop` (effect copy) with a data
  object that offers one format, `CF_HDROP` in `HGLOBAL` memory (`DROPFILES` and the paths in
  UTF-16), and a drop source: releasing the left button drops, Escape cancels, the cursors are
  the system's. Declares what winapi 0.3 lacks: `DoDragDrop`, `IDropSource`, `DROPFILES` and
  `SHCreateStdEnumFmtEtc` (for `EnumFormatEtc`). Logged to the drop log (change 3), if that's on.
- `src/win/window.rs`: `Window::start_drag` queues the drag as a deferred task, so it starts after
  the handler has returned (`DoDragDrop` runs its own message loop until the drop, and frames
  are still drawn in it). `DoDragDrop` takes the pointer, so the window gets no moves meanwhile
  and misses the left button's release: afterwards the handler gets that release and the
  pointer's position (or `CursorLeft`); after Escape with the button still down, the window takes
  the pointer back to get the release. The window's state is kept alive through the drag.
- `src/win/drop_target.rs`: while the window's own drag passes over it, it isn't a drop target
  (answers none, no events), as on X11.
- `src/window.rs`: `start_drag` on Windows too.
- Test: by hand only, drag a file out of the plugin onto the host on Windows.

### 5. Alt, Num Lock and the keyboard's layout (X11), a local change

Why: a value typed into a text field, opened with Alt+click. On X11 baseview never reported Alt or Num Lock, and it read
every keyboard as a US one: on a Swedish keyboard the key `-` gave `/`.

- `src/x11/keyboard.rs`, `key_mods`: Alt, Num Lock and Meta come from `MOD1`, `MOD2` and `MOD4`. They came from `BUTTON1`,
  `BUTTON2` and `BUTTON4`, which are the mouse's buttons (so Alt was reported while the left button was down).
- `src/x11/keyboard.rs`: a key that writes something is looked up with `XLookupString`, which follows the layout in use,
  Shift, AltGr, Num Lock and Caps Lock; the fixed US table is kept for the other keys, and as a fallback. A dead key is
  `Key::Dead`: accents aren't composed. A change of the *set* of layouts while the plugin is loaded isn't followed (a switch
  between those there are is).
- `src/x11/event_loop.rs`: the display goes to the conversion.
- Test: `cargo test -p baseview --lib`, and `python3 tests/window.py` after `setxkbmap se`.

## Using them in a plugin

Nothing to do for the fonts and Cmd+click. For files:

- **Dropped on the window:** egui's own `ctx.input(|i| i.raw.dropped_files)` (each with its
  `path`), and `hovered_files` while they are dragged over it.
- **Dragged out of the window:** add egui-baseview as a dependency of the plugin, at the rev
  nih_plug_egui uses and without default features (the `[patch]` makes it this copy):

  ```toml
  egui-baseview = { git = "https://github.com/BillyDM/egui-baseview.git", rev = "ec70c3fe6b2f070dcacbc22924431edbe24bd1c0", default-features = false }
  ```

  Then, while the left button is down (once the pointer has moved a little since the press),
  call `egui_baseview::start_file_drag(ctx, paths)` with files you have written; check
  `egui_baseview::file_drag_supported()` first (Linux and Windows).

## When updating nih-plug

These copies don't follow nih-plug: an update of nih-plug in `Cargo.lock` leaves them as they
are. So, when nih-plug is updated:

1. Copy nih_plug_egui from the new nih-plug rev, egui-baseview from the rev its `Cargo.toml`
   names, and baseview from the rev egui-baseview names, over these folders (keeping this
   README).
2. Make the changes above again, unless the originals have them by now; if they do, remove the
   copy and its `[patch]` section from `Cargo.toml`.
3. Update the revs here and in the comment at the top of each copy's `Cargo.toml`.
4. Check: `cargo tree -i epaint_default_fonts` finds nothing, the glyph test
   (`open_sans_has_every_character_of_the_texts`) passes, on a Mac Cmd+click arrives as
   `modifiers.command`, a file dropped on the window arrives in `dropped_files` (Linux and
   Windows), and a file dragged out lands in the host (Linux and Windows) if the plugin does that; `tests/window.py` passes with
   `setxkbmap se` (typing, Linux).
5. Regenerate `THIRD_PARTY_LICENSES` (see `about.toml`).

## To report to nih-plug: a host's text can crash the plugin

Not a change here: nih-plug itself isn't copied. Semla keeps clear of it in its own code (`src/text.rs`, which every
parameter's `with_string_to_value` goes through). Not reported yet. Seen in rev
`de421011f41a6d10fc8c7a6084e4f4dee0143683`.

**`formatters::s2v_i32_note_formatter()` panics on text that isn't ASCII**, and so does `s2v_f32_hz_then_khz()`, which tries it
first. `src/formatters.rs`:

```rust
if string.len() > 2 && &string[1..2] == "#" {
    (&string[..2], &string[2..])
} else {
    (&string[..1], &string[1..])
}
```

`len()` and the slices count bytes, so a character of more than one byte at the start (or second, with three bytes or more)
is cut in two: `byte index 1 is not a char boundary; it is inside 'å'`.

- To reproduce: a `FloatParam` with `.with_string_to_value(formatters::s2v_f32_hz_then_khz())`, and "å" typed as its value in the
  host. Or directly: `formatters::s2v_i32_note_formatter()("å")`.
- What happens: CLAP's `clap_plugin_params.text_to_value` calls it on the host's thread, and the panic can't leave the
  `extern "C"` function: the process aborts, and the host, or its plugin process, with it.
- Expected: `None`, so that `text_to_value` returns false.
- A fix: `string.get(1..2) == Some("#")`, and `string.split_at_checked(1)?` (and `(2)`) in place of the slices.

Found in the same functions, without a crash in a release build:

- `s2v_i32_note_formatter`: `note_id + (12 * (octave + 1))` overflows an `i32` for "C2147483647" (a panic with overflow checks on).
- `s2v_f32_hz_then_khz`: only the text before a comma is read, so "1,2 kHz" is 1 Hz. "1.2k" is 1.2 Hz: the k is trimmed but
  not counted.
- `FloatParam` without a `string_to_value`: "nan" is parsed, and `clamp` keeps it, so the host is given NaN.
- `BoolParam` without one: any unknown text is `Some(false)`, not `None`.

Test: `python3 tests/value_text.py target/bundled/Semla.clap`. When nih-plug is updated, Semla's own reading can stay.
