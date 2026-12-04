"""Compare installed P07, S04 and I03 specimens with the author preview."""

import io
import re
import time

from PIL import Image, ImageChops

from museum import CASES
from museum_android_layout import mask_coverage


def ime_state(adb):
    dump = adb("shell", "dumpsys", "input_method")
    lines = [line.strip() for line in dump.splitlines() if line.strip()]
    heading = next((i for i, line in enumerate(lines) if line in
                    ("curEditorInfo:", "mCurrentEditorInfo:", "mInputEditorInfo:", "mCurAttribute:")), None)
    editor = " ".join(lines[heading + 1:heading + 9]) if heading is not None else ""
    selection = re.search(r"initialSelStart=(-?\d+) initialSelEnd=(-?\d+)", editor)
    cursor = re.search(r"mCursorSelStart=(-?\d+) mCursorSelEnd=(-?\d+)", dump)
    input_type = re.search(r"inputType=(0x[0-9a-fA-F]+)", editor)
    package = re.search(r"packageName=([^\s]+)", editor)
    service = re.search(r"\bmCurId=([^\s]+)", dump)
    windows = adb("shell", "dumpsys", "window", "displays")
    surface = re.search(r"\btype=(?:itype_)?ime\b[^\r\n]*frame=\[(-?\d+),(-?\d+)\]\[(-?\d+),(-?\d+)\]"
                        r"[^\r\n]*\bvisible=(true|false)", windows, re.IGNORECASE)
    ime_showing = re.search(r"\bmImeShowing=(true|false)", windows)
    return {
        "service": service[1] if service else None,
        "shown": "mInputShown=true" in dump,
        "viewShown": "mIsInputViewShown=true" in dump,
        "windowVisible": surface[5] == "true" if surface else (ime_showing[1] == "true" if ime_showing else None),
        "windowFrame": [int(v) for v in surface.groups()[:4]] if surface else None,
        "package": package[1] if package else None,
        "inputType": input_type[1] if input_type else None,
        "initialSelection": [int(selection[1]), int(selection[2])] if selection else None,
        "currentSelection": [int(cursor[1]), int(cursor[2])] if cursor else None,
    }


def wait_for_ime(adb, shown, require_panel=False):
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline:
        state = ime_state(adb)
        # Some keyboards keep their input-view object active while its system surface is hidden.
        if state["shown"] == state["windowVisible"] == shown:
            frame = state["windowFrame"]
            panel = frame and frame[2] > frame[0] and frame[3] > frame[1]
            numeric = state["inputType"] and int(state["inputType"], 16) & 0xf == 2
            if not shown or (numeric and (not require_panel or panel)):
                return state
        time.sleep(.15)
    raise AssertionError(f"Expected a {'visible numeric' if shown else 'closed'} Android keyboard, saw {state}")


