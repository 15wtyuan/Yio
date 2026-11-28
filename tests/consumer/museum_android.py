"""Exercise S02 and P04 through adb touches on the installed APK."""

import argparse
import hashlib
import io
import json
import os
import shutil
import subprocess
import tempfile
import time
from pathlib import Path
from urllib.request import urlopen

from PIL import Image
from playwright.sync_api import sync_playwright

from museum import EXPECTED, REPO, check_border_image, run


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("apk", "godot_frames", "evidence"):
        parser.add_argument(name, type=lambda p: Path(p).resolve())
    parser.add_argument("--adb", default="adb")
    parser.add_argument("--serial", required=True)
    parser.add_argument("--browser")
    parser.add_argument("--project", type=Path, default=REPO / "examples/museum")
    parser.add_argument("--kit", type=Path, default=REPO / "target/android-build/kit")
    args = parser.parse_args()
    args.evidence.mkdir(parents=True, exist_ok=True)
    device = [args.adb, "-s", args.serial]

    def adb(*command):
        return run(device + list(command), REPO).strip()

    def screen():
        data = subprocess.check_output(device + ["exec-out", "screencap", "-p"], timeout=12)
        return Image.open(io.BytesIO(data)).convert("RGB")

    def rgb(frame, point):
        return bytes(frame.getpixel(point)).hex()

    def capture(name, matches):
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline:
            frame = screen()
            if matches(frame):
                frame.save(args.evidence / f"{name}.png")
                return frame
            time.sleep(.15)
        frame.save(args.evidence / f"{name}-failure.png")
        raise AssertionError(f"Android frame did not reach {name}")

    print(adb("install", "-r", args.apk))
    print(adb("shell", "am", "start", "-S", "-W", "-a", "android.intent.action.MAIN",
              "-c", "android.intent.category.LAUNCHER", "-p", "org.yio.museum"))
    home = capture("home", lambda frame: rgb(frame, (5, 5)) == "f0eee6")
    scale = home.width / 960

    def point(x, y):
        return round(x * scale), round(y * scale)

    with tempfile.TemporaryDirectory(prefix="museum-android-reference-") as scratch:
        game = Path(scratch) / "museum"
        shutil.copytree(args.project, game)
        cli = args.kit.resolve() / ("yio.exe" if os.name == "nt" else "yio")

        def yio(*command):
            return json.loads(run([cli, "--json", "--root", game, *command], game))

        yio("init", "--dotnet")
        yio("build")
        base = yio("preview", "--serve", "--port", "0")["url"]
        try:
            with urlopen(base + "/api/workspace.json", timeout=6) as reply:
                museum = next(p for p in json.load(reply)["packages"] if p["name"] == "museum")
            url = next(p["url"] for p in museum["pages"] if p["name"] == "home")
            with sync_playwright() as web:
                browser = web.chromium.launch(executable_path=args.browser)
                page = browser.new_page(viewport={"width": 960, "height": round(home.height / scale)})
                page.goto(base + url, wait_until="networkidle")

                def rect(id_):
                    return page.locator("#" + id_).bounding_box()

                def tap(id_):
                    b = rect(id_)
                    x, y = point(b["x"] + b["width"] / 2, b["y"] + b["height"] / 2)
                    adb("shell", "input", "tap", x, y)
                    page.locator("#" + id_).click()
                    page.evaluate("document.fonts.ready")

                tap("open-S02")
                observed = {}
                for state, expected in EXPECTED.items():
                    if state != "initial":
                        tap("variant" if state == "selected" else "reset")
                    anchors = [point(rect(i)["x"] + 5, rect(i)["y"] + 5) for i in ("a", "b", "c")]
                    frame = capture("S02-" + state, lambda f: [rgb(f, p) for p in anchors] == expected)
                    observed[state] = [rgb(frame, p) for p in anchors]
                tap("open-home")
                tap("open-P04")
                desktop = json.loads((args.godot_frames / "P04.json").read_bytes())
                check_border_image(desktop)
                p04 = {}
                for state in ("initial", "wide", "tall", "filled", "empty", "reset"):
                    if state != "initial":
                        tap("reset" if state == "reset" else "toggle-" + ("filled" if state == "empty" else state))
                    tap("count")
                    b = rect("sample")
                    w, h = desktop[state]["size"]
                    offsets = [(2, 2), (w-2, 2), (2, h-2), (w-2, h-2), (10, 24)]
                    anchors = [point(b["x"] + x, b["y"] + y) for x, y in offsets]
                    # Compare the actual number glyph with the desktop frame after the same click.
                    readout = rect("readout")
                    x, y = int(readout["x"]), int(readout["y"])
                    region = (x-3, y-3, x+int(readout["width"])+3, y+int(readout["height"])+3)
                    def glyph(im):
                        mask = im.convert("L").point(lambda p: 255 if p > 215 else 0)
                        box = mask.getbbox()
                        return mask.crop(box).resize((16, 20), Image.Resampling.NEAREST) if box else None
                    reference = glyph(Image.open(args.godot_frames / f"P04-{state}.png").crop(region))
                    def matches(f):
                        if [rgb(f, p) for p in anchors] != desktop[state]["colors"]:
                            return False
                        number = glyph(f.crop(tuple(round(v*scale) for v in region)))
                        return number is not None and reference is not None and sum(
                            a == b for a, b in zip(number.tobytes(), reference.tobytes())) / 320 >= .90
                    frame = capture("P04-" + state, matches)
                    p04[state] = {"colors": [rgb(frame, p) for p in anchors], "counterGlyph": desktop[state]["count"]}
                tap("open-home")
                browser.close()
        finally:
            yio("preview", "--stop")
    pid = adb("shell", "pidof", "org.yio.museum")
    logs = adb("logcat", "-d", "--pid", pid, "-s", "godot", "Godot", "AndroidRuntime")
    (args.evidence / "godot.log").write_text(logs, encoding="utf-8")
    if "OnGodotMainLoopStarted" not in logs or "ERROR:" in logs or "FATAL EXCEPTION" in logs:
        raise AssertionError("Android runtime errors, see godot.log")
    with args.apk.open("rb") as file:
        report = {"apkSha256": hashlib.file_digest(file, "sha256").hexdigest(),
                  "model": adb("shell", "getprop", "ro.product.model"),
                  "emulator": adb("shell", "getprop", "ro.kernel.qemu") == "1",
                  "api": adb("shell", "getprop", "ro.build.version.sdk"),
                  "abi": adb("shell", "getprop", "ro.product.cpu.abi"), "viewport": list(home.size),
                  "S02": observed, "P04": p04}
    (args.evidence / "android.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report, ensure_ascii=False))


if __name__ == "__main__":
    main()
