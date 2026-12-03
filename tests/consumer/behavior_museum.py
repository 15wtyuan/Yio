"""Replay the standard museum from its catalog, using M2's input sequences and tolerances."""

import argparse
import csv
import copy
import hashlib
import json
import os
from pathlib import Path
import shutil
import sys
import re
import tempfile
from urllib.request import urlopen

from playwright.sync_api import sync_playwright
from PIL import Image, ImageChops

from godot_capture import run_godot
from museum import CASES, REPO, run
from museum_cases import browser_cases, verify_cases
from museum_input import browser_inputs, expected_inputs
from museum_meters import verify_meter_comparison

# These pages had dedicated M2 probes outside the 60 entries in CASES.
EXTRA = {
    "I02": [{"click": "limited", "checks": []}, {"text_input": "😀Z", "checks": []},
            {"click": "variant", "checks": [{"id": "sample", "size": [194, 88]}]},
            {"click": "inspect-input", "checks": [{"id": "input-reading", "text": "单行长度 2　手动换行 1　只读值 校对本"}]}],
    "E05": [{"click": "start-profile", "checks": []}],
    "E08": [{"checks": []}, *({"click": id_, "checks": []} for id_ in
                             ("toggle-half", "cycle-follow", "toggle-half", "cycle-follow", "cycle-follow"))],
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
        {"click": "shift-targets", "checks": [{"id": "fill-a", "size": [44, 10]},
                                            {"id": "fill-b", "size": [20, 10]}, {"id": "fill-c", "size": [32, 10]}]},
        {"click": "burst", "checks": [{"id": "depth-reading", "text": "临时标记 3  ·  绑定 9"}]},
        {"wait_ms": 950, "checks": [{"id": "depth-reading", "text": "临时标记 0  ·  绑定 6"}]},
    ],
}
CARD_STEPS = [{"checks": []}, {"click": "variant", "checks": []}, {"click": "variant", "checks": []}]
EXTRA["H01"] = [{"click": row["state"], "checks": [{"id": "stage-reading", "text":
    row["reading"].replace(" / ", "  /  ").replace(" · ", "  ·  ")}]}
    for row in json.loads((REPO / "docs/evidence/m2-host/browser/H01.json").read_bytes())["observed"]]
for button, state in (("pause-world", "世界已暂停  ·  原生点击 0  ·  子包已卸载"),
                      ("host-control", "世界已暂停  ·  原生点击 1  ·  子包已卸载"),
                      ("pause-world", "世界运行中  ·  原生点击 1  ·  子包已卸载"),
                      ("switch-package", "世界运行中  ·  原生点击 1  ·  host-swatch 已载入 · 新模板 1"),
                      ("switch-package", "世界运行中  ·  原生点击 1  ·  子包已卸载 · 旧实例可修改 / 旧模板已拒绝")):
    EXTRA["H01"].append({"click": button, "checks": [{"id": "host-reading", "text": state}]})
EXTRA.update({i: CARD_STEPS for i in ("E01", "E03")})


def card_changes(directory, id_):
    frames = []
    for index in range(3):
        with Image.open(directory / f"{id_}-{index}.png") as frame:
            # The two cards occupy the work panel; omit control hover and focus below it.
            frames.append(frame.convert("RGB").crop((52, 185, 908, 300)))
    change = ImageChops.difference(frames[0], frames[1]).getbbox()
    restored = ImageChops.difference(frames[0], frames[2]).getbbox() is None
    return {"changed_bounds": change, "restored": restored}


def browser_engineering(page, id_, directory, native):
    if id_ == "E05":
        page.locator("#start-profile").click()
        page.wait_for_function("window.museumProfile", timeout=90000)
        data = page.evaluate("window.museumProfile")
        assert data["before"] == data["after"] and len(data["readings"]) == 3, data
        for sample in data["readings"]:
            assert len(sample["framesMs"]) == 120 and sample["p50"] <= sample["p95"] <= sample["p99"], sample
        return data
    if id_ == "E08":
        states = [{"action": step.get("click", "initial"), "visible": sample["visible"],
                   "follows": sample["active"]["world_bindings"]}
                  for step, sample in zip(EXTRA[id_], native["engineering"], strict=True)]
        return verify_meter_comparison(page, directory, states)
    return None


