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
