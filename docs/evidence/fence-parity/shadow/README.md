# V275、V276 阴影颜色对照

[最小页](main.html) 用同一个 `color:#80b6a0`、DejaVu Sans 字体和四个 64×64 的白盒。第一列省略阴影颜色，第二列显式指定文字色，第三列给盒阴影指定 30% 黑色、给文字阴影指定黑色，第四列无阴影。盒阴影偏移为 `2px 3px`，各列在字母 H 所在的 span 上声明 `text-shadow:0 0 2px` 或相应对照值。

| 360×128，1× | 盒阴影像素 RGB（省略 / 显式绿 / 显式黑 / 无） | 字形区域与省略颜色相比，不同的像素数（显式绿 / 显式黑 / 无） |
| --- | --- | --- |
| Chromium 145.0.7632.6 | 80b6a0 / 80b6a0 / a6a6a6 / eeeeee | 0 / 408 / 352 |
| 标准 Godot 4.7.2，Compatibility | a7a7a7 / 80b6a0 / a7a7a7 / eeeeee | 0 / 0 / 0 |

盒阴影采样点在每列左上角加 (32, 65)，背景为 #eee。Chromium 省略盒阴影颜色时与文字色一致，Godot 与 30% 黑色对照一致。文字比较在每个引擎自己的同一帧中完成，裁取每盒中央 48×48 区域逐像素比较。Godot 四个字形区域都含 261 个非白像素，均与无阴影对照逐像素相等。该页可以确认文字阴影没有产生可见差异，无法由这次采样推定游戏画出的文字阴影颜色。[读数](result.json) · [Chromium 原图](chromium.png) · [Godot 原图](godot.png)

这两个合法输入随 [#39](https://github.com/15wtyuan/Yio/issues/39) 追踪标准宿主的绘制结果。复测时使用同一页，对照同一引擎的省略颜色、显式文字色和无阴影三个结果。

## 复跑

在仓库根目录准备与五入口核对相同的 Python 依赖（Playwright、Pillow，Windows 另需 pywin32），在 PowerShell 中运行。浏览器默认使用 Playwright 安装的 Chromium，可通过 `--browser` 给出本机浏览器路径。脚本安装独立游戏，整包构建后通过共享私有桌面启动器采集 Godot 帧，再采集文件预览。输出包括原图和逐列读数。

```powershell
cargo build --locked -p yio -p yio-godot -p yio_ffi_c
$godot = ./tools/install-godot.ps1
python docs/evidence/fence-parity/shadow/probe.py target/debug/yio.exe $godot target/shadow-comparison
```
