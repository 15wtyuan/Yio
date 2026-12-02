import json
import os
from pathlib import Path
import shutil
import subprocess

REPO = Path(__file__).resolve().parents[2]


def install(kit, game):
    game.mkdir()
    (game / "project.godot").write_text(
        'config_version=5\n[application]\nconfig/name="Yio input replay"\nrun/main_scene="res://probe.tscn"\n'
        '[display]\nwindow/size/viewport_width=960\nwindow/size/viewport_height=640\n'
        '[input_devices]\npointing/emulate_mouse_from_touch=false\n'
        '[rendering]\nrenderer/rendering_method="gl_compatibility"\n', encoding="utf-8")
    (game / "probe.tscn").write_text(
        '[gd_scene load_steps=2 format=3]\n[ext_resource type="Script" path="res://probe.gd" id="1"]\n'
        '[node name="Probe" type="Node"]\nscript=ExtResource("1")\n', encoding="utf-8")
    shutil.copy(Path(__file__).with_name("desktop_input_probe.gd"), game / "probe.gd")
    shutil.copy(Path(__file__).with_name("desktop_routing.gd"), game / "routing.gd")
    source = REPO / "examples/museum/ui"
    (game / "ui/museum").mkdir(parents=True)
    shutil.copy(Path(__file__).with_name("desktop_hud.html"), game / "ui/museum/HUD.html")
    for name in ("I02.html", "L05.html", "I07.html", "museum.css"):
        shutil.copy(source / "museum" / name, game / "ui/museum" / name)
    shutil.copytree(source / "fonts", game / "ui/fonts")
    workspace = json.loads((source / "yio.workspace.json").read_text(encoding="utf-8"))
    workspace["packages"] = [workspace["packages"][0]]
    workspace["atlases"] = []
    (game / "ui/yio.workspace.json").write_text(json.dumps(workspace), encoding="utf-8")
    for cmd in ("init", "check", "build"):
        subprocess.run([kit / ("yio.exe" if os.name == "nt" else "yio"), "--root", game, cmd], cwd=game.parent, check=True)
