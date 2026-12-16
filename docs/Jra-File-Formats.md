# JRA File Formats

This document records what has been **verified at the byte level** against the
`apple/` corpus, and clearly separates it from what remains **hypothesized**.
Do not treat hypothesized sections as specification.

## `.jra` Distribution Package — Verified

- Standard ZIP archive: starts with `PK\x03\x04`, ends with `PK\x05\x06`.
- Members form an application directory (e.g. `abook/abook.aif`,
  `abook/game.bin`, `abook/res/audio/backgrd.png`, ...).
- Installing extracts members into `c:\apple\` on the device.
- Example: `download/abook.jra` is 167,125 bytes with 65 members.

## `.aif` Manifest — Verified

- Magic: `aif\x10` (three ASCII bytes + version byte `0x10`).
- TLV-like records and a set of length-prefixed strings have been observed:
  application name, a 10-byte identifier, entry point (`game.bin`),
  icon (`icon.png`), and a version string (`1.00.00`).
- Example (`abook/abook.aif`, 145 bytes):

```text
61 69 66 10                 "aif" + version 0x10
...                          name "abook", 10-byte id f0 58 72 82 45 00 66 4e 93 5e
50 00 00 00 08 00 00 00     tag/length -> "game.bin"
60 00 00 00 08 00 00 00     tag/length -> "icon.png"
70 00 00 00 07 00 00 00     tag/length -> "1.00.00"
```

The numeric tag/flag fields are parsed structurally but their full semantics
are still under study. `jra_info` prints the verified subset.

## `.sig` Signature File — Partially Verified

- Header word `0x0110` (little-endian).
- Per-file records of the form `{ name, 0x0000, 0x0040, 64-byte digest }`
  (e.g. `game.bin`, `<app>.aif`).
- Verification keys are not available; the parser recognizes structure only.
  It does not claim authentication.

## `game.bin` — Encrypted Block (Hypothesized format)

- High entropy (~7.94/8), byte frequency nearly uniform.
- Magic `JTCU` in `abook/game.bin` and `umbookdown/game.bin` (identical MD5).
- Frequently exactly 3,176 bytes across ~45 titles.
- Not Java bytecode, not ARM machine code, not a standard compression stream.

**Open:** encryption algorithm, key derivation (application name / IMEI /
fixed ROM key), and the `JTCU` header layout.

## `app.eda` — Private Program (Hypothesized format)

- Entropy 5.8–6.8 with a strong single-byte bias (e.g. `0x5d` = 23.8% in
  `abook/app.eda`).
- Not zlib / gzip / lzma / bz2; not single-byte XOR, bit-reverse, or nibble swap.
- Likely a private-encoded bytecode or obfuscated instruction stream.

**Open:** encoding transform, instruction set, entry-point convention.

## `.dll` — Native ARM Modules — Verified

- Genuine ARM machine code, e.g. `01 00 a0 e1` = `mov r0, r1`,
  `ac 01 00 ea` = `b`, `c4 80 8f e2` = `add r8, pc, #0xc4`.
- Magic families: bare ARM (`01 00 a0 e1`), `ff ff ff 10`,
  `fa 1c e1 01`, `AEDL`, and `70 40 2d e9` (ARM prologue).
- Shared components (`abrowser.dll`) have identical MD5 across applications.
- Strings reference `MTK6223`, `MAUI WAP Browser`, `c:\apple\`, and
  `gjm123.cn`.

## Resources

| Artifact | Status | Notes |
|---|---|---|
| PNG | Verified | Standard PNG; icons, skins, sprite sheets |
| `AEDL` containers | Recognized | Magic `AEDL`; private bitmap/font container; internals open |
| `ansic.bin` | Recognized | Entropy ~3.57, ~46% `0x00` — monochrome bitmap font |
| `pak.bin` | Recognized | Offset index table pointing to compressed resources |
| `apg/` | Recognized | Chunked data (`a_*`/`c_*` pairs) |

## Reverse-Engineering Priorities

1. Decode `app.eda` — the private program format (highest impact).
2. Decode `game.bin` — encryption and key derivation.
3. Map the platform service API exposed by the ARM DLLs.
4. Decode `AEDL` resources and confirm font dimensions/codepage.

Do not fabricate solutions to these items. Every claim in code and docs must
be backed by a reproducible test.
