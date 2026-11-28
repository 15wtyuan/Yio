import io
from PIL import Image


def browser_cases(page, home, cases, evidence):
    results = {}
    for specimen, steps in cases.items():
        page.goto(home, wait_until="networkidle")
        page.locator("#group-" + specimen[0]).click()
        page.locator("#open-" + specimen).click()
        states = []
        for step in steps:
            if "click" in step:
                page.locator("#" + step["click"]).click()
            if "tap" in step:
                id_, x, y = step["tap"]
                box = page.locator("#" + id_).bounding_box()
                page.mouse.click(box["x"] + x, box["y"] + y)
            if "wait_ms" in step:
                page.wait_for_timeout(step["wait_ms"])
            page.evaluate("document.fonts.ready")
            page.evaluate("Promise.all(Array.from(document.images, img => img.decode()))")
            page.evaluate("""async () => {
                const urls = new Set();
                for (const node of document.querySelectorAll('[id]')) {
                    const match = /^url\\("(.*)"\\)$/.exec(getComputedStyle(node).backgroundImage);
                    if (match && node.getClientRects().length) urls.add(match[1]);
                }
                await Promise.all(Array.from(urls, async url => {
                    const image = new Image();
                    image.src = url;
                    await image.decode();
                }));
            }""")
            image = Image.open(io.BytesIO(page.screenshot(path=evidence / f"{specimen}-{len(states)}.png"))).convert("RGB")
            observations = []
            for probe in step["checks"]:
                scope = page.locator("#" + probe["scope"]) if "scope" in probe else page
                node = scope.locator("#" + probe["id"])
                rect = node.bounding_box()
                reading = {}
                if "size" in probe:
                    reading["size"] = [rect["width"], rect["height"]]
                if "relative" in probe:
                    root = page.locator("#" + probe["relative"]).bounding_box()
                    reading["pos"] = [rect["x"] - root["x"], rect["y"] - root["y"]]
                if "at" in probe:
                    x, y = probe["at"]
                    reading["color"] = bytes(image.getpixel((int(rect["x"] + x), int(rect["y"] + y)))).hex()
                if "text" in probe:
                    reading["text"] = node.inner_text()
                observations.append(reading)
            states.append(observations)
        results[specimen] = states
    return results


def verify_cases(cases, results, platform):
    assert cases.keys() == results.keys(), (platform, results.keys())
    for id_, steps in cases.items():
        for step, observations in zip(steps, results[id_], strict=True):
            for probe, result in zip(step["checks"], observations, strict=True):
                for key in ("color", "size", "pos", "text"):
                    if key not in probe:
                        continue
                    expect, actual = probe[key], result[key]
                    if key in ("size", "pos"):
                        passed = all((x[0] <= y <= x[1]) if isinstance(x, list) else abs(x-y) <= 0.6
                                     for x,y in zip(expect, actual, strict=True))
                    elif key == "color" and isinstance(expect, list):
                        low, high = (bytes.fromhex(value) for value in expect)
                        passed = all(a <= value <= b for a,value,b in zip(low, bytes.fromhex(actual), high, strict=True))
                    else:
                        passed = expect == actual
                    if not passed:
                        raise AssertionError(f"{platform} {id_} #{probe['id']} {key}: {actual} (expected {expect})")
