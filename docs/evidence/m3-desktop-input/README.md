# 标准 Godot 的桌面输入

标准版 Godot 4.7.2 在独立游戏里打开博物馆原有的 I02、L05、I07 页面。游戏脚本通过 `stage.page_root().find(id)` 订阅事件。Windows 驱动将鼠标、滚轮和按键消息投递到私有桌面的游戏窗口，GDScript 在 Rust 舞台更新后读取结果。触摸取消由游戏注入 Godot 触点事件。另有一个只覆盖局部屏幕的 HUD，用于检查窗口里哪些输入到达游戏世界。[窗口驱动](../../../tests/consumer/desktop_input.py) · [游戏探针](../../../tests/consumer/desktop_input_probe.gd)

## 复跑

Windows 需要 Python 3.11+、pywin32、Playwright 和 Chromium。剪贴板步骤会将样例选区复制到系统剪贴板。把 `$chrome` 设为浏览器可执行文件。从仓库根目录执行：

```powershell
$kit = ./tools/package-dev.ps1 -Profile debug
$godot = ./tools/install-godot.ps1
python tests/consumer/desktop_input.py $kit $godot target/desktop-input
python tests/consumer/desktop_input_reference.py $kit target/desktop-input/desktop-input.json --browser $chrome
```

第一条 Python 命令输出逐步的值、选区、焦点、舞台事件和窗口输入法状态。加 `--require-system-ime` 会把未观察到系统预编辑或候选提交判为失败。第二条命令在同一版博物馆的浏览器预览重放操作，与标准宿主记录逐项比较。独立验证 Rust 的命中、焦点、编辑、滚动与吸附可运行 `cargo test --locked -p yio-runtime`。

Windows 完整回放通过。Chromium 158.0.8127.89 的 19 个对照点与游戏读数一致。两份记录都按操作命名，`events` 是这一步新增的回调，Windows 的 `eventCounts` 是本页到这一步的累计次数。L05 的悬停记录包含订阅节点、手势和事件目标是否就是该节点。[Windows 记录](windows.json) · [Chromium 记录](chromium.json)

## I02

选区按 UTF-8 字节记录，起点是锚点，终点是光标。单行选择 `A中` 的「中」得到 [1,4]。多行选择 `A中\néB` 的「中、换行、é」得到 [1,7]。剪贴板在 Windows 接口处将 CRLF 还原为控件使用的 LF。

| 在当前选区执行的操作 | 单行框 | 多行框 | 游戏信号 |
| --- | --- | --- | --- |
| Ctrl+C，再 Ctrl+X | `A`，[1,1] | `AB`，[1,1] | 复制时值不变，剪切各改变一次 |
| Ctrl+V | `A中`，[4,4] | `A中\néB`，[7,7] | 各改变一次 |
| 重新选区，由宿主送入预编辑 `ni`，按 Escape | `A中`，[1,4] | `A中\néB`，[1,7] | 焦点保留，值变化和提交均为零次 |
| 重新预编辑，由窗口收到 `WM_CHAR 你` | `A你`，[4,4] | `A你B`，[4,4] | 各改变一次，提交零次 |
| 恢复初始选区，普通 Enter | 单行产生一次 `submitted` | `A\nB`，[2,2] | 多行改变一次，提交零次 |

Windows 注入回放通过与 `NOTIFICATION_OS_IME_UPDATE` 共用的入口设置预编辑。候选确认键和普通 Enter 分开投递。系统拼音回放只发送 N、I，再检查 `DisplayServer.ime_get_text()` 与控件中的预编辑，二者都非空才继续检查 Escape 和空格选词。私有桌面实测收到 ASCII，系统候选仍待 Windows 桌面验证。Chromium 的 `Input.imeSetComposition` 和 `Input.insertText` 同样属于注入操作。

