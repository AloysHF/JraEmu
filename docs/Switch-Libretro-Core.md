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
`jraemu_libretro_libnx.nro` in `jraemu-switch1-libretro.tar.gz`. The raw
archive is uploaded as `jraemu-switch1-archive`.

`crates/jraemu-libretro/src/newlib.rs` supplies the glibc-side shims that
Rust's `aarch64-unknown-linux-gnu` std expects but newlib lacks or implements
with different numbers and layouts:

- error, allocation and memory: `__errno_location`, `posix_memalign` on
  `aligned_alloc`, anonymous `mmap64`/`munmap`, `mprotect`, `getauxval`
- filesystem layout translation: `stat64`/`fstat64`/`lstat64`/`fstatat64`
  and `open64`/`openat64`/`lseek64`/`unlinkat`, `dirfd`/`fdopendir`,
  `readv`/`writev`, `dlsym`
- directory entries: `readdir64` repacks newlib's smaller `struct dirent`
  into the glibc `dirent64` layout (`src/switch_dirent.rs`, covered by host
  layout tests)
- runtime: `syscall` (`getrandom` via libnx `randomGet`, `futex` by yielding),
  `getrandom`, `gettid`, `clock_gettime`/`clock_nanosleep` from the 19.2 MHz
  system tick and `gettimeofday`, `sysconf`, `pause`,
  `pthread_setname_np`, `sched_getaffinity`, `statx`, `dl_iterate_phdr`
- unwinder: minimal `_Unwind_*` stubs that abort on a panic, since the image
  has no unwinder std can use

The `libnx` feature is restricted to `aarch64-unknown-linux-gnu` via a
compile-time check, and the workflow's symbol gate is the source of truth for
the archive's undefined symbol set. The GitLab libnx job keeps
`allow_failure: true` until the NRO is verified on a console; the GitHub
Nightly Build and Release workflows treat the Switch 1 job as required and
publish its artifacts.

## Status

Both Switch builds share the core's current limitation: package loading and
frame presentation only, with the native runtime not yet booted from libretro.
A successful build is not a support claim.
