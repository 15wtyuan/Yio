# Yio 能力标本馆

这是 M2 的验收工作区，包含八类能力的 34 件标本和 5 项工程验收。浏览器、Godot 和 Android 使用同一套 HTML/CSS 与标本编号。每件标本的旧馆出处、操作和预期可在[设计清单](../../docs/design/m2-showcase.md)中查到。

逐项覆盖表记录了目前在哪一页能看到相应写法、需要怎样操作，以及已复现的跨端差异。[标本覆盖与缺例](../../docs/evidence/m2-museum/coverage-audit/README.md)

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

字体许可随资源放在 [ui/fonts](ui/fonts)。
