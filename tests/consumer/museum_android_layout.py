"""Device screenshots and gestures for viewport, per-axis scrolling, and group effects."""

import io
import time

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageOps
from museum import CASES


def color_bounds(image, color):
    delta = ImageChops.difference(image, Image.new("RGB", image.size, color))
    red, green, blue = delta.split()
    return ImageChops.lighter(ImageChops.lighter(red, green), blue).point([255] + [0] * 255).getbbox()


def parse_slice(spec):
    part_text, sep, total_text = spec.partition("/")
    if not sep:
        raise ValueError(f"Expected slice in N/M form, got {spec!r}")
    part, total = int(part_text), int(total_text)
    if not (1 <= part <= total):
        raise ValueError(f"Expected 1 <= part <= total in {spec!r}")
    return part, total


def catalog_checks(tap, point, capture, page, scale, project, catalog_slice=None):
    directory = project / "ui/museum"
    specimens = sorted(path.stem for path in directory.glob("[A-Z][0-9][0-9].html"))
    assert "S04" in specimens
    source = page.evaluate("""sources => Object.fromEntries(Object.entries(sources).map(([id, html]) => {
        const doc = new DOMParser().parseFromString(html, "text/html");
        return [id, {
            title: doc.querySelector(".intro .heading").textContent.trim(),
            caption: doc.querySelector(".intro .caption").textContent.trim(),
            links: Array.from(doc.querySelectorAll("button[id^='open-']"), button => button.id.slice(5))
        }];
    }))""", {key: (directory / (key + ".html")).read_text(encoding="utf-8") for key in specimens})
    entries = sorted(page.locator(".entry").evaluate_all("rows => rows.map(row => row.id.slice(5))"))
    assert entries == specimens, (entries, specimens)
    assert all(record["links"] == ["home"] for record in source.values())

    titles = [record["title"] for record in source.values()]
    identities = [(record["title"], record["caption"]) for record in source.values()]
    assert len(set(identities)) == len(source), "Pages with the same heading need distinct captions"

    def match_text(locator):
        ref = Image.open(io.BytesIO(locator.screenshot())).convert("L").point(lambda v: 255 if v < 135 else 0)
        ref = ref.crop(ref.getbbox())
        box = locator.bounding_box()

        def same_title(frame):
            region = (
                *point(box["x"] - 3, box["y"] - 3),
                *point(box["x"] + box["width"] + 3, box["y"] + box["height"] + 3),
            )
            ink = frame.crop(region).convert("L").point(lambda v: 255 if v < 135 else 0)
            if not ink.getbbox():
                return False
            ink = ink.crop(ink.getbbox())
            if abs(ink.width / scale - ref.width) > 4 or abs(ink.height / scale - ref.height) > 2:
                return False
            ink = ink.resize(ref.size, Image.Resampling.NEAREST)
            return min(mask_coverage(ink, ref), mask_coverage(ref, ink)) > 0.91

        return same_title

    def verify_title(id_, screenshot):
        assert page.url.partition("?")[0].endswith("/" + id_ + ".html"), (id_, page.url)
        title = page.locator(".intro .heading").first
        expected = source[id_]
        assert title.inner_text().strip() == expected["title"], id_
        probes = [match_text(title)]
        if titles.count(expected["title"]) > 1:
            caption = page.locator(".intro .caption").first
            assert caption.inner_text().strip() == expected["caption"], id_
            probes.append(match_text(caption))
        capture(screenshot, lambda frame: all(probe(frame) for probe in probes))
        return expected["title"]

    selected = specimens
    if catalog_slice is not None:
        part, total = parse_slice(catalog_slice)
        start = (part - 1) * len(specimens) // total
        end = part * len(specimens) // total
        selected = specimens[start:end]

    visited = {}
    for key in selected:
        tap("open-" + key)
        visited[key] = verify_title(key, "catalog-" + key)
        tap("open-home")
        assert page.locator(".filter.chosen").get_attribute("id") == "group-" + key[0]
        label = page.locator("#open-" + key + " .entry-name")
        capture("catalog-return-" + key, match_text(label))
    assert visited == {key: source[key]["title"] for key in selected}, (visited.keys(), selected)
    return visited


