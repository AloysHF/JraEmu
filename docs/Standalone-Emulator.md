# Standalone Emulator

## Supported Platforms

Windows, Linux, and macOS (x86_64 and aarch64).

## Build

```bash
cargo build --release -p jraemu --bin jraemu
```

## Usage

```bash
jraemu path/to/game.jra
jraemu path/to/apple/abook --scale 2 --virtual-keypad
jraemu path/to/game.jra --screen 240x400
```

## Options

| Option | Description |
|---|---|
| `--scale N` | Integer window scale factor |
| `--virtual-keypad` | Reserved for the on-screen keypad |
| `--screen WxH` | Override the detected screen resolution |
| `--info` | Print package information and exit |
| `--headless` | Run without a window |
| `--frames N` | Frames to run in headless mode (default 60) |
| `-S, --screenshot PATH` | Write a PNG screenshot in headless mode |

## Headless Capture

```bash
jraemu path/to/game.jra --headless --frames 120 --screenshot shot.png
```

## Planned controls

| Action | Key |
|---|---|
| D-pad | Arrow keys |
| OK / Select | Enter |
| Left / Right soft key | Z / X |
| Digits | 0–9 |
| `*`, `#` | `*`, `#` |
| Exit | Escape |

Escape closes the desktop window. Guest key delivery and the virtual keypad
are pending. The frontend runs the native startup path and uses a budget
of 5,000,000 steps for boot and another 5,000,000 per frame. Both headless
frontends report failures and require a guest display update for screenshots.

Use the dedicated tool for a custom budget or a startup-only capture.

```bash
cargo run -p jraemu-tools --bin jra_headless -- path/to/app --frames 0 --instruction-limit 5000000 -S startup.png
```

Set `RUST_LOG=jraemu_core::machine::runtime=debug` to trace service calls.
Append `,jraemu_core::cpu=trace` for an instruction and register trace.
