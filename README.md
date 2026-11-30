# Yio

Yio 是一个面向 AI 辅助开发的游戏 UI 框架，当前支持 Godot。AI 用 HTML 和 CSS 的一个子集编写界面，设计师在浏览器中确认布局和交互。Yio 将同一份源码编译为游戏资源，Rust 运行时负责布局和输入，游戏脚本负责数据和事件。

背包中选中「野外手记」时，左侧按钮高亮，右侧显示物品说明。浏览器使用模拟数据，Godot 读取游戏中的物品表。两端使用各自的默认字体。[界面源码](examples/inventory/ui/inventory.html) · [游戏脚本](examples/inventory/inventory.gd)

| 浏览器预览 | Godot 游戏 |
| --- | --- |
| ![浏览器中选中野外手记的背包界面](docs/evidence/inventory-browser-after.png) | ![Godot 中选中野外手记的背包界面](docs/evidence/inventory-godot-after.png) |

## 快速开始

### 给已有的标准 Godot 游戏安装插件

使用标准版 Godot 4.7.2 和 GDScript。在仓库的 [Standard Godot plugin 构建记录](https://github.com/15wtyuan/Yio/actions/workflows/plugin.yml) 选择所需提交的成功运行，记下运行 ID。每次运行的 `yio-windows-x64-<提交>` 和 `yio-linux-x64-<提交>` 各包含一个版本化归档及同名 SHA-256 文件。两个开发包都包含同一提交的 Android arm64-v8a、x86_64 GDExtension。也可以在该运行页面直接下载工件。私有仓库需要有读取权限的账号。

在包含 `project.godot` 的游戏根目录运行以下命令，将 RUN_ID 换成选定运行的数字 ID，COMMIT_SHA 换成工件名末尾的完整提交号。Windows 自带的 PowerShell 5.1 即可执行。

```powershell
gh run download RUN_ID -R 15wtyuan/Yio -n yio-windows-x64-COMMIT_SHA -D .yio/download/RUN_ID
if ($LASTEXITCODE) { throw 'Download failed' }
$zip = Get-Item .yio/download/RUN_ID/yio-0.2.1-windows-x64.zip -ErrorAction Stop
if ((Get-FileHash $zip.FullName).Hash -ne (Get-Content "$($zip.FullName).sha256").Split(' ')[0]) { throw 'SHA-256 mismatch' }
Expand-Archive $zip.FullName -DestinationPath .yio/kits -Force -ErrorAction Stop
$yio = '.\.yio\kits\yio-0.2.1-windows-x64\yio.exe'
& $yio init
```

```sh
yio=.yio/kits/yio-0.2.1-linux-x64/yio
gh run download RUN_ID -R 15wtyuan/Yio -n yio-linux-x64-COMMIT_SHA -D .yio/download/RUN_ID &&
  (cd .yio/download/RUN_ID && sha256sum -c yio-0.2.1-linux-x64.tar.gz.sha256) &&
  mkdir -p .yio/kits && tar -xzf .yio/download/RUN_ID/yio-0.2.1-linux-x64.tar.gz -C .yio/kits &&
  "$yio" init
```

AI 可从游戏里的 `addons/yio/使用说明.md` 开始，先读游戏的美术约定，再用上面的 CLI 执行 `check`、`preview --serve` 和 `build`。预览命令返回浏览器 URL。在游戏根目录用 `godot --path . res://addons/yio/stage.tscn` 打开首屏。导出前执行不带页名的整包 `build`。升级时解压新包，关闭预览和 Godot，使用新包 CLI 执行 `upgrade`。[游戏内操作及修复说明](crates/cli/templates/使用说明.md)

### 在源码仓库预览标本馆

在 Windows x64 或 Linux x64 上安装仓库指定的 Rust 工具链，然后从仓库根目录启动能力标本馆的浏览器预览。[开发环境配置](CONTRIBUTING.md)

```sh
cargo build --locked -p yio
./target/debug/yio --root examples/museum preview --serve
```

在浏览器打开终端输出的 `url`，在左侧 `museum` 下选择 `home`。搜索 `border-image-slice`，打开 P04「九宫格皮肤」。点击「切换宽度」可以看到面板拉宽时四角保持原样，再点「切换填心」可以对照中心纹理。结束预览时，将命令末尾的 `--serve` 换成 `--stop`。

## 界面能力

- 用 Flexbox 或绝对定位排列元素，支持单行和多行输入、滑块、页签、模态框及虚拟列表。
- 用 CSS 定义九宫格、渐变、过渡、关键帧和组合滤镜。游戏还可以给控件绑定自定义 Godot shader。
- 用组件和插槽复用界面结构。游戏脚本可以更新文本、切换样式或订阅事件，也可以让血条等界面元素跟随世界坐标。

Yio 支持的标签、属性、取值和组合规则统称为「围栏」。`yio check` 会报告违反规则的源码位置，`yio build` 遇到阻断错误时会停止出包。[HTML/CSS 围栏参考](docs/design/fence.md)

## 接入 Godot

完整标本馆使用 Godot 4.7.2 .NET 与 .NET 10 SDK。在仓库根目录用 PowerShell 7 运行 `./tools/package-dev.ps1` 可构建包含 CLI 和原生库的开发包。在游戏目录用包内 CLI 执行 `yio init --dotnet` 安装宿主，运行 `yio build` 编译界面资源，再用 `dotnet build` 编译游戏脚本。[Godot 接入与脚本 API](crates/cli/templates/使用说明.md)

在 Godot 节点的 `_Ready()` 中可以加载页面并按 HTML 元素的 ID 绑定事件。例如，P04 的面板宽度写在 CSS 的 `.panel.wide` 规则里，按钮只需切换这个类。[P04 的 HTML/CSS](examples/museum/ui/museum/P04.html)

```csharp
var stage = new Yio.GodotStageDriver();
AddChild(stage);
var page = stage.Instantiate("museum", "P04");
var panel = page.Get<Yio.Node>("sample");
page.Get<Yio.Button>("toggle-wide").Clicked += () => panel.Classes.Toggle("wide");
```

| 示例与指南 | 内容 |
| --- | --- |
| [能力标本馆](examples/museum/README.md) | 在浏览器和 Godot 中打开同一件标本，逐项操作和对照效果。 |
| [港湾展示游戏](examples/showcase/README.md) | 在完整场景里查看背包、商店、世界空间 UI 与游戏脚本的配合。 |
| [Android 导出指南](docs/design/android-export.md) | 构建并安装包含 ARM64 或 x86_64 原生库的 Godot APK。 |

## 参与开发

本地构建和测试命令见[贡献指南](CONTRIBUTING.md)。报告问题时请附上可复现的页面或操作步骤。[GitHub Issues](https://github.com/15wtyuan/Yio/issues)

Yio 使用 [MIT 许可证](LICENSE)。
