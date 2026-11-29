import argparse
import json
from math import ceil, floor
from pathlib import Path

from PIL import Image
from playwright.sync_api import sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("preview", type=Path)
parser.add_argument("output", type=Path)
parser.add_argument("--browser")
args = parser.parse_args()
runtime_data = json.loads((args.output / "type.json").read_text(encoding="utf-8"))
actual = runtime_data["records"]


def verify_review(page, runtime):
    panel = page.locator("#layout-review")
    panel.evaluate("e => e.classList.add('visible')")
    widths = []
    for expected in runtime["widths"]:
        page.locator("#flex-row").evaluate(
            """(e, mode) => {
              e.classList.toggle('zero', mode === 'zero');
              e.classList.toggle('fixed', mode === 'fixed');
            }""", expected["mode"])
        observed = page.evaluate("""() => {
          const width = id => document.getElementById(id).getBoundingClientRect().width;
          const title = document.querySelector('#title');
          return {info:width('info'), action:width('action'),
                  lines:title.getBoundingClientRect().height / parseFloat(getComputedStyle(title).lineHeight)};
        }""")
        assert abs(observed["info"] - expected["info"]) < 0.2, (observed, expected)
        assert abs(observed["action"] - expected["action"]) < 0.2, (observed, expected)
        assert observed["lines"] == expected["lines"], (observed, expected)
        widths.append(observed)
        if expected["mode"] == "default":
            page.screenshot(path=args.output / "type-browser-review.png")
            regions = page.evaluate("""() => {
              const range = node => {
                const r = document.createRange(); r.selectNodeContents(node);
                return r.getBoundingClientRect().toJSON();
              };
              const colored = Array.from(document.querySelector('#run-colors').childNodes,
                node => [node.textContent.trim(), range(node)]);
              const aligned = ['right', 'center'].map(id => {
                const label = document.getElementById(id), rect = label.getBoundingClientRect().toJSON();
                return [id, {rect, offset:range(label.querySelector('a')).x - rect.x}];
              });
              return {colored:Object.fromEntries(colored), aligned:Object.fromEntries(aligned)};
            }""")
    def ink_region(image, box):
        return image.crop((floor(box["left"]), floor(box["top"]), ceil(box["right"]), ceil(box["bottom"]))).convert("RGB")

    pixels = {}
    for source in ("browser", "godot"):
        with Image.open(args.output / f"type-{source}-review.png") as frame:
            for word, box in regions["colored"].items():
                region = ink_region(frame, box)
                samples = [region.getpixel((x, y)) for y in range(region.height) for x in range(region.width)]
                red = sum(r > 70 and r > 2 * max(g, b) for r, g, b in samples)
                blue = sum(b > 70 and b > 2 * max(r, g) for r, g, b in samples)
                expected, other = (red, blue) if word == "Span" else (blue, red)
                assert expected > 10 and other <= 2, (source, word, red, blue)
            pixels[source] = {}
            for label, sample in regions["aligned"].items():
                assert abs(sample["offset"] - runtime["alignment"][label]) < 0.2, sample
                region = ink_region(frame, sample["rect"])
                columns = [x for x in range(region.width)
                           if any(min(region.getpixel((x, y))) > 100 for y in range(region.height))]
                assert columns, (source, label)
                pixels[source][label] = [min(columns), max(columns)]
    for label in regions["aligned"]:
        assert all(abs(a - b) <= 2 for a, b in zip(pixels["browser"][label], pixels["godot"][label])), pixels
    fraction = page.locator("#fraction").evaluate("""e => {
        const range = document.createRange(); range.selectNodeContents(e);
        return range.getBoundingClientRect().width;
    }""")
    assert abs(fraction - runtime["fraction"]) < 0.2, (fraction, runtime["fraction"])
    panel.evaluate("e => e.classList.remove('visible')")
    page.locator("#edit-review").evaluate("e => e.classList.add('visible')")
    edit = page.locator("#align-edit")
    box = edit.bounding_box()
    clicks = []
    for click in runtime["clicks"]:
        page.mouse.click(box["x"] + click["x"], box["y"] + box["height"] / 2)
        offset = edit.evaluate("e => e.selectionStart")
        assert offset == click["offset"], (click, offset)
        clicks.append(offset)
    assert len(set(clicks)) >= 4 and clicks[0] == 0 and clicks[-1] == 6, clicks
    zero_height = page.locator("#zero-lines").evaluate("e => e.getBoundingClientRect().height")
    assert zero_height == runtime["zeroHeight"] == 0, zero_height
    return {"widths": widths, "ink": pixels, "fraction": fraction, "clicks": clicks, "zeroHeight": zero_height}

measure = """el => {
  const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  const box = el.getBoundingClientRect(), height = parseFloat(getComputedStyle(el).lineHeight);
  const rows = [];
  while (walker.nextNode()) {
    const text = walker.currentNode;
    for (let i=0; i<text.length; i++) {
      const r=document.createRange();
      r.setStart(text,i); r.setEnd(text,i+1);
      const rect = r.getBoundingClientRect();
      const index=Math.floor((rect.y+rect.height/2-box.y)/height);
      const row=rows[index]??={content:'',left:rect.left,right:rect.right};
      row.content+=text.data[i]; row.right=Math.max(row.right,rect.right);
    }
  }
  return {rows:rows.map(r=>({content:r.content,w:r.right-r.left})),w:box.width,h:box.height};
}"""
results = []
with sync_playwright() as play:
    browser = play.chromium.launch(executable_path=args.browser)
    page = browser.new_page(viewport={"width":320,"height":180})
    page.goto(args.preview.resolve().as_uri())
    page.evaluate("document.fonts.ready")
    page.evaluate("""() => {
        window.linkEvents=[];
        document.addEventListener('click',e=>{
           const link=e.target.closest('a');
           if(link){e.preventDefault();linkEvents.push(link.getAttribute('href'));}
        });
    }""")
    for record in actual[:2]:
        if record["narrow"]:
            page.locator("#intro").evaluate("e=>e.textContent='沿着地图寻找目的地，去'")
            page.locator("#rich").evaluate("e=>e.classList.add('narrow')")
        plain = page.locator("#copy").evaluate(measure)
        rich = page.locator("#rich").evaluate(measure)
        for id in ("shop","bag"):
            page.locator("#" + id).click()
        page.screenshot(path=args.output/("type-browser-narrow.png" if record["narrow"] else "type-browser-wide.png"))
        for key, reference in (("plain",plain),("rich",rich)):
            runtime = record[key]
            rows = reference["rows"]
            assert [row["content"].strip() for row in rows] == [row["content"].strip() for row in runtime["rows"]], (key,rows,runtime["rows"])
            assert abs(reference["h"]-runtime["text_h"]) <= 2, (reference,runtime)
            if key == "plain":
                assert max(abs(row["w"]-line["w"]) for row,line in zip(rows,runtime["rows"])) <= 2
        results.append({"narrow":record["narrow"],"plain":plain,"rich":rich})
    assert page.evaluate("window.linkEvents")==["open-shop","open-bag"]*2
    review = verify_review(page, runtime_data["review"])
    browser.close()
(args.output / "type-review-browser.json").write_text(json.dumps(review, indent=2), encoding="utf-8")
(args.output/"browser.json").write_text(json.dumps(results,ensure_ascii=False,indent=2),encoding="utf-8")
print("YIO_TYPE_REFERENCE_OK")
