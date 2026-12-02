#!/usr/bin/env python3
"""Generate, verify, or query the M2 SDK map for standard Godot."""

import argparse
import csv
import io
import re
import shlex
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
COVERAGE = ROOT / "tools/catalog/coverage.tsv"
OUT = ROOT / "docs/evidence/m3-gdscript-api/mapping.tsv"
HEADER = ("specimen", "family", "sdk", "gdscript", "status", "calling_forms")
COUNTS = {"api-type": 40, "api-member": 245, "event": 30}

TYPE_PATHS = {
    "AnimationHandle": "UI.AnimationHandle",
    "Button": "UI.ActionButton",
    "Container": "UI.YioContainer",
    "GodotCanvasShader": "Stage.CanvasShader",
    "Image": "UI.YioImage",
    "Node": "UI.Element",
    "ProgressBar": "UI.YioProgressBar",
    "Slider": "UI.YioSlider",
    "TextElement": "UI.Text",
    "TextNode": "UI.Text",
    "Tree": "UI.YioTree",
    "TreeItem": "UI.YioTreeItem",
    "UIContext": "Stage",
}
EVENT_TARGETS = {
    "Submitted": "UI.TextField.submitted",
    "ChangeCommitted": "UI.YioSlider.change_committed",
    "ValueChanged": "UI.TextField.value_changed / UI.NumberField.value_changed / UI.YioSlider.value_changed",
    "CheckedChanged": "UI.Toggle.checked_changed / UI.RadioButton.checked_changed",
    "ExpandChanged": "UI.YioTreeItem.expanded_changed",
    "SelectionChanged": "UI.Dropdown.selection_changed / UI.TabList.selection_changed / UI.YioTree.selection_changed",
}
SIGNAL_TYPES = {
    "ExpandChangedEvent": ("UI.YioTreeItem.expanded_changed", "expanded_changed(expanded: bool), item from signal receiver"),
    "TreeSelectionChangedEvent": ("UI.YioTree.selection_changed", "selection_changed(item: UI.YioTreeItem), tree from signal receiver"),
}
MEMBER_PATHS = {
    "ClassList.Set": "UI.ClassList.set_enabled",
    "Container.GetChildAt": "UI.YioContainer.child_at",
    "Container.ScrollPos": "UI.YioContainer.scroll_position",
    "GodotCanvasShader.Dispose": "Stage.CanvasShader.release",
    "Image.Src": "UI.YioImage.set_src",
    "Node.Get": "UI.Element.require_node",
    "TabList.Activation": "UI.TabList.manual_activation",
    "TweenBuilder.From": "UI.TweenBuilder.from_values",
    "TweenBuilder.To": "UI.TweenBuilder.to_values",
}
for control in ("NumberField", "Slider", "ProgressBar"):
    owner = TYPE_PATHS.get(control, "UI." + control)
    MEMBER_PATHS[f"{control}.Min"] = f"{owner}.min_value"
    MEMBER_PATHS[f"{control}.Max"] = f"{owner}.max_value"
