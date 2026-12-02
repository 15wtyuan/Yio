# #37 五入口复验

同一份源码分别运行整包 `check`、单页 `check`、单页 `build`、整包 `build` 和文件 `preview`。基线使用干净的 `e06e759` 和该提交构建的 CLI 0.2.1。1,075 个用例中有 10 个偏离原预期，另有 26 个 V 系列用例在 #36 登记为待裁决。[本次基线](baseline.md) · [基线逐项记录](baseline.json) · [#36 原始记录](../entry-points/README.md)

修复后，五个入口各自放行 796 个合法页、拦住 277 个非法页，另外两个待裁决的无色阴影写法均被接受。共 5,375 次执行，误放、误拦、诊断错位和执行异常均为 0。M2 的 199 条声明分别用行内、规则和状态选择器运行，597 个正例、101 个反例和 50 个登记诊断码全部通过。[修复后的汇总](summary.md) · [逐入口结果](report.json) · [M2 正例](m2/E01-accepted.json) · [M2 反例](m2/E01.json) · [M2 诊断码](m2/E01-codes.json)

| 基线用例 | 判据与修复 |
| --- | --- |
| W01–W03 | `img src`、背景、九宫格引用的精灵须在一个图集中。两个检查、两个构建和预览都报 `SpriteMissingFromAtlas`，位置落在 HTML 属性或 CSS 声明。外链样式和组件保留自身的源位置。 |
| W04–W06 | 字体文件须存在且可解析，图集目录须存在。五个入口检查相同的工作区登记，诊断指向 `yio.workspace.json` 中出错的字段值。 |
| W07 | 组件声明 `data-fill` 且没有模拟脚本时，五个入口都通过并给出 `PreviewDataFillWithoutSim`，指到组件中的该属性。 |
| V250–V252 | 颜色、圆角、内边距的 `var()` 回退值须落在属性值域内。诊断指到消费变量的声明。矩阵中的三例均为 `main.html:2:12`。 |

W01–W03 的补充回归覆盖变量图片引用。图集键使用消费声明所在样式表的目录，缺图指到该声明。两份外链样式用同一个继承变量分别取同名图片时，标准宿主会分别取图。Chromium 158 的文件预览与直接打开的原始 HTML 均复用 DOM 中第一个元素的图片。分用两个变量名可得到一致结果。[两张图、两份样式表及采样](variable-images/README.md)

### 页面、产物与实际帧

新单页和整包均消费围栏编译的二进制。文件预览与工作台使用同一套基础样式。标准 Godot 和两种浏览器预览的页面 `div` 根默认铺满视口，作者可覆盖尺寸与盒模型。行高默认 `normal`，新版首屏模板显式设置 `line-height:1`。已有游戏保留未声明行高的旧 HTML 时，可在根样式加上该声明来维持原首屏标题的 32 px 高度。

R01 默认首屏、R02 加 `border-radius:8px`、R03 加 `letter-spacing:1px` 的四个读数来源为文件预览、工作台、标准 Godot 加载整包以及加载单页。设计视口 760×400，三页的根均为 760×400，标题高 32，色块位于 (40,90)，大小 160×44。另一个对照页在两次构建之间改宽，游戏依次量到 160 和 91，确认两次加载各自的产物。

圆角页像素采自真实帧。色块四角各向内 1 px，Chromium 和两次 Godot 加载均为页面底色 `#182822`，上边中点与中心为 `#e5ad60`。方角对照的六点均为 `#e5ad60`。上一份产物分别由“先整包后单页”和“只整包”产生，写入非法声明后，五个入口均退出 1，两种顺序都保留构建目录摘要并重新加载成功。[浏览器圆角帧](rounded-file.png) · [整包游戏帧](rounded-whole.png) · [单页游戏帧](rounded-single.png)

单页描述符把二进制、字体及图集固定到同一资源快照。清空输出后，先单独构建使用 `img src` 的页面，再换图并单独构建使用外链 CSS 和 `var(--art)` 的页面。标准宿主两次均加载到对应资源，48×48 色块的采样依次为 `#338855`、`#7755aa`。使用较早开发包的游戏执行 `yio upgrade` 可安装认识新描述符的宿主，已经产出的页面仍可读取。

最新五入口和 M2 复验使用 `4070c05` 的开发包。游戏安装后，`.yio/` 和 `addons/yio/` 中的 `fence.md` 与 `使用说明.md` 均与源码逐字节相同，摘要见报告的 `cli.sha256` 和 `installed_docs`。评审回归覆盖发布失败、PCK 独立加载、.NET 页面布局、非默认设计尺寸命中以及撤下页面和图集后的导出。[评审与复跑命令](review/README.md) · [改名页面的修复前后对照](review/retired-export/README.md)

### 26 个待裁决用例的处理

