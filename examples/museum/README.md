# Yio 能力标本馆

这是可独立安装 Yio 的 M2 游戏工作区。入口是 `ui/museum/home.html`，目录与标本共用一份 HTML/CSS。Godot 通过 Museum.cs 绑定操作，浏览器通过 preview/main.js 绑定相同动作。新增标本时使用[设计清单](../../docs/design/m2-showcase.md)的编号。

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

首次准备 Godot .NET 与开发环境见[开发约定](../../CONTRIBUTING.md)。可用 `-- --page S02` 直接进入标本。返回目录或复位再操作，可重复同一组初值。

两端自动化对照从干净工作区启动浏览器和 Godot，通过真实指针操作并读取渲染像素。命令会输出本次验证的标本编号、初始/变化/复位三态截图和数值记录。

```powershell
python tests/consumer/museum.py $kit $godot target/museum-evidence --browser "C:/Program Files/Google/Chrome/Application/chrome.exe"
```

字体许可随资源放在 [ui/fonts](ui/fonts)。