def engineering_errors(id_, native):
    if id_ == "C03":
        rows = [step["list"] for step in native["interaction"]]
        for row, (count, index, record, version) in zip(rows[-5:], [
            (10001, 0, 10000, 1), (10001, 0, 10000, 2), (10000, 0, 0, 2),
            (10000, 8000, 8000, 1), (10000, 0, 0, 2)], strict=True):
            label = f"[{index}]  记录 {record:05d}  /  v{version}"
            if (row["count"] != count or not 0 < row["slots"] < 18 or not row["visible"]
                    or row["visible"][0]["label"] != label or row["visible"][0]["picked"] != (record == 0)):
                return [f"godot: C03 row identity or pool after mutation differs: {row}"]
        return [] if rows[-1]["reused"] > 0 else ["godot: C03 did not reuse rows"]
    samples = native["engineering"]
    if id_ == "E05":
        profile = samples[0]
        for key in ("nodes", "items", "materials", "groups", "atlas_pages", "world_bindings"):
            if profile["before"][key] != profile["after"][key]:
                return [f"godot: E05 retained {key} after returning to the idle page"]
        samples = profile["readings"]
        if [s["workload"] for s in samples] != ["500-bars", "C03", "A04"] or samples[0]["active"]["world_bindings"] != 500:
            return ["godot: E05 workloads or projected meter population differ"]
    else:
        pairs = [(s["visible"], s["active"]["world_bindings"]) for s in samples]
        if pairs != [(500, 500), (250, 500), (250, 250), (500, 250), (500, 0), (500, 500)]:
            return [f"godot: E08 visible and follow counts: {pairs}"]
        for sample, (visible, follows) in zip(samples, pairs):
            if visible == 500 and [x > 1 for x in sample["travel_x"]] != [follows > 0, follows == 500]:
                return ["godot: E08 released or rebound meter did not follow the expected camera path"]
    for row in samples:
        measured = sorted(row["frames_ms"])
        if (row["warmup_ms"] < 1000 or len(measured) != 120
                or [row["p50"], row["p95"], row["p99"]] != [measured[p] for p in (59, 113, 118)]):
            return [f"godot: invalid frame distribution for {row['workload']}"]
    return []


def run_checked_godot(command, cwd, **options):
    log = run_godot(command, cwd, **options)
    for line in log.splitlines():
        if "ERROR:" in line or "native panic" in line.lower() or "panicked at" in line:
            raise RuntimeError(f"{Path(command[0]).name}: {line}")
    return log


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

        run_checked_godot([engine, "--path", game, "res://editors.tscn", "--audio-driver", "Dummy",
                           "--log-file", output / "editors.log", "--", folder], folder, interact=interact)
    return report


def export_museum(game, engine, template, directory, package_sha256):
    directory.mkdir(parents=True, exist_ok=True)
    windows = os.name == "nt"
    platform = "Windows Desktop" if windows else "Linux"
    product = directory / ("Museum.exe" if windows else "Museum.x86_64")
    (game / "export_presets.cfg").write_text(
        f'[preset.0]\nname="Museum"\nplatform="{platform}"\nrunnable=true\nexport_filter="all_resources"\n'
        'include_filter="plan.json,diagnostic-codes.json"\nexclude_filter=""\n[preset.0.options]\n'
        f'custom_template/debug="{template.as_posix()}"\nbinary_format/architecture="x86_64"\n'
        'application/modify_resources=false\n', encoding="utf-8")
    (game / "plan.json").write_text('{"E04":[]}', encoding="utf-8")
    flags = [engine, "--headless", "--path", game, "--audio-driver", "Dummy"]
    run_checked_godot([*flags, "--import", "--frame-delay", "1000"], game.parent)
    run_checked_godot([*flags, "--export-debug", "Museum", product], game.parent)
    log = run_checked_godot([product, "--headless", "--quit-after", "300", "--", directory], game.parent)
    data = json.loads(next(l.removeprefix("YIO_BEHAVIOR ") for l in log.splitlines() if l.startswith("YIO_BEHAVIOR ")))
    row = data["E04"]
    assert all(row[k] for k in ("entered", "returned", "home_released", "page_released")), row
    assert row["device"]["package"] == "SHA-256 " + package_sha256, row
    return {"device": row["device"], "files": {
        path.name: hashlib.sha256(path.read_bytes()).hexdigest() for path in (product, product.with_suffix(".pck"))}}


