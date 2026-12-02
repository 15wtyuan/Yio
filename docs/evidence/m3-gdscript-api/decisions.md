# GDScript callback lifetime question for #38

## Reproduction

Add a keyframe rule to a page, retrieve the node, start the animation, and remove that node before the next frame:

```gdscript
var completed := 0
var animation := (stage.page_root().find("meter") as UI.Element).play("pulse", 0.4)
animation.on_end(func(): completed += 1)
(stage.page_root().find("meter") as UI.Element).dispose()
await get_tree().process_frame
print(completed)
```

The SDK invalidates `AnimationHandle` when its node is disposed; `OnEnd` is documented for normal completion. The Standard Godot implementation now follows that rule: disposal releases the handle and its connected callables, and does not emit `ended` for cancellation. The remaining API contract question is whether callers need a distinct cancellation signal/reason so they can distinguish a canceled animation from a callback that was never registered. The minimal repro above should produce `0`; a proposed extension is `cancelled(reason)` rather than treating cancellation as normal completion.

This is recorded for #38 maintainers to confirm before adding a cancellation event to the shared SDK.
