# Third-party notices

Code in Semla that comes from other projects and isn't a crate of its own. (The crates and the fonts: see
[THIRD_PARTY_LICENSES](THIRD_PARTY_LICENSES).)

## The filter

Semla's filter (`src/filter.rs`) is a port to Rust of the npm package
[`@audio/filter-oberheim`](https://www.npmjs.com/package/@audio/filter-oberheim) 1.3.0 (its
`oberheim.js` and `audio.js`), part of [audiojs/filter](https://github.com/audiojs/filter), by
Dmitry Iv. The package is released under the MIT License (its `package.json`: `"license":
"MIT"`; its README: "MIT © audiojs").

The npm tarball has no license file of its own. The text below is the `LICENSE` file of the
package's repository (github.com/audiojs/filter, branch master) as it stood at the time of the
port (2026-12-14), unchanged: a dedication, then the MIT License, which the dedication says it
does not override.

`tools/make_reference.mjs` runs the package itself (fetched with npm, not part of Semla) to make
the reference output in `tests/reference/`.

The libraries and fonts compiled into the plugin are listed, with their licenses, in
[THIRD_PARTY_LICENSES](THIRD_PARTY_LICENSES).

---

```
Kṛṣnized

This is a reminder that, in the absolute sense, all results of work belong to the Supreme.

While software and intellectual property (IP) require a formal license to define authorship,
responsibilities, or distribution limitations, these are temporary material designations.
The origin and destination of all ideas, as well as the ultimate owner of all results,
is the Supreme. The most meaningful action is to dedicate these results to the Supreme.
This process is known as Karma-Yoga and is described in BG 3.9, BG 12.10 and BG 18.46.

"Work done as a sacrifice for the Supreme must be performed;
otherwise, work binds one to the material world."

This license does not override or alter the terms specified by the material-level license below.

ॐ

---

MIT License

Copyright (c) Dmitry Iv

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## In the window layer

`vendor/baseview` (MIT or Apache-2.0) has files that come from other projects, under the Apache License 2.0. Its text is in
`vendor/baseview/LICENSE-APACHE` and in [THIRD_PARTY_LICENSES](THIRD_PARTY_LICENSES); the notices are kept in the files:

- Keyboard handling (`src/keyboard.rs` and `keyboard.rs` in `src/x11`, `src/win` and `src/macos`): copyright 2020 The Druid
  Authors, from [Druid](https://github.com/linebender/druid). `src/x11/keyboard.rs` is changed in Semla's copy (see
  [vendor/README.md](vendor/README.md)). According to their comments, parts of these files are based on code from Mozilla; the
  baseview project has the files marked as Apache-2.0.
- Reading window properties on Linux (`src/x11/xcb_connection/get_property.rs`): copyright 2024 The Winit contributors, from
  [winit](https://github.com/rust-windowing/winit), changed by the baseview contributors.
