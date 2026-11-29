import argparse
import json
import os
from pathlib import Path

from playwright.sync_api import sync_playwright


def compare(preview, output, executable):
    with sync_playwright() as play:
        browser = play.chromium.launch(executable_path=executable)
        context = browser.new_context(
            viewport={"width": 320, "height": 180},
            permissions=["clipboard-read", "clipboard-write"],
        )
        page = context.new_page()
        page.goto(preview.as_uri())
        pane = page.locator("#pane")
        origin = pane.bounding_box()
        for x, y, dx, dy in [(96, 25, 0, 40), (25, 96, 40, 0)]:
            page.mouse.move(origin["x"] + x, origin["y"] + y)
            page.mouse.down()
            page.mouse.move(origin["x"] + x + dx, origin["y"] + y + dy)
            page.mouse.up()
        page.locator("#surface").evaluate("node => { window.edgeClicks = 0; node.onclick = () => window.edgeClicks++; }")
        page.mouse.click(origin["x"] + 96, origin["y"] + 25)
        state = {
            "scroll": pane.evaluate("node => [node.scrollLeft, node.scrollTop]"),
            "edgeClicks": page.evaluate("window.edgeClicks"),
            "clipboard": None,
        }
        assert state["scroll"] == [0, 0] and state["edgeClicks"] == 1, state
        if os.environ.get("YIO_TEST_SYSTEM_CLIPBOARD") == "1":
            field = page.locator("#field")
            field.fill("A中\néB")
            field.evaluate("node => node.setSelectionRange(1, 4)")
            field.press("Control+x")
            cut = field.input_value()
            clipboard = page.evaluate("navigator.clipboard.readText()")
            field.press("Control+v")
            state["clipboard"] = [cut, clipboard, field.input_value()]
            assert state["clipboard"] == ["AB", "中\né", "A中\néB"], state
        browser.close()
    actual = json.loads((output / "godot.json").read_text(encoding="utf-8"))
    assert actual == state, (actual, state)
    (output / "browser.json").write_text(json.dumps(state, ensure_ascii=False, indent=2), encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("preview", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--browser")
    args = parser.parse_args()
    compare(args.preview.resolve(), args.output, args.browser)
