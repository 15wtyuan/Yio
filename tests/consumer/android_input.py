"""Export a standard Godot I02 app or replay editing on one adb device."""

import argparse
import json
import re
import subprocess
import sys
import time
from pathlib import Path

from android_input_export import PACKAGE, export, sha


def until(read, accept, description, timeout=12):
    deadline = time.monotonic() + timeout
    while True:
        value = read()
        if accept(value):
            return value
        if time.monotonic() >= deadline:
            raise AssertionError(f"Timed out waiting for {description}: {value}")
        time.sleep(.15)


class Replay:
    def __init__(self, args):
        self.args = args
        self.adb = [args.adb, "-s", args.serial]
        self.serial = 0
        self.inputs = []
        self.report = dict(steps=[], mode=args.mode, serial=args.serial, command=sys.argv[1:],
                           preeditExpectation=args.preedit if args.mode != "keys" else None,
                           driver={"keys": "adb input text/keyevent (no system candidate)",
                                   "pinyin": "adb touch on Fcitx Pinyin keys and the system candidate strip",
                                   "manual": "operator types, cancels, confirms and erases on the system keyboard"}[args.mode],
                           apkSha256=sha(args.apk), passed=False)

    def command(self, *cmd, data=None, check=True):
        return subprocess.run(self.adb + list(map(str, cmd)), input=data, capture_output=True,
                              check=check, timeout=40)

    def output(self, *cmd):
        return self.command(*cmd).stdout.decode("utf-8", errors="replace").replace("\r\n", "\n").strip()

    def shell(self, *cmd):
        if cmd[0] == "input":
            self.inputs.append(list(cmd[1:]))
        return self.output("shell", *cmd)

    def screen(self, name):
        path = self.args.out / (name + ".png")
        path.write_bytes(self.command("exec-out", "screencap", "-p").stdout)
        return path

    def launch(self, cold=False):
        flags = ("-S",) if cold else ()
        self.shell("am", "start", *flags, "-W", "-a", "android.intent.action.MAIN",
                   "-c", "android.intent.category.LAUNCHER", "-p", PACKAGE)

    def reply(self, timeout=12):
        path = f"{self.folder}/reply{self.serial}.json"
        raw = until(lambda: self.command("exec-out", "run-as", PACKAGE, "cat", path, check=False).stdout,
                    lambda data: data.startswith(b"{"), path, timeout=timeout)
        return json.loads(raw)

    def game(self, op="snapshot", timeout=12, **values):
        self.serial += 1
        path = f"{self.folder}/cmd{self.serial}.json"
        payload = json.dumps(dict(op=op, **values)).encode()
        # The app consumes a sequence number once. A disconnected adb can lose
        # the rename acknowledgement after the complete command became visible.
        for attempt in range(3):
            try:
                self.command("shell", "-T", "run-as", PACKAGE, "tee", path + ".tmp", data=payload)
                self.shell("run-as", PACKAGE, "mv", path + ".tmp", path)
                break
            except subprocess.CalledProcessError:
                if self.command("shell", "run-as", PACKAGE, "test", "-f", path, check=False).returncode == 0:
                    break
                if attempt == 2:
                    raise
                time.sleep(.3)
        return self.reply(timeout)

    def key(self, code):
        self.shell("input", "keyevent", "KEYCODE_" + code)

    def enter(self, field):
        if self.args.mode == "pinyin":
            self.tap(self.layout.point(888, 435))
        elif self.args.mode == "manual":
            input(f"Tap {'Go' if field == 'limited' else 'Return'} on the system keyboard. Press Return here. ")
        else:
            self.key("ENTER")

    def tap(self, point):
        self.shell("input", "tap", *map(round, point))

    def keyboard(self, shown=None, timeout=12):
        def read():
            result = self.command("shell", "dumpsys", "input_method", check=False)
            if result.returncode:
                return dict(shown=None, error=(result.stderr or result.stdout).decode(errors="replace").strip())
            text = result.stdout.decode("utf-8", errors="replace")
            match = re.search(r"\bmInputShown=(true|false)", text)
            selection = re.search(r"mCursorSelStart=(-?\d+) mCursorSelEnd=(-?\d+)", text)
            windows = self.command("shell", "dumpsys", "window", "displays", check=False)
            if windows.returncode:
                return dict(shown=None, error=(windows.stderr or windows.stdout).decode(errors="replace").strip())
            surface = re.search(r"\btype=(?:itype_)?ime\b[^\r\n]*?\bframe=\[(-?\d+),(-?\d+)\]\[(-?\d+),(-?\d+)\]"
                                r"[^\r\n]*?\bvisible=(true|false)", windows.stdout.decode(errors="replace"), re.I)
            return dict(shown=match[1] == "true" if match else None,
                        windowVisible=surface[5] == "true" if surface else None,
                        windowFrame=list(map(int, surface.groups()[:4])) if surface else None,
                        selection=list(map(int, selection.groups())) if selection else None)

        def agrees(state):
            return (state["shown"] is not None and (shown is None or state["shown"] is shown)
                    and state["windowVisible"] in (None, state["shown"]))
        return until(read, agrees, f"system keyboard shown={shown}", timeout=timeout)

    def record(self, name, field, shown=None, screenshot=False, preedit=None):
        previous = None
        def settled(state):
            nonlocal previous
            node = state["fields"][field]
            height = state["keyboardHeight"]
            active = state.get("androidEditorActive")
            offset = state.get("keyboardOffset")
            if active is None or offset is None:
                # Archived APKs exposed only the raw DisplayServer reading.
                active = height > 0
            elif active:
                if height <= 0 or offset[0] != 0 or offset[1] > 0:
                    return False
            elif offset != [0, 0]:
                return False
            if state.get("imeInsetsVisible", active) != active:
                return False
            # Android may leave a small nonzero raw inset after the IME and editor close.
            geometry = (active, height if active else None, offset, node.get("caretTop"), node.get("caretBottom"))
            ready = (shown is None or active == shown) and geometry == previous
            previous = geometry
            return ready and (preedit is None or node["composition"] == preedit)
        state = until(self.game, settled, f"{name}: settled keyboard, caret and preedit")
        active = state.get("androidEditorActive", state["keyboardHeight"] > 0)
        keyboard = self.keyboard(active)
        node = state["fields"][field]
        events = [e for e in state["events"] if e[0] == field]
        row = dict(step=name, field=field, **node, values=[e[2] for e in events if e[1] == "value"],
                   submitted=[e[2] for e in events if e[1] == "submitted"], keyboard=keyboard,
                   displayPreedit=state["displayPreedit"], keyboardHeight=state["keyboardHeight"],
                   screenHeight=state["screenHeight"], androidEditorActive=state.get("androidEditorActive"),
                   imeInsetsVisible=state.get("imeInsetsVisible"),
                   keyboardOffset=state.get("keyboardOffset"),
                   rootScroll=state["rootScroll"], lifecycle=state["lifecycle"], adbInputs=self.inputs)
        self.inputs = []
        if screenshot:
            row["screenshot"] = self.screen(name).name
        self.report["steps"].append(row)
        if shown and row["focus"]:
            assert 0 <= row["caretTop"][1] < row["caretBottom"][1] <= row["screenHeight"] - row["keyboardHeight"] + 1, row
        return row

    def start(self):
        props = {key: self.shell("getprop", "ro." + key) for key in
                 ("product.manufacturer", "product.model", "product.cpu.abi", "build.version.release",
                  "build.version.sdk", "build.fingerprint", "kernel.qemu", "boot.qemu", "hardware")}
        emulator = (self.args.serial.startswith("emulator-") or
                    any(props[k] == "1" for k in ("kernel.qemu", "boot.qemu")))
        ime = self.shell("settings", "get", "secure", "default_input_method")
        ime_package = self.shell("dumpsys", "package", ime.split("/", 1)[0])
        ime_version = re.search(r"^\s*versionName=(.+)$", ime_package, re.MULTILINE)
        self.report.update(device=props, deviceClass=self.args.device_class or
                           ("emulator" if emulator else "unclassified"), ime=ime,
                           imeVersion=ime_version[1].strip() if ime_version else None,
                           enabledImes=self.shell("ime", "list", "-s").splitlines(),
                           size=self.shell("wm", "size"), density=self.shell("wm", "density"))
        self.output("install", "-r", self.args.apk)
        self.launch(cold=True)
        self.pid = until(lambda: self.command("shell", "pidof", PACKAGE, check=False).stdout.strip(),
                         bool, "Godot process").decode()
        def session():
            log = self.output("logcat", "-d", "--pid", self.pid, "-v", "raw", "-s", "godot", "Godot")
            return re.findall(r"YIO_I02_SESSION (i02-[0-9-]+)", log)
        self.folder = "files/" + until(session, bool, "I02 scene", timeout=35)[-1]
        self.reply()

    def wait_candidate(self, name, spelling, visible=True):
        from museum_android_ime import is_candidate
        until(lambda: is_candidate(self.screen(name), spelling), lambda shown: shown == visible,
              f"Fcitx {spelling} candidates visible={visible}")

    def compose(self, name, field):
        if self.args.mode == "manual":
            input(f"On the system Pinyin keyboard type ni and leave candidates visible ({field}). Press Return here. ")
        else:
            self.tap(self.layout.point(673, 371))
            self.wait_candidate(name + "-n", "n")
            self.tap(self.layout.point(720, 235))
            self.wait_candidate(name, "ni")
        return self.record(name, field, True, screenshot=True, preedit="ni" if self.args.preedit == "inline" else "")

    def choose(self, action, field):
        if self.args.mode == "manual":
            input(f"{action} the system candidate {'你' if action == 'Confirm' else 'without inserting text'}. Press Return here. ")
        elif action == "Confirm":
            self.tap(self.layout.point(57, 173))
        else:
            # Erase both composing letters on Fcitx's keyboard, without choosing a word.
            self.tap(self.layout.point(887, 368))
            self.wait_candidate(field + "-cancel-at-n", "n")
            self.tap(self.layout.point(887, 368))
            self.wait_candidate(field + "-cancel", "n", visible=False)

    def edit(self, field, prefix, selected, point):
        self.tap(point)
        base = self.record(field + "-focused", field, True, screenshot=True)
        value = prefix + selected
        end = len(value.encode())
        expect(base, value, end)
        anchor = len(prefix.encode())
        selection = [anchor, end]
        self.game("seed", id=field, value=value, selection=selection)
        base = self.record(field + "-selected", field, True)
        expect(base, value, selection)
        if self.args.mode == "keys":
            # LatinIME may reopen alphabetic words for composition after backspace.
            # Digits keep the injected key case independent of its suggestion dictionary.
            self.shell("input", "text", "7")
            char = "7"
        else:
            if self.args.mode == "pinyin":
                from PIL import Image
                from museum_android_ime import FcitxKeyboard
                with Image.open(self.args.out / (field + "-focused.png")) as frame:
                    self.layout = FcitxKeyboard(frame)
                    assert self.layout.glyph(frame, "pinyin-n.png", (447, 414, 607, 454)), (
                        "Select Pinyin on the Fcitx keyboard; its space key must read Pinyin")
            for action in ("Cancel", "Confirm"):
                before = self.compose(field + "-ni-before-" + action.lower(), field)
                composition = "ni" if self.args.preedit == "inline" else ""
                expect(before, value, selection, base["values"], base["submitted"], composition)
                self.choose(action, field)
                if action == "Cancel":
                    canceled = self.record(field + "-cancel", field, screenshot=True, preedit="")
                    expect(canceled, value, selection, base["values"], base["submitted"])
                    if self.args.mode == "pinyin":
                        from museum_android_ime import is_candidate
                        assert not any(is_candidate(self.args.out / canceled["screenshot"], text)
                                       for text in ("n", "ni")), canceled
                    if not canceled["keyboard"]["shown"]:
                        self.tap(self.game()["fields"][field]["client"])
                        self.keyboard(True)
                        self.game("seed", id=field, value=value, selection=selection)
            char = "你"
        edited = prefix + char
        result = self.record(field + "-inserted", field, True, screenshot=True)
        expect(result, edited, len(edited.encode()), base["values"] + [edited], base["submitted"])
        if self.args.mode == "pinyin":
            self.tap(self.layout.point(887, 368))
        elif self.args.mode == "manual":
            input("Press Backspace on the system keyboard, then Return here. ")
        else:
            self.key("DEL")
        back = self.record(field + "-backspace", field, True, screenshot=self.args.mode == "pinyin")
        if self.args.mode == "pinyin" and back["value"] == edited:
            # Fcitx consumes the first backspace when its next-word suggestions are open.
            from museum_android_ime import has_predictions
            assert has_predictions(self.args.out / result["screenshot"]), back
            assert not has_predictions(self.args.out / back["screenshot"]), back
            expect(back, edited, len(edited.encode()), result["values"], result["submitted"])
            back["step"] += "-dismissed-predictions"
            self.tap(self.layout.point(887, 368))
            back = self.record(field + "-delete-character", field, True, screenshot=True)
        expect(back, prefix, anchor, result["values"] + [prefix], base["submitted"])
        return back

    def exercise(self):
        self.start()
        if self.args.mode == "pinyin":
            if "fcitx" not in self.report["ime"].lower():
                raise ValueError("pinyin requires the Fcitx Android Pinyin 960×540 fixture; use manual for other IMEs")
            from PIL import Image
            with Image.open(self.screen("initial")) as screenshot:
                if screenshot.size != (960, 540):
                    raise ValueError(f"Fcitx fixture requires a 960×540 screenshot, saw {screenshot.size}")
        prefix = "1" if self.args.mode == "keys" else "A"
        state = self.game("seed", id="limited", value=prefix + "旧", selection=[0, 0])
        one = self.edit("limited", prefix, "旧", state["fields"]["limited"]["client"])
        self.enter("limited")
        after = self.record("single-enter", "limited", False)
        expect(after, prefix, len(prefix.encode()), one["values"], one["submitted"] + [prefix])

        prefix = "首行\n尾"
        value = prefix + "😀旧"
        state = self.game("seed", id="sample", value=value, selection=[0, 0])
        self.shell("input", "swipe", *map(round, state["swipeStart"]), *map(round, state["swipeEnd"]), 400)
        scrolled = self.record("touch-scroll", "sample", False)
        assert scrolled["rootScroll"][1] > state["rootScroll"][1], scrolled
        before = self.edit("sample", prefix, "😀旧", self.game()["secondLine"])
        self.enter("sample")
        value = prefix + "\n"
        line = self.record("multi-enter", "sample", True)
        expect(line, value, len(value.encode()), before["values"] + [value], before["submitted"])
        if self.args.mode != "keys":
            pending = self.compose("multi-ni-before-home", "sample")
            composition = "ni" if self.args.preedit == "inline" else ""
            expect(pending, value, len(value.encode()), line["values"], line["submitted"], composition)
        self.key("HOME")
        hidden = self.keyboard(False)
        self.report["background"] = dict(keyboard=hidden, pid=self.shell("pidof", PACKAGE))
        self.launch()
        assert self.shell("pidof", PACKAGE) == self.pid, "Activity process was restarted"
        restored = self.record("multi-resumed", "sample", False, screenshot=True)
        expect(restored, value, len(value.encode()), line["values"], line["submitted"])
        assert restored["lifecycle"][len(line["lifecycle"]):] == ["paused", "resumed"], restored
        self.tap(self.game()["secondLine"])
        reopened = self.record("multi-reopened", "sample", True)
        expect(reopened, value, len(value.encode()) - 1, line["values"], line["submitted"])


