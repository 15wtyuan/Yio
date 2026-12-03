import io
from contextlib import ExitStack
from pathlib import Path
from PIL import Image
from museum_type import design_crop, verify_ink


def probe_node(page, probe):
    scope = page
    parents = probe.get("scope", [])
    for parent in [parents] if isinstance(parents, str) else parents:
        scope = scope.locator("#" + parent)
    return scope.locator("#" + probe["id"])


def wait_for_controls(page, modules):
    page.wait_for_function("document.documentElement.dataset.museumNavigationReady === 'true'")
    for path in modules:
        # A dynamic simulation import can still be pending after the document load event.
        page.wait_for_function("src => performance.getEntriesByName(new URL(src, location.href).href).length > 0", arg=path)
        page.evaluate("src => import(new URL(src, location.href).href).then(() => undefined)", path)


def browser_cases(page, home, cases, evidence, *, freeze_measurements=False):
    results = {}
    museum = Path(__file__).resolve().parents[2] / "examples/museum/ui/museum"
    for specimen, steps in cases.items():
        page.goto(home, wait_until="networkidle")
        page.wait_for_function("document.getElementById('matches')?.textContent.length > 0")
        page.locator("#group-" + specimen[0]).click()
        with page.expect_navigation(wait_until="networkidle"):
            page.locator("#open-" + specimen).click()
        modules = [path for path in (f"preview/pages/{specimen}.js", f"{specimen}.preview.js") if (museum / path).is_file()]
        wait_for_controls(page, modules)
        results[specimen] = _browser_steps(page, specimen, steps, modules, evidence, freeze_measurements)
    return results


def _browser_steps(page, specimen, steps, modules, evidence, freeze_measurements):
    with ExitStack() as sessions:
        timeline = page.context.new_cdp_session(page) if freeze_measurements else None
        if timeline:
            sessions.callback(timeline.detach)
            timeline.send("Animation.enable")
            sessions.callback(timeline.send, "Animation.setPlaybackRate", {"playbackRate": 1})
        touch = None
        states = []
        for step in steps:
            if timeline:
                timeline.send("Animation.setPlaybackRate", {"playbackRate": 1})
            if "reveal" in step:
                page.locator("#" + step["reveal"]).scroll_into_view_if_needed()
            if "mouse" in step:
                action, id_, x, y = step["mouse"]
                box = page.locator("#"+id_).bounding_box()
                page.mouse.move(box["x"]+x, box["y"]+y)
                if action == "down": page.mouse.down()
                if action == "up": page.mouse.up()
            if "wheel" in step:
                id_, turns = step["wheel"]
                box = page.locator("#" + id_).bounding_box()
                page.mouse.move(box["x"]+box["width"]/2, box["y"]+box["height"]/2)
                page.mouse.wheel(0, turns * 80)
            if "touch" in step:
                if touch is None:
                    touch = page.context.new_cdp_session(page)
                    sessions.callback(touch.detach)
                    touch.send("Emulation.setTouchEmulationEnabled", {"enabled":True})
                    sessions.callback(touch.send, "Emulation.setTouchEmulationEnabled", {"enabled":False})
                action, id_, x, y = step["touch"]
                box = page.locator("#"+id_).bounding_box()
                points = [] if action in ("end","cancel") else [
                    {"x":box["x"]+x, "y":box["y"]+y, "id":1}]
                touch.send("Input.dispatchTouchEvent", {"type":"touch"+action.title(), "touchPoints":points})
            click_text = {}
            if "click" in step:
                button = page.locator("#" + step["click"])
                if step["click"] == "reset":
                    with page.expect_navigation(wait_until="networkidle"):
                        button.click()
                    wait_for_controls(page, modules)
                elif specimen == "I10":
                    # The progress bar reverses in rAF. Read both labels after the click handler,
                    # before screenshot encoding or a second Playwright round trip advances it.
                    ids = [check["id"] for check in step["checks"] if "text" in check]
                    snapshot = button.evaluate_handle("""(button, ids) => {
                        const values = {};
                        button.addEventListener('click', () => {
                            for (const id of ids) values[id] = document.getElementById(id).innerText;
                        }, {once: true});
                        return values;
                    }""", ids)
                    button.click()
                    click_text = snapshot.json_value()
                    snapshot.dispose()
                    assert click_text.keys() == set(ids)
                else:
                    button.click()
            if "key" in step:
                code, pressed, *shift = step["key"]
                if shift and shift[0]: page.keyboard.down("Shift")
                (page.keyboard.down if pressed else page.keyboard.up)(code)
                if shift and shift[0]: page.keyboard.up("Shift")
            if "text_input" in step:
                page.keyboard.insert_text(step["text_input"])
            if "tap" in step:
                id_, x, y = step["tap"]
                box = page.locator("#" + id_).bounding_box()
                page.mouse.click(box["x"] + x, box["y"] + y)
            if timeline:
                # Newly toggled CSS transitions acquire their start time on the next rendered frame.
                page.evaluate("async () => { await Promise.all(document.getAnimations().map(a => a.ready)); }")
            if "wait_ms" in step:
                page.wait_for_timeout(step["wait_ms"])
            if timeline:
                # Screenshot encoding and per-node reads must not advance the next relative wait.
                timeline.send("Animation.setPlaybackRate", {"playbackRate": 0})
            for probe in step["checks"]:
                probe_node(page, probe).wait_for(state="attached")
            page.wait_for_function("""() => Array.from(document.querySelectorAll('link[rel=stylesheet]'),
                link => link.sheet !== null).every(Boolean)""")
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
                node = probe_node(page, probe)
                rect = node.bounding_box()
                reading = {}
                if "focus" in probe:
                    reading["focus"] = page.evaluate("document.activeElement.id")
                if "size" in probe:
                    reading["size"] = [rect["width"], rect["height"]]
                if "relative" in probe:
                    root = page.locator("#" + probe["relative"]).bounding_box()
                    reading["pos"] = [rect["x"] - root["x"], rect["y"] - root["y"]]
                if "ink" in probe:
                    reading["inkRect"] = [rect["x"], rect["y"], rect["x"] + rect["width"], rect["y"] + rect["height"]]
                if "ellipsis" in probe:
                    reference = page.locator("#ellipsis-reference").bounding_box()
                    reading["glyphBoxes"] = [[b[k] for k in ("x", "y", "width", "height")] for b in (rect, reference)]
                if "at" in probe:
                    x, y = probe["at"]
                    reading["color"] = bytes(image.getpixel((int(rect["x"] + x), int(rect["y"] + y)))).hex()
                if "text" in probe:
                    reading["text"] = click_text[probe["id"]] if probe["id"] in click_text else node.inner_text()
                observations.append(reading)
            states.append(observations)
        return states


