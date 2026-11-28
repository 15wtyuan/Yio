# Godot .NET 的 Android 导出

新标本馆入口为 [examples/museum](../../examples/museum)。Android APK 包含同一工作区生成的 Yio 资源、Godot GDExtension、C# 宿主和 Rust FFI。两份原生库都按 Android ABI 单独编译。默认产物采用 arm64-v8a，加上 x86_64 可在相应的模拟器上运行。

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
python tools/export-android.py examples/museum target/m2-android/museum.apk --godot $godot --templates $templates --abi arm64-v8a --abi x86_64 --version-code 2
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

运行桌面对照生成 Godot 参照帧后，以下命令在设备上重新安装同版 APK，通过 Android 触摸切换 S02 三态、P04 六态，并将九宫格四角、中心、计数文本与桌面参照逐一对照。首次启动时先确认系统的全屏提示。

```powershell
python tests/consumer/museum_android.py target/m2-android/museum.apk target/m2-nine-evidence/godot target/m2-android/device --adb adb --serial DEVICE --browser PATH_TO_CHROME
```

首次模拟器实测使用 Android 36、x86_64、960 × 540 和主机 GPU。记录包含 APK SHA-256、S02 三块色片及 P04 各态的五个色点和计数字形。[读数](../evidence/m2-android/android.json) · [S02 选中](../evidence/m2-android/S02-selected.png) · [P04 填心](../evidence/m2-android/P04-filled.png)
