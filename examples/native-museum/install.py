"""Create an independent playable standard Godot museum from this checkout."""

import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess

EXAMPLE = Path(__file__).resolve().parent


def install(kit, game):
    game.mkdir(parents=True)
    for path in EXAMPLE.iterdir():
        if path.suffix in (".gd", ".tscn", ".godot"):
            shutil.copyfile(path, game / path.name)
    for directory in ("ui", "effects"):
        shutil.copytree(EXAMPLE.parent / "museum" / directory, game / directory)
    shutil.copyfile(EXAMPLE.parent / "museum/icon.png", game / "icon.png")
    source = (game / "ui/museum/E06.html").read_text(encoding="utf-8")
    codes = re.findall(r'id="case-([^"]+)"', source)
    (game / "diagnostic-codes.json").write_text(json.dumps(codes), encoding="utf-8")
    cli = kit / ("yio.exe" if os.name == "nt" else "yio")
    for command in ("init", "check", "build"):
        subprocess.run([cli, "--root", game, command], cwd=game.parent, check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("kit", "game"):
        parser.add_argument(name, type=lambda path: Path(path).resolve())
    args = parser.parse_args()
    install(args.kit, args.game)
