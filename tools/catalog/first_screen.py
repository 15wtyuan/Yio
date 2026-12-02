"""Compare first-screen geometry and rendered pixels at the 760 × 400 design viewport."""

RECTS = {"page": [0, 0, 760, 400], "title": [40, 40, 680, 32], "swatch": [40, 90, 160, 44]}


def geometry_problems(label, rects):
    return [f"{label}：{name} 实测 {rects.get(name)}，预期 {expected}"
            for name, expected in RECTS.items() if rects.get(name) != expected]


def swatch_pixels(image_path, rect):
    from PIL import Image

    x, y, width, height = map(round, rect)
    points = {"top_left": (x + 1, y + 1), "top_right": (x + width - 2, y + 1),
              "bottom_left": (x + 1, y + height - 2), "bottom_right": (x + width - 2, y + height - 2),
              "edge": (x + width // 2, y + 1), "center": (x + width // 2, y + height // 2)}
    with Image.open(image_path) as image:
        if image.size != (760, 400):
            raise ValueError(f"{image_path.name}: expected a 760 × 400 frame, got {image.size}")
        rgb = image.convert("RGB")
        return {key: bytes(rgb.getpixel(point)).hex() for key, point in points.items()}


def pixel_problems(label, pixels, rounded):
    expected = {"top_left": "182822", "top_right": "182822", "bottom_left": "182822",
                "bottom_right": "182822", "edge": "e5ad60", "center": "e5ad60"}
    if not rounded:
        expected = dict.fromkeys(expected, "e5ad60")
    return [f"{label}：{key} 实测 {pixels.get(key)}，预期 {color}"
            for key, color in expected.items() if pixels.get(key) != color]
