# 标准 Godot 加载检查

被测提交 `bca6b8c01fe9`（工作区干净），检查脚本所在提交 `35b41b298e11`。
Godot `4.7.2.stable.official.ed1daf0bf`，命令行 0.2.0，宿主 0.2.0，页面包格式 1，安装时没有启用 Godot .NET 宿主。

```sh
python tools/load-check.py --source <检出目录> --capture --baseline <上一份 report.json>
```

## 结论

| 通过条件 | 结果 |
| --- | --- |
| 必测命令全部成功 | 通过 |
| 默认首屏可加载 | 通过 |
| 合法圆角可绘制（加载成功且色块四角露出页面底色） | 未通过 |
| 圆角在浏览器预览里生效 | 通过 |
| 70 个标本可加载 | 0/70 |
| 没有基础设施失败 | 通过 |

截图方式：有窗口的 Godot 跑在一块独立的桌面上，不会出现在当前屏幕，也拿不到焦点。

## 三段实测

| 实测项 | 结果 |
| --- | --- |
| 默认首屏 check / build | 退出码 0，无诊断 / 退出码 0，无诊断 |
| 默认首屏在游戏里加载 | 成功（按使用说明直接启动首屏场景）、成功（新建舞台后调用 load_page） |
| 圆角页 check | 退出码 0，无诊断 |
| 圆角页浏览器预览 | 计算样式圆角 8px，截图采样与圆角一致 |
| 圆角页 build（整包 / 单页） | 退出码 0，无诊断，格式 2 / 退出码 0，无诊断，格式 2 |
| 圆角页在游戏里加载 | 失败（按使用说明直接启动首屏场景）、失败（新建舞台后调用 load_page）、失败（单页构建后调用 load_page）；原因：missing field `elements`；missing field `elements` |
| 标本 check / build | 退出码 0，warning 63 条 / 退出码 0，warning 63 条 |
| 标本在游戏里加载 | 0/70 |

## 圆角页的唯一改动

```diff
--- ui/main.html（默认）
+++ ui/main.html（加一行）
@@ -8,3 +8,4 @@
     #title { font-size: 32px; }
-    #swatch { width: 160px; height: 44px; background-color: #e5ad60; }
+    #swatch { width: 160px; height: 44px; background-color: #e5ad60;
+    border-radius: 8px; }
   </style>
```

## 散列

| 对象 | SHA-256 |
| --- | --- |
| Godot `Godot_v4.7.2-stable_win64_console.exe` | `c8f0a6bc45a19b33541501e57f6f7cd972ab18453743266339d495cbbe846643` |
| 开发包 `yio.exe` | `0abf20dfac3e13a240b1d1a65abd0c09c4133081987724d3ca922ebbdb5a91e6` |
| 开发包 `yio_godot.dll` | `a1385927294daf4e505ee6baabb3c8063c1fe1a8ecabac1b01b2f29e2192eba4` |
| 开发包 `yio_ffi_c.dll` | `4e47c6ef3d322ab7b813471310ce11f928f1c697bfa93f166ebf4e1d39b2c6c0` |
| 页面包（入口加当前生效的资源代，共 166 个文件） | `a524705145a6156c2dd8b1a60a78c84d82e45d03c9f9048223ba12e51fe723e9` |
| 标本馆二进制包 ui/museum.pkg.bin | `d74b4f16717702a33dadbe1e7ad8167a1d0050f9ee3ff16be4df7db935f1e80b` |

每页的入口散列和完整诊断见同目录的 report.json 与 diagnostics-*.json。

## 按类别

| 类别 | 可加载 |
| --- | --- |
| S 结构 | 0/5 |
| L 布局 | 0/9 |
| P 绘图 | 0/10 |
| T 文字 | 0/5 |
| I 控件 | 0/12 |
| A 动画 | 0/9 |
| C 组件 | 0/8 |
| H 宿主 | 0/4 |
| E 工程 | 0/8 |

## 按根因汇总

