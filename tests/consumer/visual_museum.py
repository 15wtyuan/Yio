"""Replay the S/P/T/A M2 museum cases in a standard plugin installation and Chromium."""
import argparse
import csv
import hashlib
import json
import os
from pathlib import Path
import shutil
import tempfile
from urllib.request import urlopen

from playwright.sync_api import sync_playwright
from godot_capture import run_godot
from museum import CASES, EXPECTED, REPO, run
from museum_cases import browser_cases, verify_cases


def border_steps():
    steps = []
    for index, (action, w, h) in enumerate([
        (None, 240, 116), ("toggle-wide", 320, 116), ("toggle-tall", 320, 152),
        ("toggle-filled", 320, 152), ("toggle-filled", 320, 152), ("reset", 240, 116),
    ]):
        if action:
            steps.append({"click": action, "checks": []})
        checks = [{"id": "sample", "size": [w, h]}, {"id": "count", "relative": "sample", "size": [100, 42]},
                  {"id": "readout", "text": str(1 if index == 5 else index + 1)}]
        for x, y, color in [(2, 2, "f4bd54"), (w-2, 2, "ef896b"), (2, h-2, "aba7dc"),
                            (w-2, h-2, "70aed4"), (10, 24, "597f63" if index == 3 else "364b59")]:
            checks.append({"id": "sample", "at": [x, y], "color": color})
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
    engine = run([args.godot, "--version"], game.parent).strip()
    assert engine.startswith("4.7.2.stable.") and "mono" not in engine, engine
    base = yio("preview", "--serve", "--port", "0")["url"]
    failures = []
    try:
        with urlopen(base + "/api/workspace.json") as response:
            museum = next(p for p in json.load(response)["packages"] if p["name"] == "museum")
        home = base + next(p for p in museum["pages"] if p["name"] == "home")["url"]
        with sync_playwright() as web:
            browser = web.chromium.launch(executable_path=args.browser)
            for row in rows:
                id_ = row["id"]
                cases = {id_: specimen_steps(id_)}
                report = {"id": id_, "legacy": row["legacy"], "commit": commit, "package_sha256": digest,
                          "steps": cases[id_], "action": row["action"], "expected": row["expected"]}
                (game / "steps.json").write_text(json.dumps(cases[id_]), encoding="utf-8")
                for host, version in [("godot", engine), ("chromium", browser.version)]:
                    directory = args.evidence / host
                    directory.mkdir(parents=True, exist_ok=True)
                    result = report[host] = {"version": version}
                    try:
                        if host == "godot":
                            log = run_godot([args.godot, "--path", game, "--fixed-fps", "60",
                                             "--audio-driver", "Dummy", "--log-file", directory / f"{id_}.log",
                                             "--quit-after", "1800", "--", directory, id_], game.parent)
                            marker = next((s for s in log.splitlines() if s.startswith("YIO_VISUAL ")), None)
                            if not marker or "SCRIPT ERROR" in log:
                                raise RuntimeError(log[-2400:])
                            states = json.loads(marker.removeprefix("YIO_VISUAL "))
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
                        failures.append((id_, host))
                    print(id_, host, result["status"], result.get("error", "")[:200], flush=True)
                if id_ == "P04" and all(report[h]["status"] == "pass" for h in ("godot", "chromium")):
                    if report["godot"]["observed"] != report["chromium"]["observed"]:
                        failures.append((id_, "cross-host geometry"))
                        report["difference"] = "cross-host geometry"
                (args.evidence / f"{id_}.json").write_text(json.dumps(report, ensure_ascii=False) + "\n", encoding="utf-8")
    finally:
        yio("preview", "--stop")
    return int(bool(failures))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("kit", "godot", "evidence"):
        parser.add_argument(name, type=lambda v: Path(v).resolve())
    parser.add_argument("--browser")
    parser.add_argument("--only", help="Comma-separated specimen IDs")
    args = parser.parse_args()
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
        shutil.copyfile(REPO / "examples/museum/visual.gd", game / "visual.gd")
        shutil.copyfile(REPO / "tests/consumer/visual_probe.gd", game / "probe.gd")
        scene = game / "p04.tscn"
        scene.write_text(scene.read_text().replace("p04.gd", "visual.gd").replace("/P04.json", "/home.json"))
        with (game / "project.godot").open("a", encoding="utf-8") as project:
            project.write('\n[autoload]\nVisualProbe="*res://probe.gd"\n')
        return replay(args, game, rows)


if __name__ == "__main__":
    raise SystemExit(main())
