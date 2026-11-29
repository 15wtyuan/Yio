# Yio M2 代码审查报告

| | |
| --- | --- |
| 审查锚点 | 提交 `d4b7a4b`（审查开始时的 HEAD） |
| 初稿生成时 HEAD | `a9db1b3`，较原审查锚点前进 72 个提交 |
| 本次复核基线 | Android 0.2.0（6）产品源码 `a9db1b3`，交付记录 `e20cfac`。交接前另核 `5ccc9f0` 的标本馆改版，三个提交的 `crates/`、`bindings/`、`hosts/` 相同。下文区分版本 6 的归档编号和新版目录入口。 |
| 审查日期 | 2026-11-29 |
| 原审范围 | 原锚点的全部 git 跟踪文件（919 个），原审对 `docs/evidence` 只查引用关系。本次另查版本 6 的实测归档。 |
| 原审方式 | 21 位只读审查员分模块审查，初稿作者对照源码或重跑锚点探针。本次独立复核的输入和范围见第 1.4、3.1 节。 |
| 改动 | 复核只更新本报告。产品修复和回归用例由后续提交交付。 |

原审源码行号基于 `d4b7a4b`。第 3.1 节与「本次实测」「本次读码」使用 `e20cfac` 的产品代码，交接时另核 `5ccc9f0` 的目录与用例变化。查代码优先按函数名定位。

**证据等级**：

- 【实测】原审作者在 `d4b7a4b` 的导出源码上重跑探针得到。
- 【读码】原审作者对照源码确认。
- 【审查员实测】原审的分模块审查员测得，初稿作者未重跑。
- 【读码·未复核】仅审查员的读码结论。
- 【本次实测】在复核基线上重新编译运行，或用版本 6 CLI、Chromium 158 实际取值。浏览器读取同版预览基础样式与控件脚本。原生画面相关数据来自编译后的页面、舞台输入、布局和绘制用的字形，未标为新一轮 Godot 或 Android 整机验收。
- 【本次读码】核到具体的生产调用链。表中保留原审查证据等级的 P1–P3 项仍应先做最小回归。设备表现、耗时和容量外推单独标明。

## 0. 摘要

1. **建议将第 3.1 节的七组问题列为下一次出包的阻断项。** 六组保留了原问题的主要结论。第 5 组的整数方向键已修复，仍能从 SDK 修改上界时改坏当前值，小数步进还会显示多余数字。第 7 组包含两端一致地把选中面板藏掉的情形，属于控件约束漏检。
2. **版本 6 已关闭上轮的三组阻断。** 图片尺寸、作者属性选择器和只读数字框都有浏览器、Godot 与 Android 记录。779 个登记项对应验收入口，不能由此推断每种取值、嵌套及操作组合都已验证。本报告复现的是另一组输入。[版本 6 的逐项结果](../evidence/m2-museum/coverage-followup/README.md)
3. 接下来优先修会影响普通游戏代码的 P1。行内优先级、滑块初值、动态插入的浏览器控件，以及行内和规则放过非法 CSS 值，都有可重现案例。Godot 桌面剪切有丢失所选文字的风险，应补真实剪贴板往返。第 3.2 节列了各自的取证范围。
4. Android 专项有一条独立的验收脚本错误。`--compositing` 用数组末项代表「切换组合滤镜」，新增色卡步骤后会在解释预期色值时失败。可先修这条脚本，使产品修正能在设备上复验。70 页导航通过也应继续保留为独立证据。
5. 历史归档记载版本 6 的 Rust 工作区 1,959 项测试通过。本次另跑第 3 节的定向用例，完整产品验收仍应在修正后的提交上执行。[已归档的工程验收](../evidence/m2-museum/coverage-followup/README.md)
6. 第 2 节保留原审查的清理调查。公开 ABI 的消费者、字体和图片的独立分发用途、工作树内草稿，以及交付物备份均须分别核对。产品修正可独立进行。

## 1. 范围与方法

### 1.1 审查期间仓库的变化

初稿编写期间 HEAD 从 `d4b7a4b` 变为 `a9db1b3`。本次复核按以下三个时间点阅读记录。

- 原始发现及第 2 节的静态盘点以 `d4b7a4b` 为锚点。
- 第 3.1 节在版本 6 产品代码上重验全部七组，交接时的目录改版未修改相关核心。
- 第 5 节记录各次已交付的修复、仍待验证的边界和最新目录入口。

### 1.2 基线验证

| 快照 | 格式 | clippy | 无默认特性 | 测试 |
| --- | --- | --- | --- | --- |
| `d4b7a4b` | 通过 | 通过 | 通过 | 1952 通过，0 失败 |
| `d0826ab`（原审当时的工作区，含 9 项未提交改动） | 通过 | 通过 | 通过 | 1958 通过，0 失败 |
| `a9db1b3`（版本 6 产品，来自交付归档） | 通过 | 通过 | 通过 | 1959 通过，另有独立消费者测试。本次重验采用第 3.1 节的定向样本。 |

### 1.3 审查分工

| 范围 | 审查员 | 回报 |
| --- | --- | --- |
| runtime：scene / controls / tween | 1 | 完整 |
| runtime：stage / input / scroll / hit | 1 | 完整 |
| runtime：style 与 crates/core | 1 | 完整 |
| runtime：layout 与 text | 1 | 完整 |
| runtime：render / list / asset | 1 | 完整 |
| fence：schema 与 CSS 值（逐属性契约） | 1 | 完整 |
| fence：流水线与结构检查 | 1 | 完整 |
| HTML 属性 / role / 标签契约 | 1 | 完整 |
| compiler 与 project | 1 | 完整 |
| ffi 与 C ABI | 1 | 完整 |
| cli 与预览模板 | 1 | 完整 |
| 浏览器预览与运行时一致性 | 1 | 完整 |
| bindings/dotnet | 1 | 完整 |
| hosts/godot 与标准版 Godot 路径 | 1 | 完整 |
| 页面包解码器健壮性（fuzz） | 1 | 完整 |
| examples：museum | 1 | 完整 |
| examples：showcase 与 inventory | 1 | 完整 |
| tests/consumer、tools 与 CI 脚本 | 1 | 完整 |
| 文档 / CI / 配置一致性 | 1 | 完整 |
| Rust 死代码系统扫描 | 1 | 完整 |
| 废弃文件与无引用资源 | 1 | 完整 |

### 1.4 实证手段

原审对 `d4b7a4b` 导出源码并从独立 Cargo 工程调用公开接口。本次将功能探针指向复核基线的核心、围栏及编译器，另以实际页面包调用舞台与 C ABI，并用同款字体和预览控件脚本在 Chromium 取参照值。第 3.1 节列出普通 HTML 与 SDK 操作的修前读数，附录 C 记录探针范围。

`5ccc9f0` 将原来 39 个入口和 31 张详情整理为 70 个直接入口（62 件功能标本、8 项工程验收）。修代码时用新目录，查版本 6 的设备画面时用旧编号。图片尺寸 `P02_sizes → P07`，属性选择器 `S02_attributes → S04`，布局轴 `L02_axes → L07`，数字输入仍是 `I03`。

## 2. 清理清单

### 2.1 本地构建目录与工作树（原锚点盘点）

以下磁盘大小、工作树和分支计数来自原锚点，只供定位。`target/` 在工作区内，受 Git 忽略。清理应单独排期，避免影响正在验收的预览、其他会话及签名材料。

| 项 | 现状 | 做法 |
| --- | --- | --- |
| `target/` | 原锚点约 168 GB，包含构建目录、工作树、原始证据和交付物 | 版本 6 的 APK 和完整证据 ZIP 都在 `target/m2-delivery/`，同目录还放着与 APK 同源的桌面项目。归档时对照[两份 SHA-256](../evidence/m2-museum/coverage-followup/SHA256SUMS)，并保护历史版本与仍在用的本地签名密钥。 |
| worktree | 原审查将 11 个目录列为清理候选，包括 `m2-android/`、`m2-handset/` 和 `m2-style-check/` 下的历史验收检出 | 先用 `git worktree list --porcelain` 核对实际路径、当前修改和使用情况。确认已归档、空闲后再移除对应工作树。 |
| worktree（需确认） | 7 个有未提交内容：`m2-adaptation`、`m2-compositing`、`m2-filter`、`m2-input-verify`、`m2-keyframe`、`m2-modal`、`m2-style-work`。共 212 个未提交文件，其中 142 个与 main 历史上某个版本逐字节相同，其余 70 个约 1,100 行不在 main 里 | 逐个确认草稿是否还有价值 |
| 本地分支 | 原审查在若干分支找到与 main 标题相同的提交 | 按祖先关系或补丁内容核对，另查关联工作树，提交标题相同不足以证明分支可删。 |
| `.tools/` | 原锚点的 SDK、NDK 及下载缓存占用约 13 GB | 按当前导出脚本和各历史构建的复现需要，辨明仍使用的版本，再单独整理缓存。 |
| 推送目标 | 复核基线的本地 `main` 跟踪 `origin/main`，M2 评审走 `codex/m2` | 需要同步时显式指定已约定的评审分支。变更本地 `main` 的上游和推进远端 `main` 属于独立的发布决定。 |

