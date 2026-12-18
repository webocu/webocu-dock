# Build (docker and make only)

```sh
make            # the targets
make build      # desktop binary + TV binary + ipk
make check      # lint (rustfmt, clippy for desktop and ARM, sh -n) + tests + ARM build + ipk
make shot KEYS="D D O T120"   # a simulator frame -> build/shot.png (PREFS=file.json for settings)
make sim        # the dock in a desktop window (WSLg/X11): arrows, Enter, Esc = Back, M = menu, R = relaunch
make ipk        # -> dist/webocu.dock_<version>_arm.ipk
make clean      # target/, dist/, build/pkg and build/'s loose files (keeps SDL, the crate cache, fixtures/)
make distclean  # also all of build/
make purge      # also fixtures/, the Docker image and the bound TV (the volume webocu-dock-home)
```

`make shot` keys: `U D L R` arrows, `O` OK, `B` Back, `Y` the menu key, `A` wait for the launch's
reply, `M<x>,<y>` the pointer, `C` a click, `T<ms>` the capture time after the last key.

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

`make tv-fixtures` pulls four things from the TV, read only:
- `listApps`;
- the inputs;
- the icons they name;
- the LG Smart UI fonts.

They go to `fixtures/`, which stays untracked. Afterwards the simulator and `make shot` draw the
TV's real apps.
