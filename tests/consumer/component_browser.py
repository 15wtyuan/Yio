import argparse
import json
from math import ceil, floor
from pathlib import Path
from PIL import Image
from playwright.sync_api import sync_playwright

parser=argparse.ArgumentParser()
parser.add_argument("page",type=Path)
parser.add_argument("image",type=Path)
parser.add_argument("--browser")
args=parser.parse_args()
with sync_playwright() as play:
    browser=play.chromium.launch(executable_path=args.browser)
    page=browser.new_page(viewport={"width":320,"height":180},device_scale_factor=1)
    page.goto(args.page.resolve().as_uri())
    for host, label, filename in (("first","Map","a.png"),("second","Lamp","b.png"),("fallback","Default","b.png")):
        card=page.locator("#"+host)
        assert label in card.inner_text()
        assert card.locator("img").get_attribute("src").endswith(filename)
        assert card.locator("small-badge [data-yio-comp=small-badge]").count()==1
    color=lambda id: page.locator("#"+id+" [part=title]").evaluate("e => getComputedStyle(e).color")
    assert color("first")=="rgb(224, 161, 73)" and color("second")=="rgb(217, 228, 192)"
    page.locator("#first").evaluate("e=> e.classList.remove('hot')")
    assert color("first")==color("second")
    page.locator("#first").evaluate("e=> e.classList.add('hot')")
    assert round(page.locator("#fill").bounding_box()["width"])==25
    page.locator("#progress").evaluate("e=>e.setAttribute('aria-valuenow','75')")
    assert round(page.locator("#fill").bounding_box()["width"])==75
    runs = json.loads((args.image.parent / "cards-projection.json").read_text())
    assert [run["id"] for run in runs] == ["map-link", "bag-link"]
    assert runs[1]["y"] - runs[0]["y"] >= 19
    page.evaluate("""() => {
        window.linkEvents = [];
        document.getElementById('note').addEventListener('click', event => {
            const link = event.target.closest('a');
            if (link) { event.preventDefault(); linkEvents.push(link.getAttribute('href')); }
        });
    }""")
    regions = []
    for run in runs:
        link = page.locator("#" + run["id"])
        rect = link.bounding_box()
        assert abs(rect["x"] - run["x"]) < 2 and abs(rect["y"] - run["y"]) < 4, (rect, run)
        assert abs(rect["width"] - run["w"]) < 2, (rect, run)
        regions.append(rect)
        link.click()
    assert page.evaluate("linkEvents") == ["open-map", "open-bag"]
    page.screenshot(path=str(args.image))
    browser.close()
for filename in (args.image, args.image.parent / "cards-godot-projection.png"):
    with Image.open(filename) as frame:
        for region in regions:
            x, y, w, h = (region[k] for k in ("x", "y", "width", "height"))
            pixels = frame.crop((floor(x), floor(y), ceil(x+w), ceil(y+h))).convert("RGB")
            cyan = sum(count for count, (r, g, b) in pixels.getcolors(pixels.width * pixels.height)
                       if g > 120 and b > 140 and g-r > 65)
            assert cyan >= 12, (filename, region, cyan)
print("YIO_COMPONENT_BROWSER_OK")
