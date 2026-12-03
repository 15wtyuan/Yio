# 标准 Godot 视觉标本

从 [M2 标本清单](../../../tools/catalog/specimens.tsv) 取 S、P、T、A 四组。每个同名 JSON 包含 legacy 场景、测试提交、包 SHA-256、动作、预期和两端实际读数。`steps[i].checks[j]` 对应 `godot.observed[i][j]` 和 `chromium.observed[i][j]`。两端都点击原目录的入口，完成用例后点击「返回目录」。每一步的截图在输出目录的 `godot` 和 `chromium` 子目录，文件名为 `ID-步骤序号.png`，从 0 开始。

测试在同一个临时游戏里运行 `yio init`、`check`、`build` 和 `preview --serve`。Godot 从活动构建加载二进制包，Chromium 打开该工作区生成的 HTML 预览。两端分别执行 [M2 回放动作](../../../tests/consumer/museum.py)，使用同一组[几何、像素、文字与焦点断言](../../../tests/consumer/museum_cases.py)。P04 沿用独立九宫格验收的六组状态，S02 附加直接子级、嵌套与行内样式的三态取色。T02 对 24 px 行高逐行检查着墨，包括两个 br 之间的空行。

## 实测

Windows 测试提交 `86afa64` 包含 main 的 `97b19fc`。标准 Godot 4.7.2 与 Chromium 158.0.8127.89 在 960 × 640 视口各重放 204 步、691 项检查。29 项均完成目录往返并通过两端的预期。Godot 另核对了每次离开目录或标本时旧页面的释放。各项 museum.pkg.bin 的 SHA-256 均为 `d43b2e46eb40ab892994b054df5773e73c00ff75e659be28c1c8c14377aef045`。

| 组别 | 双端通过的逐项记录 |
| --- | --- |
| 结构与样式 | [S01](S01.json) · [S02](S02.json) · [S03](S03.json) · [S04](S04.json) · [S05](S05.json) |
| 图像与绘制 | [P01](P01.json) · [P02](P02.json) · [P03](P03.json) · [P04](P04.json) · [P05](P05.json) · [P06](P06.json) · [P07](P07.json) · [P08](P08.json) · [P09](P09.json) · [P10](P10.json) |
| 文字 | [T01](T01.json) · [T02](T02.json) · [T03](T03.json) · [T04](T04.json) · [T05](T05.json) |
| 动画 | [A01](A01.json) · [A02](A02.json) · [A03](A03.json) · [A04](A04.json) · [A05](A05.json) · [A06](A06.json) · [A07](A07.json) · [A08](A08.json) · [A09](A09.json) |

| 标本与步骤 | Godot | Chromium |
| --- | --- | --- |
| P04，加宽、加高并填心 | [320 × 152，中心 597f63](godot/P04-6.png) | [320 × 152，中心 597f63](chromium/P04-6.png) |
| S05，在珊瑚色规则上覆盖 A 的局部变量 | [A 为 b6a6c9，B 为 ef896b](godot/S05-4.png) | [A 为 b6a6c9，B 为 ef896b](chromium/S05-4.png) |
| T02，硬换行 | [第一、三行着墨，第二行空白](godot/T02-0.png) | [第一、三行着墨，第二行空白](chromium/T02-0.png) |
| A04，变灰过渡的 1000 ms 采样 | [底板 aa4f4f，插画 5c8e6e，文字 dfbb6f](godot/A04-1.png) | [底板 a94f4f，插画 5c8e6e，文字 debb6f](chromium/A04-1.png) |

P04 的按钮偏移和尺寸取自 M2 六态记录。新回放还在四个固定角外侧取样，核对放大后的四条拉伸边。T01 两端都将「山川」测为 48 px、一行。T03 从三行变为一行后再次点击，仍能分别读回地图和物资链接的 href。A09 暂停并跳到 1.5 秒后，两端均在距轨道起点 90 px 处读到运动块。[M2 九宫格记录](../m2-museum/P04.json) · [T01 度量](T01.json) · [T03 着墨与命中](T03.json) · [A09 播放](A09.json)

## 重放

在仓库根目录使用 PowerShell 7，准备 Python、Pillow、Playwright 和 Chromium；Windows 需要 pywin32。Windows 通过共享启动器在私有桌面运行 Godot，Linux 在 Xvfb 或已有图形会话里运行。

```powershell
$kit = ./tools/package-dev.ps1 -Profile debug
$engine = ./tools/install-godot.ps1
python tests/consumer/visual_museum.py $kit $engine target/visual-museum
```

本机已有 Chrome 时可追加 `--browser 'C:/Program Files/Google/Chrome/Application/chrome.exe'`。追加 `--only S02,P04,T02,A04` 可单独核对选择器、九宫格、换行和整组滤镜。出现偏差时运行器保留读数、继续后续 ID，最终返回 1。

追加 `--only S02,P04,T02,T03 --godot-resolution 1200 800` 可按 1.25 倍窗口重跑。两端分别记录实际视口。Godot 用舞台变换换算点击位置、取色点与文字裁剪区域。字形在设计分辨率下对照，细下划线的颜色取自原图。在 1234 × 823 窗口把舞台左上角偏移 (34, 23) 后，旧探针点不开 P04。修复后四项均可往返，T02 的硬换行仍为「着墨、空白、着墨」，T03 的默认链接在原图读到连续 71 个蓝色像素。

## 在游戏里操作

