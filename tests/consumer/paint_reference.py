import argparse
import json
from pathlib import Path

from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright


def compare(reference, output, browser_path):
    regions = {"image": (10,12,48,50), "nineSlice": (62,12,144,50),
               "gradient": (154,12,298,50), "shadowBorderLayers": (4,65,132,148),
               "filter": (147,72,187,112), "nestedClip": (203,66,298,136),
               "functionalBorders": (12,148,84,170), "inlineCascade": (196,145,292,171)}
    anchors = [(8,8),(18,20),(40,20),(18,42),(40,42),(63,13),(81,13),(90,27),(53,100),(164,91),
               (220,90),(257,106),(296,103),(35,149),(13,158),(196,145),(258,158),(279,158)]
    result = []
    with sync_playwright() as play:
        browser = play.chromium.launch(executable_path=browser_path)
        for scale in (1, 2):
            page = browser.new_page(viewport={"width":320,"height":180},device_scale_factor=scale)
            page.goto(reference.resolve().as_uri())
            page.eval_on_selector("#patch", "node => node.classList.add('changed')")
            for changed in (False, True, False, True):
                style = page.eval_on_selector("#weight", """(node, changed) => {
                    node.classList.toggle('changed', changed);
                    const css = getComputedStyle(node);
                    return [node.getBoundingClientRect().width, css.borderRadius, css.backgroundColor];
                }""", changed)
                assert style == [72, "8px", "rgb(212, 119, 59)" if changed else "rgb(77, 161, 116)"], style
            page.wait_for_function("getComputedStyle(document.querySelector('.frame')).borderImageSource !== 'none'")
            name = output / f"paint-browser-{scale}x.png"
            page.screenshot(path=name)
            page.close()
            actual = Image.open(output / f"paint-godot-{scale}x.png").convert("RGB")
            expected = Image.open(name).convert("RGB")
            corners = [actual.getpixel((x*scale,y*scale)) for x,y in anchors[1:5]]
            assert len(set(corners)) == 4, ("directional sprite", corners)
            diff = ImageChops.difference(expected, actual)
            assert all(max(diff.getpixel((x*scale,y*scale))) <= 8 for x,y in anchors), (
                scale, [(x,y,diff.getpixel((x*scale,y*scale))) for x,y in anchors])
            by_region = {}
            for key, rect in regions.items():
                area = diff.crop(tuple(n*scale for n in rect))
                pixels = list(area.get_flattened_data() if hasattr(area, "get_flattened_data") else area.getdata())
                by_region[key] = round(sum(max(rgb)>12 for rgb in pixels)/len(pixels), 4)
            limits = {"image":0.001,"nineSlice":0.15,"gradient":0.02,
                      "shadowBorderLayers":0.03,"filter":0.01,"nestedClip":0.05,
                      "functionalBorders":0.02,"inlineCascade":0.02}
            assert all(by_region[name] <= limit for name, limit in limits.items()), by_region
            result.append({"scale":scale,"fractionOver12PerChannel":by_region,"samplePoints":len(anchors)})
        browser.close()
    (output / "comparison.json").write_text(json.dumps(result,indent=2),encoding="utf-8")
    print("YIO_PAINT_REFERENCE_OK", result)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("preview", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--browser")
    args = parser.parse_args()
    compare(args.preview, args.output, args.browser)