| 编号 | 根因 | 宿主给出的原因 | 页数 | 页面 |
| --- | --- | --- | --- | --- |
| A | 页面被编成新版二进制包，标准宿主只认旧版 JSON 页面包，把新版入口当旧版解析时缺 elements（`host_reads_only_legacy_json`） | missing field `elements` | 71 | main+radius S01 S02 S03 S04 S05 L01 L02 L03 L04 L05 L06 L07 L08 L09 P01 P02 P03 P04 P05 P06 P07 P08 P09 P10 T01 T02 T03 T04 T05 I01 I02 I03 I04 I05 I06 I07 I08 I09 I10 I11 I12 A01 A02 A03 A04 A05 A06 A07 A08 A09 C01 C02 C03 C04 C05 C06 C07 C08 H01 H02 H03 H04 E01 E02 E03 E04 E05 E06 E07 E08 |

## 逐页结果

| 组 | 页面 | 标题 | 状态 | 根因 | 原因 | 外观 |
| --- | --- | --- | --- | --- | --- | --- |
| 首屏 | main | 默认首屏 | 加载成功 | — | — | 已截图 |
| 圆角 | main+radius | 首屏加一行 border-radius: 8px | 宿主加载错误 | A | missing field `elements` | 未截图（页面未加载） |
| 标本 | main | 默认首屏（与标本同批构建） | 加载成功 | — | — | — |
| 标本 | S01 | 文档外壳与节点 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | S02 | 选择器、状态与层叠 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | S03 | 自定义属性与回退 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | S04 | 属性选择器 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | S05 | 运行时换肤 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | L01 | 尺寸与盒模型 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | L02 | Flex 排列 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | L03 | 定位与叠放 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | L04 | 分辨率、舞台与安全区 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | L05 | 逐轴裁剪、滚动与分页 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | L06 | 边距量尺 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | L07 | 双轴对齐对照 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | L08 | 四边定位 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | L09 | 纵向吸附 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | P01 | 色值与渐变 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | P02 | 前景位图、背景与平铺 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | P03 | 四边线型、圆角与阴影 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | P04 | 九宫格皮肤 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | P05 | 形状裁剪与命中 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | P06 | 色值与渐变半径 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | P07 | 图片的 HTML 尺寸 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | P08 | 边宽、圆角与软影 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | P09 | 九宫格切片简写 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | P10 | 局部坐标与动态图形 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | T01 | 字体、回退与度量 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | T02 | 硬换行、软折行与省略 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | T03 | 富文本与行内链接 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | T04 | 字形着色与文字特效 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | T05 | 标点与行首 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | I01 | 按钮、焦点、禁用与穿透 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | I02 | 单行与多行输入 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | I03 | 数值、滑块与进度 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | I04 | 选中、开关与下拉 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | I05 | 页签与树 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | I06 | 长按、捕获与拖放 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | I07 | 模态确认与非模态层 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | I08 | 桌面指针 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | I09 | 掩码与编辑事件 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | I10 | 进度动画折返 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | I11 | 多层树与批量收展 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | I12 | 跟手拖动与事件路由 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | A01 | 变换与原点 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | A02 | 过渡、补间与中断 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | A03 | 关键帧、缓动与播放控制 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | A04 | 整组滤镜与透明度 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | A05 | 旋转轴心 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | A06 | 过渡通道与接管 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | A07 | 错峰入场与展开 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | A08 | 缓动色谱 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | A09 | 填充与播放句柄 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | C01 | 组件、作用域与槽 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | C02 | 查询、运行时修改与销毁 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | C03 | 动态与虚拟列表 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | C04 | 组件连接与释放 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | C05 | 销毁组件列表 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | C06 | 帧与调度 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | C07 | 顺序与身份 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | C08 | 静态列表 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | H01 | 舞台、宿主加载与重开 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | H02 | 世界 UI 与原生场景 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | H03 | 使用者自定义 shader | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | H04 | 透视与遮挡 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | E01 | 围栏诊断与构建原子性 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | E02 | 资源编译、缓存与逐出 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | E03 | 工作区、预览与桌面工具 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | E04 | Android 导出与设备验收 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | E05 | 性能与长期稳定性 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | E06 | 诊断码实录 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | E07 | 图集页冷却 | 宿主加载错误 | A | missing field `elements` | — |
| 标本 | E08 | 显示与跟随对照 | 宿主加载错误 | A | missing field `elements` | — |
