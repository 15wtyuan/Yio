# Yio 能力标本馆

首页列出 62 件功能标本和 8 项工程验收。浏览器、Godot 和 Android 使用同一套 HTML/CSS 与编号。各项的出处、操作和通过条件见[标本定义](../../tools/catalog/specimens.tsv)。

每件标本可从目录直接打开。在「结构」里点 S04，或搜索「属性选择器」「[attr=value]」，都能直接验属性匹配。点「返回目录」会回到刚才的分类、搜索词和滚动位置。

标准 Godot 的 S、P、T、A 四组使用 GDScript 接收游戏输入。按 ID 重放及逐步读数见[视觉标本验收](../../docs/evidence/m3-visual-museum/README.md)。

## 怎么验

1. 两端打开“能力目录”，选同一分类或搜索作者写法。搜 `border-image-slice` 可到 P04 验九宫格，搜 `dotted` 可到 E01 查构建反例。
2. 按页面提示操作。P04 中先加宽，再加高，最后切换填心。对照四角、中心纹理和按钮计数，点“复位”即可重验。
3. H03 的浏览器侧展示对照效果。Godot 与 Android 直接执行游戏目录里的作者 shader。E01 的构建反例在独立工作区执行；馆内可以来回查看对应的合法、非法写法。

## 同时启动浏览器和 Godot

在仓库根目录将标本馆复制到新的测试目录，再安装本地工具包并启动预览。例如在 PowerShell 中运行以下命令。

```powershell
$kit = ./tools/package-dev.ps1 -Profile debug
$game = Join-Path ([IO.Path]::GetTempPath()) ("yio-museum-" + [guid]::NewGuid().ToString("N"))
Copy-Item ./examples/museum $game -Recurse
$cli = Join-Path $kit $(if ($IsWindows) { "yio.exe" } else { "yio" })
& $cli --root $game init --dotnet
& $cli --root $game check
& $cli --root $game build
& $cli --root $game preview --serve
dotnet build (Join-Path $game YioGame.csproj)
$godot = ./tools/install-godot.ps1 -DotNet
& $godot --path $game
```

在浏览器打开 `preview --serve` 输出的地址，进入 museum 的 home 页。Godot 可在 `--path $game` 后加 `-- --page S02` 直接进入标本。首次准备 Godot .NET 与开发环境见[开发约定](../../CONTRIBUTING.md)。手机安装、启动和取证命令见[Android 验收说明](../../docs/design/android-export.md)。

## 重跑自动化对照

下列命令会建立临时游戏工作区，启动浏览器与 Godot，记录指针、触摸、键盘、布局和像素的实测结果。追加 `--case I07` 可单独检查模态框与固定冒烟项目。宿主场景、资源热载和 Android 各有独立入口。

```powershell
python tests/consumer/museum.py $kit $godot target/museum-evidence --browser "C:/Program Files/Google/Chrome/Application/chrome.exe"
```

在同一提交上另跑 H03 取得作者 shader 参照帧，再将目标 APK 装入已连接的 Android 设备。`$apk` 是成品路径，`$serial` 是 `adb devices` 列出的设备编号。下面的命令对照图片、作者属性、只读与可编辑数字框，并记录 Android 实际调起的输入法、键盘类型、触控画面和运行日志。

```powershell
$browser = 'C:/Program Files/Google/Chrome/Application/chrome.exe'
python tests/consumer/museum_shader.py $kit $godot target/museum-shader --browser $browser
python tests/consumer/museum_android.py $apk target/museum-evidence/godot target/museum-android --serial $serial --kit $kit --browser $browser --followup --layout --catalog --engineering --shader-frames target/museum-shader/godot
```

用 Android 的屏幕键盘单独验 I03 时，可将上述附加选项换成 `--ime-panel-only`。这项检查等待数字面板真正占用屏幕，再读取输入前后的选区并保存原图。

字体许可随资源放在 [ui/fonts](ui/fonts)。
