"""Compare the rendered P04 and inventory teardown in standard Godot and the existing .NET game."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import tempfile
from xml.sax.saxutils import quoteattr

from godot_capture import run_godot
from museum import REPO, check_border_image, run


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
    if len(rows) != 1 or "ERROR:" in log or "native panic" in log:
        raise RuntimeError(log)
    return json.loads(rows[0])


def inventory(cli, engine, game, managed, previous):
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
    if managed:
        shutil.copyfile(FIXTURE / "StageBindingProbe.cs", game / "StageBindingProbe.cs")
    shutil.copyfile(FIXTURE.parent / "android_editor_model.gd", game / "editor_model.gd")
    run([previous or cli, "--root", game, "init", *(["--dotnet"] if managed else [])], game.parent)
    owned = [game / script, game / "project.godot", game / "inventory.tscn"]
    if managed:
        owned.append(game / "YioGame.csproj")
    original = [p.read_bytes() for p in owned]
    run([cli, "--root", game, "upgrade"], game.parent)
    assert original == [p.read_bytes() for p in owned]
    shutil.copyfile(REPO / "tests/consumer/managed/main.html", game / "ui/main.html")
    shutil.copyfile(FIXTURE / "editor.html", game / "ui/editor.html")
    icons = game / "ui/icons"
    icons.mkdir(exist_ok=True)
    shutil.copyfile(REPO / "tests/consumer/assets/moss.png", icons / "a.png")
    shutil.copyfile(REPO / "examples/showcase/ui/res/fonts/DejaVuSans.ttf", game / "ui/DejaVuSans.ttf")
    run([cli, "--root", game, "font", "set", "Interface", "DejaVuSans.ttf", "--default"], game)
    run([cli, "--root", game, "atlas", "set", "icons", "--dir", "icons", "--size", "64"], game)
    run([cli, "--root", game, "design", "960", "640", "letterbox"], game)
    run([cli, "--root", game, "build"], game)
    if managed:
        # The unified Godot host no longer ships or loads yio_ffi_c.
        assert not list((game / "addons/yio/bin").glob("*yio_ffi_c.*")), list((game / "addons/yio/bin").glob("*"))
        build_managed(game, engine)
    log = run_godot([engine, "--headless", "--path", game, "--fixed-fps", "60", "--quit-after", "240"], game.parent)
    result = marker(log, "YIO_PAGE_LIFETIME ")
    expected = [{"initial": ["Items 0", False], "clicked": [f"Items {i}", True, i],
                 "after_close": i, "released": True, "retired_clicks": 0} for i in (1, 2)]
    assert len(result) == len(expected), result
    for row, behavior in zip(result, expected):
        assert {k: row[k] for k in behavior} == behavior, (game.name, row)
        assert row["path"] == {
            "stages": 1, "stage": "res://addons/yio/stage.gd", "runtime": "YioRuntime",
            "canvas": "res://addons/yio/runtime_canvas.gd", "page": "res://yio/main.json", "subscribers": 1
        }, row
        assert row["calls"] == {"activated": 1, "root_released": 1, "button_released": 1}, row
        assert row["before"]["items"] > 0 and row["before"]["mesh_uploads"] > 0, row
        assert all(count == 0 for count in row["after"].values()), row
        assert row["runtime_freed"] and row["canvas_freed"] and row["remaining_click_subscribers"] == 0, row
    lifecycle = marker(log, "YIO_PAGE_EDITS ")
    assert lifecycle["viewport_offset"] == [48, 72], lifecycle
    assert lifecycle["detach"] == [
        {"split": split, "detached": True, "clicks": 0, "activated": 0, "reattached": True,
         "fresh_clicks": 1, "fresh_activated": 1} for split in (False, True)
    ], lifecycle
    assert lifecycle["reopen"] == {
        "clicks": 1, "activated": 0, "root_released": 1, "button_released": 1, "runtime_freed": True,
        "old_subscribers": 0, "new_subscribers": 1, "label": "Items 0", "next_clicks": 1, "next_activated": 1
    }, lifecycle
    assert lifecycle["edits"] == {
        "class_replaced": True, "button_disposed": True, "label_disposed": True, "text": "Inventory closed",
        "disposed_clicks": 0, "retired_clicks": 0, "rich_child_disposed": True
    }, lifecycle
    editor = marker(log, "YIO_ANDROID_MODEL ")
    assert editor["passed"], [step for step in editor["steps"] if not step["passed"]]
    readings = {"inventory": result, "lifecycle": lifecycle, "editor": editor}
    if managed:
        contracts = marker(log, "YIO_BINDING_CONTRACTS ")
        assert contracts == {"scope_id": True, "rejects_null_class": True, "replace_failure": "InvalidOperationException",
                             "removed_ignored": True, "released_ignored": True}, contracts
        readings["binding_contracts"] = contracts
    return readings


def p04(cli, engine, game, output, managed):
    source = REPO / ("examples/museum" if managed else "examples/native-p04")
    shutil.copytree(source, game)
    if not managed:
        shutil.copytree(REPO / "examples/museum/ui", game / "ui")
    shutil.copyfile(REPO / "tests/consumer/native_p04_probe.gd", game / "probe.gd")
    with (game / "project.godot").open("a", encoding="utf-8") as config:
        config.write('\n[autoload]\nProbe="*res://probe.gd"\n')
    run([cli, "--root", game, "init", *(["--dotnet"] if managed else [])], game.parent)
    run([cli, "--root", game, "build"], game.parent)
    resources = game / "yio_resources"
    generation = resources / json.loads((resources / "active.json").read_bytes())["root"]
    package_hash = hashlib.sha256((generation / "ui/museum.pkg.bin").read_bytes()).hexdigest()
    assert not (generation / "pages").exists(), list((generation / "pages").rglob("*"))
    if managed:
        build_managed(game, engine)
    output.mkdir(parents=True, exist_ok=True)
    args = ["--page", "P04"] if managed else []
    log = run_godot([engine, "--path", game, "--resolution", "960x640", "--fixed-fps", "60",
                     "--audio-driver", "Dummy", "--quit-after", "300", "--", *args, output], game.parent)
    states = marker(log, "YIO_P04 ")
    check_border_image(states)
    host = marker(log, "YIO_P04_HOST ")
    assert host == {"stages": 1, "runtimes": 2, "page": "res://yio/museum/P04.json",
                    "stage": "res://addons/yio/stage.gd", "runtime": "YioRuntime",
                    "canvas": "res://addons/yio/runtime_canvas.gd", "count_subscribers": [1] * 6}, host
    return {"sha256": package_hash, "states": states, "host": host}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("kit", "standard", "dotnet", "output"):
        parser.add_argument(name, type=lambda path: Path(path).resolve())
    parser.add_argument("--previous", type=Path, help="install this older kit first, then run yio upgrade")
    args = parser.parse_args()
    cli = args.kit / ("yio.exe" if os.name == "nt" else "yio")
    previous = args.previous.resolve() / cli.name if args.previous else None
    version_prefix = (REPO / ".godot-version").read_text(encoding="utf-8").strip() + ".stable."
    result = {}
    with tempfile.TemporaryDirectory(prefix="yio-shared-pages-") as tmp:
        for name, engine in (("gdscript", args.standard), ("csharp", args.dotnet)):
            version = run([engine, "--version"], tmp).strip()
            managed = name == "csharp"
            assert ("mono" in version) == managed and version.startswith(version_prefix), version
            result[name] = {"engine": version, **inventory(cli, engine, Path(tmp) / name, managed, previous),
                            "p04": p04(cli, engine, Path(tmp) / (name + "-museum"), args.output / name, managed)}
    assert result["gdscript"]["p04"] == result["csharp"]["p04"], result
    editor = result["gdscript"].pop("editor")
    managed_editor = result["csharp"].pop("editor")
    assert managed_editor == editor, "Editor snapshots differ across hosts"
    result["shared_editor"] = {"driver": editor["driver"], "passed_steps": len(editor["steps"]),
                               "session_end": [step for step in editor["steps"] if step["step"] in
                                               ("native-submit", "go-after-cancelled-selection",
                                                "watcher-commit-then-blur", "watcher-preedit-then-blur")]}
    result["upgrade"] = {"from_cli_sha256": hashlib.sha256((previous or cli).read_bytes()).hexdigest(),
                         "to_cli_sha256": hashlib.sha256(cli.read_bytes()).hexdigest()}
    args.output.mkdir(parents=True, exist_ok=True)
    (args.output / "shared-pages.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print("YIO_SHARED_PAGES_OK", args.output)


if __name__ == "__main__":
    main()
