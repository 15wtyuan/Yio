"""Build an independent museum and compare its rendered selector specimen on both targets."""

import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from urllib.request import urlopen
from xml.sax.saxutils import escape

from PIL import Image
from playwright.sync_api import sync_playwright
from godot_capture import run_godot
from museum_cases import browser_cases, verify_cases, wait_for_controls
from museum_input import browser_inputs, compare_inputs
from museum_adaptation import browser_adaptation, compare_adaptation


REPO = Path(__file__).resolve().parents[2]
CASES = json.loads((REPO / "tests/consumer/museum/cases.json").read_text(encoding="utf-8"))
for specimen in sorted((REPO / "tests/consumer/museum/cases").glob("*.json")):
    CASES.setdefault(specimen.stem, []).extend(json.loads(specimen.read_text(encoding="utf-8")))
EXPECTED = {
    "initial": ["80b6a0", "80b6a0", "80b6a0"],
    "selected": ["f0b43c", "80b6a0", "80b6a0"],
    "reset": ["80b6a0", "80b6a0", "80b6a0"],
}


def run(command, cwd, timeout=240):
    result = subprocess.run(
        list(map(str, command)), cwd=cwd, timeout=timeout,
        capture_output=True, encoding="utf-8", errors="replace",
        creationflags=subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0,
    )
    if result.returncode:
        raise RuntimeError(f"{command[0]} ({result.returncode})\n{result.stdout}\n{result.stderr}")
    return result.stdout


def browser_border_image(page, evidence):
    states = {}
    wait_for_controls(page, [])
    with page.expect_navigation(wait_until="networkidle"):
        page.locator("#open-P04").click()
    wait_for_controls(page, [])
    for state in ("initial", "wide", "tall", "filled", "empty", "reset"):
        if state == "reset":
            with page.expect_navigation(wait_until="networkidle"):
                page.locator("#reset").click()
            wait_for_controls(page, [])
        elif state != "initial":
            page.locator("#toggle-" + ("filled" if state == "empty" else state)).click()
        page.locator("#count").click()
        page.evaluate("document.fonts.ready")
        image = Image.open(io.BytesIO(page.screenshot(path=evidence / f"P04-{state}.png"))).convert("RGB")
        b = page.locator("#sample").bounding_box()
        btn = page.locator("#count").bounding_box()
        w, h = b["width"], b["height"]
        points = [(2,2), (w-2,2), (2,h-2), (w-2,h-2), (10,24)]
        states[state] = {
            "size": [w, h],
            "colors": [bytes(image.getpixel((int(b["x"]+x), int(b["y"]+y)))).hex() for x,y in points],
            "button": [btn["x"]-b["x"], btn["y"]-b["y"], btn["width"], btn["height"]],
            "count": page.locator("#readout").inner_text(),
        }
    return states


def check_border_image(results):
    for i, (state, expected_size) in enumerate([
        ("initial", [240,116]), ("wide", [320,116]), ("tall", [320,152]),
        ("filled", [320,152]), ("empty", [320,152]), ("reset", [240,116]),
    ]):
        actual = results[state]
        assert actual["size"] == expected_size, (state, actual)
        assert actual["count"] == str(1 if state == "reset" else i + 1), (state, actual)
        assert actual["colors"] == ["f4bd54", "ef896b", "aba7dc", "70aed4",
                                     "597f63" if state == "filled" else "364b59"], (state, actual)
    assert results["tall"]["button"] == results["filled"]["button"] == results["empty"]["button"]


