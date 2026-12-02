import json
import math
from PIL import Image


SIZES = {"wide": (960, 540), "narrow": (560, 780), "square": (640, 640)}
MODES = ("letterbox", "fit-width", "fit-height")
INSETS = {"left": 24, "top": 18, "right": 12, "bottom": 10}
SCALED_SIZES = {"double": (1920, 1280), "phone": (3168, 1440)}


def browser_adaptation(browser, base, directory):
    presets = [dict(id=name, name=name, w=w, h=h, safe=INSETS, custom=True)
               for name, (w, h) in SIZES.items()]
    presets.extend(dict(id=name, name=name, w=w, h=h, safe={"left": 160}, custom=True)
                   for name, (w, h) in SCALED_SIZES.items())
    shell = browser.new_page(viewport={"width": 1500, "height": 980})
    shell.add_init_script("localStorage.setItem('yioPreview.customResolutions', " +
                          json.dumps(json.dumps(presets)) + ")")
    shell.goto(base.rstrip("/") + "/#/museum/L04", wait_until="networkidle")
    frame = shell.frame_locator("#frame")
    frame.locator("#safe-inner").wait_for()
    shell.locator("#fit-window").uncheck()
    shell.locator("#safe-area").uncheck()
    readings = {}
    for name in SIZES:
        shell.locator("#preset").select_option(name)
        for mode in MODES:
            control = frame.locator("#mode-" + mode)
            center = control.evaluate("""async e => {
                await document.fonts.ready;
                e.scrollIntoView({block:'nearest'});
                const r = e.getBoundingClientRect();
                return [(r.x+r.width/2)/innerWidth, (r.y+r.height/2)/innerHeight];
            }""")
            viewport = shell.locator("#frame").bounding_box()
            shell.mouse.click(viewport["x"] + center[0] * viewport["width"],
                              viewport["y"] + center[1] * viewport["height"])
            assert shell.locator("#match").input_value() == mode
            assert frame.locator("#mode-reading").inner_text() == mode
            rects = frame.locator("#safe-inner").evaluate("""async () => {
                await document.fonts.ready;
                await new Promise(requestAnimationFrame);
                const rect = id => document.getElementById(id).getBoundingClientRect();
                const outer = rect('safe-box'), inner = rect('safe-inner');
                return {root:[innerWidth, innerHeight],
                    titleFontPx:parseFloat(getComputedStyle(document.getElementById('viewport-title')).fontSize),
                    lengths:['vw','vh','vmin','vmax'].map(id => rect(id).width),
                    box:[outer.x,outer.y,outer.width,outer.height],
                    safe:[inner.left-outer.left,inner.top-outer.top,
                          outer.right-inner.right,outer.bottom-inner.bottom]};
            }""")
            rects.update(shell.locator("#frame").evaluate("""node => {
                const frame = node.getBoundingClientRect(), device = node.parentElement.getBoundingClientRect();
                return {origin:[frame.left-device.left, frame.top-device.top],
                    scale:frame.width/parseFloat(node.style.width)};
            }"""))
            key = f"{name}-{mode}"
            readings[key] = rects
            shell.locator("#device").screenshot(path=directory / f"L04-{key}.png")
    check_scaled_preview(shell, frame, directory / "scale")
    shell.close()
    (directory / "L04-viewport.json").write_text(json.dumps(readings), encoding="utf-8")


