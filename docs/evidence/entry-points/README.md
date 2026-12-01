# 入口核对记录

运行 `python tools/catalog/entry_points.py target/debug/yio.exe docs/evidence/entry-points --browser --godot`。1075 个用例各过五个入口：整包 `check`、单页 `check`、单页 `build`、整包 `build` 和 `preview`。每个用例都从同一份已知可用的构建开始，被拦住的构建因此可以和它之前的产物比对。

[汇总](summary.md) · [完整记录](report.json)

命令行和原生库从 `2256a93` 的源码构建，版本 0.2.0（SHA-256 见 summary.md）。记录里的被测提交是分支上重新生成记录时的最新提交，它与 `2256a93` 只差本工单自己的 Python、测试和文档，具体提交号见 summary.md；重新生成时工作树里未提交的也只有这些文件。Godot `4.7.2.stable.official.ed1daf0bf`（标准版，无窗口加载，进程运行在独立桌面上），Chromium 145.0.7632.6（无头，标准模式）。M2 的三个驱动在 `2256a93` 上也各跑了一遍：597 个正例、101 个反例、50 个诊断码全部通过，所以下面的偏差都来自新用例或新入口。

## 结论

| 通过条件 | 结果 |
| --- | --- |
| M2 登记的正例在五个入口全部通过 | 597 份 × 5 |
| M2 登记的反例被五个入口拦住，诊断指到源声明 | 101 个 × 5 |
| 合法圆角列为正例，五个入口通过 | R01–R24。组合样式 21 条、运行时切类 18 条、长写与简写 129 条同样全部通过 |
| 非法样例被五个入口拦住 | 253 个 × 5。另有 6 个只在整包入口被拦住，三个单页入口各放行一次，见偏差 1 |
| 被拦住的构建不改动产物，上一次成功的资源在 Godot 里仍可加载 | 是。先整包后单页、只整包两种顺序各验证一次 |
| 环境异常、执行异常 | 都是 0。命令行没有以 0、1、2 以外的状态结束过 |

本次核对的退出码是 1，因为有与预期不符的地方。只重跑其中一条有偏差的用例时（`--only V250`、`--only W07`）退出码同样是 1；只跑合法的 R01 并要求测 Godot 时也是 1，因为 Godot 阶段同样看到单页构建放行了缺图的页面；明确要求测 Godot 而 Godot 找不到时退出码是 2。

Godot 阶段每一步构建之后立即加载它写出的产物，因为单页构建会覆盖整包构建写出的入口文件。另有一张对照页专门防这一点：整包构建之后把页面里的色块从 160 px 改成 91 px 再做单页构建，两行各自量到的宽度必须是自己的那个，否则报偏差。

## 发现的偏差

同一种根因合并成一条。最小输入是完整页面里关键的那一行，完整页面和每个入口的诊断在 report.json 里按用例号查。修正这些偏差归 #37，这里只记录事实和责任位置。

### 1. 单页入口不做工作区级校验，非法页照样出包

最小输入（W01）：

```html
<div style="display:flex"><img src="icons/missing.png" alt="a"></div>
```

期望：图片不在任何图集里，五个入口都报错并指到写 `src` 的位置，不出包。

实际：整包 `check` 和 `build` 退出码 1，报 `SpriteMissingFromAtlas`。单页 `check`、`build`、`preview` 退出码 0，没有诊断，单页 `build` 写出了新的页面包。Godot 加载这个包也算成功，只在日志里留下 `Yio: missing atlas sprite icons/missing.png`。

Godot 阶段从游戏一侧记录的是同一件事：单页构建放行了缺图的页面。缺图的页面在这里按负例判定，两个入口都应当拒绝它；等单页入口也拒绝时，这一步不再启动 Godot，也不再报偏差。

同一根因的另外五种输入，结论相同：

| 用例 | 输入 | 整包入口的诊断 |
| --- | --- | --- |
| W02 | `background-image:url(icons/missing.png)` | `SpriteMissingFromAtlas` |
| W03 | `border-image-source:url(icons/missing.png)` | `SpriteMissingFromAtlas` |
| W04 | `yio font set Ghost fonts/ghost.ttf`，文件不存在 | `FontFileMissing`。单页 `preview` 还写出了指向这个文件的 `@font-face` |
| W05 | 登记的字体文件内容不是字体 | `FontInvalid` |
| W06 | `yio atlas set gone --dir gone`，目录不存在 | `ConfigInvalid` |

