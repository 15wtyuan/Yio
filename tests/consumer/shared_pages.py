"""Replay the same inventory input in two independently installed games."""

import argparse
import json
import os
from pathlib import Path
import shutil
import tempfile
from xml.sax.saxutils import quoteattr

from godot_capture import run_godot
from museum import REPO, run


FIXTURE = REPO / "tests/consumer/shared_pages"


def build_managed(game, engine):
    feed = quoteattr(str(engine.parent / "GodotSharp/Tools/nupkgs"))
    (game / "NuGet.Config").write_text(
        f'<configuration><packageSources><clear/><add key="Godot" value={feed}/>'
        '<add key="nuget.org" value="https://api.nuget.org/v3/index.json"/>'
        '</packageSources></configuration>', encoding="utf-8")
    run(["dotnet", "build", "YioGame.csproj", "-p:NuGetAudit=false", "--nologo", "-v:q"], game)


def marker(log, prefix):
    rows = [line[len(prefix):] for line in log.splitlines() if line.startswith(prefix)]
    if len(rows) != 1 or "SCRIPT ERROR:" in log:
        raise RuntimeError(log)
    return json.loads(rows[0])


def inventory(cli, engine, game, managed):
    game.mkdir()
    project = (REPO / "examples/native-p04/project.godot").read_text(encoding="utf-8")
    (game / "project.godot").write_text(project.replace("p04.tscn", "inventory.tscn") +
        '\n[autoload]\nProbe="*res://lifetime.gd"\n', encoding="utf-8")
    script = "Inventory.cs" if managed else "inventory.gd"
    scene = (REPO / "tests/consumer/managed/probe.tscn").read_text(encoding="utf-8")
    if not managed:
        scene = scene.replace('[node name="Consumer"',
            '[ext_resource type="PackedScene" path="res://addons/yio/stage.tscn" id="2"]\n[node name="Consumer"')
        scene += '\n[node name="Stage" parent="." instance=ExtResource("2")]\npage_path = ""\n'
    (game / "inventory.tscn").write_text(scene.replace("GameProbe.cs", script), encoding="utf-8")
    for name in (script, "lifetime.gd"):
        shutil.copyfile(FIXTURE / name, game / name)
    run([cli, "--root", game, "init", *(["--dotnet"] if managed else [])], game.parent)
    shutil.copyfile(REPO / "tests/consumer/managed/main.html", game / "ui/main.html")
    icons = game / "ui/icons"
    icons.mkdir(exist_ok=True)
    shutil.copyfile(REPO / "tests/consumer/assets/moss.png", icons / "a.png")
    shutil.copyfile(REPO / "examples/showcase/ui/res/fonts/DejaVuSans.ttf", game / "ui/DejaVuSans.ttf")
    run([cli, "--root", game, "font", "set", "Interface", "DejaVuSans.ttf", "--default"], game)
    run([cli, "--root", game, "atlas", "set", "icons", "--dir", "icons", "--size", "64"], game)
    run([cli, "--root", game, "design", "960", "640", "letterbox"], game)
    run([cli, "--root", game, "build"], game)
    if managed:
        build_managed(game, engine)
    log = run_godot([engine, "--headless", "--path", game, "--fixed-fps", "60", "--quit-after", "240"], game.parent)
    result = marker(log, "YIO_PAGE_LIFETIME ")
    expected = [{"initial": ["Items 0", False], "clicked": [f"Items {i}", True, i],
                 "after_close": i, "released": True, "retired_clicks": 0} for i in (1, 2)]
    assert result == expected, (game.name, result, log)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("kit", "standard", "dotnet", "output"):
        parser.add_argument(name, type=lambda path: Path(path).resolve())
    args = parser.parse_args()
    cli = args.kit / ("yio.exe" if os.name == "nt" else "yio")
    result = {}
    with tempfile.TemporaryDirectory(prefix="yio-shared-pages-") as tmp:
        for name, engine in (("gdscript", args.standard), ("csharp", args.dotnet)):
            version = run([engine, "--version"], tmp).strip()
            managed = name == "csharp"
            assert ("mono" in version) == managed and version.startswith("4.7.2.stable."), version
            result[name] = {"engine": version, "inventory": inventory(cli, engine, Path(tmp) / name, managed)}
    args.output.mkdir(parents=True, exist_ok=True)
    (args.output / "shared-pages.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print("YIO_SHARED_PAGES_OK", args.output)


if __name__ == "__main__":
    main()
