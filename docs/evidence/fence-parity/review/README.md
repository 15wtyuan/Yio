# PR #59 评审复验

第三轮复审确认了发布失败后重载、设计坐标命中、混合构建导出三项。新增的改名页面在旧版 PCK 中仍能加载；修复后新页加载成功，旧入口和专用图集均已退役。[修复前后 PCK 对照和复跑命令](retired-export/README.md)

前两轮评审共九条，涉及两个 P1 和七个 P2。使用提交 `fcfbadc` 的 Windows 开发包、标准 Godot 4.7.2、Godot .NET 4.7.2 和 Chromium。真实 Godot 帧均来自私有桌面，普通加载使用无头模式。[首次评审](https://github.com/15wtyuan/Yio/pull/59#pullrequestreview-6128560133) · [补充评审](https://github.com/15wtyuan/Yio/pull/59#pullrequestreview-6133524188)

| 评审项 | 修复与实测判据 |
| --- | --- |
| 整包发布失败时保留单页 | 整包 160 px，改页、单页构建后为 91 px。让后写的页面入口无法写入，整包退出 2，游戏重开仍为 91 px。Windows 另将 `active.json` 保持为可读、不可替换，实际走到最后一次替换失败，重开仍为 91 px。过渡描述符在活动指针切换前解析到旧页，发布失败时恢复此前字节。 |
| 单页设计尺寸与命中 | 单页与整包共用清单生成逻辑。标准舞台分别读到 320×200、`fit-width`。另取 #57 的 `ca3a270` 候选宿主，在 640×400 视口中两次都把 (100,50) 映到 (200,100)，像素为按钮色 `#e5ad60`，按下并释放命中 `buy`。候选宿主只从活动指针读清单，所以只在独立测试副本中把该指针指向 #37 描述符选中的单页快照。[正反变换、像素、命中和二进制摘要](mapping.json) |
| 整包后单页再导出 | 导出器按页面描述符收集所需快照。标准 Godot 导出 PCK 后，从没有本地页面和资源目录的独立游戏挂载、加载成功，色块宽 91 px。 |
| .NET 页面根尺寸 | FFI 添加页面实例化入口；C# 舞台根据运行时清单的 `page_layout` 使用页面布局，嵌套实例化继续使用组件接口。原样首屏模板在 Chromium、无头和真实渲染的 `yio verify --browser-report` 下，根均为 (0,0,320,180)，标题高 32 px，色块为 (40,90,160,44)。另一张移除根尺寸的诊断页，两种模式都点击了 `buy` 并读回业务值 1。[对照数据](managed.json) |
| 组件模拟脚本 | 注册组件时记录属性位置，展开页面后按使用者的目录查找脚本。五入口对两层嵌套组件发出同源警告。只有 `cards` 有模拟脚本时，`waiting` 仍告警；添加包共享脚本后两页都通过。Chromium 在文件及工作台均观测到三个普通脚本依次执行。[消费者测试](../../../../tests/consumer/preview_server.py) |
| CSS 修复提示 | 四边各自的 width、style、color 长写均提示同一边的简写。通过属性表和简写表识别大写属性，`PADDING`、`MARGIN`、`BACKGROUND`、`BORDER`、`OVERFLOW` 均提示改用小写。 |
| 源页边界和诊断 | 单页、整包与组件源码统一使用规范化后的工作区路径检查。临时输入越界时拒读。页面无法解码且工作区还缺字体时，单页 check、preview、build 都退出 2，保留源文件名和 `FontFileMissing`。[消费者测试](../../../../tests/consumer/workspace.ps1) |
| 单页快照回收与回滚诊断 | 成功发布后回收无页面或舞台引用的新版单页快照。实测保留活动整包和另一张单页，运行中的真实舞台继续持有旧资源；关闭页面后再次构建即可回收。写入与回滚同时失败时保留两条原因。成功整包的入口移除过渡描述符。旧版无租约标记的目录继续保留，以兼容已运行的旧宿主。 |
| 描述符来源 | 去掉兼容字段 `binary` 的固定快照仍可加载。用无效的快照名称加载单页时，舞台给出 `invalid generation in res://yio/main.json`。 |

全量矩阵的 `godot.publish_checks` 保存发布、挂载、回收及描述符读数。基线 10 个偏差与原来待裁决的 26 个写法仍在原索引分别列出。#39 的阴影、滤镜使用同一组最小页交接。[全量报告](../report.json) · [矩阵汇总](../summary.md) · [最小页、产品取舍及 #39 交叉实测](../README.md)

## 复跑

在仓库根目录先按上级索引构建 Windows 工具包，并准备标准 Godot、Godot .NET、Playwright Chromium、Pillow、pywin32。下列 `$kit` 包含 CLI 和两个原生库，`$peerCli` 指向 #57 候选开发包的 CLI。

```powershell
$cli = Join-Path $kit 'yio.exe'
$env:GODOT_BIN = ./tools/install-godot.ps1
$mono = ./tools/install-godot.ps1 -DotNet
python tools/catalog/entry_points.py $cli target/review --browser --godot $env:GODOT_BIN --capture
python tools/catalog/accepted.py $cli target/review-m2
python tools/catalog/diagnostics.py $cli target/review-m2
python tools/catalog/diagnostic_codes.py $cli target/review-m2
./tools/test-consumer.ps1 -PackageDirectory $kit
./tools/test-managed.ps1 -Scenario diagnostics -PackageDirectory $kit -Godot $mono -CaptureDirectory target/review-dotnet
./tools/test-managed.ps1 -Scenario components -PackageDirectory $kit -Godot $mono -WorkDirectory target/review-cards
python tests/consumer/preview_server.py $cli target/review-cards
python docs/evidence/fence-parity/review/mapping.py $cli $peerCli $env:GODOT_BIN target/review-mapping
```
