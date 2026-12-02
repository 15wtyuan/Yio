#!/usr/bin/env python3
"""Query the M2 SDK-to-GDScript member map for standard Godot."""

import argparse
import csv
import re
import shlex
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
COVERAGE = ROOT / "tools/catalog/coverage.tsv"
OUT = ROOT / "docs/evidence/m3-gdscript-api/mapping.tsv"

TYPE_MAP = {
    "Button": "ActionButton", "TextNode": "Text", "TextElement": "Text",
    "Node": "Element", "UIContext": "Stage", "Container": "YioContainer",
    "Image": "YioImage", "Slider": "YioSlider", "ProgressBar": "YioProgressBar",
    "Tree": "YioTree", "TreeItem": "YioTreeItem",
}
TYPE_PATH = {"GodotCanvasShader": "Stage.CanvasShader"}
EVENT_MAP = {
    "Click": "clicked", "FocusIn": "focus_in", "FocusOut": "focus_out",
    "KeyDown": "key_down", "KeyUp": "key_up", "RollOver": "roll_over",
    "RollOut": "roll_out", "ScrollChanged": "scroll_changed",
    "PageChanged": "page_changed", "Submitted": "submitted",
    "ChangeCommitted": "change_committed", "ValueChanged": "value_changed",
    "CheckedChanged": "checked_changed", "ExpandChanged": "expanded_changed",
    "SelectionChanged": "selection_changed", "Down": "down", "Up": "up",
    "Move": "move", "DragStart": "drag_start", "DragMove": "drag_move",
    "DragEnd": "drag_end", "LongPress": "long_press",
    "TransitionEnd": "transition_end", "TransitionSnap": "transition_snap",
    "TweenComplete": "tween_complete", "AnimationStart": "animation_start",
    "AnimationIteration": "animation_iteration", "AnimationEnd": "animation_end",
    "AnimationKey": "animation_key", "AnimationHook": "animation_hook",
}
KNOWN_MEMBERS = {
    "Element.find", "Element.id", "Element.parent", "Element.is_disposed",
    "Element.focus", "Element.is_live", "Element.mount", "Element.unmount",
    "Element.dispose", "Element.remove_from_parent", "Element.rect", "Element.scroll_position",
    "Element.page_index", "Element.scroll_to_page", "Element.has_class",
    "Element.set_class", "Element.disabled", "Element.focusable",
    "Element.touchable", "Element.draggable", "Container.child_count",
    "Element.play", "Container.children", "Container.child_at", "Container.add_child",
    "Container.insert_child", "Container.remove_child", "Container.get_child_index",
    "Container.set_child_index", "Container.swap_children", "Container.swap_children_at",
    "Text.text", "ActionButton.clicked", "Link.clicked",
    "NumberField.value", "NumberField.value_changed", "TextField.value",
    "TextField.selection", "TextField.submitted", "ListItem.index", "ListItem.clicked", "ListView.bind_item",
    "ListView.item_count", "ListView.set_item_count", "ListView.notify_inserted",
    "ListView.notify_removed", "ListView.notify_moved", "ListView.refresh_item",
    "ListView.refresh_items", "ListView.scroll_to_item", "AnimationHandle.name",
    "AnimationHandle.time", "AnimationHandle.is_playing", "AnimationHandle.pause",
    "AnimationHandle.resume", "AnimationHandle.stop",
    "AnimationHandle.on_start", "AnimationHandle.on_end", "AnimationHandle.on_key",
    "AnimationHandle.on_hook", "Element.classes",
    "ClassList.add", "ClassList.remove", "ClassList.contains", "ClassList.replace",
    "ClassList.set", "ClassList.toggle", "Node.Classes", "Node.Id", "Node.Parent",
    "Node.RemoveFromParent", "Node.Dispose", "Node.IsDisposed", "Container.AddChild",
    "Container.InsertChild", "Container.RemoveChild", "Container.GetChildAt",
    "Container.GetChildIndex", "Container.SetChildIndex", "Container.SwapChildren",
    "Container.SwapChildrenAt", "Container.Children", "Container.ChildCount",
    "ListView.NotifyInserted", "ListView.NotifyRemoved", "ListView.NotifyMoved",
    "ListView.RefreshItem", "ListView.RefreshItems", "ListView.ScrollToItem",
    "ListView.BindItem", "ListView.ItemCount", "Slider.Value", "Slider.Min",
    "Slider.Max", "Slider.Step", "Slider.Disabled", "NumberField.Min",
    "NumberField.Max", "NumberField.Step", "NumberField.Disabled",
    "NumberField.ReadOnly", "NumberField.ValueChanged", "NumberField.Value",
    "TextField.Disabled", "TextField.ReadOnly", "TextField.Placeholder",
    "TextField.MaxLength", "TextField.Selection", "TextField.Value", "TextField.Submitted",
    "TextArea.Disabled", "TextArea.ReadOnly", "TextArea.Placeholder", "TextArea.MaxLength",
    "TextArea.Selection", "TextArea.Value", "Dropdown.Disabled", "Dropdown.IsOpen",
    "Dropdown.SelectedIndex", "Dropdown.SelectedValue", "Toggle.Disabled", "Toggle.IsChecked",
    "RadioButton.Disabled", "RadioButton.IsChecked", "RadioButton.Name", "ProgressBar.Min",
    "ProgressBar.Max", "ProgressBar.Value", "ProgressBar.IsIndeterminate", "OptionItem.Value",
    "OptionItem.Selected", "OptionItem.Index", "TabList.Activation", "TabList.SelectedIndex",
    "TabList.Disabled", "Tab.Selected", "Tab.Disabled", "Tree.SelectedItem", "Tree.ExpandAll",
    "Tree.CollapseAll", "TreeItem.Expanded", "TreeItem.Selected", "TreeItem.IsBranch",
    "TreeItem.Level", "TreeItem.Select", "TreeItem.ExpandedChanged",
    "Node.Focus", "Node.Focusable", "Node.Touchable", "Node.Draggable",
}

