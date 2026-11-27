import argparse
import json
from pathlib import Path

from playwright.sync_api import sync_playwright


def capture(preview, image, browser_executable):
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=browser_executable)
        try:
            page = browser.new_page(viewport={"width": 760, "height": 400}, device_scale_factor=1)
            errors = []
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.goto(preview.as_uri())
            states = []
            for item_id in ("compass", "flint", "journal"):
                if states:
                    page.locator(f"#{item_id}").click()
                selected = page.locator("button.selected")
                assert selected.count() == 1
                colors = page.locator("button").evaluate_all("""buttons => Object.fromEntries(
                    buttons.map(b => [b.id, getComputedStyle(b).backgroundColor.match(/\\d+/g)
                      .map(v => Number(v).toString(16).padStart(2, "0")).join("")]))""")
                states.append({
                    "id": selected.get_attribute("id"), "button": selected.inner_text(),
                    "name": page.locator("#detail-name").inner_text(),
                    "description": page.locator("#detail-description").inner_text(), "colors": colors,
                })
            page.screenshot(path=image)
            if errors:
                raise RuntimeError(errors)
            print("YIO_RESULT " + json.dumps({"states": states}))
        finally:
            browser.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("preview", type=Path)
    parser.add_argument("image", type=Path)
    parser.add_argument("--browser")
    args = parser.parse_args()
    capture(args.preview.resolve(), args.image, args.browser)
