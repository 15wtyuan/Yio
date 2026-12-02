# 改名页面和专用图集的 PCK 复验

用相同脚本分别运行 PR #59 的上版 `36f3279` 和修复版 `eaba73c`。先整包构建，再把 `promo` 色块改为 91 px 并单页构建。随后把页面改名为 `renamed`，移除图片引用和 `promo-only` 图集登记，重新整包发布。两版活动清单都只列出 `main`、`other`、`renamed`，图集均为空。每次导出都在只有插件和测试场景的独立标准 Godot 4.7.2 工程挂载 PCK，再调用真实舞台的 `load_page`。[复审原文](https://github.com/15wtyuan/Yio/pull/59#discussion_r4766456066)

| 观测 | 修复前 | 修复后 |
| --- | --- | --- |
| 首次整包后更新单页并导出 | `promo` 加载成功，宽 91 px，专用图集可读 | 同左 |
| 改名后整包、导出，加载新页 | `renamed` 加载成功，宽 73 px | 同左 |
| 同一 PCK 加载 `res://yio/promo.json` | 加载成功，宽 91 px | 加载失败，原因是 `File not found` |
| 源游戏输出和 PCK 中的旧入口及 `promo.pkg.bin` | 两个文件都存在 | 两个文件均已移除 |
| 在 PCK 中查找旧整包和旧单页的专用图集 PNG | 可以读到单页快照中的 PNG | 两个快照路径均无该 PNG |
| 整包后新增 `later`，仅单页构建并导出 | 新页加载成功，宽 115 px | 新页加载成功，宽 115 px |

最后一次导出前，脚本在输出目录放回旧整包的入口和旧单页兼容二进制，模拟清理延迟。修复版仍只导出有效入口。另用 Windows 文件共享锁在最终切换 `active.json` 时触发真实写入失败，原有 91 px 页面可重载，待撤页的描述符逐字节恢复，固定快照仍可读。[修复前数据](before.json) · [修复后数据](after.json) · [发布失败回归](../../../../../tools/test-consumer.ps1)

独立复跑命令如下。Windows 使用仓库的私有桌面启动器，所有 Godot 调用都带 `--headless`。Linux 和 Windows 的插件开发包 CI 也运行此用例。

```powershell
$godot = ./tools/install-godot.ps1
python tests/consumer/page_export.py <开发包中的CLI> $godot target/retired-export
```
