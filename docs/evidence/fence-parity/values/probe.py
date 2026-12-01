"""Sample the center of each value and control, then repeat during the reference animation."""
from pathlib import Path
import sys
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from capture import capture

IDS = "plain over50 over1 negative zero empty unit dark first second third missing moving".split()


def centers(image_path, rects):
    with Image.open(image_path) as source:
        image = source.convert("RGB")
        assert image.size == (200, 136)
        colors = {}
        for name, (x, y, w, h) in rects.items():
            assert [w, h] == [32, 28]
            colors[name] = bytes(image.getpixel((int(x + w/2), int(y + h/2)))).hex()
        return colors


if __name__ == "__main__":
    result = capture(HERE / "main.html", IDS, [200, 136], centers, repeat_ms=250, animation_id="missing")
    for engine in ("chromium", "godot"):
        measured = result[engine]
        for frame in (measured, measured["later"]):
            assert frame["plain"] == frame["over50"] == frame["over1"] == frame["missing"] == "de6742"
            assert frame["negative"] == frame["zero"] == "142431"
            assert frame["first"] == frame["second"] == "4b9a77" and frame["third"] == "de6742"
            assert frame["empty"] == frame["unit"]
        assert measured["moving"] != measured["later"]["moving"]
    assert result["chromium"]["animationCount"] == 0
    assert result["chromium"]["empty"] == "7e7e7e" and result["chromium"]["dark"] == "000000"
