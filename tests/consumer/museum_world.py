import io
import json

from PIL import Image


def verify_depth(page, evidence):
    page.locator("#open-home").click()
    page.locator("#open-H04").click()
    page.wait_for_load_state("networkidle")
    page.wait_for_function("document.getElementById('pin-a')?.style.width === '52px'")
    for state in json.loads((evidence / "H04.json").read_bytes()):
        if state["id"] != "initial":
            page.locator("#" + state["id"]).click()
        screenshot = Image.open(io.BytesIO(page.screenshot(path=evidence / ("H02-browser-depth-"+state["id"]+".png")))).convert("RGB")
        assert screenshot.getpixel((34,198)) == (240,238,230)
        for row in state["rows"]:
            id_ = row["name"]
            box = page.locator("#pin-" + id_).bounding_box()
            assert abs(box["x"]-row["x"]) < 1 and abs(box["y"]-row["y"]) < 1, (box,row)
            assert box["width"] == 52 and page.locator("#fill-"+id_).bounding_box()["width"] == row["fill"]
            pin_color = screenshot.getpixel((int(box["x"]+4), int(box["y"]+3)))
            assert pin_color == (208,102,72), (state["id"],row,box,pin_color)
            plate = page.locator("#plate-"+id_).bounding_box()
            center = (int(plate["x"]+plate["width"]/2), int(plate["y"]+plate["height"]/2))
            assert screenshot.getpixel(center) == ((88,100,120) if row["blocked"] else (234,179,86)), row
            if not row["blocked"]:
                assert abs(plate["width"]-row["width"]) <= 2, (plate,row)
    page.locator("#burst").click()
    assert page.locator(".burst").count() == 3
    assert page.locator("#depth-reading").inner_text().split() == "临时标记 3 · 绑定 9".split()
    page.wait_for_function("!document.querySelector('.burst')")
    assert page.locator("#depth-reading").inner_text().split() == "临时标记 0 · 绑定 6".split()
