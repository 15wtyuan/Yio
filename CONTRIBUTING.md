# 参与 Yio 开发

## 首次配置

安装 [rustup](https://rustup.rs/)。Windows 选用 MSVC，并按 rustup 的提示安装 Visual Studio C++ 构建工具。在仓库根目录运行以下命令会启用 [rust-toolchain.toml](rust-toolchain.toml) 指定的 Rust、rustfmt 和 Clippy。

```sh
rustup show active-toolchain
```

在 Windows x64 或 Linux x64 安装 [PowerShell 7](https://github.com/PowerShell/PowerShell#get-powershell)。在仓库根目录的 PowerShell 会话运行以下命令。脚本下载 [.godot-version](.godot-version) 指定的 Godot 官方发行包，核对 SHA-256，将程序解压到本地 `.tools/` 并返回路径。

```powershell
$env:GODOT_BIN = ./tools/install-godot.ps1
cargo test --locked --workspace
```

也可以使用已经安装的同版本 [Godot](https://godotengine.org/download/archive/)。将环境变量 `GODOT_BIN` 设为可执行文件的绝对路径，或让命令行能直接运行 `godot`。Windows 建议使用发行包内的 `_console.exe`。重新打开终端后可再次运行安装脚本取回路径，已有安装会直接复用。

## 提交前验证

从仓库根目录执行以下命令。最后一项启动 Godot，加载测试场景并等待场景脚本执行到第一帧。

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo check --locked --workspace --all-targets --no-default-features
cargo test --locked --workspace
```

CI 在推送到 `main`、向 `main` 发起 PR 或手动运行时，在 Ubuntu 和 Windows 上执行这些检查。如需定位运行失败，可直接在 Godot 中打开 [测试工程](tests/environment/project/project.godot)。

## 提交变更

一个 PR 说明一个改动的动机，以及复现或验证它的方法。修改可观察行为时，请附上能复现该行为的输入和结果。升级 Godot 测试版本时，同步更新 [.godot-version](.godot-version) 和[官方安装包的校验值](tools/godot.sha256)。