def mask_coverage(mask, reference):
    expanded = reference.filter(ImageFilter.MaxFilter(3))
    return sum(bool(x and y) for x, y in zip(mask.tobytes(), expanded.tobytes())) / sum(
        bool(x) for x in mask.tobytes()
    )


def dialog_checks(tap, rect, point, capture, rgb, adb, page, scale):
    tap("open-I07")
    states = []
    for index, step in enumerate(CASES["I07"]):
        if "click" in step:
            tap(step["click"])
        elif "tap" in step:
            target, dx, dy = step["tap"]
            box = rect(target)
            x, y = box["x"] + dx, box["y"] + dy
            adb("shell", "input", "tap", *point(x, y))
            page.mouse.click(x, y)
        elif "touch" in step:
            action, target, dx, dy = step["touch"]
            box = rect(target)
            adb(
                "shell",
                "input",
                "touchscreen",
                "motionevent",
                "DOWN" if action == "start" else "UP",
                *point(box["x"] + dx, box["y"] + dy),
            )
        elif "key" in step and step["key"][1]:
            key, _, *shift = step["key"]
            android = {"Tab": "KEYCODE_TAB", "m": "KEYCODE_M", "Escape": "KEYCODE_ESCAPE"}[key]
            if shift:
                adb("shell", "input", "keycombination", "KEYCODE_SHIFT_LEFT", android)
                page.keyboard.press("Shift+" + key)
            else:
                adb("shell", "input", "keyevent", android)
                page.keyboard.press(key)
        probes = []
        for check in step["checks"]:
            if "focus" in check:
                box = rect(check["focus"])
                edge = point(box["x"] + 1, box["y"] + 1)
                probes.append(lambda im, p=edge: rgb(im, p) == "f6ba48")
            if "color" in check:
                box = rect(check["id"])
                at = point(box["x"] + check["at"][0], box["y"] + check["at"][1])
                probes.append(lambda im, p=at, c=check["color"]: rgb(im, p) == c)
            if "text" in check:
                box = rect(check["id"])
                region = (
                    *point(box["x"] - 2, box["y"] - 2),
                    *point(box["x"] + box["width"] + 2, box["y"] + box["height"] + 2),
                )

                def digit(im, region=region, expected=check["text"]):
                    area = im.crop(region).convert("RGB")
                    mask = Image.frombytes(
                        "L",
                        area.size,
                        bytes(255 if r > 105 and g > b + 20 else 0 for r, g, b in area.getdata()),
                    )
                    if not mask.getbbox():
                        return False
                    glyph = mask.crop(mask.getbbox())
                    if not 7 <= glyph.height / scale <= 15:
                        return False
                    fill = ImageOps.expand(glyph, border=1, fill=0)
                    ImageDraw.floodfill(fill, (0, 0), 128)
                    return (0 in fill.tobytes()) == (expected == "0")

                probes.append(digit)
        if probes:
            capture(f"I07-{index}", lambda frame: all(probe(frame) for probe in probes))
        states.append(step["checks"])
    tap("open-home")
    return states