### 2.2 仓库内的清理候选

**原锚点未查到直接链接的证据文件**（约 1.1 MiB）。归档和验收脚本也可能按约定文件名读取，删除前须核对清单、脚本及对应版本。

- `docs/evidence/m2-android/` 根目录 6 个：`E04-resumed.png`、`E05-profile.png`、`H03-tinted.png`、`H03.json`、`engineering.json`、`normal-line-height.json`。同目录的 `android.json`、`S02-selected.png`、`P04-filled.png` 有引用，须保留。
- `docs/evidence/m2-android/final/` 下 11 张 PNG。`I02-handset-version2.png` 有引用，须保留。
- `docs/evidence/m2-museum/` 根目录 6 张 PNG：`browser-` 与 `godot-` 各自的 `I07-1`、`P04-filled`、`catalog-search`。

**原锚点的相同文件**（24 组，约 1.3 MiB）。两个独立示例各自复制后都要能打包。测试基准和被测资源分别保存也能防止同时改错。以下按用途判断。

- `docs/evidence/m2-engineering/` 的 9 张 PNG 与 `docs/evidence/` 根目录、`journey/`、`desktop/` 下的同名文件重复。
- `examples/museum/ui/fonts/DejaVuSans.ttf` 与 `examples/showcase/ui/res/fonts/` 下的相同（739 KiB）。
- `examples/museum/ui/reference/` 的 `amber.png`、`moss.png`、`sky.png` 与 `tests/consumer/assets/` 的相同。
- `m2-android/handset/` 下 4 对「不同操作、同一张图」是合法证据（`observations.json` 自己登记了相同的帧哈希），不算错误，可只存一份并互相引用。

**名实不符**：`docs/evidence/m2-android/final/` 的标题是「Android 0.2.0（2）历史验收」，实为版本 2 的记录。改名 `v2/` 只需改 3 处链接（`android-export.md:58`、`v3/README.md:3`、`v3/handset.json:7`）。

**死代码**：

- CSS 类（showcase）：`.clock-row`、`.label-strong`、`.stat-row`、`.stat-label`、`.stat-val`、`.sw-api-row`。
- JS：`crates/cli/templates/preview/lib/controls.js:470` 的 `cssEsc()`，`fill.js:16` 导出的 `pageDir()`。
- C#：`GodotYioBackend.DumpMirrorState()`、`GodotInputCollector.CurrentModifiers()`、`NodeRegistry.DirtyStyleCount` 与 `DirtyTransformCount`。
- 整个文件：`examples/showcase/ui/design-systems/tokens.css`。`ART.md:3` 和 `README.md:26` 称「页面共用」，实际没有页面引用，32 个变量无一使用。
- `examples/showcase/ui/res/fonts/FONT_LICENSE.txt` 末 16 行引用了不存在的 `v0-skeleton-design.md`。

**配置**：

- 以 CRLF 入库：`crates/cli/src/server.rs`、`hosts/godot/dotnet/GodotMaterialCache.cs`（均来自 `eedbe88`），另有 3 个 `final/*.log`。另有 170 个文件索引为 LF、工作区为 CRLF。
- 带 BOM：`docs/design/fence.md`、showcase 的 `home.html` 与 `lab.html`。
- `.editorconfig` 与实际不符：规则是 4 空格，7 个 CSS、30 个 JS、45 个 HTML 用 2 空格；规则说 JSON 用 2 空格，96 个 JSON 用 4 空格。
- 仓库根 `debug.log` 可以精确忽略。`bin/`、`obj/` 应限定为实际生成目录。`.uid`、`.csproj` 和 `.sln` 可能是 Godot 资源标识或项目输入，仓库已跟踪 `crates/cli/templates/game.sln`，不宜全局屏蔽这些后缀。

**测试入口（本次读码）**。[工程验收说明](../../tools/catalog/README.md) 已直接调用 `museum_host.py`。版本 6 索引列有 C03、H01、H02、E02Cache、E04、E05 的宿主结果；这些脚本和 Audit 场景须保留。尚缺的是托管宿主在常规 CI 中的执行入口。[专项结果索引](../evidence/m2-museum/coverage-followup/desktop.json)

**索引**。`coverage-audit` 表是版本 4 发现问题时的快照。版本 6 对 779 个不同的登记项记录了主归属及验法；作者和运行时表有重叠，不能把行数直接相加。改活动目录时运行 `tools/catalog/check.py`，保留历史记录的版本标识。[现行覆盖表说明](../evidence/m2-museum/coverage-followup/README.md)

### 2.3 Rust 死代码

原审查扫描了 206 个 `.rs`、524 个 pub 方法、816 个 pub 字段、508 个枚举变体和 187 个 FFI 导出。以下是当时工具未找到调用的候选，扫描局限见附录 A。公开 API、跨 crate 测试、托管绑定及包格式字段均应逐项确认消费者。

**只有定义、全工作区零引用**：

| 位置 | 符号 |
| --- | --- |
| `runtime/src/stage.rs:609`、`:893-952` | `Stage::tween_builder` 连同 `TweenBuilder`，约 65 行，唯一提及是它自己标了 `ignore` 的文档示例 |
| `runtime/src/stage.rs:887` | `Stage::render_json` |
| `runtime/src/scene/node.rs:181`、`:811` | `NodeKind::has_children`、`Scene::key_for` |
| `runtime/src/scene/node.rs:523`、`:588`，`scroll.rs:120`，`tween.rs:484` | `ControlTable`、`RoleTable`、`ScrollTable`、`TweenManager` 的 `clear` |
| `runtime/src/input/pointer.rs:520` | `PointerState::last_pos` |
| `runtime/src/style/resolved.rs:343`，`style/mapping.rs:14` | `ViewportStyle::is_empty`、`parse_length` |
| `runtime/src/text/fonts.rs:9`，`text/rich.rs:133-150`，`tween.rs:152` | `Font::from_path`、`RichFragment`、`RichBaseStyle`、`Ease::try_from` |
| `fence/src/ir.rs:90` | `IrTree::element_mut` |
| `fence/src/inline_context_check.rs:12-22`、`paint_order_check.rs:50-59`、`rich_text_classify.rs:32-41` | 三个非 display 版的包装函数，生产走 pipeline 里的 `*_with_display` |

**枚举变体候选**。原锚点列出 `NoteKind::Note`、`Related`、`CssValueParser::FourSidedMargin` 与 `BackgroundClipText`。`eea833d` 已产生 `UnregisteredCustomElement` 带码诊断，此变体从清理候选中移除。[诊断注册与实测](../../tools/catalog/README.md)

**原扫描在 187 个 FFI 导出中列出 29 个仓内缺少生产调用样本的入口**（15 个未查到调用，14 个只查到 FFI 测试）。这里统计的是仓内可见调用；外部游戏、宿主或 ABI 保留入口须另核。

- 15 个零调用：`yio_stage_kill_tween`、`yio_stage_clear_anim`、`yio_stage_clear_anim_prop`、`yio_stage_remove_touch_monitor`、`yio_hit_test_rich`、`yio_host_set_fallback_families`、`yio_host_font_atlas_dirty_pages`、`yio_host_font_atlas_page`、`yio_host_font_atlas_clear_dirty`、`yio_stage_get_node_sort_key`、`yio_stage_get_node_visible`、`yio_stage_get_node_opacity`、`yio_stage_get_node_classes`、`yio_stage_clear_content_size_override`、`yio_shutdown`。
- 14 个只被 ffi 自己的单测调用：整个 `host.rs` 的 `yio_host_new`、`yio_host_free`、`yio_host_register_font`、`yio_host_load_package`、`yio_host_set_image_sizes`，以及 `yio_stage_borrow_events`（连带 `LegacyEvent` 打包）、`yio_register_clipboard`、`yio_make_test_pkg`、`yio_version`、`yio_stage_find_node_by_id`、`yio_stage_set_reuse_key`、`yio_stage_set_content_size`、`yio_stage_set_dropdown_open`、`yio_stage_commit_composition`。
原审查另列 4 个只有托管侧包装可达的入口，需查公开调用契约，尤其是 `UIContext.Pick` 与 `Node.Blur`。

- `yio_stage_blur`、`yio_stage_hit_test`、`yio_stage_dump_tree` 均有托管侧调用。
- `yio_stage_new_bound` 只有一个无人调用的 4 参构造函数会调。

如单独决定收缩 ABI，应列明替代接口、升级影响，重新生成 csbindgen 绑定并跑外部消费者测试。此次代码修复不以删导出为前提。

