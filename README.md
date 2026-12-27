# JraEmu — 悠米 / 摩畅 JRA 平台模拟器（A Rust emulator for the MTK apple/JRA application platform）

<p align="center">
  <img src="res/logo-banner.png" alt="JraEmu" width="600">
</p>

<p align="center">
  <a href="https://aloyshf.github.io/JraEmu/"><img src="https://img.shields.io/badge/Website-JraEmu-0EA5E9?logo=githubpages&logoColor=white" alt="Website"></a>
  <a href="https://github.com/AloysHF/JraEmu/actions/workflows/ci.yml"><img src="https://github.com/AloysHF/JraEmu/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://gitlab.com/AloysHF/JraEmu"><img src="https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fgitlab.com%2Fapi%2Fv4%2Fprojects%2FAloysHF%252FJraEmu%2Fpipelines%3Fref%3Dmaster%26per_page%3D1&query=%24%5B0%5D.status&label=Pipeline%20Status&logo=gitlab&cacheSeconds=300" alt="GitLab Pipeline Status"></a>
  <a href="https://github.com/AloysHF/JraEmu/releases/latest"><img src="https://img.shields.io/github/v/release/AloysHF/JraEmu" alt="Release"></a>
  <a href="https://github.com/AloysHF/JraEmu/releases"><img src="https://img.shields.io/github/downloads/AloysHF/JraEmu/total" alt="Downloads"></a>
  <a href="https://sonarcloud.io/dashboard?id=AloysHF_JraEmu"><img src="https://sonarcloud.io/api/project_badges/measure?project=AloysHF_JraEmu&metric=alert_status" alt="Quality Gate Status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-BSD%203--Clause-blue.svg" alt="License: BSD 3-Clause"></a>
  <a href="https://discord.gg/E4SQjXUkZy"><img src="https://img.shields.io/badge/Discord-Join%20Us-5865F2?logo=discord&logoColor=white" alt="Discord"></a>
  <a href="https://qm.qq.com/q/LAO7DKAWUC"><img src="https://img.shields.io/badge/QQ%E7%BE%A4-Join%20Us-12B7F5?logo=tencent-qq&logoColor=white" alt="QQ Group"></a>
</p>

JraEmu is a Rust emulator for the Youmi (悠米) / Mochang (摩畅) apple/JRA application platform shipped on MediaTek feature phones around 2010–2012. It decodes `.jra` ZIP packages and encrypted ARM/Thumb native entries, executes them in a pure-Rust interpreter with high-level platform services, and runs on the desktop, in RetroArch, and in the browser via EmulatorJS.

## Features

- **Package and manifest readers** — `.jra` ZIP archives, `c:\apple\` directories, `.aif` TLV manifests, `.sig` metadata, `apple_data` decryption, `app.eda` XOR decoding and `FA1CE101`/`AEDL`/`apg/` resources
- **ARMv5/Thumb interpreter** — pure-Rust user-mode execution with interworking branches, condition flags and typed halts for unsupported encodings
- **Native boot and platform bridge** — guest heap/stack, relocation, `IShell`/`IFile`/`IDisplay`/`IBitmap`/`IThread` and other service tables, SXMOBI key events and 30 Hz deterministic timers
- **Rendering and input** — PNG-to-RGB565 bitmaps, clipping, blits, UCS-2 text, and keyboard, gamepad, touch and virtual-keypad input
- **Frontends and tools** — standalone minifb window, libretro core, EmulatorJS WASM pipeline, plus `jra_info`, `jra_extract` and `jra_headless` with deterministic `--press` schedules and PNG capture
- **Cross-platform builds** — Windows, Linux, macOS, Android, iOS, webOS, Nintendo Switch and WebAssembly

## Quick Start

Requires [Rust](https://www.rust-lang.org/tools/install) (stable); Linux desktop builds need X11/ALSA development packages. Game packages are not included; supply legally obtained `.jra` files.

```bash
cargo build --release -p jraemu --bin jraemu
target/release/jraemu path/to/app.jra
```

- **Desktop**: [Standalone Emulator](docs/Standalone-Emulator.md) — controls, options, package inspection and headless runs
- **RetroArch**: [RetroArch Core](docs/RetroArch-Core.md) — installation, controls, core options and status
- **Browser**: [EmulatorJS Core](docs/EmulatorJS-Core.md) — browser player and bundle

## Documentation

- [Architecture](docs/architecture.md) — crate layout, memory map, boot protocol and runtime services
- [JRA File Formats](docs/Jra-File-Formats.md) — package, manifest, entry cipher and platform dispatch
- [Game Compatibility](docs/Game-Compatibility.md) — current status, format coverage and reproducible captures
- [Standalone Emulator](docs/Standalone-Emulator.md) and [RetroArch Core](docs/RetroArch-Core.md)
- [Android](docs/Android-Libretro-Core.md) / [iOS](docs/iOS-Libretro-Core.md) / [Switch](docs/Switch-Libretro-Core.md) / [PS Vita](docs/PSV-Libretro-Core.md) / [EmulatorJS](docs/EmulatorJS-Core.md) cores
- [Release Process](docs/Release-Process.md) and [Contributing](docs/CONTRIBUTING.md) — workflow, house rules and tests

## License

JraEmu is licensed under the [BSD 3-Clause](LICENSE).
