"""Install the standard plugin in a clean game and compare P04 on two launches and in Chromium."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import uuid
from urllib.request import urlopen

from playwright.sync_api import sync_playwright

from museum import REPO, browser_border_image, check_border_image, run


def run_on_windows_desktop(command, cwd):
    import win32con
    import win32event
    import win32process
    import win32service

    name = "Yio-P04-" + uuid.uuid4().hex
    desktop = win32service.CreateDesktop(name, 0, win32con.DESKTOP_CREATEWINDOW, None)
    try:
        startup = win32process.STARTUPINFO()
        startup.lpDesktop = name
        process, thread, _, _ = win32process.CreateProcess(
            str(command[0]), subprocess.list2cmdline(list(map(str, command))),
            None, None, False, win32con.CREATE_NO_WINDOW, None, str(cwd), startup,
        )
        thread.Close()
        try:
            if win32event.WaitForSingleObject(process, 240_000) == win32event.WAIT_TIMEOUT:
                win32process.TerminateProcess(process, 1)
                raise subprocess.TimeoutExpired(command, 240)
            status = win32process.GetExitCodeProcess(process)
            if status:
                raise subprocess.CalledProcessError(status, command)
        finally:
            process.Close()
    finally:
        desktop.CloseDesktop()


def capture_game(engine, game, directory):
    logfile = directory / "godot.log"
    flags = ["--path", game, "--resolution", "960x640", "--fixed-fps", "60", "--audio-driver", "Dummy",
             "--log-file", logfile, "--quit-after", "300", "--", directory]
    if os.name == "nt":
        # The console wrapper starts another process. Bind the engine itself to the private desktop.
        if engine.name.endswith("_console.exe"):
            engine = engine.with_name(engine.name.removesuffix("_console.exe") + ".exe")
        run_on_windows_desktop([engine, *flags], game.parent)
    elif sys.platform.startswith("linux"):
        run(["xvfb-run", "-a", engine, *flags], game.parent)
    else:
        raise RuntimeError("The capture runner supports Windows and Linux")
    return logfile.read_text(encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("kit", "godot", "evidence"):
        parser.add_argument(name, type=lambda value: Path(value).resolve())
    parser.add_argument("--browser", help="Chromium executable")
    args = parser.parse_args()
    cli = args.kit / ("yio.exe" if os.name == "nt" else "yio")
    with tempfile.TemporaryDirectory(prefix="yio-native-p04-") as scratch:
        game = Path(scratch) / "game"
        shutil.copytree(REPO / "examples/native-p04", game)
        shutil.copytree(REPO / "examples/museum/ui", game / "ui")
        shutil.copyfile(REPO / "tests/consumer/native_p04_probe.gd", game / "probe.gd")
        with (game / "project.godot").open("a", encoding="utf-8") as config:
            config.write('\n[autoload]\nP04Probe="*res://probe.gd"\n')

        def yio(*command):
            return json.loads(run([cli, "--root", game, "--json", *command], scratch))

        yio("init")
        version = yio("version")
        engine = run([args.godot, "--version"], scratch).strip()
        assert engine.startswith("4.7.2.stable.") and "mono" not in engine, engine
        assert not (game / "addons/yio/dotnet").exists()
        assert version["host"] == version["cli"], version
        yio("check")
        yio("build")
        library = game / "yio_resources"
        generation = library / json.loads((library / "active.json").read_bytes())["root"]
        package = generation / "ui/museum.pkg.bin"
        package_hash = hashlib.sha256(package.read_bytes()).hexdigest()
        # This copy exists for older plugins. Both cold launches must work without it.
        (generation / "pages/museum/P04.json").unlink()
        observations = []
        for launch in ("godot", "godot-reopen"):
            directory = args.evidence / launch
            directory.mkdir(parents=True, exist_ok=True)
            log = capture_game(args.godot, game, directory)
            result = next((line.removeprefix("YIO_P04 ") for line in log.splitlines()
                           if line.startswith("YIO_P04 ")), None)
            if result is None:
                raise RuntimeError(log)
            observations.append(json.loads(result))
            check_border_image(observations[-1])
        assert observations[0] == observations[1], observations

        directory = args.evidence / "browser"
        directory.mkdir(parents=True, exist_ok=True)
        base = yio("preview", "--serve", "--port", "0")["url"]
        try:
            with urlopen(base + "/api/workspace.json", timeout=8) as response:
                packages = json.load(response)["packages"]
            museum = next(p for p in packages if p["name"] == "museum")
            home = next(p for p in museum["pages"] if p["name"] == "home")
            with sync_playwright() as web:
                browser = web.chromium.launch(executable_path=args.browser, headless=True)
                page = browser.new_page(viewport={"width": 960, "height": 640})
                page.goto(base + home["url"], wait_until="networkidle")
                observed = browser_border_image(page, directory)
                browser_version = browser.version
                browser.close()
        finally:
            yio("preview", "--stop")
        check_border_image(observed)
        assert observed == observations[0], (observed, observations[0])
        report = {"specimen": "museum/P04", "viewport": [960, 640],
                  "cli": version["cli"], "plugin": version["host"], "package_sha256": package_hash,
                  "godot": {"version": engine, "matching_launches": len(observations), "observed": observations[0]},
                  "chromium": {"version": browser_version, "observed": observed}}
        (args.evidence / "P04.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        print("YIO_NATIVE_P04_OK", args.evidence / "P04.json")


if __name__ == "__main__":
    main()
