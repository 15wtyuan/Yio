# M3 验收读数

对应 [M3 验收记录](../M3.md)和 #50。被测提交 `b3a0d364ea8edbe8c5a418d6c536328dcb187886`，页面包 `museum.pkg.bin` 的 SHA-256 为 `f25a953a03d0b79f2dd09bbb830f0fee2b3e4775a50ad5d01f483d63f8a9d4e9`。

| 文件 | 内容 | 来源 |
| --- | --- | --- |
| [museum-70.md](museum-70.md) · [catalog-70.json](catalog-70.json) | 70 项在 Windows、Linux 的标准 Godot 与 Chromium 的逐项结果，对应 M2 的 60 组场景、556 步和 1,249 个观测点 | `m3_acceptance.py` 合成两份 `m3_museum.py` 输出 |
| [fence-parity-b3a0d364.md](fence-parity-b3a0d364.md) | 五入口围栏核对在集成提交上的汇总，1075 个用例各过 5 个入口 | `entry_points.py --browser --capture --godot`，用本 PR 修正后的核对工具 |
| [load-check/](load-check/summary.md) | 标准 Godot 加载检查：默认首屏、圆角页和 70 件标本 | `load-check.py --capture`，用版本化插件包 |
| [blockers-35.json](blockers-35.json) | 对照 #35 的八个卡点逐条写现状，附命令行、导出和 PowerShell 5.1 的原始读数；另有本轮新看到的三个缺口 | 见下文「对照首次盲测」 |
| [ci-runs.json](ci-runs.json) | 集成提交上两次 CI 运行的作业、步骤结论、工件名称、大小与散列 | `gh run view`、`gh api` |
| [android-local/](android-local/README.md) | 集成提交的标本馆 APK 在本机 Android 15 模拟器上的全套读数：70 项目录和设备专项 | `museum_android.py` |
| [first-contact/](first-contact/README.md) | 陌生 AI 从安装到桌面导出：游戏基线、第一条消息、设计反馈、它自己找到入口的路径、观察者在预览、游戏和导出成品上的独立核对、它对游戏的改动，以及 2026-12-04 预演的记录 | 受测会话的模型日志转存，观察者的浏览器、游戏和成品取证 |

## 各平台的来源

