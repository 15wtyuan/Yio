# V271–V274、V277、V278 的实际帧

[最小页](main.html) 在 200×136 视口按四行排布色块。底色为 `#142431`，每个色块为 32×28，原色为 `#de6742`。Chromium 145.0.7632.6 打开文件预览，标准 Godot 4.7.2 Compatibility 加载整包。两端在实际色块矩形的中心采样，再等 250 ms 取第二帧。[两次读数、工具版本及摘要](result.json)

| 用例与对照 | Chromium 中心 RGB | Godot 中心 RGB |
| --- | --- | --- |
| V272–V274。原色、`opacity:50`、`1.5`、`-0.5`、`0` | de6742 / de6742 / de6742 / 142431 / 142431 | de6742 / de6742 / de6742 / 142431 / 142431 |
| V277。`grayscale(1)` 后接 `brightness()`、`brightness(1)`、`brightness(0)` | 7e7e7e / 7e7e7e / 000000 | de6742 / de6742 / de6742 |
| V278。`.child:nth-child(-n+2)` 三个同级色块 | 4b9a77 / 4b9a77 / de6742 | 4b9a77 / 4b9a77 / de6742 |
| V271。`animation:missing 500ms linear`，没有同名关键帧 | 两帧均 de6742，浏览器报告 0 个活动动画 | 两帧均 de6742 |

V271 旁边的色块有同名关键帧，按 1 秒周期从红色过渡到蓝色。两次采样在两个引擎中均得到不同颜色。

V277 在 Chromium 中可见灰度，显式给亮度 0 后变黑。标准宿主中这三个色块都保留原色。围栏接受和共享样式解析可由 #37 验证，标准宿主的滤镜绘制跟随 [#39](https://github.com/15wtyuan/Yio/issues/39) 复测本页的第二行。

| Chromium 首次采样 | Godot 首次采样 | Chromium 第二帧 | Godot 第二帧 |
| --- | --- | --- | --- |
| ![Chromium](chromium.png) | ![Godot](godot.png) | ![Chromium 250 ms](chromium-later.png) | ![Godot 250 ms](godot-later.png) |

## 复跑

脚本与阴影用例共用采样器，依赖 Playwright、Pillow，Windows 另需 pywin32。将 `$godot` 设为仓库指定的标准版引擎路径。Windows 有窗口的 Godot 运行于私有桌面。

```powershell
cargo build --locked -p yio -p yio-godot -p yio_ffi_c
python docs/evidence/fence-parity/values/probe.py target/debug/yio.exe $godot target/values-comparison
```