**字段候选。** 原锚点列出 `value_lock`、`dirty_mesh`、`dirty_text`、`ListState.dirty`、`CachedNodeBuild.back_pairs`、`AttrSpec.required` 和 `Blueprint.src_key`。`ResolvedStyle.selection_color` 已核实会在文本框有选区时用于绘制选中文字，应保留。[选区渲染](../../crates/runtime/src/render/mod.rs)

**仓内主要由测试调用的 pub 项**（原扫描约 45 项）。调整可见性前检查独立 crate 的使用和实际生产入口的等价覆盖。`#[cfg(test)]` 只在被测 crate 自身生效。

- runtime：`Scene::build`（62 处）、`PointerState::process`（166 处）、`build_render_nodes`（93 处）、`create_node_from_template`（88 处）、`FontTable::new`、`FontStack::single`、`RichRun::text`、`merge_meshes`、`reorder_for_batching`、`assign_sort_keys`、`compute_visible_range`、`take_pending_binds`、`kind_to_html_tag`、`ALL_NODE_KINDS`、`display_value`、`filter_number_field_text`、`sanitize_value`、`text_nav_context`、`find_child_by_role`、`parse_transform`、`effect_sig`、`decode_distance`、`solve_rebuild` 等。
- compiler：`bridge()`（`bridge.rs:16`，生产走 `bridge_with_components`，而 `bridge.rs` 里十余个单测断言的正是这条死路径）、`pack_components`、`pack_components_with_registry`、`ComponentRegistry::from_sources`。

**零引用常量**：`MOD_ALT`、`EVT_SCROLL_CHANGED`（C# 侧有镜像值）、`ROLE_OPTION`、`ROLE_TREE`、`ROLE_TREEITEM`、`TextDecoLines::LINE_THROUGH` 与 `OVERLINE`。`BlendMode` 只有 `Normal` 一个变体。

### 2.4 依赖与配置

- compiler 的 `taffy` 只在 `bridge.rs:647` 的一条测试断言里用到，应移到 `[dev-dependencies]`。
- `yio_core` 这个别名在 fence、compiler、ffi 里指向 `yio-runtime`（分别 101、52、186 处），在 runtime、cli、godot 里指向真正的 `yio-core`（1、5、1 处）。cli 同时还有 4 处 `yio_runtime::`。
- compiler、fence、ffi、runtime 写死 `edition = "2021"`，workspace 是 2024。唯一能找到的 2021 依赖是 `NodeId::gen`（`scene/node.rs:47`，`gen` 在 2024 是保留字）。
- taffy 的特性各 crate 不统一，建议提升到 `[workspace.dependencies]`。
- crate 级 `#![allow(...)]` 两处，各压掉 6 种 clippy 检查（`runtime/src/lib.rs:3-10`、`ffi/src/lib.rs:3-10`）。静态计数：runtime 的 `too_many_arguments` 至少 22 处、`neg_cmp_op_on_partial_ord` 至少 8 处；ffi 的 `not_unsafe_ptr_arg_deref` 至少 72 处。其余 7 种静态计数为 0。建议换成逐项 `#[expect]`。
- `tests/font_fixtures.rs` 用 `#[path = "../../../tests/font_fixtures.rs"]` 越过包根引入，硬依赖 `examples/showcase` 的两个字体。建议做成 dev 依赖的 testkit。
- `crates/core` 与 `crates/project` 没有任何单元测试。

### 2.5 需要决策的身份问题

**标准版 Godot 路径**（README 快速上手和 CI 的 `test-consumer.ps1` 用的那条）：

- 它是 M1 遗留的独立方言，不是围栏的轻量实现。只认 `div/span/button` 和 11 个 CSS 属性，画不出图片，不经过 `yio-fence`。
- 约 1,240 行产品代码重复了别处已有的概念（选择器级联 356 行、HTML/CSS 解析 441 行、文本度量与命中 145 行、资源加载 104 行），两条路径只共享 `box_tree.rs` 的 120 行。
- 实现本身没有发现严重缺陷。
- 对围栏页面执行单页 `yio build` 会产出它读不了的描述符（见 3.2）。
- 原锚点关于图集逐出的质疑针对标准版 Godot 的 lite 舞台。版本 6 的 .NET 标本馆另有真实资源链路，E02Cache 在运行中的场景分批隐藏并重新显示贴图，实测两张图集页驻留数 `2 → 2 → 2 → 1 → 0 → 1 → 2`。不能由 lite 调用点推翻这一验收。[E02 缓存专项](../evidence/m2-engineering/E02Cache.json)

| 去向 | 代价 | 得失 |
| --- | --- | --- |
| 保留并明确为 lite 层（审查员建议） | 约 50–100 行：对 lite 消费不了的页面给出构建期诊断，去掉或限定 `previous` 回退，文档写明能力子集 | 保住无 .NET 的入口和 CI 里唯一的 Godot 自动化 |
| 收敛到运行时 | 2.5–3.5k 行 Rust 加等量测试 | 围栏成为唯一方言；C# 与 Rust 两套宿主后端并存 |
| 退役 | 省约 1.7k 行 | 失去无 .NET 入口，CI 失去 Godot 自动化，README 要重写 |

**`examples/showcase`**：文档当它是用户示例，CI 却把它的字体当测试夹具（Rust 测试用 `include_bytes!` 硬依赖其中两个）。整个示例只被不在 CI 的 `tests/consumer/showcase.py` 消费。建议把字体迁到 `tests/fixtures/`，让夹具与示例解耦。`LXGWWenKai.ttf` 24.4 MiB，可子集化。

**`examples/inventory`**：改任何 id 或颜色都会挂 CI（`tools/test-consumer.ps1:43-57`、`:112`），示例目录里没有说明这层耦合。

## 3. 缺陷

### 3.1 P0 · 本次复核与修复判据

以下七组均在当前产品源码上重新验证。布局参照使用 Chromium 158、16 px DejaVu Sans。原生端把普通 HTML 打成页面包，创建舞台并投递输入，再读取绘制与控件实际使用的数据。两项布局另跑了原报告的独立探针。

| 编号 | 当前可复现的输入与结果 | 修完怎样验 |
| --- | --- | --- |
| 1 · 隐藏溢出 | 100 × 100 px 的容器内有 200 px 高的内容，设 `overflow-y:hidden`。在右缘 x=96 将鼠标从 y=25 拖到 65，Chromium 的 `scrollTop` 保持 0，原生舞台从 0 滚到 80。命中到的握把宽 8 px，绘制侧已将它隐藏。[命中](../../crates/runtime/src/hit.rs) · [绘制](../../crates/runtime/src/render/mod.rs) | 对横、纵轴分别拖动。隐藏轴不移动也不截走下层点击，可见的 `scroll` 及有溢出的 `auto` 握把能正常拖动。命中和绘制使用一致的逐轴可见条件。 |
| 2 · flex 最小内容宽度 | 300 px 的横向 flex 行，左侧有可换行的标题和副标题，右侧为宽 100 px 的普通 flex 子项。浏览器实测两项宽 **257.84 / 42.16 px**，原生为 **611.68 / 0 px**，标题保持一行。给左项写 `min-width:0` 后原生得到 257.85 / 42.15。[文本测量](../../crates/runtime/src/layout/intrinsic.rs) | 用相同字体和标题比较默认最小宽度，以及显式 `min-width:0`。再用 `flex-shrink:0` 验收尺寸固定的按钮。宽度 100 px 本身仍允许默认收缩。 |
| 3 · 自适应文本对齐 | 300 px 宽的纵向 flex 容器设 `align-items:center`，子项文字为 `Right`，设 `text-align:right`。两端的文字盒都约 42.13 px。浏览器文字起点相对盒左边为 0，原生首字形相对盒左边为 **257.87 px**。居中提示框也复现，约 51.95 px 宽的盒内首字形偏移 124.02 px。[测量结果的保存](../../crates/runtime/src/layout/intrinsic.rs) | 对齐按最终文字盒宽度计算。分别检查居中和右对齐、自适应和显式宽度、连续两次布局的字形位置。仅核对盒子的矩形抓不到这个问题。 |
| 4 · 边框简写 | 设文字色 `#001122`。合法的 `border:2px solid rgb(255, 0, 0)` 在浏览器是红边，原生丢掉边框色并回退到文字色，围栏零诊断。`#ff0000` 对照组正确。`red` 在现行围栏外，`banana` 是非法值，两者写进简写也零诊断。[值校验](../../crates/fence/src/value_check.rs) · [现行颜色范围](../design/fence.md) | 合法的带空格函数色用长属性、四边简写及单边简写均画出相同颜色。非法颜色、非法线型和多余记号在行内及样式表的 `check`、`build` 均定位到声明并拒绝。 |
| 5 · 数字框步进与边界 | 初值 5、不写 `aria-valuemin`。步长 1 时从键盘按两次 ↑ 得 6、7。公开 SDK 单独设置 `Step` 保持 5，随后设 `Max=100`，步长 1 时由 5 变 **0**，步长 0.1 时由 5 变 **100**。另有可见的小数差异，步长 0.1 连按两次 ↑，浏览器显示 `5.2`，原生显示 `5.2000003`。[方向键的量化](../../crates/runtime/src/scene/control/edit.rs) · [宿主边界重算](../../crates/ffi/src/controls.rs) | 当前值已在新边界内且落在步点上时保持 5。测试有限下界与缺省下界、整数与小数步长、改变 Min/Max/Step，以及编辑中的临时文本。按键、SDK 和两端可见文本分别断言。`renumber_edit_value` 的实际调用者是设置 Min/Max 的入口。 |
| 6 · 裸文本被 `span` 命中 | 蓝色段落里写 `Bare <span>Span</span> Tail`，样式表给 `span` 设红色。Chromium 仅将中间的词染红，原生绘制用的字形串 `Bare Span Tail` 整段为红色。原报告仅测到样式匹配，本次已读到排版后的颜色。[标签匹配](../../crates/runtime/src/style/dynamic.rs) · [文字段生成](../../crates/runtime/src/text/rich_compile.rs) | 断言三段颜色为蓝、红、蓝。覆盖直接裸文本、嵌套 `span` 和父元素继承，同时保留显式元素、链接和带角色元素的正确匹配。 |
| 7 · 页签面板显隐 | 页签选择第二项时，为两块面板都写 `.panel{display:none}`，或只给第二块加 `hidden`，围栏都通过，原生切换后两块均不可见。浏览器的同版控件也无法显示带这些约束的选中面板。另测 `hidden` 被作者显式 `display:flex` 覆盖时，选中面板可以显示。[围栏](../../crates/fence/src/control_structure_check.rs) · [运行时](../../crates/runtime/src/scene/control/visuals.rs) · [预览](../../crates/cli/templates/preview/lib/controls.js) | 对作者无条件藏住活动面板的写法给出可定位的诊断，保留显式覆盖后能正常显示的合法写法。正向对照再验首帧及双向切换。本次在无额外隐藏、未声明初选的最小页上，Chromium 首帧只显示第一块，原生首帧两块均显示，切换后才只显示第二块。 |

