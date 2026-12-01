# 标准 Godot 的桌面输入

标准版 Godot 4.7.2 在独立游戏里打开博物馆原有的 I02、L05、I07 页面。游戏脚本通过 `stage.page_root().find(id)` 订阅事件。Windows 驱动将鼠标、滚轮和按键消息投递到私有桌面的游戏窗口，GDScript 在 Rust 舞台更新后读取结果。[窗口驱动](../../../tests/consumer/desktop_input.py) · [游戏探针](../../../tests/consumer/desktop_input_probe.gd)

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

Linux 的独立 X11 图形会话使用 Fcitx 5.1.19 拼音。XTEST 向当前窗口发送 n、i，两种框都从 DisplayServer 和 Rust 读到 `ni`。Escape 清除预编辑并保留选区。重新拼写并按空格后，单行由 `A旧` 变为 `A你`，多行由 `A中\né\nB` 变为 `A你\nB`。这两次选词的光标都落在字节 4，焦点仍在原输入框，各增加一次 `value_changed`，均未触发 `submitted`。完整复跑的依赖、Xvfb 会话和命令见工作流。[系统拼音读数](system-ime.json) · [实际运行](https://github.com/15wtyuan/Yio/actions/runs/46609222969) · [Linux 复跑命令](../../../.github/workflows/desktop-ime.yml)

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

悬停对照按节点核对手势、目标和次数。从分页轨移入短列时，Rust 舞台先通知短列，再通知父容器。Chromium 先通知父容器，再通知短列。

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

#48 可以复用同一游戏探针的 `load`、`seed`、`snapshot` 和 `touch` 操作。触摸取消投递带相同索引且 `canceled=true` 的 `InputEventScreenTouch`。实机系统输入法步骤应由设备键盘实际拼写、选词或取消，同时记录系统预编辑、控件 composition、value、selection、focus 和对应游戏信号次数。[M2 输入记录](../input/README.md)
