"""Compare four shadow controls with a shared font and 1:1 viewport."""
from pathlib import Path
import sys
from PIL import Image, ImageChops

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from capture import capture

IDS = ["implicit", "green", "black", "plain"]
SIZE = [360, 128]


def measure(image_file, rects):
    text = {}
    box = {}
    with Image.open(image_file) as source:
        assert list(source.size) == SIZE
        image = source.convert("RGB")
        for name, (x, y, w, h) in rects.items():
            assert [w, h] == [64, 64]
            x, y = int(x), int(y)
            box[name] = bytes(image.getpixel((x + 32, y + 65))).hex()
            text[name] = image.crop((x + 8, y + 8, x + 56, y + 56))
    differing = {}
    for name in IDS[1:]:
        diff = ImageChops.difference(text["implicit"], text[name])
        differing[name] = sum(rgb != (0, 0, 0) for rgb in diff.getdata())
    ink = {name: sum(rgb != (255, 255, 255) for rgb in region.getdata()) for name, region in text.items()}
    assert all(ink.values()), "Missing glyph in the sampling region"
    return {"rects": rects, "bottomShadowRGB": box, "nonWhiteTextPixels": ink,
            "textPixelsDifferentFromImplicit": differing}


if __name__ == "__main__":
    capture(HERE / "main.html", IDS, SIZE, measure)
