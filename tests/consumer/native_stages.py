"""Replay L04, H01 and H02 in a separately installed standard Godot game and Chromium."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import tempfile
from urllib.request import urlopen

from PIL import Image
from playwright.sync_api import sync_playwright

from godot_capture import run_godot
from museum import REPO, run
from museum_adaptation import browser_adaptation, compare_adaptation

BASELINE = REPO / "docs/evidence/m2-host"


def prepare(cli, game):
    shutil.copytree(REPO / "examples/museum/ui", game / "ui")
    shutil.copytree(REPO / "examples/museum/effects", game / "effects")
    project = (REPO / "examples/native-p04/project.godot").read_text(encoding="utf-8")
    (game / "project.godot").write_text(project.replace("Yio P04", "Stage replay").replace("p04.tscn", "probe.tscn"))
    (game / "probe.tscn").write_text(
        '[gd_scene load_steps=2 format=3]\n[ext_resource type="Script" path="res://probe.gd" id="1"]\n'
        '[node name="Probe" type="Node"]\nscript=ExtResource("1")\n')
    shutil.copyfile(Path(__file__).with_name("native_stages_probe.gd"), game / "probe.gd")
    for command in ("init", "check", "build"):
        run([cli, "--root", game, command], game.parent)


def close_to(actual, expected, tolerance):
    return max(abs(a - b) for a, b in zip(actual, expected, strict=True)) <= tolerance


def check_game(data, directory):
    assert not data["errors"], data["errors"]
    reference = json.loads((REPO / "docs/evidence/m2-museum/L04-viewport.json").read_bytes())["godot"]
    assert data["L04"].keys() == reference.keys()
    for key, row in data["L04"].items():
        m2 = reference[key]
        for field in ("origin", "lengths", "safe"):
            assert close_to(row[field], m2[field], 1.05), (key, field, row[field], m2[field])
        expected_px = [o + d * m2["scale"] for o, d in zip(m2["origin"], row["design"], strict=True)]
        assert close_to(row["pixel"], expected_px, .51), (key, row)
        assert row["rgb"] == "d7e2cc" and row["click"] == ["mode-letterbox"], (key, row)
        assert len(row["down"]) == 1 and close_to(row["down"][0], row["roundTrip"], .001), (key, row)
        assert close_to(row["roundTrip"], row["design"], .51 / m2["scale"]), (key, row)
    (directory / "L04-viewport.json").write_text(json.dumps(data["L04"]), encoding="utf-8")

    for cycle in data["H01"]["cycles"]:
        assert (cycle["topRgb"], cycle["baseRgb"]) == ("4d0067", "4d7667"), cycle
        assert cycle["hitsBeforeClose"] == ["top", "other-viewport", "base", "base"], cycle
        assert cycle["hits"] == cycle["hitsBeforeClose"] + ["base"], cycle
        assert cycle["midPressRelease"] == [] and cycle["newOwnerClick"] == ["base"] and cycle["deniedFocus"], cycle
        assert cycle["mounted"] == cycle["remounted"] and cycle["restored"] == "828889", cycle
        red, green, _ = bytes.fromhex(cycle["mounted"])
        assert green - red > 38 and cycle["mountedCount"] == 1, cycle
        assert cycle["staleSubscriptions"] == cycle["survivingScenes"] == 0, cycle
        assert all(count == 0 for count in cycle["closed"].values()), cycle
    assert len(data["H01"]["cycles"]) == 3
    transitions = data["H01"]["transitions"]
    assert transitions == {
        "pausedHits": ["overlay", "base"], "focusAfterQueueFree": True,
        "reopenDuringClose": True, "detachedLoad": True, "reopenDuringExit": False,
        "stageDestroyed": True, "remainingWorldChildren": 0,
    }, transitions
    order = data["H01"]["drawOrder"]
    colors = {"base": "4d7667", "overlay": "4d0067"}
    for state, owner in (("stage-culled", "base"), ("stage-included", "overlay"), ("only-layer-two", "overlay"),
                         ("ancestor-culled", "base"),
                         ("behind-parent", "base"), ("in-front-of-parent", "overlay"),
                         ("sibling-behind-parent", "base")):
        assert order[state]["rgb"] == colors[owner] and order[state]["clicks"] == [owner], (state, order[state])
    assert order["all-culled"]["clicks"] == [] and order["all-culled"]["rgb"] not in colors.values(), order
    assert order["equal-canvases"]["rgb"] == order["raise-lower-item"]["rgb"], order
    assert order["equal-canvases"]["rgb"] != order["reorder-canvases"]["rgb"], order
    for state in ("equal-canvases", "raise-lower-item", "reorder-canvases"):
        row = order[state]
        assert len(row["clicks"]) == 1 and row["rgb"] == colors[row["clicks"][0]], (state, row)
    y_sort = data["H01"]["ySort"]
    for state, owner in (("first-lower", "base"), ("last-lower", "overlay"), ("equal", "overlay"),
                         ("snapped-tie", "overlay"), ("disabled", "overlay"),
                         ("nested-minus-one", "overlay"), ("nested-four", "base"),
                         ("child-above-origin", "base"), ("child-below-origin", "overlay"),
                         ("child-above-page", "base"), ("child-below-page", "overlay")):
        assert y_sort[state]["rgb"] == colors[owner] and y_sort[state]["clicks"] == [owner], (state, y_sort[state])
    legacy = {r["id"]: r for r in json.loads((BASELINE / "H02.json").read_bytes())}
    assert data["H02"].keys() == legacy.keys() | {"move-target", "adapted"}
    for state, row in data["H02"].items():
        if state in legacy:
            assert row["bindings"] == legacy[state]["bindings"], (state, row)
        if "center" in row:
            x, y = row["center"]
            assert close_to(row["pin"], [x - 6, y - 26], .05), (state, row)
            if state in legacy:
                assert close_to(row["pin"], [legacy[state]["x"], legacy[state]["y"]], .05), (state, row)
            assert row["pinRgb"] == "d06648", (state, row)
            red, green, blue = bytes.fromhex(row["plateRgb"])
            assert red - blue > 76 and green - blue > 38, (state, row)
        else:
            assert max(row["pin"]) < -900, (state, row)
            with Image.open(directory / f"H02-{state}.png") as image:
                colors = image.convert("RGB").getcolors(image.width * image.height)
                assert not {(208, 102, 72), (234, 179, 86)}.intersection(rgb for _, rgb in colors), (state, row)
    assert data["H02"]["move-target"]["center"] != data["H02"]["move-camera"]["center"]


def check_browser(cli, game, executable, evidence):
    def preview(*args):
        return json.loads(run([cli, "--root", game, "--json", "preview", *args], game.parent))
    base = preview("--serve", "--port", "0")["url"]
    result = {}
    try:
        with urlopen(base + "/api/workspace.json", timeout=10) as response:
            package = next(p for p in json.load(response)["packages"] if p["name"] == "museum")
        paths = {p["name"]: p["url"] for p in package["pages"]}
        with sync_playwright() as web:
            browser = web.chromium.launch(executable_path=executable)
            browser_adaptation(browser, base, evidence)
            page = browser.new_page(viewport={"width": 960, "height": 540})
            for specimen in ("H01", "H02"):
                page.goto(base + paths[specimen], wait_until="networkidle")
                baseline = json.loads((BASELINE / "browser" / (specimen + ".json")).read_bytes())
                rows = []
                for ref in baseline["observed"]:
                    state = ref["state"]
                    if state != "initial":
                        page.locator("#" + ("move-camera" if state == "return" else state)).click()
                    reading = page.locator("#stage-reading" if specimen == "H01" else "#world-reading").inner_text()
                    assert reading.split() == ref["reading"].split(), (state, reading, ref)
                    row = {"state": state, "reading": reading}
                    if specimen == "H01":
                        src = page.locator("#native-slot").evaluate("e => e.decode().then(() => e.src)")
                        row["image"] = src.rsplit("/", 1)[1]
                        assert row["image"] == ref["image"], row
                    else:
                        box = page.locator("#world-pin").bounding_box()
                        assert bool(box) == ref["visible"], (state, box)
                        if box:
                            assert close_to([box["x"], box["y"]], [ref["rectangle"]["x"], ref["rectangle"]["y"]], 1)
                        row["rectangle"] = box
                    rows.append(row)
                result[specimen] = rows
            result["version"] = browser.version
            browser.close()
    finally:
        preview("--stop")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("kit", "godot", "evidence"):
        parser.add_argument(name, type=lambda value: Path(value).resolve())
    parser.add_argument("--browser", help="Chromium executable (defaults to Playwright's Chromium)")
    args = parser.parse_args()
    cli = args.kit / ("yio.exe" if os.name == "nt" else "yio")
    for platform in ("godot", "browser"):
        (args.evidence / platform).mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="yio-native-stages-") as scratch:
        game = Path(scratch) / "game"
        engine = run([args.godot, "--version"], scratch).strip()
        assert engine.startswith((REPO / ".godot-version").read_text().strip() + ".stable.") and "mono" not in engine, engine
        prepare(cli, game)
        resources = game / "yio_resources"
        generation = resources / json.loads((resources / "active.json").read_bytes())["root"]
        package_hash = hashlib.sha256((generation / "ui/museum.pkg.bin").read_bytes()).hexdigest()
        directory = args.evidence / "godot"
        log = run_godot([args.godot, "--path", game, "--resolution", "960x540", "--fixed-fps", "60",
                         "--audio-driver", "Dummy", "--quit-after", "1800", "--log-file", directory / "godot.log",
                         "--", directory], game.parent)
        records = [s.removeprefix("YIO_STAGES ") for s in log.splitlines() if s.startswith("YIO_STAGES ")]
        if len(records) != 1 or "ERROR:" in log:
            raise RuntimeError(log)
        data = json.loads(records[0])
        check_game(data, directory)
        browser = check_browser(cli, game, args.browser, args.evidence / "browser")
        compare_adaptation(args.evidence)
        report = {"godotVersion": engine, "package_sha256": package_hash,
                  "standardGodot": data, "chromium": browser}
        output = args.evidence / "stages.json"
        output.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        print("YIO_NATIVE_STAGES_OK", output)


if __name__ == "__main__":
    main()
