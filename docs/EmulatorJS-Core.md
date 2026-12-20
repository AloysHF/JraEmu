# EmulatorJS Core (Browser)

JraEmu targets the browser as a standard [EmulatorJS](https://emulatorjs.org)
core. The build follows EmulatorJS's pipeline: the Rust libretro core is
compiled for `wasm32-unknown-emscripten`, linked against the
`EmulatorJS/RetroArch` fork, and packaged as the `jraemu-wasm.data` bundles
that an EmulatorJS page loads at runtime.

> **Status: experimental pipeline.** The wasm core shares the libretro core's
> behaviour: it loads `.jra` packages, boots the native runtime, presents frames
> and forwards RetroPad/keyboard input. Browser playback remains experimental
> and the wasm bundle has not been verified in a browser yet.

## Project player

`site/play.html` is the player page. It sets `EJS_core = "jraemu"`, loads a
user-selected `.jra` file through a blob URL, and uses `data/` as
`EJS_pathtodata`. The published player lives at
<https://AloysHF.github.io/JraEmu/play.html>.

`.github/workflows/pages.yml` deploys `site/` at the repository root and
fetches the pinned EmulatorJS runtime (4.2.3) plus the
`jraemu-emulatorjs.zip` core from the rolling `nightly-build` release. It
refuses to deploy when either wasm bundle is missing, so `play.html` never
ships without its core.

## What you get

Each nightly publishes a single asset:

| File | Contents |
|------|----------|
| `jraemu-emulatorjs.zip` | Both core variants, the build report `cores/reports/jraemu.json`, `core.json`, `build.json`, `license.txt` and a README |

The two `.data` files stay separate inside the ZIP: EmulatorJS requests
`jraemu-wasm.data` or `jraemu-legacy-wasm.data` by name depending on WebGL2
support, so one bundle cannot serve both cases.

The bundle is laid out like this:

```
jraemu-emulatorjs.zip
├── cores/
│   ├── jraemu-wasm.data
│   ├── jraemu-legacy-wasm.data
│   └── reports/jraemu.json
├── core.json
├── build.json
├── license.txt
└── README.md
```

Each `.data` file is a 7z archive containing `jraemu_libretro.js`,
`jraemu_libretro.wasm`, `core.json`, `build.json` and `license.txt`.

## Install into a site

EmulatorJS always fetches cores from `<EJS_pathtodata>cores/`, so host the
runtime yourself (or use the pinned CDN files) and drop the core beside it:

```
data/
├── loader.js
├── emulator.min.js
├── emulator.min.css
├── compression/
│   ├── extract7z.js       # extracts the core .data archive
│   └── extractzip.js      # extracts ZIP content
├── localization/
│   └── zh-CN.json
└── cores/
    ├── jraemu-wasm.data
    ├── jraemu-legacy-wasm.data
    └── reports/jraemu.json
```

`emulator.min.zip` only contains `emulator.min.js` and `emulator.min.css`;
the `compression/` files are loaded on demand from the same EmulatorJS data
directory. Without `extract7z.js` the core download ends in a "Network Error".

To upgrade the runtime, replace the runtime files with a newer EmulatorJS
release (≥ 4.2.3) and keep this `cores/` directory.

## Use

```html
<div id="game"></div>
<script>
  EJS_player = "#game";
  EJS_core = "jraemu";
  EJS_gameUrl = URL.createObjectURL(gameFile);
  EJS_gameName = gameFile.name;
  EJS_pathtodata = "data/";
  EJS_startOnLoaded = false;
</script>
<script src="data/loader.js"></script>
```

When the application comes from a blob URL, EmulatorJS writes it into the wasm
filesystem under `EJS_gameName`. Set that to the original file name, extension
included (for example `app.jra`), so the frontend keeps a recognizable content
path for the loader.

## Rendering

The core renders its framebuffer through libretro's software path. The emulated
panel is 240×320 RGB565 (240×400 and 176×220 titles exist) and the play stage
scales the output to fit the page. Pixel-art applications look best with
nearest-neighbor scaling.

## Controls

EmulatorJS maps its RetroPad and touch controls onto the core's phone-keypad
layout; the mapping becomes active once the libretro core forwards input:

| Input | Guest key |
|-------|-----------|
| Arrow keys | D-pad |
| Enter | OK / confirm |
| X / Z | Left / right soft keys |
| S / A | `*` / `#` |
| 0–9 | Numeric keys |
| RetroPad + L3 layer | Same RetroPad layout as the core (L3 = number layer) |

## Saves

Save states are not yet available during live execution (the core rejects
saves while the native runtime is active). Guest file writes are not persisted
to the browser filesystem yet.

## Building the bundle

The nightly workflow runs this automatically. To build locally you need an
activated [emsdk](https://emscripten.org/docs/getting_started/downloads.html)
(`emmake` in `PATH`), `p7zip`, `zip`, `git`, and the pinned nightly toolchain
(`nightly-2026-09-10` with `rust-src`):

```bash
# Rust's prebuilt emscripten stdlib carries wasm exception handling, which
# Binaryen's Asyncify pass rejects. Rebuild std with panic=abort instead.
cargo +nightly build -p jraemu-libretro \
  --target wasm32-unknown-emscripten --profile wasm-release \
  -Zbuild-std=std,panic_abort

scripts/build-emulatorjs-core.sh
```

The script clones the pinned `EmulatorJS/RetroArch` revision
(`86f72a39736b1fa351ca296d16f568e99e11a34f`), links the staticlib with
`Makefile.emulatorjs`, builds the WebGL2 and legacy variants, and writes
`out/jraemu-emulatorjs.zip`. `--work-dir` moves the RetroArch checkout out of
`target/`, which matters on CI because `rust-cache` restores `target/` without
the checkout's `.git`.
