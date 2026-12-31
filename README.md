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

JraEmu is a Rust emulator for the **Youmi (悠米) / Mochang (摩畅) apple/JRA application platform** shipped on
MediaTek (MTK) feature phones around 2010–2012. Applications are distributed as
`.jra` ZIP packages and install into a `c:\apple\` directory on the handset.
Each package carries an `.aif` TLV manifest, `.sig` signature metadata, an
encrypted ARM/Thumb native entry (`apple_data`) and frequently a second-stage
`app.eda` module, with graphics and fonts stored as PNG, `AEDL` containers,
`ansic.bin` bitmap fonts and `apg/` chunks. JraEmu decodes these containers and
executes the native code in a pure-Rust ARMv5/Thumb interpreter with a
high-level emulation of the platform services.

JraEmu uses the `jraemu` command, crate and libretro core identifiers.
Save-state envelopes use the `JRASTAT` magic.

## Status

> **Experimental (version 0.1.0).** The pure-Rust runtime boots and renders
> several system applications and games; scripted keypad input reaches menus
> and in-level screens on verified titles. The [compatibility
> list](docs/Game-Compatibility.md) records the tested packages, input
> schedules and known limitations. The standalone window and the libretro core
> both drive the native runtime and accept keyboard and RetroPad input; the
> browser/EmulatorJS build inherits the core but remains experimental. Audio
> output and live network access are unavailable.

## Features

### Implemented

- **Package readers** — `.jra` ZIP archives and on-device `apple/`
  application directories, with an in-memory sandboxed guest filesystem
  (ASCII case-insensitive, slash-normalized paths). Temporary guest files
  live in memory until the runtime is dropped
- **Manifest and signature parsing** — `.aif` TLV manifest (name, application
  ID, entry point, icon, version) and `.sig` metadata matching
- **Entry decoding** — `apple_data` decryption, `app.eda` XOR decoding,
  encrypted entry relocation, and native ARM image preparation
- **Bundle and resource recognizers** — `FA1CE101` bundle checksums and
  members, `AEDL` containers, `ansic.bin` bitmap fonts and `apg/` chunks
- **ARMv5/Thumb interpreter** — pure-Rust user-mode execution with condition
  flags, shifts, signed halfword multiply, doubleword and block transfers,
  interworking branches and typed halts for unsupported encodings
- **Native boot and platform bridge** — guest heap and stack, relocation,
  `IShell`/`IFile`/`IDisplay`/`IBitmap`/`INetMgr`/`ITapi`/`IMedia`/`IGraphics`/
  `IThread` service tables, helper and OS tables, and deterministic timer
  callbacks at 30 Hz virtual time. The default budget is 20 million instructions
  for boot and another 20 million for each frame
- **Applet launch** — the standalone and headless frontends can register
  additional installed directories by manifest ID for one-way launches
- **Input and events** — keypad state model, key delivery through SXMOBI
  events, and queued `IShell_SendEvent` dispatch
- **IThread coroutines** — cooperative worker threads resumed by guest timers
- **Rendering** — PNG resource decoding into RGB565 guest bitmaps, clipping,
  binary transparency, mirrored and rotated blits, rectangles, lines, UCS-2
  text through `unifont` substitute glyphs, and full-screen presentation at 240×320 (plus 240×400 and
  176×220 variants)
- **Standalone frontend** — the `jraemu` binary opens a scaled minifb window at
  30 fps, maps host keyboard and physical gamepad input onto the 19-key phone
  keypad, forwards mouse/touch input on the game screen as guest pen events
  (with `--remap GUEST_KEY:KEY` key remapping and an optional clickable
  `--virtual-keypad` keypad), and offers package inspection, headless frame
  stepping and PNG capture
- **Headless harness and tools** — `jra_info`, `jra_extract` and `jra_headless`
  with deterministic `--press FRAME:KEY` schedules and PNG screenshots
- **Libretro ABI and packaging** — full `retro_*` entry points, package
  loading, native runtime boot, RetroPad/analog stick, keyboard and pointer
  input (guest touch and virtual keypad) forwarding, `Virtual Keypad` core
  option, XRGB8888 frame presentation, core metadata, Android descriptor and
  the Switch libnx feature gate
- **EmulatorJS pipeline** — `scripts/build-emulatorjs-core.sh` links the wasm
  staticlib into the EmulatorJS/RetroArch fork and packages the `.data` bundle
- **Cross-platform builds** — Windows, Linux, macOS, Android, iOS, webOS,
  Nintendo Switch and WebAssembly

### Planned (Roadmap)

- **Libretro completeness** — live save states; the native runtime boot and
  RetroPad/keyboard/virtual-keypad forwarding are implemented
- **Browser verification** — validate the EmulatorJS/WASM bundle now that the
  libretro core boots the runtime
- **Guest file persistence** — host-backed save files and content-bound
  in-runtime save states
- **Audio** — `IMedia` playback state exists, but no PCM/MIDI output is mixed
- **Network services** — the offline network manager and telephony stubs stay
  offline; online updater flows need a transport
- **Broader compatibility** — returning to suspended applets,
  remaining service calls and additional titles

## Usage

### Interactive Window (Standalone Mode)

```bash
cargo run --release -p jraemu -- path/to/app.jra
cargo run --release -p jraemu -- path/to/apple/abook --scale 2 --screen 240x320
```

The guest framebuffer is scaled by `--scale` (integer, default 1) and updated
at 30 fps. Press **Escape** or close the window to exit. `--screen WIDTHxHEIGHT`
overrides the detected panel size (default 240×320).

The window maps the host keyboard and a connected physical gamepad onto the
guest keypad. Arrow keys move, Enter confirms, X/Z are the left/right soft
keys, S is `*`, A is `#`, and the number row drives 0-9; Q, W and Right Shift
are unused. Rebind any guest key with `--remap GUEST_KEY:KEY` (for example
`--remap enter:space`); see
[Standalone Emulator](docs/Standalone-Emulator.md#controls) for the complete
keyboard, RetroPad and virtual-keypad layout, including the L3 number layer.
Clicking or dragging the game screen sends guest pen events to titles that
handle pen input; keypad-only titles ignore it. Pass `--virtual-keypad` to
draw a clickable 19-key phone keypad around the game screen (a dock below in
portrait, side rails in landscape); the same keypad is available in RetroArch
through the `Virtual Keypad` core option, following the host display
orientation reported by the frontend.

### Package Inspection and Headless Runs

```bash
cargo run --release -p jraemu -- path/to/app.jra --info
cargo run --release -p jraemu -- path/to/app.jra --headless --frames 60 --screenshot shot.png
```

The dedicated harness runs a fixed schedule and writes the presented frame:

```bash
cargo run --release -p jraemu-tools --bin jra_headless -- \
  path/to/apple/ddz_240320 --frames 120 --instruction-limit 20000000 \
  --press 40:lsk -S ddz.png
```

`--press` takes `FRAME:KEY` pairs (released on the following frame). Keys are
`up`, `down`, `left`, `right`, `ok` (or `enter`), `lsk`, `rsk`, `0`-`9`,
`star` and `pound`. Screenshots require the guest to have presented at least
one frame. Unsupported instructions, service calls and exhausted budgets stop
execution with a descriptive error.

For launchers, pass `--applet DIR` once per installed target to either
`jraemu` or `jra_headless`. The [reader example](docs/Game-Compatibility.md#applet-launch)
shows how to register a target and navigate after launch.

### RetroArch

Build the libretro core and place `jraemu_libretro.<ext>` in RetroArch's
`cores/` directory with `jraemu_libretro.info` in `info/` (see [RetroArch
Core](docs/RetroArch-Core.md)). The install path is read from
`RETRO_ARCH_HOME`; it is never hardcoded.

> The libretro core boots the native runtime, presents guest frames and
> forwards RetroPad, analog stick and keyboard input. See [RetroArch
> Core](docs/RetroArch-Core.md) for the controls and current limits.

### Browser (EmulatorJS)

`site/` hosts the bilingual project site and `site/play.html` browser player
(see [EmulatorJS Core](docs/EmulatorJS-Core.md)). The player expects an
EmulatorJS runtime under `site/data/`, which the Pages workflow fetches
together with the nightly `jraemu-emulatorjs.zip` bundle. Browser playback
remains experimental: the core now boots the runtime and forwards RetroPad and
keyboard input, but the wasm bundle has not been verified in a browser.

## Building

Requires [Rust](https://www.rust-lang.org/tools/install) (stable, edition 2021).
`cargo build --workspace` builds every crate; a bare `cargo build` builds only
the libretro core because `default-members` points at it. On Linux the
standalone frontend needs the usual X11/ALSA development packages
(`libasound2-dev libx11-dev libxkbcommon-dev libudev-dev`).

```bash
cargo build --workspace
cargo build --release -p jraemu --bin jraemu
cargo build --release -p jraemu-libretro
cargo build -p jraemu-libretro --release --target wasm32-unknown-emscripten --profile wasm-release
```

The EmulatorJS staticlib needs a nightly toolchain and `-Zbuild-std`:

```bash
cargo +nightly build -p jraemu-libretro --target wasm32-unknown-emscripten \
  --profile wasm-release -Zbuild-std=std,panic_abort
bash scripts/build-emulatorjs-core.sh
```

## Architecture

```text
crates/
├── jraemu-core/         # Platform-independent emulator engine (library)
│   ├── src/format/      # .jra ZIP, .aif TLV, .sig, apple_data, EDA, FA, AEDL, font
│   ├── src/machine/     # ARM/Thumb CPU, memory, heap, loader, input, display, VFS
│   │   └── runtime/     # Service tables, graphics, media, IThread, stdlib
│   ├── src/emulator.rs  # JraMachine: headless-drivable machine
│   └── src/save_state.rs
├── jraemu/              # Standalone desktop frontend (minifb)
├── jraemu-tools/        # jra_info, jra_extract, jra_headless
└── jraemu-libretro/     # Libretro cdylib/staticlib (→ jraemu_libretro.{dll,so,dylib})
```

The core is platform-independent and headlessly drivable: no window, audio
device, or RetroArch dependency. All host-specific behavior lives in the
frontend crates. See [Architecture](docs/architecture.md) for the memory map,
boot protocol and runtime services.

## Game Compatibility

The [compatibility table](docs/Game-Compatibility.md) covers 63 installed
applications and 41 corresponding `.jra` archives. All 104 inputs completed
both the idle and scripted headless runs with nonblank frames. The book
launcher requires the reader to be registered as a companion. The table
includes input schedules and screenshots. A successful capture does not
establish full playability.

| Application | Status | Verified result |
|---|---|---|
| `zwjs_240320` | In-game | Moves the cursor and plants a sunflower on the second tile |
| `race_240320` | In-game | Starts a race and opens the pause menu |
| `abook` | Menu | Right selects 网络新闻 in the bookshelf menu |
| `ddz_240320` | Menu | Left soft key opens the illustrated 斗地主 menu |
| `fish_240320` | Dialog | 开始游戏 opens a module update that needs network access |
| `bsfb_240320` | Menu | Left soft key advances past the music prompt to 宝石风暴 |
| `cs_240320` | In-game | OK opens a level with a health bar and an enemy |
| `umbookdown` | Settings | Starts the registered `umbook` reader and opens Settings |

Verified framebuffer captures live under [docs/images/](docs/images). Format
tests parse 63 manifests/entries and decode 62 `app.eda` modules; those counts
measure loading only.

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
- [Release Process](docs/Release-Process.md)
- [Contributing](docs/CONTRIBUTING.md)

## Testing

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --release
```

The emulator does not ship game packages. Supply your own legally obtained
`.jra` files.

## Contributing

Code style, layering rules and format work discipline are documented in
[Contributing](docs/CONTRIBUTING.md). Bug reports should include a reproducible
headless command and, when possible, the captured frame.

## License

JraEmu is licensed under the [BSD 3-Clause](LICENSE).