验收直接启动 `res://visual.tscn`。要保留一份可在标准 Godot 编辑器中运行的游戏，从仓库根目录使用上面的 `$kit` 执行以下命令，然后在生成的游戏中打开该场景。从目录点击标本编号，完成操作后点「返回目录」。

```powershell
$game = Join-Path ([IO.Directory]::CreateTempSubdirectory('yio-visual-').FullName) 'game'
Copy-Item -LiteralPath examples/native-p04 -Destination $game -Recurse
Copy-Item -Path examples/native-museum/visual*.gd,examples/native-museum/visual.tscn -Destination $game
Copy-Item -LiteralPath examples/museum/ui -Destination (Join-Path $game 'ui') -Recurse
& (Join-Path $kit 'yio') --root $game init
& (Join-Path $kit 'yio') --root $game build
$game
```

目录处理打开、返回、复位和通用样式切换。每次成功打开页面，游戏保存一个新的 `VisualPages.new(stage, page)` 实例，为该页连接实际节点、样式表、链接和动画回调。另用 #47 的安装器和共享目录提交 `9259b51` 建立临时游戏，保留两边各自的脚本，在 `res://museum.tscn` 中重放 S05、P04、T03、A09。四项均通过全部动作和目录往返，包散列与上表一致。[游戏入口](../../../examples/native-museum/visual.gd) · [逐页 GDScript](../../../examples/native-museum/visual_pages.gd) · [共享目录绑定](https://github.com/15wtyuan/Yio/blob/9259b51d54abc7b3381d13adca2989abf3d94600/examples/native-museum/museum.gd) · [标准 SDK 映射](../m3-gdscript-api/mapping.tsv)

## A03 循环次数的最小复现

从目录打开 A03，只点一次「播放事件」，等待 1100 ms。事件方块的动画时长 800 ms，旁边的循环标记每轮 420 ms，播放两轮。初次接线直接显示 `animation_iteration` 的第二个参数，Godot 读到「重复 0」，Chromium 读到「重复 1」。这个参数是最后一轮的零基序号。游戏改为在每次播放时清零，并在收到循环事件时加一，与 M2 的计数行为一致。

用同一次点击重跑，两端均读到「重复 1」、「开始 / 25% / half / 结束」，事件方块位于轨道内 (160, 3)。连续播放时先停止旧句柄。回放又在 100 ms 后点击第二次，等待 1100 ms，两端读到同样的一轮事件和最终位置。[M2 游戏行为](../../../examples/museum/MuseumAnimation.cs) · [完整 A03 读数](A03.json)

## Chromium 动画采样修正

A02 的三步复现是读取初值、点击前进立即取样、再等 1400 ms 读取色条宽度。并发重放时，新过渡有时在浏览器赋予开始时间之前就被暂停，15 次中有 4 次停在 64 px。回放现在先等待动画的 `ready`，再计时或暂停。在相同条件下重跑 15 次，中途宽度都在 105.328125–107 px，符合 M2 的 95–130 px 范围。[A02 动作与两端读数](A02.json)

A06 的最小复现是点击 tween-return，720 ms 时读取一次，随后再等 600 ms 读取第二次。初次重放把截图和逐个查询节点的耗时也计入了动画，第二次宽度为 57.171875 px，低于 M2 的 66–108 px。重放器现在在采样期间暂停 Chromium 动画时间线，进入下一步时恢复。本次 Windows 重跑第二次读到 90.484375 px。[A06 动作与两端读数](A06.json)

在真实 Chromium 中让一个读数超时，复用同一页面。旧探针退出后播放速率为 0，修复后为 1，页面动画继续前进，动画和触控两个 CDP 会话均已释放。运行 `python tests/consumer/test_visual_probes.py` 可复验异常清理，还可核对 71、72、73 像素高的三行裁剪与 96 像素高的额外行判定。[回归测试](../../../tests/consumer/test_visual_probes.py)

## P08、T02、T04 的 Chromium 最小复现

在 Linux CI 的 Chromium 158.0.8127.88 中，把页面缩到一个负扩张阴影、一行溢出名称和一对原色／渐变字，保留打包字体、字号、色值、采样坐标与字形对照的位置。切换光栅化后端和字体选项分别重跑，得到下列读数。[最小样例](../../../tests/consumer/visual_raster_diagnosis.py) · [Linux 诊断日志](https://github.com/15wtyuan/Yio/actions/runs/47105313470/job/144249452181)

| 标本 | CI 默认采样 | 标本回放采样 |
| --- | --- | --- |
| P08，负扩张阴影 (96, 32) | CPU 阴影为 `#111111` | 固定 SwiftShader 光栅化后为 `#141414`，M2 区间为 `#121212` 至 `#171717` |
| T02，长中文名末尾与独立「…」 | 独立字形有一处三像素宽的点，名称末尾三个点各宽两像素 | 关闭 LCD 子像素着色和字形子像素定位后，原字形匹配通过 |
| T04，渐变字形 | (70, 13) 读到 (70, 78, 211)，与蓝色 (48, 56, 208) 的最大通道差为 22 | 使用相同字体采样选项后，原有的每通道 20、红蓝分界和字外背景断言全部通过 |

无头 Chromium 的回放固定使用这组绘制选项。可用 `python tests/consumer/visual_raster_diagnosis.py <Chrome可执行文件>` 重现三项最小样例，再用上面的回放命令追加 `--only P08,T02,T04` 核对完整页面。Linux CI 的 `visual-museum-linux` 附件保存逐 ID JSON，失败时同时保留两端每步截图及 Godot 日志。
