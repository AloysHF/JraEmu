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
│   ├── src/machine/     # framebuffer, input, guest VFS, ARM image loader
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

The next execution layer needs an ARM/Thumb interpreter, guest memory and
a bridge for shell, helper and OS calls. `boot` reports
`JraError::NotImplemented` and leaves the machine loaded. See
[JRA File Formats](Jra-File-Formats.md) for layout and dispatch details.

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
