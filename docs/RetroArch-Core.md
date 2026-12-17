# RetroArch Core

## Supported Platforms

Windows, Linux, macOS, Android, iOS, webOS, Nintendo Switch, and WebAssembly
(EmulatorJS) via the libretro core.

## Build

```bash
cargo build --release -p jraemu-libretro
```

The built library (`jraemu.dll` / `libjraemu.so` / `libjraemu.dylib`) is
renamed to `jraemu_libretro.<ext>` and placed in RetroArch's `cores/`
directory, with `jraemu_libretro.info` in `info/`.

The install location is read from the `RETRO_ARCH_HOME` environment variable.
Only `$RETRO_ARCH_HOME/cores` and `$RETRO_ARCH_HOME/info` may be modified;
do not touch other parts of the RetroArch installation.

## Loading Content

Load a `.jra` package. `need_fullpath` is true and `block_extract` is true: the
frontend passes the package path and the core opens it directly.

## RetroPad Mapping

| RetroPad | Guest |
|---|---|
| D-pad | D-pad |
| A / Start | OK |
| B | Right soft key |
| X | Left soft key |
| Y | `#` |
| Select | `*` |
| L / R | Digits layer |

## Core Options

The libretro frontend loads packages but does not yet invoke the native
boot path used by the standalone and headless tools. No behavior-affecting
core options are exposed. Audio output is currently silent.

## Save States

`retro_serialize` / `retro_unserialize` use the same versioned, checksummed
envelope as the standalone core.
