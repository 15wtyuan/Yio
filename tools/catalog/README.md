# M2 标本索引

[标本定义](specimens.tsv)按结构、布局、绘图、文字、控件、动画、组件、宿主和工程验收给出稳定 ID、旧馆出处、可复跑的操作和通过条件。同一旧页面可以为多件标本提供参考。一个现行注册项在[围栏映射](coverage.tsv)中只有一个主标本。

要查某条声明出现在哪个标本，或某个 SDK 操作由哪个工程用例验证，可查作者写法、SDK 调用及旧馆操作逐项表。[版本 6 覆盖清单与实测](../../docs/evidence/m2-museum/coverage-followup/README.md)

从仓库根目录校验索引，需 Python 3 和仓库指定的 Rust 工具链。

每个独立验收页面在本类取得一个编号，列入首页。标本页只提供一个指回目录的导航按钮。新增页面或变更围栏映射后运行 `python tools/catalog/home.py`，同步首页标题、分类与检索词，例如可以搜 `S04`、属性选择器或 `[attr=value]`。校验会拒绝未列出的页面和标本之间的跳转。

`python tools/catalog/accepted.py <CLI> <报告目录>` 把每项 CSS 属性、简写与已注册的关键字写成真实工作区页面，分别使用行内、样式表和状态规则，再执行 check 和 build。`python tools/catalog/diagnostics.py <CLI> <报告目录>` 检查反例的退出码、源码位置以及上一份成品的散列。两份报告分别写入 E01-accepted.json 和 E01.json。

`python tools/catalog/diagnostic_codes.py <CLI> <报告目录>` 从编译器和围栏的源码枚举诊断码，为每个码建立独立工作区，核对 check 和 build 的严重级别、退出码和文件位置。E01-codes.json 保留源输入和完整诊断。更新注册表或诊断文案时，加上 `--write-museum` 从本次实际输出生成 E06「诊断码实录」中的卡片。

`python tools/catalog/entry_points.py <CLI> <报告目录> [--browser --godot]` 把同一批正反例分别送进五个入口：整包 `check`、单页 `check`、单页 `build`、整包 `build` 和 `preview`。用例来自上面前两份驱动，再加上单行圆角、组合样式、运行时切类、无效长写与简写、工作区级校验五个家族。每条用例记下预期出处、声明位置，以及各入口的退出码、诊断和构建路径。report.json 是完整记录，summary.md 是汇总，`--only R02,W01` 重跑指定用例，`--list` 只列出用例。`--browser` 用无头 Chromium 量同一首屏在 `yio preview` 写出的文件和 `yio preview --serve` 工作台里的差别；`--godot` 用标准版 Godot 加载构建产物，每次启动都放在独立桌面上。退出码 1 表示有用例与预期不符，或明确要求的阶段测出了问题；2 表示有明确要求的阶段没能运行。命令行只以退出码 1 算作围栏拒绝，崩溃等异常退出单独记为执行异常。[实测记录](../../docs/evidence/entry-points/README.md)

~~~powershell
python tools/catalog/check.py
python tools/catalog/check.py --legacy E:/workspace/Yio_old/showcase/showcase
python tools/catalog/check.py --target --museum
~~~

第一条从编译后的围栏表枚举标签、角色、内容属性、必需子部件、CSS 长写与简写、关键字和过渡属性。它也读取全局属性、控件属性、伪类、长度单位、安全区变量、渐变、裁剪、变换、滤镜、缓动、诊断码、事件、Godot 舞台接口和 CLI 命令。从 `Yio.Nodes.cs` 提取公开类型与成员，同名重载共用一个检索词。例如，`NodeStyle.SetVar` 定位 S03，`Container.ScrollToPage` 定位 L05。缺失、过时及重复的主归属会使检查失败。索引指出验收位置，具体场景和实测结果由各标本记录。

第二条可选，显式比对旧馆所有独立页面、组件模板和 lab.html 内实际有标题的章节。第三条要求映射中的 add 已进入注册表、remove 已退出，并要求每个计划编号都有正式页面和唯一的目录入口。第一条也检查已有页面和目录相符，并分别列出待实现的注册变更与页面数量。值的解析器从关键字枚举改为复合语法时，同步更新登记与相应标本用例。

新能力先分配主标本，再为每个可枚举项添加 ID、keep/add/remove、family 和 members 四列。同一行以空格分隔成员，含空格的成员加双引号。运行结果、构建版本、设备和证据另行记录，校验索引通过仅表示登记完整。

## E02 资源驻留与热重载

在仓库根目录运行下列命令，把开发包中的 CLI 和本机 Godot 路径传给资源探针。使用新的临时目录作为 `-Scratch`，探针在其中创建一份游戏工作区。

~~~powershell
pwsh -File tests/consumer/resources.ps1 -Cli <yio.exe> -Godot <godot.exe> -Scratch target/e02-run -CaptureDirectory target/e02-proof
~~~

E02.json 记录输入图片与活动清单的 SHA-256。两版分别访问 `icons/a.png`、`icons/b.png`、`icons/a.png`，每一步记录实际加载数、逐出数、驻留页数和屏幕像素。最后的 hotReload 数组来自同一进程连续加载两份清单。resources-first.png 与 resources-revised.png 对应两次采样的最后一帧。

Godot C# 宿主按页的最近使用时间执行延迟逐出。运行 `python tests/consumer/museum_host.py <开发包目录> <Godot路径> <报告目录> E02Cache`，探针在标本里错峰隐藏 A 和 B，再重新显示。E02Cache.json 记录冷却秒数、各步驻留页与新增逐出，E02Cache-reloaded.png 保存两页重载后的实际帧。首页 E07「图集页冷却」可手工重做这些操作。