def expect(row, value, caret, values=None, submits=None, composition=""):
    selection = caret if isinstance(caret, list) else [caret, caret]
    assert row["focus"] and row["selection"] == selection and row["value"] == value, row
    assert row["composition"] == composition, row
    native = row["keyboard"]["selection"]
    if row["keyboard"]["shown"] and not composition and native and min(native) >= 0:
        # Android exposes UTF-16 indices; the public Yio field exposes UTF-8 byte offsets.
        utf8 = value.encode()
        assert native == [len(utf8[:n].decode().encode("utf-16-le")) // 2 for n in selection], row
    if values is not None:
        assert row["values"] == values and row["submitted"] == submits, row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="op", required=True)
    build = sub.add_parser("export")
    path = lambda p: Path(p).resolve()
    for name in ("kit", "godot", "templates", "out"):
        build.add_argument(name, type=path)
    build.add_argument("--abi", choices=("x86_64", "arm64-v8a"), required=True)
    build.add_argument("--library", type=path, help="Use this matching prebuilt Android library")
    device = sub.add_parser("replay")
    device.add_argument("apk", type=path)
    device.add_argument("out", type=path)
    device.add_argument("--adb", default="adb")
    device.add_argument("--serial", required=True)
    device.add_argument("--mode", required=True, choices=("keys", "pinyin", "manual"),
                        help="adb ASCII key injection, touches on the Fcitx fixture, or human Pinyin actions")
    device.add_argument("--device-class", choices=("handset", "emulator"), help="Classify unrecognized devices")
    device.add_argument("--preedit", choices=("inline", "candidate-bar"), default="inline",
                        help="Require the expected app preedit during system Pinyin composition")
    args = parser.parse_args()
    if args.op == "export":
        export(args)
        return
    args.out.mkdir(exist_ok=True, parents=True)
    run = Replay(args)
    try:
        try:
            run.exercise()
        finally:
            if hasattr(run, "pid"):
                log = run.output("logcat", "-d", "--pid", run.pid, "-s", "godot", "Godot", "AndroidRuntime")
                (args.out / "godot.log").write_text(log, encoding="utf-8")
        errors = [line for line in log.splitlines() if "SCRIPT ERROR:" in line or "FATAL EXCEPTION:" in line]
        if errors:
            raise RuntimeError("\n".join(errors))
        run.report["passed"] = True
    except Exception as error:
        run.report["error"] = str(error)
        if isinstance(error, subprocess.CalledProcessError):
            run.report["adbError"] = (error.stderr or error.stdout or b"").decode(errors="replace").strip()
        run.report["pendingAdbInputs"] = run.inputs
        if hasattr(run, "pid"):
            try:
                run.screen("failure")
                run.report["failureKeyboard"] = run.keyboard(timeout=2)
                if hasattr(run, "folder"):
                    run.report["failureSnapshot"] = run.game(timeout=2)
            except (AssertionError, OSError, subprocess.SubprocessError) as capture_error:
                run.report["captureError"] = str(capture_error)
        raise
    finally:
        (args.out / "result.json").write_text(json.dumps(run.report, ensure_ascii=False, indent=2) + "\n",
                                              encoding="utf-8")


if __name__ == "__main__":
    main()
