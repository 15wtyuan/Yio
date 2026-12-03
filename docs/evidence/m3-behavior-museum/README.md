# 标准 Godot 行为标本馆

L、I、C、H、E 共 41 项，均在独立标准 Godot 4.7.2 游戏和 Chromium 中从目录进入、操作并返回。#46 的 S、P、T、A 共 29 项。双端结果按原 ID 和 `museum.pkg.bin` 的 SHA-256 汇合，桌面游戏、Windows 导出成品与 Android 完整标本馆均读到 `d43b2e46eb40ab892994b054df5773e73c00ff75e659be28c1c8c14377aef045`。[41 项原始读数](report.json) · [70 项索引](catalog-70.json) · [#46 视觉标本](https://github.com/15wtyuan/Yio/pull/66)

桌面行为回放的源码为 `c87ab56`，完整 Android 游戏为 `9259b51`，视觉回放为 `7e35ad7`，均包含主线 `97b19fc`。实际运行的 CLI、引擎、浏览器与 APK 信息见各自报告。

| 归属 | 编号 | M2 逐步场景 | M2 原始步数 | 单独驱动的编号 |
| --- | --- | ---: | ---: | --- |
| #47 | L01–09、I01–12、C01–08、H01–04、E01–08 | 32 | 368 | I02、H01、H02、H04、E01、E03、E04、E05、E08 |
| #46 | S01–05、P01–10、T01–05、A01–09 | 28 | 188 | P04 |
| 合计 | 70 项 | 60 | 556 | 10 项 |

60 组原场景共 1249 个观测。索引逐 ID 列出原操作、预期、legacy 场景、原始步数、观测数和两端实测提交。#47 的 Godot 回放含专项输入，共 415 步。原始报告中 `actions[i]` 对应 `godot.interaction[i]` 的焦点、滚动、编辑器或列表读数。`godot.states[i][j]` 与 `browser[i][j]` 按该步原有 `checks` 排列。独立驱动还输出编辑器读数、资源计数、像素变化与帧时。每项都检查离开目录和返回时旧页面的释放。[目录](../../../tools/catalog/specimens.tsv) · [M2 场景](../../../tests/consumer/museum.py) · [M2 version 8](../m2-museum/version8.json) · [本次回放](../../../tests/consumer/behavior_museum.py)

## 布局、输入与组件

| 范围 | 游戏中的观测与浏览器对照 |
| --- | --- |
| L01–L09 | 回放盒模型、排列、叠放、适配、裁剪与吸附。L05/L09 的滚轮和手指划动读取实际滚动位置、页码和结算次数。复位按钮立即返回首页。L04 另以九组视口和适配方式对照设计坐标、窗口坐标和命中点。[舞台专项](stages.json) |
| I01–I12 | 按下、松开、移动、触摸取消、Tab 和 Enter 走 Godot 输入路由。读取按钮焦点、控件值、选中项、变化/提交次数、拖放顺序与光标形状。I02 中 `😀Z` 触及 UTF-16 长度上限后保留 `😀`，Yio 的 UTF-8 字节选区为 `[4,4]`。Chromium 用 DOM 编辑器与 CDP 组合输入。[桌面输入与平台差异](../m3-desktop-input/README.md) |
| C01–C08 | C03 从一万条带 ID 的记录插入、更新、删除，往返索引 8000 和 0，逐步读取行文本、选中状态与复用数。在索引 8000 时绑定了 13 个实例，首行是 08000。C04–C07 读取组件连接、销毁后的更新数、回调顺序和实例身份。浏览器在 DOM 模拟上执行同组操作。[两端观测](report.json) |
| H01–H04 | H01 的叠放舞台交替响应点击，暂停时 Godot Button 收到一次点击。卸载子包后可改旧实例，旧模板的实例化失败。三轮重挂各留下 0 个旧订阅和 0 个场景。H02 相机平移后投影横坐标由 474 变为 371.6，销毁目标后绑定由 2 降为 0。H04 同时测墙体遮挡、HUD 像素和临时标记的 3→0、绑定的 9→6。浏览器用 DOM 位置与参考图表示场景和材质。H03 宿主另用作者 shader 和独立纹理实测解绑。材质专项加了渲染夹具，有独立的包散列。[舞台与投影](stages.json) · [材质专项](H03-render.json) |

## 工程与平台读数

E01 和 E02 的专项另外建立最小工程，用各自生成的包散列检查合法输入、失败回滚与资源替换。标本馆主回放仍通过同一份页面包访问工程卡片。

