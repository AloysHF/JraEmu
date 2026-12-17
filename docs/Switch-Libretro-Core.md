# Switch Libretro Core

Two Switch targets are supported by the build matrix.

## Switch 2 (libounce)

Built in the `libretro-build-libounce-devkitpro` container with a nightly
toolchain and `-Z build-std=std,panic_abort,panic_unwind`. The image's newlib
shim covers glibc functions std expects, initial-exec TLS is forced for
libounce's loader, and the resulting shared object is converted with `elf2nro`
and staged as `jraemu_libretro_libounce.nro`. The workflow verifies that no
dynamic TLS relocations remain and that every undefined symbol is provided by
libounce or its port libs.

## Switch 1 (libnx)

RetroArch on Switch statically links each core into its own NRO, so the CI job
produces `libjraemu.a` with the `libnx` feature for
`aarch64-unknown-linux-gnu` (staticlib only, no target linker), verifies that
every undefined symbol is provided by libnx, newlib or libgcc, then links the
archive into a RetroArch NRO built from source and stages
`jraemu_libretro_libnx.nro`.

`crates/jraemu-libretro/src/newlib.rs` currently supplies only the
`__errno_location` shim; the symbol gate in both the GitHub and GitLab jobs is
the source of truth for whether that is enough for the current dependency
set. The `libnx` feature is restricted to `aarch64-unknown-linux-gnu` via a
compile-time check.

## Status

Both Switch builds are marked `allow_failure` in the libretro buildbot until
verified on real hardware, and they inherit the core's current limitation:
package loading and frame presentation only, with the native runtime not yet
booted from libretro. A successful build is not a support claim.
