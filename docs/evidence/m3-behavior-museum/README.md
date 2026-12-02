# 标准 Godot 行为标本馆

#47 负责 L 9、I 12、C 8、H 4、E 8，共 41 项。#46 负责 S/P/T/A 的 29 项。M2 的 60 组逐步场景按相同编号关联，#47 占 32 组、368 步，#46 占 28 组、188 步。另有 P04、I02、H01、H02、H04、E01、E03、E04、E05、E08 十项原本使用专项驱动。分组依据见[目录](../../../tools/catalog/specimens.tsv)、[场景入口](../../../tests/consumer/museum.py)和[M2 version 8 汇总](../m2-museum/version8.json)。

## 复跑

在 Windows 的仓库根目录运行。准备 Python 3.11、Playwright、Pillow 和 pywin32。游戏装在临时独立工程里。Windows 上的窗口由共享启动器放在私有桌面，Chromium 无头运行。I02 使用 Windows 系统剪贴板复制、剪切和粘贴样本文字。

```powershell
$kit = ./tools/package-dev.ps1 -Profile debug
$engine = ./tools/install-godot.ps1
$chrome = "$env:ProgramFiles/Google/Chrome/Application/chrome.exe"
python tests/consumer/behavior_museum.py $kit $engine target/m3-47 --browser $chrome
python tests/consumer/native_stages.py $kit $engine target/stages --browser $chrome
```

第一条 Python 命令接受 `--only L05,I01`。返回 1 表示实测与预期有差异，2 表示所选标本尚有仅完成导航的用例。报告逐项保存 Godot 的进入、返回、旧页释放、资源计数，以及两端的各步观测。检查顺序与 M2 同 ID 的 `checks` 一致。图像在运行输出目录中。浏览器根据同一源工程预览 HTML/CSS，Godot 读取本次构建的二进制页面包。

```powershell
$cli = Join-Path $kit yio.exe
python tools/catalog/accepted.py $cli target/accepted
python tools/catalog/diagnostics.py $cli target/diagnostics
python tools/catalog/diagnostic_codes.py $cli target/codes
$scratch = (New-Item -ItemType Directory -Force target/engineering).FullName
./tests/consumer/workspace.ps1 -Cli $cli -Scratch $scratch
./tests/consumer/resources.ps1 -Cli $cli -Scratch $scratch -Godot $engine -CaptureDirectory target/resources
./tools/package-packer.ps1 -OutputDirectory $kit
python tests/consumer/packer_windows.py $kit $engine target/packer
$templates = ./tools/install-export-templates.ps1 -Standard -TemplateDirectory .tools/templates
python tests/consumer/behavior_museum.py $kit $engine target/museum-export --browser $chrome --only E03,E04 --export-template "$templates/windows_debug_x86_64.exe"
```

打包器的窗口截图需要 Pillow 11.2.1 或更新版本。导出验收用标准桌面模板生成可执行文件、PCK 和动态库，从工程外目录启动成品，并从 E04 读回运行中实际加载的包摘要。

两组回放完成后可把 #46 的结果目录与本报告合并。汇总器检查 70 个 ID、32+28 个 M2 场景及每份视觉报告的资源包摘要。两端未全通过时会写出汇总并返回非零。

```powershell
python tools/catalog/m3_museum.py target/m3-47/report.json target/visual target/museum-70.json --supplement docs/evidence/m3-behavior-museum/supplement.json --stages docs/evidence/m3-behavior-museum/stages.json
```

## 专项读数与预期

