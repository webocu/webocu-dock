# How it works

An overlay app launcher for webOS TV: a dock at the edge of the picture, driven by the remote or the
Magic Remote pointer, drawn over whatever is on the screen without stopping the video. A native
webOS app in Rust and SDL2, drawn on the TV's GPU. It reads the list of apps (and the TV's inputs)
through Luna and starts them; on a rooted TV the HOME button can open it.

Since 0.4 it is a native app; 0.3.x was a web app with the same id (see
[Compared with 0.3](compared-with-0.3.md)).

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
