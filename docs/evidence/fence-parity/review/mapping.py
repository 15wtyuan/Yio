"""Exercise #37 manifests with the real #57 Godot mapping and input implementation."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[3] / "tests/consumer"))
from godot_capture import run_godot

PROJECT = """config_version=5
[application]
config/name="Yio Mapping Probe"
run/main_scene="res://addons/yio/stage.tscn"
[display]
window/size/viewport_width=640
window/size/viewport_height=400
[rendering]
renderer/rendering_method="gl_compatibility"
"""
PAGE = """<style>#page{display:flex;position:relative;width:320px;height:200px;background-color:#182822}
#buy{position:absolute;left:90px;top:40px;width:20px;height:20px;padding:0;border:0;background-color:#e5ad60}</style>
<div id="page"><button id="buy"></button></div>"""


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(cli, peer, engine, out):
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=out) as temp:
        work = Path(temp)
        producer = work / "producer"
        producer.mkdir()
        (producer / "project.godot").write_text(PROJECT, encoding="utf-8")
        def build(*args):
            subprocess.run([cli, "--root", producer, *args], check=True, capture_output=True)

        build("init")
        build("design", "320", "200", "fit-width")
        (producer / "ui/main.html").write_text(PAGE, encoding="utf-8")
        report = {"producer_cli_sha256": sha(cli), "peer_cli_sha256": sha(peer)}
        for mode, args in [("whole", []), ("single", ["main"])]:
            build("build", *args)
            game = work / mode
            game.mkdir()
            (game / "project.godot").write_text(PROJECT, encoding="utf-8")
            subprocess.run([peer, "--root", game, "init"], check=True, capture_output=True)
            shutil.copytree(producer / "yio", game / "yio")
            library = game / "yio_resources"
            active = json.loads((producer / "yio_resources/active.json").read_bytes())
            if mode == "single":
                # #57 reads its catalog via active.json. Point this isolated copy at
                # the exact generation selected by #37's single-page descriptor.
                page = json.loads((producer / "yio/main.json").read_bytes())
                active["root"] = "generations/" + page["resource_generation"]
            generation = producer / "yio_resources" / active["root"]
            shutil.copytree(generation, library / active["root"])
            (library / "active.json").write_text(json.dumps(active), encoding="utf-8")
            shutil.copyfile(HERE / "mapping.gd", game / "mapping.gd")
            with (game / "project.godot").open("a", encoding="utf-8") as config:
                config.write('\n[autoload]\nMapping="*res://mapping.gd"\n')
            log = run_godot([engine, "--rendering-method", "gl_compatibility", "--audio-driver", "Dummy",
                             "--path", str(game), "--resolution", "640x400", "--quit-after", "300"], game)
            line = next((s for s in log.splitlines() if s.startswith("YIO_MAPPING ")), None)
            if line is None or "SCRIPT ERROR:" in log:
                raise RuntimeError(log)
            result = json.loads(line.removeprefix("YIO_MAPPING "))
            assert result == {"display": [200, 100], "design": [100, 50], "hit": ["buy"],
                              "viewport": [640, 400], "pixel": "e5ad60", "background": "182822"}, result
            native = "yio_godot.dll" if os.name == "nt" else "libyio_godot.so"
            report["peer_host_sha256"] = sha(game / "addons/yio/bin" / native)
            report[mode] = {"catalog_sha256": sha(generation / "yio.runtime.json"), **result}
        (out / "mapping.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        print(json.dumps(report))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("cli", "peer_cli", "godot", "out"):
        parser.add_argument(arg, type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    run(args.cli, args.peer_cli, args.godot, args.out)