| 用例 | 当前契约、替代写法与影响 |
| --- | --- |
| V254–V259 | 属性和单位按注册拼写，例如 `border-radius:8px`、`rotate(45deg)`。如果以后接收大小写变体，围栏与运行时须一起归一属性名、单位和关键字，并保留自定义属性名的大小写。 |
| V260–V263 | `background` 简写一次接收一种填充。组合底色、位图、尺寸或重复时分别写 `background-color`、`background-image`、`background-size`、`background-repeat`。`background-position` 在子集外。 |
| V264–V269 | 用 `border-top:2px dashed #80b6a0` 指定单边。四边可以分别写各边简写。`border-width` 收一至四值，`border-style` 和 `border-color` 各收单值。两种间距可分别写 `row-gap` 和 `column-gap`。 |
| V270–V271 | `!important` 越界，修复方式是用选择器优先级与源码顺序控制层叠。缺少同名关键帧的 `animation:missing 500ms linear` 通过且不播放。如果新增拼写告警，需要在页面和组件动画表合并后判定。 |
| V272–V274、V277 | `opacity:50` 和 `1.5` 限幅到 1，`-0.5` 限幅到 0，两端像素一致。Chromium 的 `grayscale(1) brightness()` 与显式系数 1 均为灰色。标准 Godot 对空参、显式 1 和显式 0 均输出原色，整组滤镜绘制归 #39。[最小页、两帧读数及复跑方法](values/README.md) |
| V275–V276 | 无色阴影可通过围栏，盒阴影默认色在两端不同，文字阴影在本次 Godot 帧里没有可见效果。是否让省略色随继承的文字色和运行时变色变化，需要同时确定共享样式语义；标准宿主绘制归 #39。两端复用同一个含显式颜色和无阴影对照的页面。[最小页、像素与复跑方法](shadow/README.md) |
| V278–V279 | `:nth-child(-n+2)` 属于已承诺的 An+B 语法，命中前两个元素。纯文字缺少 UI 根元素，使用 `<div>文字</div>`。 |

R38、K23 的 `transition:border-radius 200ms` 超出现有可动通道，两例仍须报 `FenceTransitionUnsupportedProp`。是否扩展圆角动画涉及插值通道。本次确认静态圆角的接受、加载与实际像素。

### 与 #39 候选宿主交叉复验

使用并行 [PR #58](https://github.com/15wtyuan/Yio/pull/58) 的 Windows CI 包，提交 `4b091f21`。解包后按发布清单核对了全部 10 个文件。两项复验都使用上文同一个 HTML、标准 Godot 4.7.2 的私有桌面和 Chromium 145。[CI 运行](https://github.com/15wtyuan/Yio/actions/runs/46606187609) · [工件与二进制摘要](peer-render/provenance.json)

| 页面与构建方法 | 候选宿主实测 |
| --- | --- |
| [阴影页](shadow/main.html)，用 #58 CLI 原样整包构建 | 文字阴影已可见。省略色与显式黑相差 0 个像素，与显式文字色相差 193 个像素，与无阴影相差 217 个。浏览器的省略色等于文字色。盒阴影省略色仍为 `#a7a7a7`，浏览器为 `#80b6a0`。[逐项读数](peer-render/shadow/result.json) · [游戏帧](peer-render/shadow/godot.png) |
| [取值页](values/main.html)，用 #37 编译后加载到 #58 宿主 | #58 自带 CLI 的五个入口均在第 13 行拒绝负步长选择器。分别初始化两个独立游戏，在 #37 游戏构建整包，仅复制生成的 `yio/` 与 `yio_resources/` 到 #58 游戏，核验加载的 DLL 仍属 #58。空参、显式 1、显式 0 的三个滤镜色块两端均为 `#7e7e7e / #7e7e7e / #000000`，250 ms 后复测相同。[#58 独立诊断](peer-render/native-rejections.json) · [来源、包摘要及两帧读数](peer-render/values/result.json) · [游戏帧](peer-render/values/godot.png) |

这次交叉加载验证了 V277 在候选绘制后端的实际像素。V275–V276 仍需确定省略颜色是否跟随继承的文字色，再用阴影页复验。

### 复跑

准备仓库指定的 Rust、标准 Godot、Playwright Chromium 和 Pillow。Windows 图形验收另需 pywin32，脚本会使用私有桌面。

```powershell
cargo build --locked -p yio -p yio-godot -p yio_ffi_c
$cli = 'target/debug/yio.exe'
python tools/catalog/entry_points.py $cli target/fence-parity --browser --godot --capture
python tools/catalog/accepted.py $cli target/fence-parity
python tools/catalog/diagnostics.py $cli target/fence-parity
python tools/catalog/diagnostic_codes.py $cli target/fence-parity
python tools/test_entry_points.py
```