Linux X11 的日常验收使用 Fcitx 5.1.19 的候选浮窗。在独立 Xvfb 会话中，XTEST 在单行框拼写 `ni`，在多行框拼写 `hao`。每次读到可见的 Fcitx 候选窗时，游戏的值、选区与回调保持原样。Escape 收起浮窗并保留选区。重新拼写并按一次空格后，单行由 `A旧` 变为 `A你`，多行由 `A中\né\nB` 变为 `A好\nB`。两次选词的光标都落在字节 4，焦点仍在原输入框，各增加一次 `value_changed`，均未触发 `submitted`。八个独立浮窗会话都通过了这些断言。[浮窗运行](https://github.com/15wtyuan/Yio/actions/runs/46935382977) · [Linux 复跑命令](../../../.github/workflows/desktop-ime.yml)

**X11 内联预编辑的已知限制。** Godot 4.7.2 的 X11 后端会在预编辑进行中丢弃按键。若 Fcitx 先交付候选文字、稍后才通知预编辑结束，候选文字就可能在到达游戏窗口前丢失。一次正常运行中，Fcitx 在两个输入框各提交一次「你」，Godot 窗口只收到第一个。第二个输入框在五秒后仍保留原值与原选区。给两条真实 XIM 消息间留出 80 毫秒后，同一问题在三个独立会话均出现，Godot 自带的 LineEdit 也丢了六次选词。[失败读数](x11-inline-loss.json) · [Godot 按键处理](https://github.com/godotengine/godot/blob/4.7.2-stable/platform/linuxbsd/x11/display_server_x11.cpp#L3935-L3950) · [原生控件对照](https://github.com/15wtyuan/Yio/actions/runs/46935080613)

遇到此问题时，在 Fcitx 设置中关闭「在应用程序中显示预编辑文本」。默认快捷键 `Ctrl+Alt+P` 可为当前输入上下文切换此设置。CI 只在自身的临时配置目录设置 `[Behavior] PreeditEnabledByDefault=False`。要诊断内联预编辑，手动运行 **Desktop system IME** 并将 `x11_preedit` 设为 `inline`。该模式保留对游戏内 `ni`、取消、候选值、光标以及事件次数的断言，丢字会使作业失败。[Fcitx 快捷键与设置](https://github.com/fcitx/fcitx5/blob/5.1.19/src/lib/fcitx/globalconfig.cpp#L159-L193) · [内联通过时的原始读数](system-ime.json)

输入框取得焦点时激活系统输入法，移动光标时更新候选位置。X11 还需在位置改变时恢复 XIM 子窗口的原生焦点。只更新位置的回放里，单行框在预编辑出现前就将选区替换成了 ASCII `n`。Godot 的 X11 后端分别执行焦点和位置操作，内置 LineEdit 在放置候选时也会恢复焦点。[失败运行](https://github.com/15wtyuan/Yio/actions/runs/46830266021/job/143285293884) · [Godot X11 实现](https://github.com/godotengine/godot/blob/4.7.2-stable/platform/linuxbsd/x11/display_server_x11.cpp#L3268-L3327) · [Godot LineEdit](https://github.com/godotengine/godot/blob/4.7.2-stable/scene/gui/line_edit.cpp#L124-L134)

## 指针、滚动和模态

| 操作 | 标准 Godot 的游戏读数 |
| --- | --- |
| L05 鼠标从分页轨移入短列，再移到长列，然后移回分页轨 | 两列的父容器 `sample` 先收到一次 `enter`，列间移动时零次，最后收到一次 `leave`。短列和长列各自进入、离开一次 |
| L05 长列中发送水平、垂直滚轮 | 水平停在 (0,0)，垂直停在 (0,96) |
| 短列水平拖动，再从 (160,86) 斜拖到 (118,8) | 水平拖动后仍为 (0,0)，斜拖后为 (0,78) |
| 在 180 px 宽的分页轨上向左滑并释放 | 初始、吸附后的 `page_changed` 为 [0,1]，最后偏移 (180,0) |
| I07 的发起按钮收到触点 5 按下、取消 | 收到释放，零次点击 |
| 缩放 1.15，letterbox 设置不对称安全区 | 按钮中心 (99.5,218) 的客户区点击点由 (100,218) 移到 (172,243)。按窗口尺寸与边距独立计算得同一点 |
| 点击按钮内文字，模态期间点背景，再按 Escape | 点击依次冒泡到按钮和页面根，按钮激活一次，背景激活零次，焦点归还发起按钮 |

进入短列时，父容器和子控件都把自己的名称写入同一提示文字 `#snap-offset`。标准 Godot 与 Chromium 都先收到 `sample.enter`，再收到 `short.enter`，最终显示 `short`。移入长列时依次收到 `short.leave` 和 `long.enter`，最终显示 `long`。移回分页轨时依次收到 `long.leave` 和 `sample.leave`。对照脚本直接比较两端记录的序列。[Chromium 对照](../../../tests/consumer/desktop_input_reference.py)

## HUD 与 Godot 输入分派

在同一私有桌面运行 `desktop_input.py` 时，加 `--only HUD` 可单独复跑。游戏用 `Viewport.push_input` 投递事件，用另一个 Godot Control 记录焦点，用 `_unhandled_input` 记录到达游戏世界的事件。离窗和应用失焦由探针发送 Godot 通知。[HUD 样例](../../../tests/consumer/desktop_hud.html) · [路由探针](../../../tests/consumer/desktop_routing.gd) · [Windows 原始读数](windows.json)

| 操作 | 游戏实测 |
| --- | --- |
| 空白处依次投递左键、右键和滚轮 | 游戏收到三对按下和释放，原 Godot 控件保有焦点 |
| 按住按钮左键，按下并释放右键，再释放左键 | 依次收到左按、右按、右放、右点、左放、左点。另一次从按钮拖到空白后释放，游戏世界收到零次按钮事件 |
| 指针离窗，光标静止数帧。重新进入，按住中键后令应用失焦 | 首次仅一次 `leave`。中键产生按下和释放，离开后零次点击 |
| 保持触点 5 时投递鼠标右键，再取消触点 | 按钮只收到触点的按下、释放，游戏世界收到零次鼠标按钮事件 |
| 只读框按 Ctrl+C、左箭头、Escape，再用方向键操作滑块、单选、页签和下拉框 | 复制得到 `copy`，Escape 后焦点离开只读框。控件导航的按下、释放均未漏给游戏 |
| 输入框中投递 Shift、Ctrl、F2 和 7 | 游戏只收到 F2（283）和 7（55）各一对按下、释放 |
| 对 `AB` 的选区注入 `ni`，投递带 Unicode 的物理 N，再投递候选「你」和 Alt+é | 物理 N 后值仍为 `AB`，预编辑仍为 `ni`。提交并输入 Alt 字符后值为 `A你é`，预编辑为空 |
| 同一帧投递两个 0.2 步滚轮 | 纵向共滚 40 个设计像素 |
| 将窗口移到非零屏幕位置，在两倍缩放的子控件上换算模拟安全区 | 80 × 40 屏幕像素对应局部矩形 (20,20,40,20) |
| 舞台入树前加载文档、聚焦输入框后移出场景树，再关闭文档 | 加载成功，最终 `focus_mode` 为 `FOCUS_NONE` |

## 游戏接线与 Android 复用

```gdscript
const UI := preload("res://addons/yio/nodes.gd")

func wire(stage: Control) -> void:
	var root = stage.page_root()
	var field = root.find("limited") as UI.TextField
	field.value_changed.connect(func(value): print(value, field.selection))
	field.submitted.connect(func(value): print("submit ", value))
	field.focus_changed.connect(func(active): print("focus ", active))
	root.pointer_event.connect(func(gesture, target, pos, contact, button):
		print(gesture, target, pos, contact, button))
```

`Element.rect` 和指针信号的位置使用设计坐标。`stage.design_to_local()` 与 `stage.local_to_design()` 在设计坐标和 Godot Control 的局部坐标之间换算。鼠标的 contact 为 −1，触摸保留 Godot 的触点索引。滚动容器可订阅 `scrolled(position, delta)`、`page_changed(index)`，并以 `page_index` 和 `scroll_position` 读取结算值。

#48 可以复用同一游戏探针的 `load`、`seed`、`snapshot` 和 `touch` 操作。触摸取消投递带相同索引且 `canceled=true` 的 `InputEventScreenTouch`。实机系统输入法步骤应由设备键盘实际拼写、选词或取消，同时记录系统预编辑、控件 composition、value、selection、focus 和对应游戏信号次数。Android 分屏安全区还需在有非零窗口原点的设备上实测。[M2 输入记录](../input/README.md)
