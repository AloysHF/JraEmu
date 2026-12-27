# JRA file formats and native loading

The observed application entry points are little-endian ARM machine code.
Execution traces include ARM-to-Thumb calls. There is no bytecode interpreter
between the loader and these entries. An individual module can still implement
its own data formats or interpreter. The Rust core prepares the outer image and
executes the guest bootstrap and applet on supported paths.

## Package and manifest

A `.jra` is a ZIP containing an application directory. Select the `.aif`
manifest and resolve its entry and signature in that directory. Other `.bin`
files can be fonts, maps or unrelated resources.

The observed manifest starts with ASCII `aif` and little-endian tag `0x10`.
The byte at offset 3 doubles as the version exposed by the existing reader.
Records use `u32 tag, u32 byte_count, bytes`. The application name follows the
first length. Later observed tags include `0x20` (variable binary field),
`0x40` (four-byte application ID), `0x50` (entry filename), `0x60` (icon)
and `0x70` (version string). The ID at tag `0x40` immediately before `0x50`
matches the signature key. Other tag meanings remain under study.

## Signature metadata

`SignatureFile` handles the observed version and retains the original bytes.
All integers below are little-endian. Parsing and matching IDs do not
authenticate the signatures.

| Offset | Size | Meaning |
|---|---|---|
| 0 | 2 | Bytes `01 10`, word `0x1001` |
| 2 | 4 | Offset of the final signature length |
| 6 | 4 | Application ID used as the entry decryption key |
| 10 | 4 | Value checked against device time when nonzero |
| 14 | variable | Byte length followed by optional device identifier |
| next | 1 | File count |
| per file | variable | Byte length, name including any NUL padding, u16 length, signature (64 bytes observed) |
| final | variable | u16 length followed by signature bytes |

`apple_gi_loaddata` copies bytes 6–9 into result offset 8.
`APPLE_Core_VerifySig` compares that field with the requested application ID.
The platform also branches on version `0x0001` and skips decryption there.
That version is outside the supported parser.

## Entry cipher

`apple_data_out` operates on the whole manifest entry. `JTCU` occurred at
offset zero in ciphertext. Decrypting those four bytes with the rest of the
file produces `FF FF FF 10`. No separate JTCU header was observed.

The schedule uses the pure Rust `md5` crate for format interoperability.
Let `K` be the four little-endian ID bytes and `N` their complement. The
258-byte table is zero except at index 1 (2), indices 66 through 129 (the
64-byte constant in `format/apple_data.rs`), and indices 255 and 257 (1).
IDs `0x01f00001` and `0x03000000` select the alternate constant.
`H1 = MD5(K || table || N)` and `H2 = MD5(N || H1 || K)` use raw digests.

1. XOR byte `i` with `H2[i & 15]`.
2. In descending order replace byte `i` with the complement of its XOR with
   the next byte rotated left three bits. Read the current buffer and wrap
   at the end.
3. Compute `v = (i>>24) + (i>>16) + (i>>8) + (i>>5) + H1[i & 15]`
   and `t = (i>>3) + (i>>2) + (i>>1)`. XOR the byte with
   `H1[(v XOR NOT(t)) & 15]` and the low byte of `i`.

`apple_data_in` reverses the passes and visits the middle pass in ascending
order. A one-byte input aliases its own neighbour and loses information.
The two functions round-trip buffers of length at least two.

## Entry and secondary program

The manifest entry may be `game.bin` or another named module. One common
3,176-byte decrypted entry is a bootstrap. Its ARM body opens `app.eda` via
the file manager, XORs every byte, prepares the second image and calls it.
Other entries can create an applet without opening an EDA file.

At bootstrap body offsets `0x634..0x68c`, the XOR key is the low byte of
the sum of all eight bytes of the application ID and file length (two u32s).
Zero selects `0xa9`. `eda::decode` uses this rule. `decode_by_frequency`
is a separate heuristic for files without metadata. It assumes zero is the
most common plaintext byte, rejects ties and requires a recognized layout.

## ARM image layouts

