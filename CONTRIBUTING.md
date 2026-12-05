# 参与 Yio 开发

## 首次配置

安装 [rustup](https://rustup.rs/)。Windows 选用 MSVC，并按 rustup 的提示安装 Visual Studio C++ 构建工具。在仓库根目录运行以下命令会启用 [rust-toolchain.toml](rust-toolchain.toml) 指定的 Rust、rustfmt 和 Clippy。

```sh
rustup show active-toolchain
```

在 Windows x64 或 Linux x64 安装 [PowerShell 7](https://github.com/PowerShell/PowerShell#get-powershell)。在仓库根目录的 PowerShell 会话运行以下命令。脚本下载 [.godot-version](.godot-version) 指定的 Godot 官方发行包，核对 SHA-256，将程序解压到本地 `.tools/` 并返回路径。

```powershell
$env:GODOT_BIN = ./tools/install-godot.ps1
cargo test --locked --workspace
```

也可以使用已经安装的同版本 [Godot](https://godotengine.org/download/archive/)。将环境变量 `GODOT_BIN` 设为可执行文件的绝对路径，或让命令行能直接运行 `godot`。Windows 建议使用发行包内的 `_console.exe`。重新打开终端后可再次运行安装脚本取回路径，已有安装会直接复用。

## 提交前验证

从仓库根目录执行以下命令。工作区测试检查围栏、共享布局和 Godot 首帧。随后在 PowerShell 中运行独立游戏验收。

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo check --locked --workspace --all-targets --no-default-features
cargo test --locked --workspace
```

```powershell
./tools/test-consumer.ps1
```

验收脚本从当前源码构建 CLI 和原生库，在系统临时目录里的独立游戏安装开发包，从另一个目录启动 Godot。它检查首屏标题、色块尺寸、重新构建、页面包缺失或损坏时的诊断，以及失败构建对上一份可用包的保留。随后通过 Godot 视口投递两次鼠标点击，核对背包改版前后的物品、详情和选中颜色。最后单独修改游戏数据再次核对结果。

需要核对最终画面时，Windows 验收脚本用 pywin32 创建私有桌面。Linux 使用当前图形会话，CI 通过 Xvfb 提供显示。以下命令生成 [Godot 首屏](docs/evidence/first-screen.png)和背包改版前后的 Godot、Chromium 截图，并核对 Godot 采样像素与 CSS 色值。Chromium 以无头模式运行。也可用 `python -m playwright install chromium` 准备浏览器，省略 `-Browser`。

```powershell
python -m pip install playwright pillow "pywin32; sys_platform == 'win32'"
./tools/test-consumer.ps1 -CaptureDirectory ./target/evidence -Browser "/path/to/chrome"
```

CI 在推送到 `main`、向 `main` 发起 PR 或手动运行时，在 Ubuntu 和 Windows 上执行 Rust 和 Godot 无窗口检查。如需定位环境失败，可直接在 Godot 中打开[冒烟工程](tests/environment/project/project.godot)。

标准版 Godot 的 P04 验收会在仓库外安装插件并构建标本馆，重开两次游戏，与 Chromium 比较六组面板尺寸、按钮位置、计数和像素。运行命令和 GDScript 接线见 [P04 独立游戏示例](examples/native-p04/README.md)。

验证 C# 与标准版共用舞台时，运行两端 P04、库存关闭与回调内换页、输入法会话结束、旧包升级和引擎外绑定测试。[共享页面回放](docs/evidence/m3-shared-pages/README.md) · [统一宿主迁移与验收记录](docs/evidence/m3-unified-host/README.md)

标准版绘制后端另有一组[运行时帧验收](docs/evidence/m3-native-render/README.md)。它在真实视口比较 Chromium 绘制区域与 M2 标本读数，并记录每次修改 shader、切图、显隐和重挂后的第一帧像素与资源计数。

[补给站样例](examples/field-supplies/README.md)给出 SDK 到 GDScript 的类型与事件对照，以及双实例、数值编辑、虚拟列表复用和回调内重挂的回放命令。

[标准 Godot 桌面输入回放](docs/evidence/m3-desktop-input/README.md)用 I02、L05 和 I07 核对文本、系统输入法、滚动吸附、焦点和设计坐标，附有 Windows 私有桌面与 Chromium 对照命令。

标准 Godot 的 [Android 输入回放](docs/evidence/m3-android-input/README.md)使用同一份 I02。准备 JDK 和 Android SDK，将 `JAVA_HOME` 和 `ANDROID_HOME` 指向本机安装目录，从 `adb devices -l` 选取设备序列号赋给 `$serial`。下面从当前源码构建 x86_64 模拟器样例，SDK 需要 NDK 29.0.14206865。测试 ARM64 手机时改用 `aarch64-linux-android` 和 `--abi arm64-v8a`。也可将 `$kit` 设为同一提交的标准发行包解压目录，直接导出包内自带的 Android 原生库。

```powershell
rustup target add x86_64-linux-android
$kit = ./tools/package-dev.ps1 -Profile debug
$engine = ./tools/install-godot.ps1
$templates = ./tools/install-export-templates.ps1 -Standard -Android -TemplateDirectory .tools/templates
python tests/consumer/android_input.py export $kit $engine $templates target/android-ime --abi x86_64
python tests/consumer/android_input.py replay target/android-ime/I02.apk target/android-ime/keys --serial $serial --mode keys
python tests/consumer/android_input.py replay target/android-ime/I02.apk target/android-ime/pinyin --serial $serial --mode pinyin --preedit candidate-bar
python tests/consumer/android_input.py replay target/android-ime/I02.apk target/android-ime/inline --serial $serial --mode pinyin --preedit inline
```

`keys` 用 adb 发送触摸和按键，检查输入、退格、单行提交、多行换行以及切后台后的焦点和光标。`pinyin` 还需要 Pillow、960 × 540 横屏和 Fcitx 5 Android 0.1.3 拼音，驱动直接点系统键盘并截取候选条。用 Fcitx 默认的预编辑模式跑 `candidate-bar`，再将拼音设置中的 Preedit Mode 改为 Composing pinyin，运行 `inline`。其他中文输入法可用 `--mode manual`，按终端提示在设备上操作。导出目录中的 `build.json` 标识引擎、模板、APK 和原生库。每次回放单独写入 `result.json`、应用日志及截图。

复现 Android 编辑桥接的边界情况时，使用同一开发包和标准 Godot 运行以下无窗口回放。它向 I02 注入编辑快照，并用模拟的 Android 编辑缓冲区触发宿主的 Go 回调。回放核对限长粘贴、组合中分段确认，以及切焦或重开同一字段时最终确认的文本和提交次数。逐步读数写入输出目录的 `result.json`。

```powershell
python tests/consumer/android_editor_model.py $kit $engine target/android-editor-model
```

[标准 Godot 多舞台回放](docs/evidence/m3-native-stages/README.md)用 L04、H01 和 H02 核对同一像素的显示与命中、跨视口输入归属、世界投影，以及原生场景重挂后的资源释放。

## 提交变更

一个 PR 说明一个改动的动机，以及复现或验证它的方法。修改可观察行为时，请附上能复现该行为的输入和结果。升级 Godot 测试版本时，同步更新 [.godot-version](.godot-version) 和[官方安装包的校验值](tools/godot.sha256)。

## Godot .NET 验收

完整控件和共享运行时的宿主使用 Godot 4.7.2 .NET 版及 .NET 10 SDK。运行 `./tools/test-managed.ps1` 会下载并核对引擎，在独立游戏安装当前包，从游戏 C# 脚本驱动原生舞台，验证节点、样式、事件、业务回显和页面重开。可传 `-Godot <路径>` 使用已有的同版本 .NET 引擎。

## 标准 Godot 加载检查

需要 Python 3.11，以及与 `.godot-version` 同版本的标准版 Godot；传入 .NET 版会被拒绝。在仓库根目录运行下列命令，从当前源码构建开发包，在系统临时目录里的独立游戏用默认 `yio init` 安装标准宿主，依次加载默认首屏、只加一行 `border-radius: 8px` 的首屏，以及标本索引中的全部标本。每页由单独的 Godot 进程通过实际的 `load_page` 加载，结果分为加载成功、宿主加载错误、缺文件和基础设施失败。

```sh
python tools/load-check.py --capture
```

输出目录默认是 `target/load-check`。其中的 report.json 记录被测提交、工具版本、开发包与页面包的 SHA-256 和逐页结果，summary.md 是同一份结果的汇总。判定按固定顺序进行：每条必测命令（check、preview、build，含单页构建）的退出码为 0，然后首屏和全部标本可加载，最后圆角在游戏和浏览器预览里都画成了圆角。构建失败的一步记为构建失败，即使上一次构建留下的入口仍能加载。退出码 0 表示全部满足，1 表示检查完成但有条件未满足，2 表示检查自身没能完成。浏览器对照需要 Playwright，`--capture` 另需 Pillow，会为每个加载成功的页面保存 Godot 截图并采样色块像素。Windows 上有窗口的 Godot 运行在独立的桌面上，不出现在当前屏幕；其他系统请在 xvfb 下使用。

`--source` 指向另一个检出或工作树，例如基线提交的独立工作树。`--baseline` 传入上一份 `report.json` 时，汇总会列出相对它的逐页变化。基线提交与开发分支的两次记录见[加载检查记录](docs/evidence/load-check/README.md)。

改动判定逻辑后运行 `python tools/test_load_check.py`。它把入库的两次报告重放过一遍判定，不需要启动 Godot，CI 也会运行。

## 入口核对

需要 Python 3.11。在仓库根目录运行下列命令，把 M2 登记的全部正反例和新增的五个用例家族分别送进整包 `check`、单页 `check`、单页 `build`、整包 `build` 和 `preview`。每个用例都从同一份已知可用的构建开始，被拦住的构建因此可以和它之前的产物比对。

```sh
cargo build --locked -p yio -p yio-godot
python tools/catalog/entry_points.py target/debug/yio.exe target/entry-points
```

合法用例应在每个入口通过，非法用例应在每个入口被拦住并指到源声明。退出码 0 表示全部如此，1 表示有用例与预期不符或明确要求的阶段测出了问题，2 表示核对自己没能完成，包括明确要求的阶段没能运行。命令行只以退出码 1 算作围栏拒绝；以其他状态结束的运行，比如崩溃，单独记为执行异常，不算拦住。`--only R02,W01` 重跑指定用例，`--list` 只列出用例。

`--browser` 另需 Playwright，用无头 Chromium 量同一首屏在 `yio preview` 写出的文件和 `yio preview --serve` 工作台里的差别，并记下每条待裁决的声明在 Chromium 里的结果；两个入口都必须量到首屏的根节点、标题和色块，量不到就算这个阶段测出了问题。`--godot` 另需与 `.godot-version` 同版本的标准版 Godot，构建产物由真实的 Godot 进程无窗口加载；每次启动都放在独立桌面上，不出现在当前屏幕。三个首屏在两种构建之后都应当加载成功，每一步构建之后立即加载它写出的产物；另有一张对照页，在两次构建之间把色块改窄，两行各自量到的宽度必须是自己的那个。缺图的页面是负例，两种构建都应当以退出码 1 拒绝它：任何一方放行都算偏差，退出码 2 或异常退出记为执行问题，都不是拦截；两边都拒绝时不再启动 Godot。[提交前的实测记录](docs/evidence/entry-points/README.md)

圆角与排版验收使用以下命令。准备 Pillow，Windows 另需 pywin32。真实窗口通过共享启动器在私有桌面运行。驱动在浏览器文件预览及两份刚构建的游戏画面中分别取色块四角、上边和中心，并比较文件预览、工作台和游戏的根节点、标题与色块矩形。另在只有单页构建的游戏里替换图集源图，核对两次加载的实际像素。

```sh
python tools/catalog/entry_points.py target/debug/yio.exe target/fence-parity --browser --godot --capture
```

改动了判定逻辑后运行 `python tools/test_entry_points.py`。它把入库的报告重放过一遍汇总，并检查判定规则，不需要启动 Godot，CI 也会运行。

## M3 验收读数

`python tools/catalog/m3_museum.py <行为回放的 report.json> <视觉逐 ID 目录> <输出> --stages <舞台报告>` 把标准 Godot 标本馆的两次回放按编号和页面包摘要合成 70 项索引，核对 M2 的 60 组场景、556 步和 1,249 个观测点，任一端未通过时退出码为 1。`python tools/catalog/m3_acceptance.py <输出> windows=<索引> linux=<索引> --table <表>` 把各平台的索引合成一份双端记录，要求同一提交、同一页面包和同一份 M2 基线。CI 的视觉标本步骤只在 Linux 上运行，Windows 的 29 项要在本机跑。[M3 验收记录](docs/evidence/M3.md) · [各平台来源与复跑命令](docs/evidence/m3-acceptance/README.md)

## 桌面打包器

准备带 Tk 的 Python 3.11+，执行 `python -m pip install -r tools/packer/requirements-build.txt`。先用 `./tools/package-dev.ps1 -OutputDirectory ./target/kit` 构建工具，再用 `./tools/package-packer.ps1 -OutputDirectory ./target/kit` 生成同目录的独立桌面程序。Windows 实机回归命令为 `python tests/consumer/packer_windows.py target/kit $env:GODOT_BIN target/desktop-evidence`。安装前述 pywin32 和 Pillow 后，打包器窗口、快捷键和截图都在私有桌面内验证。

## 发行与导出

标准 Godot 插件的候选包由 `Standard Godot plugin` 工作流生成。Android 构建机准备 NDK 29.0.14206865、两个 Rust Android target 与 `ANDROID_HOME` 后，执行 `python tools/export-android.py --native-libraries target/android-libraries`。Windows 和 Linux x64 构建机分别取回同一提交的该目录，运行 `./tools/release.ps1 -AndroidLibraries target/android-libraries`。归档校验包含两个 ELF 的架构、16 KiB 对齐及 SHA-256。正式发行继续使用带版本和校验文件的归档。候选工件按 Actions 的保留期存储，可在对应源码版本重新运行工作流。

消费验收使用下载的归档、标准引擎及其官方模板。安装 Playwright，Windows 另需 pywin32，供共享启动器在私有桌面运行 Godot 和桌面导出物。在仓库运行以下 PowerShell 命令，`$archive` 指向对应平台的 zip 或 tar.gz，`$chrome` 是 Chrome 路径。可追加 `--previous <已解压的旧开发包目录>` 重放升级，包括版本号相同、提交不同的两个候选包。Android 验收需要 JDK、Android SDK 和一台已启动的 adb 设备。脚本将调试示例安装到该设备，并检查游戏实际加载页面后打印的原生版本。

```powershell
$engine = ./tools/install-godot.ps1
$templates = ./tools/install-export-templates.ps1 -Standard -TemplateDirectory .tools/templates
python tests/consumer/plugin.py desktop $archive $engine $templates target/notebook-desktop --browser $chrome
$templates = ./tools/install-export-templates.ps1 -Standard -Android -TemplateDirectory .tools/templates
python tests/consumer/plugin.py android $archive $engine $templates target/notebook-android --browser $chrome
```

各输出目录中的 `result.json` 记录插件和引擎版本、归档及库的摘要、游戏文件保留结果与启动标记。桌面目录包含成品和旁边的 PCK、动态库，Android 目录包含双 ABI 的 `Notebook.apk`。工作流以 `notebook-<平台>-<提交>` 保存成品和记录。在 Linux 解压示例工件后运行 `chmod +x Notebook.x86_64` 恢复程序的执行权限。

标准 Godot 标本馆的 Android 构建在同一工作流的 `museum-android` 作业里。它从同一提交导出带 arm64-v8a 和 x86_64 的 release `Yio-Museum-<版本>-<版本号>-android.apk` 和构建清单，生成桌面参照帧，再在 Android 15 / API 35 的 x86_64 模拟器上冷启动该 APK，回放 S02 的选择与切后台恢复、P04 和 H03 与参照帧的比对，以及 E04 的资源哈希与恢复计数。成品以 `museum-android-apk-<提交>` 保存，参照帧、读数、截图和应用日志以 `museum-android-evidence-<提交>` 保存。

构建机没有显卡，Godot 的出帧速度约为桌面的九分之一。整套 70 项回放在 CI 上需要数小时，还抓不到只存在一帧的读数，因此全套在有显卡的本机模拟器上跑，对象是下载的 APK。[验收记录](docs/evidence/m3-android-museum/README.md)

模拟器须以 `-gpu swangle` 启动。`swiftshader_indirect` 和 Windows 宿主上的 `swangle` 都编不过 Godot 4.7.2 的内置着色器，Windows 本机改用 `-gpu host`。复跑时，`$apk` 是导出的 APK，`$desktop` 是参照帧目录，`$kit` 是解压后的标准开发包。参照帧可以取自同一提交的证据工件，也可以重新生成。第一条设备命令是 CI 的回放，第二条是全套。

```powershell
python tests/consumer/museum_desktop_frames.py $kit $engine $desktop --browser $chrome
python tests/consumer/museum_android.py $apk "$desktop/godot" target/museum-android/emulator --serial DEVICE --standard --project examples/native-museum --kit $kit --browser $chrome --shader-frames "$desktop/godot" --lifecycle
python tests/consumer/museum_android.py $apk "$desktop/godot" target/museum-android/emulator --serial DEVICE --standard --project examples/native-museum --kit $kit --browser $chrome --shader-frames "$desktop/godot" --followup --layout --compositing --animation --keyframes --catalog --engineering
```

I02 的拼音、I06 的触摸取消与长按键、I07 的组合键和 L05 的滚轮依赖较新的 Android 输入命令和系统刘海，在 Android 15 模拟器上追加 `--pinyin --gesture-frames "$desktop/godot" --dialogs --scroll-frames "$desktop/godot" --cutout`。`--pinyin` 需要设备已安装并启用 Fcitx 5 Android 0.1.3 的拼音键盘，脚本自行切换并在结束后恢复原输入法。脚本每完成一处等待就打印耗时，慢速渲染下单项可达数十秒。

在干净检出运行 `./tools/release.ps1`。脚本为本机平台生成带版本号的归档和 SHA-256。封包前会打开打包器的版本资源，核对 CLI 与共享库版本，在仓库外安装 Godot 接入包，并逐字节比对分发文档及已安装原生库。`python tools/verify-kit.py <解压目录>` 可复查完整性。

使用 `./tools/install-export-templates.ps1 -TemplateDirectory .tools/export-templates` 下载并检查官方 .NET 导出模板。Windows 实机回归用 `python tests/consumer/release.py <本版工具目录> <上一版工具目录> <Godot 控制台程序> .tools/export-templates/4.7.2.stable.mono target/release-evidence`。它在系统临时目录升级带项目规范、UI、图片和业务代码的游戏，使用 Godot Desktop 预设导出，再从另一个目录启动成品并点击。

## M1 展示验收

从仓库根目录安装 Pillow、Playwright，并准备可以启动的 Chromium。将 `$kit` 设为解压的本机发行包目录，`$browser` 设为 Chrome 或 Chromium 的绝对路径。下列命令在独立游戏目录安装，跑完 22 个页面，保存两端画面，再从另一个目录启动桌面导出物并重复游戏断言。

```powershell
$godot = ./tools/install-godot.ps1 -DotNet
./tools/install-export-templates.ps1 -TemplateDirectory .tools/export-templates
python tests/consumer/showcase.py $kit $godot target/showcase-evidence --browser $browser --templates .tools/export-templates/4.7.2.stable.mono --export target/export/showcase
```

给上一节的升级回归增加 `--designer-browser $browser` 会同时核对改版前后的浏览器选中态、成品中的选中色和业务回显。分项测试入口、逐页结果和已知差异见 [M1 验收记录](docs/evidence/M1.md)。

单独做首次无窗口编辑器导入时可用 `godot --headless --path GAME --import --frame-delay 1000`。本机的空缓存工程直接执行 `--import` 在扫描完成后退出异常；增加帧间隔后退出码为 0。导出命令直接运行也已验证。相同的 GDExtension 编辑器退出竞争见 [Godot #111048](https://github.com/godotengine/godot/issues/111048)。
