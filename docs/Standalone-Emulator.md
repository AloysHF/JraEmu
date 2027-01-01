# Standalone Emulator

The `jraemu` binary is the standalone desktop frontend. By default it opens a
window and presents the guest framebuffer at the platform frame rate (30 fps).
Headless modes and the dedicated tools provide deterministic inspection and
capture.

## Building

```bash
cargo build --release -p jraemu --bin jraemu
```

The frontend needs a Rust stable toolchain plus the desktop libraries required
by `minifb` (X11/ALSA development packages on Linux).

## GUI launcher

Starting `jraemu` with **no arguments** opens a launcher window instead of
printing a CLI error. It lets you pick a `.jra` package or an unpacked
`apple/<app>` directory and spawns the same executable with explicit CLI
arguments. Dropping a file sets the application; dropping a folder sets an
unpacked application directory.

The launcher shows the equivalent command line (`jraemu.exe …`) live as you
edit the form, with a copy button for pasting into a terminal. An optional
extra-arguments field appends additional CLI flags (for example `--scale 2`)
to both the preview and the launched process. The `添加参数` list is generated
from the real `jraemu` CLI definition, so every available option is listed
with its Chinese description, value placeholder and default; clicking an entry
inserts it. Typing `--` shows matching completions, and the field checks the
input live: unknown options, missing values, duplicates and stray positional
arguments are reported and block launching until fixed.

JraEmu needs no firmware or system directory, so the launcher only asks for the
application package or directory.

Passing **any** argument — including `--help`, `--version`, a game path, or a
headless flag — bypasses the launcher and keeps the command-line behaviour
described below. The launcher remembers recent applications in the platform
config directory (`%APPDATA%\jraemu` on Windows,
`~/Library/Application Support/jraemu` on macOS, `$XDG_CONFIG_HOME/jraemu` or
`~/.config/jraemu` on Linux). Child output goes to
`%TEMP%\jraemu-last-launch.log` and its tail is shown if the emulator exits
with an error. When started by double-click on Windows, the short-lived
console window is hidden; a terminal you opened yourself stays open.