- Windows：一台 Windows 10.0.26200 机器，Godot `4.7.2.stable.official.ed1daf0bf`，Chromium `158.0.8127.89`。70 项和加载检查在提交 `b3a0d364` 的干净检出上用版本化插件包 `yio-0.2.1-windows-x64`，其中 `yio.exe` 的 SHA-256 为 `a939d3d5f34a283928723b839227ef05e3a4e06f4c9eecc51949398361d4a86d`。五入口核对用本 PR 分支的源码构建的调试版命令行：命令行的源码与集成提交相同，另带本 PR 对核对工具的修正，所以报告里记的被测提交是分支上的 `6d1756a`。
- Linux：GitHub Actions 的 `ubuntu-latest`。视觉 29 项取自 CI 运行 [47332794446](https://github.com/15wtyuan/Yio/actions/runs/47332794446) 的 `visual-museum-linux` 工件，行为 41 项取自 Standard Godot plugin 运行 [47332794368](https://github.com/15wtyuan/Yio/actions/runs/47332794368) 的 `behavior-museum-<提交>` 工件。Godot 版本相同，Chromium `158.0.8127.88`。
- Android：Standard Godot plugin 运行 47332794368 的 `museum-android-apk-<提交>` 工件，在本机 Android 15 / API 35 的 x86_64 模拟器上回放，见 [android-local/](android-local/README.md)。
- CI 的视觉标本步骤只在 Linux 上运行，所以 Windows 的 29 项要在本机跑。

## 对照首次盲测

[#35 的观察记录](https://github.com/15wtyuan/Yio/issues/35#issuecomment-7269607643)按使用顺序列了八个卡点。本轮逐条复核，原始读数在 [blockers-35.json](blockers-35.json)。

- 安装路径：照 README「给已有的标准 Godot 游戏安装插件」，在 Windows PowerShell 5.1（`5.1.26100.9818`）里依次执行 `gh run download`、`Get-FileHash`、`Expand-Archive` 和 `yio init`，四步都通过。
- 命令行：在基线游戏的副本里 `yio init`，放入一张卡片写了 `border` 和 `border-radius` 的页面，执行 `check`、单页 `build`、整包 `build` 各三次；另在只做过单页构建的副本里确认没有 `yio_resources/active.json`。
- 导出：给只做过单页构建的副本写一个指向官方调试模板的预设，`godot --headless --export-debug`，然后整包 `build` 再导出，并从另一个目录无窗口启动成品。三次 Godot 都经共享启动器在独立桌面运行。
- 加载与圆角：[load-check/summary.md](load-check/summary.md)。
- 围栏：[fence-parity-b3a0d364.md](fence-parity-b3a0d364.md)。

## 复跑

从仓库根目录运行，需要 PowerShell 7、Python 3.11+、Playwright、Pillow，Windows 另需 pywin32。下面写的是本轮的提交和两次运行号，换一次验收时换成对应的值。

`m3_acceptance.py` 要求两份索引来自同一提交，所以 Windows 的读数要在被测提交本身的检出里跑，不能在带验收记录的分支上跑：

```powershell
git worktree add --detach ../Yio-at-main b3a0d364ea8edbe8c5a418d6c536328dcb187886
cd ../Yio-at-main

$commit = 'b3a0d364ea8edbe8c5a418d6c536328dcb187886'
gh run download 47332794368 -R 15wtyuan/Yio -n "yio-windows-x64-$commit" -D .yio/download/47332794368
Expand-Archive ".yio/download/47332794368/yio-0.2.1-windows-x64.zip" -DestinationPath target/kit -Force
$kit = 'target/kit/yio-0.2.1-windows-x64'
$engine = ./tools/install-godot.ps1
$chrome = "$env:ProgramFiles/Google/Chrome/Application/chrome.exe"
$templates = ./tools/install-export-templates.ps1 -Standard -TemplateDirectory .tools/templates
$out = 'target/m3-acceptance'

python tools/load-check.py --kit $kit --godot $engine --browser $chrome --out "$out/load-check" --capture

python tests/consumer/visual_museum.py $kit $engine "$out/visual" --browser $chrome
python tests/consumer/behavior_museum.py $kit $engine "$out/behavior" --browser $chrome --export-template "$templates/windows_debug_x86_64.exe"
python tests/consumer/native_stages.py $kit $engine "$out/stages" --browser $chrome
python tools/catalog/m3_museum.py "$out/behavior/report.json" "$out/visual" "$out/windows.json" --stages "$out/stages/stages.json"

gh run download 47332794446 -R 15wtyuan/Yio -n visual-museum-linux -D "$out/ci/visual-museum-linux"
gh run download 47332794368 -R 15wtyuan/Yio -n "behavior-museum-$commit" -D "$out/ci/behavior-museum"
python tools/catalog/m3_museum.py "$out/ci/behavior-museum/report.json" "$out/ci/visual-museum-linux" "$out/linux.json"

# m3_acceptance.py 随本验收 PR 入库，复跑 b3a0d364 时从主线检出调用
python <主线检出>/tools/catalog/m3_acceptance.py "$out/catalog-70.json" "windows=$out/windows.json" "linux=$out/linux.json" --table "$out/museum-70.md"
```

五入口核对要构建命令行，用到的核对工具带本 PR 的修正，所以本轮它另在带这处修正的检出里跑，下面两条在那个检出里执行：

```powershell
cargo build --locked -p yio -p yio-godot
python tools/catalog/entry_points.py target/debug/yio.exe target/m3-acceptance/fence-parity --browser --capture --godot
```

安卓全套的命令在 [android-local/README.md](android-local/README.md#复跑)。

`m3_museum.py` 核对原目录、场景计数、每项提交和同包摘要，任一端未通过时退出码为 1。`m3_acceptance.py` 要求两份索引来自同一提交、同一页面包和同一份 M2 基线，否则报错。没有 PowerShell 7 时，上面各条 `python` 和 `cargo` 命令可以直接执行；加载检查内部用普通方式启动无窗口 Godot，请让它在独立桌面上运行。

Linux 上另有 CI 在同一提交跑完 [CI 工作流](../../../.github/workflows/ci.yml)里的桌面输入、GDScript 与 C# 共用舞台、Godot .NET 输入对照和视觉标本；[插件工作流](../../../.github/workflows/plugin.yml)封包后在 Windows 和 Linux 安装、导出并启动成品，在 Android 模拟器安装双 ABI 的包，并回放 41 项行为标本。
