# iOS Libretro Core

Build for device (`aarch64-apple-ios`) and simulator
(`x86_64-apple-ios` / `aarch64-apple-ios-sim`), then combine with `lipo`:

```bash
cargo build -p jraemu-libretro --release --target aarch64-apple-ios
cargo build -p jraemu-libretro --release --target aarch64-apple-ios-sim
lipo -create -output jraemu_libretro_ios.dylib <device> <simulator>
```

Inject the resulting dylib into RetroArch for iOS as described by the
RetroArch documentation. Simulator builds are shipped in a separate
`simulator/` directory.
