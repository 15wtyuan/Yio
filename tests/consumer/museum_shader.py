"""Check the reference artwork in Chromium and the actual author shader in Godot."""

import argparse
import io
import json
import os
import shutil
import tempfile
from pathlib import Path
from urllib.request import urlopen
from xml.sax.saxutils import escape

from PIL import Image
from playwright.sync_api import sync_playwright

from godot_capture import run_godot
from museum import REPO, run


def check(states):
    for state, color in {"initial": "80b6a0", "tinted": "e3836e",
                         "released": "828889", "rebound": "e3836e"}.items():
        row = states[state]
        for name, solid in (("a", color), ("b", "e5af57")):
            actual, shine, corner = row[name]
            assert actual == solid and corner == "1f322d", (state, name, row)
            expected_shine = [round(c * .58 + 255 * .42) for c in bytes.fromhex(solid)]
            if name == "a" and state == "released":
                assert shine == solid, row
            else:
                assert all(abs(a - b) <= 1 for a, b in zip(bytes.fromhex(shine), expected_shine)), (state, name, row)
        assert row["hits"] == "A1/B1", row
        if "bindings" in row:
            assert row["bindings"] == (1 if state == "released" else 2), row


def browser_states(base, exe, out):
    with urlopen(base + "/api/workspace.json", timeout=8) as response:
        museum = next(p for p in json.load(response)["packages"] if p["name"] == "museum")
    url = next(p["url"] for p in museum["pages"] if p["name"] == "H03")
    states = {}
    with sync_playwright() as driver:
        browser = driver.chromium.launch(executable_path=exe)
        page = browser.new_page(viewport={"width": 960, "height": 640})
        page.goto(base + url, wait_until="networkidle")
        for state in ("initial", "tinted", "released", "rebound"):
            if state == "initial":
                box = page.locator("#mask-a").bounding_box()
                page.mouse.click(box["x"]+1, box["y"]+1)
                assert page.locator("#shader-hits").inner_text().replace(" ", "") == "A0/B0"
                for key in ("a", "b"):
                    page.locator("#shader-hit-"+key).click(position={"x": 60, "y": 40})
            else:
                page.locator("#shader-release" if state == "released" else "#shader-tint").click()
            page.evaluate("Promise.all(Array.from(document.images, img => img.decode()))")
            frame = Image.open(io.BytesIO(page.screenshot(path=out/f"H03-{state}.png"))).convert("RGB")
            row = {"hits": page.locator("#shader-hits").inner_text().replace(" ", "")}
            for key in ("a", "b"):
                box = page.locator("#mask-"+key).bounding_box()
                row[key] = [bytes(frame.getpixel((int(box["x"]+x), int(box["y"]+y)))).hex()
                            for x, y in [(60,40), (24,20), (1,1)]]
            states[state] = row
        browser.close()
    return states


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("kit", "godot", "evidence"):
        parser.add_argument(name, type=lambda p: Path(p).resolve())
    parser.add_argument("--browser")
    args = parser.parse_args()
    out = args.evidence
    for platform in ("godot", "browser"):
        (out / platform).mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="yio-shader-") as scratch:
        game = Path(scratch) / "museum"
        shutil.copytree(REPO / "examples/museum", game)
        shutil.copyfile(REPO / "tests/consumer/museum/MuseumShaderAudit.cs", game / "MuseumShaderAudit.cs")
        cli = args.kit / ("yio.exe" if os.name == "nt" else "yio")
        def yio(*args):
            return json.loads(run([cli, "--root", game, "--json", *args], game))
        yio("init", "--dotnet")
        yio("build")
        feed = escape(str(args.godot.parent / "GodotSharp/Tools/nupkgs"))
        (game/"NuGet.Config").write_text(
            f'<configuration><packageSources><clear/><add key="Godot" value="{feed}"/></packageSources></configuration>')
        run(["dotnet", "build", "YioGame.csproj", "--nologo", "-v:q"], game)
        run([args.godot, "--headless", "--path", game, "--import", "--frame-delay", "1000"], game)
        logs = run_godot([args.godot, "--path", game, "--resolution", "960x640", "--fixed-fps", "60",
                          "--quit-after", "900", "--", "--shader-audit", out/"godot"], game)
        if "MUSEUM_SHADER_OK" not in logs:
            raise RuntimeError(logs)
        native = json.loads((out/"godot/H03.json").read_bytes())
        check(native)
        base = yio("preview", "--serve", "--port", "0")["url"]
        try:
            reference = browser_states(base, args.browser, out/"browser")
        finally:
            yio("preview", "--stop")
        check(reference)
        (out/"H03.json").write_text(json.dumps({"godotShader": native, "browserReference": reference}, indent=2)+"\n")
        print(out/"H03.json")


if __name__ == "__main__":
    main()
