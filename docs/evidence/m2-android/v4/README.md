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