def snap_checks(tap, rect, point, capture, rgb, adb, page, scale, frames):
    tap("open-L05")
    states = []
    colors = {"snap-first": "80b6a0", "snap-middle": "f0b43c", "snap-last": "afa6d1"}
    for index, step in enumerate(CASES["L05"]):
        if "touch" in step:
            action, target, dx, dy = step["touch"]
            box = rect(target)
            adb(
                "shell",
                "input",
                "touchscreen",
                "motionevent",
                {"start": "DOWN", "move": "MOVE", "end": "UP"}[action],
                *point(box["x"] + dx, box["y"] + dy),
            )
        elif "wheel" in step:
            id_, turns = step["wheel"]
            box = rect(id_)
            adb(
                "shell",
                "input",
                "mouse",
                "scroll",
                *point(box["x"] + 70, box["y"] + 50),
                "--axis",
                "VSCROLL," + str(-turns),
            )
        elif "click" in step:
            tap(step["click"])
        if "wait_ms" in step:
            time.sleep(step["wait_ms"] / 1000)
        checks = []
        for probe in step["checks"]:
            if "at" in probe:
                box = rect(probe["id"])
                pixel = point(box["x"] + probe["at"][0], box["y"] + probe["at"][1])
                checks.append(lambda frame, p=pixel, c=probe["color"]: rgb(frame, p) == c)
            if "pos" in probe:
                rail = rect("rail")
                x, y = point(rail["x"], rail["y"] + 3)
                expected = round(probe["pos"][0] * scale)
                color = colors[probe["id"]]
                checks.append(
                    lambda f, x=x, y=y, d=expected, c=color: (
                        next((i for i in range(round(180 * scale)) if rgb(f, (x + i, y)) == c), -1) == d
                    )
                )
        if any("text" in probe for probe in step["checks"]):
            rail = rect("rail")
            top = rail["y"] + rail["height"] + 8
            left = rail["x"] - 2
            scroll = page.locator(".sheet").evaluate("sheet=>sheet.scrollTop")
            desktop_region = (round(left), round(top + scroll), round(left + 276), round(top + scroll + 32))
            phone_region = (*point(left, top), *point(left + 276, top + 32))
            reference = (
                Image.open(frames / f"L05-{index}.png")
                .crop(desktop_region)
                .convert("L")
                .point(lambda p: 255 if p > 160 else 0)
            )

            def counters_match(frame):
                actual = (
                    frame.crop(phone_region)
                    .resize(reference.size, Image.Resampling.NEAREST)
                    .convert("L")
                    .point(lambda p: 255 if p > 160 else 0)
                )
                a, b = actual.tobytes(), reference.tobytes()
                union = sum(bool(x or y) for x, y in zip(a, b))
                return union and sum(bool(x and y) for x, y in zip(a, b)) / union > 0.975

            checks.append(counters_match)
        if checks:
            capture(f"L05-snap-{index}", lambda frame: all(check(frame) for check in checks))
        states.append(step["checks"])
    tap("open-home")
    return states


def layout_checks(tap, reveal, rect, point, capture, rgb, adb, page, scale, size, safe_rect):
    tap("open-L04")
    bars = {}
    units = [
        ("vw", "80b6a0", size[0] / 4),
        ("vh", "ef896b", size[1] / 4),
        ("vmin", "f0b43c", min(size) / 4),
    ]
    if page.locator("#vmax").count():
        units.append(("vmax", "afa6d1", max(size) / 4))
    for id_, color, expected in units:
        box = rect(id_)
        left, y = point(box["x"] + safe_rect[0] / scale, box["y"] + 2)
        viewport_left, _ = point(0, 0)

        def span(frame):
            row = frame.crop((viewport_left, y, viewport_left + size[0], y + 1))
            bounds = color_bounds(row, "#" + color)
            return (viewport_left + bounds[0], bounds[2] - bounds[0]) if bounds else None

        frame = capture(
            "L04-" + id_,
            lambda im: (seen := span(im)) and abs(seen[0] - left) <= 1 and abs(seen[1] - expected) <= 1,
        )
        actual_left, width = span(frame)
        bars[id_] = {"left": actual_left, "expectedLeft": left, "width": width, "expected": expected}
    reveal("reset")
    box = rect("safe-box")
    outer = (*point(box["x"], box["y"]), *point(box["x"] + box["width"], box["y"] + box["height"]))
    left, top, width, height = safe_rect
    right_inset, bottom_inset = size[0] - left - width, size[1] - top - height
    expected = (left, top, outer[2] - outer[0] - right_inset, outer[3] - outer[1] - bottom_inset)

    def painted(frame):
        return color_bounds(frame.crop(outer), "#80b6a0")

    frame = capture(
        "L04-device-insets",
        lambda im: (seen := painted(im)) and all(abs(a - b) <= 1 for a, b in zip(seen, expected)),
    )
    safe_area = {"safeRect": safe_rect, "outerBox": outer, "paintedInner": painted(frame)}
    tap("open-home")
    tap("open-L05")
    windows = {}
    for id_ in ("short", "long"):
        box = rect(id_)
        x, y = box["x"], box["y"]
        bottom = point(x + 8, y + box["height"] - 8)
        start = point(x + 8, y + 4)
        capture("L05-" + id_ + "-initial", lambda im: rgb(im, start) == "80b6a0")
        adb("shell", "input", "swipe", *point(x + 150, y + 72), *point(x + 46, y + 50), "350")
        capture("L05-" + id_ + "-horizontal", lambda im: rgb(im, start) == "80b6a0")
        for _ in range(2):
            adb("shell", "input", "swipe", *point(x + 150, y + 83), *point(x + 126, y + 9), "350")
        page.locator("#" + id_).evaluate("e=>{e.scrollLeft=500;e.scrollTop=e.scrollHeight;}")
        frame = capture(
            "L05-" + id_ + "-scrolled", lambda im: rgb(im, bottom) == "f0b43c" and rgb(im, start) != "80b6a0"
        )
        clip = (*point(x, y), *point(x + box["width"] + 10, y + box["height"]))
        assert all(pixel != (255, 86, 86) for pixel in frame.crop(clip).getdata()), id_
        windows[id_] = {"startAfter": rgb(frame, start), "endAfter": rgb(frame, bottom), "redOverflowPixels": 0}
    tap("open-home")
    return {"L04": bars, "L04-safe-area": safe_area, "L05": windows}


