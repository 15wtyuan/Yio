"""Replay two depots in a freshly installed standard Godot game."""

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from godot_capture import run_godot

REPO = Path(__file__).resolve().parents[2]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("kit", "godot"):
        parser.add_argument(name, type=lambda value: Path(value).resolve())
    parser.add_argument("--font-capture", type=Path, help="capture and compare the first mounted glyphs using a graphical viewport")
    args = parser.parse_args()
    version = subprocess.check_output([args.godot, "--version"], text=True).strip()
    assert version.startswith("4.7.2.stable.") and "mono" not in version, version
    cli = args.kit / ("yio.exe" if os.name == "nt" else "yio")
    with tempfile.TemporaryDirectory(prefix="yio-supplies-") as scratch:
        game = Path(scratch) / "game"
        shutil.copytree(REPO / "examples/field-supplies", game)
        shutil.copyfile(Path(__file__).with_name("field_supplies_probe.gd"), game / "probe.gd")
        shutil.copyfile(Path(__file__).with_name("dispatch.html"), game / "ui/expedition/dispatch.html")
        shutil.copyfile(Path(__file__).with_name("gdscript_api_probe.gd"), game / "gdscript_api_probe.gd")
        shutil.copyfile(REPO / "docs/evidence/m3-gdscript-api/mapping.tsv", game / "api_mapping.tsv")
        shutil.copyfile(Path(__file__).with_name("api-review.html"), game / "ui/expedition/api-review.html")
        components = game / "ui/expedition/components"
        components.mkdir()
        shutil.copyfile(Path(__file__).with_name("supply-card.html"), components / "supply-card.html")
        with (game / "project.godot").open("a", encoding="utf-8") as config:
            config.write('\n[autoload]\nProbe="*res://probe.gd"\n')
        for command in ("init", "check", "build"):
            subprocess.run([cli, "--root", game, command], cwd=scratch, check=True)
        flags = ["--path", game, "--fixed-fps", "60", "--quit-after", "480"]
        if args.font_capture:
            capture = args.font_capture.resolve()
            capture.mkdir(parents=True, exist_ok=True)
            flags += ["--resolution", "800x480", "--audio-driver", "Dummy", "--", capture]
        else:
            flags += ["--headless"]
        log = run_godot([args.godot, *flags], scratch)
        reports = [line.removeprefix("YIO_SUPPLIES ") for line in log.splitlines()
                   if line.startswith("YIO_SUPPLIES ")]
        if len(reports) != 1 or "ERROR:" in log or "fallback chain exhausted" in log or json.loads(reports[0])["errors"]:
            raise RuntimeError(log)
        if args.font_capture:
            from PIL import Image
            with Image.open(capture / "first.png") as first, Image.open(capture / "rewritten.png") as rewritten:
                assert first.size == rewritten.size and first.tobytes() == rewritten.tobytes(), "first mounted text differs"
                dark, light = first.convert("L").getextrema()
                assert dark < 128 < light, "empty stamp"
        print(version, reports[0])


if __name__ == "__main__":
    main()
