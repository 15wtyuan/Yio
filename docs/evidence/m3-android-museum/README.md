# 标准 Godot 标本馆的 Android 复验

游戏入口为 [examples/native-museum](../../../examples/native-museum)，用普通 Godot 4.7.2 和官方 `android_release.apk` 模板导出，APK 内只有 Godot 和插件的 GDExtension 原生库。复验分四处：CI 从同一提交导出 APK 并冒烟，本机两台 Google x86_64 模拟器跑全套，本机 MuMu Android 15 模拟器以 `--install-abi arm64-v8a` 通过 ARM64 转译动态加载 `lib/arm64-v8a/libyio_godot.so` 跑全套。物理 ARM64 真机未执行，原因、边界与补跑工具见下文。[导出脚本](../../../tools/export-android.py) · [工作流](../../../.github/workflows/plugin.yml) · [设备驱动](../../../tests/consumer/museum_android.py) · [桌面参照帧](../../../tests/consumer/museum_desktop_frames.py) · [真机辅助脚本](../../../tools/verify-handset.py)

## 成品

APK 由压缩分支历史前的提交 `0357ea841e33d37f867e80f3fe086f6e8d21dee1` 的干净检出构建，取自 [CI 运行 47283469962](https://github.com/15wtyuan/Yio/actions/runs/47283469962) 的工件 `museum-android-apk-0357ea841e33d37f867e80f3fe086f6e8d21dee1`（分支整理为 4 个语义提交后，APK 内的两份原生库与 `museum.pkg.bin` 内容未变；后续 CI 也会在整理后的提交上重新导出并冒烟）。[构建清单](release.json)

| 成品检查 | 实测结果 |
| --- | --- |
| 文件与版本 | `Yio-Museum-0.2.1-9-android.apk`，67,572,799 字节。包名 `org.yio.museum`，版本 `0.2.1 (9)`。 |
| SHA-256 | `a8c1b58985a2fd1cc6ca4ea83b3b830172584e65b41d74e1e3707926ac113923`。签名用的是 CI 每次运行新生成的验收密钥，所以整包哈希逐轮不同，下两行的原生库哈希不变。 |
| Godot 与模板 | `4.7.2.stable.official.ed1daf0bf`，官方 `android_release.apk`，模板 SHA-256 `6d1bb2cfa126a1b1c87e064a35b3cbd181bef0ec784dec1efd1d64dffa8be6cb`。 |
| Android 配置 | release，minSdk 24，targetSdk 36，v2 和 v3 签名，APK 与各原生库加载段均按 16 KiB 对齐。 |
| 原生库 | arm64-v8a 和 x86_64 各 3 份：`libc++_shared.so`、`libgodot_android.so`、`libyio_godot.so`，后者的 SHA-256 分别为 `bc658ec31df5f9f6b99195f780a1faf17a3b884519ce4cc926d13b9f232fe6f1` 和 `773f3fca4aa53896ed3ae3ae9df4aa516750fe41025c08188db8af4795dcae42`。包内没有 .NET 运行时和 `libyio_ffi_c.so`，设备驱动安装前另行断言。 |
| 标本资源 | 包内 `museum.pkg.bin` 的 SHA-256 为 `d43b2e46eb40ab892994b054df5773e73c00ff75e659be28c1c8c14377aef045`，包格式 67，页面格式 2。 |

[构建清单](release.json) · [导出步骤](../../design/android-export.md)

## 验证范围

| 位置 | 环境 | 内容 | 结果 |
| --- | --- | --- | --- |
| CI | Android 15 / API 35，x86_64，960 × 540，无显卡（SwiftShader） | 冷启动，S02、P04、H03、E04 | 通过，作业 6 分钟 |
| 本机 5584 | Android 15 / API 35，x86_64，960 × 540，RTX 3060 | 70 项目录和全部设备专项 | 通过，498 处截图核对 |
| 本机 5596 | Android 11 / API 30，x86_64，960 × 540，RTX 3060 | 70 项目录和除五组新输入命令专项外的设备专项 | 通过，433 处截图核对 |
| 本机 MuMu | Android 15 / API 35，x86_64 宿主机 ARM64 转译（`arm64-v8a`），960 × 540，Adreno 640 转译 | 70 项目录与设备专项（不含 Fcitx 拼音与 AOSP 刘海模拟） | 通过，376 处截图核对 |
| ARM64 物理真机 | — | 物理手机端硬件 GPU / 真实刘海 / 手机输入法 | 未执行（已由上行 MuMu ARM64 转译覆盖 `arm64-v8a` 动态运行） |

CI 默认在 PR 上只做冒烟，原因是托管机没有显卡，Godot 靠 CPU 画图。同一份回放的前 131 处等待在本机约 1 分钟，在 CI 上用了 9.5 分钟，估算单作业跑全套要 2 小时以上，当天各轮都没有跑完，见[最后一轮的日志](https://github.com/15wtyuan/Yio/actions/runs/47277496061)。工作流另提供手动触发的 `museum-android-full` 四片并发矩阵（`workflow_dispatch` 勾选 `full_museum`），需要时可在 CI 上按片跑完 70 项与全部设备专项。全套主证据在有显卡的本机模拟器上跑同一份 CI 导出的 APK。同一提交的工作流随后[完整重跑过一轮](https://github.com/15wtyuan/Yio/actions/runs/47285573215)，全部作业通过。

## CI · Android 15 模拟器冒烟

AVD 为 `pixel_2`，以 `-gpu swangle` 启动。驱动先核对设备上已安装 APK 的 SHA-256 与工件一致，再冷启动并回放。设备端 Godot 报告的显卡是 `ANGLE 2.1.17841 … SwiftShader`。[设备与各标本读数](ci-android-15/android.json) · [应用日志](ci-android-15/godot.log) · [首页](ci-android-15/home.png)

| 标本 | 验收所得 |
| --- | --- |
| S02 | 三个色片初态均为 `80b6a0`，选择后第一个变为 `f0b43c`。退后台再恢复，进程不变，选中色保留。[恢复后](ci-android-15/S02-resumed.png) |
| P04 | 初态、加宽、加高、填心、留空、复位六态，四角和中心色样与桌面参照帧逐点相同，计数与桌面同帧的字形比对通过。[填心](ci-android-15/P04-filled.png) |
| H03 | 初态、调色、释放、重绑四态的两块遮罩取色与桌面相同，命中计数均为 `A1/B1`。计数字形与桌面帧的一致度为 0.996，遮罩区域与桌面帧的最大单通道差为 4。[调色](ci-android-15/H03-tinted.png) |
| E04 | 运行时读到的资源包 SHA-256 与 APK 内字节相同，格式 67，ABI 为 `x86_64`。退后台再恢复，两项计数各由 1 变为 2，标记保持 1。[恢复后](ci-android-15/E04-resumed.png) |

本次运行没有记录到系统的「无响应」判定。

## 本机模拟器 5584 · Android 15 全套

Android Emulator 37.3.10，AVD `api35`，系统镜像 `android-35;google_apis;x86_64`，构建 `12960925`。面板 540 × 960、240 dpi，应用横屏后视口为 960 × 540，显卡是 RTX 3060 的 Android Emulator OpenGL ES 转译器。驱动用同一提交的标准开发包在浏览器里生成触摸坐标，并重新生成了本机的桌面参照帧。[设备与各标本读数](emulator-api35/android.json) · [360 个原始帧时](emulator-api35/E05-raw.json) · [应用日志](emulator-api35/godot.log)

| 标本 | 验收所得 |
| --- | --- |
| 目录 | 70 页逐页触摸进入，每页标题的字形与浏览器比对，返回后筛选保持在该组。[错峰入场](emulator-api35/catalog-A07.png) |
| S02、P04 | 读数与上面的 CI 冒烟相同。 |
| P07、S04 | 图片的 HTML 尺寸三态各 23 点、属性选择器三态各 24 点、字段矩阵 30 点，逐点与浏览器同色。 |
| I02、I03 | I02 切到 Fcitx 5 拼音，单行和多行框分别触摸 n、i 并选中「你」。单行 UTF-16 长度为 1，多行末行为「第二行保留。你」，手动换行 1。I03 用系统 Gboard 数字键盘，只读不变、限两位、删格等六个读数点一致，键盘关闭后整页亮度不变。[候选](emulator-api35/I02-single-compose.png) · [多行](emulator-api35/I02-multi-result.png) · [键盘弹出](emulator-api35/I03-keyboard-open.png) · [键盘关闭](emulator-api35/I03-keyboard-closed.png) |
| I06、I07 | I06 核对按下、释放、点击、长按、拖出、取消共 11 个读数点。长按方向键 6 秒，全程采样 13 帧，留下「按键 1 松键 0」「按键 2 松键 0」「按键 2 松键 1」三帧。I07 运行 21 步，检查模态焦点圈、确认与取消、Esc 与 Tab、非模态输入。[长按](emulator-api35/I06-10.png) · [重复](emulator-api35/I06-11.png) · [松开](emulator-api35/I06-12.png) · [I07](emulator-api35/I07-12.png) |
| L04、L05 | 四条视口标尺为 240、135、135、240 px。启用系统的高刘海后，Android 报告左侧内缩 72 px，宿主的安全矩形为 `(72, 0, 888, 540)`，切片左沿实绘 72 px，关闭刘海后恢复。两扇滚动窗口横滚后的红色溢出像素为 0。翻页与吸附共 18 步，页码、偏移和结算次数与桌面帧一致。[安全区切片](emulator-api35/L04-cutout-insets.png) · [刘海下的 E04](emulator-api35/E04-cutout.png) · [翻页](emulator-api35/L05-snap-10.png) |
| A01–A04 | A01 七组变换后的命中，A02 的延迟内采样、中段、折返和终态五个状态，A03 十组关键帧与事件读数。A03 先播放再暂停，圆点停在 106 px；A04 整组变灰走到 44% 时折返，中点取色 `a94f4f`、`5c8e6e`、`debb70` 落在预期区间，变灰、组透明度、嵌套透明度、链式滤镜的读数正确。[暂停](emulator-api35/A03-6-line.png) · [中点](emulator-api35/A04-mid.png) |
| H03 | 四态遮罩区域与同提交的桌面帧逐像素比较，最大单通道差为 1，命中计数字形一致度为 1.0。热载着色器与还原各一步。[调色](emulator-api35/H03-tinted.png) |
| E04 | 资源包 SHA-256、格式和 ABI 与 CI 冒烟相同。前一步的刘海检查重启过应用，这一轮两项计数由 0 变为 1，标记保持 1。[恢复后](emulator-api35/E04-resumed.png) |
| E05 | 500 个血条、万行列表和分组滤镜各采样 120 帧，P95 依次为 248.914、257.362、204.568 ms。离场后节点数仍为 38，世界绑定为 0。[设备读数](emulator-api35/E05-profile.png) |

E05 的帧时取决于主机当时的负载，这次主机同时跑着另一台模拟器，三轮运行的 P95 在 80 到 257 ms 之间。这里只用它核对分位顺序和离场后的节点与绑定数。本次冷启动 5.8 秒，没有记录到「无响应」。更早一次负载更重的运行里，冷启动曾超过系统 5 秒的响应线，驱动在 `anrProcesses` 里只统计本次会话的这类记录。

## 本机模拟器 5596 · Android 11 全套

AVD `yio48`，Android 11 / API 30 AOSP x86_64，构建 `10067904`，密度覆盖为 240，其余准备步骤见 [Android 输入回放](../m3-android-input/README.md)，Windows 上以 `-gpu host` 启动。这台设备没有运行 I02 拼音、I06 手势、I07 模态确认、L05 翻页吸附与滚轮、系统刘海五组，它们依赖较新的 Android 输入命令或 Fcitx。[设备与各标本读数](emulator-api30/android.json) · [360 个原始帧时](emulator-api30/E05-raw.json) · [应用日志](emulator-api30/godot.log)

| 标本 | 验收所得 |
| --- | --- |
| 目录、S02、P04、P07、S04、L04、L05 滚动、A01 | 读数与 Android 15 相同。L04 的安全矩形为整屏 `(0, 0, 960, 540)`。 |
| I03 | 系统输入法为 `com.android.inputmethod.latin/.LatinIME`，六个读数点一致，键盘关闭后整页亮度不变。[键盘关闭](emulator-api30/I03-keyboard-closed.png) |
| A02–A04 | A03 的两次点击相隔 0.6 秒后，圆点停在 73 px；A04 第二次尝试在 45% 处折返，中点取色 `a74f4f`、`5d8e6f`、`ddbb71`。[暂停](emulator-api30/A03-6-line.png) · [中点](emulator-api30/A04-mid.png) |
| H03 | 最大单通道差为 1，命中计数字形一致度为 1.0。 |
| E04 | 资源包 SHA-256、格式和 ABI 与 Android 15 相同，两项计数由 1 变为 2，标记保持 1。 |
| E05 | 三项负载各 120 帧，P95 依次为 30.712、40.0、32.625 ms。离场后节点数仍为 38，世界绑定为 0。 |

## 本机 MuMu 模拟器 · Android 15 ARM64 转译全套

MuMu 模拟器（Android 15 / API 35，`SM-A5560`，`hypervisor: vbox`，宿主机 `x86_64`，`abilist` 含 `arm64-v8a`），渲染报告为 `OpenGL ES 3.2 v334 R - Qualcomm - Adreno (TM) 640`。安装同一份 CI 导出的双 ABI APK 时通过 `--install-abi arm64-v8a` 强制锁定 `primaryCpuAbi=arm64-v8a`，运行时由 `E04` 实测确认加载了 `arm64-v8a` 原生库；测试期间临时覆盖分辨率为 `540 × 960`（横屏 `960 × 540`），驱动自动启用无压缩 `screencap`，完成后恢复原始分辨率与输入法设置。[设备与各标本读数](mumu-arm64/android.json) · [360 个原始帧时](mumu-arm64/E05-raw.json) · [应用日志](mumu-arm64/godot.log)

| 标本 | 验收所得 |
| --- | --- |
| 目录 | 70 页逐页触摸进入并比对标题字形，全部通过。[错峰入场](mumu-arm64/catalog-A07.png) |
| S02、P04、P07、S04 | 读数与桌面和 Google 模拟器逐点一致；`S02` 退后台再恢复进程不变、选中态保留。 |
| I03（输入法） | 系统输入法为搜狗输入法（`com.sohu.inputmethod.sogou.chuizi/...SogouIME`），弹出数字键盘、只读不变、限两位、删格六个读数点一致，收起键盘后整页亮度不变。[键盘弹出](mumu-arm64/I03-keyboard-open.png) · [键盘关闭](mumu-arm64/I03-keyboard-closed.png) |
| I06、I07 | `I06` 触摸按下/释放/点击/拖出/取消/长按共 11 个读数点通过；方向键长按 6 秒完整采到「按键 1 松键 0」「按键 2 松键 0」「按键 2 松键 1」三帧。`I07` 21 步模态焦点圈与非模态输入全部通过。[长按](mumu-arm64/I06-10.png) · [重复](mumu-arm64/I06-11.png) · [松开](mumu-arm64/I06-12.png) · [I07](mumu-arm64/I07-12.png) |
| L04、L05 | 视口标尺与安全区 `(0, 0, 960, 540)` 一致（MuMu 不应用 AOSP 模拟刘海 overlay，刘海项已在 Google Android 15 模拟器验证）；双滚动窗口横竖滚与 18 步翻页吸附/滚轮全部通过。[翻页](mumu-arm64/L05-snap-10.png) |
| A01–A04 | `A01`、`A02` 全部通过；`A03` 播放后暂停首次尝试即停在 `77 px`；`A04` 首次尝试在 `42%` 处折返，中点取色 `ab4f4f`、`5c8e6e`、`dfbb6e` 落在预期区间。[暂停](mumu-arm64/A03-6-line.png) · [中点](mumu-arm64/A04-mid.png) |
| H03（着色器） | 四态遮罩区域与桌面帧逐像素比对最大单通道差均为 `1`，命中计数字形一致度 `1.0`，热载切图与还原通过。[调色](mumu-arm64/H03-tinted.png) |
| E04、E05 | `E04` 实测 `abi` 为 `arm64-v8a`、包格式 `67`、资源 SHA-256 与 APK 一致，退后台与恢复计数由 `1` 变为 `2`、标记保持 `1`。[恢复后](mumu-arm64/E04-resumed.png) `E05` 三项负载各 120 帧，P95 依次为 `38.238`、`32.8`、`17.298 ms`，离场后节点数 `38`、世界绑定 `0`，无 ANR。[性能读数](mumu-arm64/E05-profile.png) |

## 与同一提交桌面观测的对照

参照帧由同一提交的标准开发包生成：CI 在 Linux 上用 llvmpipe，本机在 Windows 上用 RTX 3060，两边的读数相同，入库的是 CI 的一份。[P04、H03 读数](ci-desktop/desktop.json)

| 对照项 | 桌面 | Android |
| --- | --- | --- |
| P04 六态 | 初态与复位 240 × 116，加宽 320 × 116，加高、填心、留空 320 × 152；四角和中心色样；计数 1 到 5，复位后回到 1 | 逐点相同 |
| H03 四态 | 遮罩 a 依次为 `80b6a0`、`e3836e`、`828889`、`e3836e`，遮罩 b 为 `e5af57`；绑定数 2、2、1、2；命中 `A1/B1` | 取色与命中相同，像素最大单通道差本机为 1、CI 为 4 |
| I06、L05 文字 | 桌面 Godot 逐读数点的截图 | 字形重合度分别不低于 0.98 和 0.975 |

## ARM64 物理真机与转译边界

Google 官方 QEMU2 模拟器在 x86_64 主机上不能启动 arm64 镜像（`Avd's CPU Architecture 'arm64' is not supported by the QEMU2 emulator on x86_64 host`）。本次已改用本机 MuMu Android 15 模拟器通过 `--install-abi arm64-v8a` 实际加载并运行 `lib/arm64-v8a/libyio_godot.so`（见上一节，70 项与核心专项全过），消除了 `arm64-v8a` 原生库仅静态核对的盲区。

仍需如实区分边界：MuMu 属于 x86_64 宿主机上的 ARM64 二进制转译环境，**不等价于物理 ARM64 手机**（其图形渲染仍经主机显卡转译，也不含手机硬件刘海和厂商 ROM 输入法）。待接入物理 ARM64 手机后，可直接运行辅助脚本补跑真机记录（自动核对 `ro.product.cpu.abi == arm64-v8a`、排除模拟器专属的 `--cutout` / Fcitx 参数，并在结束时提示人工 IME 复验命令）：

```powershell
python tools/verify-handset.py $apk $desktop target/museum-android/handset $kit --serial DEVICE --browser $chrome
```

## 复跑

Android 15 模拟器的准备如下。`config.ini` 使用 `hw.keyboard=no` 和 `kernel.parameters=i8042.nokbd=1`。Fcitx 的安装与配置步骤见工作流 `android` 作业的 `Configure Fcitx Pinyin on the test emulator`。

```powershell
emulator -avd api35 -port 5584 -no-window -no-audio -no-boot-anim -no-snapshot -no-metrics -accel on -feature WindowsHypervisorPlatform,GLESDynamicVersion -gpu host
adb -s emulator-5584 shell settings put secure show_ime_with_hard_keyboard 1
adb -s emulator-5584 shell settings put secure immersive_mode_confirmations confirmed
adb -s emulator-5584 shell settings put global hide_error_dialogs 1
adb -s emulator-5584 shell wm dismiss-keyguard
```

`$apk`、`$kit`、`$desktop` 和 `$chrome` 的含义见 [发行与导出](../../../CONTRIBUTING.md#发行与导出)。`$kit` 取同一提交的 `yio-windows-x64-<提交>` 工件。

```powershell
python tests/consumer/museum_desktop_frames.py $kit $engine $desktop --browser $chrome
python tests/consumer/museum_android.py $apk "$desktop/godot" target/museum-android/emulator-5584 --serial emulator-5584 --standard --project examples/native-museum --kit $kit --browser $chrome --shader-frames "$desktop/godot" --followup --layout --compositing --animation --keyframes --catalog --engineering --pinyin --gesture-frames "$desktop/godot" --dialogs --scroll-frames "$desktop/godot" --cutout
python tests/consumer/museum_android.py $apk "$desktop/godot" target/museum-android/emulator-5596 --serial emulator-5596 --standard --project examples/native-museum --kit $kit --browser $chrome --shader-frames "$desktop/godot" --followup --layout --compositing --animation --keyframes --catalog --engineering
```

换过签名的 APK 要先 `adb uninstall org.yio.museum`。两台模拟器并行时整套约 16 分钟。

## 这次改了什么

- **产品缺陷一处。** I03 用系统键盘输入后收起，整页被压暗。Android 8.0 起把焦点交回 Godot 的渲染视图时，系统会在这层视图上画默认的焦点高亮。[android_editor.gd](../../../hosts/godot/addon/android_editor.gd) 在收回焦点前按 `Build$VERSION.SDK_INT >= 26` 关闭它。[修复后的键盘关闭画面](emulator-api35/I03-keyboard-closed.png)
- **设备读数。** [stage.gd](../../../hosts/godot/addon/stage.gd) 暴露安全视口矩形；E04 打印一行 `MUSEUM_DEVICE`，含 ABI、包格式、资源哈希、安全区和后台与恢复计数；E05 在 release 构建里打印 `MUSEUM_PROFILE` 系列行，含分位数和 360 个原始帧时。驱动据此在设备日志里独立复算，不再依赖调试沙箱。
- **导出脚本。** `tools/export-android.py` 新增 `--standard` 一路：用现成的标准开发包和官方模板导出，逐项核对双 ABI、ELF 架构、16 KiB 对齐、签名、工具包与源码包格式一致，以及包内没有托管产物（`/mono/`、`addons/yio/dotnet/`、`libyio_ffi_c.so`、`libmonosgen*`、`.dll`），并写出构建清单。
- **设备驱动与真机脚本。** 适配标准宿主和 70 项目录，新增桌面参照帧脚本与真机校验脚本 [verify-handset.py](../../../tools/verify-handset.py)。驱动探测并优先使用无压缩原始 `screencap`（兼容失败时自动回退 `screencap -p`），新增 `--install-abi`、`--catalog-slice` 与 `--skip-core`。A03 的播放后暂停和 A04 的中点折返在设备时钟上连发两次点击并自适应间隔；I06 长按键将按住采样与释放后采样严格分段并兼顾快慢设备；无响应记录只统计本次会话。
- **CI。** 无显卡的机器用 `-gpu swangle` 启动模拟器，并隐藏系统的「无响应」弹窗、保留记录。PR 默认跑 6 分钟核心冒烟，`workflow_dispatch` 开启 `full_museum` 时触发 `museum-android-full` 四片并行矩阵覆盖 70 项与全部设备专项。
