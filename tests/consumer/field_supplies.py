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
    args = parser.parse_args()
    version = subprocess.check_output([args.godot, "--version"], text=True).strip()
    assert version.startswith("4.7.2.stable.") and "mono" not in version, version
    cli = args.kit / ("yio.exe" if os.name == "nt" else "yio")
    with tempfile.TemporaryDirectory(prefix="yio-supplies-") as scratch:
        game = Path(scratch) / "game"
        shutil.copytree(REPO / "examples/field-supplies", game)
        shutil.copyfile(Path(__file__).with_name("field_supplies_probe.gd"), game / "probe.gd")
        with (game / "project.godot").open("a", encoding="utf-8") as config:
            config.write('\n[autoload]\nProbe="*res://probe.gd"\n')
        for command in ("init", "check", "build"):
            subprocess.run([cli, "--root", game, command], cwd=scratch, check=True)
        log = run_godot([args.godot, "--headless", "--path", game, "--fixed-fps", "60",
                         "--quit-after", "240"], scratch)
        reports = [line.removeprefix("YIO_SUPPLIES ") for line in log.splitlines()
                   if line.startswith("YIO_SUPPLIES ")]
        if len(reports) != 1 or "ERROR:" in log or json.loads(reports[0])["errors"]:
            raise RuntimeError(log)
        print(version, reports[0])


if __name__ == "__main__":
    main()
