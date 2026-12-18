# RetroArch Core

JraEmu ships a libretro core (`jraemu_libretro`). The core implements the
libretro ABI and loads `.jra` packages, but the current 0.1.0 build only loads
package metadata and presents the frame buffer: `retro_run` does not yet boot
the native runtime. The standalone and headless harnesses are the working way
to run applications today.

## Building

```bash
cargo build -p jraemu-libretro --release
```

The cdylib is named `jraemu`; copy it into RetroArch as
`jraemu_libretro.<ext>` (`dll` on Windows, `so` on Linux and Android, `dylib`
on macOS):

```text
target/release/jraemu.dll          → $RETRO_ARCH_HOME/cores/jraemu_libretro.dll
target/release/libjraemu.so        → $RETRO_ARCH_HOME/cores/jraemu_libretro.so
target/release/libjraemu.dylib     → $RETRO_ARCH_HOME/cores/jraemu_libretro.dylib
crates/jraemu-libretro/jraemu_libretro.info → $RETRO_ARCH_HOME/info/
```

The install location is read from the `RETRO_ARCH_HOME` environment variable.
Only `$RETRO_ARCH_HOME/cores` and `$RETRO_ARCH_HOME/info` may be modified; do
not touch other parts of the RetroArch installation.

Prebuilt cores for Windows, macOS, Linux (x86_64, aarch64, i686, armhf),
Android, iOS, webOS, Nintendo Switch, PlayStation Vita and the browser
(EmulatorJS) come from
the rolling `nightly-build` release. See [Switch Libretro
Core](Switch-Libretro-Core.md) for the Switch archives.
See [PS Vita Libretro Core](PSV-Libretro-Core.md) for the Vita VPK.

## Content

- Extensions: `.jra` (ZIP packages) and `.zip`
- `need_fullpath` and `block_extract` are true: the frontend passes the
  package path and the core opens it directly
- The `.jra` package must contain the `.aif` manifest and entry files

## Controls

The RetroPad mapping below is the intended layout for when input forwarding is
wired; keypad state is not yet read by `retro_run`.

| RetroPad | Guest key |
|---|---|
| D-pad | Direction keys |
| A / Start | OK / confirm |
| B | Right soft key |
| X | Left soft key |
| Y | `#` |
| Select | `*` |
| L / R | Digits layer |

## Core options

`jraemu_libretro.info` sets `core_options = "false"`. No behavior-affecting
core options are exposed and audio output is silent.

## Save states

`retro_serialize` / `retro_unserialize` use the same versioned, checksummed
`JRASTAT` envelope as the standalone core (one version at present). Save
states only cover the pre-boot machine header: the machine rejects save and
restore while a native runtime is active.

## Status and roadmap

| Capability | Current 0.1.0 behaviour |
|---|---|
| Load `.jra` package | Yes; metadata and screen geometry (240×320, 30 fps) |
| Present frame | Yes; XRGB8888 buffer, blank until runtime boot is wired |
| Guest execution | Pending: `retro_run` calls `run_frame` without booting |
| Input forwarding | Pending: `retro_input_poll` is called, results are unused |
| Live save states | Pending: rejected while the native runtime is active |
| Audio | Pending: silent |
