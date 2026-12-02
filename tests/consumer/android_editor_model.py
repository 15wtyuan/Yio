"""Replay injected Android Editable snapshots on a headless standard Godot host."""

import argparse
import json
from pathlib import Path
import shutil
import tempfile

from desktop_input_game import install
from godot_capture import run_godot


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("kit", "godot", "out"):
        parser.add_argument(name, type=lambda path: Path(path).resolve())
    args = parser.parse_args()
    args.out.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(prefix="yio-android-editor-model-") as temp:
        game = Path(temp) / "game"
        install(args.kit, game)
        shutil.copy(Path(__file__).with_suffix(".gd"), game / "probe.gd")
        log = run_godot([args.godot, "--headless", "--path", game, "--quit-after", "180"], game)
    if "SCRIPT ERROR:" in log:
        raise RuntimeError(log)
    payload = next((line.removeprefix("YIO_ANDROID_MODEL ") for line in log.splitlines()
                    if line.startswith("YIO_ANDROID_MODEL ")), None)
    if payload is None:
        raise RuntimeError(f"Missing Android model report\n{log}")
    report = json.loads(payload)
    (args.out / "result.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    if not report["passed"]:
        raise AssertionError([step for step in report["steps"] if not step["passed"]])
    print(f"Passed {len(report['steps'])} injected editor snapshots")


if __name__ == "__main__":
    main()