def check_scaled_preview(shell, frame, directory):
    directory.mkdir(exist_ok=True)
    shell.set_viewport_size({"width": 3700, "height": 1660})
    results = {}
    for name, (w, h) in SCALED_SIZES.items():
        shell.locator("#preset").select_option(name)
        for mode in MODES:
            shell.locator("#match").select_option(mode)
            scale = {"fit-width": w / 960, "fit-height": h / 640,
                     "letterbox": min((w - 160) / 960, h / 640)}[mode]
            ox, oy = (160 + (w - 160 - 960 * scale) / 2, (h - 640 * scale) / 2) if mode == "letterbox" else (0, 0)
            box, button = frame.locator("#safe-box").evaluate("""async e => {
                await document.fonts.ready;
                const sheet = document.querySelector('.sheet');
                sheet.scrollTop = sheet.scrollHeight;
                await new Promise(requestAnimationFrame);
                return [e, document.getElementById('reset')].map(n => n.getBoundingClientRect().toJSON());
            }""")
            key = f"{name}-{mode}"
            device = shell.locator("#device")
            device.screenshot(path=directory / (key + ".png"))
            with Image.open(directory / (key + ".png")) as capture:
                assert capture.size == (w, h), (key, capture.size)
                image = capture.convert("RGB")
                x, y = round(ox + box["x"] * scale), round(oy + (box["y"] + box["height"] / 2) * scale)
                strip = [image.getpixel((px, y)) for px in range(x - 4, x + 166)]
                orange, green = (239, 137, 107), (128, 182, 160)
                expected = 0 if mode == "letterbox" else 160
                start = strip.index(orange if expected else green)
                end = strip.index(green, start)
                assert abs(start - 4) <= 1, (key, start)
                assert end - start == expected and strip[start:end] == [orange] * expected, (key, start, end)
            bounds = device.bounding_box()
            with shell.expect_event("framenavigated", predicate=lambda f: f.parent_frame == shell.main_frame):
                shell.mouse.click(bounds["x"] + ox + (button["x"] + button["width"] / 2) * scale,
                                  bounds["y"] + oy + (button["y"] + button["height"] / 2) * scale)
            frame.locator("#safe-box").wait_for()
            # Reset navigates the iframe. Its deferred game script and the shell's load handler
            # must finish applying the new page layout before the next device measurement.
            shell.wait_for_load_state("networkidle")
            results[key] = dict(scale=scale, scanY=y, firstX=x-4+start, greenX=x-4+end,
                                orangePixels=end-start, hitReset=True)
    (directory / "readings.json").write_text(json.dumps(results, indent=2), encoding="utf-8")


def compare_adaptation(evidence):
    expected_modes = {f"{name}-{mode}" for name in SIZES for mode in MODES}
    all_results = {}
    left, top, right, bottom = (INSETS[k] for k in ("left", "top", "right", "bottom"))
    for platform in ("godot", "browser"):
        directory = evidence / platform
        results = json.loads((directory / "L04-viewport.json").read_text(encoding="utf-8"))
        assert results.keys() == expected_modes, (platform, results.keys())
        for name, (w, h) in SIZES.items():
            for mode in MODES:
                key = f"{name}-{mode}"
                row = results[key]
                if mode == "letterbox":
                    scale = min((w-left-right)/960, (h-top-bottom)/640)
                    rw, rh = 960, 640
                    ox = left + (w-left-right-rw*scale)/2
                    oy = top + (h-top-bottom-rh*scale)/2
                    safe = [0, 0, 0, 0]
                else:
                    scale = w/960 if mode == "fit-width" else h/640
                    rw, rh = w/scale, h/scale
                    ox, oy = 0, 0
                    safe = [value/scale for value in (left, top, right, bottom)]
                expected = dict(root=[rw, rh], origin=[ox, oy], safe=safe,
                                lengths=[n/4 for n in (rw, rh, min(rw,rh), max(rw,rh))])
                for field, values in expected.items():
                    for actual, value in zip(row[field], values, strict=True):
                        assert abs(actual-value) <= 1.05, (platform, key, field, actual, value)
                assert math.isclose(row["scale"], scale, abs_tol=0.0001), (platform, key, row)
                assert abs(row["titleFontPx"] - min(rw, rh) * 0.045) <= 0.05, (platform, key, row["titleFontPx"])
                x, y, bw, bh = row["box"]
                with Image.open(directory / f"L04-{key}.png") as frame:
                    image = frame.convert("RGB")
                    assert image.size == (w, h), (platform, key, image.size)
                    def color(px, py):
                        return bytes(image.getpixel((int(ox+(x+px)*scale),
                                                     int(oy+(y+py)*scale)))).hex()
                    assert color(bw/2, bh/2) == "80b6a0", (platform, key, "center")
                    for px, py in ((2,bh/2), (bw/2,2), (bw-2,bh/2), (bw/2,bh-2)):
                        edge = "80b6a0" if mode == "letterbox" else "ef896b"
                        assert color(px,py) == edge, (platform, key, (px,py), color(px,py), edge)
                    if mode == "letterbox":
                        outside = image.getpixel((1, 1))
                        for point in ((w-2,1),(1,h-2),(w-2,h-2)):
                            assert image.getpixel(point) == outside, (platform, key, point)
                        assert bytes(outside).hex() != "e5eadf", (platform, key, "letterbox")
                        for dx, dy in ((12,12), (rw-12,12), (12,rh-12), (rw-12,rh-12)):
                            pixel = image.getpixel((int(ox+dx*scale), int(oy+dy*scale)))
                            assert bytes(pixel).hex() == "e5eadf", (platform, key, (dx,dy), pixel)
        all_results[platform] = results
    (evidence / "L04-viewport.json").write_text(json.dumps(all_results, indent=2), encoding="utf-8")
