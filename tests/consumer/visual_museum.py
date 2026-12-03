"""Replay the S/P/T/A M2 museum cases in a standard plugin installation and Chromium."""
import argparse
import csv
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import tempfile
from urllib.request import urlopen

from PIL import Image
from playwright.sync_api import sync_playwright
from godot_capture import run_godot
from museum import CASES, EXPECTED, REPO, run
from museum_cases import browser_cases, verify_cases

# Keep shadow kernels and glyph masks reproducible on workers without a physical GPU or LCD.
CHROMIUM_RASTER_ARGS = ["--enable-gpu-rasterization", "--use-angle=swiftshader",
                        "--disable-lcd-text", "--disable-font-subpixel-positioning"]


def border_steps():
    baseline = json.loads((REPO / "docs/evidence/m2-museum/P04.json").read_bytes())["godot"]["observed"]
    steps = []
    for state, action in [("initial", None), ("wide", "toggle-wide"), ("tall", "toggle-tall"),
                          ("filled", "toggle-filled"), ("empty", "toggle-filled"), ("reset", "reset")]:
        if action:
            steps.append({"click": action, "checks": []})
        expected = baseline[state]
        w, h = expected["size"]
        checks = [{"id": "sample", "size": [w, h]}, {"id": "readout", "text": expected["count"]},
                  {"id": "count", "relative": "sample", "pos": expected["button"][:2], "size": expected["button"][2:]}]
        points = [[2, 2], [w-2, 2], [2, h-2], [w-2, h-2], [10, 24]]
        checks.extend({"id": "sample", "at": point, "color": color}
                      for point, color in zip(points, expected["colors"], strict=True))
        # Sample each stretched edge just past a fixed corner of the 96 x 96 source image.
        for point, color in [([w-14, 5], "519579"), ([14, h-7], "a97851"),
                             ([4, h-20], "4ca9ae"), ([w-4, 16], "88799e")]:
            checks.append({"id": "sample", "at": point, "color": color})
        steps.append({"click": "count", "checks": checks})
    return steps


