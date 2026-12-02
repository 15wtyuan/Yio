"""Capture a CSS control page at 1:1 in headless Chromium and the standard Godot stage."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from playwright.sync_api import sync_playwright

REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "tests/consumer"))
from godot_capture import run_godot


def capture(source, ids, size, sample, repeat_ms=0, animation_id=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("godot", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--browser")
    args = parser.parse_args()
    cli, engine, out = (p.resolve() for p in (args.cli, args.godot, args.output))
    out.mkdir(exist_ok=True, parents=True)
    version = subprocess.check_output([engine, "--version"], text=True).strip()
    if "mono" in version or not version.startswith("4.7.2.stable."):
        raise ValueError(f"expected standard Godot 4.7.2, found {version}")
    with tempfile.TemporaryDirectory(dir=out) as scratch:
        game = Path(scratch)
        (game / "project.godot").write_text(
            'config_version=5\n[application]\nrun/main_scene="res://addons/yio/stage.tscn"\n'
            '[autoload]\nProbe="*res://probe.gd"\n', encoding="utf-8")
        shutil.copyfile(REPO / "tests/consumer/load_probe.gd", game / "probe.gd")

        def yio(*command):
            return json.loads(subprocess.check_output([cli, "--json", "--root", game, *command]))

        yio("init")
        shutil.copyfile(source, game / "ui/main.html")
        shutil.copyfile(REPO / "examples/showcase/ui/res/fonts/DejaVuSans.ttf", game / "ui/ref.ttf")
        yio("font", "set", "Reference", "ref.ttf", "--default")
        preview = Path(yio("preview", "main")["path"]).as_uri()
        yio("build")
        request = {"scene": "default", "ids": ids, "size": size,
                   "out": (game / "observed.json").as_posix(), "capture": (out / "godot.png").as_posix()}
        if repeat_ms:
            request["repeat_ms"] = repeat_ms
            request["second_capture"] = (out / "godot-later.png").as_posix()
        (game / "request.json").write_text(json.dumps(request), encoding="utf-8")
        run_godot([engine, "--path", game, "--resolution", f"{size[0]}x{size[1]}", "--rendering-method", "gl_compatibility",
                   "--audio-driver", "Dummy", "--quit-after", "240", "--", "res://request.json"], game)
        actual = json.loads((game / "observed.json").read_text(encoding="utf-8"))
        assert actual["loaded"] and not actual["failures"] and set(actual["elements"]) == set(ids)
        rects = {name: actual["elements"][name]["rect"] for name in ids}
        godot = sample(out / "godot.png", rects)
        if repeat_ms:
            godot["later"] = sample(out / "godot-later.png", rects)
        with sync_playwright() as web:
            browser = web.chromium.launch(executable_path=args.browser)
            page = browser.new_page(viewport=dict(zip(("width", "height"), size)), device_scale_factor=1)
            page.goto(preview)
            page.evaluate("document.fonts.ready")
            page.screenshot(path=out / "chromium.png")
            rects = {name: list(page.locator("#" + name).bounding_box().values()) for name in ids}
            chromium = sample(out / "chromium.png", rects)
            if repeat_ms:
                if animation_id:
                    chromium["animationCount"] = page.locator("#" + animation_id).evaluate("e => e.getAnimations().length")
                page.wait_for_timeout(repeat_ms)
                page.screenshot(path=out / "chromium-later.png")
                chromium["later"] = sample(out / "chromium-later.png", rects)
            browser_version = browser.version
            browser.close()
        result = {"sourceSha256": hashlib.sha256((source).read_bytes()).hexdigest(),
                  "cliVersion": yio("version")["cli"], "godotVersion": version, "chromiumVersion": browser_version,
                  "viewport": size, "godot": godot, "chromium": chromium}
        if repeat_ms:
            result["repeatMs"] = repeat_ms
        result["cliSha256"] = hashlib.sha256(cli.read_bytes()).hexdigest()
        (out / "result.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
        print(json.dumps(result))
        return result