第 2 项的标题为 `A fairly long title that should wrap onto several lines when the row is narrow`，副标题为 `Subtitle line`，右项为 `OK`。第 7 项用带两个直接 `button[role=tab]` 的横向 `div[role=tablist]`，各按钮的 `aria-controls` 指向同作用域的兄弟面板。上述用例可直接加到现有围栏、原生舞台或跨端回归中，修复后应保留会区分修前和修后结果的断言。

### 3.2 P1

第 3.1 节后的表保留原审查记录。标注「本次实测」的行可以直接据此写回归；标注「本次读码」的行应覆盖生产调用路径。仅有旧探针或设备推断的项，在目标版本取得可重复的结果后再改契约、调性能或扩大围栏。

#### 围栏与运行时

| 现象 | 位置 | 证据 |
| --- | --- | --- |
| 滑块省略 `aria-valuenow`：含 `fill`、`thumb` 与样式的页面仍能构建，原生实例无 Slider 控件状态。相同宽 100 px 的浏览器滑块点击 x=33 可写回 33。补上 `aria-valuenow="0"` 后原生才生成初值 0。统一缺省值或按围栏对缺必填值报错。 | [编译初值](../../crates/compiler/src/bridge.rs) · [预览](../../crates/cli/templates/preview/lib/controls.js) | 本次实测 |
| `font-weight:bold` 与 `font-weight:abc` 两条围栏路径均无诊断。原生把 `bold` 画作 400，数字对照 `700` 得 700。按当前支持值验证关键字，对无效值报错。`bolder`、`lighter` 的支持范围需单独定。 | `style/mapping.rs`、`fence/src/value_check.rs` | 本次实测（列举的两种写法及数字对照） |
| `flex-grow:50%` 在行内和样式表均无诊断。原审另测 `flex-shrink`、`aspect-ratio` 的非法数值。各属性需按自己的数值域校验，保留合法的零值。 | `fence/src/value_check.rs`、`runtime/src/style/mapping.rs` | 本次实测 `flex-grow`，其余见原审 |
| `width:-10px` 和 `gap:-4px` 行内与规则均无诊断。原审另指出有限性校验缺失。逐属性区分宽、高、间隔与允许为负的边距、位移。 | `fence/src/value_check.rs` | 本次实测负宽、负间隔 |
| 颜色：裸十六进制 `color: cafe`、`rgb(nan, 0, 0)` 通过 | `style/mapping.rs:402`、`:434` | 实测 |
| 行内声明会输给普通类规则。`.r{flex-grow:1;border-radius:3px}` 叠加 `style="flex-grow:4;border-radius:12px"` 后，原生仍取类值。增加正反用例，同时确保状态规则撤销后恢复正确的级联值。原审的完整属性清单应逐项复测。 | `style/cascade.rs`、`style/dynamic.rs` | 本次实测 |
| `background-color:transparent` 和 `gap:8px 16px` 在行内与样式表都被拒绝。现行颜色约定已写明背景清色用 `rgba(0,0,0,0)` 或 `#00000000`。双值 gap 是否纳入围栏可单独讨论。两项都已有明确构建错误。 | [围栏值域](../design/fence.md) | 本次实测，移作范围决策 |
| 类型选择器大小写及匿名文本匹配需分别验证。作者有显式 role 时，现编译器会把原 HTML 标签入包，匹配器优先读 `custom_tag`。`DIV` 与匿名文本有各自的回归用例需求，第 3.1 节第 6 项已验证后者。 | `fence/src/css_rules.rs`、`compiler/src/bridge.rs`、`style/dynamic.rs` | 原审实测大小写，本次读码核对角色标签分支 |
| 未闭合的 `@media` 块整段静默吞掉，零诊断 | `fence/src/css_rules.rs:465` | 审查员实测 |
| 投影内容按宿主而不是按 slot 的真实父级校验：链接和 `<br>` 被误拦，块容器里的 `button` 与行内块混排被漏放 | `fence/src/inline_context_check.rs:71`、`rich_text_classify.rs:151` | 审查员实测 |
| `<body>`、`<html>` 的属性和选择器被静默丢弃，预览里生效 | `fence/src/tree_builder.rs:251` | 审查员实测 |
| `<div/>` 被当作自闭合，后续内容成了兄弟而非子节点 | `fence/src/tree_builder.rs:274` | 审查员实测 |
| 带 UTF-8 BOM 的组件文件让流水线切错 `<style>` 文本，丢一条规则并报位置错误的诊断 | `fence/src/tree_builder.rs:371`、`pipeline.rs:37`、`compiler/src/expand.rs:228` | 审查员实测 |
| `FenceMixedPaintOrder` 的修复建议会改变绘制顺序：照着补 `position:relative; z-index:0` 后刻度被盖住 | `fence/src/paint_order_check.rs:123` | 审查员实测 |
| radio 缺 `data-name` 时全场景归为一组 | `scene/control/pointer.rs:312` | 读码 |
| `<option>` 缺 `value` 时回落文本不去空白，`SelectedValue` 得到带换行缩进的串 | `scene/control/dropdown.rs:48` | 审查员实测 |
| combobox 的值槽没有直接文本子节点时，游戏里不显示选中值 | `scene/control/visuals.rs:232` | 审查员实测 |

围栏 CSS 侧的逐属性对照（放行但运行时兜底、拒绝但运行时能兑现、两端语义不同三张清单）见附录 D。

#### 布局与文字

| 现象 | 位置 | 证据 |
| --- | --- | --- |
| 文本光标和点击命中按 advance 累加，与排版坐标脱节：设 `letter-spacing: 3px` 后偏 15px，居中文本点首字母返回末尾偏移 | `scene/text_cursor.rs:51`、`:84` | 审查员实测 |
| 富文本字号被截成整数，`13.5px` 排成 `13px`。围栏把只含行内子节点的块都判为富文本，页面正文全部受影响 | `text/rich_compile.rs:90` | 审查员实测 |
| 行尾空格与行尾字距计入行宽 | `text/layout.rs:611` | 审查员实测 |
| 纯文本与富文本两套换行，同一段文字断行不同 | `text/layout.rs:730` | 审查员实测 |

#### 输入、滚动与绘制

| 现象 | 位置 | 证据 |
| --- | --- | --- |
| 惯性速度没有时间窗，起拖时不清零：触摸「拖后停顿再抬」会误触发翻页 | `input/pointer.rs:389` | 读码·未复核 |
| 拖动握把不打断进行中的滚动补间，要等动画结束才生效 | `input/pointer.rs:160` | 读码·未复核 |
| 握把几何绕过世界变换与裁剪，变换祖先下的滚动容器握把画错位置 | `scroll.rs:456` | 读码·未复核 |
| 合批重排用的是变换前的矩形，带 `translate` 的行层序与命中不一致 | `render/batch.rs:57` | 读码 |
| 离场行钉住位置时把文档坐标当作 `left/top`，列表在非原点定位祖先里会跳位 | `list/exit.rs:16` | 读码 |
| 宿主传入的 NaN 会永久毒化滚动位置，只能靠显式 `set_scroll_pos` 救回 | `stage.rs:228`、`scroll.rs:152` | 读码·未复核 |

