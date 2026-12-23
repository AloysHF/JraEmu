# RetroArch Core

JraEmu ships a libretro core (`jraemu_libretro`). The core implements the
libretro ABI, loads `.jra` packages, boots the native runtime in
`retro_load_game`, presents guest frames, and forwards RetroPad, analog stick,
keyboard and pointer input (guest touch and the optional virtual keypad) in
`retro_run`. Live save states and audio output are not implemented yet.

## Building

```bash
cargo build -p jraemu-libretro --release
```

The cdylib is named `jraemu`; copy it into RetroArch as
`jraemu_libretro.<ext>` (`dll` on Windows, `so` on Linux and Android, `dylib`
on macOS):

```text
target/release/jraemu.dll          → $RETRO_ARCH_HOME/cores/jraemu_libretro.dll
target/release/libjraemu.so        → $RETRO_ARCH_HOME/cores/jraemu_libretro.so
target/release/libjraemu.dylib     → $RETRO_ARCH_HOME/cores/jraemu_libretro.dylib
crates/jraemu-libretro/jraemu_libretro.info → $RETRO_ARCH_HOME/info/
```

The install location is read from the `RETRO_ARCH_HOME` environment variable.
Only `$RETRO_ARCH_HOME/cores` and `$RETRO_ARCH_HOME/info` may be modified; do
not touch other parts of the RetroArch installation.

Prebuilt cores for Windows, macOS, Linux (x86_64, aarch64, i686, armhf),
Android, iOS, webOS, Nintendo Switch, PlayStation Vita and the browser
(EmulatorJS) come from
the rolling `nightly-build` release. See [Switch Libretro
Core](Switch-Libretro-Core.md) for the Switch archives.
See [PS Vita Libretro Core](PSV-Libretro-Core.md) for the Vita VPK.

## Content

- Extensions: `.jra` (ZIP packages) and `.zip`
- `need_fullpath` and `block_extract` are true: the frontend passes the
  package path and the core opens it directly
- The `.jra` package must contain the `.aif` manifest and entry files

## Controls

The core reads the RetroPad (with analog sticks) and the keyboard each frame.

| RetroPad | Guest key |
|---|---|
| D-pad, left/right sticks | D-pad up / down / left / right |
| Start | OK / confirm |
| A | Left soft key |
| B | Right soft key |
| X | `*` |
| Y | `#` |
| Hold L3 + D-pad/sticks | Digits 1–4 (up, down, left, right) |
| Hold L3 + A / B / X / Y | Digits 5 / 6 / 7 / 8 |
| Hold L3 + Start | Digit 9 |
| Hold L3 + L | Digit 0 |

L3 is a pure modifier: while held, the normal pad keys are suppressed and the
face buttons produce digits instead; L3 alone sends nothing. L, R, Select, L2,
R2 and R3 are unused outside the L3 layer. Each guest key has exactly one
RetroPad entry or L3 combination, with no aliases. The input descriptors
registered with the frontend expose the same layout.

Keyboard input is polled through `RETRO_DEVICE_KEYBOARD`:

| Host key | Guest key |
|---|---|
| Arrow keys | D-pad up / down / left / right |
| Enter | OK / confirm |
| X | Left soft key |
| Z | Right soft key |
| S | `*` |
| A | `#` |
| 0–9 | Number keys |

Every guest key has exactly one keyboard key and no aliases. Q, W and Right
Shift are unused, and the number pad does not map `*`, `/` or Enter.
RetroArch's default keyboard-to-RetroPad bindings match the direct keyboard
table: X→A (left soft), Z→B (right soft), S→X (`*`), A→Y (`#`), Q→L (unused),
Enter→Start (OK) and the arrow keys→D-pad. RetroPad and keyboard sources
therefore combine as a plain logical OR per guest key, with no conflicts to
resolve.

### Virtual keypad

`Virtual Keypad` (`jraemu_virtual_keypad`, `disabled` default, `enabled`)
draws the clickable 19-key phone keypad (`L`/`R`, D-pad, `OK`, `1`–`9`, `0`,
`*`, `#`) around the guest screen and updates the reported geometry through
`SET_GEOMETRY`. The layout follows the host display orientation reported by
the frontend through the private environment command
`RETRO_ENVIRONMENT_GET_HOST_ORIENTATION` (`0x20001`): a portrait host gets a
3×7 dock below the game, a landscape host gets two 3×4 side rails flanking the
centred game; without that report the core falls back to the guest screen
orientation. The two outer cells of the down row render decorative green
answer and red hang-up handset keys that emit no guest key. The pointer device
on port 0 drives both the guest screen and the keypad: presses inside the
keypad hold the hit key while pressed, while presses on the guest screen send
guest pen events, and PRESSED/X/Y are polled each frame. On the guest screen, a press sends pen down (`0x723`)
followed by pen move (`0x724`), dragging sends pen move, and releasing sends
pen up (`0x726`) at the last held coordinates, with X in wparam and Y in
dwparam. Titles that handle pen input respond to mouse or touchscreen input;
keypad-only titles ignore it. The keypad combines with RetroPad and keyboard
states as a logical OR per guest key.

## Core options

`jraemu_libretro.info` sets `core_options = "true"`.

| Option | Key | Default | Values |
|---|---|---|---|
| `Virtual Keypad` | `jraemu_virtual_keypad` | `disabled` | `disabled`, `enabled` |

## Save states

`retro_serialize` / `retro_unserialize` use the same versioned, checksummed
`JRASTAT` envelope as the standalone core (one version at present). Save
states only cover the pre-boot machine header: the machine rejects save and
restore while a native runtime is active.

## Status and roadmap

| Capability | Current 0.1.0 behaviour |
|---|---|
| Load `.jra` package | Yes; metadata and screen geometry (240×320, 30 fps) |
| Present frame | Yes; XRGB8888 buffer driven by the native runtime |
| Guest execution | Yes: `retro_load_game` boots the runtime; `retro_run` advances frames |
| Input forwarding | Yes: RetroPad, analog sticks, keyboard and pointer input (guest touch and virtual keypad) |
| Live save states | Pending: rejected while the native runtime is active |
| Audio | Pending: silent |
