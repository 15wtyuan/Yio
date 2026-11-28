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
