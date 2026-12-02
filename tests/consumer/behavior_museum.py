"""Replay the standard museum from its catalog, using M2's input sequences and tolerances."""

import argparse
import csv
import hashlib
import json
import os
from pathlib import Path
import shutil
import re
import tempfile
from urllib.request import urlopen

from playwright.sync_api import sync_playwright

from godot_capture import run_godot
from museum import CASES, REPO, run
from museum_cases import browser_cases, verify_cases
from museum_input import browser_inputs

# The remaining scenarios need their page-specific game bindings or a dedicated host probe.
REPLAY = {"L01", "L02", "L03", "L04", "L05", "L06", "L07", "L08", "L09", "I01", "C01", "C08",
          "E02", "E06", "E07", "H03", "I09"}


def desktop_editors(game, engine, output):
    from desktop_input import Replay

    for source, dest in [("desktop_input_probe.gd", "editors.gd"), ("desktop_routing.gd", "routing.gd")]:
        shutil.copy(Path(__file__).with_name(source), game / dest)
    (game / "editors.tscn").write_text(
        '[gd_scene load_steps=2 format=3]\n[ext_resource type="Script" path="res://editors.gd" id="1"]\n'
        '[node name="Editors" type="Node"]\nscript = ExtResource("1")\n', encoding="utf-8")
    report = {}
    with tempfile.TemporaryDirectory(prefix="yio-editor-input-") as scratch:
        folder = Path(scratch)

        def interact(desktop, pid, process):
            replay = Replay(folder, report, desktop, pid, process)
            replay.text("limited", "A中", 4)
            replay.text("sample", "A中\néB", 7)
            replay.command("quit")

        run_godot([engine, "--path", game, "res://editors.tscn", "--audio-driver", "Dummy",
                   "--log-file", output / "editors.log", "--", folder], folder, interact=interact)
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("kit", "godot", "output"):
        parser.add_argument(name, type=lambda p: Path(p).resolve())
    parser.add_argument("--browser")
    parser.add_argument("--only", help="Comma-separated catalog IDs")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    cli = args.kit / ("yio.exe" if os.name == "nt" else "yio")
    with (REPO / "tools/catalog/specimens.tsv").open(encoding="utf-8") as f:
        catalog = {r["id"]: r for r in csv.DictReader(f, delimiter="\t")}
    assert len(catalog) == 70 and len(CASES) == 60 and CASES.keys() <= catalog.keys()
    owned = [i for i in catalog if i[0] in "LICHE"]
    assert len(owned) == 41
    ids = args.only.split(",") if args.only else owned
    if not set(ids) <= set(owned):
        parser.error("Unknown behavior specimen")
    git = ["git", "-c", f"safe.directory={REPO.as_posix()}"]
    report = {"commit": run([*git, "rev-parse", "HEAD"], REPO).strip(),
              "catalog": {i: {"issue": 47 if i in owned else 46, "m2_steps": len(CASES.get(i, [])),
                               "legacy": row["legacy"]} for i, row in catalog.items()},
              "specimens": {}}
    engine = run([args.godot, "--version"], REPO).strip()
    assert engine.startswith("4.7.2.stable.") and "mono" not in engine, engine
    report["godot"] = engine
    with tempfile.TemporaryDirectory(prefix="yio-behavior-") as scratch:
        game = Path(scratch) / "game"
        shutil.copytree(REPO / "examples/native-museum", game)
        shutil.copytree(REPO / "examples/museum/ui", game / "ui")
        shutil.copytree(REPO / "examples/museum/effects", game / "effects")
        sources = game / "ui/museum"
        codes = re.findall(r'id="case-([^"]+)"', (sources / "E06.html").read_text(encoding="utf-8"))
        (game / "diagnostic-codes.json").write_text(json.dumps(codes), encoding="utf-8")
        elements = {i: re.findall(r'\bid="([^"]+)"', (sources / f"{i}.html").read_text(encoding="utf-8"))
                    for i in ids}
        (game / "ids.json").write_text(json.dumps(elements), encoding="utf-8")
        shutil.copy(Path(__file__).with_name("behavior_museum_probe.gd"), game / "probe.gd")

        def yio(*args):
            return json.loads(run([cli, "--root", game, "--json", *args], scratch))

        for cmd in ("init", "check", "build"):
            yio(cmd)
        library = game / "yio_resources"
        package = library / json.loads((library / "active.json").read_bytes())["root"] / "ui/museum.pkg.bin"
        report["package_sha256"] = hashlib.sha256(package.read_bytes()).hexdigest()
        if "I02" in ids and os.name == "nt":
            report["windows_input"] = desktop_editors(game, args.godot, args.output)
        with (game / "project.godot").open("a", encoding="utf-8") as f:
            f.write('\n[autoload]\nBehaviorProbe="*res://probe.gd"\n')
        plan = {i: CASES[i] if i in REPLAY else [] for i in ids}
        (game / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
        log = run_godot([args.godot, "--path", game, "--fixed-fps", "60", "--audio-driver", "Dummy",
                         "--quit-after", "15000", "--log-file", args.output / "game.log", "--", args.output], Path(scratch),
                        timeout=1200)
        lines = [line[13:] for line in log.splitlines() if line.startswith("YIO_BEHAVIOR ")]
        if not lines or "SCRIPT ERROR:" in log:
            raise RuntimeError(log[-6000:])
        native = json.loads(lines[-1])
        base = yio("preview", "--serve", "--port", "0")["url"]
        try:
            with urlopen(base + "/api/workspace.json", timeout=8) as response:
                museum = next(p for p in json.load(response)["packages"] if p["name"] == "museum")
            home = base + next(p["url"] for p in museum["pages"] if p["name"] == "home")
            with sync_playwright() as web:
                browser = web.chromium.launch(executable_path=args.browser)
                report["chromium"] = browser.version
                page = browser.new_page(viewport={"width": 960, "height": 640})
                for i in ids:
                    row = report["specimens"][i] = {"godot": native.get(i, {})}
                    row["browser"] = browser_cases(page, home, {i: CASES.get(i, [])}, args.output)[i]
                    if i == "I02":
                        browser_inputs(page, page.url, args.output)
                        row["browser_editors"] = json.loads((args.output / "I02.json").read_bytes())
                    with page.expect_navigation(wait_until="networkidle"):
                        page.locator("#open-home").click()
                    page.locator("#search").wait_for()
                    row["browser_returned"] = True
                    errors = []
                    for platform, states, steps in (("godot", row["godot"].get("states", []), plan[i]),
                                                     ("browser", row["browser"], CASES.get(i, []))):
                        try:
                            verify_cases({i: steps}, {i: states}, platform,
                                         args.output / "godot" if platform == "godot" else args.output)
                        except (AssertionError, KeyError, ValueError) as exc:
                            errors.append(f"{platform}: {exc}")
                    if not all(row["godot"].get(k) for k in ("entered", "returned", "home_released", "page_released")):
                        errors.append("Godot catalog round trip or page release failed")
                    row["errors"] = errors
                    row["godot_steps"] = len(plan[i])
                    (args.output / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
                browser.close()
        finally:
            yio("preview", "--stop")
    return int(any(r["errors"] for r in report["specimens"].values()))


if __name__ == "__main__":
    raise SystemExit(main())
