"""Drive standard Godot on a private Windows desktop. I02 writes its selected sample text to the system clipboard."""

import argparse
import ctypes
from ctypes import wintypes
import json
from pathlib import Path
import subprocess
import tempfile
import time

import win32api
import win32con
import win32event
import win32gui
import win32process

from desktop_input_game import install
from godot_capture import run_godot


def point_param(point):
    return (round(point[0]) & 0xffff) | ((round(point[1]) & 0xffff) << 16)


class Replay:
    def __init__(self, folder, report, desktop, pid, process):
        self.folder = folder
        self.report = report
        self.process = process
        self.serial = 0
        self.recorded_events = 0
        self.state = {}
        self.hwnd = self.reply("startup")["hwnd"]
        assert self.hwnd in desktop.EnumDesktopWindows() and win32gui.IsWindowVisible(self.hwnd)
        self.thread, owner = win32process.GetWindowThreadProcessId(self.hwnd)
        assert owner == pid
        # Activate only the target thread's window on the launcher's private desktop.
        caller = win32api.GetCurrentThreadId()
        win32process.AttachThreadInput(caller, self.thread, True)
        try:
            win32gui.SetActiveWindow(self.hwnd)
            win32gui.SetFocus(self.hwnd)
        finally:
            win32process.AttachThreadInput(caller, self.thread, False)

    def reply(self, operation):
        path = self.folder / f"reply{self.serial}.json"
        deadline = time.monotonic() + 18
        exited = False
        while True:
            try:
                contents = path.read_text(encoding="utf-8")
            except (FileNotFoundError, PermissionError):
                contents = ""
            if contents:
                return json.loads(contents)
            if exited:
                code = win32process.GetExitCodeProcess(self.process)
                raise RuntimeError(f"Game exited with code {code} before replying to {operation} ({self.serial})")
            if time.monotonic() > deadline:
                raise TimeoutError(f"Timed out waiting for {operation} ({self.serial})")
            exited = win32event.WaitForSingleObject(self.process, 30) != win32event.WAIT_TIMEOUT

    def command(self, op="snapshot", **fields):
        self.serial += 1
        path = self.folder / f"cmd{self.serial}.json"
        tmp = path.with_suffix(".tmp")
        tmp.write_text(json.dumps(dict(op=op, **fields)), encoding="utf-8")
        tmp.replace(path)
        self.state = self.reply(op)
        if op == "load":
            self.recorded_events = 0
        return self.state

    def record(self, name):
        self.command()
        events = self.state["events"]
        counts = {}
        for receiver, signal, *_ in events:
            bucket = counts.setdefault(receiver, {})
            bucket[signal] = bucket.get(signal, 0) + 1
        self.report[name] = dict(self.state, events=events[self.recorded_events:], eventCounts=counts)
        self.recorded_events = len(events)
        return self.state["fields"]

    def mouse(self, kind, pos, flags=0):
        win32gui.PostMessage(self.hwnd, kind, flags, point_param(pos))
        time.sleep(.07)

    def click(self, field):
        state = self.command()
        first = len(state["events"])
        point = state["fields"][field]["client"]
        self.mouse(win32con.WM_MOUSEMOVE, point)
        self.mouse(win32con.WM_LBUTTONDOWN, point, win32con.MK_LBUTTON)
        self.mouse(win32con.WM_LBUTTONUP, point)
        return first

    def click_text_field(self, field):
        # A file command can reach Godot before its queued window messages.
        first = self.click(field)
        deadline = time.monotonic() + 5
        while True:
            state = self.command()
            events = state["events"][first:]
            if any(e[:3] == ["root", "click", field] and e[4:] == [-1, 0] for e in events):
                assert state["fields"][field]["focus"], (field, state["fields"], events)
                return
            if time.monotonic() >= deadline:
                raise TimeoutError(f"No new left click reached {field}: {events}")

    def seed_text(self, field, value, selection):
        actual = self.command("seed", id=field, value=value, selection=selection)["fields"][field]
        assert (actual["value"], actual["selection"], actual["focus"]) == (value, selection, True), (field, actual)

    def post_key(self, vk, down):
        scan = win32api.MapVirtualKey(vk, 0) << 16
        win32gui.PostMessage(self.hwnd, win32con.WM_KEYDOWN if down else win32con.WM_KEYUP,
                             vk, scan | (1 if down else 0xc0000001))
        time.sleep(.06)

    def key(self, vk):
        self.post_key(vk, True)
        self.post_key(vk, False)

    def modified_key(self, field, modifier, vk, code):
        # Posted modifiers do not update queue state. Keep it set until Godot consumes key-up.
        first = len(self.command()["events"])
        left, mask = {win32con.VK_CONTROL: (win32con.VK_LCONTROL, 2),
                      win32con.VK_SHIFT: (win32con.VK_LSHIFT, 1)}[modifier]
        caller = win32api.GetCurrentThreadId()
        win32process.AttachThreadInput(caller, self.thread, True)
        user32 = ctypes.windll.user32
        saved = (ctypes.c_ubyte * 256)()
        try:
            if not user32.GetKeyboardState(saved):
                raise ctypes.WinError()
            keys = type(saved).from_buffer_copy(saved)
            keys[modifier] = keys[left] = 0x80
            if not user32.SetKeyboardState(keys):
                raise ctypes.WinError()
            try:
                self.post_key(modifier, True)
                self.key(vk)
                deadline = time.monotonic() + 5
                while True:
                    events = self.command()["events"][first:]
                    matching = [e for e in events if e[:2] == [field, "key"] and e[3] == code]
                    if any(not e[2] for e in matching):
                        assert all(e[4] & mask for e in matching), (field, vk, modifier, matching)
                        break
                    if time.monotonic() >= deadline:
                        raise TimeoutError(f"No key-up for {vk} on {field}: {events}")
            finally:
                try:
                    self.post_key(modifier, False)
                finally:
                    if not user32.SetKeyboardState(saved):
                        raise ctypes.WinError()
        finally:
            win32process.AttachThreadInput(caller, self.thread, False)

    def changes(self, field):
        return sum(record[:2] == [field, "value"] for record in self.state["events"])

    def expect_text(self, field, label, value, selection, preedit, changes):
        actual = self.record(field + "-" + label)[field]
        assert (actual["value"], actual["selection"], actual["composition"], actual["focus"], self.changes(field)) == (
            value, selection, preedit, True, changes), (label, field, actual, self.state["events"])

    def text(self, field, seed, end):
        self.click_text_field(field)
        self.key(win32con.VK_F2)
        self.record(field + "-keyboard")
        keys = [e for e in self.state["events"] if e[:2] == [field, "key"]]
        assert len(keys) == 2 and keys[0][2] and not keys[1][2] and keys[0][3:] == keys[1][3:], keys
        self.seed_text(field, seed, [1, 1])
        selected = seed.encode("utf-8")[1:end].decode("utf-8")
        for _ in selected:
            self.modified_key(field, win32con.VK_SHIFT, win32con.VK_RIGHT, 275)
        assert self.record(field + "-seed")[field]["selection"] == [1, end]
        prior = self.changes(field)
        self.modified_key(field, win32con.VK_CONTROL, ord("C"), ord("c"))
        self.expect_text(field, "copy", seed, [1, end], "", prior)
        copied = self.command("clipboard_equals", expected=selected)
        self.report[field + "-clipboard"] = copied
        assert copied["matches"], ("system clipboard copy", field, copied)
        self.modified_key(field, win32con.VK_CONTROL, ord("X"), ord("x"))
        cut = "A" if field == "limited" else "AB"
        self.expect_text(field, "cut", cut, [1, 1], "", prior + 1)
        self.modified_key(field, win32con.VK_CONTROL, ord("V"), ord("v"))
        self.expect_text(field, "paste", seed, [end, end], "", prior + 2)
        self.seed_text(field, seed, [1, end])
        prior = self.changes(field)
        self.command("preedit", text="ni")
        self.expect_text(field, "injected-preedit", seed, [1, end], "ni", prior)
        self.key(win32con.VK_ESCAPE)
        self.expect_text(field, "injected-cancel", seed, [1, end], "", prior)
        self.command("preedit", text="ni")
        self.key(win32con.VK_RETURN)
        self.expect_text(field, "injected-confirm-key", seed, [1, end], "ni", prior)
        win32gui.PostMessage(self.hwnd, win32con.WM_CHAR, ord("你"), 1)
        self.expect_text(field, "wm-char-commit", "A你" + cut[1:], [4, 4], "", prior + 1)
        self.system_ime(field, seed, end)
        self.click_text_field(field)
        self.seed_text(field, seed, [1, end])
        prior = self.changes(field)
        assert not any(e[:2] == [field, "submitted"] for e in self.state["events"]), self.state
        self.key(win32con.VK_RETURN)
        if field == "limited":
            self.expect_text(field, "enter", seed, [1, end], "", prior)
            assert [e for e in self.state["events"] if e[:2] == [field, "submitted"]] == [[field, "submitted", seed]]
        else:
            self.expect_text(field, "enter", "A\nB", [2, 2], "", prior + 1)
            assert not any(e[:2] == [field, "submitted"] for e in self.state["events"]), self.state

    def system_ime(self, field, seed, end):
        # Only actual pinyin keys reach the provider. A WM_CHAR or host preedit would bypass it.
        self.seed_text(field, seed, [1, end])
        prior = self.changes(field)
        user32 = ctypes.windll.user32
        user32.GetKeyboardLayout.restype = wintypes.HANDLE
        hkl = user32.GetKeyboardLayout(self.thread)
        result = {"initialLayout": hex(hkl), "actions": [], "status": "unverified"}
        self.report[field + "-system-ime"] = result
        count = user32.GetKeyboardLayoutList(0, None)
        loaded = (wintypes.HANDLE * count)()
        user32.GetKeyboardLayoutList(count, loaded)
        chinese = next((layout for layout in loaded if layout & 0xffff == 0x0804), None)
        if not chinese:
            result["reason"] = "No Simplified Chinese layout on the private desktop"
            return
        win32gui.PostMessage(self.hwnd, win32con.WM_INPUTLANGCHANGEREQUEST, 0, chinese)
        time.sleep(.2)
        result["activeLayout"] = hex(user32.GetKeyboardLayout(self.thread))
        imm = ctypes.windll.imm32
        imm.ImmGetDefaultIMEWnd.argtypes = [wintypes.HWND]
        imm.ImmGetDefaultIMEWnd.restype = wintypes.HWND
        ime_window = imm.ImmGetDefaultIMEWnd(self.hwnd)
        if not ime_window:
            result["reason"] = "Godot has no default IME window"
            return
        wm_ime_control = 0x0283
        get_open, set_open, get_conversion, set_conversion = 5, 6, 1, 2
        was_open = win32gui.SendMessage(ime_window, wm_ime_control, get_open, 0)
        mode = win32gui.SendMessage(ime_window, wm_ime_control, get_conversion, 0)
        try:
            win32gui.SendMessage(ime_window, wm_ime_control, set_open, 1)
            win32gui.SendMessage(ime_window, wm_ime_control, set_conversion, mode | 1)  # IME_CMODE_NATIVE
            result["open"] = bool(win32gui.SendMessage(ime_window, wm_ime_control, get_open, 0))
            result["conversionMode"] = win32gui.SendMessage(ime_window, wm_ime_control, get_conversion, 0)
            self.pinyin_keys(field, seed, end, prior, result)
        finally:
            win32gui.SendMessage(ime_window, wm_ime_control, set_conversion, mode)
            win32gui.SendMessage(ime_window, wm_ime_control, set_open, was_open)

    def pinyin_keys(self, field, seed, end, prior, result):
        for action in ("cancel", "commit"):
            self.key(ord("N"))
            self.key(ord("I"))
            result["actions"].append("N I")
            time.sleep(.3)
            before = self.record(field + "-pinyin-" + action)[field]
            if not self.state["displayPreedit"]:
                result["reason"] = "System returned no composition for posted pinyin keystrokes"
                self.key(win32con.VK_ESCAPE)
                return
            assert before["composition"] == self.state["displayPreedit"], before
            assert before["value"] == seed and before["selection"] == [1, end] and self.changes(field) == prior, before
            self.key(win32con.VK_ESCAPE if action == "cancel" else win32con.VK_SPACE)
            result["actions"].append("Escape" if action == "cancel" else "Space")
            after = self.record(field + "-system-" + action)[field]
            assert after["focus"] and not after["composition"], after
            if action == "cancel":
                assert after["value"] == seed and after["selection"] == [1, end] and self.changes(field) == prior, after
            else:
                text = after["value"]
                assert text[0] == "A" and len(text) >= 2 and "\u3400" <= text[1] <= "\u9fff", after
                candidate = text[1:] if field == "limited" else text[1:-1]
                assert text == "A" + candidate + ("" if field == "limited" else "B"), after
                pos = 1 + len(candidate.encode("utf-8"))
                assert after["selection"] == [pos, pos] and self.changes(field) == prior + 1, after
                result.update(status="passed", candidate=candidate)

    def hover(self, fields):
        # The rail is outside the container shared by the short and long scroll panes.
        self.mouse(win32con.WM_MOUSEMOVE, fields["rail"]["client"])
        self.record("L05-hover-outside")
        transitions = {}
        for field in ("short", "long", "rail"):
            self.mouse(win32con.WM_MOUSEMOVE, fields[field]["client"])
            label = "L05-hover-" + field
            self.record(label)
            transitions[field] = [e for e in self.report[label]["events"] if e[1] in ("enter", "leave")]
        assert transitions == {
            "short": [["sample", "enter", True], ["short", "enter", True]],
            "long": [["short", "leave", True], ["long", "enter", True]],
            "rail": [["long", "leave", True], ["sample", "leave", True]],
        }, transitions
        assert self.report["L05-hover-short"]["hoverTip"] == "short", self.report["L05-hover-short"]
        assert self.report["L05-hover-long"]["hoverTip"] == "long", self.report["L05-hover-long"]

    def scrolling(self):
        self.command("load", page="L05")
        initial = self.record("L05-initial")
        self.hover(initial)
        point = initial["long"]["client"]
        self.mouse(win32con.WM_MOUSEMOVE, point)
        wheel_position = win32gui.ClientToScreen(self.hwnd, tuple(map(int, point)))
        self.mouse(0x020e, wheel_position, 120 << 16)  # WM_MOUSEHWHEEL
        assert self.record("L05-block-horizontal")["long"]["scroll"] == [0, 0]
        self.mouse(win32con.WM_MOUSEWHEEL, wheel_position, (-120 & 0xffff) << 16)
        time.sleep(.5)
        long = self.record("L05-wheel")["long"]["scroll"]
        assert long[0] == 0 and long[1] > 0, long
        for phase, xy in [("down", [160, 44]), ("move", [110, 44]), ("move", [50, 44]), ("up", [50, 44])]:
            self.command("touch", id="short", phase=phase, xy=xy)
        assert self.record("L05-block-horizontal-drag")["short"]["scroll"] == [0, 0]
        for field, points in [("short", [(160, 86), (141, 55), (118, 8)]),
                              ("rail", [(165, 25), (110, 25), (60, 25), (10, 25)])]:
            self.command("touch", id=field, phase="down", xy=points[0])
            for xy in points[1:]:
                self.command("touch", id=field, phase="move", xy=xy)
            self.command("touch", id=field, phase="up", xy=points[-1])
            time.sleep(1)
            actual = self.record("L05-drag-" + field)[field]
            if field == "short":
                assert actual["scroll"][0] == 0 and actual["scroll"][1] > 0, actual
            else:
                assert actual["page"] == 1 and abs(actual["scroll"][0] - 180) < .5, actual
                pages = [e[2] for e in self.state["events"] if e[:2] == ["rail", "page"]]
                assert pages.count(1) == 1 and pages[-1] == 1, pages

    def modal(self):
        self.command("load", page="I07")
        before = self.record("I07-before-transform")["launch"]["client"]
        self.command("transform")
        after = self.record("I07-transform")["launch"]
        width, height = self.state["stageSize"]
        sx, sy = self.state["screenScale"]
        # Independently center the original 960x640 specimen inside the inset rectangle.
        w, h = width - 72 - 12, height - 36 - 10
        scale = min(w / 960, h / 640)
        x, y = after["center"]
        client = [round((72 + (w - 960 * scale) / 2 + x * scale) * sx),
                  round((36 + (h - 640 * scale) / 2 + y * scale) * sy)]
        assert before != client and client == after["client"], (before, client, after)
        self.report["I07-independent-client"] = client
        for phase in ("down", "cancel"):
            self.command("touch", id="launch", phase=phase, xy=[8, 8])
        self.record("I07-touch-cancel")
        cancelled = [e[1] for e in self.state["events"] if len(e) == 6 and e[0] == "launch" and e[4] == 5]
        assert cancelled == ["down", "up"], cancelled
        assert not any(e[:2] == ["launch", "clicked"] for e in self.state["events"]), self.state
        self.click("launch")
        opened = self.record("I07-open")
        assert opened["cancel"]["focus"] or opened["confirm"]["focus"], opened
        click_route = [e for e in self.state["events"] if e[1] == "click"]
        assert [e[0] for e in click_route] == ["launch", "root"], click_route
        assert all(e[4:] == [-1, 0] for e in click_route), click_route
        assert all(abs(a-b) <= 2 for a, b in zip(click_route[0][3], after["center"])), (click_route, after)
        self.click("background")
        assert not any(e[:2] == ["background", "clicked"] for e in self.record_events("I07-background"))
        self.key(win32con.VK_ESCAPE)
        closed = self.record("I07-close")
        assert closed["launch"]["focus"], closed

    def record_events(self, name):
        self.record(name)
        return self.state["events"]

    def routing(self):
        data = self.command("routing")
        self.report["HUD-routing"] = data
        assert data["keptGameFocus"] and data["blank"] == [
            [1, True], [1, False], [2, True], [2, False], [5, True], [5, False],
        ], data
        assert data["chord"] == [
            ["down", -1, 0], ["down", -1, 2], ["up", -1, 2], ["click", -1, 2],
            ["up", -1, 0], ["click", -1, 0],
        ], data
        assert data["leave"] == [["leave", -1, 0]], data
        assert data["cancel"] == [
            ["enter", -1, 0], ["down", -1, 1], ["up", -1, 1], ["leave", -1, 0],
        ], data
        assert not data["dragToWorld"] and not data["touchToWorld"], data
        assert data["touchEdges"] == [["down", 5, 0], ["up", 5, 0]], data
        assert data["readonlyCopy"] and data["escapeBlurred"] and not data["escapedKeys"], data
        assert data["sliderAdvanced"] and data["radioMoved"] and data["tabMoved"] and data["dropdownLabel"] == "B", data
        assert data["gameKeys"] == [[283, True], [283, False], [55, True], [55, False]], data
        assert data["physicalPreedit"] == ["AB", "ni"] and data["commitAndAlt"] == ["A你é", ""], data
        assert abs(data["wheelY"] - 40) < .1 and data["safe"] == [20, 20, 40, 20], data
        assert data["detachedLoad"] and data["closedFocusMode"] == 0, data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("kit", "godot", "output"):
        parser.add_argument(arg, type=lambda s: Path(s).resolve())
    parser.add_argument("--only", choices=["I02", "L05", "I07", "HUD"], help="replay a single specimen")
    parser.add_argument("--require-system-ime", action="store_true", help="fail unless pinyin keys produce a system composition and commit")
    args = parser.parse_args()
    if args.require_system_ime and args.only not in (None, "I02"):
        parser.error("--require-system-ime requires I02")
    args.output.mkdir(parents=True, exist_ok=True)
    report = {}
    version = subprocess.check_output([args.godot, "--version"], text=True).strip()
    assert version.startswith("4.7.2.stable.") and "mono" not in version, version
    report["godot"] = version

    with tempfile.TemporaryDirectory(prefix="yio-input-") as tmp:
        root = Path(tmp)
        game = root / "game"
        install(args.kit, game)

        def interact(desktop, pid, process):
            replay = Replay(root, report, desktop, pid, process)
            if args.only in (None, "I02"):
                replay.text("limited", "A中", 4)
                replay.text("sample", "A中\néB", 7)
            if args.only in (None, "L05"):
                replay.scrolling()
            if args.only in (None, "I07"):
                replay.modal()
            if args.only in (None, "HUD"):
                replay.routing()
            replay.command("quit")

        game_log = args.output / "godot.log"
        try:
            log = run_godot([args.godot, "--path", game, "--audio-driver", "Dummy",
                             "--log-file", game_log, "--", root], root, interact=interact)
            assert "ERROR:" not in log, log
            if args.require_system_ime:
                assert all(report[f + "-system-ime"]["status"] == "passed" for f in ("limited", "sample"))
        except (RuntimeError, TimeoutError) as error:
            if game_log.is_file():
                error.add_note(game_log.read_text(encoding="utf-8", errors="replace"))
            raise
        finally:
            (args.output / "desktop-input.json").write_text(json.dumps(report, indent=2, ensure_ascii=False), encoding="utf-8")
    print("Passed desktop input replay.", args.output / "desktop-input.json")


if __name__ == "__main__":
    main()
