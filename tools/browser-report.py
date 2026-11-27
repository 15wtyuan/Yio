import argparse
import json
from pathlib import Path
from playwright.sync_api import sync_playwright

parser = argparse.ArgumentParser(description="Capture a Yio browser reference with CSS rectangles and text line counts")
parser.add_argument("page")
parser.add_argument("out", type=Path)
parser.add_argument("--browser")
parser.add_argument("--size", default="320x180")
parser.add_argument("--ids", nargs="*")
parser.add_argument("--click")
args = parser.parse_args()
width, height = map(int, args.size.split("x"))
args.out.mkdir(parents=True, exist_ok=True)
url = args.page if args.page.startswith(("http://", "https://")) else Path(args.page).resolve().as_uri()
with sync_playwright() as play:
    browser = play.chromium.launch(executable_path=args.browser)
    page = browser.new_page(viewport={"width": width, "height": height}, device_scale_factor=1)
    page.goto(url)
    page.evaluate("document.fonts.ready")
    if args.click:
        page.locator(f'[id="{args.click}"]').click()
    elements = page.evaluate("""ids => {
        const result = {};
        for (const el of document.querySelectorAll('[id]')) {
            if (ids && !ids.includes(el.id)) continue;
            const {x,y,width:w,height:h} = el.getBoundingClientRect();
            const record = {x,y,w,h,tag:el.tagName.toLowerCase()};
            if (!el.childElementCount && el.textContent.trim()) {
                const range = document.createRange();
                range.selectNodeContents(el);
                const rows = [...range.getClientRects()].filter(r=>r.width>0 && r.height>0);
                record.lines = new Set(rows.map(r=>Math.round(r.top*2)/2)).size;
            }
            result[el.id]=record;
        }
        return result;
    }""", args.ids)
    page.screenshot(path=str(args.out / "browser.png"))
    browser.close()
(args.out / "browser.json").write_text(json.dumps({"viewport":[width,height],"elements":elements},indent=2),encoding="utf-8")
