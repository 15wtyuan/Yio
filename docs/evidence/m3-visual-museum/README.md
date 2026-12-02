# 标准 Godot 视觉标本

从 [M2 标本清单](../../../tools/catalog/specimens.tsv) 取 S、P、T、A 四组。每个同名 JSON 包含 legacy 场景、测试提交、包 SHA-256、动作、预期和两端实际读数。`steps[i].checks[j]` 对应 `godot.observed[i][j]` 和 `chromium.observed[i][j]`。两端都点击原目录的入口，完成用例后点击「返回目录」。每一步的截图在输出目录的 `godot` 和 `chromium` 子目录，文件名为 `ID-步骤序号.png`，从 0 开始。

测试在同一个临时游戏里运行 `yio init`、`check`、`build` 和 `preview --serve`。Godot 从活动构建加载二进制包，Chromium 打开该工作区生成的 HTML 预览。两端分别执行 [M2 回放动作](../../../tests/consumer/museum.py)，使用同一组[几何、像素、文字与焦点断言](../../../tests/consumer/museum_cases.py)。P04 沿用独立九宫格验收的六组状态，S02 附加直接子级、嵌套与行内样式的三态取色。T02 对 24 px 行高逐行检查着墨，包括两个 br 之间的空行。

## 实测

测试提交 `7228b6f` 包含 main 的 `7e7555a`。29 项的 museum.pkg.bin SHA-256 均为 `d43b2e46eb40ab892994b054df5773e73c00ff75e659be28c1c8c14377aef045`。引擎为 Godot 4.7.2 标准版，浏览器为 Chromium 158.0.8127.89，视口为 960 × 640。

| 组别 | 双端通过 | 已往返，游戏行为待接线 |
| --- | --- | --- |
| S | S02、S03、S04 | S01、S05 |
| P | P01–P09 | P10 |
| T | T02、T04、T05 | T01、T03 |
| A | A01、A02、A04、A05、A08 | A03、A06、A07、A09 |

| 标本与步骤 | Godot | Chromium |
| --- | --- | --- |
| P04，加宽、加高并填心 | [320 × 152，中心 597f63](godot/P04-6.png) | [320 × 152，中心 597f63](chromium/P04-6.png) |
| T02，硬换行 | [第一、三行着墨，第二行空白](godot/T02-0.png) | [第一、三行着墨，第二行空白](chromium/T02-0.png) |
| A04，开始变灰后 1000 ms | [底板 aa4f4f，插画 5c8e6e，文字 dfbb6f](godot/A04-1.png) | [底板 ab4e4e，插画 5c8e6e，文字 dfbb6e](chromium/A04-1.png) |

## 重放

在仓库根目录使用 PowerShell 7，准备 Python、Pillow、Playwright 和 Chromium；Windows 需要 pywin32。Windows 通过共享启动器在私有桌面运行 Godot，Linux 在 Xvfb 或已有图形会话里运行。

```powershell
$kit = ./tools/package-dev.ps1 -Profile debug
$engine = ./tools/install-godot.ps1
python tests/consumer/visual_museum.py $kit $engine target/visual-museum
```

本机已有 Chrome 时可追加 `--browser 'C:/Program Files/Google/Chrome/Application/chrome.exe'`。追加 `--only S02,P04,T02,A04` 可单独核对选择器、九宫格、换行和整组滤镜。出现偏差时运行器保留读数、继续后续 ID，最终返回 1。

## 等待标准 SDK 接线的用例

| ID | 单页最短复现 | 待接入能力 |
| --- | --- | --- |
| S01 | 点击「读取节点树」，检查 tree-reading | 遍历实际子节点与父节点 |
| S05 | 添加第一条运行时规则，检查 rules-reading | 样式表注册、撤销与局部变量 |
| P10 | 点击 change-masks，采样 runtime 与 variable | 动态遮罩规则、局部变量 |
| T01 | 点击 measure-type，读取“山川”的宽度与行数 | 标准宿主字体测量 |
| T03 | 点击跨行地图链接，检查 link-reading | 链接点击信号与 href |
| A03 | 点击 play-events，读取事件顺序 | 关键帧、循环与回调 |
| A06 | 点击 tween-long，420 ms 后读取 manual 宽度 | 脚本宽度补间、接管与完成回调 |
| A07 | 点击 height-tween，300 ms 后读取 manual 高度 | 高度补间与完成回调 |
| A09 | 点击 handle-start，检查 handle-reading，再暂停并跳时 | 命名动画的播放句柄 |

以上九项保留完整动作和失败读数。待 #43 合入后，在实际标准插件上补齐游戏侧绑定并重跑。

## Chromium 动画采样修正

A06 的最小复现是点击 tween-return，720 ms 时读取一次，随后再等 600 ms 读取第二次。初次重放在两次读取之间保存截图并逐个查询节点，动画在采样期间继续播放，第二次宽度为 57.171875 px，低于 M2 的 66–108 px。重放器现在在采样期间暂停 Chromium 动画时间线，进入下一步时恢复。相同用例重跑读到 96.25 px，在合入 #63 的主线基线上重跑为 96.140625 px，原有 66–108 px 界限保持一致。
