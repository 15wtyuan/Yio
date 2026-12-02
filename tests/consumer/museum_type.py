from itertools import groupby
from PIL import Image, ImageChops


def verify_ink(frames, specimen, step, probe, result, results, cases):
    def mask_at(step_index, node):
        checks = cases[specimen][step_index]["checks"]
        records = results[specimen][step_index]
        reading = next(row for check, row in zip(checks, records, strict=True) if check["id"] == node)
        with Image.open(frames / f"{specimen}-{step_index}.png") as frame:
            crop = frame.crop(tuple(round(v) for v in reading["inkRect"]))
            return crop.convert("L").point(lambda value: 255 if value < 120 else 0)

    name = probe["id"]
    mask = mask_at(step, name)
    box = mask.getbbox()
    assert box, (specimen, step, name, "no visible ink")
    result["inkBounds"] = list(box)
    params = probe["ink"]
    if "lines" in params:
        height = params["line_height"]
        result["inkLines"] = [bool(mask.crop((0, y, mask.width, y + height)).getbbox())
                              for y in range(0, mask.height, height)]
        assert result["inkLines"] == params["lines"], (specimen, step, name, result["inkLines"])
    if "link" in params:
        link = params["link"]
        target = bytes.fromhex(link["color"])
        with Image.open(frames / f"{specimen}-{step}.png") as frame:
            crop = frame.convert("RGB").crop(tuple(round(v) for v in result["inkRect"]))
        lengths = []
        for y in range(crop.height):
            painted = (all(abs(channel - expected) <= 30 for channel, expected in zip(crop.getpixel((x, y)), target))
                       for x in range(crop.width))
            lengths.extend(sum(1 for _ in run) for matches, run in groupby(painted) if matches)
        result["linkColorPixels"] = sum(lengths)
        result["linkLongestStroke"] = max(lengths, default=0)
        assert sum(lengths) >= 20, (specimen, step, name, link["color"], result)
        assert (max(lengths) >= 25) == link["underline"], (specimen, step, name, link, result)
    if "baselineWith" in params:
        other = params["baselineWith"]
        reference = next(row for check, row in zip(cases[specimen][step]["checks"], results[specimen][step], strict=True) if check["id"] == other)
        reference_box = mask_at(step, other).getbbox()
        assert reference_box, (specimen, step, other, "no visible ink")
        bottom = round(result["inkRect"][1]) + box[3]
        reference_bottom = round(reference["inkRect"][1]) + reference_box[3]
        result["inkBottomDelta"] = bottom - reference_bottom
        assert abs(bottom - reference_bottom) <= 1, (specimen, step, name, "glyph baseline", bottom, reference_bottom)
    if "paint" in params:
        def color_crop(index, node):
            checks = cases[specimen][index]["checks"]
            row = next(row for check, row in zip(checks, results[specimen][index], strict=True) if check["id"] == node)
            with Image.open(frames / f"{specimen}-{index}.png") as frame:
                return frame.convert("RGB").crop(tuple(round(v) for v in row["inkRect"]))
        actual = color_crop(step, name)
        plain = color_crop(0, "plain")
        result["paint"] = measure_paint(actual, plain, params["paint"])
    if "left" in params:
        low, high = params["left"]
        assert low <= box[0] <= high, (specimen, step, name, "alignment", box)
    if "same" in params:
        other = mask_at(step, params["same"])
        actual, reference = mask.crop(box), other.crop(other.getbbox())
        assert actual.size == reference.size, (name, actual.size, reference.size)
        difference = ImageChops.difference(actual, reference).histogram()[255]
        assert difference <= max(2, actual.histogram()[255] // 16), (name, difference)
    if "grow" in params:
        before, minimum = params["grow"]
        old = mask_at(before, name).getbbox()
        delta = (box[2] - box[0]) - (old[2] - old[0])
        assert delta >= minimum, (specimen, step, name, "ink grew", delta, minimum)
    if "different" in params or "bolder" in params:
        before = params.get("different", params.get("bolder"))
        original = mask_at(before, name)
        if "bolder" in params:
            assert mask.histogram()[255] > 1.05 * original.histogram()[255], (name, "weight")
        else:
            assert ImageChops.difference(mask, original).histogram()[255] > 20, (name, "font switch")

def measure_paint(actual, plain, effect):
    bg = (237, 242, 231)
    points = [(x, y, actual.getpixel((x,y)), plain.getpixel((x,y)))
              for y in range(actual.height) for x in range(actual.width)]
    def near(a,b,tol=12):
        return max(abs(x-y) for x,y in zip(a,b)) <= tol
    def ink(c):
        return not near(c,bg,40)
    def outside(test):
        return [(x,y) for x,y,(r,g,b),original in points if not ink(original) and test(r,g,b)]
    if effect == "line":
        longest = max(sum(ink(actual.getpixel((x,y))) for x in range(actual.width))
                      for y in range(actual.height // 2, actual.height))
        assert longest >= 54, (effect, longest)
        return longest
    if effect in ("stroke", "combined"):
        red = lambda r,g,b: r > g + 58 and r > b + 55
        outer = outside(red)
        inside = sum(red(*c) and ink(original) for _,_,c,original in points)
        assert len(outer) > (12 if effect == "combined" else 30) and inside > 30, (effect, "outline", len(outer), inside)
    if effect in ("shadow", "combined"):
        pixels = outside(lambda r,g,b: r > g + 45 and b > g + 28 and abs(r-b) < 65)
        assert len(pixels) > 40, (effect, "shadow", len(pixels))
        assert sum(x for x,y in pixels)/len(pixels) > actual.width / 2, (effect, "shadow direction")
    if effect in ("glow", "combined"):
        pixels = outside(lambda r,g,b: b > r + 20 and b > g + 6)
        assert len(pixels) > 30, (effect, "halo", len(pixels))
    if effect == "two-shadows":
        left = outside(lambda r,g,b: b > r + 64 and b > g + 30)
        right = outside(lambda r,g,b: r > g + 70 and r > b + 55)
        assert len(left) > 25 and len(right) > 25, (effect, len(left), len(right))
        assert sum(x for x, _ in left) / len(left) < sum(x for x, _ in right) / len(right)
    if effect == "blur":
        hard_before = sum(near(p,(24,56,43),28) for _,_,_,p in points)
        hard_after = sum(near(c,(24,56,43),28) for _,_,c,_ in points)
        assert hard_after * 2 < hard_before and len(outside(lambda r,g,b:r < 212)) > 100
    if effect.startswith("gradient") or effect == "solid" or effect == "ink-over":
        filled = effect == "gradient-box"
        assert all((not near(actual.getpixel(p),bg)) == filled for p in
                   [(2,2),(actual.width-3,2),(2,actual.height-3),(actual.width-3,actual.height-3)])
        if effect == "gradient":
            split = 0.37 * actual.width
            for x,y,c,original in points:
                if near(original, (24,56,43), 12) and abs(x - split) > 1:
                    expected = (227,58,50) if x < split else (48,56,208)
                    assert near(c,expected,20), (effect,x,y,c,expected)
        if effect.startswith("gradient"):
            red = [x for x,y,(r,g,b),_ in points if r > b + 45 and r > g + 50]
            blue = [x for x,y,(r,g,b),_ in points if b > r + 40 and b > g + 50]
            assert len(red) > 70 and len(blue) > 70 and max(red) < min(blue), (effect,len(red),len(blue))
        elif effect == "solid":
            assert sum(near(c,(0,100,94),18) for _,_,c,_ in points) > 270
        else:
            assert sum(near(c,(24,56,43),16) for _,_,c,_ in points) > 250
    return effect
