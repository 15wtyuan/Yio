# Yio 开发约定

- 开发环境与本地验证命令见 [CONTRIBUTING.md](CONTRIBUTING.md)。
- 设计师在游戏工作区与 AI 协作。项目美术规范由该游戏维护，Yio 负责 HTML/CSS 围栏、预览、打包和引擎接入。
- Godot 是首个宿主。涉及引擎的代码集中在宿主边界，共享核心保留引擎无关的语义。
- 注释只解释从代码难以看出的约束或原因。修改前读相关实现，按实际行为验证。

## Windows 后台运行 Godot

- 普通检查默认使用 `--headless`。截图、像素比对等需要真实渲染时，直接在隔离的图形会话中启动 Godot。测试和验收脚本间接启动 Godot 时也遵守此约定。
- Python 验收复用 `run_godot([engine, *flags], cwd)`。PowerShell 调用 `python tests/consumer/godot_capture.py $Godot @flags`，在仓库外运行时使用脚本的绝对路径。它用 `CreateDesktop` 和 `STARTUPINFO.lpDesktop` 启动 Godot 主程序，自动处理 `*_console.exe`。[共享启动器](tests/consumer/godot_capture.py) · [首屏和背包验收命令](CONTRIBUTING.md#提交前验证)
- 验收中调用 `yio verify --render` 时，使用同一启动器的 `--verify` 入口，让 CLI 创建的 Godot 子进程也在隔离桌面运行。[诊断验收示例](tests/consumer/diagnostics.ps1)
- 隔离启动失败时，先排查隔离环境。在用户当前桌面创建窗口前必须征得用户同意，即使窗口会被移到屏外、缩小或设为不抢焦点。
