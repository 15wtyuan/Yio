# Android 标本馆 0.2.0（4）

版本 4 将 CSS 盒子的浮点坐标保留到视口缩放之后，修正高密度屏上的布局边界。版本 3 的外层滚动文本框光标修复也在此包中。APK 从 `b721afb80cad00d75094400ed79ae691151f1aba` 的干净工作树构建。[冻结源码](https://github.com/15wtyuan/Yio/tree/b721afb80cad00d75094400ed79ae691151f1aba) · [版本 3 记录](../v3/README.md)

| 成品检查 | 实测结果 |
| --- | --- |
| 文件与版本 | `Yio-Museum-0.2.0-4-android.apk`，194,882,879 字节。包名 `org.yio.museum`，版本 `0.2.0 (4)`。 |
| SHA-256 | `862a47ab9a3e474b08e8feddbb9e4a490ba360e1e82c5b0061c447f32c4a0983` |
| Android 配置 | release，minSdk 24，targetSdk 36。APK v2 签名校验通过，证书与版本 2、3 一致。 |
| 原生库 | arm64-v8a 和 x86_64 各 13 份。逐库核对 ELF 架构与每个加载段的 16 KiB 对齐，另行验证 APK 内对齐。 |
| 标本资源 | 包内 `museum.pkg.bin` 的 SHA-256 为 `76dab4f439c9b6320dd94ef527d21357f58cd4c32391b6e2821bef29c30122b6`。 |

在冻结源码上执行 Android 导出脚本，选择 `--abi arm64-v8a --abi x86_64 --release --version-code 4`。构建清单保留完整证书指纹和每种 ABI 下两份 Yio 原生库的摘要。[构建清单](release.json) · [导出步骤](../../../design/android-export.md)

## 模拟器 5562 · 中文输入与交互

Android 16 / API 36，x86_64，960 × 540。版本 4 覆盖安装版本 3 后，先从设备核对安装包摘要，再冷启动标本馆。使用 Fcitx 5 拼音软键盘和同版桌面 Godot 参照帧运行输入与动效组。[设备和逐步读数](emulator-input/android.json) · [目录与控件触点](emulator-input/touches.json) · [应用日志](emulator-input/godot.log)

| 标本 | 验收所得 |
| --- | --- |
| I02 输入与候选 | 在单行和多行框分别触摸 n、i 并选中「你」。单行 UTF-16 长度为 1，多行仍有 1 个手动换行，末行显示「第二行保留。你」。[候选](emulator-input/I02-single-compose.png) · [单行](emulator-input/I02-single-result.png) · [多行](emulator-input/I02-multi-result.png) |
| I06、I07 | I06 核对捕获、取消、长按及重复按键在内的 11 组计数和画面。I07 运行 21 步，检查模态焦点、确认与取消、焦点归还以及非模态输入。[I06](emulator-input/I06-12.png) · [I07](emulator-input/I07-12.png) |
| A01–A04 | 变换与命中 7 组，过渡 5 组，关键帧与事件 10 组。A04 量取整组变灰各层的中间色、灰阶和折返，还检查了嵌套透明度。[半程](emulator-input/A04-mid.png) · [灰阶](emulator-input/A04-gray.png) · [恢复](emulator-input/A04-reversed.png) |
| S02、P04 | S02 选择态在后台恢复后保留。P04 的初态、加宽、加高、填心、留空和复位各核对四角和中心色样、按钮计数。 |