#### 页面包

| 现象 | 位置 | 证据 |
| --- | --- | --- |
| 原审报告深层组件可能在布局时耗尽栈。应在编译、装载和实例化边界一致限制结构深度，并在超限时返回稳定诊断。具体阈值随构建和平台而变。 | `scene/instance.rs`、布局入口 | 原审实测，本次未重跑压力测试 |
| 原审观察到同一裁剪上下文的合批重排在行数增长时成本急升。先在有代表性的游戏负载上记录重排耗时，并验证优化前后绘制顺序一致。 | `render/batch.rs` | 原审实测，跨设备性能未核 |
| 原审观察到解码产物的内存开销可显著超过包体。建议限制累计解码开销并报告资源限制诊断。原报告列出的更大内存数字是外推。 | `asset/decode.rs` | 原审实测及外推，本次未重跑压力测试 |

字节级畸形输入本身是稳的：280 万个突变输入，0 panic、0 超时。

#### C# 绑定与宿主

| 现象 | 位置 | 证据 |
| --- | --- | --- |
| 逻辑回调和 `BindItem` 的异常只写 `Debug.WriteLine`，发行版被编译掉，脚本出错后静默失效 | `Yio.Nodes.cs:3642` | 读码 |
| 托管注册默认字体时忽略原生返回码，启动器也会跳过读不到的字体。应报告字体名、来源和失败原因。整屏表现取决于是否另有可用字体及是否已有有效帧。 | `bindings/dotnet/core/Host/YioHost.cs`、`core/Boot/YioBootstrapper.cs` | 本次读码 |
| 行内样式被原生拒绝时，托管侧仍缓存并回读「已写入」：`FlexWrap.WrapReverse`（围栏明确拒绝）、`Gap = Length.Pct`、NaN | `StyleMirror.cs:18` | 读码 |
| .NET Godot 宿主查不到系统剪贴板回调注册。缺回调时 `HostClipboard` 读空、写入无效果，而剪切路径仍会删除选区。验收应从游戏剪切到系统再粘贴回来，并覆盖失败时选区内容保留。 | [FFI 剪贴板](../../crates/ffi/src/clipboard.rs) · [按键处理](../../crates/runtime/src/input.rs) | 本次读码，未操作系统剪贴板 |
| `SetVar("--x", "")` 必抛误导性的「stale node」：空字符串经 C# `fixed` 成了空指针。`*_class` 三个导出不判空直接 `from_raw_parts` | `ffi/src/style_sheet.rs:104`、`node_setters.rs:363` | 读码 |
| 宿主可投递合成悬停。纯触屏设备是否会在没有鼠标输入时持续使左上角控件进入 hover，须用真实事件和样式读数核对。 | `GodotInputCollector.cs` | 设备影响待实测 |
| `FrameBlob.IsValid` 在 `MirrorPool.Sync` 入口有检查，失败时直接返回。可修的是缺少明确诊断。若此前已有有效帧，调用链会跳过更新，不能断言每次都会整屏空白。 | [镜像同步](../../bindings/dotnet/core/Render/MirrorPool.cs) · [Godot 后端](../../hosts/godot/dotnet/GodotYioBackend.cs) | 本次读码 |
| `UIContext.CallLater` 附着于舞台上下文，参数中没有页面或节点所有者。上下文释放会清队列，页面单独移除时，示例自行用 `root.IsDisposed` 与代数保护旧回调。应分别测节点销毁和上下文销毁，保留同一上下文内与该页无关的定时器。 | `Yio.Nodes.cs`、`examples/museum/MuseumSchedule.cs` | 本次读码，产品契约见第 4 节 |
| `Step` 的写入和绑定由不同阶段消费，原审怀疑在 tick 内触发的绑定或销毁需要下一帧才能观察到。用单次键盘或指针输入，分别在本帧和下一帧读取绑定与销毁状态。 | `YioHost.cs` | 原审读码，待复现 |

#### 编译器与 CLI

| 现象 | 位置 | 证据 |
| --- | --- | --- |
| 每次 `yio build` 新增一代 `generations/build-*`，永不清理，游戏目录线性膨胀 | `compiler/src/bundle.rs:196` | 读码 |
| 组件文件的围栏警告输出两遍，顺序随 `HashMap` 迭代而不确定 | `compiler/src/build.rs:162`、`:74` | 读码 |
| 对围栏页面执行单页 `yio build` 报成功，但产物没有任何宿主读取。使用说明却写着「指定页面名的 build 可单独迭代页面」 | `cli/src/main.rs:428` | 读码 |
| 预览服务器把清单和组件注册表的错误吞成空结果，返回 200 | `cli/src/server.rs:441`、`:459` | 读码 |
| `yio verify` 对 Godot 子进程没有超时 | `cli/src/verify.rs:75` | 读码 |
| 原审发现工作台对两种页面格式注入共同的基础样式。需用格式 1 的独立背包页实测文字对齐、行高与标准版 Godot 的差异。 | `cli/src/server.rs` | 原审读码，待该入口实测 |
| 展开与桥接阶段的错误（未注册组件、无效 slot、多根）全部定位到 1:1 | `compiler/src/expand.rs:326` | 读码 |

#### 预览

| 现象 | 位置 | 证据 |
| --- | --- | --- |
| 工作台初次接线的滑块响应点击；加载后直接插入同样的滑块，点击后值仍为空。修复动态接线后应对比一次、重复挂载和移除再插入，每次操作只产生一次预期事件。开关、进度条应按各自的操作和显示方式另测。 | `templates/preview/lib/boot.js`、`controls.js` | 本次 Chromium 实测滑块，其余为原审读码 |
| 原生文本编辑的键盘分发未见撤销路径。预览使用浏览器编辑器。应先比较普通文本、过滤后的数字输入以及 IME 提交，再确定 Ctrl+Z 的围栏合同。 | `runtime/src/input.rs`、`templates/preview/lib/controls.js` | 原审读码，归入跨端编辑 |
| 滑块缺 `data-step` 时，预览默认 0（连续），原生编译的步长为 1，应统一默认值并用非整数位置点击和拖动验证。 | `controls.js`、`compiler/src/bridge.rs` | 本次读码，已读到原生默认步长 1 |
| **已关闭。** 只读数字框的输入和步进已有修复。三端原始操作记录中锁定框保持 `2 / 变化 0`。保留回归。仍需修的动态边界和小数显示另见第 3.1 节第 5 项。 | [I03 两端结果](../evidence/m2-museum/coverage-followup/I03.json) · [Android 结果](../evidence/m2-museum/coverage-followup/android.json) | 版本 6 归档 |

#### 验收脚本

| 现象 | 位置 | 证据 |
| --- | --- | --- |
| IME 候选窗检查拿不到候选窗时静默跳过，测试照样打印 `YIO_INPUT_OK` | `tests/consumer/managed/InputProbe.cs:45` | 读码 |
| `--compositing` 的组合滤镜检查取 `CASES["A04"][-1]`。在 `e20cfac` 和 `5ccc9f0`，最后一步首色都是单值 `4080c0`，而 `toggle-chained` 的首个期望是区间 `7f403f` 至 `804041`。把实际取出的值交给现有区间解析，独立复现 `ValueError`。按动作或稳定标识找期望，再在目标 Android 上执行这项专项。 | [Android 专项](../../tests/consumer/museum_android_layout.py) · [A04 数据](../../tests/consumer/museum/cases.json) | 本次实测数据路径，未重跑整机专项 |
| 约 165 处校验全是 `assert`，`PYTHONOPTIMIZE=1` 下整体失效，包括发行闸门 `verify-kit.py` | `tools/verify-kit.py:35`、`tests/consumer/preview_server.py:16` | 读码 |
| 常规 CI 执行 Rust、标准版 Godot 的独立游戏回归和发行工具检查。版本 6 的 .NET 宿主、浏览器标本馆及 Android 有独立实测归档。缺口是 PR 对 .NET 运行、目录和跨端核心场景缺少自动回归。 | [CI 入口](../../.github/workflows/ci.yml) · [版本 6 验收](../evidence/m2-museum/coverage-followup/README.md) | 本次读码 |
| `install-export-templates.ps1` 下载直接写最终路径，哈希不符时不删除坏文件，下次跳过下载再次失败 | `tools/install-export-templates.ps1:8` | 读码 |
| Android 的 `adb shell input keyevent` 在按下步骤已经发送完整按下/抬起，浏览器 `keyboard.press` 同样成对发送。用例中单列的松键步骤没有独立投递，无法证明按住与松开之间的状态。应记录两次真实事件及各自的观察值。 | `tests/consumer/museum_android_layout.py` 的 `dialog_checks` | 本次读码 |

### 3.3 P2 与 P3 择要

**围栏**