def browser_measurements(base, browser_exe, evidence, cases):
    with urlopen(base + "/api/workspace.json", timeout=8) as response:
        workspace = json.load(response)
    package = next(pkg for pkg in workspace["packages"] if pkg["name"] == "museum")
    home = next(page for page in package["pages"] if page["name"] == "home")
    results = {}
    with sync_playwright() as web:
        browser = web.chromium.launch(executable_path=browser_exe)
        page = browser.new_page(viewport={"width": 960, "height": 640})
        errors = []
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.goto(base + home["url"], wait_until="networkidle")
        count = page.locator("#matches")
        catalog = [count.inner_text()]
        page.locator("#search").fill("border-image-slice")
        catalog.append(count.inner_text())
        field = page.locator("#search").bounding_box()
        (evidence/"catalog-field.json").write_text(json.dumps([field[k] for k in ("x","y","width","height")]))
        page.screenshot(path=evidence/"catalog-search.png")
        for group in ("L", "P"):
            page.locator("#group-"+group).click()
            catalog.append(count.inner_text())
        page.locator("#open-P04").click()
        page.wait_for_load_state("networkidle")
        page.locator("#open-home").click()
        page.wait_for_load_state("networkidle")
        assert page.locator("#search").input_value() == "border-image-slice"
        assert page.locator(".filter.chosen").get_attribute("id") == "group-P"
        catalog.append(count.inner_text())
        page.locator("#search").fill("")
        page.locator("#group-E").click()
        catalog.append(count.inner_text())
        page.locator("#group-all").click()
        catalog.append(count.inner_text())
        (evidence/"catalog.json").write_text(json.dumps(catalog), encoding="utf-8")
        for term, specimen in (("aria-readonly", "I03"), ("dotted", "E01"), ("A08", "A08"),
                               ("标点与行首", "T05"), ("属性选择器", "S04"), ("[attr=value]", "S04")):
            page.locator("#search").fill(term)
            assert page.locator(".entry:visible").evaluate_all("(rows) => rows.map(row => row.id)") == ["open-" + specimen]
        page.locator("#open-S04").click()
        page.wait_for_url("**/S04.html")
        wait_for_controls(page, [])
        assert page.locator(".heading").inner_text() == "属性选择器"
        assert page.locator("button[id^=open-]").evaluate_all("buttons => buttons.map(b => b.id)") == ["open-home"]
        with page.expect_navigation():
            page.locator("#reset").click()
        wait_for_controls(page, [])
        page.locator("#open-home").click()
        page.wait_for_url("**/home.html")
        page.wait_for_function("document.getElementById('matches')?.textContent === '1 项'")
        assert page.locator("#search").input_value() == "[attr=value]"
        page.locator("#search").fill("")
        page.wait_for_function("document.querySelectorAll('.entry').length === Number.parseInt(document.getElementById('matches').textContent)")
        sheet = page.locator(".sheet")
        scroll = sheet.evaluate("el => (el.scrollTop = el.scrollHeight, el.scrollTop)")
        assert scroll > 1000
        page.locator("#open-E08").click()
        page.wait_for_url("**/E08.html")
        wait_for_controls(page, [])
        page.locator("#open-home").click()
        page.wait_for_url("**/home.html")
        page.wait_for_function("document.getElementById('matches')?.textContent.length > 0")
        assert abs(sheet.evaluate("el => el.scrollTop") - scroll) <= 1
        page.locator("#open-S02").click()
        page.wait_for_url("**/S02.html")
        wait_for_controls(page, [])
        for state in EXPECTED:
            if state == "selected":
                page.locator("#variant").click()
            elif state == "reset":
                with page.expect_navigation():
                    page.locator("#reset").click()
                wait_for_controls(page, [])
            page.locator("#sample").wait_for()
            page.evaluate("document.fonts.ready")
            data = page.screenshot(path=evidence / f"S02-{state}.png")
            pixels = Image.open(io.BytesIO(data)).convert("RGB")
            colors = []
            for id_ in ("a", "b", "c"):
                rect = page.locator("#" + id_).bounding_box()
                rgb = pixels.getpixel((int(rect["x"] + 5), int(rect["y"] + 5)))
                colors.append(bytes(rgb).hex())
            results[state] = colors
        page.locator("#open-home").click()
        page.locator("#open-S02").wait_for()
        border = browser_border_image(page, evidence)
        extra = browser_cases(page, base + home["url"], cases, evidence)
        inputs = next(p for p in package["pages"] if p["name"] == "I02")
        browser_inputs(page, base + inputs["url"], evidence)
        if "L04" in cases:
            browser_adaptation(browser, base, evidence)
        version = browser.version
        browser.close()
        if errors:
            raise AssertionError(errors)
    return results, border, extra, version


