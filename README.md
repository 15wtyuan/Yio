# Yio

Yio 是为 AI 创作流程设计的跨引擎游戏 UI 框架，首个目标引擎是 Godot。设计师在游戏项目的工作区与 AI 对话，用浏览器确认界面与交互。AI 使用约定范围内的 HTML/CSS 描述界面，再把确认过的交互接到游戏数据和事件上。

M2 将通过新标本馆对照浏览器和 Godot 的游戏 UI 行为，最终交付 Android 安装包。[M2 游戏 UI 围栏清单](docs/design/m2-fence.md) · [八类标本与工程验收设计清单](docs/design/m2-showcase.md) · [GitHub 里程碑](https://github.com/15wtyuan/Yio/milestone/2)

## M1 · 0.1.0

首个 Godot 版本包含浏览器预览工作台、CLI、桌面打包器和游戏运行时。小型[背包示例](examples/inventory)可用标准版 Godot 运行。完整[港湾展示游戏](examples/showcase)使用 Godot 4.7.2 .NET，包含 22 个页面和 6 个组件。可以从首页打开背包选物品、在商店消费，也可以打开世界空间和 500 条血条的压力场景。

[展示游戏运行方法](examples/showcase/README.md) · [M1 逐页操作、画面对照和性能记录](docs/evidence/M1.md) · [随包使用说明](crates/cli/templates/使用说明.md)

M1 于 2026 年 11 月 29 日通过人工验收，`m1-final` 标记验收版本。`v0.1.0` 保存首次移植版本。两版之间重新实现的调用链、沿用的代码和独立游戏的验证结果见[共享核心重构记录](docs/design/core-rewrite.md)。

## 运行背包

在已按[贡献指南](CONTRIBUTING.md)配置的开发环境中，从仓库根目录执行以下 PowerShell 命令。`$game` 取一个新的游戏目录。

```powershell
$package = ./tools/package-dev.ps1
$game = Join-Path ([IO.Path]::GetTempPath()) ("yio-inventory-" + [guid]::NewGuid().ToString("N"))
Copy-Item -LiteralPath ./examples/inventory -Destination $game -Recurse
$yio = Join-Path $package $(if ($IsWindows) { "yio.exe" } else { "yio" })
& $yio init $game
& $yio preview $game inventory
& $yio build $game inventory
$godot = ./tools/install-godot.ps1
& $godot --path $game
```

在浏览器打开 preview 输出的文件。依次点击「营地火种」和「野外手记」，两端的选中项、名称和描述都会跟着切换。浏览器使用游戏工作区的模拟脚本，Godot 使用游戏脚本里的物品数据。下面是同一次操作的 760 × 400 实际画面，两端使用各自的默认字体。

| | 浏览器预览 | Godot 游戏 |
| --- | --- | --- |
| 改版前 | [绿色选中态](docs/evidence/inventory-browser-before.png) | [绿色选中态](docs/evidence/inventory-godot-before.png) |
| 改版后 | [琥珀色选中态](docs/evidence/inventory-browser-after.png) | [琥珀色选中态](docs/evidence/inventory-godot-after.png) |

## 参与开发

本地环境安装与 CI 同款命令见[贡献指南](CONTRIBUTING.md)。可以通过 [Issues](https://github.com/15wtyuan/Yio/issues) 提交可复现的问题或使用场景。

项目使用 [MIT 许可证](LICENSE)。
