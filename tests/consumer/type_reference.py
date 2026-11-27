import argparse
import json
from pathlib import Path

from playwright.sync_api import sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("preview", type=Path)
parser.add_argument("output", type=Path)
parser.add_argument("--browser")
args = parser.parse_args()
actual = json.loads((args.output / "type.json").read_text(encoding="utf-8"))["records"]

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
    browser.close()
(args.output/"browser.json").write_text(json.dumps(results,ensure_ascii=False,indent=2),encoding="utf-8")
print("YIO_TYPE_REFERENCE_OK")
