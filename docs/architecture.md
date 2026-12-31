# Architecture

JraEmu is a Rust workspace with a platform-independent core and frontends for
desktop, libretro and the browser. The emulator decodes the MTK apple/JRA
container formats and executes the native ARM/Thumb code against a high-level
emulation of the platform services.

## Target platform

The JRA / "apple" platform is a proprietary application runtime shipped on MTK
feature phones around 2010–2012. Observed strings include `MTK6223`,
`MAUI WAP Browser`, `c:\apple\` and build dates such as `20110525`. It is
**not** Java ME: no `MIDlet`, `CLDC`, `.class` or `CA FE BA BE` signatures
appear in the package set.

| Component | Observed specification |
|---|---|
| Distribution | `.jra` = standard ZIP archive; install extracts to `c:\apple\` |
| Manifest | `.aif` TLV-like structure (magic `aif\x10`) |
| Program | Signed ARM entry module and optional XOR-encoded `app.eda` |
| Native modules | ARM/Thumb code, FA1CE101 bundles and opaque DLL variants |
| Resources | Standard PNG images, `AEDL` containers, `ansic.bin` bitmap font, `apg/` chunks |
| Display | 240×320 RGB565 primary; 240×400 and 176×220 variants |
| Text | GBK / UCS-2 |
| Frame rate | 30 Hz |

## Crate layout

```text
crates/
├── jraemu-core/         # Platform-independent engine (library)
│   ├── src/format/      # .jra ZIP, .aif TLV, .sig, apple_data, EDA, FA, AEDL, font
│   ├── src/machine/     # ARM/Thumb CPU, memory, heap, loader, input, display, VFS
│   │   └── runtime/     # Service tables, graphics, media, IThread, stdlib
│   ├── src/emulator.rs  # JraMachine: headless-drivable machine
│   └── src/save_state.rs
├── jraemu/              # Standalone desktop frontend (minifb)
├── jraemu-tools/        # jra_info, jra_extract, jra_headless
└── jraemu-libretro/     # Libretro core (cdylib/staticlib named jraemu)
```

The workspace `default-members` is the libretro core, so a bare
`cargo build --release --target <triple>` builds only the core for the libretro
buildbot. The standalone frontend needs desktop system libraries that
cross-compilation targets do not provide.

## Core structure (`jraemu-core`)

| Module | Responsibility |
|---|---|
| `format::jra` | `.jra` ZIP reader, application directory scanning and guest VFS snapshot |
| `format::aif` | `.aif` TLV manifest parsing (name, ID, entry, icon, version) |
| `format::sig` | `.sig` header, application ID and per-file signature metadata |
| `format::apple_data` | `apple_data` entry decryption schedule (MD5 keystream) |
| `format::eda` | `app.eda` XOR decoding and module parsing |
| `format::fa` | `FA1CE101` bundle checksum and member recognizers |
| `format::aedl` | `AEDL` resource container parsing |
| `format::font` | `ansic.bin` bitmap font metadata |
| `machine::cpu` | ARMv5 user-mode and classic Thumb interpreter |
| `machine::memory` | Checked little-endian guest address space and permissions |
| `machine::heap` | First-fit guest heap with 16-byte alignment and helper header |
| `machine::loader` | Encrypted entry relocation and native module image preparation |
| `machine::runtime` | Platform service tables, traps, event queue, timers, applet state |
| `machine::runtime::graphics` | PNG resource bitmaps, clipping, blits, lines, text |
| `machine::runtime::media` | Software `IMedia` state machine (no audio hardware) |
| `machine::runtime::thread` | Cooperative `IThread` worker coroutines resumed by timers |
| `machine::runtime::stdlib` | Helper/OS table wrappers and C-style string routines |
| `machine::display` | RGB565 framebuffer, dirty tracking and presentation |
| `machine::input` | Feature-phone keypad model (`JraKey`, `InputState`) |
| `machine::vfs` | Sandboxed in-memory guest filesystem with path normalization |
| `emulator` | `JraMachine`: load, prepare, boot, run frames, screenshots, state |
| `save_state` | Versioned, CRC-checked envelope (bincode + LZ4) |
| `error` | Shared `thiserror` error enum |

## Execution pipeline

```text
.jra ZIP or apple/<app> directory
   │ load_package / load_directory (128 MiB VFS snapshot)
   ▼
