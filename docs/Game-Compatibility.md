# Game Compatibility

Compatibility claims require a reproducible test: boot, run for a fixed number
of frames with defined input, and capture the rendered framebuffer. A machine
reaching a "Ready" state, an exit code of 0, or a blank frame is **not** evidence
of working rendering or interaction.

## Current Status

| Application | Status | Reproduced result |
|---|---|---|
| `abook` | Partial | Startup event 0 presents the 240×320 bookshelf menu twice. No scripted keys. |
| `ddz_240320` | Blocked | Thumb startup requests IGraphics (`0x01002001`) at gate `0x31108`, LR `0x40508d` |
| `umbookdown` | Blocked | After unavailable query `0xb6b1`, extension + `0x10c` (GetLangId) at `0x3410c`, LR `0x404308` |
| `race_240320` | Blocked | Module creation requests IThread (`0x01001017`) at `0x31108`, LR `0x1019d8` |

Run the following with the corresponding installed application directory.

```bash
cargo run -p jraemu-tools --bin jra_headless -- path/to/abook --frames 60 --instruction-limit 5000000 -S menu.png
```

The ignored `abook_startup_presents_a_repeatable_rgb565_menu` test checks
two cold boots, two display updates per boot, 60 idle frames and CRC32
`3b5a64f1` over row-major little-endian RGB565 pixels. The image uses
substitute glyphs. Navigation, network functionality and original-device
pixel fidelity remain unverified.

Separate format tests prepare 63 installed and 41 packaged entries and
decode 62 EDA files. These counts measure loading only.

## Verification Method

For each title, record:

- game name and file hash
- executable / core version and build hash
- command line, frame limit, instruction limit, input events
- display dimensions and orientation
- exit code and machine state
- screenshot under `docs/images/` and whether it shows non-blank rendering

Results are categorized as Pass (renders and responds), Partial (boots with
known limitations), Boot-only, or Fail. Missing / not-run cases are recorded
explicitly rather than omitted.

## Reporting

Report compatibility gaps with a reproducible capture and the observed
versus expected behavior. Do not report a title as working based on a title
screen alone.
