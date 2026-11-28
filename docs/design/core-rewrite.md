# M1 共享核心重构记录

`v0.1.0`（`3e5cf52`）是从旧 Yio 移植得到的首个可运行版本。`codex/m1-core-rewrite` 从这个提交分出，按游戏实际使用的路径逐项替换实现。这次用已有游戏的调用方式、编译出的包和玩家操作后的结果来核对兼容性。运行时代码截至 `410223e`。公开接口和 v59 包格式继续服务既有游戏。

## 一次按钮点击经过哪些代码

编译器把页面和组件转成节点并写入包。游戏加载页面后，舞台承接输入，布局树给出节点的尺寸和位置。绘制和点击共用层叠顺序。原生端将命中的节点连同代际标识送到 C#，游戏脚本可以在捕获、目标或冒泡阶段处理事件。下一帧会复用仍然有效的网格，只上传有变化的网格。Godot 接入的位置可以从[标准版宿主](../../hosts/godot)和[.NET 绘制后端](../../hosts/godot/dotnet/GodotYioBackend.cs)进入。

| 重构范围 | 代码与约束 | 验证过的行为 |
| --- | --- | --- |
| HTML、组件和包 | 页面、组件标签和插槽内容共用一套节点转换。组件资源按定义文件解析。v59 的读写分别处理，先检查长度再分配。见[编译入口](../../crates/compiler/src/bridge.rs)、[组件展开](../../crates/compiler/src/expand.rs)、[编码](../../crates/runtime/src/asset/encode.rs)和[解码](../../crates/runtime/src/asset/decode.rs)。 | 两个 CLI 分别编译同一份完整展示游戏，输出逐字节相同。 |
| 场景树和节点寿命 | 挂接前先验证父节点、子节点和插入位置。实例化先校验结构，再分配节点。C# 按原生节点的代际跟踪对象和回调。见[树操作](../../crates/runtime/src/scene/tree.rs)、[实例化](../../crates/runtime/src/scene/instance.rs)、[子树复制和清理](../../crates/runtime/src/scene/subtree.rs)和[托管节点登记](../../bindings/dotnet/core/Projection/NodeRegistry.cs)。 | `OnConnected` 回查得到同一实例。销毁子树后，后代停止收到更新。两个同时运行的舞台各自持有自己的节点。 |
| 布局与 CSS | 两种 Godot 接口共用持久的盒布局树。层叠按树传播组件作用域、变量和继承值。见[盒布局](../../crates/core/src/box_tree.rs)、[固有尺寸](../../crates/runtime/src/layout/intrinsic.rs)和[样式层叠](../../crates/runtime/src/style/cascade.rs)。 | 同级组件的局部规则互相隔离。更改窗口比例后，换行、按钮位置和点击仍能对上。 |
| 帧、绘制与命中 | 舞台统一处理一帧的输入、更新和绘制历史。绘制与命中使用同一套层叠上下文。宿主按帧内有效长度读取资源表，按标识复用绘制对象。见[帧调度](../../crates/runtime/src/stage/frame.rs)、[层叠上下文](../../crates/runtime/src/scene/stacking.rs)、[绘制计划](../../crates/runtime/src/render/plan.rs)和[宿主对象复用](../../bindings/dotnet/core/Render/MirrorPool.cs)。 | 父框外可见的弹窗能点击。绘制样例在 1 倍和 2 倍下，静止帧均上传 0 组网格，改变一组上传 1 组，强制重建上传 9 组。重建前后的游戏截图像素差均为 0。 |
| 输入、事件与文本 | 每次按下只归属一个拖动、平移或滚动条手势。键入、粘贴和输入法提交共用 UTF-8 选区。字体由文本系统持有，纯文本和富文本共用字形度量。见[指针](../../crates/runtime/src/input/pointer.rs)、[编辑缓冲](../../crates/runtime/src/scene/control/text_buffer.rs)、[字体](../../crates/runtime/src/text/fonts.rs)、[跨语言事件](../../crates/ffi/src/event_packet.rs)和[C# 派发](../../bindings/dotnet/core/Projection/EventBus.cs)。 | 页面捕获点击后可以阻止按钮响应。一次性回调内重入只触发一次。Godot 窗口中验证了中文预编辑、提交和多行文本。 |
| 虚拟列表与动画 | 可变行高有前缀和索引，可见区与按项滚动共用坐标。补间和关键帧共用播放时间，按播放顺序送出标记。见[列表度量](../../crates/runtime/src/list/metrics.rs)和[播放时间线](../../crates/runtime/src/playback.rs)。 | 一万项列表实测复用 10 个行节点，五次点击均选中预期数据项。动画跨过中点和终点时，游戏依次收到 `start`、`half`、`end`。 |

## 沿用的实现

HTML/CSS 围栏、部分样式值模型、字形图集与距离场、基础网格和边框几何仍有旧实现。C# 的公开类型、部分资源同步和宿主接口也有沿用。原有测试和展示游戏保留了玩家操作的参照。重构中清理了修改路径上的过时注释，留下了选区、数据所有权和宿主协议等需要解释的约束。[围栏](../../crates/fence/src) · [图集](../../crates/runtime/src/text/atlas.rs) · [网格几何](../../crates/runtime/src/render/mesh.rs) · [C# 公开类型](../../bindings/dotnet/core/Public/Yio.Types.cs)

可在两个本地工作区核对来源。只统一 CRLF 和 LF，按相对路径比较整份文件，含测试文件。截至 `410223e`，当前 `crates/runtime/src` 的 95 个 Rust 文件中，79 个在旧 `crates/core/src` 有同路径文件，其中 25 个全文相同。当前 `bindings/dotnet/core` 的 20 个 C# 文件在旧 `csharp/core` 均有同路径文件，其中 11 个全文相同。文件差异同时包括改写、局部修改和新增，逐项设计决策可以用 `git log --reverse v0.1.0..410223e` 查到。

## 验收

在 Windows x64 上用 Godot 4.7.2 标准版跑背包，用 .NET 版跑 11 组宿主验收。完整展示游戏从独立游戏工作区构建，Chromium 和 Godot 各打开 22 页，使用 6 个组件。导出的 Windows 玩家程序从另一目录启动，重新遍历 22 页。背包选中「潮汐宝石」，商店结算后剩余 4170，压力页创建并跟随 500 条血条，隐藏一半后仍显示 250 条。[开发与验证命令](../../CONTRIBUTING.md) · [展示游戏断言](../../examples/showcase/ShowcaseAudit.cs) · [本轮逐页读数](../evidence/core-rewrite/showcase.json)

`cargo test --locked --workspace` 通过 1909 项，0 项失败，1 段补间用法文档示例标记为忽略。格式、全功能 Clippy 和关闭默认功能的全工作区编译均通过。基线与重构 CLI 编译出的 `showcase.pkg.bin` 的 SHA-256 同为 `f1780a81b45449250aa8db37d4214f13216199550cbff24f4c8d36b82c8b1c0c`。展示工程仍有两类围栏诊断，31 处混合绘制顺序和 3 处不支持的过渡属性。[游戏验收脚本](../../tests/consumer/showcase.py)

Windows 候选工具包继续报告兼容版本 `0.1.0`，归档文件名带源码提交 `410223e`。在安装过标签版 `v0.1.0` 的独立游戏中运行候选 CLI 的 `upgrade`，实测原生 DLL 和 C# 帧读取器均更新，5 个游戏文件校验值一致，游戏可重新构建。从 `0.1.0-alpha.19` 升级的另一份游戏保留了全部 9 个受检文件，导出后仍可拾取物品。桌面打包器导入 PNG 并构建的 8 个文件与 CLI 构建结果逐字节一致，游戏中也显示了新图。[升级读数](../evidence/journey/release.json) · [打包器读数](../evidence/desktop/desktop.json)

## 仓库清理后的 M1

截至 `489a312`，共享运行时的 94 个 Rust 源文件中，有 14 个与旧仓库同路径文件全文一致，包含 3 个测试文件。保留的实现涵盖边框和网格几何、字形距离场、光标定位以及虚拟列表的复用。共享 C# 层的 19 个文件均有改动，公开枚举、值类型和部分控件映射仍沿用。文件对照仅统一换行符，局部改动和注释也计入差异。

清理移除了没有生产者的行内图片排序、重复字体和只供已退役测试读取的二进制样本。Godot 通过同一份字体跑排版回归，图集同步覆盖了 37 页和中途失败重试。两种倍率下，增量绘制均与整帧重建逐像素一致。游戏升级会清除退役的事件脚本和 UID，同时保留游戏方放在插件旁边的文件。[字体同步](../../bindings/dotnet/core/Render/FontAtlasSync.cs) · [独立游戏升级验收](../../tests/consumer/release.py)

Windows x64 使用 Godot 4.7.2 验证了标准版背包交互、11 个 .NET 场景、桌面打包器、浏览器和 22 页展示工程。导出的游戏再次通过了展示页和商店断言。Rust 工作区通过 1908 项测试，1 段文档示例标记为忽略。格式、全功能 Clippy 和关闭默认功能的工作区编译均通过。