SIGNAL_MEMBERS = {
    "ExpandChangedEvent.Expanded": ("UI.YioTreeItem.expanded_changed", "first argument (bool)"),
    "ExpandChangedEvent.Item": ("UI.YioTreeItem.expanded_changed", "item from signal receiver"),
    "TreeSelectionChangedEvent.SelectedItem": ("UI.YioTree.selection_changed", "first argument (UI.YioTreeItem)"),
    "TreeSelectionChangedEvent.Tree": ("UI.YioTree.selection_changed", "tree from signal receiver"),
}
FORMS = {
    "Slot": "Maps a serialized Slot. HTML compilation expands <slot> into its projected or fallback children.",
    "Node.Get": "require_node(id[, wrapper: Script]); logs an error and returns null on failure.",
    "Node.TryGet": "try_get(id[, wrapper: Script]); returns null for absence or a different type.",
    "Node.Query": "query(wrapper: Script) / query(selector: String); tag, .class or tag.class. Tag names match M2 node kinds (div: Container, input: TextField, progress: ProgressBar).",
    "Node.On": "on(event_name, callback[, use_capture, once]) -> EventSubscription; callback receives UI.RoutedEvent.",
    "Node.Play": "play(name) / play(name, duration_seconds); default 1 second.",
    "Node.Tween": "tween(channel: UI.TweenChannel); CSS filter is outside the numeric and shadow builder.",
    "TweenBuilder.From": "from_values(number / Array / PackedFloat32Array / Vector2 / Color); omitted components are 0.",
    "TweenBuilder.To": "to_values(number / Array / PackedFloat32Array / Vector2 / Color); omitted components are 0.",
    "TweenBuilder.FromShadow": "from_shadow(Array[UI.TweenShadow]); 1 to 12 layers.",
    "TweenBuilder.ToShadow": "to_shadow(Array[UI.TweenShadow]); 1 to 12 layers.",
    "NodeGeometry.LocalToGlobal": "local_to_global(Vector2) / local_to_global(Rect2); Rect2 returns an AABB.",
    "NodeGeometry.GlobalToLocal": "global_to_local(Vector2) / global_to_local(Rect2); Rect2 returns an AABB.",
    "Container.ScrollTo": "scroll_to(position) / scroll_to(position, UI.ScrollBehavior.INSTANT or SMOOTH); default smooth.",
    "Container.ScrollToPage": "scroll_to_page(index[, behavior]); accepts UI.ScrollBehavior or legacy animated bool; default smooth.",
    "ListView.BindItem": "bind_item.connect(callback); callback receives (row, index).",
    "ListView.RefreshItems": "refresh_items() / refresh_items(start, count).",
    "ListView.ScrollToItem": "scroll_to_item(index[, behavior]); accepts UI.ScrollBehavior or legacy animated bool.",
    "Tree.SelectedItem": "Assign an item owned by this tree or null to clear. Programmatic writes emit no selection signal.",
    "TabList.Activation": "manual_activation is true for Manual, false for Automatic.",
    "NodeStyle.SetVar": "set_var(name, UI.Length.px(value) or UI.Length.pct(value)) / set_var(name, Color) / set_var(name, number) / set_var(name, String).",
    "StyleSheet.Add": "add(css) -> disposable registration; returns null and sets last_error on invalid CSS.",
    "StyleSheet.Clear": "clear() removes injected rules and preserves the rules shipped in the package.",
    "UIContext.Create": "create(UI.YioContainer / UI.AbsolutePanel / UI.Text / UI.YioImage); detached draft.",
    "UIContext.LoadPackage": "load_package(name, PackedByteArray) for the current binary page registry and its asset library.",
    "UIContext.RegisterComponent": "register_component(tag, GDScript subclass of UI.CustomElement); no-argument constructor.",
    "UIContext.MeasureText": "measure_text(text, font_family, size_pixels[, max_width]) -> UI.TextMetrics.",
}


def snake(value):
    value = re.sub(r"(.)([A-Z][a-z]+)", r"\1_\2", value)
    return re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", value).lower()


def type_path(name):
    return TYPE_PATHS.get(name, f"UI.{name}")


def binding(family, item):
    if family == "api-type":
        if item in SIGNAL_TYPES:
            target, forms = SIGNAL_TYPES[item]
            return target, "signal-adapted", forms
        return type_path(item), "typed", FORMS.get(item, "")
    if family == "event":
        return EVENT_TARGETS.get(item, f"UI.Element.{snake(item)}"), "wired", ""
    if item == "ListView.Children":
        return "", "sdk-rejected", "The SDK disallows enumeration. Use bind_item(row, index)."
    if item in SIGNAL_MEMBERS:
        target, forms = SIGNAL_MEMBERS[item]
        return target, "signal-adapted", forms
    owner, member = item.split(".", 1)
    return MEMBER_PATHS.get(item, f"{type_path(owner)}.{snake(member)}"), "wired", FORMS.get(item, "")


def entries():
    with COVERAGE.open(encoding="utf-8", newline="") as stream:
        rows = [
            (row["id"], row["family"], item, *binding(row["family"], item))
            for row in csv.DictReader(stream, delimiter="\t")
            if row["state"] == "keep" and row["family"] in COUNTS
            for item in shlex.split(row["members"])
        ]
    counts = Counter(row[1] for row in rows)
    if counts != COUNTS or len({(row[1], row[2]) for row in rows}) != len(rows):
        raise SystemExit(f"M2 coverage changed or contains duplicate entries: {dict(counts)}")
    return rows


def tsv(rows):
    out = io.StringIO()
    writer = csv.writer(out, delimiter="\t", lineterminator="\n")
    writer.writerow(HEADER)
    writer.writerows((*row[:-1], row[-1] or "-") for row in rows)
    return out.getvalue()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--query", help="exact SDK type, member or event name")
    mode.add_argument("--write", action="store_true", help=f"regenerate {OUT.relative_to(ROOT)}")
    mode.add_argument("--check", action="store_true", help="check the committed map against the registry and calling forms")
    args = parser.parse_args()
    rows = entries()
    if args.query:
        matched = [row for row in rows if row[2] == args.query]
        if not matched:
            raise SystemExit(f"No mapped M2 API entry: {args.query}")
        print(tsv(matched), end="")
    elif args.write:
        OUT.write_text(tsv(rows), encoding="utf-8", newline="\n")
    elif args.check:
        if OUT.read_text(encoding="utf-8") != tsv(rows):
            raise SystemExit("GDScript map differs from the M2 registry. Run python tools/catalog/godot_api.py --write.")
        print(f"Matched {COUNTS}. Status: {dict(Counter(row[4] for row in rows))}")
    else:
        print(tsv(rows), end="")


if __name__ == "__main__":
    main()
