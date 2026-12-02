# 标准 Godot 运行时帧验收

从仓库根目录用 PowerShell 7 执行。需要标准版 Godot、Pillow、Playwright。Windows 的采集器将 Godot 放在私有桌面内，Chromium 以无头模式运行。Linux 请在有显示的会话或 `xvfb-run -a` 下运行 Python 命令。

```powershell
python -m pip install pillow playwright "pywin32; sys_platform == 'win32'"
python -m playwright install chromium
$kit = ./tools/package-dev.ps1 -Profile debug
$godot = ./tools/install-godot.ps1
python tests/consumer/native_render.py $kit $godot target/native-render
```

可加 `--browser <Chromium 可执行文件>` 使用本机浏览器。`--case` 接受下表中的用例名，可以重复指定。只复跑透明度、合成组和 shader 生命周期时，在命令末尾加 `--case paint --case compositing --case shaders`。

脚本在干净游戏里安装插件，构建标本馆和测试页面。每次变更后等下一次 `process_frame` 和该帧的 `RenderingServer.frame_post_draw`，读取 960 × 640 视口的 RGB。运行目录保留每步的 PNG、Godot 日志和 render.json，报告内的 xy 是截图坐标。[GDScript 动作](../../../tests/consumer/native_render/probe.gd) · [像素和容差断言](../../../tests/consumer/native_render.py)

| 用例 | 操作与取样 |
| --- | --- |
| paint | 用 [M2 paint 页面](../../../tests/consumer/managed/paint.html) 改前景色和行内样式，比较当前 Chromium 预览的 18 个锚点与 8 个区域。包括方向图四角、九宫格、渐变、边框阴影、圆角嵌套裁剪和灰化。静止帧的网格上传数应持平。静态源码直接带有两个变更的页面用于全量首帧，整张图逐像素等于增量帧。另用 [opacity 页面](../../../tests/consumer/native_render/opacity.html) 对照黑底上的纯色、位图、不透明渐变与半透明渐变叠底在 CSS `opacity: 0.5`、`stage.modulate.a = 0.5` 及不透明渐变透明度过渡中间帧下的像素。 |
| type | T01 以灰度小于 120 提取字形，和 [M2 着墨框](../m2-museum/T01.json) 比较；表情回退与直接指定字体的位图须相同。追加新字形后旧文本仍可见，恢复文本后全图复原。T02 逐行数硬换行、空行和软换行的着墨。T03 把宽度从 100 调成 240，检查行数与三种富文本颜色。T04 依次采集初始、叠加效果、复位三帧（T04-0～T04-2.png），按 M2 的 15 项字形着色检查核对墨迹边界、描边、阴影、发光、模糊、下划线和渐变裁切。[T04 基线](../m2-museum/T04.json) |
| masks | 用 [P05 的取样点](../m2-museum/P05.json) 对照圆形、多边形、外部矩形与内部多边形的交集。移动内层后再次量右边界。 |
| animation | 以 60 fps 切换 A04 灰化，经过 60 次更新后反转，记录反转首帧及恢复终点。另测整组灰化、50% 透明、内外层各 50%、两段亮度滤镜。卡底、插画和文字分别在元素内的 (3,5)、(3,5)、(16,20) 取样。[M2 对照](../m2-museum/physical-followup/A04.json) |
| compositing | 黑底上分别绘制渐变、描边、三层投影和发光的单字。以全亮帧的 RGB × 0.5 核对半透明帧，再检查全透明帧的着墨。将舞台移到小数坐标，传入 1.25 倍布局缩放与偏移，比较直接绘制和两层恒等滤镜的整幅图像。移出视口、移回和关闭控件像素吸附后重复取样。[字形与直边模板](../../../tests/consumer/native_render/compositing.html) |
| shaders | 两个挂载实例共用 [foil.gdshader](../../../examples/museum/effects/foil.gdshader)。改 A 的 ink、释放、换图集页、隐藏与显示、重绑、指定源纹理、卸载与重挂。再将两个实例放进同一个反色组，只改 A 的 ink。每步都在 A 和 B 的 (60,40)、(24,20)、(1,1) 取主体、亮纹、圆角外的颜色，同时记录图集、网格、材质与绑定计数。[M2 着色器对照](../m2-host/H03.json) |

Windows 上使用 Godot 4.7.2 标准版、OpenGL Compatibility、GeForce RTX 3060 和 Chromium 158.0.8127.89。18 个 paint 锚点通过。普通图片的四个方向色和全部像素与 Chromium 相同。九宫格单通道差超过 12 的像素占 9.88%。首次上传 15 个网格，静止时增加 0，修改两块后增加 2，与全量首帧的视口像素完全相同。

T04 的 15 项着墨框与 M2 Godot 记录逐项一致。104 px 宽的渐变字中，纯红像素最右位于局部 x=37，纯蓝像素最左位于 x=38。切到叠加状态后渐变铺满 104 × 56 的文字框，复位后回到字形。

62 个 Godot 帧中，纯色、位图和渐变在 CSS 或舞台半透明时均取到 `#7f0000`。红色半透明渐变叠在蓝底并减半后为 `#3f003f`，渐变淡出的动画中间帧为 `#950000`。四种单字特效在半透明时的最大通道误差均为 1，全透明时均无着墨。两层滤镜与直接绘制的最大通道差为 2，关闭控件像素吸附时为 1。两组移出视口后可见组和非空边界数均为 0，移回当帧两者均恢复为 2。

两个 shader 实例首次绑定时主体分别为 `#80b6a0` 和 `#e5af57`，只调 A 后变为 `#e3836e` 和 `#e5af57`，网格上传计数保持 7。A 的墨色改为半透明后，主体叠在深绿底上为 `#75323c`。在反色组里改 A 后两处为 `#1c7c91` 和 `#1a50a8`。普通贴图从独立页 A 换到 B 后驻留 1 页，隐藏该图后为 0，再次显示回到 1。卸载一个实例时画布项目、绘制材质、作者绑定数从 6/4/2 降至 3/2/1，重挂后恢复。关页后三项均为 0。[逐帧取样与计数](render.json) · [半透明 shader 的下一帧](shader-alpha.png) · [A04 灰化中途](mid.png)

向已有绑定传入 0 × 0 源纹理时，原绑定仍显示上一帧的颜色。1 × 1 源在 2 × 2 子视口中正确采样。隐藏整个反色组后，作者子视口停用，合成组数归零。切页时，在旧绑定的 `released` 回调内再次打开页面，新页绑定数为 0，下一帧在 (160,40) 取到新页的红色渐变。