def followup_checks(tap, reveal, rect, point, capture, rgb, adb, page, package_name="org.yio.museum"):
    report = {}

    def compare(name, samples):
        page.evaluate("Promise.all(Array.from(document.images, i => i.decode()))")
        with Image.open(io.BytesIO(page.screenshot())) as screenshot:
            reference = screenshot.convert("RGB")
        probes = []
        for node, offsets in samples.items():
            area = rect(node)
            for x, y in offsets:
                px, py = area["x"] + x, area["y"] + y
                expected = reference.getpixel((int(px), int(py)))
                probes.append((node, point(px, py), expected))

        def matches(frame):
            return all(
                all(abs(a - b) <= 2 for a, b in zip(frame.getpixel(p), expected))
                for _, p, expected in probes
            )

        frame = capture(name, matches)
        return [{"id": node, "point": p, "expected": bytes(expected).hex(), "android": rgb(frame, p)}
                for node, p, expected in probes]

    tap("open-P07")
    for name in ("html", "css", "restored"):
        if name != "html":
            tap("variant")
        reveal("both")
        sizes = {
            "natural": (160, 80), "width-only": (112, 56), "height-only": (72, 36),
            "both": (64, 32) if name == "css" else (111, 83),
            "inline": (84, 42) if name == "css" else (84, 44),
        }
        samples = {"inline-line": [(76, 12), (95, 12), (115, 12)]}
        for node, (width, height) in sizes.items():
            box = rect(node)
            assert (box["width"], box["height"]) == (width, height), (name, node, box)
            samples[node] = [(4, 4), (width - 3, height - 3), (width + 2, 5), (8, height + 2)]
        report["P07-" + name] = compare("P07-" + name, samples)
    tap("open-home")

    tap("open-S04")
    nodes = ("plain", "present", "gold", "tone", "label", "pressed", "released", "absent")
    for name in ("base", "selected", "restored"):
        if name != "base":
            tap("variant")
        reveal("present")
        samples = {node: [(10, 7), (44, 7), (80, 7)] for node in nodes}
        report["S04-" + name] = compare("S04-" + name, samples)
    reveal("field-matrix")
    matrix, = (step for step in CASES["S04"] if step.get("reveal") == "field-matrix")
    samples = {}
    for check in matrix["checks"]:
        node = check["id"]
        width, height = check["size"]
        box = rect(node)
        assert (box["width"], box["height"]) == (width, height), node
        samples[node] = [(width - 3, height // 2), (width + 3, height // 2)]
    probes = compare("S04-field-matrix", samples)
    assert all(p["expected"] == "3d7657" for p in probes[::2])
    assert all(p["expected"] == "e1e6da" for p in probes[1::2])
    report["S04-field-matrix"] = probes
    tap("open-home")

    report["I03"] = number_keyboard_checks(tap, rect, point, capture, adb, page, package_name=package_name)
    return report


def number_keyboard_checks(tap, rect, point, capture, adb, page, require_panel=False, package_name="org.yio.museum"):
    tap("open-I03")

    def glyphs(frame, node):
        box = rect(node)
        region = (*point(box["x"], box["y"]), *point(box["x"] + box["width"], box["y"] + box["height"]))
        return frame.crop(region).convert("L").point(lambda level: 255 if level > 150 else 0)

    def unchanged(actual, previous):
        return ImageChops.difference(actual, previous).getbbox() is None

    def changed(actual, previous):
        return ImageChops.difference(actual, previous).histogram()[255] > 10

    def compare_readout(name, node, comparison=None, previous=None):
        with Image.open(io.BytesIO(page.locator("#" + node).screenshot())) as image:
            reference = image.convert("L").point(lambda level: 255 if level > 150 else 0)
        reference = reference.crop(reference.getbbox())
        scale = (point(100, 0)[0] - point(0, 0)[0]) / 100

        def matches(frame):
            actual = glyphs(frame, node)
            if comparison and not comparison(actual, previous):
                return False
            bounds = actual.getbbox()
            if not bounds:
                return False
            ink = actual.crop(bounds)
            if abs(ink.width / scale - reference.width) > 3 or abs(ink.height / scale - reference.height) > 2:
                return False
            ink = ink.resize(reference.size, Image.Resampling.NEAREST)
            return min(mask_coverage(ink, reference), mask_coverage(reference, ink)) > .90

        return glyphs(capture(name, matches), node)

    tap("locked-number")
    locked = compare_readout("I03-locked-before", "locked-reading")
    adb("shell", "input", "keyevent", "KEYCODE_DPAD_UP")
    page.keyboard.press("ArrowUp")
    adb("shell", "input", "keyevent", "KEYCODE_4")
    page.keyboard.insert_text("4")
    assert page.locator("#locked-reading").inner_text() == "2 / 变化 0"
    compare_readout("I03-locked-after", "locked-reading", unchanged, locked)
    keyboard = {"readonly": wait_for_ime(adb, False)}
    previous = compare_readout("I03-edit-before", "short-reading")
    background = capture("I03-before-panel", lambda f: True) if require_panel else None
    preference = adb("shell", "settings", "get", "secure", "show_ime_with_hard_keyboard")
    try:
        if preference != "1":
            adb("shell", "settings", "put", "secure", "show_ime_with_hard_keyboard", "1")
        tap("short-number")
        opened = wait_for_ime(adb, True, require_panel)
        assert opened["service"] and opened["package"] == package_name, opened
        assert int(opened["inputType"], 16) & 0x2000 and opened["initialSelection"] == [0, 0], opened
        keyboard["open"] = opened
        if require_panel:
            surface = tuple(opened["windowFrame"])
            original = background.crop(surface).convert("L")
            def panel_drawn(frame):
                difference = ImageChops.difference(original, frame.crop(surface).convert("L"))
                return sum(difference.histogram()[25:]) > original.width * original.height * .25
            capture("I03-keyboard-open", panel_drawn)
        else:
            capture("I03-keyboard-open", lambda f: True)
        # `input text` waits synchronously between DOWN and UP, which can trip Android's 400 ms key repeat under load.
        adb("shell", "input", "keyevent", "KEYCODE_1")
        page.keyboard.insert_text("1")
        keyboard["afterFirstDigit"] = wait_for_ime(adb, True, require_panel)
        adb("shell", "input", "keyevent", "KEYCODE_BACK")
        keyboard["closed"] = wait_for_ime(adb, False)
        # Ensure returning focus to GodotGLRenderView does not leave Android's default focus scrim over the UI.
        paper = point(5, 5)
        capture("I03-keyboard-closed", lambda f: bytes(f.getpixel(paper)).hex() == "f0eee6")
        time.sleep(0.3)
    except AssertionError:
        capture("I03-keyboard-unexpected", lambda f: True)
        raise
    finally:
        if preference == "null":
            adb("shell", "settings", "delete", "secure", "show_ime_with_hard_keyboard")
        elif preference != "1":
            adb("shell", "settings", "put", "secure", "show_ime_with_hard_keyboard", preference)
    assert page.locator("#short-reading").inner_text() == "1 / 变化 1"
    previous = compare_readout("I03-input-1", "short-reading", changed, previous)
    readouts = ["1 / 变化 1"]
    for text, expected, edited in (("a", "1 / 变化 1", False), ("2", "12 / 变化 2", True),
                                   ("3", "12 / 变化 2", False)):
        adb("shell", "input", "keyevent", "KEYCODE_" + text.upper())
        page.keyboard.insert_text(text)
        actual = page.locator("#short-reading").inner_text()
        assert actual == expected, (text, actual, expected)
        comparison = changed if edited else unchanged
        previous = compare_readout("I03-input-" + text, "short-reading", comparison, previous)
        readouts.append(expected)
    for expected in ("1 / 变化 3", "空或未完成 / 变化 4"):
        adb("shell", "input", "keyevent", "KEYCODE_DEL")
        page.keyboard.press("Backspace")
        assert page.locator("#short-reading").inner_text() == expected
        previous = compare_readout("I03-delete-" + str(len(readouts)), "short-reading", changed, previous)
        readouts.append(expected)
    tap("open-home")
    return {"readonlyUnchanged": True, "editableChanged": True, "thirdDigitIgnored": True,
            "matchedReadouts": readouts, "keyboard": keyboard}