MEMBER_MAP = {
    "Node.Get": "UI.Element.find(id) as UI.Type",
    "Node.TryGet": "UI.Element.find(id) as UI.Type (null when missing or mismatched)",
    "Node.Query": "UI.Element.query(selector) / cast each result to UI.Type",
    "Node.IsDisposed": "UI.Element.is_disposed",
    "Node.Play": "UI.Element.play(name) / UI.Element.play(name, duration_seconds)",
    "Node.On": "signal.connect(callable) (capture/once options pending)",
    "Node.OnUpdate": "UI.Element.on_update(callback) -> UpdateSubscription",
    "Node.Context": "Stage._api (internal registry)",
    "NodeStyle.SetVar": "UI.NodeStyle.set_var(name, value) (four typed overloads pending)",
    "TweenBuilder.From": "UI.TweenBuilder.from_values(values) (pending)",
    "TweenBuilder.To": "UI.TweenBuilder.to_values(values) (pending)",
    "Container.ScrollTo": "UI.Element.scroll_to(position, behavior) (pending)",
    "Container.ScrollToPage": "UI.Element.scroll_to_page(index, animated)",
    "Container.PageChanged": "UI.Element.page_changed.connect(callable)",
    "Container.Scrolled": "UI.Element.scrolled / scroll_changed.connect(callable)",
    "Container.ScrollPos": "UI.Element.scroll_position",
    "Image.Src": "UI.YioImage.set_src(value)",
    "Link.Href": "UI.Link.href",
    "Node.Focus": "UI.Element.focus()",
    "Node.Blur": "UI.Element.focus() / clear focus (pending)",
    "Node.Classes": "UI.Element.classes",
    "NumberField.Min": "UI.NumberField.min_value",
    "NumberField.Max": "UI.NumberField.max_value",
    "Slider.Min": "UI.YioSlider.min_value",
    "Slider.Max": "UI.YioSlider.max_value",
    "ProgressBar.Min": "UI.YioProgressBar.min_value",
    "ProgressBar.Max": "UI.YioProgressBar.max_value",
    "TextField.ReadOnly": "UI.TextField.read_only",
    "TextArea.ReadOnly": "UI.TextArea.read_only",
    "RadioButton.IsChecked": "UI.RadioButton.is_checked",
    "Toggle.IsChecked": "UI.Toggle.is_checked",
    "Node.Dispose": "UI.Element.dispose()",
    "Node.RemoveFromParent": "UI.Element.remove_from_parent()",
    "Node.SetPointerCapture": "UI.Element.set_pointer_capture(contact)",
    "Node.CancelClick": "UI.Element.cancel_click(contact)",
    "ClassList.Set": "UI.ClassList.set_enabled(css_class, enabled)",
}
WIRED_SPECIAL = {
    "Node.Get", "Node.TryGet", "Node.IsDisposed", "Node.Play", "Node.Query",
    "Container.ScrollToPage", "Container.PageChanged", "Container.Scrolled",
    "Container.ScrollPos", "Image.Src", "Link.Href", "Node.Focus",
    "Node.SetPointerCapture", "Node.CancelClick", "Node.OnUpdate",
}
# These API names are inherited or exposed as signals/properties on their typed
# wrapper, so the SDK owner does not match the GDScript owner spelling above.
WIRED_SPECIAL.update({
    "Container.GetChildAt", "Container.PageIndex", "Container.AddChild",
    "Container.ChildCount", "Container.Children", "Container.GetChildIndex",
    "Container.InsertChild", "Container.RemoveChild", "Container.SetChildIndex",
    "Container.SwapChildren", "Container.SwapChildrenAt",
    "Button.Disabled",
    "TextField.Value", "TextField.ValueChanged", "TextField.Submitted",
    "TextField.Disabled", "TextField.ReadOnly", "TextField.Placeholder",
    "TextField.MaxLength", "TextField.Selection",
    "TextArea.Value", "TextArea.ValueChanged", "TextArea.Disabled",
    "TextArea.ReadOnly", "TextArea.Placeholder", "TextArea.MaxLength",
    "TextArea.Selection",
    "NumberField.Value", "NumberField.ValueChanged", "NumberField.Disabled",
    "NumberField.Min", "NumberField.Max", "NumberField.Step", "NumberField.ReadOnly",
    "Slider.Value", "Slider.ValueChanged", "Slider.ChangeCommitted", "Slider.Disabled",
    "Slider.Min", "Slider.Max", "Slider.Step",
    "ProgressBar.Value", "ProgressBar.Min", "ProgressBar.Max", "ProgressBar.IsIndeterminate",
    "Toggle.IsChecked", "Toggle.CheckedChanged", "Toggle.Disabled",
    "RadioButton.IsChecked", "RadioButton.CheckedChanged", "RadioButton.Disabled", "RadioButton.Name",
    "Dropdown.SelectedIndex", "Dropdown.SelectedValue", "Dropdown.SelectionChanged",
    "Dropdown.IsOpen", "Dropdown.Disabled",
    "OptionItem.Value", "OptionItem.Selected", "OptionItem.Index", "OptionItem.Disabled",
    "TabList.Activation", "TabList.SelectedIndex", "TabList.SelectionChanged", "TabList.Disabled",
    "Tab.Selected", "Tab.Disabled",
    "Tree.SelectedItem", "Tree.SelectionChanged", "Tree.ExpandAll", "Tree.CollapseAll",
    "TreeItem.Expanded", "TreeItem.ExpandedChanged", "TreeItem.IsBranch", "TreeItem.Level",
    "TreeItem.Select", "TreeItem.Selected",
    "ListView.ChildCount", "ListView.Children", "ListView.ItemCount", "ListView.BindItem",
    "ListView.NotifyInserted", "ListView.NotifyRemoved", "ListView.NotifyMoved",
    "ListView.RefreshItem", "ListView.RefreshItems", "ListView.ScrollToItem",
    "ListItem.Index", "ListItem.Clicked",
    "Node.Id", "Node.Parent", "Node.IsDisposed", "Node.Dispose", "Node.RemoveFromParent",
    "Node.Focus", "Node.Focusable", "Node.Touchable", "Node.Draggable",
    "Node.Play", "Node.OnUpdate",
    "AnimationHandle.Name", "AnimationHandle.Time", "AnimationHandle.IsPlaying",
    "AnimationHandle.Pause", "AnimationHandle.Resume", "AnimationHandle.Stop",
    "AnimationHandle.OnStart", "AnimationHandle.OnEnd", "AnimationHandle.OnKey", "AnimationHandle.OnHook",
    "Link.Href", "Link.Clicked", "Image.Src", "TextNode.Text", "TextElement.Text",
    "Node.Classes",
})


