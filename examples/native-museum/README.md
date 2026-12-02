# 标准 Godot 行为标本馆

从仓库根目录执行以下命令。安装器把游戏、M2 的同一份 UI 源文件和原生场景复制到一个新目录，并用标准接入包执行 init、check 和 build。

```powershell
$kit = ./tools/package-dev.ps1 -Profile debug
python examples/native-museum/install.py $kit target/playable-museum
```

用标准 Godot 打开生成的 project.godot，运行主场景后从目录进入标本，点击页面左上方返回。目录进出会卸载旧页面。各标本的操作、当前支持程度和复跑命令见[行为回放记录](../../docs/evidence/m3-behavior-museum/README.md)。