| Layout | Fields | File body | Body in memory | Body r1 |
|---|---|---|---|---|
| `FF FF FF 10` | `+0x04` | `+0x14` | stub + `0x94` | zero |
| Embedded initializer | `+0x80` | `+0x98` | entry + `0x98` | incoming helper |
| Recognized bare ARM | none known | `+0` | entry | incoming argument |

Each field block holds four little-endian u32s in order.

| Relative offset | Meaning |
|---|---|
| 0 | Distance from initializer start to body |
| 4 | Body byte size, including data |
| 8 | Number of relocation words following the body |
| 12 | Optional pre-entry callback offset from the body, zero in tested images |

`APPLE_Core_LoadBinFile` reserves `0x88` bytes before the file. For the packed
layout it copies `0x94` bytes of initializer code to allocation + 8 and patches
the four fields at allocation + `0x84`. Thus the original file body already
starts at allocation + `0x9c`. The ordinary ROM copy path in
`APPLE_Core_LoadAppFromRom` does the same. A separate ROM sentinel path
returns a direct pointer. For unwrapped files the loader moves the bytes to
allocation + 8. The `f0 41 2d e9` variant includes its own ARM initializer.

The initializer derives the body address `B` from the PC. It copies the
marker and helper pointer from entry − 8 and entry − 4 to `B − 8` and `B − 4`.
Starting at `B + size`, it reads exactly `count` little-endian offsets
`o` and adds `B` to the u32 **stored at** `B + o` in table order, modulo
2³². This preserves the low Thumb bit. The packed stub performs the loop at
`+0x40..0x54`, conditionally calls `B + callback` via `BX` at `+0x60` and
branches to `B` at `+0x78`. The embedded variant preserves r1 and branches
at `+0x7c`. The Rust loader models the post-initializer image, rejects
nonzero callbacks and checks alignment, bounds and the exact table length.
Bare recognition uses observed prologues only. It provides no instruction
validation or guarantee of position independence for arbitrary code.

## Platform dispatch

`AppleLoad` supplies the OS table at argument-block offset 8 to `APPLE_Entry`.
`APPLE_InitHelper` builds a separate helper table. Its offsets `0x190`,
`0x194`, `0x198` and `0x19c` point to extensions, exported core services,
OEM services and the OS table respectively. Offsets here are **byte offsets**.
Some entries hold data pointers.

`ISHELL_StartApplet_Imp` passes the entry address as the fifth argument to
`APPLE_ProcMgr_Add`. Its `BLX r3` at `+0xb4` passes the shell in r0, helper
in r1 and module output address in r2. On success the process manager calls
module vtable + 8 with `(module, shell, app_id, applet_out)` in r0–r3.
The common bootstrap clones the helper, replaces its `+0xc0` callback, and
calls the EDA entry at body `+0x788`. The shell queues event zero. The
process manager calls applet vtable + 8 with `(applet, event, parameter, data)`.

For an ID-based launch, the startup event points to a 24-byte record.
Its first two words hold the mode and target application ID. Launch flags
`0x10` and `0x20` select modes 1 and 2 respectively. The default is 0.
The screen width and height are 16-bit fields at `+0x10` and `+0x12`.
The pointer at `+0x14` is null or refers to a copy of the null-terminated
argument in the target's memory.

| Interface | Offset | Observed use |
|---|---|---|
| OS | `0x434`, `0x43c`, `0x440` | Parse signature, decrypt entry, initializer data pointer |
| Helper | `0x68` | Heap allocation. The usual OEM path adds 16 bytes and calls OS `0x1e0` then `0x14` to zero the allocation |
| Helper | `0x00`, `0x04` | Memory move and fill via OS `0x10`, `0x14` |
| Helper | `0x8c`, `0xc0` | Core version and current app instance |
| Shell | `0x00`, `0x08`, `0xb0` | AddRef, CreateInstance, GetDeviceInfoEx |
| Shell | `0x14` | StartApplet(shell, application ID, flags, argument) |
| File manager | `0x08`, `0x0c` | Open and get info. The loader reads size at info + 8 |
| File | `0x0c`, `0x04` | Read and release |

