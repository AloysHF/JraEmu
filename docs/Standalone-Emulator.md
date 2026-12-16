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
| `--virtual-keypad` | Show the on-screen keypad |
| `--screen WxH` | Override the detected screen resolution |
| `--info` | Print package information and exit |
| `--headless` | Run without a window |
| `--frames N` | Frames to run in headless mode (default 60) |
| `-S, --screenshot PATH` | Write a PNG screenshot in headless mode |

## Headless Capture

```bash
jraemu path/to/game.jra --headless --frames 120 --screenshot shot.png
```

## Controls

| Action | Key |
|---|---|
| D-pad | Arrow keys |
| OK / Select | Enter |
| Left / Right soft key | Z / X |
| Digits | 0–9 |
| `*`, `#` | `*`, `#` |
| Exit | Escape |

Guest execution is not yet implemented; the standalone frontend presents a
deterministic boot frame from verified manifest metadata.
