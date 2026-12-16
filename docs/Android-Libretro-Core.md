# Android Libretro Core

Built with `cargo-ndk` across four ABIs. Android 15 requires 16 KB page
alignment.

```bash
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86 -t x86_64 --platform 21 \
  build -p jraemu-libretro --release
RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384" # required for Android 15
```

Each ABI produces `jraemu_libretro_android.so`, shipped with `android.json`
(pixel format `xrgb8888`, `dpad-abcd-select` preset).