Observed class IDs include `0x01001003` (file manager), `0x01001001`
(display), `0x01001021` (memory bitmap), `0x01002001` (graphics) and
`0x01001017` (thread). Display vtable offsets `0x14`, `0x18`, `0x1c` and
`0x24` denote DrawRect, BitBlt, Update and Backlight. The display bridge supports the following
subset of the observed ABI. Colors passed to DrawRect and SetColor place
red, green and blue in bits 8–15, 16–23 and 24–31 respectively.

| Method | Observed argument or result |
|---|---|
| Shell + `0x2c` | SetTimer takes delay in milliseconds, callback and context after the shell |
| Shell + `0x4c` | LoadResObject with path, resource ID zero and class `0x01001021` returns a memory bitmap |
| Bitmap + `0x30` | GetInfo writes width, height and depth as three u32 values |
| Display + `0x10` | DrawText receives font, UCS-2 text and length, then x, y, rectangle and flags on the stack |
| Display + `0x14` | Rectangle of four signed halfwords (x, y, width, height), outline and fill colors, then flags on the stack |
| Display + `0x18` | Destination x, y and width, then height, source bitmap, source x, y and raster operation on the stack |
| Display + `0x1c` | Update publishes the drawing surface |
| Display + `0x3c` | GetDestination returns a referenced bitmap |
| Display + `0x40` | GetDeviceBitmap writes the referenced bitmap through r1 and returns zero on success |
| Display + `0x48`, `0x4c` | Set and get the clip rectangle |

Guest code also reads bitmap pixels through the pointer at +8 and dimensions
as u16 values at +0x14 and +0x16. The tested blits use raster operation 2.

`SXM_CallVia` is an indirect native call helper.
`SXM_888_MTK_MiniDo` at OS `0x6e0` queries capability `0x97aa` and calls
a returned function with buffer and allocation arguments. The provider and
its transform remain unidentified. Neither call was required on the traced
bootstrap path.

## DLLs and FA1CE101 bundles

DLLs include bare ARM, packed modules, wrapped modules and opaque data.
The `FA 1C E1 01` family uses **big-endian** metadata. The u32 at +4 counts
header bytes following the first eight bytes. The header contains an
eight-byte checksum, a u32 name length, name bytes, three unknown u32s, a
u32 member count and one u32 total length per member. Each member has an
eight-byte checksum, u32 payload size, and that many encoded bytes.

For each record checksum, take the bytes following its checksum, including
the length field, and round the byte count `n` down to a multiple of four.
Define `A(i)` as a big-endian word using relative byte indices `2,0,1,3`
at `i`, and `C(i)` using `5,7,4,6`. The first word XORs `A(i)` for
`i = 0,5,... < n−4`. The second sums `A(i) XOR C(i)` modulo 2³² for
`0 ≤ i < n−8`. Both results are big-endian.

XOR the first 1,024 payload bytes with the byte sum of the payload size
modulo 256 (`k`). For the rest use the low byte of
`k + encoded[0] + encoded[1] * encoded[2] + encoded[3]`, replacing zero
with `0x9a`. A verified `AEDL` DLL uses this same transform after its magic
and yields a packed ARM module. Other AEDL payloads remain unclassified.

`sxpn.bin` has header length `0x38`, name `sxpn` and six members. Their ARM
entries each allocated a function table and returned three callbacks in an
isolated probe. Some applications reference this bundle from inside decoded
EDA code. The callback semantics and title-specific selection remain open.
The 40-byte DLL variant starting with word 1 is also unresolved.

## Verification

Run `cargo test -p jraemu-core` for synthetic fixtures, malformed inputs,
known cipher outputs and relocation checks. With application data available,
`cargo test -p jraemu-core --test corpus_smoke -- --ignored --nocapture`
also checks manifest selection, key agreement, decryption, relocation,
EDA decoding, packaged entries, DLL structure and a startup framebuffer. These checks do not
measure gameplay compatibility.