- 规则块与行内各有一份声明校验流水线且已漂移：缺冒号一处报错一处静默跳过，渐变专项诊断只有规则路径有（`css_rules.rs:788` 对 `css_resolve.rs:88`）。预览侧 `preview_comp_style.rs:44` 另有一套扫描器。
- 行内未知属性被两个阶段各报一次且列号不同；行内值错误一律定位到元素 `<`（`fence_gate.rs:216`、`css_resolve.rs:102`）。
- 三个检查只看规则文本，不看解析结果或状态：内联 `position:relative` 的 combobox 被误报，`:hover` 规则里的 `position:relative` 却放行（`control_css_check.rs:101`、`paint_order_check.rs:28`）。
- `clip_check` 把隐藏的裁剪层计入深度（`clip_check.rs:291`）；运行时注入样式表绕过 clip 门禁（`ffi/src/style_sheet.rs:21`）。
- `static_display` 与运行时级联是两套：`display: var(--d)` 即使静态可知也误报（`static_display.rs:19`）。
- 原审报告多段后代选择器的匹配成本随嵌套增长。用有代表性的页面测量构建和样式更新时间，比较加上匹配缓存或工作量限制后的结果（`selector.rs`、`style/dynamic.rs`）。
- `rich_text_block` 是单向闩锁，条件规则给出 `display:flex` 后再撤销，段落永久变成逐行堆叠（`style/cascade.rs:261`）。
- `transform-origin` 关键字顺序与 CSS 相反，文档把它写成了约定（`style/mapping.rs:784`、`fence.md:299`）；`line-height: 0` 被当作 `normal`。
- `text-shadow` 用 `filter_map` 丢弃坏层，逗号切分不感知括号（`style/mapping.rs:2204`）。
- schema 的 `default` 与 `inherited` 字段只有测试在读；`CssValueParser` 有三个变体零属性使用（`schema/css.rs:17`）。
- 原审报告结构检查和组件展开遍历在深层输入上缺乏稳定的深度诊断，建议与页面包的结构上限统一（`control_css_check.rs`、`compiler/src/expand.rs`）。
- 树深度没有上限；`<meta>`、`<script>` 写在 `<body>` 里会进树并报误导性诊断。
- 属性契约散落七处且互不一致：`MUTABLE_ATTRIBUTES` 含运行时无状态的 `aria-pressed`，缺运行时会合成的 `aria-level`、`valuemin`。

**运行时**

- `0%` 关键帧锦点与 `register_on_key(0.0)` 永不触发，文档示例 `@yio-hook start` 在 `direction: normal` 下不触发（`scene/animation.rs:438`）。
- 下拉首次展开错位一帧（`scene/control/visuals.rs:22`）；`yio_stage_set_dropdown_open` 绕过 `open_dropdown`，之后方向键加 Esc 会把高亮项静默变成已选项（`ffi/src/controls.rs:804`）。
- 停止播放器时误清其他播放器的通道（`scene/animation.rs:558`）。
- 非主键也发 `Click`，C# 的 `ClickEvent` 不带按键（`input/pointer.rs:299`）。
- 事件种类编号在 `event.rs:87`、`input.rs:85`、`Yio.EventType.cs:4` 各写一份，`EVT_*` 已缺 5 个动画事件。
- `Stage::new` 不校验根尺寸，FFI 的 `Err` 分支是死代码（`stage.rs:73`）。
- 虚拟列表：重绑后同一批余下的绑定仍按旧索引派发；死槽位节点仍被复用；`set_item_count` 无上限；`background-repeat` 按瓦片展开无上限（`list/binds.rs:16`、`list/execute.rs:34`、`render/bitmap.rs:159`）。
- 滚动容器的子项被无条件设为 `flex-shrink:0`，覆盖作者的显式声明（`layout/mod.rs:96`）。
- 字体族只取首项且区分大小写，未注册的族静默落默认字体（`style/mapping.rs:2355`）。
- 不可见字符画成豆腐块（`text/fonts.rs:156`）。

**FFI 与 C#**

- ffi 自实现的数值逻辑缺少运行时同类函数的 NaN 校验：`set_control_value(NaN)` 返回 0 并存入 NaN（`ffi/src/controls.rs:35`）。
- ffi 直接改写 `stage.scene` 内部状态，与 runtime 的实现重复且已漂移（`ffi/src/controls.rs:399`、`animation.rs:275`、`list.rs:75`）。
- 错误信号约定不统一：失败有 -1、1、静默写 0 三种表示（`node_getters.rs:336`、`animation.rs:195`、`text.rs:55`）。
- ABI 测试只断言结构体总大小，没有字段偏移；手写的 C# 输入结构体和七张枚举表没有任何跨语言断言（`abi_tests.rs:309`、`:1230`）。
- 公开事件成员恒为默认值却被 `#pragma warning disable CS0649` 掩盖：`PointerMoveEvent.DeltaX/DeltaY` 从未赋值，`AnimationKeyEvent`、`AnimationHookEvent` 永不派发（`Yio.Events.cs:3`）。
- 宿主释放后 `LoadPackage` 报「malformed pkg.bin」而非 `ObjectDisposedException`（`Yio.Nodes.cs:3850`）。

**CLI 与编译器**

- 同一逻辑多份实现：字体 CSS 两份且行为已分叉（`server.rs:712` 对 `resources.rs:111`）；块遍历与声明改写两份；组件样式表分派两份；模拟脚本表四份；页面格式判定重复三次（`main.rs:385`、`:435`、`:454`）。
- `normalize_sprite_key` 静默钳制绝对路径和越界的 `..`（`compiler/src/build.rs:254`）。
- atlas 的 `standalone` 解除不了单页上限，提示误导；每张图独占一整页（`compiler/src/atlas/pack.rs:21`）。
- Windows 上扩展名比较区分大小写，`.PNG`、`.HTML` 被静默忽略（`compiler/src/atlas/collect.rs:51`、`project/src/manifest.rs:51`）。
- ARIA 数值解析失败时静默回落默认值（`compiler/src/bridge.rs:295`）。
- `Last-Modified` 只有秒级粒度，同秒两次保存会拿到过期的 304（`server.rs:591`）。
- `yio design --mode X` 不带尺寸时静默忽略 mode（`main.rs:341`）。

**宿主**

- `tests/environment/godot.rs` 不测任何 Yio 代码，.NET 宿主在 CI 里零覆盖。
- 多舞台不共享资源宿主，每个舞台重新解析全部包和字体（`GodotStageDriver.cs:106`）。
- lite 舞台的 `previous` 回退在 `active.json` 缺失时静默加载过期页面（`stage.gd:39`）。
- 除模态作用域外，Yio 消费的指针和按键不调用 `SetInputAsHandled`，叠在原生控件上会同时触发下层（`GodotStageDriver.cs:158`）。
- `FollowWorld` 绑定固定的 `Camera3D`，切换相机后仍按旧相机投影（`GodotWorld.cs:155`）。
- 掩码输入在 Android 上得到默认软键盘，自动更正会改动 PIN 或口令（`GodotTextInput.cs:100`）。
- 合成组按视口像素栅格化再用 Nearest 贴回，只在视口像素等于设备像素时与直接绘制等价（`GodotCompositeGroups.cs:48`）。

**预览**

- 禁用控件无条件被设 `tabIndex=0`；guard 对禁用元素的所有按键 `preventDefault`，连 F5、F12 也被吃掉（`controls.js:42`、`:475`）。
- 下拉弹层在预览里不翻转；`font-effect` 页面每次样式变动全量扫描 `body`（`font-effect.js:41`）。
- `wire*` 没有已接线标记，重复调用会让事件翻倍（`controls.js:474`）。
- 页签选中、树展开在预览里没有事件；`@yio-hook` 预览无任何模拟。
- showcase 的 `preview-base.css` 给 `.root` 加了圆角和阴影，只在预览生效。

**示例**

- showcase 的 api-infra 页：点过「Load 副本」后离页，包副本永不卸载，重进后加载抛异常、卸载无响应（`ShowcaseWiring.cs:401`）。
- showcase 带 31 条 `FenceMixedPaintOrder` 警告发布，验收脚本只计数不拦截；`lab.html:503` 自带无单位的 `border-width:2`。
- 页面自述与实现不符：`adapt.html:13` 的 env() 四值顺序写反，`stress.html:22` 承诺的 FPS 读数不存在。
- museum 的 `project.godot` 没有任何 Android 配置，包名硬编码在 `tools/export-android.py:166`。

**验收与工具**