def main():
    parser = argparse.ArgumentParser()
    for name in ("kit", "godot", "evidence"):
        parser.add_argument(name, type=lambda p: Path(p).resolve())
    parser.add_argument("--browser")
    parser.add_argument("--case", action="append", choices=sorted(CASES),
                        help="Run this interactive case in addition to the fixed smoke checks. Repeatable.")
    args = parser.parse_args()
    cases = {id_: CASES[id_] for id_ in (args.case or CASES)}
    cli = args.kit / ("yio.exe" if os.name == "nt" else "yio")
    godot_dir, browser_dir = (args.evidence / name for name in ("godot", "browser"))
    for directory in (godot_dir, browser_dir):
        directory.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="yio-m2-museum-") as temp:
        game = Path(temp) / "museum"
        shutil.copytree(REPO / "examples/museum", game)
        for name in ("MuseumAudit.cs", "MuseumCases.cs", "MuseumInputAudit.cs", "MuseumAdaptAudit.cs"):
            shutil.copyfile(REPO / "tests/consumer/museum" / name, game / name)
        (game / "MuseumCases.json").write_text(json.dumps(cases), encoding="utf-8")

        def yio(*cmd):
            return json.loads(run([cli, "--root", game, "--json", *cmd], game))

        yio("init", "--dotnet")
        yio("check")
        yio("build")
        feed = escape(str(args.godot.parent / "GodotSharp/Tools/nupkgs"), {'"': "&quot;"})
        (game / "NuGet.Config").write_text(
            f'<configuration><packageSources><clear/><add key="Godot" value="{feed}"/>'
            '<add key="nuget.org" value="https://api.nuget.org/v3/index.json"/>'
            '</packageSources></configuration>', encoding="utf-8",
        )
        run(["dotnet", "build", "YioGame.csproj", "-p:NuGetAudit=false", "--nologo", "-v:q"], game)
        run_godot([args.godot, "--path", game, "--headless", "--import", "--frame-delay", "1000"], game)
        log = run_godot([args.godot, "--path", game, "--resolution", "960x640", "--fixed-fps", "60",
                         "--", "--audit", godot_dir], game, timeout=max(240, 2 * sum(map(len, cases.values()))))
        if "MUSEUM_AUDIT_OK" not in log:
            raise RuntimeError(log)
        native = json.loads((godot_dir / "S02.json").read_text())
        base = yio("preview", "--serve", "--port", "0")["url"]
        try:
            web, web_border, web_cases, browser = browser_measurements(base, args.browser, browser_dir, cases)
        finally:
            yio("preview", "--stop")
        pages = list((REPO / "examples/museum/ui/museum").glob("[A-Z][0-9][0-9].html"))
        total = f"{len(pages)} 项"
        engineering = sum(page.stem.startswith("E") for page in pages)
        expected_catalog = [total, "2 项", "无匹配标本", "2 项", "2 项", f"{engineering} 项", total]
        text_bands = []
        for platform in (godot_dir, browser_dir):
            assert json.loads((platform/"catalog.json").read_text(encoding="utf-8")) == expected_catalog, platform
            x, y, w, h = [round(v) for v in json.loads((platform/"catalog-field.json").read_text())]
            with Image.open(platform/"catalog-search.png") as image:
                # The first letters avoid the caret and field outline on both renderers.
                glyphs = image.convert("RGB").crop((x+14, y+3, x+min(100,w-14), y+h-3))
                rows = [r+3 for r in range(glyphs.height)
                        if any(max(glyphs.getpixel((c,r))) < 130 for c in range(glyphs.width))]
            assert rows and abs(rows[0] - (h-1-rows[-1])) <= 5, (platform, rows, h)
            text_bands.append((rows[0], rows[-1]))
        assert all(abs(a-b) <= 2 for a,b in zip(*text_bands)), text_bands
        for platform, result in (("Godot", native), ("Chromium", web)):
            if result != EXPECTED:
                raise AssertionError(f"{platform}: expected {EXPECTED}, observed {result}")
        report = {
            "specimen": "S02", "viewport": [960, 640], "expected": EXPECTED,
            "git": run(["git", "rev-parse", "HEAD"], REPO).strip(),
            "godot": {"version": run([args.godot, "--version"], game).strip(), "observed": native},
            "chromium": {"version": browser, "observed": web},
            "package_sha256": hashlib.sha256(next(game.rglob("museum.pkg.bin")).read_bytes()).hexdigest(),
        }
        (args.evidence / "S02.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        native_border = json.loads((godot_dir / "P04.json").read_text())
        for results in (web_border, native_border):
            check_border_image(results)
        report.pop("expected")
        report.update(specimen="P04")
        report["godot"]["observed"] = native_border
        report["chromium"]["observed"] = web_border
        (args.evidence / "P04.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        native_cases = json.loads((godot_dir / "cases.json").read_text())
        (browser_dir / "cases.json").write_text(json.dumps(web_cases, ensure_ascii=False), encoding="utf-8")
        for id_, steps in cases.items():
            verify_cases({id_: steps}, {id_: native_cases[id_]}, "Godot", godot_dir)
            verify_cases({id_: steps}, {id_: web_cases[id_]}, "Chromium", browser_dir)
            report.update(specimen=id_, expected=cases[id_])
            report["godot"]["observed"] = native_cases[id_]
            report["chromium"]["observed"] = web_cases[id_]
            filename = "S02-states" if id_ == "S02" else id_
            (args.evidence / (filename+".json")).write_text(json.dumps(report, ensure_ascii=False, indent=2)+"\n", encoding="utf-8")
        compare_inputs(args.evidence, report)
        if "L04" in cases:
            compare_adaptation(args.evidence)
        print(args.evidence)


if __name__ == "__main__":
    main()
