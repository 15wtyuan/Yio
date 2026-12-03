"""Export the playable standard museum, then replay E04 and the I02 editor on one selected Android device."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import runpy
import shutil
import subprocess
import sys
import tempfile
import time
from zipfile import ZipFile

from PIL import Image

from android_input import until
from android_input_export import sha
from godot_capture import run_godot
from museum import REPO, run

PACKAGE = "org.yio.behaviormuseum"


def export(args, evidence):
    sdk, java = (Path(os.environ[name]) for name in ("ANDROID_HOME", "JAVA_HOME"))
    exporter = runpy.run_path(str(REPO / "tools/export-android.py"))
    template = args.templates / "android_debug.apk"
    cache = REPO / "target/android-build"
    apk = args.out / "Museum.apk"
    with tempfile.TemporaryDirectory(prefix="yio-standard-museum-") as tmp:
        scratch = Path(tmp)
        game = scratch / "game"
        run([sys.executable, REPO / "examples/native-museum/install.py", args.kit, game], scratch)
        shutil.copy(Path(__file__).with_name("behavior_museum_android.gd"), game / "android_probe.gd")
        project = game / "project.godot"
        config = project.read_text(encoding="utf-8")
        project.write_text(config + '\n[autoload]\nMuseumProbe="*res://android_probe.gd"\n', encoding="utf-8")
        env = os.environ.copy()
        key = exporter["debug_keystore"](cache, java, env)
        exporter["settings"](scratch, sdk, java, key, (REPO / ".godot-version").read_text().strip(), env)
        libs = game / "addons/yio/bin/android"
        library = libs / args.abi / "libyio_godot.so"
        if args.library:
            library.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(args.library, library)
        elif not library.exists():
            exporter["build_native"](sdk, [args.abi], libs, cache, managed=False)
        (game / "export_presets.cfg").write_text(
            '[preset.0]\nname="Museum"\nplatform="Android"\nrunnable=true\nexport_filter="all_resources"\n'
            'include_filter="diagnostic-codes.json"\nexclude_filter=""\n[preset.0.options]\n'
            f'custom_template/debug={json.dumps(template.as_posix())}\npackage/unique_name="{PACKAGE}"\n'
            'gradle_build/use_gradle_build=false\n' + "".join(f"architectures/{abi}={str(args.abi == abi).lower()}\n"
                for abi in ("armeabi-v7a", "arm64-v8a", "x86", "x86_64")), encoding="utf-8")
        flags = [args.godot, "--headless", "--path", game]
        run_godot([*flags, "--import", "--frame-delay", "1000"], scratch, env=env)
        run_godot([*flags, "--export-debug", "Museum", apk, "--log-file", args.out / "export.log"], scratch, env=env)
        with ZipFile(apk) as archive:
            active = json.loads(archive.read("assets/yio_resources/active.json"))
            prefix = "assets/yio_resources/" + active["root"] + "/"
            digest = hashlib.sha256(archive.read(prefix + "ui/museum.pkg.bin")).hexdigest()
            manifest = json.loads(archive.read(prefix + "yio.runtime.json"))
            for face in manifest["fonts"]:
                assert archive.getinfo(prefix + "fonts/" + face["file"]).file_size > 0
            libpath = f"lib/{args.abi}/libyio_godot.so"
            with archive.open(libpath) as entry:
                exporter["verify_native"](entry, args.abi)
            assert sha(library) == hashlib.sha256(archive.read(libpath)).hexdigest()
        evidence.update(package_sha256=digest, apk_sha256=sha(apk), abi=args.abi, library_sha256=sha(library),
                        template_sha256=sha(template), fonts=manifest["fonts"],
                        addon=json.loads((game / "addons/yio/package.json").read_bytes()))
    return apk


def replay(args, apk, evidence):
    adb = [args.adb, "-s", args.serial]

    def output(*cmd):
        return run([*adb, *cmd], REPO).strip()

    def shell(*cmd):
        return output("shell", *cmd)

    def launch(cold=False):
        shell("am", "start", *(["-S"] if cold else []), "-W", "-a", "android.intent.action.MAIN",
              "-c", "android.intent.category.LAUNCHER", "-p", PACKAGE)

    serial = 0

    def snapshot():
        nonlocal serial
        serial += 1
        shell("run-as", PACKAGE, "touch", f"{directory}/req{serial}")
        return json.loads(until(lambda: subprocess.run([*adb, "exec-out", "run-as", PACKAGE, "cat",
                          f"{directory}/reply{serial}.json"], capture_output=True, timeout=8).stdout,
                          lambda raw: raw.startswith(b"{"), "device reading", timeout=20))

    def observe(name, predicate):
        row = until(snapshot, predicate, name, timeout=30)
        path = args.out / (name + ".png")
        path.write_bytes(subprocess.check_output([*adb, "exec-out", "screencap", "-p"], timeout=15))
        evidence["steps"][name] = {**row, "screenshot_sha256": sha(path)}
        return row

    def tap(state, node):
        shell("input", "tap", *map(str, state["centers"][node]))

    def rotate(setting):
        shell("settings", "put", "system", "user_rotation", str(setting))

    def rotated(wide):
        # WindowManager animates a snapshot of the old screen after Godot receives the new size.
        until(snapshot, lambda s: (s["viewport"][0] > s["viewport"][1]) == wide, "Godot rotation")
        time.sleep(1.0)

    def restore(name, value):
        if value == "null":
            shell("settings", "delete", "system", name)
        else:
            shell("settings", "put", "system", name, value)

    saved = {k: shell("settings", "get", "system", k) for k in ("accelerometer_rotation", "user_rotation")}
    output("install", "-r", apk)
    evidence["device"] = {k: shell("getprop", k) for k in ("ro.product.model", "ro.build.version.release", "ro.build.version.sdk", "ro.product.cpu.abi")}
    evidence["ime"] = shell("settings", "get", "secure", "default_input_method")
    evidence["steps"] = {}
    try:
        shell("settings", "put", "system", "accelerometer_rotation", "0")
        rotate(1)
        shell("wm", "dismiss-keyguard")
        launch(cold=True)
        pid = shell("pidof", PACKAGE)

        def sessions():
            return re.findall(r"YIO_MUSEUM_ANDROID (museum-[0-9-]+)", output("logcat", "-d", "--pid", pid, "-v", "raw", "-s", "godot", "Godot"))
        directory = "files/" + until(sessions, bool, "cold launch of museum", timeout=60)[-1]
        landscape = lambda s: s["viewport"][0] > s["viewport"][1]
        home = observe("cold-home", lambda s: s["page"] == "home" and landscape(s))
        assert home["package_sha256"] == evidence["package_sha256"]
        w, h = map(int, home["viewport"])
        x, top, bottom = str(w // 2), str(h // 3), str(9 * h // 10)
        shell("input", "swipe", x, bottom, x, top, "450")
        observe("catalog-scroll", lambda s: s["scroll_y"] > 20)
        for _ in range(5):
            shell("input", "swipe", x, top, x, bottom, "300")
            time.sleep(.3)
            if snapshot()["scroll_y"] <= 1:
                break
        home = observe("catalog-top", lambda s: s["scroll_y"] <= 1)
        tap(home, "group-E")
        group = until(snapshot, lambda s: s["centers"]["open-E04"][1] > 0 and s["centers"]["open-E04"] != home["centers"]["open-E04"], "engineering group")
        tap(group, "open-E04")
        device = observe("device", lambda s: s["page"] == "E04" and s["device"]["package"] == "SHA-256 " + evidence["package_sha256"])
        tap(device, "device-mark")
        marked = observe("marked", lambda s: "标记 1" in s["device"]["life"])
        shell("input", "keyevent", "KEYCODE_HOME")
        time.sleep(1)
        launch()
        resumed = observe("resume", lambda s: s["paused"] > marked["paused"] and s["resumed"] > marked["resumed"])
        assert marked["pid"] == resumed["pid"] and "标记 1" in resumed["device"]["life"]
        rotate(0)
        rotated(False)
        portrait = observe("portrait", lambda s: not landscape(s))
        tap(portrait, "device-refresh")
        observe("portrait-refresh", lambda s: s["device"]["window"] != marked["device"]["window"])
        rotate(1)
        rotated(True)
        device = observe("landscape", landscape)
        tap(device, "open-home")
        home = until(snapshot, lambda s: s["page"] == "home", "catalog return")
        tap(home, "group-I")
        group = until(snapshot, lambda s: s["centers"]["open-I02"][1] > 0 and s["centers"]["open-I02"] != home["centers"]["open-I02"], "input group")
        tap(group, "open-I02")
        editor = observe("editors", lambda s: s["page"] == "I02")
        tap(editor, "limited")
        observe("keyboard", lambda s: s["editor"]["focus"] and s["editor"]["keyboard"] > 0)
        if args.pinyin:
            from museum_android_ime import FcitxKeyboard, is_candidate
            assert "fcitx" in evidence["ime"] and (w, h) == (960, 540)
            keyboard_png = args.out / "keyboard.png"
            def keyboard_layout():
                # The inset can arrive while Android is still animating a blank IME surface.
                keyboard_png.write_bytes(subprocess.check_output([*adb, "exec-out", "screencap", "-p"], timeout=15))
                with Image.open(keyboard_png) as frame:
                    try:
                        return FcitxKeyboard(frame)
                    except AssertionError:
                        return None
            layout = until(keyboard_layout, bool, "visible Fcitx keyboard")
            evidence["steps"]["keyboard"] = {**snapshot(), "screenshot_sha256": sha(keyboard_png)}

            def keycap(x, y):
                shell("input", "tap", *map(str, layout.point(x, y)))

            def candidate(spelling):
                path = args.out / ("pinyin-" + spelling + ".png")
                def visible():
                    path.write_bytes(subprocess.check_output([*adb, "exec-out", "screencap", "-p"], timeout=15))
                    return is_candidate(path, spelling)
                until(visible, bool, spelling + " candidate strip")
                state = snapshot()
                assert state["editor"]["value"] == "" and state["editor"]["changes"] == []
                evidence["steps"]["pinyin-" + spelling] = {**state, "screenshot_sha256": sha(path)}

            keycap(673, 371)
            candidate("n")
            keycap(720, 235)
            candidate("ni")
            keycap(57, 173)
            expected = "你"
        else:
            shell("input", "text", "7")
            expected = "7"
        end = len(expected.encode("utf-8"))
        observe("entered", lambda s: s["editor"]["value"] == expected and s["editor"]["selection"] == [end, end]
                and s["editor"]["changes"] == [expected])
        if args.pinyin:
            keycap(888, 435)
        else:
            shell("input", "keyevent", "KEYCODE_ENTER")
        observe("submitted", lambda s: s["editor"]["submitted"] == [expected])
        evidence["passed"] = True
    finally:
        for key, value in saved.items():
            restore(key, value)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("kit", "godot", "templates", "out"):
        parser.add_argument(name, type=lambda path: Path(path).resolve())
    parser.add_argument("--adb", default="adb")
    parser.add_argument("--serial", required=True)
    parser.add_argument("--abi", choices=("x86_64", "arm64-v8a"), default="x86_64")
    parser.add_argument("--library", type=Path)
    parser.add_argument("--pinyin", action="store_true", help="Touch the 960×540 Fcitx candidate-bar fixture from #48")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    evidence = {"passed": False, "commit": run(["git", "-c", f"safe.directory={REPO.as_posix()}", "rev-parse", "HEAD"], REPO).strip()}
    try:
        apk = export(args, evidence)
        replay(args, apk, evidence)
    finally:
        (args.out / "result.json").write_text(json.dumps(evidence, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
