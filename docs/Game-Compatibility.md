# Game Compatibility

Compatibility claims require a reproducible test: boot, run for a fixed number
of frames with defined input, and capture the rendered framebuffer. A machine
reaching a "Ready" state, an exit code of 0, or a blank frame is **not**
evidence of working rendering or interaction.

## Current status

| Application | Status | Input schedule | Reproduced result | Capture |
|---|---|---|---|---|
| `abook` | Partial | none | 60 frames, 2 display updates; 240×320 bookshelf menu (695 colors) | [abook.png](images/abook.png) |
| `ddz_240320` | Partial | `40:lsk` | 120 frames, 121 updates; illustrated 斗地主 main menu (362 colors) | [ddz_240320.png](images/ddz_240320.png) |
| `zwjs_240320` | Partial | `40:ok` | 300 frames, 301 updates; illustrated main menu (131 colors) | [zwjs_240320.png](images/zwjs_240320.png) |
| `zwjs_240320` | Partial | `40:ok`, `200:ok` | 900 frames, 901 updates; in-level gameplay scene with a game-over prompt | [zwjs_gameplay.png](images/zwjs_gameplay.png) |
| `fish_240320` | Partial | none | 120 frames, 121 updates; 捕鱼吃小鱼 menu (173 colors) | [fish_240320.png](images/fish_240320.png) |
| `fish_240320` | Partial | `40:ok` | 300 frames, 46 updates; selecting 开始游戏 enters a 模块更新 dialog that needs network services | [fish_update.png](images/fish_update.png) |
| `race_240320` | Partial | `100:rsk` | 900 frames; credit prompt shows at 600 idle frames and the title screen renders after the scripted key; deeper menu navigation reaches an unimplemented service | [race_240320.png](images/race_240320.png) |
| `bsfb_240320` | Boot-only | none | 240 frames, 241 updates; 是否打开音乐? prompt (4 colors) | [bsfb_240320.png](images/bsfb_240320.png) |
| `cs_240320` | Boot-only | none | 240 frames, 241 updates; 打开音乐? prompt (2 colors) | [cs_240320.png](images/cs_240320.png) |
| `umbookdown` | Blocked | none | Boots without presenting a frame; requests `IShell_StartApplet` (`0x030000ed`), which the single-applet runtime does not switch to | — |

All listed captures are 240×320 RGB565 output rendered through the substitute
`unifont` glyphs, so Chinese text metrics and antialiasing differ from the
original handset fonts. Rendering a level or menu is not evidence that the
game loop, audio, saving or online features work.

The `umbookdown` launcher shares the `abook` manifest name in its package, so
loading it reports the manifest name `abook`; it fetches the `umbook` applet
and stops at the applet switch. `fish_240320` also shows a module-update
dialog after 开始游戏, which is blocked on the unconnected network manager.

### Format coverage

Separate format tests parse 63 manifests/entries (51 packed, 12 embedded,
2 JTCU) and decode 62 `app.eda` modules (12 packed, 44 embedded, 6 bare), plus
41 `.jra` ZIP entries, 559 non-entry `.bin` resources, 25 classified DLLs
(4 `FA1CE101` bundles with 12 members, 4 opaque) and an `AEDL`-wrapped module.
These counts measure loading only.

## Reproducing a capture

Run the headless harness against an installed `apple/<app>` directory or a
`.jra` package:

```bash
cargo run --release -p jraemu-tools --bin jra_headless -- \
  path/to/apple/abook --frames 60 --instruction-limit 5000000 -S abook.png
```

Scripted key presses repeat `--press FRAME:KEY` (the key is released on the
following frame):

```bash
cargo run --release -p jraemu-tools --bin jra_headless -- \
  path/to/apple/zwjs_240320 --frames 900 --instruction-limit 5000000 \
  --press 40:ok --press 200:ok -S zwjs_gameplay.png
```

The ignored `abook_startup_presents_a_repeatable_rgb565_menu` test checks two
cold boots, two display updates per boot, 60 idle frames and CRC32
`3b5a64f1` over row-major little-endian RGB565 pixels (matching the 240×320
`abook.png` capture, 695 colors).

To refresh the gallery, run `scripts/batch-screenshots.ps1 -GameDirectory
<dir> -OutputDirectory docs/images`; recipes for the verified titles above are
built in. The default output directory is `tmp/work/batch-screenshots`.

## Verification method

For each title, record:

- game name and file hash
- executable / core version and build hash
- command line, frame limit, instruction limit, input events
- display dimensions and orientation
- exit code and machine state
- screenshot under `docs/images/` and whether it shows non-blank rendering

Results are categorized as Pass (renders and responds), Partial (boots with
known limitations), Boot-only (renders a startup frame without verified
interaction), or Fail. Missing / not-run cases are recorded explicitly rather
than omitted.

## Reporting

Report compatibility gaps with a reproducible capture and the observed versus
expected behavior. Do not report a title as working based on a title screen
alone, and never include game packages or extracted game assets in reports.
