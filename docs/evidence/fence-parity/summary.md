# 入口核对：同一批正反例过围栏、单页构建和整包构建

被测提交 `eaba73cfb541`，命令行 `0.2.1`，SHA-256 `e0cf937cba52190ad1463836889c16b6e694d41dac9eaf51ce79bc546971df8f`。1075 个用例各过 5 个入口，每次从同一份已知可用的构建开始。

退出码 0：没有与预期不符的地方。

```sh
python tools/catalog/entry_points.py <开发包>/yio.exe <报告目录> --browser --godot --capture
```

## 各入口的结论

合法用例应当在每个入口通过，非法用例应当在每个入口被拦住并指到源声明。待裁决的写法只记录现状。环境异常是命令行以退出码 2 结束的运行；执行异常是它以其他状态退出的运行，比如崩溃（101）或被信号终止。两种都不算拦住。

| 入口 | 合法·通过 | 合法·被拒 | 非法·拦住 | 非法·放行 | 待裁决·接受 | 待裁决·拒绝 | 环境异常 | 执行异常 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `check` | 796 | 0 | 277 | 0 | 2 | 0 | 0 | 0 |
| `check main` | 796 | 0 | 277 | 0 | 2 | 0 | 0 | 0 |
| `build main` | 796 | 0 | 277 | 0 | 2 | 0 | 0 | 0 |
| `build` | 796 | 0 | 277 | 0 | 2 | 0 | 0 | 0 |
| `preview main` | 796 | 0 | 277 | 0 | 2 | 0 | 0 | 0 |

## 用例构成

| 家族 | 合法 | 非法 | 待裁决 | 预期出处（文档，然后是执行它的代码） |
| --- | --- | --- | --- | --- |
| 单行圆角（R） | 24 | 14 | 0 | crates/cli/templates/使用说明.md 根节点大小取自视口；docs/design/fence.md §5.2 BorderRadius；docs/design/fence.md §5.1 文本；docs/design/fence.md §2.1 link rel=stylesheet；docs/design/fence.md §5.4 自定义属性与 var()；docs/design/fence.md Control CSS；docs/design/fence.md §2.4 自定义元素；docs/design/fence.md §5.2 长度形态门；docs/design/fence.md §5.1 属性白名单；docs/design/fence.md §5.1 动画，停靠点可动属性；docs/design/fence.md §5.1 动画，过渡可动通道。执行的代码：7 个代码文件，见 report.json 的 `source` |
| 组合样式（C） | 21 | 7 | 0 | docs/design/fence.md §5.2 BorderRadius；docs/design/fence.md §5.1 clip-path；docs/design/m2-fence.md 围栏怎样判定通过；docs/design/fence.md §5.1 文本换行控制；docs/design/fence.md §5.2 长度形态门。执行的代码：`crates/fence/src/value_check.rs`、`crates/fence/src/clip_check.rs` |
| 运行时切类（K） | 18 | 7 | 0 | docs/design/fence.md §1.2、§3.2；crates/cli/templates/使用说明.md 用 class 换样式；docs/design/fence.md §7 FenceLayoutTransitionEndpoint；docs/design/fence.md §5.1 z-index 声明位硬门；docs/design/fence.md §5.2 长度形态门；docs/design/fence.md §5.1 动画，过渡可动通道；docs/design/fence.md §5.1 选择器。执行的代码：5 个代码文件，见 report.json 的 `source` |
| 长写与简写（V） | 135 | 142 | 2 | docs/design/fence.md §5.2 长度形态门；docs/design/fence.md §5.1 属性白名单；docs/design/fence.md §7 值域门，颜色；docs/design/fence.md §5.1 动画，过渡可动通道；docs/design/fence.md §5.1 视觉、滤镜；docs/design/fence.md §5.1 clip-path；docs/design/fence.md §5.4 自定义属性与 var()；docs/design/fence.md §5.1 at-rule；docs/design/fence.md §5.1 选择器；crates/cli/templates/使用说明.md 页面根元素。执行的代码：7 个代码文件，见 report.json 的 `source` |
| 工作区级校验（W） | 1 | 6 | 0 | crates/cli/templates/使用说明.md 整包资源；crates/cli/templates/使用说明.md 浏览器预览工作台。执行的代码：`crates/compiler/src/bundle.rs analyze` |
| M2 正例（A） | 597 | 0 | 0 | docs/design/fence.md §5.1–5.2；tools/catalog/coverage.tsv。执行的代码：`crates/fence/src/schema/css.rs` |
| M2 反例（D） | 0 | 101 | 0 | docs/design/m2-fence.md 已登记的反例；docs/evidence/M2.md E01。执行的代码：`tools/catalog/diagnostics.py` |

## 与预期不符的地方

同一根因的用例合并成一行。最小输入是那一行第一个用例的写法，完整页面和各入口的诊断见 report.json。

| 类型 | 根因 | 用例数 | 涉及的入口 | 首个用例 | 最小输入 |
| --- | --- | --- | --- | --- | --- |
| — | — | 0 | — | — | 没有发现偏差 |

## #36 登记的待裁决写法

