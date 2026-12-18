# Changelog

All notable changes to this project are documented in this file.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project
uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- `make tv-add TV=<address>` binds the TV once: its address and root's password are kept in an
  ares-setup-device profile, in the project's own Docker volume. The `tv-*` targets need no `TV=`
  after that. `make tv-list` and `make tv-remove` show and forget bound TVs.

### Fixed

- `make tv-info`, `tv-close`, `tv-launch`, `tv-key`, `tv-shot` and `tv-uninstall` ended without an
  error when the login to the TV failed.

## [0.4.1] - 2026-12-02

WebOCU Dock is now a native webOS app, written in Rust and drawn with SDL2 on the TV's GPU, under
the same app id, `webocu.dock`. It replaces the 0.3 web app. The package is
`webocu.dock_0.4.1_arm.ipk`.

Upgrading from 0.3: turn off the HOME button and the keep-alive in the web dock's Tweaks first (or
uninstall it), so that no hook of the web dock stays behind. The settings start from the defaults.

### Changed

- A native app in the Developer Mode jail: no web runtime and no helper service. It stays in memory
  when hidden and comes back at once; the first frame is drawn from its cache in about 0.7 s.
- Root, where the TV refuses the app, goes through the Homebrew Channel's exec: the list of apps
  with their icons, starting an app, the HOME button. Without root the dock shows the launch points
  with letter tiles.
- Settings → General → Language: **TV settings**, the default, takes the TV's menu language once, at
  the first start (English when the TV cannot tell quickly or speaks a language the dock lacks).
  English, Russian, German, Spanish, French, Polish, Serbian and Ukrainian can be chosen.
- The HOME button moved from Tweaks to General.
- The icons swell only under the pointer, not under the focus of the arrows.
- Transparency is applied element by element, not to the layer as a whole.

### Removed

- Tweaks: the helper service and its privileges, switching the app ID, the window type, keep-alive.
- Autostart.
- SSAP pairing (root reads the list instead).
- Bulgarian, Croatian, Portuguese and Chinese.

## [0.3.2] - 2026-11-13 - Initial public release

WebOCU Dock, an overlay app launcher for webOS TV. Also available from the Homebrew Channel catalog at
`https://webocu.github.io/`.

### Added

- The dock at the left or right edge of the picture with the icons of the installed user
  apps and the TV's inputs, driven by the remote and by the Magic Remote pointer.
- A grid of 1 to 7 columns and 3 to 7 rows, an offset from the edge, a vertical position and an
  entrance effect.
- Up to four quick buttons at the foot: webOS Home, webOS Settings, LG Store, Browser, Media
  Player, Home Dashboard, Eco mode, Sleep timer, Power Off, Restart, Screen Off, or a Submenu
  of up to eight items.
- Names of the icons as hints, in five styles and four effects.
- A clock and a date in the dock.
- Themes (dark, light, contrast), accent colours, background pictures and transparency.
- A Settings window: Applications, General, Appearance, Tweaks and About.
- Twelve languages.
- A helper service that lists and launches apps and reads icons, with a fallback chain for
  firmware where a Developer Mode app may not ask the application manager directly.
- Root features for rooted TVs: privileges for the helper service, keep-alive, switching the
  app ID, and the HOME button opening the dock.
- About: project address, the Homebrew Channel catalog, the related project (WebOCU Settings) and
  the credits with the addresses of the sources of the bundled third-party programs.
- Third-party notices with the origin, the SHA-256 and the corresponding source of the GPL-3.0
  library, and the MIT notice of Hearth, inside the package.

[Unreleased]: https://github.com/webocu/webocu-dock/compare/v0.4.1...HEAD
[0.4.1]: https://github.com/webocu/webocu-dock/releases/tag/v0.4.1
[0.3.2]: https://github.com/webocu/webocu-dock/releases/tag/v0.3.2