def ends_with_ellipsis(png, boxes, scale=1):
    def ink(rect):
        x, y, w, h = rect
        row = design_crop(png, (x, y, x + w, y + h), scale)
        mask = row.convert("L").point(lambda level: 255 if level < 110 else 0)
        return mask.crop(mask.getbbox()) if mask.getbbox() else mask

    actual, marker = (ink(rect) for rect in boxes)
    def columns(image):
        return [x for x in range(image.width) if image.crop((x,0,x+1,image.height)).getbbox()]

    expected = columns(marker)
    for width in range(max(1, marker.width-1), min(actual.width, marker.width+1) + 1):
        strip = actual.crop((actual.width-width, 0, actual.width, actual.height))
        if not strip.getbbox():
            continue
        ending = strip.crop(strip.getbbox())
        if abs(ending.height-marker.height) > 1:
            continue
        observed = columns(ending)
        if len(expected) == len(observed) and all(abs(a-b) <= 1 for a,b in zip(expected, observed)):
            return True
    return False


def verify_cases(cases, results, platform, frames):
    assert cases.keys() == results.keys(), (platform, results.keys())
    for id_, steps in cases.items():
        for index, (step, observations) in enumerate(zip(steps, results[id_], strict=True)):
            for probe, result in zip(step["checks"], observations, strict=True):
                if "ink" in probe:
                    verify_ink(frames, id_, index, probe, result, results, cases)
                if "ellipsis" in probe:
                    with Image.open(frames / f"{id_}-{index}.png") as image:
                        found = ends_with_ellipsis(image, result["glyphBoxes"], result.get("rasterScale", 1))
                    assert found == probe["ellipsis"], f"{platform} {id_} #{probe['id']} ellipsis: {found}"
                    result["ellipsis"] = found
                for key in ("color", "size", "pos", "text", "focus"):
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
