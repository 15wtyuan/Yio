# Standard Godot GDScript API map

`mapping.tsv` is generated from the checked-in M2 registry at `tools/catalog/coverage.tsv`. It has one row for every registered API type, member entry, and event: 40 types, 245 member entries, and 30 event names. `typed`/`wired` means the current standard Godot add-on has an entry point; `pending` marks an SDK member or wrapper that still needs implementation. The map keeps the gap visible while the API is filled in.

Regenerate and validate the registry counts:

```powershell
python tools/catalog/godot_api.py --write
```

Look up a type, member, or event by its SDK spelling:

```powershell
python tools/catalog/godot_api.py --query Node.Play
python tools/catalog/godot_api.py --query AnimationHook
```

The current typed Godot surface includes common node lookup and lifetime operations, forms (`TextField`, `TextArea`, `NumberField`, `Slider`, `Toggle`, `RadioButton`, `Dropdown`, and `ProgressBar`), tree and tab state, scroll/page notifications, virtual-list updates, programmatic keyframe playback, component mounting, and class-based runtime restyling. Node wrappers are cached per page and runtime handle. `close_page`, successful page replacement, component unmount, and Stage exit release wrappers and their signal connections. Virtual list rows keep their wrapper while parked; their `index` becomes `-1` and returns to a current item when rebound.

The M2 game-data regression exercises two camp instances, inventory edits, scroll and recycled order rows, an unmount during an input batch, reopening, and an item-binding callback that reopens the page. Run it with the standard Godot consumer command:

```powershell
$kit = ./tools/package-dev.ps1 -Profile debug
$godot = ./tools/install-godot.ps1
python tests/consumer/field_supplies.py $kit $godot
```

For pixel capture, add `--font-capture target/field-supplies` and install Pillow and pywin32. The test launcher uses `tests/consumer/godot_capture.py` to put rendered Godot processes on an isolated desktop.

## Remaining members

This branch wires the concrete GDScript entry points listed as `wired` in `mapping.tsv`. Members still marked `pending` include the richer `NodeStyle` and `NodeTransform` views, full selector semantics, style-sheet registrations, full `TweenBuilder` channels, component factory registration, package/template wrappers, and several control-specific setters. They remain visible in the map rather than being represented by unimplemented methods. Animation and callback lifetime questions are recorded in [decisions.md](decisions.md) for a follow-up ruling.
