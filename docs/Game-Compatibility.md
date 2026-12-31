# Game Compatibility

All **63 installed directories** and **41 archives** produced nonblank
screenshots in both the idle and scripted runs. One launcher, `umbookdown`,
requires the separately installed `umbook` reader to display a screen.

Scripted input reached a race in **Speed Addict II**, placed a sunflower in
**植物大战僵尸** and opened a level in **CS**. A title screen, menu or offline
error confirms only the screen shown. No full playthrough has been verified.

[In-game actions](#in-game-actions) · [Menus](#menus-and-dialogs) ·
[Timed captures](#timed-captures) · [Startup prompts](#startup-prompts) · [Applet launch](#applet-launch) ·
[Reproduce](#reproducing-the-results)

## Test coverage

| Input | Tested | Nonblank capture | No display update | Execution stopped |
| --- | ---: | ---: | ---: | ---: |
| Installed directory | 63 | 63 | 0 | 0 |
| `.jra` archive | 41 | 41 | 0 | 0 |
| **Total** | **104** | **104** | **0** | **0** |

Each row below identifies an installation. A value in **Archive** gives
the first 12 hex digits of the corresponding `.jra` SHA-256. A dash means
only the installation was tested. All 41 archives were run separately.
Each matched the paired installation's PNG byte for byte in both the idle
and scripted runs. The 104 inputs cover 63 installations, including
variants such as `appman_beta4` and `appman_beta8`.

Both a 200-frame idle pass and the schedules below gave the counts above.
The release build of `jra_headless` used the default 20,000,000-instruction
budget for boot and a fresh budget per frame.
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
  path/to/apple/zwjs_240320 --frames 630 --instruction-limit 20000000 \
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
  path/to/apple/race_240320 --frames 1330 --instruction-limit 20000000 \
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
| `cs_240320` | `018db55455f4` | <img src="images/cs_menu.png" width="120" alt="CS main menu"> | 240 | `40:lsk` | CS — [music prompt](images/cs_240320.png) to the menu. Adding `220:ok` in a 400-frame run opens [a level](images/cs_level.png) with the player, an enemy and a health bar. |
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

## Timed captures

The following schedules reached a recognizable screen after startup.
For each of the 16 rows with input, a second run without the key produced
a different image at the same frame. Network-dependent applications can show
retry or update messages because the emulator stays offline.

| Application | Archive | Screenshot | Frames | Input | Screen at capture |
| --- | --- | --- | ---: | --- | --- |
| `appman` | 3048c68c3f02 | <img src="images/appman.png" width="120" alt="Download Center with a refresh prompt"> | 200 | Idle | Download Center with a refresh prompt. |
| `appman_beta4` | 006a332ca670 | <img src="images/appman_beta4.png" width="120" alt="Game Center and Favorites with an update error"> | 200 | Idle | Game Center and Favorites with an update error. |
| `appman_beta8` | — | <img src="images/appman_beta8.png" width="120" alt="Game Center and Favorites with an update error"> | 200 | Idle | Game Center and Favorites with an update error. |
| `cmread_240320` | — | <img src="images/cmread_240320.png" width="120" alt="Mobile reading splash screen"> | 200 | Idle | Mobile reading splash screen. |
| `god_2400320` | — | <img src="images/god_2400320.png" width="120" alt="Story mode selected on the title screen"> | 320 | `120:lsk` | Story mode selected on the title screen. |
| `hybird_240320` | — | <img src="images/hybird_240320.png" width="120" alt="Start button on the bird-themed title screen"> | 320 | `120:lsk` | Start button on the bird-themed title screen. |
| `hyxhsxy_240320` | e13406b098c3 | <img src="images/hyxhsxy_240320.png" width="120" alt="Start button on the 幻世西游 title screen"> | 500 | `260:lsk` | Start button on the 幻世西游 title screen. |
| `hyxssjx_240320` | 8284a9139305 | <img src="images/hyxssjx_240320.png" width="120" alt="Start button on the 新蜀山剑侠 title screen"> | 500 | `260:lsk` | Start button on the 新蜀山剑侠 title screen. |
| `kxct_240320` | 58e4984588cb | <img src="images/kxct_240320.png" width="120" alt="开心餐厅 title and Start button"> | 320 | `120:lsk` | 开心餐厅 title and Start button. |
| `kxmc_240320` | 88076bf3d10b | <img src="images/kxmc_240320.png" width="120" alt="开心牧场 menu with Start highlighted"> | 320 | `120:lsk` | 开心牧场 menu with Start highlighted. |
| `msbflzc2_240320` | 0e049ca8cb4b | <img src="images/msbflzc2_240320.png" width="120" alt="Title screen with Start between two red markers"> | 320 | `120:lsk` | Title screen with Start between two red markers. |
| `msfind` | 10b201cacd11 | <img src="images/msfind.png" width="120" alt="Spot-the-difference title with Start selected"> | 320 | `120:lsk` | Spot-the-difference title with Start selected. |
| `msfkkdc_240320` | — | <img src="images/msfkkdc_240320.png" width="120" alt="Kart racing splash screen"> | 320 | `120:lsk` | Kart racing splash screen. |
| `mshlddz_240320` | — | <img src="images/mshlddz_240320.png" width="120" alt="Card game title with Start selected"> | 320 | `120:lsk` | Card game title with Start selected. |
| `msjwt_240320` | da23f696834f | <img src="images/msjwt_240320.png" width="120" alt="Dance game title with Trial selected"> | 320 | `120:lsk` | Dance game title with Trial selected. |
| `msld_240400` | cbb61ed43de5 | <img src="images/msld_240400.png" width="120" alt="Raiden title and five-item menu"> | 320 | `120:lsk` | Raiden title and five-item menu. |
| `msminer` | f991a9ca72a2 | <img src="images/msminer.png" width="120" alt="开心矿场 main menu"> | 200 | Idle | 开心矿场 main menu. |
| `mssgws` | aee6d62ccc78 | <img src="images/mssgws.png" width="120" alt="Three Kingdoms title with a prompt to press 5"> | 320 | `120:lsk` | Three Kingdoms title with a prompt to press 5. |
| `msslug` | a2a6c1449611 | <img src="images/msslug.png" width="120" alt="Metal Slug Mobile Impact main menu"> | 500 | `260:lsk` | Metal Slug Mobile Impact main menu. |
| `mstccw_240320` | d4d005fc0f10 | <img src="images/mstccw_240320.png" width="120" alt="突出重围 title and Start selection"> | 200 | Idle | 突出重围 title and Start selection. |
| `mstom` | 2c933682c0e1 | <img src="images/mstom.png" width="120" alt="Food Fight title and trial prompt"> | 320 | `120:lsk` | Food Fight title and trial prompt. |
| `msturn176` | 56d1c11ae934 | <img src="images/msturn176.png" width="120" alt="Four-item menu above a black strip"> | 320 | `120:lsk` | Four-item menu above a black strip. |
| `mswc_240320` | — | <img src="images/mswc_240320.png" width="120" alt="Menu with a photo strip and Help, Sound and Exit options"> | 200 | Idle | Menu with a photo strip and Help, Sound and Exit options. |
| `msxjkp_240320` | 6c417d621711 | <img src="images/msxjkp_240320.png" width="120" alt="Six-item game menu"> | 200 | Idle | Six-item game menu. |
| `mszlcs_240320` | 27fd2341c29f | <img src="images/mszlcs_240320.png" width="120" alt="S. Dragon Legend title and Start selection"> | 200 | Idle | S. Dragon Legend title and Start selection. |
| `mszycq_240320` | c2bdcf3bf158 | <img src="images/mszycq_240320.png" width="120" alt="Martial arts title and menu"> | 200 | Idle | Martial arts title and menu. |
| `SxImage` | — | <img src="images/SxImage.png" width="120" alt="Photo viewer with a network error and Retry option"> | 200 | Idle | Photo viewer with a network error and Retry option. |
| `umbook` | — | <img src="images/umbook.png" width="120" alt="Book tabs and a network error"> | 200 | Idle | Book tabs and a network error. |
| `ummusic` | — | <img src="images/ummusic.png" width="120" alt="Network error with Retry and Back"> | 200 | Idle | Network error with Retry and Back. |
| `umpay` | — | <img src="images/umpay.png" width="120" alt="Account dashboard with a connection timeout"> | 200 | Idle | Account dashboard with a connection timeout. |
| `umvchat` | — | <img src="images/umvchat.png" width="120" alt="Application icons with a network error"> | 200 | Idle | Application icons with a network error. |
| `umweath_240320` | — | <img src="images/umweath_240320.png" width="120" alt="Beijing weather panel with placeholder temperatures"> | 200 | Idle | Beijing weather panel with placeholder temperatures. |
| `videodl` | — | <img src="images/videodl.png" width="120" alt="Connection error with Retry and Back"> | 200 | Idle | Connection error with Retry and Back. |
| `videoplayer` | — | <img src="images/videoplayer.png" width="120" alt="Resource loading error with Update and Back"> | 200 | Idle | Resource loading error with Update and Back. |
| `xqol_240320` | — | <img src="images/xqol_240320.png" width="120" alt="Network timeout and a retry dialog"> | 200 | Idle | Network timeout and a retry dialog. |

## Startup prompts

These captures show an unanswered purchase prompt. Payment and access beyond the prompt remain untested.

| Application | Archive | Screenshot | Frames | Input | Verified result |
| --- | --- | --- | ---: | --- | --- |
| `brewjtbw_240` | `252381c632c6` | <img src="images/brewjtbw_240.png" width="120" alt="Character purchase prompt"> | 200 | Idle | A 4-yuan prompt offers access to all characters. |
| `gamelqxh_240` | `775b3d2b3ab3` | <img src="images/gamelqxh_240.png" width="120" alt="Purchase confirmation"> | 200 | Idle | A 4-yuan purchase prompt offers permanent access. |
| `gamesg_240` | `352b0f356628` | <img src="images/gamesg_240.png" width="120" alt="三国之一统天下 purchase prompt"> | 200 | Idle | 三国之一统天下 — the prompt lists a 4-yuan charge and two soft keys. |

## Applet launch

| Application | Archive | Screenshot | Frames | Input | Verified result |
| --- | --- | --- | ---: | --- | --- |
| `umbookdown` | — | <img src="images/umbookdown.png" width="120" alt="Reader settings with theme selection highlighted"> | 200 | `100:rsk` `130:left` `160:left` | The launcher starts `umbook`. The right soft key dismisses the offline prompt and two Left presses select Settings. |

The launcher requests application ID `0x030000ed` through `IShell_StartApplet`.
With the reader registered, 200 idle frames produce four updates and the
[same screen](images/umbook.png) as launching the reader directly. The
scripted run produces nine updates. The launcher alone draws no screen.

```bash
cargo run --release -p jraemu-tools --bin jra_headless -- \
  path/to/apple/umbookdown --applet path/to/apple/umbook --frames 200 \
  --press 100:rsk --press 130:left --press 160:left -S umbookdown.png
```

## Reproducing the results

Supply your own application directories or archives. Run the [batch script](../scripts/batch-screenshots.ps1)
from the repository root in PowerShell. Use a separate output directory
for the 200-frame idle comparison. Both runs register the reader when
`umbookdown` and `umbook` are sibling installations under the selected directory.

```powershell
./scripts/batch-screenshots.ps1 -GameDirectory ./apple -OutputDirectory ./out/scripted -ReportPath ./out/scripted.json
./scripts/batch-screenshots.ps1 -GameDirectory ./apple -NoRecipes -Frames 200 -OutputDirectory ./out/idle -ReportPath ./out/idle.json
```

The script writes archive captures under `packages/` and installed captures
directly in the output directory. Both commands return exit code 1 when a
capture fails, including a completed run with zero display updates. The JSON
report still includes every input.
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
