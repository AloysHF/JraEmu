# Android Libretro Core

The JraEmu libretro core can be built for Android so it loads in
Android RetroArch-based frontends.

> **Status: experimental.** The core loads `.jra` package metadata and
> presents a frame, but does not boot the native runtime yet; see
> [RetroArch Core](RetroArch-Core.md) and [Game Compatibility](Game-Compatibility.md).

## Install in RetroArch on Android

Availability in RetroArch's Core Downloader is not assumed; install a core you
built or obtained from the [Releases](https://github.com/AloysHF/JraEmu/releases)
page (when available) manually.

1. **Obtain** `jraemu_libretro_android.so` matching your device's ABI (most
   modern devices are `arm64-v8a`). The nightly archive
   `jraemu-android-libretro.tar.gz` contains all four ABIs under
   `jraemu-android/<abi>/`.
2. **Install the core**: copy it into RetroArch's `cores/<abi>/` directory
   (typically `/storage/emulated/0/RetroArch/cores/` or the app's internal
   `cores/` path), and copy `jraemu_libretro.info` into RetroArch's `info/`
   directory.
3. **Load** a `.jra` application the same way as on desktop.

## Android host rules

The staged archive also includes `android.json`, a system profile used by
Android hosts in this emulator family. For JraEmu it declares:

- `schema: 1`, `core: "jraemu"`, `so_name: "libjraemu.so"`, `system: "jra"`,
  `display_name: { "en": "JRA (MTK Apple)", "zh": "JRA（MTK Apple）" }`
- supported extensions `jra` and `zip`; no firmware files
- input preset `dpad-abcd-select`
- portrait orientation and XRGB8888 pixel format
- the note that the libretro core is experimental and does not wire the
  native runtime yet

The libretro core currently loads `.jra` package metadata and presents a
blank frame only; audio output is silent and save states cover only the
pre-boot machine header.

## Building the Android core locally

Building for Android requires the [Android NDK](https://developer.android.com/ndk)
and [`cargo-ndk`](https://github.com/bbqsrc/cargo-ndk):

```bash
cargo install cargo-ndk
rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
export ANDROID_NDK_HOME=/path/to/android-ndk
# Android 15 devices require 16 KB page alignment for native libraries.
export RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"

# Build all four ABIs (artifacts land in target/<triple>/release/)
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86 -t x86_64 --platform 21 \
  build -p jraemu-libretro --release
```

Each ABI produces `libjraemu.so`; rename it to
`jraemu_libretro_android.so` when installing into RetroArch on Android.

## Notes for Android hosts

- Load failures are reported through the core log.
- Save states currently cover only the pre-boot machine header; the native
  runtime cannot be serialized yet.
- Audio output is silent.
- Cores should be linked with 16 KB page alignment for Android 15 devices (see
  the build command above).
