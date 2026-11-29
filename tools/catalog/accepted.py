"""Exercise each registered CSS property, shorthand and keyword through the distributed CLI."""

import argparse
import hashlib
from html import escape
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

from check import ROOT, source_inventory


SAMPLES = {
    "12px": "width height min-width max-width min-height max-height padding-top padding-right padding-bottom padding-left margin-top margin-right margin-bottom margin-left flex-basis gap row-gap column-gap top right bottom left font-size letter-spacing border-radius",
    "2": "flex-grow flex-shrink order z-index",
    "#80b6a0": "color background-color border-color caret-color selection-color selection-background placeholder-color",
    "1px solid #80b6a0": "border border-top border-right border-bottom border-left",
    "4px 8px": "padding margin inset border-width",
    "2 / 1": "aspect-ratio", "1 1 80px": "flex", "hidden": "overflow-x overflow-y",
    "hidden auto": "overflow", "y mandatory": "scroll-snap-type",
    "linear-gradient(90deg,#354e45,#8bbda1)": "background-image background",
    "2px 3px 4px #172b22": "box-shadow text-shadow",
    "4 3 2 1 fill": "border-image-slice", "url('icons/badge.png')": "border-image-source",
    "circle(40%)": "clip-path", "Reference": "font-family", "700": "font-weight",
    "1.5": "line-height", "1px #80b6a0": "-webkit-text-stroke", "glow(4px #80b6a0)": "font-effect",
    "translate(25%,4px) scale(.8)": "transform", "25% 50%": "transform-origin",
    "opacity 200ms ease": "transition", "sample 500ms linear": "animation",
    "sample": "animation-name", "500ms": "animation-duration", "-80ms": "animation-delay",
    "ease-out": "animation-timing-function", "3": "animation-iteration-count",
    ".5": "opacity", "grayscale(.5)": "filter",
}

OTHER_VALUES = {
    "animation-direction": ("normal","reverse","alternate","alternate-reverse"),
    "animation-fill-mode": ("none","forwards","backwards","both"),
    "animation-play-state": ("running","paused"),
    "overflow-x": ("visible","hidden","scroll","auto"),
    "overflow-y": ("visible","hidden","scroll","auto"),
    "scroll-snap-type": ("none","x mandatory","y mandatory"),
}


def cases():
    inventory = set(source_inventory())
    keys = {name for family, name in inventory if family in ("css", "short")}
    options = {(family.removeprefix("keyword:"), value) for family, value in inventory if family.startswith("keyword:")}
    options.update((prop, value) for prop, values in OTHER_VALUES.items() for value in values)
    options.update(("width", "12"+name) for family, name in inventory if family == "length-unit")
    options.update(("padding-left", f"env({name})") for family, name in inventory if family == "environment")
    options.update(("background-image", f"radial-gradient(circle {name} at 30% 60%,#80b6a0,#ffffff)")
                   for family, name in inventory if family == "radial-extent")
    options.add(("clip-path", "polygon(0% 0%,100% 0%,50% 100%)"))
    options.add(("-webkit-text-stroke", "0 transparent"))
    values = {prop: value for value, props in SAMPLES.items() for prop in props.split()}
    missing = keys - values.keys() - {prop for prop, _ in options}
    if missing:
        raise ValueError(f"New CSS entries need a representative value: {sorted(missing)}")
    return sorted(options | {(key, values[key]) for key in keys if key in values})


def fixture(prop, value, mode):
    decl = f"{prop}: {value}"
    sheet = """@keyframes sample { from { opacity: .25 } to { opacity: 1 } }
input, textarea { border:1px solid #354e45; background-color:#ffffff; caret-color:#354e45 }"""
    if mode != "inline":
        selector = "#subject" + (":hover" if mode == "state" else "")
        sheet += f"\n{selector} {{ {decl} }}"
    inline = f' style="{escape(decl, quote=True)}"' if mode == "inline" else ""
    attrs = f'id="subject"{inline}'
    node = f'<div {attrs}>标本</div>'
    if prop == "object-fit":
        node = f'<img {attrs} src="icons/badge.png" alt="标记">'
    elif prop == "resize":
        node = f'<textarea {attrs}>标本</textarea>'
    elif prop in ("caret-color","selection-color","selection-background","placeholder-color","-webkit-text-security"):
        node = f'<input {attrs} type="text" value="标本">'
    if prop == "scroll-snap-align":
        node = f'<div style="height:30px;overflow-y:auto;scroll-snap-type:y mandatory">{node}</div>'
    return f'<style>{sheet}</style><div style="display:flex">{node}</div>'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=lambda p: Path(p).resolve())
    parser.add_argument("evidence", type=Path)
    args = parser.parse_args()
    declarations = cases()
    with tempfile.TemporaryDirectory(prefix="yio-accepted-") as temp:
        game = Path(temp)
        (game/"project.godot").write_text("config_version=5\n", encoding="utf-8")
        def yio(*command):
            result = subprocess.run([args.cli, "--json", "--root", game, *command], capture_output=True, timeout=120)
            data = json.loads(result.stdout)
            if result.returncode:
                errors = [d for d in data.get("diagnostics", []) if d["severity"] == "error"]
                raise ValueError(errors[:5] or data.get("error"))
            return data
        yio("init")
        ui = game/"ui"
        (ui/"icons").mkdir()
        shutil.copyfile(ROOT/"tests/consumer/assets/moss.png", ui/"icons/badge.png")
        shutil.copyfile(ROOT/"examples/showcase/ui/res/fonts/DejaVuSans.ttf", ui/"ref.ttf")
        yio("font","set","Reference","ref.ttf","--default")
        yio("atlas","set","icons","--dir","icons")
        for index, (prop,value) in enumerate(declarations):
            for mode in ("inline","rule","state"):
                (ui/f"case-{index:03d}-{mode}.html").write_text(fixture(prop,value,mode), encoding="utf-8")
        yio("check")
        active = Path(yio("build")["path"])
        package, = active.parent.rglob("*.pkg.bin")
        report = {"specimen":"E01","checks":["check","build"],"forms":["inline","rule","state"],
                  "cli_sha256":hashlib.sha256(args.cli.read_bytes()).hexdigest(),
                  "package_sha256":hashlib.sha256(package.read_bytes()).hexdigest(),"cases":declarations}
    args.evidence.mkdir(parents=True, exist_ok=True)
    (args.evidence/"E01-accepted.json").write_text(json.dumps(report, ensure_ascii=False, indent=2)+"\n", encoding="utf-8")
    print(f"{len(declarations)} accepted declarations in three authoring forms")


if __name__ == "__main__":
    main()
