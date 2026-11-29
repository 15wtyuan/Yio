# Android 标本馆 0.2.0（3）

版本 3 修复了文本框随外层容器滚动后，触摸位置与插入光标不一致的问题。APK 从修复提交的干净工作树构建。包名为 `org.yio.museum`，版本名为 `0.2.0`，安装版本号为 `3`，可覆盖安装此前的版本 2。[冻结源码](https://github.com/15wtyuan/Yio/tree/36ef9798c5dccc0aad6e5542890a53f21630c99e) · [版本 2 记录](../final/README.md)

| 成品检查 | 实测结果 |
| --- | --- |
| 文件 | `Yio-Museum-0.2.0-3-android.apk`，194,882,807 字节 |
| SHA-256 | `dec14f28618fd23b68c71362c32421ee82e1b724ecb98f8a807264bc4083bd0c` |
| Android 配置 | release，minSdk 24，targetSdk 36。与版本 2 使用同一验收签名证书，APK 签名方案 v2 通过。 |
| 原生库 | arm64-v8a 和 x86_64 各 13 份。逐库核对 ELF 架构、每个加载段的 16 KiB 对齐以及 APK 内的打包对齐。 |
| 标本资源 | 包内 `museum.pkg.bin` 的 SHA-256 为 `76dab4f439c9b6320dd94ef527d21357f58cd4c32391b6e2821bef29c30122b6`。 |

在冻结源码的工作树运行导出脚本，选择 `--abi arm64-v8a --abi x86_64 --release --version-code 3`。两份 Yio 原生库在每种 ABI 下的摘要及完整签名证书指纹见构建清单。[构建清单](release.json) · [Android 导出步骤](../../../design/android-export.md)

## 模拟器 5562 · 中文输入、手势与动效

Android 16 / API 36，x86_64，960 × 540，使用 Fcitx 5 拼音。覆盖安装后从设备读取已安装 APK 的 SHA-256，与上表一致。冷启动后使用触摸、系统按键和桌面参照帧核对下列标本。[设备与逐项读数](emulator-input/android.json) · [触点](emulator-input/touches.json) · [应用日志](emulator-input/godot.log)

| 标本 | 验收所得 |
| --- | --- |
| I02 输入法 | 分别在单行和多行框点按 n、i，再从候选栏选「你」。单行 UTF-16 长度为 1，多行末行为「第二行保留。你」，手动换行仍为 1 个。[选择前](emulator-input/I02-single-compose.png) · [单行结果](emulator-input/I02-single-result.png) · [多行结果](emulator-input/I02-multi-result.png) |
| I06、I07 手势与对话框 | I06 核对 11 组画面和计数，包含按下、捕获、取消与方向键重复。I07 运行 21 步，检查模态焦点、确认、取消和非模态输入。[I06 键盘读数](emulator-input/I06-12.png) · [I07 确认后焦点](emulator-input/I07-12.png) |
| A01–A04 动效 | A01 取得 7 组变换和命中结果，A02 取得 5 组过渡结果，A03 取得 10 组关键帧与事件结果。A04 采样三层卡面彩色、过渡、变灰及反向恢复，并检查组透明度。[半程](emulator-input/A04-mid.png) · [灰阶](emulator-input/A04-gray.png) · [恢复](emulator-input/A04-reversed.png) |
| S02、P04 | S02 检查选择、复位和退后台返回。P04 检查初态、加宽、加高、填心、留空及复位的采样和按钮计数。 |
