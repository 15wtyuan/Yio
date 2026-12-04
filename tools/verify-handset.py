"""Run the standard Godot museum acceptance suite on a physical ARM64 Android handset."""

import argparse
import subprocess
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def adb_output(adb, serial, *args):
    result = subprocess.run(
        [adb, "-s", serial, *args],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    return result.stdout.strip()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("apk", "desktop", "evidence", "kit"):
        parser.add_argument(name, type=lambda p: Path(p).resolve())
    parser.add_argument("--serial", required=True, help="ADB serial of the connected physical Android device.")
    parser.add_argument("--adb", default="adb")
    parser.add_argument("--browser", help="Path to desktop Chrome/Chromium for reference DOM checks.")
    parser.add_argument("--project", type=Path, default=ROOT / "examples/native-museum")
    parser.add_argument("--package", default="org.yio.museum")
    parser.add_argument("--allow-abi", help="Accept a non-arm64-v8a device ABI if specified explicitly.")
    parser.add_argument("--skip-catalog", action="store_true", help="Skip the 70-page catalog sweep on the handset.")
    args = parser.parse_args()

    abi = adb_output(args.adb, args.serial, "shell", "getprop", "ro.product.cpu.abi")
    expected_abi = args.allow_abi or "arm64-v8a"
    if abi != expected_abi:
        raise SystemExit(f"Expected device ABI {expected_abi}, got {abi} (pass --allow-abi {abi} to override)")

    with zipfile.ZipFile(args.apk) as archive:
        lib_entry = f"lib/{abi}/libyio_godot.so"
        if lib_entry not in archive.namelist():
            raise SystemExit(f"APK {args.apk} does not contain {lib_entry}")

    godot_frames = args.desktop / "godot" if (args.desktop / "godot").is_dir() else args.desktop
    cmd = [
        sys.executable,
        str(ROOT / "tests/consumer/museum_android.py"),
        str(args.apk),
        str(godot_frames),
        str(args.evidence),
        "--adb",
        args.adb,
        "--serial",
        args.serial,
        "--standard",
        "--project",
        str(args.project),
        "--kit",
        str(args.kit),
        "--package",
        args.package,
        "--shader-frames",
        str(godot_frames),
        "--followup",
        "--layout",
        "--compositing",
        "--animation",
        "--keyframes",
        "--gesture-frames",
        str(godot_frames),
        "--dialogs",
        "--scroll-frames",
        str(godot_frames),
        "--engineering",
    ]
    if not args.skip_catalog:
        cmd.append("--catalog")
    if args.browser:
        cmd.extend(["--browser", args.browser])

    subprocess.run(cmd, cwd=ROOT, check=True)
    print(
        "\nHandset museum run finished. To complete manual IME verification on the phone, run:\n"
        f"  python tests/consumer/android_input.py replay <I02.apk> {args.evidence / 'ime-manual'} "
        f"--serial {args.serial} --mode manual --device-class handset"
    )


if __name__ == "__main__":
    main()
