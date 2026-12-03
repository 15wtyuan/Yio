# 标准 Godot 行为标本馆

从仓库根目录执行以下命令。安装器把游戏、M2 的同一份 UI 源文件和原生场景复制到一个新目录，并用标准接入包执行 init、check 和 build。

```powershell
$kit = ./tools/package-dev.ps1 -Profile debug
python examples/native-museum/install.py $kit target/playable-museum
```

用标准 Godot 打开生成的 project.godot，运行主场景。目录可按组或关键词筛选。点击标本左上角的「返回目录」会释放旧页并恢复筛选和滚动位置。L/I/C/H/E 的 41 个标本使用游戏脚本和真实数据。安装器也会复制同目录的视觉脚本，游戏进入 S/P/T/A 页时会挂接 `visual_pages.gd`。[逐 ID 读数与复跑命令](../../docs/evidence/m3-behavior-museum/README.md)