def specimen_steps(id_):
    if id_ == "P04":
        return border_steps()
    steps = [{**step, "checks": [dict(check) for check in step["checks"]]} for step in CASES[id_]]
    if id_ == "T02":
        for index, name, lines in [(0, "hard", [True, False, True]), (0, "soft", [True, True]),
                                   (3, "soft", [True])]:
            probe = next(p for p in steps[index]["checks"] if p["id"] == name)
            probe["ink"] = {"lines": lines, "line_height": 24}
    if id_ == "T03":
        for step in steps:
            for probe in step["checks"]:
                if probe["id"] == "passage" and "size" in probe:
                    probe["ink"] = {"lines": [True] * (probe["size"][1] // 32), "line_height": 32}
    if id_ == "A03":
        completed = next(step for step in steps if step.get("click") == "play-events")
        steps.extend([{"click": "play-events", "wait_ms": 100, "checks": []}, completed])
    if id_ == "S02":
        for state, colors in EXPECTED.items():
            step = {"checks": [{"id": node, "at": [5, 5], "color": color}
                               for node, color in zip("abc", colors, strict=True)]}
            if state != "initial":
                step["click"] = "variant" if state == "selected" else "reset"
            steps.append(step)
    return steps


def replay(args, game, rows):
    cli = args.kit / ("yio.exe" if os.name == "nt" else "yio")
    def yio(*command):
        return json.loads(run([cli, "--root", game, "--json", *command], game.parent))

    yio("init")
    yio("check")
    yio("build")
    library = game / "yio_resources"
    generation = library / json.loads((library / "active.json").read_bytes())["root"]
    digest = hashlib.sha256((generation / "ui/museum.pkg.bin").read_bytes()).hexdigest()
    commit = run(["git", "-c", f"safe.directory={REPO.as_posix()}", "rev-parse", "HEAD"], REPO).strip()
    engine = run([args.godot, "--headless", "--version"], game.parent).strip()
    pinned = (REPO / ".godot-version").read_text().strip()
    assert engine.startswith(f"{pinned}.stable.") and "mono" not in engine, engine
    base = yio("preview", "--serve", "--port", "0")["url"]
    failed = False
    try:
        with urlopen(base + "/api/workspace.json") as response:
            museum = next(p for p in json.load(response)["packages"] if p["name"] == "museum")
        home = base + next(p for p in museum["pages"] if p["name"] == "home")["url"]
        with sync_playwright() as web:
            browser = web.chromium.launch(executable_path=args.browser, args=CHROMIUM_RASTER_ARGS)
            for row in rows:
                id_ = row["id"]
                cases = {id_: specimen_steps(id_)}
                report = {"id": id_, "legacy": row["legacy"], "commit": commit, "os": platform.system(),
                          "package_sha256": digest, "viewport": [960, 640],
                          "steps": cases[id_], "action": row["action"], "expected": row["expected"]}
                (game / "steps.json").write_text(json.dumps(cases[id_]), encoding="utf-8")
                for host, version in [("godot", engine), ("chromium", browser.version)]:
                    directory = args.evidence / host
                    directory.mkdir(parents=True, exist_ok=True)
                    viewport = args.godot_resolution if host == "godot" else report["viewport"]
                    result = report[host] = {"version": version, "viewport": viewport}
                    if host == "chromium":
                        result["raster_args"] = CHROMIUM_RASTER_ARGS
                    try:
                        if host == "godot":
                            log = run_godot([args.godot, "--path", game, "res://visual.tscn",
                                             "--resolution", f"{viewport[0]}x{viewport[1]}", "--fixed-fps", "60",
                                             "--audio-driver", "Dummy", "--log-file", directory / f"{id_}.log",
                                             "--quit-after", "1800", "--", directory, id_], game.parent)
                            marker = next((s for s in log.splitlines() if s.startswith("YIO_VISUAL ")), None)
                            if not marker or "ERROR:" in log:
                                raise RuntimeError(log[-2400:])
                            states = json.loads(marker.removeprefix("YIO_VISUAL "))
                            with Image.open(directory / f"{id_}-0.png") as first_frame:
                                assert first_frame.size == tuple(viewport), (id_, first_frame.size, viewport)
                        else:
                            page = browser.new_page(viewport={"width": 960, "height": 640})
                            try:
                                states = browser_cases(page, home, cases, directory,
                                                       freeze_measurements=id_.startswith("A"))[id_]
                                page.locator("#open-home").click()
                                page.wait_for_url(home)
                            finally:
                                page.close()
                        result.update(observed=states, navigation=["home", id_, "home"])
                        verify_cases(cases, {id_: states}, host, directory)
                        result["status"] = "pass"
                    except Exception as error:
                        result.update(status="fail", error=str(error))
                    print(id_, host, result["status"], result.get("error", "")[:200], flush=True)
                passed = all(report[h]["status"] == "pass" for h in ("godot", "chromium"))
                if passed and id_ == "P04" and report["godot"]["observed"] != report["chromium"]["observed"]:
                    passed = False
                    report["difference"] = "P04 cross-host geometry or pixels"
                    print(report["difference"], flush=True)
                report["status"] = "pass" if passed else "fail"
                failed |= not passed
                (args.evidence / f"{id_}.json").write_text(json.dumps(report, ensure_ascii=False) + "\n", encoding="utf-8")
    finally:
        yio("preview", "--stop")
    return int(failed)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("kit", "godot", "evidence"):
        parser.add_argument(name, type=lambda v: Path(v).resolve())
    parser.add_argument("--browser")
    parser.add_argument("--only", help="Comma-separated specimen IDs")
    parser.add_argument("--godot-resolution", type=int, nargs=2, metavar=("WIDTH", "HEIGHT"), default=[960, 640],
                        help="Godot window in physical pixels; the browser reference stays at 960 x 640")
    args = parser.parse_args()
    if min(args.godot_resolution) <= 0:
        parser.error("Godot width and height must be positive")
    with (REPO / "tools/catalog/specimens.tsv").open(encoding="utf-8") as source:
        rows = [r for r in csv.DictReader(source, delimiter="\t") if r["id"][0] in "SPTA"]
    if args.only:
        wanted = set(args.only.split(","))
        rows = [r for r in rows if r["id"] in wanted]
        if len(rows) != len(wanted):
            parser.error("Unknown visual specimen")
    with tempfile.TemporaryDirectory(prefix="yio-visual-") as scratch:
        game = Path(scratch) / "game"
        shutil.copytree(REPO / "examples/native-p04", game)
        shutil.copytree(REPO / "examples/museum/ui", game / "ui")
        for filename in ("visual.tscn", "visual.gd", "visual_pages.gd"):
            shutil.copyfile(REPO / "examples/native-museum" / filename, game / filename)
        shutil.copyfile(REPO / "tests/consumer/visual_probe.gd", game / "probe.gd")
        with (game / "project.godot").open("a", encoding="utf-8") as project:
            project.write('\n[autoload]\nVisualProbe="*res://probe.gd"\n')
        return replay(args, game, rows)


if __name__ == "__main__":
    raise SystemExit(main())
