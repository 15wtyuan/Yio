# 跨样式表的变量图片

父元素声明 `--art:url(icon.png)`。左右两个 8×8 色块各由自己的外链样式表用 `background-image:var(--art)` 取图。两个目录都含 `icon.png`，颜色分别为 #bb3388 和 #3388bb。[页面](main.html) · [左侧样式](left/skin.css) · [右侧样式](right/skin.css)

标准 Godot 4.7.2 加载整包后，在 160×120 视口的 (4,4)、(16,4) 分别采到 bb3388、3388bb。围栏检查与标准宿主以使用声明所在的样式表目录解析相对 URL。CSS Variables 编辑草案 §2.1 给出了相同语义的跨目录例子。[游戏截图](godot.png) · [CSS Variables §2.1](https://drafts.csswg.org/css-variables/#syntax)

Chromium 158.0.8127.89 的文件预览在这两个坐标均采到 bb3388。直接在浏览器打开原始 HTML，读取两个元素的 `getComputedStyle(element).backgroundImage`，同样都解析成 `left/icon.png`。以下对照也在直接打开的原始页完成。[浏览器截图](chromium.png)

| 改动 | 实际使用的目录（按 DOM 顺序） |
| --- | --- |
| 只保留左侧元素 | left |
| 只保留右侧元素 | right |
| 两个元素，左、右 | left、left |
| 两个元素，右、左 | right、right |
| 元素左、右，交换 head 中两个 link 的顺序 | left、left |
| 元素左、右，用两个独立变量名，都声明为 `url(icon.png)` | left、right |

复跑游戏时把 main.html、left 和 right 放进新游戏的 ui 目录，执行 `yio atlas set left --dir left --size 128`、`yio atlas set right --dir right --size 128`、`yio build`，用共享私有桌面启动器加载默认首屏。单一变量需要从两个目录取同名图时，可以在源码使用两个变量名以避开此次 Chromium 差异。运行时 SDK 新注入的图集键继续按原值查找。

另测块容器中单独的行内 `<img style="width:48px;height:48px">`。浏览器和标准 Godot 都在 [0,0,48,48) 画满 2,304 个图片色像素。标准 Godot 将图片排进行内片段，`stage.element(id).rect` 读取独立布局盒时返回 [0,0,0,0]。父容器设为 `display:flex` 后，两端都报告 [0,0,48,48]。矩阵用 flex 容器核对单页资源加载、色块矩形与六个采样点。行内片段的几何读取归宿主查询接口。