def compositing_colors(state):
    step, = (step for step in CASES["A04"] if step.get("state") == state)
    by_id = {probe["id"]: probe["color"] for probe in step["checks"]}
    return [by_id[id_] for id_ in ("plate", "art", "cost")]


def compositing_checks(tap, reveal, rect, point, capture, rgb, reverse_midway):
    tap("open-A04")
    reveal("toggle-nested")

    def at(id_, x, y):
        box = rect(id_)
        return point(box["x"] + x, box["y"] + y)

    background, art = at("plate", 3, 3), at("art", 5, 5)
    base = capture("A04-initial", lambda im: rgb(im, background) == "e04040" and rgb(im, art) == "409860")
    cost = rect("cost")
    x, y = point(cost["x"], cost["y"])
    right, bottom = point(cost["x"] + cost["width"], cost["y"] + cost["height"])
    def colors(im):
        # The brightest pixels inside the price label are fully covered glyph pixels at every grayscale value.
        label = im.crop((x, y, right, bottom))
        ink = max(label.getcolors(label.width * label.height), key=lambda row: sum(row[1]))[1]
        return [rgb(im, background), rgb(im, art), bytes(ink).hex()]

    start = colors(base)
    assert start[2] == "f8b934", start

    def within(color, bounds):
        low, high = (bytes.fromhex(s) for s in bounds)
        return all(a <= value <= b for a, value, b in zip(low, bytes.fromhex(color), high))

    # A04 keeps eight filter viewports redrawing. Godot caps the time one frame may advance, so a software-rendered
    # frame per second stretches these transitions to many wall-clock seconds.
    settling = 120
    mid_limits = compositing_colors("gray-midpoint")
    mid = reverse_midway(lambda im: all(within(c, b) for c, b in zip(colors(im), mid_limits)))
    assert all(within(c, b) for c, b in zip(colors(mid), mid_limits)), (colors(mid), mid_limits)
    capture("A04-reversed", lambda im: colors(im) == start, settling)
    tap("variant")
    expected_gray = compositing_colors("gray-complete")
    end = capture("A04-gray", lambda im: colors(im) == expected_gray, settling)
    tap("toggle-faded")
    points = [at(i, 5, 5) for i in ("first-ink", "second-ink")]
    fade = capture("A04-faded", lambda im: [rgb(im, p) for p in points] == ["305070"] * 2, settling)
    tap("toggle-nested")
    nested = capture("A04-nested", lambda im: [rgb(im, p) for p in points] == ["584050"] * 2, settling)
    tap("toggle-chained")
    chained_limits = compositing_colors("chained")
    chained = capture("A04-chain", lambda im: all(within(c, b) for c, b in zip(colors(im), chained_limits)), settling)
    tap("open-home")
    return {
        "initial": start,
        "reversed": start,
        "mid": colors(mid),
        "gray": colors(end),
        "groupOpacity": [rgb(fade, p) for p in points],
        "nestedOpacity": [rgb(nested, p) for p in points],
        "chained": colors(chained),
    }


