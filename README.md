<div align="center">
<img src="res/logo-banner.png" alt="JraEmu" width="600">

[![Website](https://img.shields.io/badge/website-github.io-blue)](https://aloyshf.github.io/JraEmu/)
[![CI](https://github.com/AloysHF/JraEmu/actions/workflows/ci.yml/badge.svg)](https://github.com/AloysHF/JraEmu/actions/workflows/ci.yml)
[![GitLab Pipeline](https://gitlab.com/AloysHF/JraEmu/badges/master/pipeline.svg)](https://gitlab.com/AloysHF/JraEmu)
[![Release](https://img.shields.io/github/v/release/AloysHF/JraEmu)](https://github.com/AloysHF/JraEmu/releases)
[![License](https://img.shields.io/badge/license-BSD--3-blue)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-2021-orange)](Cargo.toml)

</div>

# JraEmu

A Rust emulator for the **JRA / "apple" application platform** found on
MTK (MediaTek) feature phones. Applications are distributed as `.jra` ZIP
packages and installed into a `c:\apple\` directory on the device; this
project aims to run them on desktop, RetroArch, and in the browser.

> **Experimental (0.1.0)**. The pure Rust ARM/Thumb interpreter boots
> `abook` through its native bootstrap and renders a 240×320 menu.
> Key delivery and gameplay remain unverified. See
> [File formats](docs/Jra-File-Formats.md) and
> [Game compatibility](docs/Game-Compatibility.md).

Command, crate, and libretro core identifier: **`jraemu`**. Save-state
signature: `JRASTAT`.

## Features

- `.jra` ZIP package reader and on-device `apple/` directory scanner
- `.aif` TLV manifest parser (application name, entry point, icon, version)
- `.sig` metadata and application IDs, apple_data encryption and decryption
- `app.eda` XOR decoding, native ARM image parsing and relocation
- FA1CE101 bundle checksums and member decoding
- Bounded ARM/Thumb execution, guest heap, shell calls and timer callbacks
- PNG memory bitmaps, clipped drawing, Unicode text and RGB565 presentation
- AEDL resource container, monochrome bitmap font, and `apg/` chunk recognizers
- Keypad state tracking in the core
- Read-only guest filesystem backed by an in-memory resource snapshot
- Headless execution harness and deterministic inspection tools
- Standalone desktop frontend (minifb), libretro core (RetroArch), and
  EmulatorJS (browser) builds
- Cross-platform: Windows, Linux, macOS, Android, iOS, webOS, Nintendo
  Switch, and WebAssembly

## Usage

### Standalone

```bash
cargo run --release -p jraemu -- path/to/app.jra
jraemu path/to/app --scale 2 --virtual-keypad
```

Inspect metadata or capture a guest frame using the standalone frontend or tools.

```bash
jraemu path/to/app.jra --info
jraemu path/to/app.jra --headless --frames 120 --screenshot shot.png
cargo run -p jraemu-tools --bin jra_headless -- path/to/abook --frames 60 --instruction-limit 5000000 -S menu.png
```

The screenshot requires a successful guest display update. Unsupported calls,
instructions and exhausted budgets stop execution with an error. The engine
uses `image` for PNG decoding and `unifont` for substitute bitmap glyphs.

### RetroArch

Build the libretro core and place it in RetroArch's `cores/` directory (see
[RetroArch Core](docs/RetroArch-Core.md)). This frontend currently loads package metadata only. The install path is taken from
`RETRO_ARCH_HOME`; it is never hardcoded.

### Browser (EmulatorJS)

See [EmulatorJS Core](docs/EmulatorJS-Core.md) for the wasm build and the
hosting page under `site/`.

## Building

```bash
cargo build --workspace            # standalone frontend, tools, core, libretro
cargo build                        # bare build: libretro core only (default-members)
cargo build -p jraemu --release
cargo build -p jraemu-libretro --release
cargo build -p jraemu-libretro --target wasm32-unknown-emscripten --profile wasm-release
```

## Architecture

```text
crates/
├── jraemu-core/         # Platform-independent emulator engine (library)
│   ├── format/          # .jra ZIP, .aif TLV, .sig, AEDL/font/apg recognizers
│   ├── machine/         # ARM/Thumb CPU, memory, services, display, input and VFS
│   └── emulator.rs      # JraMachine: headless-drivable machine
├── jraemu/              # Standalone desktop frontend (binary: jraemu)
├── jraemu-tools/        # jra_info / jra_extract / jra_headless binaries
└── jraemu-libretro/     # Libretro cdylib/staticlib (→ jraemu_libretro.{dll,so,dylib})
```

The core is platform-independent and headlessly drivable: no window, audio
device, or RetroArch dependency. Platform details live in the frontend crates.

## Documentation

- [Architecture](docs/architecture.md)
- [JRA File Formats](docs/Jra-File-Formats.md)
- [Game Compatibility](docs/Game-Compatibility.md)
- [Standalone Emulator](docs/Standalone-Emulator.md)
- [RetroArch Core](docs/RetroArch-Core.md)
- [Android Libretro Core](docs/Android-Libretro-Core.md)
- [iOS Libretro Core](docs/iOS-Libretro-Core.md)
- [Switch Libretro Core](docs/Switch-Libretro-Core.md)
- [EmulatorJS Core](docs/EmulatorJS-Core.md)
- [Contributing](docs/CONTRIBUTING.md)
- [Release Process](docs/Release-Process.md)

## Testing

```bash
cargo test --workspace --release
```

The emulator does not ship game packages. Supply your own legally obtained
`.jra` files.

## License

BSD 3-Clause. See [LICENSE](LICENSE).
