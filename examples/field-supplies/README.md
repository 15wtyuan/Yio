# 标准 Godot 的补给站接线

山脊营和湿地营各挂载一份 `depot` 页面。两队的库存、领用数量和十四天的补给单保存在游戏脚本中。玩家可以编辑领用数量、领取物资、滚动并选中订单。「Change watch」在按钮回调里卸载本站面板，再用当前库存挂载下一班。[游戏脚本](camp.gd) · [页面模板](ui/expedition/depot.html)

## 运行回放

在仓库根目录用 PowerShell 7 执行。Windows 的 Python 环境需安装 `pywin32`。脚本把游戏复制到临时目录，通过发行包的 `yio init`、`check` 和 `build` 安装并构建，在标准 Godot 4.7.2 中向视口投递输入。

```powershell
$kit = ./tools/package-dev.ps1 -Profile debug
$godot = ./tools/install-godot.ps1
python tests/consumer/field_supplies.py $kit $godot
```

末段回放在仅有拉丁字母的页面挂载含「静漢」的清单，核对首次布局的缺字报告。系统需有覆盖这两个字的字体。追加 `--font-capture target/field-supplies` 会用 Pillow 逐像素比较首次显示和写回相同文本后的两张裁图。Windows 使用私有桌面，Linux 在命令前加 `xvfb-run -a` 即可使用虚拟显示器。

| 回放输入 | 可观察结果 |
| --- | --- |
| 两个营地各领取一次 | 山脊营 42 → 40，湿地营 30 → 27 |
| 写入数量 4，点入数值框，按 ↑，再领取 | 数值变化信号收到一次 5，山脊营余 35 |
| 在山脊营向下滚动四格 | 该营滚动 400 px，湿地营仍为 0。行槽位开始绑定后面的订单 |
| 点击索引 13 的可见行 | 显示 `Day 5 / Lamp oil`。该槽位仅有一个点击订阅 |
| 列表清零，再连续投递换班和旧面板的领取点击 | 已回收的槽位索引为 −1。换班后旧按钮释放一次，新面板仍显示 35 |
| 在新面板领取、重开页面，在第一次绑定行的回调中再次重开 | 山脊营余 30。旧列表仅收到第一条绑定，湿地营仍余 27 |
| 同帧依次点清空清单、第 0 行和行内按钮 | 槽位进入停用状态，旧点击均丢弃。恢复该行后，在按钮自身的 `clicked` 回调清空清单，也会取消尚待发送的 `activated` |
| 关闭页面，再重开并释放 Stage | 所持旧引用的 `is_live()` 为假 |

## 从现有 SDK 接线

```gdscript
const UI := preload("res://addons/yio/nodes.gd")

func wire(panel: UI.Element) -> void:
	var quantity := panel.find("quantity") as UI.NumberField
	var button := panel.find("issue") as UI.ActionButton
	quantity.value = 2
	button.clicked.connect(func(): print(quantity.value))
```

| SDK 用法 | GDScript 用法与约定 |
| --- | --- |
| `page.Get<T>(id)` | 从 `stage.page_root()` 或 `mount()` 返回的实例调用 `find(id) as UI.T`。查找后代，到嵌套实例和行的边界停止。缺失和类型不符都返回 `null` |
| `Button.Clicked` | `UI.ActionButton.clicked.connect(handler)`。子文字命中归属按钮。提前解绑用 `clicked.disconnect(handler)` |
| `TextElement.TextContent`、`Classes`、`Geometry.WorldRect` | `UI.Text.text`、`has_class()` / `set_class()`、`rect`。几何取自最近一次布局 |
| `NumberField.Value`、`ValueChanged.NewValue` | `UI.NumberField.value`、`value_changed(value: float)`。程序写入按范围和步长调整。用户编辑产生信号，未完成的数字可读为 `NAN` |
| `Container.Scrolled` | 在滚动容器上连接 `scrolled(position: Vector2, delta: Vector2)`，单位为设计像素 |
| `ListView.BindItem`、`ItemCount`、`ListItem.Index` | 先连接 `bind_item(row, index)`，再调用 `set_item_count(n)`。这个入口使用单一行模板。每次绑定都刷新行文字，点击时用 `row.index` 查游戏数据 |
| `Instantiate`、`AddChild`、`Dispose` | `parent.mount(template)` 从当前包实例化并挂载，失败返回 `null`。在返回的实例上调用 `unmount()` 释放整棵子树。成功返回 `true`，重复卸载返回 `false` |
| `IsDisposed`、释放订阅 | `is_live()`、`released`。同一实例中重复查找返回同一个包装对象。卸载、成功替换页面、`close_page()` 或 Stage 退出场景树时，旧引用失效并断开连接。失效后查找返回 `null`，写入无效 |

列表槽位归列表管理。行停用时仍可持有包装对象，`index` 返回 −1。重新绑定时对象可代表另一张订单，因此在声明点击回调时绑定行对象，每次点击再读索引。卸载列表所在的组件后，行及其子节点一起失效。[绑定与选中订单](camp.gd) · [释放与重入回归](../../tests/consumer/field_supplies_probe.gd)

增加一种节点或事件时，从 SDK 的实际节点类型和事件载荷出发，在宿主的 `node_type` 和事件转换处保留目标句柄，在插件注册表里映射为 GDScript 类型与信号。以两份同名实例重放输入，检查有效载荷和旧实例的释放。P04 的六步 M2 重放另覆盖了尺寸、填心、计数与复位，并逐状态与 Chromium 比对。[SDK 节点](../../bindings/dotnet/core/Public/Yio.Nodes.cs) · [原生事件转换](../../hosts/godot/src/runtime/events.rs) · [Godot 类型](../../hosts/godot/addon/nodes.gd) · [P04 复跑命令](../native-p04/README.md)