- I02 单行和多行编辑器均读到正确的系统剪贴板内容，原始记录包含 UTF-8 字节选区、焦点、组合串、值和事件。Chromium 使用 CDP 组合输入。Windows 拼音键 N I 未产生可读取的系统候选，记录为 unverified。
- L04、H01、H02 在 #42 合入后复跑。L04 有九组视口与适配模式。H01 的三轮重挂检查点击收件人、旧订阅与槽资源释放。H02 使用 Camera3D、Sprite3D 和屏幕投影，浏览器通过 DOM 位置及参考图模拟。H04 另以中心像素核对真实墙体遮挡及屏幕计量条。
- H03 的两张卡使用不同的 ShaderMaterial。浏览器用参考图对照采样，Godot 使用作者 shader、独立纹理和真实解绑。
- E01 的 199 条合法声明各走三种写法。101 个反例经 check、build 拒绝，并逐次核对活动清单与包摘要。E06 的数据来自 50 个登记诊断码的实际命令输出。浏览器和游戏中的卡片用于检索这些结果。
- E02 在两次构建中采样资源与字体。E03 的桌面打包器与 CLI 生成的 8 个文件一致，换图前后采样依次为 38734d、66b6c9。workspace.ps1 另外验证升级保留 ART.md、修改过的页面和自建插件配置。
- E04 的 Windows 回放读平台、窗口、生命周期和 SHA-256。浏览器只读自身环境。Android 的安装、后台恢复、系统 IME 和转屏需要同版 APK 与设备，M2 version 8 的旧 APK 摘要单列在原报告。
- E05、E08 的浏览器计时分别基于自身的 DOM 和 requestAnimationFrame。Godot 的节点、实际世界绑定和 120 帧时长需在宿主独立测量。E07 的 Chromium 只对照显隐与颜色，宿主另采样隐藏后及 0.9 秒后的驻留数。

## 本次读数

两个工单的 70 项均指向 museum.pkg.bin，SHA-256 为 `d43b2e46eb40ab892994b054df5773e73c00ff75e659be28c1c8c14377aef045`。Windows 导出成品也读回此摘要。按 ID 核对了 M2 的 60 组场景、556 步和 1249 个原始观测。各行保留实测提交、两端状态和 M2 步数。[70 项索引](catalog-70.json)

标准游戏内通过目录按钮进入并返回全部 41 个页面，逐页核对了旧引用释放。21 项主回放通过（L01–L09、I01、I07、I09、C01、C08、H02、H03、E01–E04、E06）。I02 有桌面输入实测，系统拼音组合待复验。另有 3 项实测差异，16 项主回放仅验证了导航。Chromium 主回放通过 40 项，H01 有独立的双端舞台记录。[完整回放](report.json) · [分项复跑](supplement.json) · [舞台读数](stages.json)

| 待验范围 | 已测结果与后续判据 |
| --- | --- |
| C02、H04 | 当前宿主挂载页面内具名模板失败。H04 已测墙体中心像素从 eab356 变为 586478，HUD 保持 d06648。临时组件与绑定实测 0 / 6，预期 3 / 9。#43 合入后重测模板挂载及释放。 |
| E07 | 六步的即时纹理页驻留数为 2、2、1、0、1、2。等待 0.9 秒后读数相同。M2 的即时预期为 2、2、2、1、1、2，含 0.8 秒宽限期。需维护者确认宿主释放语义。 |
| I03–I06、I08、I10–I12 | 逐 ID 补齐原场景的指针、控件和时序输入，并读取交互后的状态。 |
| C03–C07、E05、E08 | 用 #43 合入后的组件 API 验证查询、列表增删和销毁；在宿主重测性能场景的节点、绑定数和帧时。 |
| H01 | 独立探针完成三轮重挂和释放。馆内页面的舞台重挂交互仍需接入。 |
| I02、E04 | 复验 Windows 系统拼音组合。E04 已测 Windows 导出，Android 同包安装、转屏、生命周期和 IME 待设备实测。 |

E03 的升级专项从提交 `56a29c0` 的旧工具包升级，页面格式从 1 升到 2，核对了 147 个游戏文件。复跑时在导出命令追加 `--previous-kit $previousKit`，指向从该版本生成的工具包。H02 世界投影从 (474,294) 移至 (371.6,294)，退出后世界绑定从 2 降至 0。[升级与导出详情](supplement.json) · [H03 材质专项](H03-render.json)