.aif manifest + .sig metadata + encrypted entry + app.eda
   │ prepare_entry: ID/signature match, apple_data_out, relocation
   ▼
guest address space (native ARM/Thumb image, heap, stack, LCD surface)
   │ ARMv5/Thumb interpreter + service gates
   │ boot: module creation + startup event
   ▼
platform service tables   (IShell, IFile, IDisplay, IBitmap, INetMgr, ITapi,
                           IGraphics, IMedia, IThread, helper + OS tables)
   ▼
Screen / InputState / MemoryVfs state   → 30 Hz frames presented to frontends
```

### CPU and bus

`machine/cpu.rs` executes a user-mode ARMv5 subset in pure Rust. Between
instructions r15 holds the fetch address. Operand reads include the ARM +8 or
Thumb +4 pipeline offset. The interpreter implements ARM conditions, data
processing and NZCV, shifts, multiply and long multiply, signed halfword
SMULxy/SMLAxy with sticky Q, single, doubleword and multiple transfers,
control flow, CPSR flag access, and the classic 16-bit Thumb groups
including paired BL/BLX. Unsupported encodings and software interrupts return
separate errors with PC and opcode. Privileged state, exception handling,
coprocessors, other DSP extensions and cycle timing remain outside this subset.

The memory bus checks ranges, write permission and instruction alignment.
Data accesses use consecutive little-endian bytes even at odd addresses. This
models the tested execution path; hardware-specific unaligned rotations are
unverified. The following addresses are emulator choices.

| Region | Use |
|---|---|
| `0x0..0x4` | Read-only, non-executable NUL word for guest string probes on null arguments |
| `0x10000..0x30000` | Service tables, objects, launch data and handles |
| `0x30000..0x40000` | Trapped calls, each addressed by table slot + `0x20000` |
| `0x10009c` | Relocated entry body, with an eight-byte prefix |
| `0x400000..0xf00000` | Executable heap for guest modules and data |
| `0xf00000..0x1000000` | Non-executable stacks (initial SP `0xff0000`, thread stack `0xfe0000`) |
| `0x1000000` | Non-executable RGB565 drawing surface |

### Boot and frames

`boot(limit)` uses one budget across the entry, module factory and startup
event. Frontends default to 20 million units for boot and per frame.
Each instruction and each native service gate costs one unit. The
common bootstrap opens the encoded EDA through guest file methods, decodes it
in RAM and transfers control to it. The Rust loader prepares the outer module
only. See [JRA File Formats](Jra-File-Formats.md) for the ABI. A failed boot
leaves the machine loaded and discards partial rendering.

A directory or ZIP mount snapshots up to 128 MiB of expanded files below the
manifest directory. Guest lookups normalize separators and ASCII case. Guest
creation modes 4 and 6 write to a temporary overlay in existing directories
(up to 16 MiB and 512 files). Reads see these files first. Rebooting discards
the overlay and leaves the mounted files untouched. Directory changes,
deletion and persistent saves are unavailable.

The shell exposes the active application ID, name and virtual directory.
The offline network manager returns an empty DNS result and schedules DNS
and socket failure callbacks for the next frame. Releasing a socket cancels
its pending callbacks. No host connection is opened. The video decoder and
legacy 3DES service report failure to the caller. Telephony and device queries
remain limited. Unknown classes and methods stop with a
service error containing PC, LR and argument registers.

`run_frame(limit)` advances virtual time by 1/30 second and invokes due
one-shot callbacks in deadline order under a fresh shared budget. Zero-delay
timers yield until the next frame. Setting a timer with the same callback and
argument replaces the previous deadline. Keypad transitions are delivered
through the guest's SXMOBI keyboard events, and
`IShell_SendEvent` queues platform events delivered during frame processing.
Cooperative `IThread` workers are resumed by guest timers. A callback fault
stops the runtime and requires a fresh boot.

The display bridge decodes PNG resources into guest bitmaps, applies clipping,
binary transparency, mirroring and quarter-turn rotations, and draws
rectangles, lines and aligned UCS-2 text. Invalid images return a guest
error so the application can use a fallback. The `unifont` crate supplies
fixed 8×16 and 16×16 glyphs. Only the observed text mode and a subset of raster operations are supported.
`IDisplay_Update` publishes the whole surface to `Screen` and increments
`presentations()`. Frontends convert those RGB565 pixels to XRGB8888.

## Runtime boundaries

- **Format evidence**: the package/manifest/entry/EDA layouts in
  [JRA File Formats](Jra-File-Formats.md) are observed and covered by tests.
- **Hypothesized or pending**: opaque DLL variants, several `AEDL` layouts,
  unobserved graphics modes, audio hardware and online services remain outside
  the implemented surface and stop execution with typed errors instead of
  being silently ignored.
- **Applet launch** — `JraMachine::register_applet` registers a loaded target
  before boot. `IShell_StartApplet` looks up its manifest ID and copies the
  argument bytes. The target boots at the frame boundary using the remaining
  instruction budget and its own memory and files. The start event carries
  the mode, application ID, screen dimensions and a guest pointer to the
  copied string. The frame count, input and last displayed image carry over.
  The previous runtime is discarded. Resuming suspended callers and launching
  an unregistered target are unsupported.

## Frontends

The standalone and headless tools register installed targets with the
repeatable `--applet DIR` option. Libretro loads a single package.

- **Standalone** (`crates/jraemu`): the `jraemu` binary. Opens a scaled minifb
  window at 30 fps, maps host keyboard and physical gamepad (RetroPad layout)
  input onto the guest keypad, optionally draws the clickable `--virtual-keypad`
  keypad, or runs `--info`, `--headless --frames` and `-S/--screenshot`.
- **Headless tools** (`crates/jraemu-tools`): `jra_info` prints package metadata,
  `jra_extract` unpacks a package, and `jra_headless` runs fixed frame counts
  with `--instruction-limit`, `--press FRAME:KEY` and `-S/--screenshot`.
- **Libretro** (`crates/jraemu-libretro`): implements the libretro ABI, loads
  `.jra` packages, boots the native runtime in `retro_load_game`, presents
  frames from `retro_run`, and forwards RetroPad/analog stick, keyboard and
  pointer input (guest pen events and the virtual keypad) with registered
  input descriptors and the `Virtual Keypad` core option. Live save states
  remain pending. The staticlib
  target also feeds the EmulatorJS/WASM build.

## Save states

States are versioned and checksummed: `JRASTAT\0` magic, u32 version (1), u32
compressed length, u32 CRC32, then an LZ4-compressed bincode snapshot of the
machine header (frame, PC, registers, screen size). The same envelope is used
by the libretro `retro_serialize` / `retro_unserialize` entry points.

Native guest RAM, service state and timers are absent from this format. The
machine rejects save and restore while a native runtime is active.

## Testing

- Unit tests cover container and manifest parsing, signature matching,
  `apple_data` decryption, EDA decoding, FA/AEDL/font recognizers, ARM/Thumb
  instruction semantics, memory, heap, path normalization and save states
- Synthetic signed modules exercise service gates, timer callbacks, display
  presentation and keypad delivery
- The opt-in smoke tests parse manifests and entries, boot `abook` twice
  to check its framebuffer CRC32 and run each installation for 200 idle
  frames. Set `JRA_APP_ROOT` to an application tree to override the default
  test location. Run the frame check with
  `cargo test --release -p jraemu-core --test corpus_smoke installed_applications_complete_200_idle_frames -- --ignored`
- Compatibility verification uses the deterministic headless capture pipeline
  (`scripts/batch-screenshots.ps1`); see
  [Game Compatibility](Game-Compatibility.md) for the criteria
