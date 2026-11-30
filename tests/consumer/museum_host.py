"""Run the museum's public Godot host behaviors in a disposable game."""

import argparse
import json
import os
import shutil
import tempfile
from pathlib import Path
from urllib.request import urlopen
from xml.sax.saxutils import escape

from playwright.sync_api import sync_playwright
from godot_capture import run_godot
from museum import REPO, run


def browser_stage(game, cli, executable, out, specimen):
    def preview(*args):
        return json.loads(run([cli,"--root",game,"--json","preview",*args],game))
    base = preview("--serve","--port","0")["url"]
    try:
        with urlopen(base+"/api/workspace.json") as reply:
            package = next(p for p in json.load(reply)["packages"] if p["name"] == "museum")
        path = next(p["url"] for p in package["pages"] if p["name"] == specimen)
        with sync_playwright() as web:
            browser = web.chromium.launch(executable_path=executable)
            page = browser.new_page(viewport={"width":960,"height":540})
            page.goto(base+path,wait_until="networkidle")
            data = json.loads((out/(specimen+".json")).read_bytes())
            if specimen == "H01":
                for control, expected in zip(("stage-hit","switch-stage","stage-hit","switch-stage","switch-scene","switch-scene"),data["states"]):
                    page.locator("#"+control).click()
                    actual = page.locator("#stage-reading").inner_text()
                    assert actual.split() == expected.split(), (actual, expected)
                    source = page.locator("#native-slot").evaluate("(image) => image.decode().then(() => image.src)")
                    assert source.endswith("neutral.png" if expected.endswith("0") else "section.png"), source
                page.locator("#pause-world").click()
                assert page.locator("#native-slot").evaluate("e => e.getAnimations()[0].playState") == "paused"
                page.locator("#stage-hit").click()
                page.locator("#host-control").click()
                assert f"上层 {data['topWhilePaused']}" in page.locator("#stage-reading").inner_text()
                assert f"原生点击 {data['nativeWhilePaused']}" in page.locator("#host-reading").inner_text()
                page.locator("#pause-world").click()
                assert page.locator("#native-slot").evaluate("e => e.getAnimations()[0].playState") == "running"
                for index, expected in enumerate(data["packageStates"]):
                    page.locator("#switch-package").click()
                    chip = page.locator("#package-host #chip")
                    chip.wait_for(state="visible")
                    page.wait_for_function("state => document.getElementById('host-reading').textContent.includes(state)",
                                           arg="旧模板已拒绝" if index == 1 else f"新模板 {1 if index == 0 else 2}")
                    assert page.locator("#host-reading").inner_text().split() == expected.split()
                    assert chip.evaluate("e => getComputedStyle(e).backgroundColor") == (
                        "rgb(128, 182, 160)" if index == 1 else "rgb(234, 179, 86)")
            elif specimen == "H02":
                for row in data:
                    if row["id"] != "initial":
                        page.locator("#"+("move-camera" if row["id"] == "return" else row["id"])).click()
                    box = page.locator("#world-pin").bounding_box()
                    assert bool(box) == row["visible"], row
                    if box:
                        assert abs(box["x"]-row["x"]) < 1 and abs(box["y"]-row["y"]) < 1, (box,row)
                    assert page.locator("#world-reading").inner_text().split() == row["reading"].split(), row
                from museum_world import verify_depth
                verify_depth(page, out)
            elif specimen == "C03":
                for state in data:
                    action = state["action"]
                    if action == "pick":
                        page.locator('[data-index="0"]:visible').click()
                    elif action != "initial":
                        page.locator("#"+action).click()
                    first = page.locator(f'[data-index="{state["expectedFirst"]}"]:visible')
                    assert first.inner_text().split() == state["label"].split(), state
                    assert first.evaluate("e => e.classList.contains('picked')") == state["picked"], state
                    assert page.locator("#list-selection").inner_text().split() == state["selected"].split(), state
                    assert page.locator("#list-total").inner_text() == "数据 "+str(state["count"]), state
                    assert page.locator(".spec-row:not(.exiting)").count() < 18
                page.locator("#list-jump").click()
                page.wait_for_function("!document.querySelector('.spec-row.exiting')")
                page.locator("#list-home").click()
                assert int(page.locator("#list-pool").inner_text().split("复用 ")[-1]) > 0
            elif specimen == "E05":
                page.locator("#start-profile").click()
                page.wait_for_function("window.museumProfile || document.getElementById('profile-state').textContent.startsWith('采集失败')", timeout=80000)
                report = page.evaluate("window.museumProfile")
                assert report, page.locator("#profile-state").inner_text()
                assert report["before"] == report["after"] and len(report["readings"]) == 3, report
                for row in report["readings"]:
                    assert len(row["framesMs"]) == 120 and row["p50"] <= row["p95"] <= row["p99"] <= row["max"], row
                assert report["readings"][0]["nodes"] > 1000 and report["readings"][1]["nodes"] < 200
                (out/"E05-browser.json").write_text(json.dumps(report,indent=2)+"\n",encoding="utf-8")
                from museum_meters import verify_meter_comparison
                verify_meter_comparison(page, out)
            elif specimen == "E04":
                page.locator("#device-mark").click()
                page.locator("#device-refresh").click()
                assert page.locator("#device-life").inner_text().endswith("标记 1")
                assert "960 × 540" in page.locator("#device-window").inner_text()
                assert "HTML/CSS" in page.locator("#device-package").inner_text()
            browser.close()
    finally:
        preview("--stop")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("kit", "godot", "evidence"):
        parser.add_argument(name, type=lambda arg: Path(arg).resolve())
    parser.add_argument("specimen")
    parser.add_argument("--browser")
    parser.add_argument("--project", type=Path, default=REPO / "examples/museum")
    args = parser.parse_args()
    args.evidence.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(prefix="museum-host-") as tmp:
        game = Path(tmp) / "museum"
        shutil.copytree(args.project, game)
        for name in ("MuseumHostAudit.cs", f"{args.specimen}Audit.cs"):
            shutil.copyfile(REPO / "tests/consumer/museum" / name, game / name)
        cli = args.kit / ("yio.exe" if os.name == "nt" else "yio")
        run([cli,"--root",game,"init","--dotnet"], game)
        run([cli,"--root",game,"build"], game)
        feed = escape(str(args.godot.parent / "GodotSharp/Tools/nupkgs"))
        (game / "NuGet.Config").write_text(
            f'<configuration><packageSources><clear/><add key="Godot" value="{feed}"/></packageSources></configuration>')
        run(["dotnet","build","YioGame.csproj","-p:NuGetAudit=false","--nologo","-v:q"], game)
        run([args.godot,"--headless","--path",game,"--import","--frame-delay","1000"], game)
        output = run_godot([args.godot,"--path",game,"--resolution","960x540","--",
                            "--host-audit",args.evidence], game)
        if "MUSEUM_HOST_OK" not in output:
            raise RuntimeError(output)
        if args.specimen in ("H01","H02","C03","E04","E05"):
            browser_stage(game, cli, args.browser, args.evidence, args.specimen)
        print(args.evidence / (args.specimen + ".json"))


if __name__ == "__main__":
    main()
