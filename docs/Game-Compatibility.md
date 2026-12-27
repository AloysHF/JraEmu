# Game Compatibility

JraEmu reached a race in **Speed Addict II** and placed a sunflower in
**植物大战僵尸**. Another 22 applications responded to a key on a menu or
prompt. Three showed purchase prompts only. No full playthrough has been
verified.

[In-game actions](#in-game-actions) · [Menus](#menus-and-dialogs) ·
[Startup prompts](#startup-prompts) · [No capture](#no-capture) ·
[Reproduce](#reproducing-the-results)

## Test coverage

| Input | Tested | Nonblank capture | No display update | Execution stopped |
| --- | ---: | ---: | ---: | ---: |
| Installed directory | 63 | 27 | 1 | 35 |
| `.jra` archive | 41 | 22 | 0 | 19 |
| **Total** | **104** | **49** | **1** | **54** |

Each row below identifies an installation. A value in **Archive** gives
the first 12 hex digits of the corresponding `.jra` SHA-256. A dash means
only the installation was tested. All 41 archives were run separately.
Each matched the paired installation's PNG byte for byte or stopped with
the same diagnostic. The 104 runs therefore cover 63 installations, including
variants such as `appman_beta4` and `appman_beta8`.

The tests used the release build of `jra_headless` at `3969306` with a
5,000,000-instruction budget for boot and a fresh budget per frame.
**Frames** gives the run length. Each `frame:key` press starts at a
zero-based frame and releases on the next frame. `lsk` and `rsk` are the
left and right soft keys. **Idle** means no keys. All captures are 240×320
RGB565 frames saved as PNGs. The substitute `unifont` glyphs can differ
from handset text.

## In-game actions

| Application | Archive | Screenshot | Frames | Input | Verified result |
| --- | --- | --- | ---: | --- | --- |
| `zwjs_240320` | `9779eacd61b0` | <img src="images/zwjs_plant.png" width="120" alt="Sunflower planted on the second tile"> | 630 | [Plant](#planting-a-sunflower) | 植物大战僵尸 — moved the cursor and planted a sunflower. |
| `race_240320` | `4acd3139b295` | <img src="images/race_track.png" width="120" alt="Car on the track in fourth place"> | 1330 | [Race](#starting-a-race) | Speed Addict II Underground — the car reaches 215 km/h. The left soft key opens Pause. |

### Planting a sunflower

The [main menu](images/zwjs_240320.png) appears at 300 frames with just
`40:ok`. Adding `200:ok` enters the level. Without further input the run
reaches a [game-over message](images/zwjs_gameplay.png) at 900 frames.

```bash
cargo run --release -p jraemu-tools --bin jra_headless -- \
  path/to/apple/zwjs_240320 --frames 630 --instruction-limit 5000000 \
  --press 40:ok --press 200:ok --press 405:3 --press 460:ok \
  --press 500:ok --press 560:right --press 590:ok -S zwjs_plant.png
```

Omit the last two presses to compare the same frame. The placement cursor
stays on the first tile with 125 sun. Moving right and confirming puts a
sunflower on the second tile and leaves 75 sun.

### Starting a race

`100:rsk` dismisses the payment prompt. The [title screen](images/race_240320.png)
appears at 200 frames and the Play menu at 900. The following sequence
selects Free Race and advances through car selection to the track.

```bash
cargo run --release -p jraemu-tools --bin jra_headless -- \
  path/to/apple/race_240320 --frames 1330 --instruction-limit 5000000 \
  --press 100:rsk --press 900:ok --press 950:ok --press 1000:ok \
  --press 1050:ok -S race_track.png
```

Add `--press 1300:lsk` to open the pause menu at the same capture frame.
Steering and race completion remain unverified.

## Menus and dialogs

These runs verify a response to input, such as a changed selection or a
transition past a sound prompt. For idle captures, the result column gives
the additional input check. The linked music prompts use 240 idle frames.
Sound prompts do not establish audio playback.

| Application | Archive | Screenshot | Frames | Input | Verified result |
| --- | --- | --- | ---: | --- | --- |
| `abook` | `19bcf96a93d9` | <img src="images/abook.png" width="120" alt="Bookshelf menu"> | 60 | Idle | 声色 E 书库 — the 3×3 menu has 695 colors. Adding `40:right` moves the highlight to 网络新闻. |
| `bsfb_240320` | — | <img src="images/bsfb_menu.png" width="120" alt="宝石风暴 title"> | 240 | `40:lsk` | 宝石风暴 — [music prompt](images/bsfb_240320.png) to Start. Adding `220:ok` shows a module update at 400 frames. |
| `cs_240320` | `018db55455f4` | <img src="images/cs_menu.png" width="120" alt="CS main menu"> | 240 | `40:lsk` | CS — [music prompt](images/cs_240320.png) to the menu. Adding `220:ok` in a 400-frame run hits unsupported service `0x00039118`. |
| `ddz_240320` | — | <img src="images/ddz_240320.png" width="120" alt="斗地主 menu"> | 120 | `40:lsk` | 斗地主争霸 — the illustrated menu opens with Start selected. |
| `emc_240320` | `b3015697b0e8` | <img src="images/emc_240320.png" width="120" alt="恶魔城 title"> | 200 | `40:lsk` | 恶魔城 — the title screen offers a new game. |
| `fczz_240320` | `96b3cf633926` | <img src="images/fczz_240320.png" width="120" alt="Warrior menu"> | 200 | `40:lsk` | The warrior menu highlights 开始游戏. |
| `fish_240320` | — | <img src="images/fish_240320.png" width="120" alt="捕鱼吃小鱼 menu"> | 120 | Idle | 捕鱼吃小鱼 — adding `40:ok` and running 300 frames reaches a [module update](images/fish_update.png) after 46 updates. Network access is unavailable. |
| `fy_240320` | `b14bea793c45` | <img src="images/fy_240320.png" width="120" alt="风云 menu"> | 200 | `40:lsk` | 风云 — the pointer highlights 风云之战. |
| `hb_240320` | `f60b0239f069` | <img src="images/hb_240320.png" width="120" alt="梦幻迪斯尼 title"> | 200 | `40:lsk` | 梦幻迪斯尼 — the title screen highlights Start between two arrows. |
| `hy_240320` | `614d17db2bbe` | <img src="images/hy_240320.png" width="120" alt="Vertical game menu"> | 200 | `40:lsk` | A five-column menu opens with 开始游戏 highlighted. |
| `jmfx_240320` | `91f8c77490b8` | <img src="images/jmfx_240320.png" width="120" alt="绝密飞行 settings selection"> | 200 | `150:down` | 绝密飞行 — Down moves the highlight from 新游戏 to 设置. |
| `kxgy_240320` | `d4b4cefc6efe` | <img src="images/kxgy_240320.png" width="120" alt="开心果园 title"> | 200 | `40:lsk` | 开心果园 — the title screen offers 游戏开始. |
| `ltzy_240320` | `0489e3838f39` | <img src="images/ltzy_240320.png" width="120" alt="雷霆战鹰 menu"> | 200 | `40:lsk` | 雷霆战鹰 — the helicopter menu highlights 开始游戏. |
| `mryg_240320` | `e0c30c83a60a` | <img src="images/mryg_240320.png" width="120" alt="Exit selected on the scroll"> | 200 | `150:right` | Right moves the selection from 开始抽签 to 退出游戏. |
| `nkxnc_240320` | — | <img src="images/nkxnc_240320.png" width="120" alt="开心农场 help selection"> | 200 | `150:down` | 开心农场 — Down moves the highlight to 游戏帮助. |
| `rzg_240320` | `50d76f371cd8` | <img src="images/rzg_240320.png" width="120" alt="忍者神龟 title"> | 200 | `40:lsk` | 忍者神龟 — the title screen shows the Start banner. |
| `sjb_240320` | `825287b28545` | <img src="images/sjb_240320.png" width="120" alt="World Cup mode menu"> | 300 | `40:lsk` `230:ok` | 南非世界杯 — OK advances from the title to the mode menu with 世界杯 selected. |
| `tlol_240320` | `d091f5e82bb3` | <img src="images/tlol_240320.png" width="120" alt="天龙八部 menu"> | 200 | `150:right` | 天龙八部 Online — Right highlights 开始游戏. Online play remains untested. |
| `wytq_240320` | — | <img src="images/wytq_240320.png" width="120" alt="至尊台球 menu"> | 200 | `40:lsk` | 至尊台球 — a ball marks 开始游戏. |
| `xbqs_240320` | `e04e795bc2ca` | <img src="images/xbqs_240320.png" width="120" alt="西部枪手 menu"> | 200 | `40:lsk` | 西部枪手 — the title screen shows Start and the 确定 soft key. |
| `xqj_240320` | `0447e14798f8` | <img src="images/xqj_240320.png" width="120" alt="寻秦记 title"> | 200 | `40:lsk` | 寻秦记 — the title screen shows 继续游戏. |
| `xyj_240320` | `55def515bf6f` | <img src="images/xyj_240320.png" width="120" alt="轩辕剑 menu"> | 200 | `40:lsk` | 轩辕剑 — the menu highlights 开始游戏. |

## Startup prompts

The following runs stopped at the capture frame without answering a purchase
prompt. Payment and access beyond the prompt remain untested.

| Application | Archive | Screenshot | Frames | Input | Verified result |
| --- | --- | --- | ---: | --- | --- |
| `brewjtbw_240` | `252381c632c6` | <img src="images/brewjtbw_240.png" width="120" alt="Character purchase prompt"> | 200 | Idle | A 4-yuan prompt offers access to all characters. |
| `gamelqxh_240` | `775b3d2b3ab3` | <img src="images/gamelqxh_240.png" width="120" alt="Purchase confirmation"> | 200 | Idle | A 4-yuan purchase prompt offers permanent access. |
| `gamesg_240` | `352b0f356628` | <img src="images/gamesg_240.png" width="120" alt="三国之一统天下 purchase prompt"> | 200 | Idle | 三国之一统天下 — the prompt lists a 4-yuan charge and two soft keys. |

## No capture

Each input below used a 200-frame target with no keys. `umbookdown` completed
the run with zero display updates. It uses an `abook.aif` manifest and requests
another applet via `IShell_StartApplet` (`0x030000ed`). The runtime does not
switch applets. The other 35 installations stopped during execution.

| Application | Archive | Observed stop |
| --- | --- | --- |
| `appman` | `3048c68c3f02` | Unsupported service at `0x0003b10c` |
| `appman_beta4` | `006a332ca670` | Guest read fault at `0x00000870` (1 byte) |
| `appman_beta8` | — | Guest read fault at `0x00000870` (1 byte) |
| `cmread_240320` | — | Unsupported service at `0x00030020` |
| `god_2400320` | — | Unsupported service at `0x0003009c` |
| `hybird_240320` | — | Unsupported service at `0x0003013c` |
| `hyxhsxy_240320` | `e13406b098c3` | Unsupported service at `0x0003013c` |
| `hyxssjx_240320` | `8284a9139305` | Unsupported service at `0x0003013c` |
| `kxct_240320` | `58e4984588cb` | Instruction limit reached at `0x0040219a` |
| `kxmc_240320` | `88076bf3d10b` | Instruction limit reached at `0x00401f22` |
| `msbflzc2_240320` | `0e049ca8cb4b` | Unsupported service at `0x0003d134` |
| `msfind` | `10b201cacd11` | Unsupported service at `0x0003d134` |
| `msfkkdc_240320` | — | Unsupported service at `0x00030020` |
| `mshlddz_240320` | — | Unsupported service at `0x00030020` |
| `msjwt_240320` | `da23f696834f` | Unsupported service at `0x0003d108` |
| `msld_240400` | `cbb61ed43de5` | Unsupported service at `0x0003d108` |
| `msminer` | `f991a9ca72a2` | Unsupported service at `0x00032158` |
| `mssgws` | `aee6d62ccc78` | Unsupported service at `0x0003009c` |
| `msslug` | `a2a6c1449611` | Unsupported service at `0x0003009c` |
| `mstccw_240320` | `d4d005fc0f10` | Unsupported service at `0x0003009c` |
| `mstom` | `2c933682c0e1` | Unsupported service at `0x0003b10c` |
| `msturn176` | `56d1c11ae934` | Unsupported service at `0x00032158` |
| `mswc_240320` | — | Guest read fault at `0x00000870` (1 byte) |
| `msxjkp_240320` | `6c417d621711` | Unsupported instruction `0xe1620a80` at `0x00401fc4` |
| `mszlcs_240320` | `27fd2341c29f` | Unsupported service at `0x0003d108` |
| `mszycq_240320` | `c2bdcf3bf158` | Unsupported service at `0x0003d108` |
| `SxImage` | — | Guest read fault at `0x00000004` (4 bytes) |
| `umbook` | — | Unsupported service at `0x00039170` |
| `umbookdown` | — | No display update after 200 frames |
| `ummusic` | — | Unsupported service at `0x000311b8` |
| `umpay` | — | Unsupported instruction `0xe1cda4d8` at `0x004210e0` |
| `umvchat` | — | Unsupported service at `0x00034034` |
| `umweath_240320` | — | Unsupported service at `0x0003b10c` |
| `videodl` | — | Unsupported service at `0x000311b8` |
| `videoplayer` | — | Unsupported service at `0x00039170` |
| `xqol_240320` | — | Unsupported instruction `0xe1600580` at `0x0041372c` |

## Reproducing the results

Supply your own application directories or archives. Run the [batch script](../scripts/batch-screenshots.ps1)
from the repository root in PowerShell. Use a separate output directory
for the 200-frame idle comparison.

```powershell
./scripts/batch-screenshots.ps1 -GameDirectory ./apple -OutputDirectory ./out/scripted -ReportPath ./out/scripted.json
./scripts/batch-screenshots.ps1 -GameDirectory ./apple -NoRecipes -Frames 200 -OutputDirectory ./out/idle -ReportPath ./out/idle.json
```

The script writes archive captures under `packages/` and installed captures
directly in the output directory. Both runs above finish with exit code 1
when any capture fails. The JSON report still includes every input.
`Pass` in the report means the harness wrote a PNG. Check the image and
compare input schedules before assigning a compatibility result.

The separate `abook_startup_presents_a_repeatable_rgb565_menu` test checks
two cold boots, two display updates per boot and CRC32 `3b5a64f1` over
little-endian RGB565 pixels after 60 idle frames. The [format tests](Jra-File-Formats.md#verification)
also cover manifest parsing and module loading. Those checks alone say
nothing about gameplay, saving, audio or network access.

When reporting a problem, include the build revision, input identifier and
hash, exact command, observed screen or error, and expected behavior.
Do not attach application packages or extracted resources.