责任位置：`crates/cli/src/main.rs` 的 `page_command`。带页面名时只调用 `compile_page`，不经过 `crates/compiler/src/bundle.rs` 的 `analyze`；图集打包、字体读取和图片引用的核对（`assign_and_validate`）都只在 `analyze` 里。

### 2. 一行合法声明让页面换了整套排版约定，五个入口零诊断

最小输入（R02）：默认首屏只给 `#swatch` 加 `border-radius: 8px`，与 #34 相同。对照（R03）：换成不相干的 `letter-spacing: 1px`，结果相同。

期望：待裁决，见下文第 A 组。

实际：三个构建与预览入口对同一页的结论一致，但页面走的是哪条路径取决于旧编译器读不读得懂它，而不是取决于围栏。

| 页面 | 单页 `build` 的入口 | 整包 `build` 的页面描述 | `preview` 用的样式表 | Godot 里的根节点、标题高（两种构建相同） |
| --- | --- | --- | --- | --- |
| 默认首屏（R01） | 旧版 JSON，带 `elements` | 格式 3，`viewport_pages` 含 `main` | `preview.css` | 760×400，32 |
| 加一行圆角（R02） | 格式 2 | 格式 3，`viewport_pages` 为空 | `fence-preview.css` | 760×180，38 |
| 加一行 `letter-spacing`（R03） | 格式 2 | 格式 3，`viewport_pages` 为空 | `fence-preview.css` | 760×180，38 |

`border-radius` 是登记在册的属性，旧编译器只认得 11 个属性（`display`、`flex-direction`、`box-sizing`、`width`、`height`、`gap`、`padding`、`font-size`、`flex-grow`、`color`、`background-color`）。M2 正例的 597 份、长写与简写家族的 129 条合法用例全部走新路径。使用说明写的是“根节点大小取自视口”，只对旧路径成立。

责任位置：`crates/cli/src/main.rs` 的 `page_command` 用 `html::compile(source).is_ok()` 决定入口写法，并在同一条路上为 `preview` 选样式表；`crates/compiler/src/bundle.rs` 的 `publish` 用同一条件填 `viewport_pages`；`hosts/godot/addon/stage.gd` 的 `_load_binary` 和 `assets.gd` 的 `fits_viewport` 据此决定是否调用 `hosts/godot/src/runtime.rs` 里 `open_package` 的根节点注入（`box-sizing:border-box;width:100%;height:100%;line-height:1`）；旧编译器认得的属性在 `crates/cli/src/css.rs`。

### 3. 两个预览入口对同一页给出不同画面

最小输入：未改动的默认首屏（R01）。

期望：使用说明里的两个预览入口（打开 `yio preview` 输出的文件，和 `yio preview --serve` 工作台）画面一致，并且和游戏一致。

实际，无头 Chromium，视口 760×400：

| 页面 | `preview` 文件的根节点、标题高 | `--serve` 工作台的根节点、标题高 | Godot 的根节点、标题高 |
| --- | --- | --- | --- |
| 默认首屏（R01） | 760×400，32 | 760×184，42 | 760×400，32 |
| 加一行圆角（R02） | 760×184，42 | 760×184，42 | 760×180，38 |

默认首屏在工作台里只占上面一截，下半是白色，和游戏不一致。截图：[preview 文件](preview-file-default.png)、[工作台](preview-serve-default.png)。

责任位置：`crates/cli/src/server.rs` 的 `BASE_CSS` 固定为 `fence-preview.css`，`crates/cli/templates/preview/lib/boot.js` 的 `injectBaseCss` 无条件注入它；文件预览则按偏差 2 的条件在两套样式表里选。

### 4. 缺图的诊断指到图片路径，不指到源声明

最小输入：同 W01。

期望：m2-fence.md 要求“构建时必须报错、定位到源声明”，也就是 `main.html` 第 2 行写 `src="icons/missing.png"` 的位置。

实际：诊断的文件是 `icons/missing.png`，行列是 1:1。W02、W03 相同。

责任位置：`crates/compiler/src/atlas/validate.rs` 的 `assign_and_validate` 只拿到图片键，没有引用它的源位置。

### 5. `var()` 回退值非法时，诊断指到元素而不是声明

