"""Replay the standard museum from its catalog, using M2's input sequences and tolerances."""

import argparse
import csv
import copy
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import re
import tempfile
from urllib.request import urlopen

from playwright.sync_api import sync_playwright

from godot_capture import run_godot
from museum import CASES, REPO, run
from museum_cases import browser_cases, verify_cases
from museum_input import browser_inputs
from museum_meters import verify_meter_comparison

# The remaining scenarios need their page-specific game bindings or a dedicated host probe.
REPLAY = {"L01", "L02", "L03", "L04", "L05", "L06", "L07", "L08", "L09", "I01", "C01", "C08",
          "C02", "E02", "E06", "E07", "H03", "I09"}

# These pages had dedicated M2 probes outside the 60 entries in CASES.
EXTRA = {
    "H02": [
        {"checks": [{"id": "world-pin", "at": [6, 6], "color": "d06648"}]},
        {"click": "move-camera", "checks": [{"id": "world-pin", "at": [6, 6], "color": "d06648"}]},
        {"click": "target-out", "checks": []},
        {"click": "target-behind", "checks": []},
        {"click": "move-camera", "checks": [{"id": "world-pin", "at": [6, 6], "color": "d06648"}]},
        {"click": "target-destroy", "checks": []},
    ],
    "E04": [{"click": "device-mark", "checks": [{"id": "device-life", "text": "退后台 0  /  恢复 0  /  标记 1"}]}],
    "H04": [
        {"checks": [{"id": "pin-b", "size": [52, 10], "at": [3, 3], "color": "d06648"},
                    {"id": "pin-b", "at": [26, 32], "color": "eab356"}]},
        {"click": "move-wall", "checks": [{"id": "pin-b", "at": [26, 32], "color": "586478"},
                                          {"id": "pin-b", "at": [3, 3], "color": "d06648"}]},
        {"click": "shift-view", "checks": [{"id": "pin-b", "size": [52, 10]}]},
        {"click": "change-depth", "checks": [{"id": "pin-a", "size": [52, 10]}]},
        {"click": "burst", "checks": [{"id": "depth-reading", "text": "临时标记 3  ·  绑定 9"}]},
        {"wait_ms": 950, "checks": [{"id": "depth-reading", "text": "临时标记 0  ·  绑定 6"}]},
    ],
}


def browser_engineering(page, id_, directory):
    if id_ == "E05":
        page.locator("#start-profile").click()
        page.wait_for_function("window.museumProfile", timeout=90000)
        data = page.evaluate("window.museumProfile")
        assert data["before"] == data["after"] and len(data["readings"]) == 3, data
        for sample in data["readings"]:
            assert len(sample["framesMs"]) == 120 and sample["p50"] <= sample["p95"] <= sample["p99"], sample
        return data
    if id_ == "E08":
        transitions = [
            ("initial", 500, 500), ("toggle-half", 250, 500), ("cycle-follow", 250, 250),
            ("toggle-half", 500, 250), ("cycle-follow", 500, 0), ("cycle-follow", 500, 500),
        ]
        (directory / "E08.json").write_text(json.dumps([
            {"action": a, "visible": v, "follows": n} for a, v, n in transitions]), encoding="utf-8")
        verify_meter_comparison(page, directory)
        return json.loads((directory / "E08-browser.json").read_bytes())
    return None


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
        subprocess.run([sys.executable, REPO / "examples/native-museum/install.py", args.kit, game], check=True)
        sources = game / "ui/museum"
        elements = {i: re.findall(r'\bid="([^"]+)"', (sources / f"{i}.html").read_text(encoding="utf-8"))
                    for i in ids}
        (game / "ids.json").write_text(json.dumps(elements), encoding="utf-8")
        shutil.copy(Path(__file__).with_name("behavior_museum_probe.gd"), game / "probe.gd")

        def yio(*args):
            return json.loads(run([cli, "--root", game, "--json", *args], scratch))

        library = game / "yio_resources"
        package = library / json.loads((library / "active.json").read_bytes())["root"] / "ui/museum.pkg.bin"
        report["package_sha256"] = hashlib.sha256(package.read_bytes()).hexdigest()
        if "I02" in ids and os.name == "nt":
            report["windows_input"] = desktop_editors(game, args.godot, args.output)
        with (game / "project.godot").open("a", encoding="utf-8") as f:
            f.write('\n[autoload]\nBehaviorProbe="*res://probe.gd"\n')
        plan = {i: CASES[i] if i in REPLAY else EXTRA.get(i, []) for i in ids}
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
                    browser_steps = copy.deepcopy(CASES.get(i, EXTRA.get(i, [])))
                    if i in EXTRA:
                        for step in browser_steps:
                            for check in step["checks"]:
                                if "text" in check:
                                    check["text"] = " ".join(check["text"].split())
                    row["browser"] = browser_cases(page, home, {i: browser_steps}, args.output)[i]
                    if i == "I02":
                        browser_inputs(page, page.url, args.output)
                        row["browser_editors"] = json.loads((args.output / "I02.json").read_bytes())
                    if i in ("E05", "E08"):
                        row["browser_engineering"] = browser_engineering(page, i, args.output)
                    with page.expect_navigation(wait_until="networkidle"):
                        page.locator("#open-home").click()
                    page.locator("#search").wait_for()
                    row["browser_returned"] = True
                    errors = []
                    if i == "H02":
                        projection = row["godot"].get("projection", [])
                        if [s["bindings"] for s in projection] != [2, 2, 2, 2, 2, 0]:
                            errors.append("godot: projected and world-space bindings did not follow target lifetime")
                        if len(projection) == 6 and (abs(projection[1]["x"] - projection[0]["x"] + 102.4) > .6
                                                    or projection[2]["x"] > -900 or projection[3]["x"] > -900):
                            errors.append("godot: camera translation or out-of-frustum pin position differs")
                    if i == "E07":
                        cache = row["godot"].get("cache", [])
                        if [s["after_input"]["atlas_pages"] for s in cache] != [2, 2, 2, 1, 1, 2]:
                            errors.append("godot: atlas residency during M2's 0.8 s grace period differs")
                        if [s["after_900ms"]["atlas_pages"] for s in cache] != [2, 2, 1, 0, 1, 2]:
                            errors.append("godot: atlas residency after the grace period differs")
                    for platform, states, steps in (("godot", row["godot"].get("states", []), plan[i]),
                                                     ("browser", row["browser"], browser_steps)):
                        try:
                            verify_cases({i: steps}, {i: states}, platform,
                                         args.output / "godot" if platform == "godot" else args.output)
                        except (AssertionError, KeyError, ValueError) as exc:
                            errors.append(f"{platform}: {exc}")
                    if not all(row["godot"].get(k) for k in ("entered", "returned", "home_released", "page_released")):
                        errors.append("Godot catalog round trip or page release failed")
                    row["errors"] = errors
                    row["godot_steps"] = len(plan[i])
                    row["godot_status"] = ("fail" if any(e.startswith(("godot", "Godot")) for e in errors)
                                           else "pass" if plan[i] else "navigation-only")
                    row["chromium_status"] = ("fail" if any(e.startswith("browser") for e in errors)
                                              else "pass" if browser_steps or "browser_editors" in row or "browser_engineering" in row else "navigation-only")
                    (args.output / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
                browser.close()
        finally:
            yio("preview", "--stop")
    if any(r["errors"] for r in report["specimens"].values()):
        return 1
    return 2 if any(r["godot_status"] == "navigation-only" for r in report["specimens"].values()) else 0


if __name__ == "__main__":
    raise SystemExit(main())
