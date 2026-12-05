# 本机安卓全套补跑

对应 [M3 验收记录](../../M3.md)「Android 与 C#」一节。#49 的全套证据用的是合入 #45 之前的 APK。这次换成集成提交 `b3a0d364ea8edbe8c5a418d6c536328dcb187886` 的版本化插件工作流运行 [47332794368](https://github.com/15wtyuan/Yio/actions/runs/47332794368) 导出的标本馆 APK，在本机模拟器上把 70 项目录和设备专项整套重跑一遍。2026-12-04 21:53–22:06，回放本身用时 750 秒，退出码 0。

| 文件 | 内容 |
| --- | --- |
| [android.json](android.json) | `museum_android.py` 的完整读数：设备环境、70 项的标题、各专项的逐步读数 |
| [device.txt](device.txt) | `adb shell getprop` 读到的系统版本、构建指纹、屏幕尺寸与密度 |
| [catalog-A07.png](catalog-A07.png) | 70 项目录里进入「A07 错峰入场与展开」的画面 |
| [I02-single-compose.png](I02-single-compose.png) | I02 在 Fcitx 5 拼音下输入 ni、候选条展开时的单行框 |
| [E04-resumed.png](E04-resumed.png) | E04 退后台再恢复后的读数页 |
| [H03-tinted.png](H03-tinted.png) | H03 的作者着色器着色后的画面 |

## 设备

Android 15 / API 35 的 x86_64 模拟器 `sdk_gphone64_x86_64`，构建指纹 `AE3A.240806.043/12960925`，横屏 960×540，密度 240。图形走主机的 NVIDIA 显卡（模拟器的 OpenGL 转译层），CI 的 Linux 模拟器没有显卡，用的是软件渲染。输入法是镜像自带的 Gboard，另装了 Fcitx 5 拼音。整个过程没有「应用无响应」记录。

安装包 `Yio-Museum-0.2.1-9-android.apk`，SHA-256 `9c3bc8f3769da56ea13376bc22fadea3395fdf4236e11a65897c5ae8c71118d6`，与 CI 工件逐字节相同；`minSdk` 24，`targetSdk` 36，不可调试。包名 `org.yio.museum`，版本 0.2.1。设备上读到的页面包 `f25a953a03d0b79f2dd09bbb830f0fee2b3e4775a50ad5d01f483d63f8a9d4e9`，与 Windows、Linux 桌面对照用的是同一份。引擎 `4.7.2.stable.official.ed1daf0bf`。

## 读数

| 项目 | 读数 |
| --- | --- |
| 70 项目录 | 70 页逐页从目录进入并返回，每页标题与浏览器逐字相同 |
| S02 选择器与层叠、P04 九宫格皮肤、P07 图片的 HTML 尺寸、S04 属性选择器 | 选中、按宽高缩放、恢复和字段矩阵各步的取色符合检查 |
| I03 数值与进度 | 只读框不变、可编辑框可改、第三位数字被忽略，六次读数逐条符合 |
| I06 手势、捕获与取消；I07 模态确认 | 11 步、21 步的事件读数逐条符合 |
| I02 单行与多行输入 | Fcitx 5 拼音。单行框输入 ni、选中「你」，框里只有这一个字；多行框原有的「第二行保留。」一行不变，末尾多了「你」，手动换行 1 处 |
| L04 视口与安全区；L05 分轴滚动与翻页 | 视口单位标尺 240 / 135 / 135 / 240，安全区 (0, 0, 960, 540)；吸附 18 步 |
| A01 变换与原点、A02 过渡时序、A03 关键帧与缓动、A04 整组滤镜与透明度 | 7、5、10 个采样点和透明度链各步读数符合 |
| 系统刘海 | 模拟左侧刘海后，系统留白 72 像素，安全区变为 (72, 0, 888, 540) |
| E04 Android 安装与恢复 | 退后台再恢复，切后台和恢复两个计数各由 0 变为 1，页面包格式 67 |
| E05 压力与性能 | P95：500 根色条 26.9 毫秒、C03 41.1 毫秒、A04 31.5 毫秒，每组 120 帧 |
| H03 作者着色器 | 与参照画面单通道最大差 1，命中一致率 1.0 |

帧时是这台机器上模拟器的读数，只说明各场景跑得动，不作为性能指标。

## 复跑

从集成提交的检出里运行，需要 Python 3.11+、Playwright、Android SDK 的模拟器和 `adb`。模拟器不开窗口（`-no-window -gpu host`）；桌面参照帧由 Godot 经共享启动器在独立桌面生成。CI 每轮用新的验收密钥签名，模拟器里装过旧包时要先 `adb uninstall org.yio.museum`。

```powershell
$commit = 'b3a0d364ea8edbe8c5a418d6c536328dcb187886'
$kit = 'target/kit/yio-0.2.1-windows-x64'
$engine = 'Godot_v4.7.2-stable_win64_console.exe 的路径'
$chrome = "$env:ProgramFiles/Google/Chrome/Application/chrome.exe"
$adb = "$env:ANDROID_HOME/platform-tools/adb.exe"
$serial = 'emulator-5554'  # 从 adb devices 获取
$out = 'target/m3-android'

gh run download 47332794368 -R 15wtyuan/Yio -n "museum-android-apk-$commit" -D "$out/ci"

python tests/consumer/museum_desktop_frames.py $kit $engine "$out/desktop" --browser $chrome
python tests/consumer/museum_android.py "$out/ci/Yio-Museum-0.2.1-9-android.apk" "$out/desktop/godot" "$out/device" --adb $adb --serial $serial --standard --project examples/native-museum --kit $kit --browser $chrome --shader-frames "$out/desktop/godot" --gesture-frames "$out/desktop/godot" --scroll-frames "$out/desktop/godot" --followup --layout --compositing --animation --keyframes --catalog --engineering --dialogs --cutout --pinyin
```

`--pinyin` 要求模拟器里装有 Fcitx 5 拼音；没有就去掉这一项，I02 只回放系统键盘和剪贴板。设备读数和截图写在第三个位置参数（上例的 `"$out/device"`）指定的目录里，本目录的 `android.json` 是其中的 `android.json` 原件。
