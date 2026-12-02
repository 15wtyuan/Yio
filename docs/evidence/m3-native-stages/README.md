# 标准 Godot 的多舞台与世界空间 UI

在仓库根目录使用 PowerShell 7 运行。安装 Python 的 Pillow、Playwright 和 Windows 上的 pywin32。脚本在临时独立游戏里调用 `yio init`、`check` 和 `build`，由 GDScript 加载标本馆页面。Windows 的 Godot 运行在私有桌面，Chromium 以无头模式运行。Linux CI 在最后一条命令前加 `xvfb-run -a`，并传入本机 Chrome 路径。

```powershell
$kit = ./tools/package-dev.ps1 -Profile debug
$godot = ./tools/install-godot.ps1
$chrome = "$env:ProgramFiles/Google/Chrome/Application/chrome.exe"
python tests/consumer/native_stages.py $kit $godot target/native-stages --browser $chrome
```

### L04 显示与命中

测试在 960×540、560×780、640×640 三个视口下各执行三种适配，左、上、右、下安全边距为 24、18、12、10。脚本取按钮内部的设计点，将它转换为视口像素，向该像素投递鼠标事件，再从渲染图像的同一像素读取焦点背景色。九组均读到 `#d7e2cc`，每组都收到一次该按钮的点击。下表是 960×540 视口的实测，逐组结果还记录了根尺寸、安全区、CSS 视口单位和按下事件携带的设计坐标。[逐组数据](stages.json)

| 模式 | 采样及点击像素 | 按下事件的设计坐标 |
| --- | --- | --- |
| letterbox | (326, 36) | (280, 22.5) |
| fit-width | (280, 22) | (280, 22) |
| fit-height | (274, 19) | (324.74, 22.52) |

### H01 输入与重挂

在同一视口的 (252, 235)，顶层绘制时读到 `#4d0067`，提升底层后读到 `#4d7667`。输入依次命中顶层、另一视口的舞台、已开放输入的底层，以及提高绘制顺序的底层。顶层的空白区域挡住下方舞台。按下与松开之间交接所有权时，两层均未产生点击，下一次完整点击只到新所有者。禁用层调用节点的 `focus()` 也无法抢走焦点。

三轮从项目 PackedScene 实例化、解除绑定和重新挂载，均读到槽位中心像素 `#37976f → #828889 → #37976f`。关闭时，持有的旧按钮订阅、残留 SubViewport 及舞台的资源读数均归零。

回放还在同一像素切换视口的 `canvas_cull_mask`、祖先的可见层和子舞台的 `show_behind_parent`。画面为底层色时仅底层收到点击，为上层色时仅上层收到点击，全部层被剔除时两层都没有收到点击。对于两个同层号的独立 CanvasLayer，将下方舞台的 z_index 提到 32 后，画面和接收者均保持原样；交换两个画布的兄弟顺序后，两者同时切换。各状态的颜色和接收者见记录中的 `H01.drawOrder`。

原生场景的所有权回归使用 `python tests/consumer/native_render.py $kit $godot target/native-render --case shaders --browser $chrome`。旧场景的 `released` 回调和新场景的 `ready` 回调分别触发关页，两次绑定均返回 `null`。新场景返回时都没有父节点，三帧后用同一实例重试，槽位像素 (76, 48) 都是 `#37976f`，绑定数均为 1。

父 Control 启用 Y 排序，两个子舞台的 z 相同。先加入者在 y=4、后加入者在 y=0 时，像素 (252, 235) 显示先加入者的 `#4d7667`，点击也只到该舞台。交换 Y 后显示 `#4d0067` 并只命中后加入者。另有像素吸附产生同 Y、嵌套排序和父子舞台的测量。父页面适配后的绘制原点为 y=16 时，子舞台从 y=12 移到 y=20，在 (252, 265) 的采样与点击从父页切换为子页。11 组读数见记录中的 `H01.ySort`。

游戏暂停时，在相同位置点击两次。第一次命中仍可交互的叠层，提高底层父控件的 `z_index` 后，第二次命中底层。将叠层移回顶部并调用 `queue_free()`，底层按钮在同一帧取得焦点。普通关页回调可以重开，脱树后也能预加载。销毁舞台时，在 `released` 回调中调用 `load_page()` 返回 `false`，三帧后目标上的 Sprite3D 数量为 0。

### H02 世界投影

移动相机后，红色标记从 (474, 244) 移至 (387.6, 244)，再移动目标后到达 (549.6, 271)。带安全区的舞台平移、缩放后，标记仍对齐视口投影点。红色屏幕标记为 `#d06648`，随目标移动的三维面板中心为 `#eab356`。出屏及镜后的截图均无红色标记。目标销毁后两项绑定都释放。

回放对照 M2 的 Godot 几何与绑定数，同时在浏览器中操作 H01 的场景占位图片与 H02 的投影示意，核对各自的状态。输出目录包含逐状态 PNG、Godot 日志及 JSON。Windows 记录使用标准 Godot 4.7.2 和 Chromium 158。[GDScript 接线](../../../tests/consumer/native_stages_probe.gd) · [M2 对照数据](../m2-host)
