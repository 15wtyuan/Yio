"""Install the museum APK and compare its touch interactions and rendered frames."""

import argparse
import base64
import hashlib
import io
import json
import os
import re
import shutil
import subprocess
import tempfile
import time
import zipfile
from pathlib import Path
from urllib.request import urlopen

from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright

from museum import EXPECTED, REPO, check_border_image, run
from museum_shader import check as check_shader
from museum_android_layout import (
    catalog_checks,
    compositing_checks,
    dialog_checks,
    gesture_checks,
    keyframe_checks,
    layout_checks,
    snap_checks,
    transform_checks,
    transition_checks,
)
from museum_android_ime import pinyin_checks


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("apk", "godot_frames", "evidence"):
        parser.add_argument(name, type=lambda p: Path(p).resolve())
    parser.add_argument("--adb", default="adb")
    parser.add_argument("--serial", required=True)
    parser.add_argument("--browser")
    parser.add_argument("--project", type=Path, default=REPO / "examples/museum")
    parser.add_argument("--kit", type=Path, default=REPO / "target/android-build/kit")
    parser.add_argument("--shader-frames", type=Path, help="Also compare H03 with these desktop Godot frames.")
    parser.add_argument("--layout", action="store_true", help="Measure L04 and swipe both L05 windows.")
    parser.add_argument(
        "--compositing", action="store_true", help="Exercise A04 filter reversal and group opacity."
    )
    parser.add_argument(
        "--animation", action="store_true", help="Exercise A01 transformed hits and A02 transition timing."
    )
    parser.add_argument(
        "--engineering",
        action="store_true",
        help="Run E04 lifecycle/resource checks and E05 device benchmarks.",
    )
    parser.add_argument(
        "--pinyin", action="store_true", help="Touch a configured 960x540 Fcitx Pinyin keyboard on I02."
    )
    parser.add_argument(
        "--gesture-frames",
        type=Path,
        help="Compare I06 Android motion, cancellation and repeated-key readouts with these Godot frames.",
    )
    parser.add_argument(
        "--keyframes", action="store_true", help="Exercise the ten A03 keyframe and event states."
    )
    parser.add_argument("--scroll-frames",type=Path,help="Compare L05 snap offsets, page events and clipped windows with desktop frames.")
    parser.add_argument(
        "--catalog", action="store_true", help="Open every specimen and compare its title with the browser."
    )
    parser.add_argument(
        "--cutout",
        action="store_true",
        help="Compare E04 with a temporary system display cutout on an Android emulator.",
    )
    parser.add_argument(
        "--dialogs", action="store_true", help="Check I07 touch, keyboard, focus trapping and non-modal input."
    )
    args = parser.parse_args()
    args.evidence.mkdir(parents=True, exist_ok=True)
    device = [args.adb, "-s", args.serial]

    def device_command(command, timeout=240):
        for attempt in range(2):
            response = subprocess.run(
                [str(part) for part in device + list(command)], timeout=timeout, capture_output=True
            )
            if response.returncode == 0:
                return response.stdout
            error = response.stderr.decode("utf-8", errors="replace")
            if attempt == 0 and ("cannot connect to daemon" in error or "daemon still not running" in error):
                run([args.adb, "start-server"], REPO)
                continue
            raise RuntimeError(f"adb {command} exited {response.returncode}: {error}")

    def adb(*command):
        return device_command(command).decode("utf-8", errors="replace").strip()

    pids = []

    def cold_start():
        result = adb(
            "shell",
            "am",
            "start",
            "-S",
            "-W",
            "-a",
            "android.intent.action.MAIN",
            "-c",
            "android.intent.category.LAUNCHER",
            "-p",
            "org.yio.museum",
        )
        pids.append(adb("shell", "pidof", "org.yio.museum"))
        return result

    def screen():
        data = device_command(["exec-out", "screencap", "-p"], timeout=12)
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
    print(cold_start())
    home = capture("home", lambda frame: rgb(frame, (5, 5)) == "f0eee6")
    scale = home.width / 960

    def point(x, y):
        return round(x * scale), round(y * scale)

    touches = []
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

                def reveal(id_):
                    b=rect(id_)
                    height=home.height/scale
                    center=b["y"]+b["height"]/2
                    if 1 <= center < height-1:
                        return
                    bottom=center>=height
                    page.locator(".sheet").evaluate("(sheet,bottom)=>{sheet.scrollTop=bottom?sheet.scrollHeight:0}",bottom)
                    start,end=(height*.74,height*.25) if bottom else (height*.25,height*.74)
                    for _ in range(2):
                        adb("shell","input","swipe",*point(800,start),*point(800,end),"200")
                    time.sleep(.2)

                def tap(id_):
                    if id_.startswith("open-") and id_ != "open-home":
                        group = "group-" + id_[5]
                        if page.locator("#" + group).count():
                            tap(group)
                    reveal(id_)
                    b = rect(id_)
                    x, y = point(b["x"] + b["width"] / 2, b["y"] + b["height"] / 2)
                    touches.append({"id":id_,"x":x,"y":y})
                    adb("shell", "input", "tap", x, y)
                    page.locator("#" + id_).click()
                    page.evaluate("document.fonts.ready")
                    if id_.startswith("group-"):
                        sample=point(b["x"]+4,b["y"]+4)
                        capture("filter-"+id_[-1],lambda f:rgb(f,sample)=="285840")
                    elif id_.startswith("open-") and id_ != "open-home":
                        back=rect("open-home")
                        edge=point(back["x"],back["y"])
                        capture("opened-"+id_[5:],lambda f:rgb(f,edge)=="8a9d8c")

                tap("open-S02")
                observed = {}
                for state, expected in EXPECTED.items():
                    if state != "initial":
                        tap("variant" if state == "selected" else "reset")
                    anchors = [point(rect(i)["x"] + 5, rect(i)["y"] + 5) for i in ("a", "b", "c")]
                    frame = capture("S02-" + state, lambda f: [rgb(f, p) for p in anchors] == expected)
                    observed[state] = [rgb(frame, p) for p in anchors]
                    if state == "selected":
                        original_pid = adb("shell","pidof","org.yio.museum")
                        adb("shell","input","keyevent","KEYCODE_HOME")
                        background = adb("shell","dumpsys","activity","activities")
                        assert any("topResumedActivity" in line and "org.yio.museum" not in line
                                   for line in background.splitlines()), "App did not enter background"
                        adb("shell","am","start","-W","-a","android.intent.action.MAIN",
                            "-c","android.intent.category.LAUNCHER","-p","org.yio.museum")
                        assert adb("shell","pidof","org.yio.museum") == original_pid, "App restarted on resume"
                        capture("S02-resumed",lambda im: [rgb(im,p) for p in anchors] == expected)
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
                shader = {}
                if args.shader_frames:
                    tap("open-H03")
                    reference = json.loads((args.shader_frames / "H03.json").read_bytes())
                    masks = {key: rect("mask-" + key) for key in ("a", "b")}
                    corner = masks["a"]
                    adb("shell", "input", "tap", *point(corner["x"]+1, corner["y"]+1))
                    tap("shader-hit-a")
                    tap("shader-hit-b")
                    for state in ("initial", "tinted", "released", "rebound"):
                        if state != "initial":
                            tap("shader-release" if state == "released" else "shader-tint")
                        def colors(frame, box):
                            return [rgb(frame, point(box["x"]+x, box["y"]+y))
                                    for x, y in [(60,40), (24,20), (1,1)]]
                        frame = capture("H03-"+state, lambda f: all(
                            colors(f, box) == reference[state][key] for key, box in masks.items()))
                        row = {key: colors(frame, box) for key, box in masks.items()}
                        readout = rect("shader-hits")
                        area = (int(readout["x"])-3, int(readout["y"])-3,
                                int(readout["x"])+150, int(readout["y"]+readout["height"])+3)
                        def ink(im):
                            mask = im.convert("L").point(lambda v: 255 if v > 145 else 0)
                            if not mask.getbbox():
                                raise AssertionError("Missing H03 hit counts")
                            return mask.crop(mask.getbbox()).resize((100,22), Image.Resampling.NEAREST)
                        ref = ink(Image.open(args.shader_frames / f"H03-{state}.png").crop(area))
                        def glyph_agreement(im):
                            actual = ink(im.crop(tuple(round(v*scale) for v in area)))
                            return sum(a == b for a,b in zip(actual.tobytes(),ref.tobytes())) / 2200
                        frame = capture("H03-"+state,lambda f: all(colors(f, box)==reference[state][key]
                            for key,box in masks.items()) and glyph_agreement(f)>=.95)
                        agreement = glyph_agreement(frame)
                        row.update(hits=reference[state]["hits"], hitGlyphAgreement=agreement)
                        if scale == 1:
                            row["maxChannelDifference"] = {}
                            desktop_frame = Image.open(args.shader_frames / f"H03-{state}.png").convert("RGB")
                            for key, box in masks.items():
                                edge = (
                                    round(box["x"]) - 1,
                                    round(box["y"]) - 1,
                                    round(box["x"] + box["width"]) + 1,
                                    round(box["y"] + box["height"]) + 1,
                                )
                                delta = ImageChops.difference(frame.crop(edge), desktop_frame.crop(edge))
                                worst = max(channel[1] for channel in delta.getextrema())
                                assert worst <= 2, (state, key, edge, worst)
                                row["maxChannelDifference"][key] = worst
                        shader[state] = row
                    check_shader(shader)
                    tap("open-home")
                extra = {}
                if args.layout:
                    extra.update(layout_checks(tap, rect, point, capture, rgb, adb, page, scale, home.size))
                if args.compositing:
                    extra["A04"] = compositing_checks(tap, rect, point, capture, rgb)
                if args.animation:
                    extra["A01"] = transform_checks(tap, reveal, rect, point, capture, page, scale)
                    extra["A02"] = transition_checks(tap, rect, point, capture, rgb, scale)
                if args.keyframes:

                    def play_then_pause():
                        reveal("toggle-live")
                        button = rect("toggle-live")
                        x, y = point(button["x"] + button["width"] / 2, button["y"] + button["height"] / 2)
                        # Capture between taps on the Android clock; adb round trips may exceed a whole iteration.
                        gesture = f"input tap {x} {y}; sleep 0.23; screencap -p; input tap {x} {y}"
                        raw = device_command(["exec-out", gesture])
                        frame = Image.open(io.BytesIO(raw)).convert("RGB")
                        frame.save(args.evidence / "A03-6-line.png")
                        touches.extend([{"id": "toggle-live", "x": x, "y": y} for _ in range(2)])
                        return frame

                    extra["A03"] = keyframe_checks(
                        tap, reveal, rect, point, capture, rgb, page, scale, play_then_pause
                    )
                if args.pinyin:
                    extra["I02"] = pinyin_checks(adb, tap, rect, point, capture, home.size)
                if args.gesture_frames:

                    def hold_right():
                        shot = "screencap -p | base64 -w 0; echo"
                        action = (
                            "input keyevent --duration 1800 KEYCODE_DPAD_RIGHT >/dev/null & "
                            f"sleep 0.18; {shot}; sleep 0.55; {shot}; wait; sleep 0.15; {shot}"
                        )
                        encoded = device_command(["exec-out", action]).splitlines()
                        assert len(encoded) == 3, "Expected held, repeated, and released Android frames"
                        frames = [
                            Image.open(io.BytesIO(base64.b64decode(data, validate=True))).convert("RGB")
                            for data in encoded
                        ]
                        for i, frame in enumerate(frames, 10):
                            frame.save(args.evidence / f"I06-{i}.png")
                        return frames

                    extra["I06"] = gesture_checks(
                        tap, rect, point, capture, rgb, adb, scale, args.gesture_frames, hold_right
                    )
                if args.catalog:
                    extra["catalog"] = catalog_checks(tap, point, capture, page, scale, args.project)
                if args.dialogs:
                    extra["I07"] = dialog_checks(tap, rect, point, capture, rgb, adb, page, scale)
                if args.scroll_frames:
                    extra["L05-snap"] = snap_checks(
                        tap, rect, point, capture, rgb, adb, page, scale, args.scroll_frames
                    )
                if args.cutout:
                    package = "com.android.internal.display.cutout.emulation.tall"
                    overlays = adb("shell", "cmd", "overlay", "list")
                    assert adb("shell", "getprop", "ro.kernel.qemu") == "1", (
                        "Use an emulator for the cutout fixture"
                    )
                    assert "[ ] " + package in overlays and not re.search(
                        r"\[x\] .*display\.cutout\.emulation", overlays
                    )

                    def restart_reference():
                        cold_start()
                        page.evaluate("sessionStorage.clear()")
                        page.goto(base + url, wait_until="networkidle")
                        home_tab = page.locator("#group-S").bounding_box()
                        return point(home_tab["x"] + 4, home_tab["y"] + 4)

                    try:
                        adb("shell", "cmd", "overlay", "enable", "--user", "current", package)
                        tab_point = restart_reference()
                        capture("cutout-home", lambda frame: rgb(frame, tab_point) == "dfe4d8")
                        tap("open-E04")
                        pid = adb("shell", "pidof", "org.yio.museum")
                        readouts = adb("logcat", "-d", "-v", "raw", "--pid", pid, "-s", "godot", "Godot")
                        result = json.loads(readouts.split("MUSEUM_DEVICE ")[-1].splitlines()[0])
                        display = adb("shell", "dumpsys", "display")
                        match = re.search(
                            r'DisplayDeviceInfo\{"Built-in Screen".*?cutout DisplayCutout\{insets=Rect\((\d+), (\d+) - (\d+), (\d+)\)',
                            display,
                        )
                        assert match, "Expected Android display cutout insets"
                        left, top, right, bottom = map(int, match.groups())
                        w, h = home.size
                        assert result["viewport"] == [w, h] and (left or top or right or bottom), result
                        assert result["safeRect"] == [left, top, w - left - right, h - top - bottom], result
                        screen().save(args.evidence / "E04-cutout.png")
                        extra["cutout"] = {
                            "systemInsets": [left, top, right, bottom],
                            "viewport": result["viewport"],
                            "safeRect": result["safeRect"],
                        }
                        tap("open-home")
                        tap("open-L04")
                        box = rect("safe-box")
                        if box["y"] + box["height"] > h / scale:
                            reveal("reset")
                            box = rect("safe-box")
                        top_left = point(box["x"], box["y"])
                        end = point(box["x"] + box["width"], box["y"] + box["height"])
                        outer = (*top_left, *end)
                        green = (128, 182, 160)

                        def inner_area(frame):
                            pixels = frame.crop(outer)
                            mask = Image.frombytes(
                                "L",
                                pixels.size,
                                bytes(255 if color == green else 0 for color in pixels.getdata()),
                            )
                            return mask.getbbox()

                        expected = (left, top, end[0] - top_left[0] - right, end[1] - top_left[1] - bottom)
                        cutout_frame = capture("L04-cutout-insets", lambda frame: inner_area(frame) == expected)
                        extra["cutout"]["outerBox"] = list(outer)
                        extra["cutout"]["paintedInner"] = list(inner_area(cutout_frame))
                        tap("open-home")
                    finally:
                        adb("shell", "cmd", "overlay", "disable", "--user", "current", package)
                        time.sleep(0.8)
                        tab_point = restart_reference()
                        capture("cutout-restored", lambda frame: rgb(frame, tab_point) == "dfe4d8")
                if args.engineering:
                    pid = adb("shell", "pidof", "org.yio.museum")

                    def reading(prefix, matches, timeout=12):
                        deadline = time.monotonic() + timeout
                        while time.monotonic() < deadline:
                            lines = adb(
                                "logcat", "-d", "-v", "raw", "--pid", pid, "-s", "godot", "Godot"
                            ).splitlines()
                            for line in reversed(lines):
                                if prefix in line:
                                    data = json.loads(line.split(prefix, 1)[1])
                                    if matches(data):
                                        return data
                            time.sleep(0.3)
                        raise AssertionError("Device readout timed out: " + prefix)

                    tap("open-E04")
                    tap("device-mark")
                    before = reading("MUSEUM_DEVICE ", lambda row: row["marker"] == 1)
                    with zipfile.ZipFile(args.apk) as apk:
                        generation = json.loads(apk.read("assets/yio_resources/active.json"))["root"]
                        content = apk.read(f"assets/yio_resources/{generation}/ui/museum.pkg.bin")
                    assert before["packageSha256"] == hashlib.sha256(content).hexdigest()
                    assert before["packageFormat"] == int.from_bytes(content[4:8], "little")
                    assert before["abi"] == adb("shell", "getprop", "ro.product.cpu.abi")
                    adb("shell", "input", "keyevent", "KEYCODE_HOME")
                    reading("MUSEUM_DEVICE ", lambda row: row["backgroundCount"] > before["backgroundCount"])
                    adb(
                        "shell",
                        "am",
                        "start",
                        "-W",
                        "-a",
                        "android.intent.action.MAIN",
                        "-c",
                        "android.intent.category.LAUNCHER",
                        "-p",
                        "org.yio.museum",
                    )
                    after = reading("MUSEUM_DEVICE ", lambda row: row["resumeCount"] > before["resumeCount"])
                    assert after["marker"] == 1 and after["backgroundCount"] > before["backgroundCount"]
                    back = rect("open-home")
                    capture(
                        "E04-resumed",
                        lambda frame: (
                            rgb(frame, point(back["x"], back["y"])) == "8a9d8c"
                            and rgb(frame, (5, 5)) == "f0eee6"
                        ),
                    )
                    extra["E04"] = {"before": before, "resumed": after}
                    tap("open-home")
                    tap("open-E05")
                    start = rect("start-profile")
                    adb(
                        "shell",
                        "input",
                        "tap",
                        *point(start["x"] + start["width"] / 2, start["y"] + start["height"] / 2),
                    )
                    deadline = time.monotonic() + 180
                    while "MUSEUM_PROFILE " not in adb(
                        "logcat", "-d", "-v", "raw", "--pid", pid, "-s", "godot", "Godot"
                    ):
                        if time.monotonic() >= deadline:
                            raise AssertionError("Device benchmark did not finish")
                        time.sleep(0.4)
                    # Debug APKs expose the 360 samples saved by the museum in their own sandbox.
                    installed = adb("shell", "dumpsys", "package", "org.yio.museum")
                    flags = re.search(r"(?m)^\s+flags=\[([^\]]*)\]", installed)[1].split()
                    if "DEBUGGABLE" in flags:
                        raw = adb("shell", "run-as", "org.yio.museum", "cat", "files/m2-profile.json")
                        record = json.loads(raw)
                        (args.evidence / "E05-raw.json").write_text(raw + "\n", encoding="utf-8")
                        profile = {
                            "before": record["Before"]["Nodes"],
                            "after": record["After"]["Nodes"],
                            "remaining": record["After"]["WorldBindings"],
                            "workloads": [
                                {
                                    **{k: row[k] for k in ("Workload", "P50", "P95", "P99")},
                                    "nodes": row["Active"]["Nodes"],
                                    "world": row["Active"]["WorldBindings"],
                                    "frames": len(row["FramesMs"]),
                                }
                                for row in record["Workloads"]
                            ],
                        }
                    else:
                        profile = reading("MUSEUM_PROFILE ", lambda row: len(row["workloads"]) == 3)
                        sample_rows = []
                        for workload in profile["workloads"]:
                            name = workload["Workload"]
                            samples = reading("MUSEUM_PROFILE_TIMING ", lambda row: row["Workload"] == name)
                            frames = []
                            for offset in range(0, 120, 30):
                                chunk = reading(
                                    "MUSEUM_PROFILE_SAMPLES ",
                                    lambda row: row["Workload"] == name and row["offset"] == offset,
                                )
                                assert len(chunk["samples"]) == 30, chunk
                                frames.extend(chunk["samples"])
                            samples["FramesMs"] = frames
                            sample_rows.append(samples)
                            ordered = sorted(samples["FramesMs"])
                            assert len(ordered) == 120 and [ordered[i] for i in (59, 113, 118)] == [
                                samples[k] for k in ("P50", "P95", "P99")
                            ]
                        (args.evidence / "E05-raw.json").write_text(
                            json.dumps(sample_rows, indent=2) + "\n", encoding="utf-8"
                        )
                    assert profile["after"] == profile["before"] and profile["remaining"] == 0
                    assert profile["workloads"][0]["world"] == 500
                    assert all(
                        row["frames"] == 120 and row["P50"] <= row["P95"] <= row["P99"]
                        for row in profile["workloads"]
                    )
                    extra["E05"] = profile
                    screen().save(args.evidence / "E05-profile.png")
                    tap("open-home")
                browser.close()
        finally:
            (args.evidence / "touches.json").write_text(json.dumps(touches, indent=2) + "\n", encoding="utf-8")
            yio("preview", "--stop")
    logs = "\n".join(
        adb("logcat", "-d", "--pid", pid, "-s", "godot", "Godot", "AndroidRuntime")
        for pid in dict.fromkeys(pids)
    )
    (args.evidence / "godot.log").write_text(logs, encoding="utf-8")
    if "OnGodotMainLoopStarted" not in logs or "ERROR:" in logs or "FATAL EXCEPTION" in logs:
        raise AssertionError("Android runtime errors, see godot.log")
    installed = adb("shell", "dumpsys", "package", "org.yio.museum")
    version_code, min_sdk, target_sdk = re.search(
        r"versionCode=(\d+) minSdk=(\d+) targetSdk=(\d+)", installed
    ).groups()
    version_name = re.search(r"versionName=([^\s]+)", installed)[1]
    flags = re.search(r"(?m)^\s+flags=\[([^\]]*)\]", installed)[1].split()
    gpu = next(
        (line.partition("Using Device: ")[2] for line in logs.splitlines() if "Using Device: " in line), ""
    )
    is_emulator = (
        adb("shell", "getprop", "ro.kernel.qemu") == "1" or adb("shell", "getprop", "ro.boot.qemu") == "1"
    )
    with args.apk.open("rb") as file:
        report = {
            "apkSha256": hashlib.file_digest(file, "sha256").hexdigest(),
            "package": {
                "name": "org.yio.museum",
                "versionName": version_name,
                "versionCode": int(version_code),
                "minSdk": int(min_sdk),
                "targetSdk": int(target_sdk),
                "debuggable": "DEBUGGABLE" in flags,
            },
            "model": adb("shell", "getprop", "ro.product.model"),
            "emulator": is_emulator,
            "androidRelease": adb("shell", "getprop", "ro.build.version.release"),
            "gpu": gpu,
            "kernelPageBytes": int(adb("shell", "getconf", "PAGE_SIZE")),
            "api": adb("shell", "getprop", "ro.build.version.sdk"),
            "abi": adb("shell", "getprop", "ro.product.cpu.abi"),
            "viewport": list(home.size),
            "S02": observed,
            "P04": p04,
            "resumedSelection": observed["selected"],
            **extra,
        }
        if shader:
            report["H03"] = shader
    (args.evidence / "android.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report, ensure_ascii=False))


if __name__ == "__main__":
    main()
