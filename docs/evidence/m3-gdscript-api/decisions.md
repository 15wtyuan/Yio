# 标准 Godot 的生命周期与待裁决语义

## 动画被替换或取消

正常播放结束触发 `ended` 和 `on_end`。同名或覆盖相同通道的新播放会使旧句柄释放，显式停止、销毁节点和关闭页面也会清理旧回调。评审要求的同名连续替换已纳入补给站回放。

下面的最小复现使用补给站验收页的动画。预期记录为 `["released"]`。

```gdscript
var status := panel.find("supply-status")
var events: Array[String] = []
var animation := status.play("pulse", 0.4)
animation.on_end(func(): events.append("ended"))
animation.released.connect(func(): events.append("released"))
status.dispose()
await get_tree().process_frame
print(events)
```

若游戏需要区分主动停止、动画被替换和节点销毁，需裁决是否新增共享的 `cancelled(reason)` 事件，以及自然完成与取消各自的载荷。当前可用 `released` 观察统一的资源释放。

## HTML 槽位的运行时可见性

`UI.Slot` 对应二进制节点类型 `NodeKind::Slot`。当前 HTML 编译器在组装组件时把 `<slot>` 展开为投影内容或回退子节点。挂载含 `<slot id="supply-slot"><span>Supply card</span></slot>` 的 `supply-card` 后，`card.find("supply-slot")` 读到 null，`card.child_at(0).child_at(0)` 是 `UI.Text`，读到 `Supply card`。回放检查实际挂载的组件根和回退内容。

若应用需要在页面运行时按槽名取得节点，需裁决提供单独的槽位元数据视图，还是让编译器在二进制包里保留槽位节点。后一选择会改变父子枚举与级联范围。
