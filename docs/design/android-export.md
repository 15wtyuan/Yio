# Godot .NET 的 Android 导出

新标本馆入口为 [examples/museum](../../examples/museum)。Android APK 包含同一工作区生成的 Yio 资源、Godot GDExtension（`libyio_godot.so`）和 C# 宿主适配器。原生库按 Android ABI 单独编译。默认产物采用 arm64-v8a，加上 x86_64 可在相应的模拟器上运行。

标准 Godot 插件走另一条路：入口为 [examples/native-museum](../../examples/native-museum)，导出时加 `--standard` 并使用官方 `android_release.apk` 模板，APK 内只有 Godot 和插件的 GDExtension 原生库，不含 .NET 运行时和 Rust FFI。它的导出命令、模拟器复跑步骤和验收记录见 [发行与导出](../../CONTRIBUTING.md#发行与导出) 与 [标准 Godot 标本馆的 Android 复验](../evidence/m3-android-museum/README.md)。

## 准备

安装 JDK 17、.NET 10 SDK、[Android SDK 命令行工具](https://developer.android.com/tools/sdkmanager)和仓库锁定的 Rust 工具链。将 `JAVA_HOME` 和 `ANDROID_HOME` 指向 JDK 与 SDK 根目录。

```powershell
sdkmanager --sdk_root=$env:ANDROID_HOME "platform-tools" "platforms;android-36" "build-tools;36.1.0" "ndk;29.0.14206865"
rustup target add aarch64-linux-android x86_64-linux-android
$godot = ./tools/install-godot.ps1 -DotNet
$templates = ./tools/install-export-templates.ps1 -Android -TemplateDirectory .tools/export-templates
```

这些 SDK 版本来自随 Godot 4.7.2 .NET 发行的 `android_source.zip/config.gradle`。该版预构建 APK 模板支持到 .NET 9。使用 .NET 10 的 Yio 游戏通过 Gradle 模板导出，首次构建会下载 Gradle、Maven 和对应架构的 .NET 运行时。[Godot Android 导出说明](https://docs.godotengine.org/en/4.7/tutorials/export/exporting_for_android.html)

## 构建

```powershell
python tools/export-android.py examples/museum target/m2-android/museum.apk --godot $godot --templates $templates --abi arm64-v8a --abi x86_64 --version-code 4
```

脚本先从当前源码构建本机工具和 Android 原生库，确保资源编译器与手机运行时使用同一版包格式。它在独立的游戏副本内初始化 .NET 宿主，执行围栏检查和资源构建，再让 Godot 导出 APK。输出前会校验签名、APK 的 16 KiB 对齐、每个原生库的 ELF 架构和加载段对齐、托管程序集清单与当前资源清单。构建日志保存在 APK 旁边。Android 展示版本沿用游戏项目的 `application/config/version`，发布新包时递增 `--version-code`。

默认 APK 用本地调试密钥签名，适合安装验收。调试密钥位于忽略提交的 `target/android-build/debug.keystore`，保留该文件可在同一设备覆盖安装下一版。发行签名可用 `--release`，签名材料通过 Godot 的 `GODOT_ANDROID_KEYSTORE_RELEASE_PATH`、`GODOT_ANDROID_KEYSTORE_RELEASE_USER`、`GODOT_ANDROID_KEYSTORE_RELEASE_PASSWORD` 环境变量传入。[Godot 导出设置](https://docs.godotengine.org/en/4.7/classes/class_editorexportplatformandroid.html)

## 安装

```powershell
adb devices -l
adb -s DEVICE install -r target/m2-android/museum.apk
adb -s DEVICE shell am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -p org.yio.museum
```

将 `DEVICE` 替换为已授权设备序列号。验收时记录 APK 的 SHA-256、机型、Android 版本、ABI 和本次操作结果。触摸目录、滑动、输入法组合、确认与取消、退到后台后恢复分别在目标设备上操作。模拟器和真机分别记录。

下列命令为同一份源码生成桌面参照帧，再在设备上安装 APK 并执行验收。首次启动时先确认系统的全屏提示。

```powershell
$kit = 'target/android-build/kit'
$chrome = 'C:/Program Files/Google/Chrome/Application/chrome.exe'
python tests/consumer/museum.py $kit $godot target/m2-android/desktop --case I06 --case L05 --browser $chrome
python tests/consumer/museum_shader.py $kit $godot target/m2-android/shader --browser $chrome
python tests/consumer/museum_android.py target/m2-android/museum.apk target/m2-android/desktop/godot target/m2-android/device --serial DEVICE --browser $chrome --catalog --layout --animation --keyframes --compositing --dialogs --gesture-frames target/m2-android/desktop/godot --scroll-frames target/m2-android/desktop/godot --shader-frames target/m2-android/shader/godot --engineering
```

`--catalog` 逐页触摸目录并比对标题。布局与动效项目量取屏幕坐标和像素，I06 注入系统触摸取消和长按方向键，P04 与 H03 对照桌面参照帧。E04 核对应用读取的资源哈希与 APK 中字节，E05 在设备上各采集 120 帧并检查卸载后的节点与绑定数。截图、触点、运行日志和 `android.json` 均保存在证据目录。

`--dialogs` 对照 I07 的模态与非模态输入、焦点、确认和取消。API 36 模拟器可另加 `--cutout`，临时启用系统的高刘海，核对 E04 安全区读数与 L04 实际绘制的四边，然后恢复模拟器配置。release 构建的 E05 将每项 120 个原始帧时写入设备日志，验收脚本据此独立复算 P50、P95、P99，并保存 `E05-raw.json`。

I02 的模拟器脚本使用横屏 960 × 540、Fcitx 5 Android 0.1.3 和拼音键盘。在 AVD 的 `config.ini` 设 `hw.keyboard=no` 和 `kernel.parameters=i8042.nokbd=1`，冷启动后核对输入法已选中。向上面的设备命令添加 `--pinyin`，即可逐键输入 n、i，点选候选「你」，核对单行长度、多行内容与手动换行计数。[输入法配置和对照帧](../evidence/m2-android/input/I02.json)

物理手机使用实际分辨率、安全区与系统输入法。进入 I02，在单行框用手机键盘打出拼音并选择「你」，点「读取当前值」确认单行长度为 1。将标本页滚到底，点击多行框第二行末尾右侧的留白，再选一次「你」。第二行应读作「第二行保留。你」，手动换行数仍为 1。在 L04 的原始分辨率截图上量取橙色边带，与 E04 的物理安全区读数核对。例如 PKJ110 横屏时，左边距实测 160 px，切片自 x=165 起连续 160 个橙色像素，x=325 转绿。其余项目按标本编号复跑。[真机八项验收记录](../evidence/m2-android/handset/README.md)

首次模拟器实测使用 Android 36、x86_64、960 × 540 和主机 GPU。记录包含 APK SHA-256、S02 三块色片及 P04 各态的五个色点和计数字形。[读数](../evidence/m2-android/android.json) · [S02 选中](../evidence/m2-android/S02-selected.png) · [P04 填心](../evidence/m2-android/P04-filled.png)

M2 交付 `Yio-Museum-0.2.0-4-android.apk`，版本 0.2.0（4），构建使用 `--release --version-code 4` 与本地验收签名，包含 arm64-v8a 和 x86_64。同一份成品通过 ARM64 手机及两台 Android 16 x86_64 模拟器的验收。[正式包与模拟器](../evidence/m2-android/v4/README.md) · [物理手机](../evidence/m2-android/handset/README.md) · [版本 2 记录](../evidence/m2-android/final/README.md)
