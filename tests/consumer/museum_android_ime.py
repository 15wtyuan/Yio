"""Touch the Fcitx Pinyin keyboard configured on the museum's 960×540 Android AVD."""

import time
from pathlib import Path

from PIL import Image, ImageFilter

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


class FcitxKeyboard:
    """Locate the light Pinyin keyboard including side/bottom system navigation."""

    def __init__(self, frame):
        # On the same 960 × 540 fixture, 3-button navigation takes 72 px on the
        # right, while bottom navigation shifts the whole keyboard upwards.
        rgb = frame.convert("RGB")
        color = (238, 238, 238)
        width, height = rgb.size
        top = None
        for y in range(height // 6, height):
            pixels = list(rgb.crop((0, y, width, y + 1)).getdata())
            if pixels.count(color) > width * .65:
                if top is None:
                    top = y
                    self.left = pixels.index(color)
                    self.width = width - pixels[::-1].index(color) - self.left
            else:
                if top is not None and y - top >= 40 and pixels.count((250, 250, 250)) > width * .65:
                    self.top = top
                    self.row = y - top
                    return
                top = None
        raise AssertionError("Fcitx's light candidate bar and letter rows are not visible")

    def point(self, x, y):
        return round(self.left + self.width * x / 960), round(self.top + self.row * (y - 144) / 60)

    def glyph(self, frame, reference, box):
        with Image.open(PROOF / reference) as ref:
            sample = frame.crop((*self.point(*box[:2]), *self.point(*box[2:])))
            target = ref.crop(box)
            def text_ink(image):
                mask = image.convert("L").point(lambda value: 255 if value < 125 else 0)
                return mask.crop(mask.getbbox()) if mask.getbbox() else None
            actual, expected = text_ink(sample), text_ink(target)
            if actual is None or expected is None or max(abs(a - b) for a, b in zip(actual.size, expected.size)) > 2:
                return False
            # Android releases rasterize the same 你 at widths of 27 and 28 px.
            # Count foreground pixels within one pixel of the other silhouette, in both directions.
            actual = actual.resize(expected.size, Image.Resampling.NEAREST)
            def covered(ink, other):
                pairs = zip(ink.tobytes(), other.filter(ImageFilter.MaxFilter(3)).tobytes())
                return sum(bool(a and b) for a, b in pairs) / ink.histogram()[255]
            return min(covered(actual, expected), covered(expected, actual)) >= .96


def is_candidate(path, spelling):
    with Image.open(path) as frame:
        keyboard = FcitxKeyboard(frame)
        return all(keyboard.glyph(frame, "pinyin-" + spelling + ".png", area)
                   for area in ((20, 151, 87, 193), (130, 151, 203, 193)))


def has_predictions(path):
    with Image.open(path) as frame:
        keyboard = FcitxKeyboard(frame)
        # Ignore toolbar arrows at either end. Empty toolbar has no ink here.
        strip = frame.crop((*keyboard.point(85, 151), *keyboard.point(850, 193))).convert("L")
        return sum(strip.histogram()[:125]) > 100


def pinyin_checks(adb, tap, rect, point, capture, size):
    ime = adb("shell", "settings", "get", "secure", "default_input_method")
    if size != (960, 540) or "fcitx" not in ime.lower():
        raise ValueError("The Pinyin keyboard fixture uses a 960×540 display and Fcitx Pinyin.")
    proof = PROOF

    def keyboard(shown):
        deadline = time.monotonic() + 20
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
        layout = None
        previous = None

        def ready(image):
            # Fcitx slides into place. Touching a key while it still moves lands on another key.
            nonlocal layout, previous
            try:
                layout = FcitxKeyboard(image)
            except AssertionError:
                previous = None
                return False
            geometry = (layout.left, layout.top, layout.width, layout.row)
            if previous != geometry:
                previous = geometry
                return False
            return True

        capture(prefix + "-keyboard", ready)
        touch(*layout.point(673, 371))
        capture(prefix + "-n", lambda image: layout.glyph(image, "pinyin-n.png", (146, 154, 196, 193)))
        touch(*layout.point(720, 235))
        capture(prefix + "-compose", lambda image: layout.glyph(image, "pinyin-ni.png", (20, 151, 87, 193)))
        touch(*layout.point(57, 173))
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
