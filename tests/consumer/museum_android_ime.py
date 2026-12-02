"""Touch the Fcitx Pinyin keyboard configured on the museum's 960×540 Android AVD."""

import time
from pathlib import Path

from PIL import Image

PROOF = Path(__file__).resolve().parents[2] / "docs/evidence/m2-android/input"


def match(frame, reference, area, centered=False, light=False):
    def ink(im):
        return im.crop(area).convert("L").point(lambda c: 255 if (c > 125 if light else c < 125) else 0)

    a, b = ink(frame), ink(reference)
    if centered:
        if not a.getbbox() or not b.getbbox():
            return False
        if abs(a.getbbox()[1] - b.getbbox()[1]) > 2:
            return False
        a, b = a.crop(a.getbbox()), b.crop(b.getbbox())
        if a.size != b.size:
            return False
    active = sum(bool(x or y) for x, y in zip(a.tobytes(), b.tobytes()))
    return active > 10 and sum(bool(x and y) for x, y in zip(a.tobytes(), b.tobytes())) / active > 0.92


def is_ni_candidate(path):
    with Image.open(path) as frame, Image.open(PROOF / "pinyin-ni.png") as reference:
        return match(frame, reference, (20, 151, 87, 193)) and match(frame, reference, (130, 151, 203, 193))


def pinyin_checks(adb, tap, rect, point, capture, size):
    ime = adb("shell", "settings", "get", "secure", "default_input_method")
    if size != (960, 540) or "fcitx" not in ime.lower():
        raise ValueError("The Pinyin keyboard fixture uses a 960×540 display and Fcitx Pinyin.")
    proof = PROOF

    def keyboard(shown):
        deadline = time.monotonic() + 8
        while time.monotonic() < deadline:
            if ("mInputShown=true" in adb("shell", "dumpsys", "input_method")) == shown:
                return
            time.sleep(0.15)
        raise AssertionError("Unexpected IME visibility")

    def touch(x, y):
        adb("shell", "input", "tap", x, y)
        time.sleep(0.12)

    def candidate(prefix):
        keyboard(True)
        first = Image.open(proof / "pinyin-n.png")
        capture(prefix + "-keyboard", lambda image: match(image, first, (435, 414, 527, 453)))
        touch(673, 371)
        capture(prefix + "-n", lambda image: match(image, first, (146, 154, 196, 193)))
        touch(720, 235)
        ref = Image.open(proof / "pinyin-ni.png")
        capture(prefix + "-compose", lambda image: match(image, ref, (20, 151, 87, 193)))
        touch(57, 173)
        adb("shell", "input", "keyevent", "KEYCODE_BACK")
        keyboard(False)
        time.sleep(0.2)

    tap("open-I02")
    field = rect("limited")
    touch(*point(field["x"] + 35, field["y"] + 18))
    candidate("I02-single")
    tap("inspect-input")
    reference = Image.open(proof / "pinyin-single-result.png")
    capture(
        "I02-single-result",
        lambda frame: (
            match(frame, reference, (59, 231, 85, 258), centered=True)
            and match(frame, reference, (49, 401, 341, 429), light=True)
        ),
    )
    memo = rect("sample")
    touch(*point(memo["x"] + 220, memo["y"] + 45))
    candidate("I02-multi")
    tap("inspect-input")
    reference = Image.open(proof / "pinyin-multi-result.png")
    capture(
        "I02-multi-result",
        lambda frame: (
            match(frame, reference, (58, 335, 193, 359))
            and match(frame, reference, (49, 401, 341, 429), light=True)
        ),
    )
    tap("open-home")
    return {
        "ime": ime,
        "typed": "ni",
        "candidate": "你",
        "singleLineUtf16": 1,
        "multilineLastLine": "第二行保留。你",
        "manualBreaks": 1,
    }