def snake(value: str) -> str:
    return re.sub(r"(?<!^)(?=[A-Z])", "_", value).lower()


def entries():
    with COVERAGE.open(encoding="utf-8", newline="") as stream:
        rows = list(csv.DictReader(stream, delimiter="\t"))
    result = []
    for row in rows:
        if row["state"] != "keep":
            continue
        family = row["family"]
        if family not in {"api-type", "api-member", "event"}:
            continue
        for item in shlex.split(row["members"]):
            if family == "api-type":
                target = TYPE_PATH.get(item, f"UI.{TYPE_MAP.get(item, item)}")
                result.append((row["id"], family, item, target, "typed" if item in TYPE_MAP or item in TYPE_PATH or item in {
                    "Element", "Text", "ActionButton", "ListItem", "ListView", "Image", "Link",
                    "Slider", "Toggle", "RadioButton", "ProgressBar", "Dropdown", "OptionItem",
                    "TabList", "Tab", "Tree", "TreeItem", "Container", "Slot", "CustomElement",
                    "ClassList", "AnimationHandle", "AbsolutePanel",
                } else "pending"))
            elif family == "api-member":
                owner, member = item.split(".", 1)
                target_owner = TYPE_MAP.get(owner, owner)
                target = MEMBER_MAP.get(item, f"UI.{target_owner}.{snake(member)}")
                status = "wired" if item in WIRED_SPECIAL or f"{target_owner}.{snake(member)}" in KNOWN_MEMBERS else "pending"
                result.append((row["id"], family, item, target, status))
            else:
                target = f"UI.Element.{EVENT_MAP.get(item, snake(item))}"
                result.append((row["id"], family, item, target, "wired"))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--query", help="exact SDK type, member (for example Node.Play), or event")
    parser.add_argument("--write", action="store_true", help=f"write the full map to {OUT.relative_to(ROOT)}")
    args = parser.parse_args()
    rows = entries()
    counts = {family: sum(row[1] == family for row in rows) for family in ("api-type", "api-member", "event")}
    expected = {"api-type": 40, "api-member": 245, "event": 30}
    if counts != expected:
        raise SystemExit(f"M2 coverage changed: expected {expected}, got {counts}")
    if args.query:
        rows = [row for row in rows if row[2] == args.query]
        if not rows:
            raise SystemExit(f"No mapped M2 API entry: {args.query}")
    if args.write:
        OUT.parent.mkdir(parents=True, exist_ok=True)
        with OUT.open("w", encoding="utf-8", newline="") as stream:
            writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
            writer.writerow(("specimen", "family", "sdk", "gdscript", "status"))
            writer.writerows(rows)
        print(f"wrote {OUT} ({counts})")
    else:
        print("specimen\tfamily\tsdk\tgdscript\tstatus")
        for row in rows:
            print("\t".join(row))
        if not args.query:
            print(f"# counts: {counts}")


if __name__ == "__main__":
    main()