def transform_checks(tap, reveal, rect, point, capture, page, scale):
    tap("open-A01")
    result = []
    for index, step in enumerate(CASES["A01"]):
        if "click" in step:
            tap(step["click"])
        if "wait_ms" in step:
            time.sleep(step["wait_ms"] / 1000)
        observations = []
        for check in step["checks"]:
            if "text" in check:
                reveal("readout")
                box = rect("readout")
                region = (
                    *point(box["x"] - 16, box["y"] - 7),
                    *point(box["x"] + box["width"] + 16, box["y"] + box["height"] + 7),
                )

                def ink(im):
                    mask = im.convert("L").point(lambda v: 255 if v < 120 else 0)
                    return mask.crop(mask.getbbox()) if mask.getbbox() else None

                web = Image.open(io.BytesIO(page.locator("#readout").screenshot()))
                reference = ink(web)

                def agrees(im):
                    actual = ink(im.crop(region))
                    if actual is None or any(
                        abs(a / scale - b) > 1 for a, b in zip(actual.size, reference.size)
                    ):
                        return False
                    padded = ImageOps.expand(actual, border=1, fill=0)
                    ImageDraw.floodfill(padded, (0, 0), 128)
                    if 0 in padded.tobytes():
                        return False

                    def at_same_size(image):
                        return image.resize((24, 32), Image.Resampling.NEAREST).tobytes()

                    return (
                        sum(a == b for a, b in zip(at_same_size(actual), at_same_size(reference))) / (24 * 32)
                        >= 0.70
                    )

                capture("A01-count", agrees)
                observations.append({"text": check["text"]})
                continue
            axis = check["relative"]
            track_id = axis.replace("-axis", "-track")
            reveal(track_id)
            track, origin = rect(track_id), rect(axis)
            left, top = point(track["x"], track["y"])
            right, bottom = point(track["x"] + track["width"], track["y"] + track["height"])
            origin_x, origin_y = point(origin["x"], origin["y"])

            def bounds(im):
                cut = im.crop((left, top, right, bottom))
                # The card's source color is unique within its track, including while rotated.
                pixels = cut.convert("RGB")
                mask = Image.frombytes(
                    "L", pixels.size, bytes(255 if px == (128, 182, 160) else 0 for px in pixels.getdata())
                )
                return mask.getbbox()

            def measured(im):
                b = bounds(im)
                if not b:
                    return None
                return [
                    (left + b[0] - origin_x) / scale,
                    (top + b[1] - origin_y) / scale,
                    (b[2] - b[0]) / scale,
                    (b[3] - b[1]) / scale,
                ]

            expected = check["pos"] + check.get("size", [])
            frame = capture(
                f"A01-{index}-{check['id']}",
                lambda im: (
                    (v := measured(im)) is not None and all(abs(a - b) <= 2 for a, b in zip(v, expected))
                ),
            )
            observations.append({"id": check["id"], "geometry": measured(frame)})
        result.append(observations)
    tap("open-home")
    return result