The launcher UI lives in the shared
[`emu-shell`](https://github.com/AloysHF/emu-shell) crate so future emulator
projects can reuse the same shell instead of copying the window code.

## Interactive window

```bash
jraemu path/to/app.jra
jraemu path/to/apple/abook --scale 2 --screen 240x320
```

The presented RGB565 framebuffer is scaled by `--scale` (integer, default 1).
The default panel is 240×320; `--screen WIDTHxHEIGHT` overrides it. Press
**Escape** or close the window to exit. If the guest halts on an unsupported
instruction or service call, the command exits with that error.

### Controls

The window maps host keyboard and a connected physical gamepad onto the
guest's 19-key phone keypad. Both sources can be used at the same time.

| Host key | Guest key |
|---|---|
| Arrow keys | D-pad up / down / left / right |
| Enter | OK / confirm |
| X | Left soft key |
| Z | Right soft key |
| S | `*` |
| A | `#` |
| 0–9 | Number keys |

Every guest key has exactly one physical key and no aliases. Q, W and Right
Shift are unused, and the number pad does not map `*`, `/` or Enter. The
default table matches the libretro core's `RETRO_DEVICE_KEYBOARD` table and
RetroArch's default keyboard-to-RetroPad bindings.

The `--remap` option rebinds a guest key to any host key using
`GUEST_KEY:KEY` syntax. Guest key names are `0`–`9`, `q` (left soft key),
`e` (right soft key), `enter` (OK), `left`, `right`, `up`, `down`, `n`
(`*`), and `m` (`#`); host keys use names such as `space`, `x`, `f1`, or
`backspace`. Escape is always reserved for exiting:

```bash
# Confirm with Space instead of Enter
jraemu path/to/app.jra --remap enter:space

# Move the dpad to WASD and confirm with Space
jraemu path/to/app.jra --remap up:w --remap down:s --remap left:a --remap right:d --remap enter:space
```

Physical gamepads use the RetroPad layout, identical to the libretro core:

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
R2 and R3 are unused outside the L3 layer. Physical pads report the same
layout through gilrs: South is A, East is B, North is X, West is Y, LeftThumb
is L3 and LeftTrigger is L.

### Virtual keypad

`--virtual-keypad` draws a phone-shaped keypad around the game screen: a 3×7
dock below in portrait, or two 3×4 side rails flanking the centred game in
landscape, and grows the window accordingly. It exposes all 19 guest keys:
`L`/`R` soft keys, the D-pad with `OK`, digits `1`–`9`/`0`, `*` and `#`, plus
decorative green answer and red hang-up handset keys in the two outer cells
of the down row that emit no guest key. Left-clicking a keypad button holds
that guest key while the mouse button is down and releases it when released;
keyboard, gamepad and keypad presses combine as a logical OR per guest key.

Mouse or touch input on the guest screen is forwarded to the guest as pen
events: a press sends pen down (`0x723`) followed by pen move (`0x724`),
dragging sends pen move, and releasing sends pen up (`0x726`) at the last held
coordinates, with X in wparam and Y in dwparam. Titles that handle pen input
respond to clicks or drags; keypad-only titles ignore them. With
`--virtual-keypad` enabled, the keypad area drives its buttons while the game
area keeps sending guest pen input.

```bash
jraemu path/to/app.jra --virtual-keypad
```

The libretro core exposes the same keypad through the `Virtual Keypad` core
option and reads it with the libretro pointer device. Use `jra_headless` with
`--press` schedules for deterministic scripted input.

## Options

| Option | Description |
|---|---|
| `--scale N` | Integer window scale factor (default 1) |
| `--screen WxH` | Override the panel resolution (default 240×320) |
| `--virtual-keypad` | Draw the clickable 19-key phone keypad around the game screen (dock below in portrait, side rails in landscape) |
| `--info` | Print package metadata and exit |
| `--headless` | Run without a window |
| `--frames N` | Frames to run in headless mode (default 60) |
| `-S, --screenshot PATH` | Write a PNG screenshot in headless mode |
| `--remap GUEST_KEY:KEY` | Remap a guest key to a host key (repeatable) |

## Package inspection

```bash
jraemu path/to/app.jra --info
jra_info path/to/app.jra
```

`--info` prints the loaded application name, `.aif` summary, screen geometry
and the sizes of the `app.eda` program and encrypted entry block. `jra_info`
prints the same metadata from the tools crate; `jra_extract` unpacks a
`.jra` package into a directory.

## Headless runs

```bash
# Run without a window and capture the presented frame
jraemu path/to/app.jra --headless --frames 120 --screenshot shot.png
```

Screenshots require at least one guest display update; a blank startup is an
error rather than an empty image. The standalone frontend uses a budget of
5,000,000 steps for boot and another 5,000,000 per frame.

For custom budgets and scripted input, use the dedicated harness:

```bash
cargo run --release -p jraemu-tools --bin jra_headless -- \
  path/to/apple/ddz_240320 --frames 120 --instruction-limit 5000000 \
  --press 40:lsk -S ddz.png
```

### `jra_headless` options

| Option | Description |
|---|---|
| `--frames N` | Number of frames to run (default 60) |
| `--instruction-limit N` | Shared budget for boot, then a fresh budget per frame (default 5,000,000) |
| `-S, --screenshot PATH` | Write a PNG screenshot of the presented frame |
| `--press FRAME:KEY` | Press a key at `FRAME`, released on the next frame; repeatable |

`--press` keys: `up`, `down`, `left`, `right`, `ok` (also `enter`), `lsk`,
`rsk`, `0`-`9`, `star` (or `*`) and `pound` (or `#`).

## Key mapping

| Guest key | Meaning |
|---|---|
| `up` / `down` / `left` / `right` | Directional pad |
| `ok` | Center OK / Enter key |
| `lsk` / `rsk` | Left / right soft keys |
| `0`-`9` | Numeric keypad |
| `star` / `pound` | `*` and `#` keys |

## Batch captures

To capture a whole corpus, run `scripts/batch-screenshots.ps1
-GameDirectory <dir>`; it builds `jra_headless` when `-Binary` is omitted.
Captures go to `tmp/work/batch-screenshots` by default. Set `-OutputDirectory`
to choose another directory and `-ReportPath` to write a JSON report with the
capture, input schedule, pixel counts, halt reason and upload timestamp. Use
`-Press` to supply a default key schedule for titles without a recipe.

## Logging

Set `RUST_LOG=jraemu_core::machine::runtime=debug` to trace service calls.
Append `,jraemu_core::machine::cpu=trace` for an instruction and register trace.
