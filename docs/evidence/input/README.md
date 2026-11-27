# 输入与翻页

运行 `tools/test-managed.ps1 -Scenario input -CaptureDirectory docs/evidence/input`。样例向真实游戏窗口注入 Godot 触控、鼠标和键盘事件。抓住按钮后拖到按钮外，释放通知只到达一次；长按取消点击。鼠标悬停时检查系统手形光标，Tab 将焦点移入文本框。

输入法预编辑走与 `NotificationOsImeUpdate` 共用的宿主入口。测试确认预编辑文字已进入排版、业务值仍为原文。Windows 提交通过测试窗口自己的 `WM_CHAR` 消息进入 Godot。单行选区替换得到 `A中`， UTF-8 光标在偏移 4。多行得到“甲、换行、乙”，光标在偏移 7。该机器的自动化未能驱动系统候选窗生成预编辑，具体输入来源保存在 `input.json`。

滑动到第 1 页，再通过游戏 API 翻至第 2 页，落点分别为 140、280 设计像素。两个路径都检查页码事件、页码 getter 与圆点文本。另测反向过拖回弹至零、水平滚轮，以及退订后停止接收位置变化。