逐项复核后的预期列在结论栏。已定的合法和越界写法同时计入上方回归。

Chromium 一列是同一句声明写在标准模式页面里的结果：接受还是整条丢弃，以及该属性的计算值。

| 用例 | 写法 | 围栏现状 | Chromium | 结论 |
| --- | --- | --- | --- | --- |
| V254 | `border-radius: 8PX` | 全部拒绝 | 接受，8px | 当前越界，使用登记的小写属性名和单位 |
| V255 | `width: 10PX` | 全部拒绝 | 接受，10px | 当前越界，使用登记的小写属性名和单位 |
| V256 | `font-size: 2Vmin` | 全部拒绝 | 接受，14.4px | 当前越界，使用登记的小写属性名和单位 |
| V257 | `transition: opacity 200MS` | 全部拒绝 | 接受，opacity 0.2s | 当前越界，使用登记的小写属性名和单位 |
| V258 | `transform: rotate(45DEG)` | 全部拒绝 | 接受，matrix(0.707107, 0.707107, -0.707107, 0.707107, 0, 0) | 当前越界，使用登记的小写属性名和单位 |
| V259 | `BORDER-RADIUS: 8px` | 全部拒绝 | 接受，8px | 当前越界，使用登记的小写属性名和单位 |
| V260 | `background: url(icons/badge.png) no-repeat` | 全部拒绝 | 接受，rgba(0, 0, 0, 0) url("icons/badge.png") no-repeat scroll 0% 0% / auto  | 越界 |
| V261 | `background: #fff url(icons/badge.png)` | 全部拒绝 | 接受，rgb(255, 255, 255) url("icons/badge.png") repeat scroll 0% 0% / auto p | 越界 |
| V262 | `background: #354e45 linear-gradient(90deg,#354e45,#8bbda1)` | 全部拒绝 | 接受，rgb(53, 78, 69) linear-gradient(90deg, rgb(53, 78, 69), rgb(139, 189,  | 越界 |
| V263 | `background: url(icons/badge.png) center / cover no-repeat` | 全部拒绝 | 接受，rgba(0, 0, 0, 0) url("icons/badge.png") no-repeat scroll 50% 50% / cov | 越界 |
| V264 | `border-top-width: 2px` | 全部拒绝 | 接受，0px | 越界 |
| V265 | `border-top-style: dashed` | 全部拒绝 | 接受，dashed | 越界 |
| V266 | `border-top-color: #80b6a0` | 全部拒绝 | 接受，rgb(128, 182, 160) | 越界 |
| V267 | `border-style: none solid dashed none` | 全部拒绝 | 接受，none solid dashed none | 越界 |
| V268 | `border-color: #80b6a0 #354e45 #8bbda1 #172b22` | 全部拒绝 | 接受，rgb(128, 182, 160) rgb(53, 78, 69) rgb(139, 189, 161) rgb(23, 43, 34) | 越界 |
| V269 | `gap: 4px 8px` | 全部拒绝 | 接受，4px 8px | 越界 |
| V270 | `width: 10px !important` | 全部拒绝 | 接受，10px | 越界 |
| V271 | `animation: missing 500ms linear` | 全部接受 | 接受，0.5s linear missing | 合法 |
| V272 | `opacity: 50` | 全部接受 | 接受，1 | 合法 |
| V273 | `opacity: 1.5` | 全部接受 | 接受，1 | 合法 |
| V274 | `opacity: -0.5` | 全部接受 | 接受，0 | 合法 |
| V275 | `box-shadow: 2px 3px` | 全部接受 | 接受，rgb(128, 182, 160) 2px 3px 0px 0px | 省略阴影色时的绘制行为，见 #39 |
| V276 | `text-shadow: 0 0 2px` | 全部接受 | 接受，rgb(128, 182, 160) 0px 0px 2px | 省略阴影色时的绘制行为，见 #39 |
| V277 | `filter: grayscale(1) brightness()` | 全部接受 | 接受，grayscale(1) brightness(1) | 合法 |
| V278 | `.child:nth-child(-n+2)` | 全部接受 | 未测 | 合法 |
| V279 | `正文只有一段文字，没有根元素` | 全部拒绝 | 未测 | 越界 |

## 合法用例走的是哪条构建路径

路径按三个入口记：单页构建、整包构建、预览。L 是旧编译器能读的页面（旧版 JSON，预览用 preview.css），F 是二进制页面包（预览用 fence-preview.css）。

| 家族 | 全程 L | 全程 F | 入口之间不一致 |
| --- | --- | --- | --- |
| 单行圆角 | 0 | 24 | 0 |
| 组合样式 | 0 | 21 | 0 |
| 运行时切类 | 0 | 18 | 0 |
| 长写与简写 | 0 | 135 | 0 |
| 工作区级校验 | 0 | 1 | 0 |
| M2 正例 | 0 | 597 | 0 |

## 两个预览入口

同一页分别放在 `yio preview main` 写出的文件和 `yio preview --serve` 工作台里，用无头 Chromium 量，视口 760×400。矩形依次是 x、y、宽、高。

| 页面 | 入口 | 根节点矩形 | 标题矩形 | 正文字体 | 正文行高 |
| --- | --- | --- | --- | --- | --- |
| default | preview 文件 | 0、0、760、400 | 40、40、680、32 | Reference, sans-serif | normal |
| default | --serve 工作台 | 0、0、760、400 | 40、40、680、32 | Reference, sans-serif | normal |
| rounded | preview 文件 | 0、0、760、400 | 40、40、680、32 | Reference, sans-serif | normal |
| rounded | --serve 工作台 | 0、0、760、400 | 40、40、680、32 | Reference, sans-serif | normal |
| letter-spacing | preview 文件 | 0、0、760、400 | 40、40、680、32 | Reference, sans-serif | normal |
| letter-spacing | --serve 工作台 | 0、0、760、400 | 40、40、680、32 | Reference, sans-serif | normal |

## Godot 实测

Godot `4.7.2.stable.official.ed1daf0bf`，首屏和圆角页使用真实渲染窗口，其余无窗口加载，进程运行在独立桌面上。矩形依次是 x、y、宽、高。每一步构建之后立即加载它写出的产物。三个首屏在两种构建之后都应当加载成功；缺图的页面是负例，两种构建都应当拒绝它；对照页在两次构建之间被改过，整包产物的色块宽 160，单页产物的宽 91，两行各自量到的必须是自己的那个。

| 页面 | 入口 | 加载 | 根节点矩形 | 标题矩形 | 色块矩形 | 日志 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| default | 整包构建 | 成功 | 0、0、760、400 | 40、40、680、32 | 40、90、160、44 | — |
| default | 单页构建 | 成功 | 0、0、760、400 | 40、40、680、32 | 40、90、160、44 | — |
| rounded | 整包构建 | 成功 | 0、0、760、400 | 40、40、680、32 | 40、90、160、44 | — |
| rounded | 单页构建 | 成功 | 0、0、760、400 | 40、40、680、32 | 40、90、160、44 | — |
| letter-spacing | 整包构建 | 成功 | 0、0、760、400 | 40、40、680、32 | 40、90、160、44 | — |
| letter-spacing | 单页构建 | 成功 | 0、0、760、400 | 40、40、680、32 | 40、90、160、44 | — |
| 缺图的页面 | 整包构建 | 被围栏拒绝 | | | | |
| 缺图的页面 | 单页构建 | 被围栏拒绝 | | | | |
| 对照页 | 整包构建 | 成功 | 0、0、760、400 | 40、40、680、32 | 40、90、160、44 | — |
| 对照页 | 单页构建 | 成功 | 0、0、760、400 | 40、40、680、32 | 40、90、91、44 | — |
| 上一次成功资源（先整包后单页构建） | 非法页的退出码：check 1，check main 1，build main 1，build 1，preview main 1；构建产物没有变化 | 圆角页仍可加载 | 0、0、760、400 | — | 40、90、160、44 | — |
| 上一次成功资源（只整包构建） | 非法页的退出码：check 1，check main 1，build main 1，build 1，preview main 1；构建产物没有变化 | 圆角页仍可加载 | 0、0、760、400 | — | 40、90、160、44 | — |

整包发布失败退出 2，失败前后色块宽分别为 91.0 / 91.0 px。独立游戏挂载 PCK 后加载为 True，色块宽 91.0 px。
省略兼容字段的加载结果为 True。无效快照的诊断为 `invalid generation in res://yio/main.json`。

## 实际帧采样

| 页面 | 入口 | 左上 | 右上 | 左下 | 右下 | 上边 | 中心 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| default | Chromium | e5ad60 | e5ad60 | e5ad60 | e5ad60 | e5ad60 | e5ad60 |
| rounded | Chromium | 182822 | 182822 | 182822 | 182822 | e5ad60 | e5ad60 |
| default | 整包构建 | e5ad60 | e5ad60 | e5ad60 | e5ad60 | e5ad60 | e5ad60 |
| default | 单页构建 | e5ad60 | e5ad60 | e5ad60 | e5ad60 | e5ad60 | e5ad60 |
| rounded | 整包构建 | 182822 | 182822 | 182822 | 182822 | e5ad60 | e5ad60 |
| rounded | 单页构建 | 182822 | 182822 | 182822 | 182822 | e5ad60 | e5ad60 |

仅单页构建，`img src`：精灵中心像素 `338855`，预期 `338855`。

仅单页构建，`background-image:var(--art)`：精灵中心像素 `7755aa`，预期 `7755aa`。

## 怎么读

- report.json 的 `cases` 里，每条用例有预期出处 `source`（先文档、后代码）、声明位置 `where`、各入口的退出码与诊断 `runs`、构建路径 `paths`，以及与预期不符的地方 `findings`。
- `output-changed` 表示一个非法页仍然写出了构建产物，通常是某个入口放行了它的构建。
- 重跑指定用例加 `--only R02,V010`；只列用例不运行加 `--list`。驱动的退出码 1 表示有用例与预期不符，或明确要求的阶段测出了问题；2 表示核对自己没能完成，包括明确要求的阶段没能运行。
