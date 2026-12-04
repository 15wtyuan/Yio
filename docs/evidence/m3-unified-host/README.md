# Godot 统一宿主迁移与清理记录（#45）

按 [#44 迁移清单](../m3-shared-pages/README.md#45-的迁移顺序和删除条件)，Godot 标准版（GDScript）和 Godot .NET（C#）现在全部走同一条宿主链路：`res://addons/yio/stage.tscn` → `stage.gd` → `YioRuntime`（GDExtension `yio_godot`）→ `runtime_canvas.gd` / `runtime_groups.gd` / `assets.gd`。原有并行加载、绘制、输入、文本、世界挂载、着色器绑定以及旧版 `YioDocument` 简化渲染路径均已清理，Godot 工具包与游戏导出不再包含或加载 `yio_ffi_c`。

## 一、迁移表逐项映射（单一有效入口与调用/测试位置）

| 批次 | #44 迁移清单项 | 已清理/退役文件 | 唯一有效入口 | 验证与调用位置 |
| --- | --- | --- | --- | --- |
| 1 | `bindings/dotnet/core/Public/Yio.Nodes.cs`（父子关系、样式、控件、动画、列表）、`Projection/StyleMirror.cs`、`EventDemuxer.cs`、`EventBus.cs`、`NodeRegistry.cs` | 删除 `Projection/EventBus.cs`、`Projection/EventDemuxer.cs`、`Projection/NodeRegistry.cs`；`bindings/dotnet/core/` 去除全部 `unsafe` 与 `Yio.Bindings.Native` 引用 | 引擎无关接口 [IPageElement.cs](../../../bindings/dotnet/core/Projection/IPageElement.cs)（`IStageHost` / `IPageElement` / `IAnimationHandle` / `ITemplateHandle`）、[StyleMirror.cs](../../../bindings/dotnet/core/Projection/StyleMirror.cs)、[NodeFactory.cs](../../../bindings/dotnet/core/Projection/NodeFactory.cs)、[Yio.Nodes.cs](../../../bindings/dotnet/core/Public/Yio.Nodes.cs)、[Yio.Events.cs](../../../bindings/dotnet/core/Public/Yio.Events.cs)；Godot 侧由 [nodes.gd](../../../hosts/godot/addon/nodes.gd) 与 [events.gd](../../../hosts/godot/addon/events.gd) 承接 | 引擎外单测 [Pages.csproj](../../../tests/bindings/pages/Pages.csproj) / [Program.cs](../../../tests/bindings/pages/Program.cs)；目录与 API 守门 [check.py](../../../tools/catalog/check.py)、[godot_api.py](../../../tools/catalog/godot_api.py)；托管回归 `api`、`components`、`controls`、`interaction`、`animation`、`list` 及标准版 [field_supplies.py](../../../tests/consumer/field_supplies.py) |
| 2 | `hosts/godot/dotnet/GodotStageDriver.cs`、`GodotInputCollector.cs`、`GodotTextInput.cs`、`GodotClipboard.cs`、`GodotWorld.cs`、`GodotCanvasShader.cs` | 删除 `GodotInputCollector.cs`、`GodotTextInput.cs`、`GodotClipboard.cs`、`GodotWorld.cs`、`GodotCanvasShader.cs`；`GodotPageStage.cs` 收口为继承 `GodotStageDriver` 的兼容别名；`examples/museum/Museum.cs` 去除双舞台分叉 | [stage.tscn](../../../hosts/godot/addon/stage.tscn)、[stage.gd](../../../hosts/godot/addon/stage.gd)、[stage_stack.gd](../../../hosts/godot/addon/stage_stack.gd)、[pointer_input.gd](../../../hosts/godot/addon/pointer_input.gd)、[text_input.gd](../../../hosts/godot/addon/text_input.gd)、[world_bindings.gd](../../../hosts/godot/addon/world_bindings.gd)、[canvas_shader.gd](../../../hosts/godot/addon/canvas_shader.gd)；C# 薄适配层 [GodotStageDriver.cs](../../../hosts/godot/dotnet/GodotStageDriver.cs) 与 [GodotStageViews.cs](../../../hosts/godot/dotnet/GodotStageViews.cs) | [native_stages.py](../../../tests/consumer/native_stages.py)、[desktop_input.py](../../../tests/consumer/desktop_input.py) + [desktop_input_reference.py](../../../tests/consumer/desktop_input_reference.py)、[android_editor_model.py](../../../tests/consumer/android_editor_model.py)、托管回归 `adapt`、`input`、`world` 及 [Museum.cs](../../../examples/museum/Museum.cs) |
| 3 | `GodotYioBackend.cs`、`GodotMirrorHost.cs`、`GodotMaterialCache.cs`、`GodotCompositeGroups.cs`、`GodotSpriteResolver.cs`、`bindings/dotnet/core/Render/*`、`FrameBlob.cs` | 删除上述 5 个 Godot C# 绘制/缓存文件与 `bindings/dotnet/core/Render/{FontAtlasSync,IMirror,MirrorPool}.cs`、`bindings/dotnet/core/FrameBlob.cs` | [frame.rs](../../../hosts/godot/src/frame.rs)、[runtime_canvas.gd](../../../hosts/godot/addon/runtime_canvas.gd)、[runtime_groups.gd](../../../hosts/godot/addon/runtime_groups.gd)、[assets.gd](../../../hosts/godot/addon/assets.gd) | [native_p04.py](../../../tests/consumer/native_p04.py)、[native_render.py](../../../tests/consumer/native_render.py)（6 项）、托管回归 `paint`（含 Chromium 像素对比）、`type`（字形图集原地更新与文本回流） |
| 4 | `Boot/YioBootstrapper.cs`、`Host/YioHost.cs`、`Host/YioBackend.cs`、`YioManifests.cs`、`GodotNativeRuntime.cs`、`YioInspection.cs`、`InspectPage.cs`、`crates/cli/src/managed.rs`、`install.rs`、`exporter.gd` | 删除 `YioBootstrapper.cs`、`YioHost.cs`、`YioBackend.cs`、`YioManifests.cs`、`GodotNativeRuntime.cs`；`crates/cli/build.rs` 仅打包 `bindings/dotnet/core` 和 `hosts/godot/dotnet`；`Yio.props` 去掉 `AllowUnsafeBlocks` 和 `yio_ffi_c` 复制；`install.rs` 停止为 Godot 安装 `yio_ffi_c` 并在 `RETIRED_HOST_FILES` 中列出全部 29 个退场文件及其 `.uid`；`exporter.gd` 停止打包 `yio_ffi_c`；`package-dev.ps1`、`verify-kit.py`、`load-check.py`、`export-android.py` 改为仅构建并校验 `yio` 与 `yio_godot` | `stage.gd._load_binary` 打开页包并加载资源；[YioInspection.cs](../../../hosts/godot/dotnet/YioInspection.cs) 直接读取共享舞台的 `DumpSceneJson()` 与 `FindNodeByHandle()`；[install.rs](../../../crates/cli/src/install.rs) / [managed.rs](../../../crates/cli/src/managed.rs) / [exporter.gd](../../../hosts/godot/addon/exporter.gd) 负责安装、升级清理与导出 | `yio init --dotnet`、`yio upgrade`（29 项退场文件清理并保留相邻游戏文件）、托管回归 `diagnostics`（`yio verify` 无头与 `--render` 四层隔离）、[showcase.py](../../../tests/consumer/showcase.py)（22 页 + 成品导出重跑）、[release.py](../../../tests/consumer/release.py)（桌面导出与真实鼠标消息） |
| 5 | `hosts/godot/src/lib.rs` 的 `YioDocument`、`stage.gd` 简化布局/`_draw`/点击分支、`assets.gd` 旧 `pages/*.json` 读取、编译器旧代次 `pages/*.json` 产物、安装包与开发文档 | 移除 `YioDocument` 及 `hosts/godot/Cargo.toml` 对 `yio-core` 的依赖（保留锁定代次的 `YioPageLease`，新增 `yio_release_version` / `yio_pkg_format_version` 供工具包与 Android 校验）；移除 `stage.gd` 的 `_elements`/`_boxes`/`_pressed_id`/`_draw`/简化点击与 `YioDocument` 分支；移除 `assets.gd::fits_viewport` 读取旧 `pages/*.json` 的回退；移除 `bundle.rs` 写入 `generations/build-*/pages/*.json`；更新 [ExportProbe.cs](../../../tests/consumer/managed/ExportProbe.cs) 实例化 `YioRuntime`；更新 [使用说明.md](../../../crates/cli/templates/使用说明.md)、[CONTRIBUTING.md](../../../CONTRIBUTING.md)、[android-export.md](../../design/android-export.md) | 二进制描述符 → `stage.gd._load_binary` → `YioRuntime`；代次锁定仍由 `YioPageLease` 承接 | [test-consumer.ps1](../../../tools/test-consumer.ps1)（旧格式 JSON 报错指向 `run yio build`）、[page_export.py](../../../tests/consumer/page_export.py)、[shared_pages.py](../../../tests/consumer/shared_pages.py)、[native_p04.py](../../../tests/consumer/native_p04.py)、[release.py](../../../tests/consumer/release.py)、[test_load_check.py](../../../tools/test_load_check.py)、[test_entry_points.py](../../../tools/test_entry_points.py) |

### 生产引用与跨引擎边界核对

- **Godot 生产路径引用归零**：`crates/cli/build.rs`、`crates/cli/src/install.rs`、`crates/cli/src/managed.rs`、`hosts/godot/addon/exporter.gd`、`tools/package-dev.ps1`、`tools/verify-kit.py`、`tools/load-check.py`、`tools/export-android.py`、`examples/` 与全部托管探针均不再引用 `yio_ffi_c`、`YioDocument`、`YioHost`、`GodotYioBackend` 或 `unsafe`。
- **跨引擎 C ABI 保留说明**：`crates/ffi`（`yio_ffi_c`）与 `bindings/dotnet/native/YioBindings.cs` 继续保留在仓库工作区内，服务于非 Godot 宿主的 C ABI 契约和 `crates/ffi/src/abi_tests.rs` 单测，不再随 Godot 插件安装、打包或导出。
- **消费方文档核对**：已审计 `crates/cli/templates/使用说明.md`、`README.md`、`CONTRIBUTING.md`、`docs/design/android-export.md`，清除了“两份原生库”和 `yio_ffi_c` 的过时描述。

## 二、两端同输入对照与展示工程实机读数

实机环境：Windows x64，Godot 4.7.2 标准版（`4.7.2.stable.official.ed1daf0bf`）与 Godot 4.7.2 .NET 版（`4.7.2.stable.mono.official.ed1daf0bf`），.NET 11 SDK，Chrome 浏览器对照。所有有窗与无头 Godot 均经共享启动器 [godot_capture.py](../../../tests/consumer/godot_capture.py) 在独立私有桌面运行。

| 验收项 | 结果摘要 | 原始读数 |
| --- | --- | --- |
| 标准版 GDScript 与 .NET 版共享页面对照（`shared_pages.py`） | 两端产出的 `museum.pkg.bin` SHA-256 完全一致（`f25a953a03d0b79f...`），代次中不再生成 `pages/` 目录；P04 六态（尺寸、四角、填心像素、计数与重开）两端完全相等；库存两轮打开/点击/关闭均走 `stage.gd` → `YioRuntime` → `runtime_canvas.gd`，关页前 6 个画布项 / 1 个材质 / 1 个字形页 / 1 个图集页，关页后全部归零且弱引用失效；Android 编辑器 29 步快照两端逐项一致；.NET 安装目录不含 `yio_ffi_c` | [shared-pages.json](shared-pages.json) |
| 展示工程 22 页与成品导出（`showcase.py`） | 22 个页面、6 个组件全部通过（`YIO_SHOWCASE_VERIFIED 22 pages, 6 components`）；背包图标与 Chromium 对比平均通道误差 `4.173`（翻转误差 `28.294`）；`texture-lab` 驻留页 `3 → 2 → 3`、逐出 `1`；`stress` 500 条血条静帧网格上传为 `0`、跟随与隐藏 250 条通过；桌面成品 `YioShowcase.exe` 仅含 `yio_godot.dll`（无 `yio_ffi_c.dll`），重跑 22 页全部通过 | [showcase.json](showcase.json) |
| 升级、缺失原生库诊断与桌面导出（`release.py`） | 保留 10 个游戏文件字节不变；缺少 `yio_godot.dll` 时 CLI 报诊断退出 2；设计师改色前后（`#477a62` → `#d4a44e`）与导出成品像素一致；通过 Windows 鼠标消息点击触发业务反馈 `Items 1`，`YioRuntime.runtime_version()` 返回 `0.2.1` | [release.json](release.json) |
| 12 个 .NET 托管场景回归 | `api`、`adapt`、`components`（含 `verify --render`）、`paint`（1x/2x + Chromium）、`type`（字形页对象复用 + 排版回流）、`controls`、`input`（Windows IME 候选锚点校验通过）、`interaction`、`animation`、`list`、`world`、`diagnostics`（`yio verify` 四层故障隔离）全部通过 | 本地 `target/managed-verify/` |
| .NET 标本馆与标准版套件 | `museum.py`（目录检索、S02、P04、I02 及 S04/H03/L04/C03/A03/I08/E07 对照 Chromium）、`field_supplies.py`（314 项 API）、`native_p04.py`、`native_render.py`（6 项）、`native_stages.py`、`desktop_input.py` + `desktop_input_reference.py`、`android_editor_model.py`、`page_export.py` 全部通过 | 本地 `target/` |

## 三、两个代码读数示例（直指唯一负责文件）

### 示例 1：一条 CSS 声明如何被检查、编译并画到屏幕（`border-image-slice` 与运行时样式）

以 P04 的 `.panel.filled { border-image-slice: 24 16 32 16 fill; }` 与 C# 运行时写入 `button.Style.Width = Length.Px(72)` 为例，整条链路只有一个实现，GDScript 与 C# 共用：

1. **围栏检查**：[crates/fence/src/value_check.rs](../../../crates/fence/src/value_check.rs) 校验 `border-image-slice` 与 `width` 的合法语法与取值。
2. **编译打包**：[crates/compiler/src/build.rs](../../../crates/compiler/src/build.rs) 与 [crates/compiler/src/bundle.rs](../../../crates/compiler/src/bundle.rs) 将合法样式写入二进制包 `yio_resources/generations/build-*/ui/<pkg>.pkg.bin`，并在 `yio/<pkg>/<page>.json` 写入指向该包的描述符。
3. **运行时写入与样式级联**：
   - C# 写 `button.Style.Width = Length.Px(72)` → [bindings/dotnet/core/Projection/StyleMirror.cs](../../../bindings/dotnet/core/Projection/StyleMirror.cs) → [hosts/godot/dotnet/GodotStageDriver.cs](../../../hosts/godot/dotnet/GodotStageDriver.cs) → [hosts/godot/addon/nodes.gd](../../../hosts/godot/addon/nodes.gd) 的 `style_set_property` → [hosts/godot/src/runtime.rs](../../../hosts/godot/src/runtime.rs)。
   - 切类（`Classes.Toggle("filled")`）或行内覆盖触发共享运行时的级联计算 [crates/runtime/src/style/cascade.rs](../../../crates/runtime/src/style/cascade.rs) 与布局/九宫格网格生成 [crates/runtime/src/render/mesh.rs](../../../crates/runtime/src/render/mesh.rs)。
4. **帧提交与绘制**：[hosts/godot/src/frame.rs](../../../hosts/godot/src/frame.rs) 将变更的网格与字形页打包为帧字典，由 [hosts/godot/addon/runtime_canvas.gd](../../../hosts/godot/addon/runtime_canvas.gd)（及合成组 [hosts/godot/addon/runtime_groups.gd](../../../hosts/godot/addon/runtime_groups.gd)）通过 `RenderingServer` 提交到 Godot 画面。

### 示例 2：一次按钮点击如何到达游戏回调（`Button.Clicked` 与 `Node.On<ClickEvent>`）

以库存页点击 `#collect` 按钮（`button.Clicked += Collect` 或 `page.On<ClickEvent>(..., useCapture: true)`）为例，两端共用同一套命中与路由：

1. **输入归属与坐标换算**：Godot 视口将鼠标/触控事件送入 [hosts/godot/addon/stage.gd](../../../hosts/godot/addon/stage.gd)，由 [hosts/godot/addon/stage_stack.gd](../../../hosts/godot/addon/stage_stack.gd) 确定顶层可交互舞台，[hosts/godot/addon/pointer_input.gd](../../../hosts/godot/addon/pointer_input.gd) 将视口像素换算为页面设计坐标并送入 `YioRuntime.pointer_input`。
2. **原生命中与手势识别**：[hosts/godot/src/runtime.rs](../../../hosts/godot/src/runtime.rs) 在帧推进时将指针样本交给共享运行时 [crates/runtime/src/hit.rs](../../../crates/runtime/src/hit.rs) 与 [crates/runtime/src/input.rs](../../../crates/runtime/src/input.rs) 计算命中节点和点击事件（[crates/runtime/src/event.rs](../../../crates/runtime/src/event.rs)）。
3. **跨扩展收集与路由派发**：[hosts/godot/src/runtime/events.rs](../../../hosts/godot/src/runtime/events.rs) 收集带 `route`、`position`、`delta`、`clicks` 的事件字典；[hosts/godot/addon/nodes.gd](../../../hosts/godot/addon/nodes.gd) 先经 [hosts/godot/addon/events.gd](../../../hosts/godot/addon/events.gd) 按捕获 → 目标 → 冒泡派发 `click`（支持 `stop_propagation` / `stop_immediate_propagation` / `once`），再触发按钮节点的 `clicked` 信号与舞台的 `activated` 信号。
4. **C# 公共事件交付与退订**：[hosts/godot/dotnet/GodotStageDriver.cs](../../../hosts/godot/dotnet/GodotStageDriver.cs) 把 `clicked` 与 `on("click", ...)` 桥接至 [bindings/dotnet/core/Projection/ClickSubscriptions.cs](../../../bindings/dotnet/core/Projection/ClickSubscriptions.cs) 与 [bindings/dotnet/core/Public/Yio.Nodes.cs](../../../bindings/dotnet/core/Public/Yio.Nodes.cs)。关页或销毁节点时，`nodes.gd` 发出 `released` 信号，`GodotStageDriver` 立即使托管包装失效并清空订阅，旧回调不再被触发。

## 四、复跑命令

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo check --locked --workspace --all-targets --no-default-features
cargo test --locked --workspace --exclude yio-environment-tests
python tools/catalog/check.py
python tools/catalog/godot_api.py --check
python tools/test_load_check.py
python tools/test_entry_points.py
dotnet run --project tests/bindings/pages/Pages.csproj --artifacts-path target/page-bindings
```

图形与双端对照（Windows 自动通过 `godot_capture.py` 走独立私有桌面）：

```sh
python tests/consumer/shared_pages.py target/yio-dev/debug <标准Godot> <DotNetGodot> target/shared-pages
python tests/consumer/field_supplies.py target/yio-dev/debug <标准Godot>
python tests/consumer/showcase.py target/yio-dev/debug <DotNetGodot> target/showcase-evidence --browser <Chrome> --templates <导出模板目录> --export target/showcase-export
python tests/consumer/museum.py target/yio-dev/debug <DotNetGodot> target/managed-museum --case S04 --case H03 --case L04 --case C03 --case A03 --case I08 --case E07 --browser <Chrome>
python tests/consumer/release.py target/yio-dev/debug target/yio-dev/debug <DotNetGodot> <导出模板目录> target/release-evidence --designer-browser <Chrome>
```
