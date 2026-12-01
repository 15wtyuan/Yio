"""Exercise the system Pinyin engine in an isolated Xvfb / D-Bus session."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import time

from desktop_input_game import install
from godot_capture import run_godot


def output(*args):
    return subprocess.check_output(args, text=True, timeout=10).strip()


class Probe:
    def __init__(self, folder, game, records):
        self.folder = folder
        self.game = game
        self.records = records
        self.serial = 0
        self.window = str(self.reply()["hwnd"])
        output("xdotool", "windowactivate", "--sync", self.window)

    def reply(self):
        file = self.folder / f"reply{self.serial}.json"
        until = time.monotonic() + 12
        while not file.exists():
            if self.game.done():
                raise RuntimeError(f"Game closed before reply {self.serial}: {self.game.result()}")
            if time.monotonic() > until:
                raise TimeoutError(f"Waiting for {file}")
            time.sleep(.03)
        return json.loads(file.read_text(encoding="utf-8"))

    def command(self, op="snapshot", **values):
        self.serial += 1
        path = self.folder / f"cmd{self.serial}.json"
        temp = path.with_suffix(".tmp")
        temp.write_text(json.dumps(dict(op=op, **values)), encoding="utf-8")
        temp.replace(path)
        return self.reply()

    def measure(self, field, action):
        state = self.command()
        record = dict(field=field, action=action, **state["fields"][field],
                      displayPreedit=state["displayPreedit"], platform=state["platform"])
        record["xInputFocus"] = output("xdotool", "getwindowfocus", "-f")
        record["gameWindow"] = self.window
        children = output("xwininfo", "-tree", "-id", self.window)
        record["xChildWindows"] = {}
        for xid in re.findall(r"^\s+(0x[0-9a-f]+) ", children, re.MULTILINE):
            attrs = output("xwininfo", "-stats", "-id", xid)
            record["xChildWindows"][xid] = re.search(r"Map State: (\w+)", attrs)[1]
        for signal in ("value", "submitted"):
            record[signal + "Events"] = [e[2] for e in state["events"] if e[:2] == [field, signal]]
        self.records.append(record)
        return record

    def native_reference(self):
        output("xdotool", "mousemove", "--window", self.window, "40", "24", "click", "1")
        state = self.command()
        assert state["platform"]["referenceFocus"], state
        output("fcitx5-remote", "-s", "pinyin")
        output("fcitx5-remote", "-o")
        output("xdotool", "key", "--delay", "120", "n", "i")
        self.measure("limited", "reference LineEdit n i")
        output("xdotool", "key", "space")
        self.measure("limited", "reference LineEdit space")

    def exercise(self, field, selected, suffix):
        x, y = self.command()["fields"][field]["client"]
        output("xdotool", "mousemove", "--window", self.window, str(round(x)), str(round(y)), "click", "1")
        assert self.measure(field, "click")["focus"], field
        output("fcitx5-remote", "-s", "pinyin")
        output("fcitx5-remote", "-o")
        assert output("fcitx5-remote", "-n") == "pinyin"
        print(output("xwininfo", "-tree", "-id", self.window), flush=True)
        original = "A" + selected + suffix
        selection = [1, 1 + len(selected.encode())]
        self.command("seed", id=field, value=original, selection=selection)
        base = self.measure(field, "seed")
        assert base["selection"] == selection and base["value"] == original, base
        for key in ("Escape", "space"):
            output("xdotool", "key", "--delay", "120", "n", "i")
            before = self.measure(field, f"n i before {key}")
            assert before["composition"] and before["composition"] == before["displayPreedit"], before
            for prop in ("value", "selection", "focus", "valueEvents", "submittedEvents"):
                assert before[prop] == base[prop], before
            output("xdotool", "key", key)
            after = self.measure(field, key)
            assert after["focus"] and not after["composition"] and not after["displayPreedit"], after
            assert after["submittedEvents"] == base["submittedEvents"], after
            if key == "Escape":
                for prop in ("value", "selection", "valueEvents"):
                    assert after[prop] == base[prop], after
            else:
                candidate = after["value"][1:2]
                assert candidate and "\u3400" <= candidate <= "\u9fff", after
                value = "A" + candidate + suffix
                end = len(("A" + candidate).encode())
                assert after["value"] == value and after["selection"] == [end, end], after
                assert after["valueEvents"] == base["valueEvents"] + [value], after


def run(kit, godot, evidence):
    evidence.mkdir(exist_ok=True, parents=True)
    report = dict(provider="Fcitx 5 Pinyin over XIM", input="xdotool XTEST n i, Escape / space",
                  godot=output(godot, "--headless", "--version"), fcitx=output("fcitx5", "-v"),
                  observations=[])
    try:
        with tempfile.TemporaryDirectory() as tmp, ThreadPoolExecutor(max_workers=1) as pool:
            root = Path(tmp)
            game = root / "game"
            install(kit, game)
            (game / "probe.gd").rename(game / "input_probe.gd")
            shutil.copy(Path(__file__).with_name("desktop_ime_probe.gd"), game / "probe.gd")
            args = [godot, "--display-driver", "x11", "--audio-driver", "Dummy", "--verbose",
                    "--path", game, "--log-file", evidence / "godot.log", "--", root]
            process = pool.submit(run_godot, args, root, timeout=65)
            probe = Probe(root, process, report["observations"])
            try:
                probe.native_reference()
                probe.exercise("limited", "旧", "")
                probe.exercise("sample", "中\né", "\nB")
            finally:
                probe.command("quit")
            log = process.result()
            assert "SCRIPT ERROR:" not in log and "ERROR:" not in log, log
        report["passed"] = True
    finally:
        (evidence / "system-ime.json").write_text(
            json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kit", type=Path)
    parser.add_argument("godot", type=Path)
    parser.add_argument("evidence", type=Path)
    args = parser.parse_args()
    run(args.kit.resolve(), args.godot.resolve(), args.evidence.resolve())
