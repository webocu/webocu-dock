# WebOCU Dock

An overlay app launcher for webOS TV: a dock at the edge of the picture, driven by the remote or the
Magic Remote pointer, drawn over whatever is on the screen without stopping the video. A native
webOS app in Rust and SDL2, drawn on the TV's GPU. It reads the list of apps (and the TV's inputs)
through Luna and starts them; on a rooted TV the HOME button can open it.

Since 0.4 it is a native app; 0.3.x was a web app with the same id (see
[Compared with 0.3](#compared-with-03-web)).

| | |
|---|---|
| App id | `webocu.dock` (the same as the 0.3 web app, which it replaces) |
| Package | ipk, `type: native`; the app runs in the Developer Mode jail |
| Root | optional, through the Homebrew Channel (`luna://org.webosbrew.hbchannel.service/exec`): the icons, the full list, the HOME button |
| Licence | MIT; SDL-webOS (zlib) is bundled, see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) |

## Install

### From the Homebrew Channel (rooted TV)

1. Open the Homebrew Channel, then **Settings → Add repository**.
2. Enter `https://webocu.github.io/`
3. Open **WebOCU Dock** in the list and press **Install**.

The repository is the catalog of the WebOCU apps
([webocu/webocu.github.io](https://github.com/webocu/webocu.github.io)); the package itself is the
`.ipk` of the release, and the TV checks its hash.

### With the webOS CLI (Developer Mode or root)

Download `webocu.dock_<version>_arm.ipk` from
[Releases](https://github.com/webocu/webocu-dock/releases), then:

```sh
ares-install --device tv webocu.dock_<version>_arm.ipk
ares-launch  --device tv webocu.dock
```

On a rooted TV `make tv-install TV=<ip>` installs it over ssh (see [On the TV](#on-the-tv)).
Without root the dock still works: it shows the launch points with letter tiles instead of icons.

## How it works

- **Window and input.** The bundled [SDL-webOS](https://github.com/webosbrew/SDL-webOS) 2.30.12
  (built by `make sdl`, with `SDL_WEBOS_BROKEN_ABI=OFF`) registers the app with the app manager and
  delivers the remote's keys. `tools/sdl-webos-dock.patch` adds four things:
  - the `SDL_WEBOS_WINDOW_TYPE` hint, which sets the surface's `_WEBOS_WINDOW_TYPE`;
  - `SDL_MinimizeWindow` for the webOS shell;
  - an `SDL_USEREVENT` with code `'RLNC'` on a relaunch;
  - `SDL_ShowWindow` after `SDL_HideWindow`: it makes the webOS shell surfaces again, which the hide
    destroys. Without it, the window shown again called them through NULL and the app crashed, so
    the HOME button had to be pressed twice.

  The binary finds the library in `lib/` through DT_RPATH. RUNPATH would lose to the jail's
  `LD_LIBRARY_PATH=/usr/lib…`, and LG's own SDL would load instead.
- **Over the picture.** The window is a `_WEBOS_WINDOW_TYPE_POPUP`, and `appinfo.json` says
  `"defaultWindowType": "popup"` and `"transparent": true`, as the web dock's does. The app
  manager reads those and leaves the app under the dock in front, so a video keeps playing. As a
  card, the dock took the screen: everything around the panel was black and the video stopped.
  The surface has an 8-bit alpha channel (`SDL_GL_ALPHA_SIZE`).
- **Staying in memory.** Back, an idle timeout or a started app hide the window (`SDL_HideWindow`),
  and the process keeps running. Launching the dock again (`make tv-launch`, later a remote key)
  relaunches it: the patch's `RLNC` event shows the window, and the entrance plays.
- **The list.** In the jail, `listApps` is refused and other apps' folders cannot be seen. So the
  app asks the Homebrew Channel to run `scripts/collect.sh` as root, which does two things:
  - writes `listApps` to `<app>/cache/apps.json`;
  - copies the icons to `<app>/cache/icons/<id>.png`.

  The app reads both from its own folder, so the next start draws the list at once from the cache.

  Without root, the app falls back to `listLaunchPoints` and shows a letter tile for each app.

  The filter and the order are the web dock's: no system apps, no hidden ones, sorted by title.
- **Starting an app.** The app first calls `com.webos.service.applicationmanager/launch` itself,
  then `com.webos.applicationManager/launch`. If both fail, it runs `luna-send` as root.
- **Drawing.** Everything is drawn through `SDL_Renderer` (GLES2 on the TV) at a 1920×1080 logical
  size:
  - PNG is decoded with the `png` crate, and text is rasterised with `ab_glyph`, using the TV's
    LG Smart UI fonts. Nothing comes from SDL2_image or SDL2_ttf, so the binary depends only on
    libc and our SDL;
  - the shapes are baked on the CPU from the web dock's CSS (`src/ui.rs`, `src/layout.rs`).
- **Clock.** The clock uses the TV's UTC offset from `com.palm.systemservice/time/getSystemTime`.

### The dock and its settings

The dock and the Settings window follow the web dock's CSS and scripts. The window opens from the
foot's Settings button (or the Settings item of the submenu). The yellow button hides the app, as
the web dock's menu key does.

| Section | Rows |
|---|---|
| Apps | open webOS Home, read the list again, and a switch and a place (OK, then ▲ ▼) for every app and TV input; inputs start hidden |
| General | language (TV settings by default, or English, Russian, German, Spanish, French, Polish, Serbian, Ukrainian), clock and date (format, size, accent, bold), close when inactive, focus on open, reset, the HOME button |
| Appearance | theme (dark, contrast, 28 accents), backgrounds and transparency, dock (columns, rows, side, offsets, entrance effect, magnification), hints (for apps, buttons, submenu; time, place, style, effect, accent text and border), quick launch (buttons 1–4, submenu items 1–8), notifications (top/bottom, alignment) |
| About | version, author, licence |

- **Storage.** The settings are one JSON file in the app's data folder,
  `/media/developer/apps/var/lib/webocu/webocu.dock/settings.json`. The Developer Mode jail
  mounts `/media/developer` writable, and the file outlives reinstalls. Keys and values are the
  web dock's.
- **The HOME button** ("HOME opens the dock (key hook)", rooted TVs). It runs `scripts/collect.sh home
  on|off` as root:
  - in `/home/root/.config/lginputhook/keybinds.json` it maps key 773 to `launch webocu.dock`;
  - it starts webocu-dock's key engine (`homehook/homehook.sh`), which injects the Input Hook library
    with `ezinject`;
  - it links the engine from `/var/lib/webosbrew/init.d` so it starts at boot.

  One key opens one app: turning it on here takes it from the web dock. A reset leaves it as it is,
  since it changes the TV. The web dock's other way (the system's Home app setting) works on webOS
  4.x only and is left out.
- **Strings.** `assets/strings.tsv`: a header `key en ru de es fr pl sr uk`, then one row per key
  with a cell per language, tab-separated and edited by hand. An empty cell reads as English. The
  tests check that every row has a cell per language and its English.
- **Language.** `TV settings` (the default) takes the TV's menu language (`localeInfo` through Luna,
  as the app, then as root) once, at the first start, and keeps it in `tvLanguage`; English when the
  TV cannot tell within 1.5 s or speaks a language the app lacks. It is asked again after a reset or
  when the choice comes back to `TV settings`.
- **Glyphs and pictures.** The line glyphs are `assets/svg/icon-*.svg`; `make glyphs` renders them
  into `assets/icon-*.png`. The background pictures are `assets/{pane,rail}-{dark,light}.png`.

**The pointer, in the dock and the window**
- Hovering moves the focus, and a click is OK.
- A click beside the dock or the window hides the app.
- The wheel scrolls.
- A pointer that was already on the screen when the dock came up moves nothing until it is moved
  by 4px.

## Compared with 0.3 (web)

The settings file, keys and values are the 0.3 web dock's, and the look follows its CSS.

**Left out**
- **Tweaks:** root service, app id switch, the WAM window type, keepalive. None of it applies to a
  native app; only the HOME button moved, into General.
- **Autostart.**
- **SSAP pairing:** root reads the list.
- **Bulgarian, Croatian, Portuguese and Chinese.**

**Different**
- **Language:** the TV's language by default instead of English.
- **Magnification:** the icons swell only under the pointer (Magic Remote or mouse), never under
  the focus of the arrows.
- **Transparency:** applied element by element, not to the layer as a whole.

## Build (docker and make only)

```sh
make            # the targets
make build      # desktop binary + TV binary + ipk
make check      # lint (rustfmt, clippy for desktop and ARM, sh -n) + tests + ARM build + ipk
make shot KEYS="D D O T120"   # a simulator frame -> build/shot.png (PREFS=file.json for settings)
make sim        # the dock in a desktop window (WSLg/X11): arrows, Enter, Esc = Back, M = menu, R = relaunch
make ipk        # -> dist/webocu.dock_<version>_arm.ipk
make clean      # target/, dist/, build/pkg and build/'s loose files (keeps SDL, the crate cache, fixtures/)
make distclean  # also all of build/
make purge      # also fixtures/ and the Docker image
```

The first `make` builds the image `webocu-dock-build:1` (the webosbrew NDK, Rust, SDL dev
libraries), and `make sdl` builds SDL-webOS into `build/sdl`. The crate cache lives in `build/cargo`.
The ARM target is `armv7-unknown-linux-gnueabi` on stable Rust, pinned to 1.100.0 in the image.
Its std already uses ARMv7 barriers, and `make arm` checks that the binary has no `p15` instruction.

`.cargo/config.toml` turns the target's `+soft-float` off and sets `target-cpu=cortex-a9`. That keeps
the soft-float calling convention of the TV's libraries (softfp) but uses the hardware FPU. With
software floating point, baking the textures put the first frame at about 2.5s on the TV; with the
FPU it is at about 0.7s. rustc warns that this switch is being phased out, which is why the
toolchain is pinned.

`src/compat.rs` supplies `getauxval`, which the NDK's glibc 2.12 lacks.

`make tv-fixtures TV=…` pulls four things from the TV, read only:
- `listApps`;
- the inputs;
- the icons they name;
- the LG Smart UI fonts.

They go to `fixtures/`, which stays untracked. Afterwards the simulator and `make shot` draw the
TV's real apps.

## On the TV

`tv-fixtures`, `tv-info` and `tv-log` only read. The other targets change the TV.

| Target | What it does |
|---|---|
| `make tv-info TV=<ip>` | read only: firmware, fonts, libraries, jail config, window types the compositor knows, foreground app, the start of `listApps` |
| `make tv-log TV=<ip>` | read only: the app's log (`/var/palm/jail/webocu.dock/tmp/webocu-dock.log`) |
| `make tv-fixtures TV=<ip>` | read only: see above |
| `make deploy TV=<ip>` | builds, uploads and installs the ipk (`appInstallService/dev/install`), then launches it |
| `make tv-launch TV=<ip>` | launches the dock, or relaunches the running one |
| `make tv-install TV=<ip>` | installs the ipk in `dist/` without building |
| `make tv-close`, `make tv-uninstall` | closes the app, or removes it |
| `make tv-probe WT=card\|popup\|overlay` | restarts the app with diagnostics in the log and the given window type |
| `make tv-shot`, `make tv-key K=DOWN` | screenshot into `build/tv.jpg` (it writes a file in the TV's `/tmp`), or a remote key press |

SSH is `root@<TV>` on port 22. It uses the keys in `~/.ssh` by default; with `TV_PASS=…` the
password is handed to sshpass through the environment.

Launch params (and environment variables, for a manual start):

| Param | Environment | Values |
|---|---|---|
| `windowType` | `DOCK_WINDOW_TYPE` | `popup` (the default), `overlay`, `card` or a `_WEBOS_…` value |
| `hide` | `DOCK_HIDE` | `minimize` (the card's default), `window` (the default for a popup or an overlay), `none` |
| `probe` | `DOCK_PROBE=1` | `true`: environment, renderer, jail paths, Luna answers and every SDL event go to the log, plus a translucent red square in the middle |

## Verified

**On the TV** (webOS Hub 75WOS625D, webOS TV Lite 7.4.0, 2026-11-30):
- **Start-up:**
  - the window is a Wayland surface from SDL-webOS 2.30.12, and the jail loads our SDL through
    DT_RPATH;
  - the LG Smart UI fonts load in about 90ms;
  - the first frame comes at about 0.7s, drawn from the cache.
- **Root:** the Homebrew Channel's exec works from the jail.
  - `collect.sh` writes `listApps` (about 120KB) in about 0.2–0.3s;
  - copying the 14 icons takes about 0.3–0.8s;
  - the jail sees the cache in the app's folder.
- **Starting an app:** the jailed app may call
  `com.webos.service.applicationmanager/launch` itself; Home started in 12ms.
- **Keys:** arrows, OK (13) and Back (scancode 482) arrive.
- **Background and foreground:**
  - when another app comes up, the dock receives MINIMIZED and goes to the background;
  - coming back sends RESTORED, which replays the entrance and reads the list again;
  - Back (`hide=minimize`) is honoured by the compositor;
  - `make tv-launch` on the running dock arrives as the `RLNC` relaunch event in the same process.
- **The clock:** the UTC offset (60 min) is the same through the system service and localtime_r.
- **Fixed after the first test:**
  - **a crash at exit:** textures were freed after `SDL_Quit` had already freed them;
  - **an install while the app ran left the old files:** the install now closes the app and
    compares the binary's md5.

- **Pointer:** the Magic Remote pointer in the dock (hover, swell, click) was checked by the user.
- **Settings build:**
  - the list now has 19 entries, 14 apps and 5 inputs read through root;
  - the dock's background bakes in about 22ms;
  - the first frame comes at about 0.6s.

**In the desktop simulator only** (`make shot`, with the TV's fixtures, unit tests):
- **The Settings window:**
  - rail, pages, switches, sliders, lists with swatches, the reset dialog;
  - the pointer in the window.
- **The dock under settings:**
  - right side, columns, quick buttons and submenu, hint balloons;
  - the light theme;
  - Russian.

- **Popup** (2026-11-30): the dock is drawn over a playing video. That video's app stays the
  foreground app, according to `getForegroundAppInfo`. A card made the screen around the panel black
  and stopped the video.

**On the TV, by hand** (2026-12-01): the Settings window, the HOME button, and the language
(`TV settings` on a Russian TV, a chosen language at once).
