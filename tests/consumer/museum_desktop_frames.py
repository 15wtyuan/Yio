"""Generate standard Godot desktop reference frames (P04, H03, I06, L05) for Android comparison."""

import argparse
import hashlib
import json
import os
import re
import shutil
import sys
import tempfile
from pathlib import Path
from urllib.request import urlopen

from playwright.sync_api import sync_playwright

from godot_capture import run_godot
from museum import REPO, browser_border_image, check_border_image, run
from museum_shader import browser_states as shader_browser_states, check as check_shader


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("kit", "godot", "out"):
        parser.add_argument(name, type=lambda p: Path(p).resolve())
    parser.add_argument("--browser")
    args = parser.parse_args()
    godot_dir = args.out / "godot"
    browser_dir = args.out / "browser"
    godot_dir.mkdir(parents=True, exist_ok=True)
    browser_dir.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory(prefix="yio-desktop-ref-") as scratch:
        scratch_path = Path(scratch)
        game = scratch_path / "game"
        run([sys.executable, REPO / "examples/native-museum/install.py", args.kit, game], scratch_path)
        shutil.copy2(Path(__file__).with_name("museum_desktop_probe.gd"), game / "desktop_probe.gd")
        project = game / "project.godot"
        project.write_text(
            project.read_text(encoding="utf-8") + '\n[autoload]\nDesktopProbe="*res://desktop_probe.gd"\n',
            encoding="utf-8",
        )
        active = json.loads((game / "yio_resources/active.json").read_bytes())["root"]
        pkg_path = game / "yio_resources" / active / "ui/museum.pkg.bin"
        package_sha256 = hashlib.sha256(pkg_path.read_bytes()).hexdigest()

        logs = run_godot(
            [
                args.godot,
                "--path",
                game,
                "--resolution",
                "960x640",
                "--fixed-fps",
                "60",
                "--audio-driver",
                "Dummy",
                "--log-file",
                args.out / "godot.log",
                "--quit-after",
                "1200",
                "--",
                godot_dir,
            ],
            scratch_path,
        )
        banner = re.search(r"^Godot Engine v(\S+)", logs, re.MULTILINE)
        if not banner or "mono" in banner[1] or "YIO_DESKTOP_FRAMES_OK" not in logs or "ERROR:" in logs:
            raise RuntimeError(logs[-3000:])
        p04 = json.loads((godot_dir / "P04.json").read_bytes())
        h03 = json.loads((godot_dir / "H03.json").read_bytes())
        check_border_image(p04)
        check_shader(h03)

        cli = args.kit / ("yio.exe" if os.name == "nt" else "yio")
        base = json.loads(run([cli, "--root", game, "--json", "preview", "--serve", "--port", "0"], game))["url"]
        try:
            with urlopen(base + "/api/workspace.json", timeout=8) as response:
                museum = next(p for p in json.load(response)["packages"] if p["name"] == "museum")
            home_url = base + next(p["url"] for p in museum["pages"] if p["name"] == "home")
            with sync_playwright() as driver:
                browser = driver.chromium.launch(executable_path=args.browser)
                chromium_version = browser.version
                page = browser.new_page(viewport={"width": 960, "height": 640})
                page.goto(home_url, wait_until="networkidle")
                p04_browser = browser_border_image(page, browser_dir)
                browser.close()
            check_border_image(p04_browser)
            h03_browser = shader_browser_states(base, args.browser, browser_dir)
            check_shader(h03_browser)
        finally:
            run([cli, "--root", game, "--json", "preview", "--stop"], game)

    behavior_out = args.out / "behavior-ref"
    behavior_cmd = [
        sys.executable,
        REPO / "tests/consumer/behavior_museum.py",
        args.kit,
        args.godot,
        behavior_out,
        "--only",
        "I06,L05",
    ]
    if args.browser:
        behavior_cmd.extend(["--browser", args.browser])
    run(behavior_cmd, REPO)
    behavior_report = json.loads((behavior_out / "report.json").read_bytes())
    assert behavior_report["package_sha256"] == package_sha256, (behavior_report["package_sha256"], package_sha256)
    for frame in sorted((behavior_out / "godot").glob("I06-*.png")) + sorted((behavior_out / "godot").glob("L05-*.png")):
        shutil.copy2(frame, godot_dir / frame.name)

    commit = run(["git", "-c", f"safe.directory={REPO.as_posix()}", "rev-parse", "HEAD"], REPO).strip()
    summary = {
        "commit": commit,
        "godot": banner[1],
        "chromium": chromium_version,
        "viewport": [960, 640],
        "packageSha256": package_sha256,
        "P04": {"godot": p04, "browser": p04_browser},
        "H03": {"godot": h03, "browser": h03_browser},
        "behaviorCases": sorted(behavior_report["specimens"].keys()),
        "frames": sorted(p.name for p in godot_dir.glob("*.png")),
    }
    (args.out / "desktop.json").write_text(json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(args.out / "desktop.json")


if __name__ == "__main__":
    main()
