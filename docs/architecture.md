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
| Program | `app.eda` (private-encoded payload), `game.bin` (encrypted block, sometimes `JTCU`) |
| Native modules | `.dll` files containing genuine ARM machine code |
| Resources | Standard PNG images, `AEDL` containers, `ansic.bin` bitmap font, `apg/` chunks |
| Display | 240×320 RGB565 primary; 240×400 and 176×220 variants |
| Text | GBK / UCS-2 |
| Frame rate | 30 Hz |

## Workspace Layout

```text
crates/
├── jraemu-core/         # Platform-independent engine (library)
│   ├── src/format/      # .jra, .aif, .sig, AEDL, font parsers
│   ├── src/machine/     # framebuffer, input, guest VFS
│   ├── src/emulator.rs  # JraMachine: headless-drivable machine
│   └── src/save_state.rs
├── jraemu/              # Standalone desktop frontend (minifb)
├── jraemu-tools/        # jra_info, jra_extract, jra_headless
└── jraemu-libretro/     # Libretro core (cdylib/staticlib)
```

The core is compiled without any window, audio, or RetroArch dependency. All
host-specific behavior lives in the frontend crates.

## Emulation Strategy

The strategy is layered, from verified parsing toward the still-undocumented
execution layer:

1. **Container parsing** (implemented): read `.jra` ZIP members, parse `.aif`
   manifests, recognize `.sig` files. Verified against real corpus files.
2. **Asset decoding** (implemented): standard PNG decoding via `image`;
   RGB565 framebuffer with XRGB8888 presentation; bitmap-font and AEDL
   statistical recognizers.
3. **Guest execution** (not implemented): executing the private `app.eda` and
   `game.bin` payloads requires the undocumented virtual machine and the
   platform's decryption keys. The core returns `JraError::NotImplemented`
   here rather than fabricating guest behavior. See
   [JRA File Formats](Jra-File-Formats.md) for the reverse-engineering status.

## Headless Execution

`JraMachine` can be driven entirely without a window:

```rust
use jraemu_core::{JraMachine, JraPackage};

let pkg = JraPackage::from_path("game.jra".as_ref())?;
let mut machine = JraMachine::new();
machine.load_package(&pkg)?;
for _ in 0..100 {
    machine.run_frame(5_000_000)?;
    let pixels = machine.frame_pixels();
}
```

This is the basis for deterministic regression tests and corpus sweeps.

## Save States

States are versioned and checksummed: `JRASTAT\0` magic, u32 version, u32
compressed length, u32 CRC32, then an LZ4-compressed bincode snapshot. The
same envelope is used by the libretro `retro_serialize` / `retro_unserialize`
entry points.