def upgrade_game(game, previous, current):
    name = "yio.exe" if os.name == "nt" else "yio"
    files = [*game.glob("*.gd"), *game.glob("*.tscn"), game / "project.godot",
             *(p for p in (game / "ui").rglob("*") if p.is_file())]

    def inventory():
        return {p.relative_to(game).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest() for p in files}

    before = inventory()
    metadata = game / "addons/yio/package.json"
    run([previous / name, "--root", game, "upgrade"], game.parent)
    older = json.loads(metadata.read_bytes())
    run([current / name, "--root", game, "upgrade"], game.parent)
    upgraded = json.loads(metadata.read_bytes())
    assert before == inventory()
    for verb in ("check", "build"):
        run([current / name, "--root", game, verb], game.parent)
    return {"previous": older, "current": upgraded, "preserved_files": len(before),
            "source_sha256": hashlib.sha256(json.dumps(before, sort_keys=True).encode()).hexdigest()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("kit", "godot", "output"):
        parser.add_argument(name, type=lambda p: Path(p).resolve())
    parser.add_argument("--browser")
    parser.add_argument("--export-template", type=lambda p: Path(p).resolve(), help="Standard x86_64 debug export template")
    parser.add_argument("--previous-kit", type=lambda p: Path(p).resolve(), help="Replay E03 with an earlier release kit")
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
    pinned = (REPO / ".godot-version").read_text(encoding="utf-8").strip()
    assert engine.startswith(f"{pinned}.stable.") and "mono" not in engine, engine
    report["godot"] = engine
    with tempfile.TemporaryDirectory(prefix="yio-behavior-") as scratch:
        game = Path(scratch) / "game"
        run([sys.executable, REPO / "examples/native-museum/install.py", args.kit, game], scratch)
        if args.previous_kit:
            report["upgrade"] = upgrade_game(game, args.previous_kit, args.kit)
        shutil.copy(Path(__file__).with_name("behavior_museum_probe.gd"), game / "probe.gd")
        report["cli_sha256"] = hashlib.sha256(cli.read_bytes()).hexdigest()
        report["installed_plugin"] = json.loads((game / "addons/yio/package.json").read_bytes())

        def yio(*args):
            return json.loads(run([cli, "--root", game, "--json", *args], scratch))

        library = game / "yio_resources"
        package = library / json.loads((library / "active.json").read_bytes())["root"] / "ui/museum.pkg.bin"
        report["package_sha256"] = hashlib.sha256(package.read_bytes()).hexdigest()
        if "I02" in ids and os.name == "nt":
            report["windows_input"] = desktop_editors(game, args.godot, args.output)
        with (game / "project.godot").open("a", encoding="utf-8") as f:
            f.write('\n[autoload]\nBehaviorProbe="*res://probe.gd"\n')
        plan = {i: CASES.get(i, EXTRA.get(i, [])) for i in ids}
        if "C03" in plan:
            mutations = [("list-insert", 10001), ("list-update", 10001), ("list-delete", 10000),
                         ("list-jump", 10000), ("list-home", 10000)]
            plan["C03"] = [*plan["C03"], *({"click": action, "checks": [{"id": "list-total", "text": f"数据 {count}"}]}
                                           for action, count in mutations)]
        (game / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
        log = run_checked_godot([args.godot, "--path", game, "--fixed-fps", "60", "--audio-driver", "Dummy",
                                 "--quit-after", "15000", "--log-file", args.output / "game.log", "--", args.output],
                                Path(scratch), timeout=1200)
        lines = [line[13:] for line in log.splitlines() if line.startswith("YIO_BEHAVIOR ")]
        if len(lines) != 1:
            raise RuntimeError(log[-6000:])
        native = json.loads(lines[0])
        if args.export_template:
            report["desktop_export"] = export_museum(game, args.godot, args.export_template, args.output / "export",
                                                      report["package_sha256"])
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
                    browser_steps = [] if i in ("E05", "E08") else copy.deepcopy(plan[i])
                    if i in EXTRA:
                        for step in browser_steps:
                            for check in step["checks"]:
                                if "text" in check:
                                    check["text"] = re.sub(r" +", " ", check["text"])
                    row["browser"] = browser_cases(page, home, {i: browser_steps}, args.output)[i]
                    if i == "I02":
                        browser_inputs(page, page.url, args.output)
                        row["browser_editors"] = json.loads((args.output / "I02.json").read_bytes())
                    if i in ("E05", "E08"):
                        row["browser_engineering"] = browser_engineering(page, i, args.output, row["godot"])
                    with page.expect_navigation(wait_until="networkidle"):
                        page.locator("#open-home").click()
                    page.locator("#search").wait_for()
                    row["browser_returned"] = True
                    errors = []
                    if i == "I02" and row["browser_editors"] != expected_inputs():
                        errors.append("browser: editor values or UTF-16 length differ from the M2 input fixture")
                    if i in ("E01", "E03"):
                        for platform, directory in [("godot", args.output / "godot"), ("browser", args.output)]:
                            delta = card_changes(directory, i)
                            row[platform + "_card"] = delta
                            if not delta["changed_bounds"] or not delta["restored"]:
                                errors.append(f"{platform}: {i} engineering card failed to switch and restore")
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
                        if row["godot"]["short_grace"] != {"before": 2, "first_hidden_frame": 2,
                                                          "next_frame": 1, "reshown": 2}:
                            errors.append("godot: atlas with a sub-frame grace period must survive its first hidden frame")
                    if i in ("E05", "E08", "C03"):
                        errors.extend(engineering_errors(i, row["godot"]))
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
                    row["actions"] = [{k: v for k, v in step.items() if k != "checks"} for step in plan[i]]
                    row["id"] = i
                    row["m2_case"] = i if i in CASES else None
                    row["godot_status"] = ("fail" if any(e.startswith(("godot", "Godot")) for e in errors)
                                           else "pass" if plan[i] else "navigation-only")
                    row["chromium_status"] = ("fail" if any(e.startswith("browser") for e in errors)
                                              else "pass" if browser_steps or "browser_editors" in row or "browser_engineering" in row else "navigation-only")
                    (args.output / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
                    print(f"{i}  Godot {row['godot_status']}  Chromium {row['chromium_status']}", flush=True)
                    for error in errors:
                        print(error, flush=True)
                browser.close()
        finally:
            yio("preview", "--stop")
    if any(r["errors"] for r in report["specimens"].values()):
        return 1
    return 2 if any(r["godot_status"] == "navigation-only" for r in report["specimens"].values()) else 0


if __name__ == "__main__":
    raise SystemExit(main())
