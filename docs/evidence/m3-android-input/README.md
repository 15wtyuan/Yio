# 标准 Godot Android 的 I02 输入验收

游戏从普通 Godot 4.7.2 的 `android_debug.apk` 模板导出，使用 GDScript 宿主、I02 原有的 `limited` 和 `sample` 字段。探针预置文本和选区，触摸、键盘、应用切换均从 Android 驱动。每一步读取 Yio 字段、值事件与 `submitted` 事件，并从 Android 的 `dumpsys input_method` 读取键盘可见状态。Yio 选区单位为 UTF-8 字节，Android 选区单位为 UTF-16 码元。[导出脚本](../../../tests/consumer/android_input_export.py) · [设备驱动](../../../tests/consumer/android_input.py) · [游戏探针](../../../tests/consumer/android_input_probe.gd)

## 设备与输入法

本机启动实验时 `adb devices -l` 为空。此次配置的 `yio48` 是 Android Emulator 37.3.10 的独立 x86_64 AVD，系统为 Android 11 / API 30 AOSP，构建 `RSR1.210722.013.A2/10067904`。逻辑分辨率 960 × 540 横屏，密度 240 dpi，渲染使用 NVIDIA GeForce RTX 3060 的 Android Emulator OpenGL ES Translator。Windows 启动参数如下，`config.ini` 使用 `hw.keyboard=no` 与 `kernel.parameters=i8042.nokbd=1`。

```powershell
emulator -avd yio48 -port 5596 -no-window -no-audio -no-boot-anim -no-snapshot -no-metrics -accel on -feature WindowsHypervisorPlatform,GLESDynamicVersion -gpu host
```

系统启动完成后，在另一个终端准备游戏的横屏分辨率。全新 AVD 还需确认首次进入全屏的教程，避免教程拦截第一次触摸。

```powershell
adb -s emulator-5596 shell wm size 540x960
adb -s emulator-5596 shell wm density 240
adb -s emulator-5596 shell cmd overlay enable-exclusive --category com.android.internal.systemui.navbar.gestural
adb -s emulator-5596 shell settings put secure show_ime_with_hard_keyboard 1
adb -s emulator-5596 shell settings put secure immersive_mode_confirmations confirmed
adb -s emulator-5596 shell wm dismiss-keyguard
```

