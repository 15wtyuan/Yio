import argparse
from pathlib import Path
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
    page.screenshot(path=str(args.image))
    browser.close()
print("YIO_COMPONENT_BROWSER_OK")
