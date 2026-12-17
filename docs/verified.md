# Verified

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
