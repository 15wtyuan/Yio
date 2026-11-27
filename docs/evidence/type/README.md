# 图文对照

运行 `tools/test-managed.ps1 -Scenario type -CaptureDirectory docs/evidence/type -Browser <Chrome>`。测试游戏注册 DejaVu Sans 为默认字体、霞鹜文楷为汉字回退。场景诊断中的字体 ID 取自实际绘制字形。

145 px 的容器用 16 px 字、24 px 行高、1 px 字距排出三行。Chrome 和 Godot 的三个断点相同，行宽分别是 132.984、132.984、34 px。含图片和两个链接的段落在 300 px 宽度只有一行；改文案并收窄到 135 px 后排成三行，两端断点仍一致。Godot 在 1×、2× 下按新的行内区域点击，业务依次收到 `open-shop` 与 `open-bag`，共八次。

测量以字形前进宽度和行盒为准。浏览器字体抗锯齿与 Godot 的 SDF 字形边缘有像素差异，两端截图保留在本目录中。另在同一页追加「枫溪雪鹭」四个新字，检查 Godot 继续使用同一张字体纹理，并逐字节核对另一段静态文字的视口像素。
