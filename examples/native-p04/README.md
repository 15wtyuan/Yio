# 用标准 Godot 运行 P04 九宫格

这个 GDScript 游戏通过默认插件打开标本馆的 P04。面板的尺寸、切片和填心状态都来自[标本馆源码](../museum/ui/museum/P04.html)。游戏响应点击的代码在 [p04.gd](p04.gd)。

## 手动运行

从仓库根目录在 PowerShell 7 执行以下命令。游戏建在系统临时目录，命令结束时输出其路径，之后可以用同一引擎重开。

```powershell
$kit = ./tools/package-dev.ps1 -Profile debug
$godot = ./tools/install-godot.ps1
$game = Join-Path ([IO.Directory]::CreateTempSubdirectory('yio-p04-').FullName) 'game'
Copy-Item -LiteralPath examples/native-p04 -Destination $game -Recurse
Copy-Item -LiteralPath examples/museum/ui -Destination (Join-Path $game 'ui') -Recurse
& (Join-Path $kit 'yio') init $game
& (Join-Path $kit 'yio') build $game
& $godot --path $game
$game
```

点击「切换宽度」，面板从 240 px 变为 320 px。点击「切换填心」，中心出现条纹，再点一次露出底色。面板中的「测试命中」每次增加一次计数。

## 一帧和一次点击

1. 场景中的 Stage 打开 `res://yio/museum/P04.json`，从活动构建目录读取 `ui/museum.pkg.bin`、字体和图集。GDExtension 将 P04 模板实例化到 Rust 舞台。[页面入口](../../hosts/godot/addon/stage.gd) · [原生舞台](../../hosts/godot/src/runtime.rs)
2. 首帧和后续帧都由 `Stage::tick_and_render` 计算。GDExtension 传出新增或变化的网格、变换与字形图集页，插件将图片 UV 映射到图集区域，按绘制顺序提交给 Godot 的 RenderingServer。[帧转换](../../hosts/godot/src/frame.rs) · [画布提交](../../hosts/godot/addon/runtime_canvas.gd)
3. 游戏在页面根上按 ID 查找 `UI.ActionButton` 并连接 `clicked`。Rust 根据上一帧的几何命中按钮，插件向该实例的订阅者分发信号。游戏用面板的 `set_class` 切换宽、高和填心，用 `UI.Text.text` 更新计数。复位后在新页面上重新接线。

## 重跑浏览器与游戏对照

在仓库根目录安装验收依赖。若已有 Chrome，可以跳过 Chromium 下载，在验收命令末尾加上 `--browser` 和 Chrome 可执行文件的路径。Windows 通过 pywin32 在独立桌面运行 Godot，Linux 需要 `xvfb-run` 提供虚拟显示器。Chromium 在无头模式运行。

```powershell
python -m pip install pillow playwright "pywin32; sys_platform == 'win32'"
python -m playwright install chromium
$kit = ./tools/package-dev.ps1 -Profile debug
$godot = ./tools/install-godot.ps1
python tests/consumer/native_p04.py $kit $godot target/native-p04
```

验收会删除临时游戏里的 P04 简化页面副本，两次独立启动游戏，再用同一份源码启动浏览器预览。初始、加宽、加高、填心、取消填心和复位六个状态均检查面板尺寸、按钮相对位置、点击计数和五个采样像素。产物包含逐状态截图、引擎和工具版本，以及正式包的 SHA-256。[实测读数](../../docs/evidence/m3-native-p04/P04.json) · [Godot 填心截图](../../docs/evidence/m3-native-p04/godot-filled.png) · [Chromium 填心截图](../../docs/evidence/m3-native-p04/browser-filled.png)