- `museum_android_ime.py:83` 的返回值是常量，真正执行的只是截图比对；基准图放在 `docs/evidence/m2-android/input/`，整理证据目录会弄坏验收。
- `museum.py` 依据 `yio check` 的退出码判断能否继续。用版本 6 的发布 CLI 分别查已交付工作区和 `5ccc9f0` 的 `examples/museum`，两次都返回 0 和 **63 条 warning**。其中 `FenceMixedPaintOrder` 61、`FenceCustomPropCycle` 1、`FenceDisplayInline` 1。原审的 17 条属于旧快照。S03 的变量循环及 L07（旧 `L02_axes`）的 `display:inline` 是诊断标本，建议按页面、代码、声明核对预期警告。61 条混排警告须单独审查实际层序。
- E05 的帧间隔不是受控度量：同机相隔 22 分钟的两次归档，500 血条 P50 是 38.43 ms 与 4.50 ms；C03 负载每帧做全场景 JSON dump；没有空页基线。
- `type_reference.py:34` 只比较一半记录，2× 的行宽与断点从未与浏览器对照。
- `release.py:24` 的临时目录只在最后一行删除，失败路径泄漏完整工程。
- Chromium 启动写法出现在 14 个文件，NuGet.Config 生成 7 处且内容不一。
- 打包器 GUI 的 `cli_call` 无超时，CLI 卡住时 `busy` 永久为真（`tools/packer/app.py:29`）。
- `tools/verify-kit.py` 的封包检查遍历安装后 `bin/` 目录，并未先断言它包含预期的两份库。这与桌面打包器和 CLI 的 8 文件一致性是两项验收，后者见 `tests/consumer/packer_windows.py` 及[版本 6 记录](../evidence/m2-museum/coverage-followup/README.md)。

### 3.4 结构性的根因

前面绝大多数 P0 和 P1 出自这几处。逐个打补丁会让同一个漏洞在下一个属性上重现。

1. **`apply_decl` 既是应用器又是校验器。** 约 30 个分支恒返回 true 并 `unwrap_or` 落到默认值；schema 的 parser 种类只是标签，`Number`、`Integer`、`Raw`、`TextShadow` 在 `value_error` 里没有对应实现；简写是否校验取决于 `expands_to` 是否为空；var() 代入值和两条运行时 CSS 入口绕过围栏。
2. **控件约束散在多个阶段。** schema 登记属性，围栏另有角色结构和控件 CSS 检查，编译器、预览及运行时还各自决定部分属性的默认与值域。滑块省略初值时的分歧已经实测，应从这类有证据的角色开始收敛。
3. **预览用 JS 模拟运行时。** 每个默认值、属性名、几何公式都要再写一遍。缓动表「直接采样运行时」是单源的，做对了，可以推广。
4. **同一逻辑多份拷贝。** 数字框量化公式两份，修复只落了一处；kind 到 tag 的表有四处且互不一致；声明校验流水线两份加预览一份；ffi 里读 C 字符串内联了 58 处。
5. **失败不可见。** 吞异常、丢弃返回码、校验失败置空后无人检查。
6. **围栏各检查的口径不统一。** 同一件事（display、position）有的读解析样式，有的读规则文本，有的只读行内。
7. **命中与绘制各自维护条件；坐标换算在排版、光标、命中、选区四处各算各的。**
8. **runtime 内部循环依赖且字段全 pub。** `style ↔ scene`、`style ↔ tween`、`style ↔ text` 互相引用，ffi 得以绕过控件不变量。

## 4. 验收与 M2 结项状态

- **历次验收的关系。** `coverage-audit` 保留版本 4 发现问题时的读数，开头已指向版本 6 的复验。`M2.md` 第一段明确列出三组关闭项。第 3.1 节是本次重验仍存在的问题，应重新纳入出包条件。[历史记录](../evidence/m2-museum/coverage-audit/README.md) · [版本 6 总入口](../evidence/M2.md)
- **M1.md 的一句「已核对」没有证据**：`M1.md:94` 写「Windows 输入回归读取系统登记的候选窗位置」。这套检查（`501b4e4`）是在最后一份归档的 `input.json`（`f413d53`）之后 21 小时才加的，归档证据里没有 `verifiedImeAnchor` 字段，检查本身又会静默跳过。
- **纠正一条误判**：coverage-audit 里「六种缓动两端读数不同」不是跨端差异，是二次与三次曲线本身的差别，`probes.json` 里浏览器与运行时的读数逐项相同。文档已改。
- **警告基线。** 以版本 6 的 63 条诊断作为审查输入，数目因页面版本而变。预期的反例保留定位和输出，新增或位置变化的警告需要检查对布局、绘制和交互的影响。
- **E05 的性能数字不是受控测量**（见 3.3）。
- **C02 的离页合同待补一条针对性验收。** C01 已有销毁组件和虚拟列表后回调数为零的用例。C06 的调度示例另有页面代数和 `IsDisposed` 检查。C02 应测试同一舞台上先安排一个关联旧页的 `CallLater`，离页后推进到定时点，再核对旧页与新页各自的回调计数。`UIContext.Close()` 会清队列，单纯销毁整个上下文覆盖不到此场景。[标本设计](../design/m2-showcase.md)
- **CI 覆盖缺口**（见 3.2）。另外没有 cargo 缓存，`timeout-minutes: 15` 对冷构建偏紧，`cancel-in-progress` 对 main 的 push 也生效；`dependabot.yml` 只覆盖 `github-actions`。
- **文档**：`docs/design/fence.md` 随开发包分发给游戏开发者（`cli/src/install.rs:7`），却与代码有多处矛盾——`:88` 写「没有 `<br>`」而 `tag.rs:123` 注册了 br；§7「DiagnosticCode 完整清单」漏了 5 个码；`:658` 写 TAGS（7）；引用了不存在的 `projection-layer.md`、`main-design.md`。防漂移门 `doc_schema_sync.rs` 只比对标签名和 31 个属性名。
- **文档入口。** `CONTRIBUTING.md` 尚缺标本馆、目录及 Android 专项的集中入口。相关运行命令已经存在于[标本馆说明](../../examples/museum/README.md)和[工程验收说明](../../tools/catalog/README.md)，可直接补链接。
- **交付和发布。** `e20cfac` 已登记版本 6 APK 与完整验收 ZIP 的散列，文件位于本地 `target/m2-delivery/`。原审记录的 PR、tag 和 GitHub Release 状态属于当时的发布流程。合并、打 tag 和对外发布由项目负责人另行决定。[成品校验值](../evidence/m2-museum/coverage-followup/SHA256SUMS)

## 5. 审查期间已修复的项与缺口

下表给修正者区分已交付的功能和仍需单独验证的边界。未在第 3 节标为「本次实测」的边界沿用原审证据等级。

| 提交 | 修了什么 | 一眼可见的缺口 |
| --- | --- | --- |
| `1ff28fd` | 作者属性和部分动态 ARIA 选择器已修，版本 6 的 `S02_attributes` 有实测，新入口为 S04 | 区分 HTML 属性选择器与 `#id`、`.class`。id、class、tabindex、disabled、draggable 在包中有专用字段；`extract_attrs` 的通用表只保留部分名称。另测 `[id]`、`[class]`、`[disabled]` 和宿主改变属性后是否按约定重新匹配。 |
| `ad740d1` | 只读数值、过滤、键盘步进和编辑长度边界已有修复 | `Step` 仅更新步长；`Min`、`Max` 才会重算当前值。缺省下界、十进制显示与准确读数见第 3.1 节第 5 行。`data-maxlength` 的非法写法和 Enter 的事件约定应单列。 |
| `3cce60e` | `<img>` 的 HTML 尺寸提示、自然比例与 CSS 覆盖在版本 6 已复验 | 目前按非负 `u32` 解析。大值的精度和合理限制应单独评估，不能将旧的「宽高丢失」重复列为未修。 |
| `e2dbc76` | `caret-color`、`placeholder-color`、`-webkit-text-security` 继承；占位符缺省色；预览翻译三条颜色属性 | 行内显式写 `caret-color: auto` 无法与未声明区分 |
| `b133fe3` | 预览里的手型光标 | 手型角色清单是手抄的，新增一处双源 |
| `4808d10` | 树折叠改由 CSS 隐藏 | 预览事件名与运行时 `Expanded(bool)` 没有对照 |
| `6ff4234` | `ease-in-out-elastic` 中点；fence.md 的缓动说明 | — |
| `eea833d` | `UnregisteredCustomElement` 带码诊断 | `expand.rs:588` 的字符串拼法仍在 |
| `bfb658e` | 预览里新插入的行可自动展开组件 | 动态滑块仍缺首次接线，见第 3.2 节的浏览器输入测试。 |
| `e88cadd` | 行内图片的基线对齐 | 自适应文本对齐属于另一条测量路径，第 3.1 节第 3 行已复现。 |

## 6. 交给修正者的顺序与复验条件

