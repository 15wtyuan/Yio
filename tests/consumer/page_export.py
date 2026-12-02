"""Verify published and withdrawn pages by mounting real PCKs in an independent game."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from godot_capture import run_godot

HERE = Path(__file__).resolve().parent
SCENE = '[gd_scene format=3]\n\n[node name="Main" type="Node2D"]\n'
PROJECT = 'config_version=5\n[application]\nconfig/name="Yio PCK probe"\nrun/main_scene="res://main.tscn"\n'


def export_pack(godot, game, pck):
    platform = "Windows Desktop" if os.name == "nt" else "Linux"
    (game / "export_presets.cfg").write_text(
        f'[preset.0]\nname="Example"\nplatform="{platform}"\nrunnable=true\n'
        'export_filter="all_resources"\ninclude_filter=""\nexclude_filter=""\n[preset.0.options]\n'
        'binary_format/architecture="x86_64"\n', encoding="utf-8")
    flags = [godot, "--headless", "--audio-driver", "Dummy", "--path", str(game)]
    run_godot([*flags, "--import", "--frame-delay", "1000"], game, 180)
    log = run_godot([*flags, "--export-pack", "Example", str(pck)], game, 180)
    if "SCRIPT ERROR" in log or not pck.is_file():
        raise RuntimeError(log)


def prepare_runner(game, runner):
    runner.mkdir()
    shutil.copytree(game / "addons", runner / "addons")
    shutil.copy2(HERE / "load_probe.gd", runner / "load_probe.gd")
    (runner / "main.tscn").write_text(SCENE, encoding="utf-8")
    (runner / "project.godot").write_text(PROJECT + '\n[autoload]\nYioLoadProbe="*res://load_probe.gd"\n', encoding="utf-8")


def mounted_page(godot, runner, pck, name, files=()):
    stem = f"{pck.stem}-{name.replace('/', '-')}"
    out, log, request = (runner.parent / f"{stem}.{ext}" for ext in ("json", "log", "request.json"))
    request.write_text(json.dumps({"scene": "fresh", "path": f"res://yio/{name}.json", "pck": pck.as_posix(),
                                   "size": [760, 400], "ids": ["swatch"], "out": out.as_posix(), "files": files}), encoding="utf-8")
    trace = run_godot([godot, "--headless", "--audio-driver", "Dummy", "--resolution", "760x400", "--log-file",
                       str(log), "--path", str(runner), "--quit-after", "600", "--", request.as_posix()], runner, 180)
    result = json.loads(out.read_bytes())
    rect = result["elements"].get("swatch", {}).get("rect")
    return {"pck_loaded": result["pck_loaded"], "loaded": result["loaded"], "reason": result["reason"],
            "swatch_width": rect[2] if rect else None, "files": result["files"],
            "errors": [line for line in trace.splitlines() if line.startswith(("ERROR:", "SCRIPT ERROR:"))]}


def check_retirement(cli, godot, output):
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="withdrawn-", dir=output) as temp:
        work = Path(temp)
        game, runner = work / "game", work / "runner"
        game.mkdir()
        (game / "project.godot").write_text(PROJECT, encoding="utf-8")
        (game / "main.tscn").write_text(SCENE, encoding="utf-8")

        def yio(*args):
            result = subprocess.run([cli, "--json", "--root", game, *args], capture_output=True, timeout=120)
            if result.returncode:
                raise RuntimeError(result.stdout.decode() + result.stderr.decode(errors="replace"))
            return json.loads(result.stdout)

        yio("init")
        ui = game / "ui"
        art = ui / "promo-art"
        art.mkdir()
        shutil.copy2(HERE / "assets/moss.png", art / "badge.png")
        yio("atlas", "set", "promo-only", "--dir", "promo-art", "--size", "64")
        plain = '<div style="display:flex"><div id="swatch" style="width:73px;height:20px"></div></div>'
        promo = plain.replace("73px", "160px").replace("</div></div>", '</div><img src="promo-art/badge.png" style="width:12px;height:12px"></div>')
        (ui / "other.html").write_text(plain, encoding="utf-8")
        (ui / "promo.html").write_text(promo, encoding="utf-8")
        yio("build")
        previous_alias = (game / "yio/promo.json").read_bytes()
        (ui / "promo.html").write_text(promo.replace("160px", "91px"), encoding="utf-8")
        yio("build", "promo")
        pinned = json.loads((game / "yio/promo.json").read_bytes())["resource_generation"]
        previous_binary = (game / "yio/promo.pkg.bin").read_bytes()
        old_png = f"res://yio_resources/generations/{pinned}/atlas/promo-only.png"
        prepare_runner(game, runner)
        mixed = work / "mixed.pck"
        export_pack(godot, game, mixed)
        before = mounted_page(godot, runner, mixed, "promo", [old_png])

        (ui / "promo.html").rename(ui / "renamed.html")
        (ui / "renamed.html").write_text(plain, encoding="utf-8")
        yio("atlas", "remove", "promo-only")
        old_paths = sorted("res://" + path.relative_to(game).as_posix() for path in
                           (game / "yio_resources/generations").glob("*/atlas/promo-only.png"))
        assert old_png in old_paths
        active = Path(yio("build")["path"])
        catalog = json.loads((active.parent / json.loads(active.read_bytes())["root"] / "yio.runtime.json").read_bytes())
        loose = {name: (game / "yio" / name).exists() for name in ("promo.json", "promo.pkg.bin")}
        final = work / "renamed.pck"
        export_pack(godot, game, final)
        paths = ["res://yio/promo.json", "res://yio/promo.pkg.bin", "res://ui/promo-art/badge.png", *old_paths]
        renamed = mounted_page(godot, runner, final, "renamed", paths)
        retired = mounted_page(godot, runner, final, "promo")

        # A page published only after the last whole build still belongs in an export.
        (ui / "later.html").write_text(plain.replace("73px", "115px"), encoding="utf-8")
        yio("build", "later")
        # Leftovers from a deferred cleanup must stay out even if present at export time.
        (game / "yio/promo.json").write_bytes(previous_alias)
        (game / "yio/promo.pkg.bin").write_bytes(previous_binary)
        later_pck = work / "added.pck"
        export_pack(godot, game, later_pck)
        later = mounted_page(godot, runner, later_pck, "later", paths)

        report = {"cli_sha256": hashlib.sha256(cli.read_bytes()).hexdigest(),
                  "pages": catalog["pages"], "atlases": catalog["atlases"], "loose_after_whole": loose, "mixed": before,
                  "renamed": renamed, "withdrawn": retired, "added_after_whole": later}
        (output / "retired-export.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8", newline="\n")
        assert all(v["pck_loaded"] for v in (before, renamed, retired, later))
        assert before["loaded"] and before["swatch_width"] == 91 and before["files"][old_png] and not before["errors"]
        assert catalog["pages"] == {"main": ["main", "other", "renamed"]} and catalog["atlases"] == []
        assert renamed["loaded"] and renamed["swatch_width"] == 73 and not renamed["errors"]
        assert not retired["loaded"] and not any(renamed["files"].values()) and not any(loose.values()), (retired, renamed["files"], loose)
        assert later["loaded"] and later["swatch_width"] == 115 and not later["errors"] and not any(later["files"].values())
        return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("cli", "godot", "output"):
        parser.add_argument(arg, type=lambda path: Path(path).resolve())
    args = parser.parse_args()
    check_retirement(args.cli, args.godot, args.output)
    print("YIO_RETIRED_EXPORT_OK")
