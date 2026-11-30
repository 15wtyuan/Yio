# 标准 Godot 加载检查

运行 `python tools/load-check.py --capture`。检查从被测检出构建开发包，在仓库外的普通 Godot 4.7.2 游戏里用默认 `yio init` 安装插件，依次让真实的 Godot 进程加载默认首屏、只加一行 `border-radius: 8px` 的首屏，以及标本索引里的 70 个标本。下表是同一份检查脚本的两次运行。

| 被测提交 | 分支 | 默认首屏 | 首屏加一行圆角 | 70 个标本 |
| --- | --- | --- | --- | --- |
| `bca6b8c` | `main` | 加载成功 | check、浏览器预览、整包和单页 build 都通过；游戏加载失败，宿主报 ``missing field `elements` `` | 0/70，同一原因 |
| `1bc1e56` | `codex/33-native-p04` | 加载成功 | 加载成功，色块四角的像素是页面底色 | 70/70 加载成功 |

[基线汇总](baseline-bca6b8c.md) · [基线逐页数据](baseline-bca6b8c.json) · [开发分支汇总](dev-1bc1e56.md)（末尾是相对基线的变化） · [开发分支逐页数据](dev-1bc1e56.json)

两次都用 Godot `4.7.2.stable.official.ed1daf0bf`（标准版）、Rust 1.97.1 和 debug 构建的开发包。标本馆二进制包 `ui/museum.pkg.bin` 在两次里散列相同（`d74b4f16717702a33dadbe1e7ad8167a1d0050f9ee3ff16be4df7db935f1e80b`，与 [M2 验收](../m2-museum/version8.json) 的 `museumPackageSha256` 一致），所以两次的差别来自宿主，不来自页面的编译结果。页面产物的散列是稳定的，同一提交重复构建结果相同。开发包二进制的散列只标识那一次构建：调试版每次重新链接都会不同，同一提交从头重建也是如此。两者都列在各自的汇总里。

## 基线上的失败原因

71 个失败页是同一个原因。`yio check` 和 `yio build` 对这些页面都返回成功且没有诊断，但旧编译器读不了的页面会被编成新版二进制包（入口 `format` 为 2，整包构建再套一层 `format` 3）。`bca6b8c` 的标准宿主只会把入口当旧版 JSON 解析，于是缺 `elements`。默认首屏全在旧编译器的能力内，所以能加载。

## 外观样本

| 默认首屏，Godot | 默认首屏，浏览器 |
| --- | --- |
| ![Godot 里的默认首屏](first-screen-godot.png) | ![浏览器里的默认首屏](first-screen-browser.png) |

圆角页在基线上游戏没有加载出画面，只有[浏览器样本](rounded-browser.png)；`1bc1e56` 上有 [Godot 样本](rounded-godot-1bc1e56.png)。70 个标本在 `1bc1e56` 上的首帧截图缩略图合在一张[总览图](specimens-1bc1e56.webp)里。

## 怎么读这些结果

检查的退出码按固定顺序判定：每条必测命令（check、preview、build，含圆角页的单页构建）退出码为 0；然后首屏和全部标本可加载；最后圆角在游戏和浏览器预览里都画成了圆角。构建失败的一步记为构建失败，即使上一次构建留下的入口仍能加载。`python tools/test_load_check.py` 把这里的两份报告重放过一遍判定。

加载成功只表示 `load_page` 返回 true，且没有发出 `load_failed`。标本页只保留截图，没有逐项像素断言，也没有做交互。首屏和圆角页采样三个点：色块中心和上边中点应为色块颜色；圆角页的左上角应为页面底色，默认首屏的左上角应为色块颜色。

截图是加载后的第一帧。H02 和 H04 的根节点是透明底，设计上要透出宿主绘制的 3D 场景；标准宿主没有这部分，露出的是 Godot 的默认清屏色。

页面根节点的高度在两条路径上不同。旧版宿主和旧版预览样式让根节点铺满视口；新版运行时和另一套预览样式只给内容的高度。圆角页走的是新版路径，所以它的 Godot 样本和浏览器样本下半部分都不是页面底色。

## 复跑

在仓库根目录执行。第一条为基线提交建一个独立工作树，后两条分别检查基线和当前检出，第三条末尾会列出相对基线的变化。

```sh
git worktree add --detach ../Yio-bca6b8c bca6b8c
python tools/load-check.py --source ../Yio-bca6b8c --out target/load-check/baseline --capture
python tools/load-check.py --out target/load-check/dev --capture --baseline target/load-check/baseline/report.json
```