| 顺序 | 工作 | 可以交给复审的条件 |
| --- | --- | --- |
| 1 | 修第 3.1 节七组。输入命中、文本测量、边框解析、数值编辑、选择器及页签显隐可独立提交。 | 每组都用表中的输入证明旧版失败、新版通过。布局同时读盒子和字形，样式读取最终绘制值，输入既走键盘也走公开 SDK。页签同时覆盖首帧与切换。 |
| 2 | 修已确认的 P1。先处理会丢失编辑结果的剪切、滑块的初值与步长、动态控件、行内级联和已放行却无法兑现的值。 | 剪切到系统并粘贴回来，文本完全一致。静态与动态滑块能做同样的操作，重复挂载只发一次事件。静态样式分别从行内、样式表及状态进入围栏，运行时样式另测 SDK 的失败返回与回读。 |
| 3 | 修 A04 的 Android 专项，用动作名定位期望。同步补一条 .NET 宿主与浏览器共用的 PR 回归，再处理高影响且证据仍不足的条目。 | 先在本地校验 A04 的区间与色卡两种数据形状，再用实际设备或模拟器运行 `--compositing`。手动输入法检查标明平台与是否真的观测到系统窗口。被跳过的专项在报告中单列。 |
| 4 | 更新交付证据。按新产品提交重新生成浏览器及 Godot 对照，再导出与桌面同源的 Android 候选。 | 记下提交、包版本、APK 散列、设备、输入和实测值。P0、构建拒绝例以及受影响的 Android 专项通过后，再提交新成品验收记录。[验证入口](../../examples/museum/README.md) · [围栏与诊断](../../tools/catalog/README.md) |

### 可以随相应修复推进的设计改进

- **围栏值域与控件结构。** 尽量让校验与应用共用解析结果，分别覆盖行内、规则、变量代入和运行时入口。每项属性列合法值、合法边界与必须拒绝的样本。负 margin、负位移等合法输入应继续通过。静态不可兑现的声明须定位并拦包，动态入口要向调用者报告失败并保持上一份有效值。可以先收敛出问题的属性族。
- **宿主诊断。** 字体注册、脚本回调、行内样式和坏帧都应留可见的上下文，必要时让公开 SDK 抛出契约错误。坏帧核对首次显示和已有有效帧两种情况。回调与样式的回归要用发行构建验证。
- **编译与预览。** 对单页构建在相应宿主实际打开输出。注册表警告按来源去重，保持诊断顺序及源码位置。构建代际须保护活动包和仍在使用的资源。浏览器和原生共用控件默认值及用例，尽量复用现有标本驱动。
- **工程验收。** 发行闸门使用在 Python 优化模式下也生效的检查。警告按标本登记预期，E05 补空页对照并记录视口、垂直同步和构建类型，核对发布模板下载失败后的重试。对产品文档中的旧说法优先补 `<br>`、颜色规则、有效诊断码和 M2 验证入口。
- **另行决策。** 标准版 Godot 的长期定位、未证明有兼容余地的 ABI 删减、历史工作树清理、tag 和对外发布都单独排期。此次功能修复可沿用现有浏览器和 Godot 后端。

## 附录 A：各报告未能核实的点

- 原审未实际运行浏览器。本次另用 Chromium 158 复验滚动、flex 收缩、文字对齐、边框颜色、文本选择器、页签、数字步进与动态滑块。其他预览条目仍保留各自的证据等级。
- 原锚点的混排警告只目检了 A02、I01、I03、I04 四页。本次已重新统计版本 6 的 61 条同类警告，尚未逐条重画、比较这 61 处。
- Godot 引擎行为没有读引擎源码：`EXPORT_MESSAGE_ERROR` 是否真的中止导出；`ImageTexture.SetImage` 改尺寸时 RID 是否保持；Android 上安全区的单位；`VirtualKeyboardType` 是否有 PASSWORD。
- 触屏合成悬停、`FollowWorld` 相机切换、掩码输入的键盘类型，都没有在设备上实测。
- `DrainPendingBinds` 的陈旧重绑没有构造复现。
- 原审关于更大解码内存需求的推算，本次未实测。
- 不同发行构建下的结构深度、选择器计算成本和平台差异仍需受控测量。
- 原审列出的历史工作树内是否含有尚需保留的草稿，归属仍需逐个核对。
- Rust 死代码扫描的漏报来源：4012 个调用点的接收者类型无法推断；字段按名字匹配读取；宏内部的调用没有展开。

## 附录 B：审查过程备注

审查中途有两次中断，都没有影响结论：

- 第一次是账号的 5 小时用量上限，6 位审查员被中止，重置后重派。
- 第二次是运行时进程因内存不足崩溃。原因是我让多位审查员各自在临时目录编译整个 Rust 工作区做实证，多个 rustc 进程叠加。之后改为预编译一份共享工程、审查员只往里加小程序，没有再发生。

## 附录 C：复现探针

本次第 3.1 节已写明输入、实际读数和修后判据。本机另存有 `target/m2-review-verify-e20cfac/authored.txt` 及 `browser.json`，临时目录未随仓库分发。下列目录属于原审的历史探针。

- `/tmp/yio-harness`（Windows 路径 `C:\Users\Yuanwentao\AppData\Local\Temp\yio-harness`），约 1 MB。
- 它依赖的锚点源码导出 `/tmp/yio-d4b7a4b-src`，4 MB。

复跑历史的功能探针时，将所需 path 依赖指向待修提交。原探针 `number_step` 只调用运行时步进，不经过公开 SDK 的 Max/Min 设置；原 `tabpanel` 模式只测样式表隐藏。第 3.1 节另列了实际宿主入口和 `hidden` 属性的独立用例。

| 探针 | 验证的内容 |
| --- | --- |
| `yio-review-harness`（`src/main.rs`） | P0 第 1 条：四种 overflow 下的握把矩形与命中 |
| `number_step` | P0 第 5 条：数字框按方向键 |
| `style_checks` | `inline_bit` 覆盖范围；`apply_decl` 对 15 种非法值的接受情况 |
| `tl_probe_a` | P0 第 3 条：自适应宽度下的对齐偏移 |
| `tl_verify_mc` | P0 第 2 条：flex 子项收缩 |
| `css_audit_probe` | 原锚点的围栏 CSS 逐属性对照表。 |
| `fence_pipeline_audit` | P0 第 7 条（`tabpanel` 模式）、混排顺序（`paint` 模式）等 |
| `contract_p1` | HTML 属性契约，按节名运行 |
| `ctrl_parity_review`、`ctrl_parity_edges` | 预览与运行时的控件行为对照 |
| `pkgdec_audit` | 原报告的解码器健壮性历史记录。 |

## 附录 D：围栏 CSS 逐属性对照

由审查员用 `css_audit_probe` 对 `d4b7a4b` 实测，我重跑了 `table` 模式核对其中的关键条目。

**(a) 围栏放行，运行时拒绝或静默兜底**

- `border`、`border-top`：`2px solid red`、`1px solid transparent`、`1px solid rgb(255, 0, 0)`、`1px solid banana` 零诊断，运行时颜色丢失。
- `border-width`：`2` 被当作 2px；`1px 2px 3px 4px 5px 6px` 第 5 个起忽略。
- `flex-grow`、`flex-shrink`：`abc`、`50%`、`-1`、`nan`、`1e40` 落默认值。
- `aspect-ratio`：`nan`、`inf`、`-1`、`0` 原样写入。
- `font-weight`：`bold`、`bolder`、`700.5`、`99999` 得 400。
- 长度族：`nanpx`、`1e40px`、负值。
- 颜色：`rgb(nan, 0, 0)`、`rgba(0,0,0,nan)`、`cafe`。
- `flex: -1`；`text-shadow: nan nan #000`；`box-shadow: 0 0 0 0 0 0 #000`。
- `transform-origin: top` 得到 0% 50%；`line-height: 0` 当作 normal。
- `clip-path: circle(nanpx)`、渐变色标 `rgb(nan,0,0)`。
- var() 代入：`--c:red; color:var(--c)` 得黑；`--d:grid; display` 得 flex；`--w:abc; width` 得 0px。
- `DIV` 的大小写匹配可用正常的 `<div>` 检查。原表中的 `div[role=button]` 混入未登记的 `role=button`，不能用它证明合法角色标签失配。应另用已登记的角色，如 `button[role=tab]`，验证作者标签与角色选择器。
- 未闭合的 `@media`。

**(b) 围栏拒绝、原审认为运行时可支持的候选**。修改前先看现行契约。已明确排除且构建有定位错误的写法，属于范围决策。

- `background-color: transparent`、`border-color: transparent`。现行围栏文档明确规定了背景和边框的透明色写法，变更支持范围时应同步作者文档与正反例。
- `gap: 8px 16px`（运行时支持双值）。
- 属性选择器里带空格或 `>` 的引号值：`[aria-label="Close window"]`、`[title="a > b"]`。
- 属性名大小写：`Color:`、`WIDTH:` 被报「围栏不支持该属性」，规范化即可。
- `padding: 0.0`、`top: +0`。

**(c) 两端都接受但语义不同**

- `border: 2px solid red`：浏览器红，运行时文字色。
- `border-width: 2`：浏览器丢弃，运行时 2px。
- `transform-origin: top`、`top right`。
- `line-height: 0`。
- var() 无法解析时：浏览器属性变 unset，运行时跳过声明、保留前一级联值（已文档化）。
- `font-weight: 0`、`aspect-ratio` 负值。