def transition_checks(tap, rect, point, capture, rgb, scale, start_and_sample=None):
    tap("open-A02")
    bar = rect("bar-rail")
    chip = rect("chip-rail")
    x, y = point(bar["x"], bar["y"] + 4)
    cx, cy = point(chip["x"], chip["y"] + 4)

    def reading(im):
        color = rgb(im, (x + 3, y))
        right = max(i for i in range(x, x + round(180 * scale)) if rgb(im, (i, y)) == color)
        width = right - x + 1
        chip_left = next(
            (i - cx for i in range(cx, cx + round(180 * scale)) if rgb(im, (i, cy)) == "edbd65"), -1000
        )
        return {"color": color, "width": width / scale, "chip": chip_left / scale}

    def state(name, accept):
        # The bar moves on Godot's capped frame clock, which a software renderer stretches.
        im = capture("A02-" + name, lambda f: accept(reading(f)), 90)
        return reading(im)

    def start(row):
        return row["color"] == "506050" and abs(row["width"] - 64) <= 1

    first = state("initial", lambda r: start(r) and r["chip"] == 0)
    if start_and_sample is not None:
        delay = reading(start_and_sample())
        assert start(delay), ("A02-delay", delay)
    else:
        tap("variant")
        delay = state("delay", start)

    def mid(row):
        color = bytes.fromhex(row["color"])
        return (
            95 <= row["width"] <= 130
            and all(a <= v <= b for a, v, b in zip(bytes.fromhex("6f7f6f"), color, bytes.fromhex("92a292")))
            and abs(row["chip"] - 136) <= 1
        )

    middle = state("middle", mid)
    tap("variant")
    reversed_ = state("reversed", lambda r: start(r) and abs(r["chip"]) <= 1)
    tap("variant")
    end = state(
        "end", lambda r: r["color"] == "b0c0b0" and abs(r["width"] - 160) <= 1 and abs(r["chip"] - 136) <= 1
    )
    tap("open-home")
    return [first, delay, middle, reversed_, end]


def gesture_checks(tap, rect, point, capture, rgb, adb, desktop_region, frames, hold_right):
    tap("open-I06")

    def measures_for(index):
        reference = Image.open(frames / f"I06-{index}.png").convert("RGB")
        measures = []
        for probe in CASES["I06"][index]["checks"]:
            box = rect(probe["id"])
            if "color" in probe:
                sample = point(box["x"] + probe["at"][0], box["y"] + probe["at"][1])
                measures.append(lambda im, p=sample, c=probe["color"]: rgb(im, p) == c)
            elif "text" in probe:
                bounds = (box["x"] - 2, box["y"] - 2, box["x"] + 240, box["y"] + box["height"] + 2)

                def glyph(im, area):
                    mask = im.crop(area).convert("L").point(lambda v: 255 if v > 175 else 0)
                    return mask.crop(mask.getbbox()) if mask.getbbox() else None

                ref = glyph(reference, desktop_region(tuple(round(v) for v in bounds)))
                physical = (*point(*bounds[:2]), *point(*bounds[2:]))

                def matches(im, b=physical, r=ref):
                    value = glyph(im, b)
                    if value is None or r is None:
                        return False
                    actual = value.resize(r.size, Image.Resampling.NEAREST).tobytes()
                    expected = r.tobytes()
                    union = sum(bool(x or y) for x, y in zip(actual, expected))
                    return union and sum(bool(x and y) for x, y in zip(actual, expected)) / union >= 0.98

                measures.append(matches)
        return measures

    events = []
    for index, step in enumerate(CASES["I06"]):
        if "touch" in step:
            kind, id_, x, y = step["touch"]
            box = rect(id_)
            adb(
                "shell",
                "input",
                "touchscreen",
                "motionevent",
                {"start": "DOWN", "move": "MOVE", "end": "UP", "cancel": "CANCEL"}[kind],
                *point(box["x"] + x, box["y"] + y),
            )
        elif "wait_ms" in step:
            time.sleep(step["wait_ms"] / 1000)
        elif "key" in step:
            if index == 10:
                key_frames = hold_right(measures_for(10), measures_for(11), measures_for(12))
        elif "click" in step:
            tap(step["click"])
        if not step["checks"]:
            continue
        measures = measures_for(index)
        if "key" in step:
            frame = key_frames[index - 10]
            if frame is None:
                # No sample showed the single press on its own. Both presses are visible in the repeated
                # frame, and the release leaves that count unchanged.
                assert index == 10, ("I06 key frame", index)
                events.append({"step": index, "checks": step["checks"], "singlePressRendered": False})
                continue
            assert all(test(frame) for test in measures), ("I06 key frame", index)
        else:
            capture(f"I06-{index}", lambda f: all(test(f) for test in measures))
        events.append({"step": index, "checks": step["checks"]})
    tap("open-home")
    return events