最小输入（V250）：

```css
#subject { color: var(--c, red) }
```

期望：`main.html:2:12`，声明所在的位置。

实际：五个入口都报 `FenceBadCssValue`，消息是 `color: var(--c, red) resolves to an unsupported value: red`，位置是 `main.html:4:27`，即命中这条规则的元素。V251（`border-radius: var(--x, 8)`）、V252（`padding: var(--p, 10%)`）相同。

责任位置：`crates/fence/src/clip_check/variable_values.rs`，位置取的是节点的 `span.start`。

### 6. 组件里的 `data-fill` 提醒只在整包入口出现

最小输入（W07）：页面用 `<bad-panel></bad-panel>`，组件模板里有一个带 `data-fill="items"` 的列表，没有模拟脚本。

期望：同一份输入，五个入口给出同样的提醒。

实际：整包 `check` 和 `build` 有 `PreviewDataFillWithoutSim`，单页三个入口没有。

责任位置：`crates/compiler/src/lib.rs` 的 `compile_page` 只对页面本身调用 `missing_simulation`；`bundle.rs` 的 `analyze` 对每个页面和组件文件都调用。

### 7. 整包入口的诊断文件名多一个 `./`

整包入口报 `./main.html`、`./components/bad-panel.html`，单页入口报 `main.html`。只影响按文件名比对诊断的工具，驱动的判定不把它当差别。

责任位置：`crates/project/src/manifest.rs` 的 `Package::pages` 用目录名拼页面路径，默认包的目录是 `.`；单页入口用 `relative()`。

## 待裁决的写法

标准 CSS 里成立、围栏说明没有讲清收不收的写法，共 26 条，只记录现状。Chromium 一列是同一句声明写在标准模式页面里的结果。汇总表逐条列出了每条的五个入口结果，这里按主题归并。

| 组 | 写法 | 围栏现状 | Chromium | 要定的事 |
| --- | --- | --- | --- | --- |
| A | 根节点是否铺满视口、行高取什么、没登记默认字体时用什么字体 | 取决于旧编译器读不读得懂页面 | — | 哪一边是承诺的行为。如果新路径是，默认首屏模板要自己声明高度和行高；如果旧路径是，`viewport_pages` 的判定要换成围栏的判定 |
| B | `background: url(icons/badge.png) no-repeat`、`#fff url(...)`、底色加渐变、位图加位置和尺寸（V260–V263） | 全部拒绝，`FenceBadCssValue` | 全部接受 | `background` 简写收哪些组合。诊断说“fence.md 的背景一节列出了可接受的形式”，那一节没有列简写 |
| C | `border-top-width`、`border-top-style`、`border-top-color`（V264–V266） | 全部拒绝，`FenceUnknownCssProp` | 全部接受 | fence.md 写“各边可以分别声明宽度、线型与颜色”，注册表里只有各边的简写 |
| C | `border-style: none solid dashed none`、`border-color` 四个值（V267–V268） | 全部拒绝 | 全部接受 | `border-width` 收 1 到 4 个值，同族的 `border-style` 和 `border-color` 只收一个 |
| C | `gap: 4px 8px`（V269） | 拒绝 | 接受 | “长写只收单值”是否包括 `gap` 的行列双值 |
| D | `border-radius: 8PX`、`width: 10PX`、`font-size: 2Vmin`、`rotate(45DEG)`、`BORDER-RADIUS`、`DISPLAY`（V254–V259） | 全部拒绝。属性名大写时报的是“属性不在围栏中” | 全部接受 | 属性名、单位、关键字是否按 CSS 规范不区分大小写。旧编译器不区分 |
| E | `width: 10px !important`（V270） | 拒绝，消息是“单个值，收到了多个记号” | 接受 | `!important` 在不在围栏内；不在的话诊断要点明 |
| F | `animation: missing 500ms linear`，没有同名的 `@keyframes`（V271） | 接受，无提醒 | 接受，不播放 | 是否应当告警 |
| G | `opacity: 50`、`1.5`、`-0.5`（V272–V274） | 接受 | 分别算作 1、1、0 | 越界数字拦不拦；不拦的话运行时也按 0 到 1 截断 |
| H | `box-shadow: 2px 3px`、`text-shadow: 0 0 2px`，省略颜色（V275–V276） | 接受 | 接受，用当前文字色 | 运行时取什么颜色 |
| H | `filter: grayscale(1) brightness()`，参数留空（V277） | 接受 | 接受，按 1 算 | 运行时是否也按 1 算 |
| I | `:nth-child(-n+2)`（V278） | 拒绝并阻断构建 | 接受，命中前两个子元素（这条是选择器，单独实测，不在矩阵里） | `An+B` 以负号开头是标准写法。fence.md 写的是“语法越界时选择器不匹配”，和实现不符 |
| I | 正文只有一段文字，没有根节点（V279） | 五个入口接受，游戏能加载 | — | 使用说明要求“在 body 中放一个 div 根节点” |
| J | `transition: border-radius 200ms`（R38、K23） | 拒绝，`FenceTransitionUnsupportedProp` | 接受 | 圆角是否应当可以过渡。fence.md 的可动通道清单没有它，游戏界面里这种写法很常见 |