| 编号 | 实际操作与结果 |
| --- | --- |
| E01、E06 | 用当前 CLI 对 199 条合法声明的行内、规则、状态三种写法执行 check/build。101 个反例逐次检查诊断并复核上一次成功构建的清单与包。E06 对照 50 个登记诊断码的命令输出。浏览器与馆内卡片负责切换、筛选和查看。[合法构建](E01-accepted.json) · [非法构建和回滚](E01.json) · [诊断码](E01-codes.json) |
| E02、E03 | 更换图像与字体后，运行画面的取样从 38734d 变为 66b6c9，四种资源错误保留上一次成功输出。Windows 图形打包器与 CLI 的 8 个产物一致。旧工具包 `56a29c0` 的页面格式 1 升至格式 2，153 份游戏文件逐一保持字节相同。[资源与热更新](E02.json) · [打包器](E03-packer.json) · [升级与 Windows 导出](report.json) |
| E04、I02 | Android 11 / API 30 x86_64 模拟器安装完整 APK，冷启动后滑动目录约 293 px 并返回顶部。切后台后原进程和标记保留，实际视口在 960×540、540×960 间切换。两份字体和原生库从 APK 核验。I02 点击 Fcitx 的 n、i，候选出现时正文为空。点击“你”后选区为 `[3,3]`，Go 后只提交一次。设备平台、渲染器、全过程 PID、截图摘要、APK 和库摘要在设备记录。浏览器 E04 只读取浏览器环境。[设备记录](android/result.json) · [竖屏](android/portrait-refresh.png) · [拼音候选](android/pinyin-ni.png) · [提交后](android/submitted.png) |
| E05 | 960×640 游戏运行 500 条世界血条、一万行虚拟列表和滤镜工作负载，每组按单调时钟预热至少一秒再采 120 帧，保留原始时长、P50/P95/P99 和节点、网格、材质计数。结束后回到 38 个节点、0 个世界绑定。浏览器独立记录 DOM 数量和 requestAnimationFrame 时长。[逐帧原始数据](report.json) |
| E07、E08 | E07 在输入后测到图集页 2/2/2/1/1/2，经过 0.9 秒后为 2/2/1/0/1/2。浏览器核对显隐与颜色。E08 的可见数/跟随数依次是 500/500、250/500、250/250、500/250、500/0、500/500。冻结条横向位移为 0，世界绑定恢复后两条抽样血条都移动约 16 px。Chromium 测自己的可见条数、运动与六组帧时。[宿主和浏览器读数](report.json) |

Windows 私有桌面检查了系统剪贴板、值更新、取消与提交。向系统发送 N、I 后未读到 Windows 拼音候选，原始记录将此项标为 `unverified`。Linux X11 的 Fcitx 候选浮窗已通过，内联模式有单独的丢字记录。#48 的 Android 按键、候选栏和内联三组回放使用其 I02 专用 APK。70 项索引保留该 APK 自己的提交和散列，以及完整标本馆的 APK 散列。[Linux 与 Windows 输入记录](../m3-desktop-input/README.md) · [Android 三组专项](../m3-android-input/README.md)

## 复跑

从仓库根目录运行。Windows 图形验收使用私有桌面，Chromium 无头运行。安装 Python 3.11+、Playwright、Pillow 和 pywin32。图形打包器的窗口截图使用 Pillow 11.2.1 以上版本。主回放可通过 `--only L05,H01` 限定编号。每步截图保存在输出目录下。CI 成功时上传 JSON 和日志，失败时上传含截图的完整输出。

单独复跑 `--only E07` 可在报告的 `short_grace` 中查看 60 fps 下、冷却时间为 1/120 秒时的图集页数。隐藏前和隐藏首帧均应为 2，下一帧为 1，重新显示后恢复为 2。

```powershell
$kit = ./tools/package-dev.ps1 -Profile release
$engine = ./tools/install-godot.ps1
$chrome = "$env:ProgramFiles/Google/Chrome/Application/chrome.exe"
$templates = ./tools/install-export-templates.ps1 -Standard -TemplateDirectory .tools/templates
python tests/consumer/behavior_museum.py $kit $engine target/m3-47 --browser $chrome --export-template "$templates/windows_debug_x86_64.exe"
python tests/consumer/native_stages.py $kit $engine target/stages --browser $chrome
python tests/consumer/native_render.py $kit $engine target/materials --browser $chrome --case shaders
```

E03 升级验收在主回放命令末尾追加 `--previous-kit $previousKit`，指向在 `56a29c0` 构建并解压的标准工具包。工程专项使用新建的临时游戏目录。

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
```

Android 回放使用已配置 SDK/NDK、`JAVA_HOME`、`ANDROID_HOME` 和选定的 adb 设备。默认流使用系统拉丁键盘注入数字并提交。复现本次拼音输入时，按 #48 配置 960×540 的 Fcitx 专用模拟器。如果先用过硬件键注入，可切至 LatinIME、停止 Fcitx、重新选中 Fcitx 恢复软键盘。驱动等实际键帽显示后才触摸。[设备配置](../m3-android-input/README.md)

```powershell
$templates = ./tools/install-export-templates.ps1 -Standard -Android -TemplateDirectory .tools/templates
$serial = 'emulator-5582'
python tests/consumer/behavior_museum_android.py $kit $engine $templates target/museum-android --serial $serial --abi x86_64 --pinyin
```

`--library` 可以指定同版源码构建的原生库。APK 打包后会再次检查 ELF 的 ABI、库字节、字体文件和页面包摘要。汇总时将下例的 `$visual` 指向 #46 的逐 ID JSON 目录。汇总器校验原目录与场景计数、每项提交和同包摘要，并在任一端未通过时返回非零。

```powershell
$proof = 'docs/evidence/m3-behavior-museum'
$visual = 'docs/evidence/m3-visual-museum'
python tools/catalog/m3_museum.py "$proof/report.json" $visual target/museum-70.json --stages "$proof/stages.json" --android "$proof/android/result.json"
```
