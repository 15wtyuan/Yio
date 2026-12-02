# 标准 Godot GDScript API

[映射表](mapping.tsv)随 M2 的 `tools/catalog/coverage.tsv` 生成。40 个类型、245 个成员和 30 种事件各占一行。`typed` 是可加载的包装类型，`wired` 是可访问的属性、方法或信号，`signal-adapted` 通过信号参数和接收对象提供 SDK 的事件载荷。`ListView.Children` 标记为 `sdk-rejected`，按 SDK 约定使用 `bind_item(row, index)` 访问行。两个文本类型沿用 #38 的 `UI.Text` 包装。

```powershell
python tools/catalog/godot_api.py --check
python tools/catalog/godot_api.py --query Container.GetChildAt
python tools/catalog/godot_api.py --query NodeStyle.SetVar
```

`--write` 从登记表重新生成映射。`calling_forms` 列描述 GDScript 的参数形式，包含 `Play`、`Query`、几何转换、TweenBuilder、滚动和换肤。安装回放用 Godot 的脚本反射检查每个可访问目标及所属类，并执行下面的行为断言。

`query("标签.类名")` 的标签按 M2 节点类型解释。`div` 匹配 Container，`input` 匹配 TextField，`progress` 匹配 ProgressBar。按类名查询和传入包装类型可选中由 HTML `role` 声明的控件。查询沿 M2 的容器层级遍历，在叶控件或嵌套查找作用域的根停止。`TextElement` 可查询文本子节点，ListView 的查询沿用基类 Container 的行为，可命中已经挂载的行。

## 运行独立游戏回放

```powershell
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) 'target/issue43-review-cargo'
$kit = ./tools/package-dev.ps1 -Profile debug -OutputDirectory target/issue43-review-kit
$godot = ./tools/install-godot.ps1
python tests/consumer/field_supplies.py $kit $godot
```

追加 `--font-capture target/field-supplies` 可比对清单组件首次显示和重新写入同一文本后的像素。需要 Pillow，Windows 还需要 pywin32。验收使用 `tests/consumer/godot_capture.py` 在私有桌面启动 Godot。Linux 图形验收用 Xvfb 并提供包含「静漢」的字体，CI 使用标本馆的文泉驿字体。

| 行为 | 标准 Godot 4.7.2 独立游戏读数 |
| --- | --- |
| 同号句柄跨舞台 | 拒绝查询、移除、插入、换序和交换，继续各自显示 `Day 1 / Rations` 与 `Day 1 / Water` |
| 组件与虚拟列表 | 挂载根可枚举直接子项，HTML 槽位投影出回退文本。移动库存记录后优先行绑定 `Lamp oil`，普通行绑定 `Rations` |
| 数值框、滑块、进度条 | 上限 10 时当前值同步收紧为 10。下限 7 时升到 7。步长改为 3 后，下次写入 11 得到 10 |
| 树选择 | 第一项切换到第二项，拒绝异树项，写入 null 清空，程序设置的选择信号次数为 0 |
| 输入与焦点 | 同帧和跨帧都取消目标点击。复用同一 contact 的下一次点击照常派发。焦点转移按目标到父容器顺序派发，销毁焦点目标中止剩余派发 |
| 声明式对话框 | 同帧和分帧各回放四步。取消打开、正常打开、取消关闭、正常关闭后，模态状态均依次为 `[false, true, true, false]`。取消时 `clicked` 与 `activated` 都为 0 次，正常开关时各为 1 次。正常打开立即拦住同批次后续的背景按钮点击 |
| 按下时禁用 | 在 `down` 中禁用打开按钮后，同帧和分帧的 `[disabled, has_modal, clicked, activated]` 均为 `[true, false, 0, 0]`。重新启用后下一次点击正常打开，两种信号各一次 |
| 字符串与类型查询 | `div.review-value` 只返回 `review-layout`，`.review-value` 还按文档顺序返回数值框、滑块和进度条。`progress.review-value` 返回用 `div role="progressbar"` 声明的进度条 |
| 查询边界 | `div.review-thumb` 和 `.review-fill` 各命中普通容器子项一次。从滑块或进度条自身发起查询均为空。字符串和类型查询都遵守同一遍历边界 |
| 帧回调 | 5 个游戏帧各执行一次，回调内同步布局和按键同步不再派发更新 |
| 滚动与换肤 | 即时定位至 48，平滑定位至 106。Color 与数值改变背景和透明度，像素长度与字符串改变尺寸，50% 长度解析为 140。清除后背景回到 `#334b3f` |
| 动画 | 同节点同名连播六次，旧句柄释放。最后一次依次执行 A、half、B、自然结束。五个补间的标签依次为 41 到 45 |
| 几何与模板 | 点和矩形往返得到 `[6, 7, 10, 12]`。卸载包后已有实例继续存活，模板停止实例化。点击时登记的布局后回调等待新布局，读到 116 px |
| 业务与映射 | 补给库存最终为 `[30, 27]`，订单仍可选中 `Day 5 / Lamp oil`。314 条可访问或适配映射通过安装后的反射检查 |

用独立 .NET SDK 的 `YioHost` 载入同一复审页的二进制包，`Node.Query` 也只查到 `layout-thumb` 和 `layout-fill`。直接在滑块和进度条上查询均为 0，`TextElement` 查到 1 个文本子节点，ListView 的查询包含索引 0 和 1 对应的两个绑定对象。

换肤和滚动的可运行脚本见 [check_styles 与 check_scroll](../../../tests/consumer/gdscript_api_probe.gd)。各入口工作在当前二进制页面所在的注册表，成功重开页面会释放旧包装和订阅。遇到 M2 未给出宿主契约的情况，见 [生命周期记录](decisions.md)。
