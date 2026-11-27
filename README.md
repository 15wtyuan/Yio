# Yio

Yio 是为 AI 创作流程设计的跨引擎游戏 UI 框架，首个目标引擎是 Godot。设计师在游戏项目的工作区与 AI 对话，用浏览器确认界面与交互。AI 使用约定范围内的 HTML/CSS 描述界面，再把确认过的交互接到游戏数据和事件上。

## 开发状态

在普通 Godot 游戏中可以安装开发包，将 HTML/CSS 构建为页面包，交给共享 Rust 核心布局、Godot 宿主绘制。示例首屏包含可修改的标题和色块。安装和启动步骤见[随包使用说明](crates/cli/templates/使用说明.md)，实际画面见[首屏截图](docs/evidence/first-screen.png)。

## 参与开发

本地环境安装与 CI 同款命令见[贡献指南](CONTRIBUTING.md)。可以通过 [Issues](https://github.com/15wtyuan/Yio/issues) 提交可复现的问题或使用场景。

项目使用 [MIT 许可证](LICENSE)。
