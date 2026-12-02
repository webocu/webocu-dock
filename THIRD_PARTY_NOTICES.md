# Third-party notices

WebOCU Dock is MIT-licensed (see LICENSE). The package and the binary also carry:

| Component | Licence | Where |
|---|---|---|
| [SDL-webOS](https://github.com/webosbrew/SDL-webOS) 2.30.12 (`release-2.30.12-webos.6`), SDL 2 with webOS support, plus `tools/sdl-webos-dock.patch` | zlib | `lib/libSDL2-2.0.so.0` |
| [png](https://crates.io/crates/png) and its dependencies (fdeflate, flate2, miniz_oxide, crc32fast, adler2, bitflags, simd-adler32) | MIT or Apache-2.0 | linked into the binary |
| [ab_glyph](https://crates.io/crates/ab_glyph) (with ab_glyph_rasterizer, owned_ttf_parser, ttf-parser) | Apache-2.0 / MIT or Apache-2.0 | linked into the binary |
| [serde_json](https://crates.io/crates/serde_json), [libc](https://crates.io/crates/libc) | MIT or Apache-2.0 | linked into the binary |
| **libinputhookpp.so**, the input hook library of the [Input Hook](https://github.com/webosbrew/input-hook) app (binary, as shipped by it) | GPL-3.0, a separate file: nothing here links against it | `homehook/` and `licenses/inputhookpp-GPL-3.0.txt` |
| **ezinject**, a process injector, © 2021 Stefano Moioli (binary) | zlib-style | `homehook/` and `licenses/ezinject-COPYING.txt` |
| **lginputhook**, © 2023 simon_34545 | BSD-3-Clause | `licenses/lginputhook-BSD-3-Clause.txt` |
| `homehook/homehook.sh`, webocu-dock's key engine, adapted from [Hearth](https://github.com/rudra-avatar/Hearth) | MIT | `homehook/` |
| The line glyphs `assets/svg/icon-*.svg` (rendered into `assets/icon-*.png`), the pictures `assets/{pane,rail}-*.png` and the app icons: WebOCU Dock's own, as 0.3 shipped them | MIT | linked into the binary / the package |
| `assets/svg/icon-eco.svg`, the Lucide icon `leaf`, © Lucide Contributors, portions © Cole Bemis | ISC | linked into the binary; `licenses/lucide-LICENSE.txt` |

Not shipped: the TV's own libraries (libhelpers, Wayland, EGL/GLES, glibc) and fonts (LG Smart UI)
are used from the TV at run time.

SDL's licence (zlib):

> This software is provided 'as-is', without any express or implied warranty. In no event will the
> authors be held liable for any damages arising from the use of this software.
>
> Permission is granted to anyone to use this software for any purpose, including commercial
> applications, and to alter it and redistribute it freely, subject to the following restrictions:
>
> 1. The origin of this software must not be misrepresented; you must not claim that you wrote the
>    original software. If you use this software in a product, an acknowledgment in the product
>    documentation would be appreciated but is not required.
> 2. Altered source versions must be plainly marked as such, and must not be misrepresented as being
>    the original software.
> 3. This notice may not be removed or altered from any source distribution.

The HOME button (Settings -> General) injects `libinputhookpp.so` into the TV's input processes with
`ezinject`, in memory only, as webocu-dock and the Input Hook app do. If you redistribute the package,
you take on the GPL-3.0 obligations for that file, including offering its source (the Input Hook
project's).

The altered SDL source is marked: the patch's changes carry "WebOCU Dock" comments.
