# Switch Libretro Core

Two Switch targets are supported by the CI matrix, matching the sibling
emulator projects.

## Switch 2 (libounce)

Built in the `libretro-build-libounce-devkitpro` container with a nightly
toolchain and `-Z build-std=std,panic_abort`. The static library is converted
with `elf2nro` and linked against libounce.

## Switch 1 (libnx)

The `libnx` feature enables the `aarch64-unknown-linux-gnu` static library
build with glibc-to-newlib compatibility shims (`src/newlib.rs`). The core is
statically linked into a RetroArch NRO built from source. Undefined symbols
are gated with `nm` to ensure they are provided by libnx, newlib, or libgcc.

The `libnx` feature is restricted to `aarch64-unknown-linux-gnu` via a
compile-time check.

Both Switch builds are marked `allow_failure` in the libretro buildbot until
verified on real hardware.
