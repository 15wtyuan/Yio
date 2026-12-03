# Godot 共享页面与 C# 迁移样例

标准版游戏和原有 .NET 标本馆都用插件的 `stage.tscn` 打开 P04。C# 标本馆在 `Open` 中选择 `GodotPageStage`，然后沿用原来的 `Query<Yio.Button>()`、`button.Id`、`Clicked +=` 和 `Classes.Toggle` 处理导航、计数与切类。一个页面舞台拥有一页，重开会使上一页的所有托管节点失效。需要同时显示的独立页面各建一个舞台。[C# 标本馆](../../../examples/museum/Museum.cs) · [GDScript P04](../../../examples/native-p04/p04.gd)

库存样例演示单页游戏的迁移。把驱动类型指向 `Yio.GodotPageStage`，在舞台进树后执行 `stage.Instantiate("main", "main")`。继续用 `page.Get<Yio.Button>("collect")`、`button.Clicked += Collect` 和 `page.Dispose()`。GDScript 对应使用 `stage.load_page`、`page.find`、`button.clicked.connect` 和 `stage.close_page()`。[完整 C# 样例](../../../tests/consumer/shared_pages/Inventory.cs) · [等价 GDScript](../../../tests/consumer/shared_pages/inventory.gd)

迁移前，标准版由 `stage.gd.load_page` 加载页面，经 `YioRuntime` 和 `RuntimeCanvas` 绘制。.NET 标本馆的 `GodotStageDriver._Ready` 用 `YioBootstrapper` 加载包，`Instantiate` 经 `YioHost` 实例化组件，每帧由 `YioHost.Step` 驱动 `GodotYioBackend.CollectInput/SyncFrame`。P04 已改走前一条路径，其他标本可按下表分批切换。[旧驱动](../../../hosts/godot/dotnet/GodotStageDriver.cs) · [托管宿主](../../../bindings/dotnet/core/Host/YioHost.cs) · [旧后端](../../../hosts/godot/dotnet/GodotYioBackend.cs)

## 实机读数

Windows x64，Godot 4.7.2 标准版与 .NET 版，960 × 640。两个临时游戏分别构建出 SHA-256 相同的 museum.pkg.bin，再移除代次中的简化 P04 副本。探针从已注册舞台读取活动原生类和画布脚本，从视口投递按下与松开事件。[两端原始读数](shared-pages.json) · [回放与断言](../../../tests/consumer/shared_pages.py)

| 操作 | 标准 Godot 与 C# 标本馆的共同结果 |
| --- | --- |
| P04 初始、宽、高、填心、取消填心、复位 | 面板依次为 240×116、320×116、320×152、320×152、320×152、240×116。内部按钮计数依次为 1、2、3、4、5、1。填心像素从 `364b59` 变为 `597f63`，取消后还原。每一状态的四角和按钮相对矩形也相同。 |
| P04 重开 | 一个登记舞台，复位前后观察到两个不同的 `YioRuntime` 实例。六组状态中计数按钮各有一个游戏订阅。 |
| 库存打开、点击、关闭，重复两轮 | 业务数据从 0 到 1 再到 2，每轮一个 `activated`，关闭后再点同一位置触发 0 次。旧根、旧按钮每轮各收到一次 `released`。 |
| 库存释放 | 关闭前有 6 个画布项、1 个材质、1 个字形页、1 个图集页。关闭后这些读数与剩余点击订阅均为 0。运行时和画布的弱引用均失效。 |
| 按下时摘除按钮，再挂回原位 | 同帧和跨帧松开各测一次。两次都是 0 个游戏回调、0 个舞台激活。重新挂载后的下一次点击各交付 1 个游戏回调、1 个舞台激活。 |
| 在游戏点击回调内重开 | 换页操作进入游戏回调 1 次，旧页随后发出 0 次舞台激活。旧根与按钮各释放 1 次，旧运行时弱引用失效。新旧按钮订阅分别为 1 和 0，新页显示 `Items 0`，下一次输入只触发一次。 |
| 类名、子节点及文本 | `Classes.Replace` 后按 `button.confirmed` 查回同一按钮。连续两次释放按钮后查找为空，原坐标点击 0 次。写入容器或富文本标签会同步释放被替换的子节点。 |
| 输入法提交与取消 | 两个游戏各自打开有单行框和多行框的页面。复用 #48 的 Android Editable 快照回放，逐项比较 29 步的值、选区、组合串和事件。包含先提交再失焦、带拼音失焦以及同一字段重开。两端的完整记录相同。此处在桌面注入快照，设备验收见 [Android 记录](https://github.com/15wtyuan/Yio/actions/runs/46947986237)。 |
| 升级 .NET 游戏 | `yio upgrade` 保留游戏脚本、场景、工程配置和 csproj 的字节。库存游戏在编译前移除安装的 `yio_ffi_c`，随后从 .NET 引擎正常启动并完成两轮交互。 |

两端把库存舞台向右移 48 像素、向下移 72 像素后，按钮的视口坐标随之平移，摘挂与重开仍各按预期次数触发。在 .NET 游戏中，查询缺失后代的异常带有作用域包装的 Godot 实例 ID。原生节点被移除后，在 `released` 派发前后均不能重新取得包装。在这两步之间执行 `Classes.Replace` 会收到与旧驱动相同的 `InvalidOperationException`。[坐标与点击回放](../../../tests/consumer/shared_pages/lifetime.gd) · [C# 绑定回归](../../../tests/consumer/shared_pages/StageBindingProbe.cs)

## 从 CSS 到画面，从点击到回调

1. P04 的 `.panel.filled` 声明包含 `border-image-slice:24 16 32 16 fill`。围栏校验切片值，编译器将样式写入包。切类后，共享运行时重新级联，九宫格网格按四边切片和填心状态生成。[P04 源码](../../../examples/museum/ui/museum/P04.html) · [声明校验](../../../crates/fence/src/value_check.rs) · [级联](../../../crates/runtime/src/style/cascade.rs) · [网格](../../../crates/runtime/src/render/mesh.rs)
2. C# `Instantiate` 调用插件的 `instantiate_page`，GDScript 从场景或 `load_page` 进入。二者在 `_load_page → _load_binary` 汇合，读取同一活动代次的字体、图集和包，再由 `YioRuntime.open_package` 创建 Rust 舞台中的页面。`advance → CanvasFrame.publish → RuntimeCanvas.apply` 把网格提交给 Godot RenderingServer。[C# 适配器](../../../hosts/godot/dotnet/GodotPageStage.cs) · [加载器](../../../hosts/godot/addon/stage.gd) · [原生舞台](../../../hosts/godot/src/runtime.rs) · [帧转换](../../../hosts/godot/src/frame.rs) · [画布提交](../../../hosts/godot/addon/runtime_canvas.gd)
3. 视口把鼠标交给 `stage.gd`，`pointer_input.gd` 转换坐标。Rust 命中产生带目标句柄的点击，节点登记表在当前帧派发 `clicked`。C# 为 `Button.Clicked` 连接同一信号。页面退休时，插件先摘下旧登记表，释放节点及连接。托管包装收到 `released` 后立即失效，旧包装的重复 `Dispose` 不会关闭新页。[指针](../../../hosts/godot/addon/pointer_input.gd) · [原生点击](../../../hosts/godot/src/runtime/events.rs) · [信号和释放](../../../hosts/godot/addon/nodes.gd) · [公共订阅语义](../../../bindings/dotnet/core/Projection/ClickSubscriptions.cs)
4. 绑定按 Godot 包装对象的实例 ID 缓存 C# 对象，类型由同一个 Rust 节点种类和 SDK 工厂决定。`Get/TryGet` 和两种 `Query` 沿用插件的作用域，C# 在包装后按 SDK 类型筛选。公共接口还承接节点 ID、文本、类名、点击、世界矩形和释放。GDExtension、Godot 信号、坐标转换及页面所有权在宿主目录内。引擎外的 .NET 用例验证类型和对象身份、重复订阅、取消订阅、切类及递归释放。[绑定边界](../../../bindings/dotnet/core/Projection/IPageElement.cs) · [类型工厂](../../../bindings/dotnet/core/Projection/NodeFactory.cs) · [独立用例](../../../tests/bindings/pages/Program.cs)

## 复跑

准备 Python、Pillow、Playwright，Windows 另需 pywin32。以下脚本在临时游戏调用真实入口。Linux 在 `xvfb-run -a` 下运行图形回放，Windows 通过共享启动器创建私有桌面。可追加 `--previous <旧工具包目录>` 复验跨版本升级，输出记录两份 CLI 的 SHA-256。

```powershell
$kit = ./tools/package-dev.ps1 -Profile debug
$standard = ./tools/install-godot.ps1
$managed = ./tools/install-godot.ps1 -DotNet
dotnet run --project tests/bindings/pages/Pages.csproj --artifacts-path target/page-bindings
python tests/consumer/shared_pages.py $kit $standard $managed target/shared-pages
./tools/test-managed.ps1 -PackageDirectory $kit -Godot $managed -Scenario api
```

原有标本馆的目录筛选、目录滚动位置恢复、P04 往返、S04 和 I02 可用 `python tests/consumer/museum.py $kit $managed target/managed-museum --case S04 --browser <Chrome路径>` 复验。标准版的两次冷启动及 Chromium 六态对照见 [P04 回放](../../../examples/native-p04/README.md)。

## #45 的迁移顺序和删除条件

`GodotPageStage.Instantiate` 成功换页时会在返回前释放旧页的节点。P04 的退出钩子无需访问旧节点。后续迁移会在 `CloseSpecimen()` 里解绑事件或读取旧节点的标本时，先在旧页仍有效时调用 `CloseSpecimen()`，再调用 `Instantiate` 打开新页。旧驱动在显式 `page.Dispose()` 时才销毁该页，因此标本馆现有的清理顺序仅适用于旧驱动或 P04 这样的页面。[标本馆换页](../../../examples/museum/Museum.cs) · [退出钩子](../../../examples/museum/MuseumStages.cs)

| 剩余文件 | 替代入口 | 该批通过条件 |
| --- | --- | --- |
| `bindings/dotnet/core/Public/Yio.Nodes.cs` 中尚需 `UIContext` 的父子关系、样式、控件及动画，`Projection/StyleMirror.cs`、`EventDemuxer.cs`、`EventBus.cs` | 参照已迁移的 `Id`、`Get/TryGet`、`Query<T>/Query(string)` 和 `Button.Clicked`，把 `Parent/Children` 接到 `nodes.gd`，将路由订阅接到 `events.gd`。保留 C# 的公开类型、返回值及异常。 | 错误类型和嵌套作用域、捕获/冒泡、停止传播、一次性订阅、回调中换页、虚拟行复用均通过。按组跑 `test-managed.ps1` 的 api、components、controls、interaction、animation、list 以及 `field_supplies.py`。 |
| `hosts/godot/dotnet/GodotStageDriver.cs`、`GodotInputCollector.cs`、`GodotTextInput.cs`、`GodotClipboard.cs`、`GodotWorld.cs`、`GodotCanvasShader.cs` | `stage.tscn`、`stage_stack.gd`、`pointer_input.gd`、`text_input.gd`、`world_bindings.gd` 和 `canvas_shader.gd` | 迁完的游戏只建共享舞台。多舞台遮挡与暂停、跨舞台焦点、IME、相机挂点和 shader 释放通过 `native_stages.py`、`desktop_input.py` 及原 .NET adapt、input、world 回归。 |
| `GodotYioBackend.cs`、`GodotMirrorHost.cs`、`GodotMaterialCache.cs`、`GodotCompositeGroups.cs`、`GodotSpriteResolver.cs` 和 `bindings/dotnet/core/Render/`、`FrameBlob.cs` | `hosts/godot/src/frame.rs`、`runtime_canvas.gd`、`runtime_groups.gd`、`assets.gd` | P04、native_render 和原 .NET paint、type 回放逐状态相符。所有 .NET 消费方停止创建旧后端后再退役其帧解析与镜像缓存。 |
| `bindings/dotnet/core/Boot/YioBootstrapper.cs`、`Host/YioHost.cs`、`GodotNativeRuntime.cs`、`YioInspection.cs`、`InspectPage.cs` 和 `crates/cli/src/managed.rs` | 由 `_load_binary` 打开页包、加载资源，诊断改读真实游戏舞台；逐个确认跨引擎绑定的消费者。 | `yio init --dotnet`、旧工程 `upgrade`、`verify --render`、展示工程及桌面导出物均能运行。在独立游戏移除旧 DLL 后重验。仅在引用归零后移除 Godot 的分发或启动入口。 |
| `hosts/godot/src/lib.rs` 的 `YioDocument`、`stage.gd` 的简化布局、`_draw` 和点击分支、`assets.gd` 的旧页面尺寸读取、编译器的旧产物以及安装包说明 | 二进制描述符 → `_load_binary` → `YioRuntime`。保留仍参与锁定资源代次的 `YioPageLease`。 | 首屏、单页/整包、缺失和损坏诊断、历史包升级、桌面及 Android 导出均有替代路径。更新仍实例化 `YioDocument` 的版本探针，核对生产引用和已发布格式的升级路径，再移除旧入口。 |

完整 .NET 游戏在进入尚未迁移的标本时仍创建 `GodotStageDriver`。迁完一批可删除对应的舞台选择与旧接线。#46 和 #47 负责逐页迁移标本。
