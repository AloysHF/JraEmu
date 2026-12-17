# Architecture

## Target Platform

The JRA / "apple" platform is a proprietary application runtime shipped on
MTK (MediaTek) feature phones around 2010–2012. Evidence gathered from the
corpus includes the strings `MTK6223`, `MAUI WAP Browser`, `c:\apple\`, and
build dates such as `20110525`. It is **not** Java ME: no `MIDlet`, `CLDC`,
`.class`, or `CA FE BA BE` signatures appear anywhere in the sample set.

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

## Workspace Layout

```text
crates/
├── jraemu-core/         # Platform-independent engine (library)
│   ├── src/format/      # .jra, .aif, .sig, AEDL, font parsers
│   ├── src/machine/     # ARM/Thumb CPU, memory, services, display, input and VFS
│   ├── src/emulator.rs  # JraMachine: headless-drivable machine
│   └── src/save_state.rs
├── jraemu/              # Standalone desktop frontend (minifb)
├── jraemu-tools/        # jra_info, jra_extract, jra_headless
└── jraemu-libretro/     # Libretro core (cdylib/staticlib)
```

The core is compiled without any window, audio, or RetroArch dependency. All
host-specific behavior lives in the frontend crates.

## Emulation Strategy

The machine resolves the declared entry beside its manifest in either
a package or a directory. It retains the original encrypted bytes.
`JraMachine::prepare_entry` checks the application ID and signed filename,
decrypts a copy, and calls `machine::loader::load`. The caller supplies
guest addresses. The result holds the prefix, relocated body, entry PC
and three argument registers. This operation does not verify signatures.

### CPU and bus

`machine/cpu.rs` executes a user-mode ARMv5 subset in pure Rust. Between
instructions r15 holds the fetch address. Operand reads include the ARM +8
or Thumb +4 pipeline offset. The interpreter implements ARM conditions,
data processing and NZCV, shifts, multiply and long multiply, single and
multiple transfers, control flow, CPSR flag access, and the classic 16-bit
Thumb groups including paired BL/BLX. Unsupported encodings and software
interrupts return separate errors with PC and opcode. Privileged state,
exception handling, coprocessors, DSP extensions and cycle timing remain
outside this subset.

The memory bus checks ranges, write permission and instruction alignment.
Data accesses use consecutive little-endian bytes even at odd addresses.
This models the tested execution path. Hardware-specific unaligned rotations
are unverified. The following addresses are emulator choices.

| Region | Use |
|---|---|
| `0x10000..0x30000` | Service tables, objects, launch data and handles |
| `0x30000..0x40000` | Trapped calls, each addressed by table slot + `0x20000` |
| `0x10009c` | Relocated entry body, with an eight-byte prefix |
| `0x400000..0xf00000` | Executable heap for guest modules and data |
| `0xf00000..0x1000000` | Non-executable stack, initial SP `0xff0000` |
| `0x1000000` | Non-executable RGB565 drawing surface |

### Boot and frames

`boot(limit)` uses one budget across the entry, module factory and startup
event. Each instruction and each native service gate costs one unit. The
common bootstrap opens the encoded EDA through guest file methods, decodes
it in RAM and transfers control to it. The Rust loader prepares the outer
module only. See [JRA File Formats](Jra-File-Formats.md) for the ABI.
A failed boot leaves the machine loaded and discards partial rendering.

A directory or ZIP mount snapshots up to 128 MiB of expanded files below
the manifest directory. Guest lookups normalize separators and ASCII case.
Guest writes and network connections are unavailable. The bridge supplies
an offline network manager, a telephony interface with no implemented
methods and unavailable device-query results. Unknown classes and methods
stop with a service error containing PC, LR and argument registers.

`run_frame(limit)` advances virtual time by 1/30 second and invokes due
one-shot callbacks in deadline order under a fresh shared budget. Idle
frames preserve the last update. A callback fault stops the runtime and
requires a fresh boot. Key events and the full platform queue are pending.

The display bridge decodes PNG resources into guest bitmaps, applies
clipping, binary transparency and copy blits, and draws rectangles, lines
and UCS-2 text. The `unifont` crate supplies fixed 8×16 and 16×16 glyphs.
Only the observed text mode and a subset of raster operations are supported.
`IDisplay_Update` publishes the whole surface to `Screen` and increments
`presentations()`. Frontends convert those RGB565 pixels to XRGB8888.

## Headless inspection

```rust
use jraemu_core::{JraMachine, JraPackage};

let pkg = JraPackage::from_path("game.jra".as_ref())?;
let mut machine = JraMachine::new();
machine.load_package(&pkg)?;
// Example guest addresses for inspection only.
let image = machine.prepare_entry(0x20000, 0x1000, 0x2000, 0x3000)?;
assert_eq!(image.pc, image.base + 8);
```

## Save States

States are versioned and checksummed: `JRASTAT\0` magic, u32 version, u32
compressed length, u32 CRC32, then an LZ4-compressed bincode snapshot. The
same envelope is used by the libretro `retro_serialize` / `retro_unserialize`
entry points.

Native guest RAM, service state and timers are absent from this format.
The machine rejects save and restore while a native runtime is active.
