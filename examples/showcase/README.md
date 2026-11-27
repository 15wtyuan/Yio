# 港湾展示游戏

打开桌面成品时，将整个压缩包解压到同一个目录并运行 `YioShowcase.exe`。首页按类别进入页面，Esc 返回首页或关闭上层 HUD。背包的第三件物品、商店的 30 信用点商品和世界空间页的第二舞台都可以直接操作。

## 从游戏源运行

示例使用 Godot 4.7.2 .NET、.NET 10 SDK 和同平台的 Yio 0.1.0 工具包。下例在仓库根目录用 PowerShell 创建独立游戏。已有发行包时将 `$kit` 设为其解压目录，也可以使用第一行从源码生成。

```powershell
$kit = ./tools/package-dev.ps1
$game = Join-Path ([IO.Path]::GetTempPath()) ("yio-showcase-" + [guid]::NewGuid().ToString("N"))
Copy-Item -LiteralPath ./examples/showcase -Destination $game -Recurse
$cli = Join-Path $kit $(if ($IsWindows) { 'yio.exe' } else { 'yio' })
& $cli --root $game init --dotnet
& $cli --root $game check
& $cli --root $game build
& $cli --root $game preview --serve
dotnet build (Join-Path $game 'YioGame.csproj')
$godot = ./tools/install-godot.ps1 -DotNet
& $godot --headless --path $game --import --frame-delay 1000
& $godot --path $game
```

浏览器打开命令返回的本机地址。退出预览服务用 `& $cli --root $game preview --stop`。游戏支持直接打开指定页面，例如 `& $godot --path $game -- --page stress`。字体、粒子和图标的来源见[素材署名](CREDITS.md)。

修改视觉样式时，先看[本项目的美术规范](ART.md)和[共享样式变量](ui/design-systems/tokens.css)。HTML、组件与页面模拟位于 [ui/showcase](ui/showcase)。控件和列表事件位于 [ShowcaseWiring.cs](ShowcaseWiring.cs)，商店余额、原生角色、粒子和世界投影位于 [ShowcaseMain.cs](ShowcaseMain.cs)。[验收记录](../../docs/evidence/M1.md)列出每页操作和预期结果。