`keys` 使用 AOSP LatinIME 11，以 `adb shell input text` / `keyevent` 输入数字和控制键。`pinyin` 使用 Fcitx 5 for Android `0.1.3-0-g048f581c`，adb 点击真实键帽、中文候选、退格以及右下角动作键。输入法 APK 的 SHA-256 为 `aaeb569fc3e9e8ec532b0ea33be39ce77b143c8add824d172f17356ddc3b9ed2`。驱动留存候选截图；“你”出现、选词前字段的状态和选词后的业务通知接受独立断言。[Fcitx 发行包](https://github.com/fcitx5-android/fcitx5-android/releases/tag/0.1.3) · [M2 输入法标定](../m2-android/input/I02.json)

## 导出与重放

准备与提交匹配的标准开发包、`JAVA_HOME`、`ANDROID_HOME`、Pillow，以及在 Windows 运行隔离桌面所需的 pywin32。`$kit` 指向解压后的发行包目录，`$serial` 是 `adb devices -l` 中的设备。下面以模拟器的 x86_64 ABI 为例，真机可选 `arm64-v8a`。重跑 `keys` 前切回系统拉丁键盘，使用 `adb -s $serial shell settings get secure default_input_method` 核对输入法。

```powershell
$engine = ./tools/install-godot.ps1
$templates = ./tools/install-export-templates.ps1 -Standard -Android -TemplateDirectory .tools/templates
$serial = 'emulator-5596'
python tests/consumer/android_input.py export $kit $engine $templates target/android-ime --abi x86_64
python tests/consumer/android_input.py replay target/android-ime/I02.apk target/android-ime/keys --serial $serial --mode keys
```

切换系统输入法到 Fcitx，启用 Pinyin。其 `conf/pinyin.conf` 中 `PreeditMode=Do not show` 使用输入法候选栏，`PreeditMode=Composing pinyin` 可在应用编辑区看到 `ni`。切换配置后重启输入法。两次启动分别执行对应命令，CI 的 Android 步骤可在干净的 userdebug AVD 完成安装、配置与重放。[CI 配置](../../../.github/workflows/plugin.yml)

```powershell
python tests/consumer/android_input.py replay target/android-ime/I02.apk target/android-ime/candidate-bar --serial $serial --mode pinyin --preedit candidate-bar
python tests/consumer/android_input.py replay target/android-ime/I02.apk target/android-ime/inline --serial $serial --mode pinyin --preedit inline
```

其他 Android 键盘使用 `--mode manual --device-class handset`，按提示在设备上输入、确认、取消、退格及按动作键，`--preedit` 选择该输入法的显示方式。每次回放的目录保存 `result.json`、logcat 和关键画面，APK 摘要可与导出目录的 `build.json` 核对。

读恢复记录时，`keyboard.shown` 来自 Android 输入法服务，`imeInsetsVisible` 是宿主从当前会话的根窗口读到的 IME 可见性，`keyboardHeight` 是 Godot `DisplayServer` 报告的高度。Android 11 实测中，系统隐藏键盘后，上一段动画仍可能留下非零高度。宿主用高度避让光标，用窗口的可见性变化识别系统收起键盘。恢复检查要求系统键盘隐藏、原编辑会话已结束、舞台的键盘偏移归零。再次点击后，检查新会话显示了键盘且光标位于键盘上沿之上。

## 本机导出

实测使用提交 `f06cc4614dd9d27328f56999b75cf1a6ebcb3b73` 的开发包和 x86_64 动态库，Godot 为 `4.7.2.stable.official.ed1daf0bf`。本地从源码构建时，在上面的 `export` 命令末尾附加 `--library $library` 指向该提交的 `libyio_godot.so`。构建记录中的 `$kit`、`$engine` 代指本机解压目录和 Godot 可执行文件的绝对路径。[构建记录与完整 SHA-256](build.json)

| 文件 | SHA-256 |
| --- | --- |
| 普通模板 `android_debug.apk` | `59e0073f0fa59f552684a861d8f4266b0b34b488a140d6657eac7dd70d1a0a0d` |
| APK 内 `lib/x86_64/libyio_godot.so` | `2837d3fb08a2e3f2d75c287e8ccebd6ffa2e4d6c57427a0729f3f8d32bda5518` |
| `I02.apk` | `9b1bf8644429e7c9a1d7627bb2433b4ddf85f984da5ac87af9bff2ca31832327` |

## 实测读数

| 操作 | Android 11 模拟器上的观察 |
| --- | --- |
| 注入按键 | AOSP LatinIME 下，选中 `1旧` 的后一个字，注入 `7` 得 `17`，退格得 `1`。一次 Enter 产生一次 `submitted("1")`。多行 Enter 增加换行，提交数为 0。共通过 13 个读数点。[按键记录](keys/result.json) |
| 单行中文 | 选中 `A旧` 的“旧”。键帽 n、i 唤起“你”等候选，选区保持 `[1,4]`。退格两次取消拼写，原文和业务通知数保持。再次拼写并点“你”，原文变为 `A你`，选区折叠到 `[4,4]`。收起预测词后退格得 `A`，按 Go 产生一次 `submitted("A")` 并收起键盘。[候选](candidate-bar/limited-ni-before-cancel.png) · [确认](candidate-bar/limited-inserted.png) |
| 内联预编辑 | Fcitx 配置为 `Composing pinyin` 后，单行框和多行框均能读到 `composition="ni"`。可见的 `ni` 带下划线，已提交字段值和替换选区保持原样。取消恢复原文；确认只触发一次值更新。多行换行后再次拼写 `ni`，带着预编辑切后台，同一进程恢复后 `composition=""`，光标仍为 `[11,11]`。[单行预编辑](inline/limited-ni-before-confirm.png) · [多行预编辑](inline/sample-ni-before-confirm.png) · [切后台前](inline/multi-ni-before-home.png) · [22 个读数点](inline/result.json) |
| 滚动后多行 | 手指向上滑动，候选栏回放中根节点滚动了 119 px。点击第二行，再选中 `😀旧`，Yio 选区为 `[10,17]`，Android 为 `[4,7]`。中文选词后第二行是 `尾你`，UTF-8 光标为 13。退格回到 10，软键盘换行后到 11。全过程多行 `submitted` 为 0。[多行候选](candidate-bar/sample-ni-before-confirm.png) · [多行确认](candidate-bar/sample-inserted.png) |
| 切后台与恢复 | 多行框再次输入 `ni`，候选仍在时按 Android Home。恢复原进程后记录到 `paused`、`resumed` 各一次。正文仍是 `首行\n尾\n`，焦点仍在多行框，选区 `[11,11]`，候选已清，键盘高度 0，没有额外值通知或提交。点击第二行后光标移到 `[10,10]`，键盘高度 384 px，光标底端 y=152，键盘上沿 y=156。[切后台前](candidate-bar/multi-ni-before-home.png) · [恢复后](candidate-bar/multi-resumed.png) · [22 个读数点](candidate-bar/result.json) |

以上原始记录来自 Android 11 模拟器。同一构建源码还通过了 Android 15 / API 35 Google APIs x86_64 模拟器的三组回放，运行工件 `android-ime-<源码提交>` 包含该次导出的 APK、构建摘要、读数和截图。[Android 15 CI 实测](https://github.com/15wtyuan/Yio/actions/runs/46870604785)

真机厂商输入法、手势导航和厂商应用切换器的行为需要在相应设备上运行 `manual` 回放观察。