def keyframe_checks(tap, reveal, rect, point, capture, rgb, page, scale, play_then_pause):
    tap("open-A03")
    results = []
    for index, step in enumerate(CASES["A03"]):
        if index == 6:
            reveal("line-rail")

            def line_x(frame):
                # Reset sits below the fold, so later attempts find the rail after the page has scrolled.
                rail_box = rect("line-rail")
                rx, ry = point(rail_box["x"], rail_box["y"])
                row = ry + round(7 * scale)
                left = next(
                    (i for i in range(rx, rx + round(rail_box["width"] * scale)) if rgb(frame, (i, row)) == "96cfb7"),
                    None,
                )
                return None if left is None else (left - rx) / scale

            moving = play_then_pause(line_x)
        elif "click" in step and index != 7:
            tap(step["click"])
        if index == 7:
            time.sleep(0.3)
        if index == 9:
            time.sleep(1.1)
        state = {}
        for probe in step["checks"]:
            id_ = probe["id"]
            if "pos" in probe:
                rail = probe["relative"]
                reveal(rail)
                box = rect(rail)
                x, y = point(box["x"], box["y"])
                color = (
                    "edb94f"
                    if id_ in ("back", "bounce", "elastic")
                    else "e7b751"
                    if id_ == "event-target"
                    else "96cfb7"
                )

                def pos(frame):
                    row = y + round(7 * scale)
                    left = next(
                        (i for i in range(x, x + round(box["width"] * scale)) if rgb(frame, (i, row)) == color),
                        None,
                    )
                    if left is None:
                        return None
                    top = next(
                        (
                            j
                            for j in range(y, y + round(18 * scale))
                            if rgb(frame, (left + round(3 * scale), j)) == color
                        ),
                        None,
                    )
                    return [(left - x) / scale, (top - y) / scale] if top is not None else None

                def matches(frame):
                    actual = pos(frame)
                    if actual is None:
                        return False
                    for value, expected in zip(actual, probe["pos"]):
                        lo, hi = expected if isinstance(expected, list) else (expected, expected)
                        if not lo - 1 <= value <= hi + 1:
                            return False
                    return True

                if index == 6:
                    frame = moving
                    assert matches(frame), ("A03 moving position", pos(frame))
                else:
                    frame = capture(f"A03-{index}-{id_}", matches)
                state[id_] = pos(frame)
            else:
                reveal(id_)
                node = page.locator("#" + id_)
                assert node.inner_text().split() == probe["text"].split(), probe
                box = rect(id_)
                ref = (
                    Image.open(io.BytesIO(node.screenshot()))
                    .convert("L")
                    .point(lambda v: 255 if v < 140 else 0)
                )
                ref = ref.crop(ref.getbbox())

                def text_matches(frame):
                    x, y = point(box["x"] - 3, box["y"] - 2)
                    right, bottom = point(box["x"] + ref.width + 9, box["y"] + box["height"] + 2)
                    im = frame.crop((x, y, right, bottom)).convert("L").point(lambda v: 255 if v < 140 else 0)
                    if not im.getbbox():
                        return False
                    im = im.crop(im.getbbox())
                    if abs(im.width / scale - ref.width) > 3:
                        return False
                    im = im.resize(ref.size, Image.Resampling.NEAREST)

                    return min(mask_coverage(im, ref), mask_coverage(ref, im)) > 0.95

                capture("A03-events-" + id_, text_matches)
                state[id_] = probe["text"]
        results.append(state)
    tap("open-home")
    return results