A 组的两个事实：默认首屏在游戏里铺满视口，在工作台里不铺满；没有登记默认字体时，新路径的浏览器预览用 Times New Roman，Godot 用系统的无衬线字体（探针实测，未登记字体的工作区不在本次矩阵里）。登记默认字体后，两个预览入口都是登记的字体。

## 没有发现偏差的部分

- 单行圆角：24 条合法写法五个入口全部通过，覆盖 1 到 4 个值、斜线分隔的两组值、百分比、视口单位、`env()`、行内、`:hover`、外链样式表、`var()`、滑块手柄、图片、组件模板。14 条非法写法被五个入口拦住，位置都指到声明。
- 组合样式：21 条合法写法通过，7 条非法写法拦住。圆角合法而另一条规则里写了非法值时（C28），诊断指到那条非法规则，没有牵连圆角。
- 运行时切类：18 条合法写法通过，包括只靠运行时挂类才生效的复合选择器、滤镜和透明度过渡、运行时合成的 `aria-checked`。运行时挂类造成 px 与 % 两种端点时构建通过（K12），与 fence.md 的说明一致。旧版首屏加 `#swatch.selected`（K18）走旧路径，同样通过。这里核对的是构建结论；挂类之后的实际画面由 P04 验收里的 GDScript 改类覆盖，本记录没有重复。
- 长写与简写：129 条合法写法通过，124 条非法写法被五个入口拦住，只有 V250–V252 的位置不对（偏差 5）。被移出围栏的值写在长写和简写里都报错：`border`、`border-top` 等简写里的 `double` 和 `dotted`，`background-size: stretch`，`padding: 14px 6 16px 6`，命名色。
- M2 的 597 个正例和 101 个反例在新增的三个入口上结论不变。

## 顺带看到的说明与实现不一致

不涉及入口之间的结论，留给修文档时一并处理。

- fence.md 的 `:nth-child` 一节写语法越界时“选择器不匹配”，实现是报错并阻断构建。
- fence.md §5.4 写含 `var()` 的值“打包期跳过字面值校验”，实现会校验回退值（V250–V252 被拦住就是这条校验）。
- fence.md §7 列的合法颜色格式没有 4 位十六进制，围栏和运行时都接受 `#1234`，Chromium 也接受。
- 围栏拒绝无单位长度时给的理由是“浏览器会丢弃”。这只在标准模式的页面里成立；页面没有 `<!doctype html>` 时浏览器会接受 `width: 100`。默认首屏模板带 doctype。

## 复跑

在仓库根目录执行。第一条构建开发包，第二条重跑全部并重写本目录的 report.json 和 summary.md，约 8 分钟。只跑指定用例时在末尾加 `--only R02,W01`，只列用例加 `--list`。

```sh
cargo build --locked -p yio -p yio-godot -p yio_ffi_c
python tools/catalog/entry_points.py target/debug/yio.exe docs/evidence/entry-points --browser --godot
```

`--godot` 需要与 `.godot-version` 同版本的标准版 Godot，默认在 `GODOT_BIN`、`.tools/godot` 和 `PATH` 里找。每次启动都放在独立桌面上，不出现在当前屏幕。`--browser` 需要 Playwright。

改动了判定逻辑后运行 `python tools/test_entry_points.py`。它把入库的这份报告重放过一遍汇总，并检查判定规则，不需要启动 Godot，CI 也会运行。
